//! Comandos IPC para administrar categorías y su relación muchos-a-muchos con
//! los documentos.
//!
//! Valida nombres y colores hexadecimales, impide eliminar la última categoría
//! existente, archiva eliminaciones en papelera lógica y mantiene sincronizada
//! la columna heredada `documents.category_id`.

use crate::db::{self, models::Category};

/// Lista todas las categorías ordenadas por su campo `position` ascendente.
///
/// # Retorno
///
/// Vector de `Category` registradas en la base de datos.
///
/// # Errores
///
/// Devuelve error textual si falla el acceso al pool o la consulta SQL.
#[tauri::command]
pub async fn list_categories() -> Result<Vec<Category>, String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    let rows: Vec<Category> =
        sqlx::query_as("SELECT id, name, color, position FROM categories ORDER BY position ASC")
            .fetch_all(pool)
            .await
            .map_err(|e| e.to_string())?;
    Ok(rows)
}

/// Comprueba si una cadena representa un color hexadecimal válido con prefijo `#`.
///
/// Acepta longitudes de 3, 4, 6 u 8 dígitos hexadecimales ASCII (`#rgb`,
/// `#rgba`, `#rrggbb` o `#rrggbbaa`).
///
/// # Parámetros
///
/// - `color`: cadena de color a validar.
///
/// # Retorno
///
/// `true` si cumple el formato hexadecimal esperado; `false` en caso contrario.
fn valid_color(color: &str) -> bool {
    let hex = color.strip_prefix('#').unwrap_or("");
    matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Inserta una nueva categoría o actualiza una existente con el mismo `id`.
///
/// # Parámetros
///
/// - `category`: datos de la categoría a crear o sobrescribir.
///
/// # Retorno
///
/// `Ok(())` cuando la operación `ON CONFLICT` se ejecuta correctamente.
///
/// # Errores
///
/// Devuelve error si el nombre está vacío o solo contiene espacios, si el color
/// no es hexadecimal válido o si falla la consulta SQL.
#[tauri::command]
pub async fn upsert_category(category: Category) -> Result<(), String> {
    if category.name.trim().is_empty() {
        return Err("El nombre de la categoría no puede estar vacío".into());
    }
    if !valid_color(&category.color) {
        return Err("El color de la categoría no es válido".into());
    }

    let pool = db::pool().await.map_err(|e| e.to_string())?;
    sqlx::query(
        "INSERT INTO categories (id, name, color, position) VALUES (?, ?, ?, ?) \
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, color = excluded.color, position = excluded.position",
    )
    .bind(&category.id).bind(&category.name).bind(&category.color).bind(category.position)
    .execute(pool).await.map_err(|e| e.to_string())?;
    Ok(())
}

/// Elimina una categoría archivando en papelera su definición junto con la
/// lista de documentos que la tenían asignada.
///
/// # Parámetros
///
/// - `id`: identificador de la categoría (`cat-*`) a eliminar.
///
/// # Retorno
///
/// `Ok(())` cuando la categoría fue archivada en papelera y borrada.
///
/// # Errores
///
/// Devuelve error si la categoría no existe, si es la única categoría restante
/// en la base de datos o si falla cualquier consulta dentro de la transacción.
///
/// # Casos límite
///
/// - Garantiza la invariante de conservar al menos una categoría activa.
/// - Los IDs de documentos afectados se guardan en la entrada de papelera para
///   poder restaurar las asociaciones al deshacer.
#[tauri::command]
pub async fn delete_category(id: String) -> Result<(), String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    let mut transaction = pool.begin().await.map_err(|e| e.to_string())?;

    let category: Option<Category> =
        sqlx::query_as("SELECT id, name, color, position FROM categories WHERE id = ?")
            .bind(&id)
            .fetch_optional(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
    let Some(category) = category else {
        return Err("No se encontró la categoría".into());
    };
    // Impide dejar la biblioteca sin categorías disponibles.
    let category_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM categories")
        .fetch_one(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
    if category_count <= 1 {
        return Err("Debe conservarse al menos una categoría".into());
    }

    // Captura las relaciones actuales antes del borrado en cascada para la papelera.
    let assigned_doc_ids: Vec<String> =
        sqlx::query_scalar("SELECT doc_id FROM document_categories WHERE category_id = ?")
            .bind(&id)
            .fetch_all(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;

    crate::commands::trash::push(
        &mut transaction,
        "category",
        &format!("Eliminar categoría «{}»", category.name),
        &serde_json::json!({
            "category": category,
            "documentIds": assigned_doc_ids,
        }),
    )
    .await?;

    sqlx::query("DELETE FROM categories WHERE id = ?")
        .bind(&id)
        .execute(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
    transaction.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}

/// Asigna o desasigna una categoría a un documento sin alterar el resto de sus
/// categorías.
///
/// La columna heredada `documents.category_id` se mantiene sincronizada con la
/// primera relación en `document_categories`.
///
/// # Parámetros
///
/// - `doc_id`: identificador del documento.
/// - `category_id`: identificador de la categoría.
/// - `assigned`: `true` para asignar la categoría; `false` para quitarla.
///
/// # Retorno
///
/// `Ok(())` al confirmar la transacción.
///
/// # Errores
///
/// Propaga los errores de `set_document_category_inner` o de acceso al pool.
#[tauri::command]
pub async fn set_document_category(
    doc_id: String,
    category_id: String,
    assigned: bool,
) -> Result<(), String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    set_document_category_inner(pool, &doc_id, &category_id, assigned).await
}

/// Implementación transaccional de `set_document_category` parametrizada por
/// pool para facilitar pruebas en memoria.
///
/// Verifica la existencia del documento y de la categoría, inserta o borra la
/// relación en `document_categories` y sincroniza `documents.category_id`.
///
/// # Parámetros
///
/// - `pool`: pool SQLite sobre el que ejecutar la transacción.
/// - `doc_id`: identificador del documento.
/// - `category_id`: identificador de la categoría.
/// - `assigned`: `true` para vincular (idempotente con `INSERT OR IGNORE`);
///   `false` para desvincular.
///
/// # Retorno
///
/// `Ok(())` al confirmar la transacción.
///
/// # Errores
///
/// Devuelve error si el documento o la categoría no existen o falla cualquier
/// sentencia SQL.
pub async fn set_document_category_inner(
    pool: &sqlx::SqlitePool,
    doc_id: &str,
    category_id: &str,
    assigned: bool,
) -> Result<(), String> {
    let mut transaction = pool.begin().await.map_err(|e| e.to_string())?;

    // Valida ambas claves foráneas antes de mutar la tabla intermedia para
    // devolver mensajes de error descriptivos al usuario.
    let document_exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM documents WHERE id = ?")
        .bind(doc_id)
        .fetch_optional(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
    if document_exists.is_none() {
        return Err("No se encontró el documento".into());
    }

    let category_exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM categories WHERE id = ?")
        .bind(category_id)
        .fetch_optional(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
    if category_exists.is_none() {
        return Err("No se encontró la categoría".into());
    }

    if assigned {
        // `INSERT OR IGNORE` hace que reasignar una categoría ya presente sea idempotente.
        sqlx::query(
            "INSERT OR IGNORE INTO document_categories (doc_id, category_id) VALUES (?, ?)",
        )
        .bind(doc_id)
        .bind(category_id)
        .execute(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
    } else {
        sqlx::query("DELETE FROM document_categories WHERE doc_id = ? AND category_id = ?")
            .bind(doc_id)
            .bind(category_id)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
    }

    sync_legacy_category(&mut transaction, doc_id).await?;
    transaction.commit().await.map_err(|e| e.to_string())
}

/// Elimina todas las categorías asignadas a un documento.
///
/// # Parámetros
///
/// - `doc_id`: identificador del documento.
///
/// # Retorno
///
/// `Ok(())` cuando se limpian todas las relaciones y se actualiza la columna
/// heredada.
///
/// # Errores
///
/// Propaga los errores de acceso al pool o de `clear_document_categories_inner`.
#[tauri::command]
pub async fn clear_document_categories(doc_id: String) -> Result<(), String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    clear_document_categories_inner(pool, &doc_id).await
}

/// Implementación transaccional de `clear_document_categories` parametrizada
/// por pool.
///
/// Comprueba que el documento exista, elimina todas sus filas de
/// `document_categories` y sincroniza `documents.category_id` a `NULL`.
///
/// # Parámetros
///
/// - `pool`: pool SQLite sobre el que ejecutar la transacción.
/// - `doc_id`: identificador del documento.
///
/// # Retorno
///
/// `Ok(())` al confirmar la transacción.
///
/// # Errores
///
/// Devuelve error si el documento no existe o falla alguna sentencia SQL.
pub async fn clear_document_categories_inner(
    pool: &sqlx::SqlitePool,
    doc_id: &str,
) -> Result<(), String> {
    let mut transaction = pool.begin().await.map_err(|e| e.to_string())?;
    let document_exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM documents WHERE id = ?")
        .bind(doc_id)
        .fetch_optional(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
    if document_exists.is_none() {
        return Err("No se encontró el documento".into());
    }
    sqlx::query("DELETE FROM document_categories WHERE doc_id = ?")
        .bind(doc_id)
        .execute(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
    sync_legacy_category(&mut transaction, doc_id).await?;
    transaction.commit().await.map_err(|e| e.to_string())
}

/// Sincroniza la columna heredada `documents.category_id` con la primera
/// categoría asociada en `document_categories` (según `rowid`).
///
/// # Parámetros
///
/// - `transaction`: transacción SQLite activa.
/// - `doc_id`: identificador del documento a sincronizar.
///
/// # Retorno
///
/// `Ok(())` tras actualizar la fila del documento.
///
/// # Errores
///
/// Propaga errores SQL como `String`.
///
/// # Casos límite
///
/// - Si el documento ya no tiene categorías en `document_categories`, la
///   subconsulta devuelve `NULL` y limpia `documents.category_id`.
async fn sync_legacy_category(
    transaction: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    doc_id: &str,
) -> Result<(), String> {
    sqlx::query(
        "UPDATE documents SET category_id = ( \
           SELECT category_id FROM document_categories \
           WHERE doc_id = ? ORDER BY rowid LIMIT 1 \
         ) WHERE id = ?",
    )
    .bind(doc_id)
    .bind(doc_id)
    .execute(&mut **transaction)
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{clear_document_categories_inner, set_document_category_inner, valid_color};
    use crate::db::test_pool;

    async fn seed(pool: &sqlx::SqlitePool) {
        sqlx::query(
            "INSERT INTO documents (id, path, title, pages, last_page, last_zoom, \
             in_recent, in_library, created_at, view_json, position) \
             VALUES ('doc-1', '/tmp/doc.pdf', 'Doc', 1, 0, 1, 0, 1, 1, '{}', 0)",
        )
        .execute(pool)
        .await
        .unwrap();
        for (id, position) in [("cat-a", 0), ("cat-b", 1)] {
            sqlx::query(
                "INSERT INTO categories (id, name, color, position) VALUES (?, ?, '#fff', ?)",
            )
            .bind(id)
            .bind(id)
            .bind(position)
            .execute(pool)
            .await
            .unwrap();
        }
    }

    #[test]
    fn validates_hex_category_colors() {
        assert!(valid_color("#fff"));
        assert!(valid_color("#112233"));
        assert!(valid_color("#11223380"));
        assert!(!valid_color("fff"));
        assert!(!valid_color("#12"));
        assert!(!valid_color("#ggg"));
    }

    #[tokio::test]
    async fn document_keeps_multiple_categories_and_legacy_value_tracks_first_relation() {
        let pool = test_pool().await;
        seed(&pool).await;

        set_document_category_inner(&pool, "doc-1", "cat-a", true)
            .await
            .unwrap();
        set_document_category_inner(&pool, "doc-1", "cat-b", true)
            .await
            .unwrap();
        set_document_category_inner(&pool, "doc-1", "cat-b", true)
            .await
            .unwrap();

        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM document_categories WHERE doc_id = 'doc-1'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(count, 2);

        set_document_category_inner(&pool, "doc-1", "cat-a", false)
            .await
            .unwrap();
        let legacy: Option<String> =
            sqlx::query_scalar("SELECT category_id FROM documents WHERE id = 'doc-1'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(legacy.as_deref(), Some("cat-b"));

        clear_document_categories_inner(&pool, "doc-1")
            .await
            .unwrap();
        let remaining: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM document_categories WHERE doc_id = 'doc-1'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(remaining, 0);
    }

    #[tokio::test]
    async fn deleting_category_cascades_its_document_relations() {
        let pool = test_pool().await;
        seed(&pool).await;
        set_document_category_inner(&pool, "doc-1", "cat-a", true)
            .await
            .unwrap();

        sqlx::query("DELETE FROM categories WHERE id = 'cat-a'")
            .execute(&pool)
            .await
            .unwrap();

        let relation: Option<String> = sqlx::query_scalar(
            "SELECT category_id FROM document_categories WHERE doc_id = 'doc-1'",
        )
        .fetch_optional(&pool)
        .await
        .unwrap();
        assert_eq!(relation, None);
    }
}
