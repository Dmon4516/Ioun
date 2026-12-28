//! Comandos IPC para la gestión de marcadores y comentarios de documentos.
//!
//! Valida la existencia del documento y los rangos de página antes de insertar
//! anotaciones, normaliza el texto de los comentarios y envía los elementos
//! eliminados a la papelera lógica dentro de una transacción atómica.

use crate::db::{
    self,
    models::{Bookmark, Comment},
};
use crate::ids::new_id;

/// Devuelve la marca temporal actual en milisegundos desde Unix epoch.
///
/// # Retorno
///
/// Milisegundos transcurridos desde `UNIX_EPOCH`, o `0` si el reloj del sistema
/// está configurado antes del epoch.
fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Lista todos los marcadores de un documento ordenados por página ascendente.
///
/// # Parámetros
///
/// - `doc_id`: identificador único del documento.
///
/// # Retorno
///
/// Vector de `Bookmark` asociados a `doc_id`.
///
/// # Errores
///
/// Devuelve error textual si falla el acceso al pool o la consulta SQL.
///
/// # Casos límite
///
/// - Si el documento no existe o no tiene marcadores, devuelve un vector vacío.
#[tauri::command]
pub async fn list_bookmarks(doc_id: String) -> Result<Vec<Bookmark>, String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    let rows: Vec<Bookmark> = sqlx::query_as(
        "SELECT id, doc_id, page, name, created_at FROM bookmarks WHERE doc_id = ? ORDER BY page ASC",
    )
    .bind(&doc_id).fetch_all(pool).await.map_err(|e| e.to_string())?;
    Ok(rows)
}

/// Valida que una página opcional sea positiva y no supere el total conocido
/// del documento.
///
/// Repliega en el backend las comprobaciones de la interfaz para que una
/// llamada IPC directa (o una biblioteca importada a mano) no inserte una
/// página imposible. El nombre del marcador **no** se valida: vacío es su valor
/// normal, porque la interfaz etiqueta cada marcador con su número de página.
///
/// # Parámetros
///
/// - `page`: número de página (base 1), o `None` para comentarios generales del
///   documento.
/// - `max_pages`: total de páginas registrado del documento; `Some(0)` o `None`
///   indican que el total aún no se conoce y no se aplica cota superior.
///
/// # Retorno
///
/// `Ok(())` si la página es válida o es `None`.
///
/// # Errores
///
/// Devuelve un mensaje de error si `page` es menor que `1` o supera `max_pages`
/// cuando `max_pages > 0`.
fn validate_page(page: Option<i64>, max_pages: Option<i64>) -> Result<(), String> {
    match page {
        Some(value) if value < 1 => Err("La página debe ser 1 o mayor".into()),
        // Si `max_pages` es 0 (total aún desconocido), se omite el límite superior.
        Some(value) if max_pages.is_some_and(|max| max > 0 && value > max) => {
            Err("La página supera el total del documento".into())
        }
        _ => Ok(()),
    }
}

/// Consulta el total de páginas registrado para un documento dado.
///
/// # Parámetros
///
/// - `pool`: pool SQLite donde ejecutar la consulta.
/// - `doc_id`: identificador del documento.
///
/// # Retorno
///
/// `Some(pages)` si el documento existe, o `None` si no fue encontrado.
///
/// # Errores
///
/// Propaga errores SQL como `String`.
async fn document_page_count(pool: &sqlx::SqlitePool, doc_id: &str) -> Result<Option<i64>, String> {
    sqlx::query_scalar("SELECT pages FROM documents WHERE id = ?")
        .bind(doc_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| e.to_string())
}

/// Verifica que el documento exista en la base de datos y devuelve su conteo de
/// páginas.
///
/// # Parámetros
///
/// - `pool`: pool SQLite donde ejecutar la consulta.
/// - `doc_id`: identificador del documento requerido.
///
/// # Retorno
///
/// `Some(pages)` del documento encontrado.
///
/// # Errores
///
/// Devuelve `"No se encontró el documento"` si no existe ninguna fila con ese
/// ID, o propaga errores de consulta SQL.
async fn require_document(pool: &sqlx::SqlitePool, doc_id: &str) -> Result<Option<i64>, String> {
    let pages = document_page_count(pool, doc_id).await?;
    if pages.is_none() {
        return Err("No se encontró el documento".into());
    }
    Ok(pages)
}

/// Recorta los espacios extremos de un comentario y rechaza textos vacíos.
///
/// # Parámetros
///
/// - `text`: contenido bruto del comentario enviado por el usuario.
///
/// # Retorno
///
/// Cadena recortada y garantizada no vacía.
///
/// # Errores
///
/// Devuelve `"El comentario no puede estar vacío"` si tras `trim` no queda
/// contenido.
fn normalize_comment_text(text: String) -> Result<String, String> {
    let trimmed = text.trim().to_string();
    if trimmed.is_empty() {
        return Err("El comentario no puede estar vacío".into());
    }
    Ok(trimmed)
}

/// Crea y persiste un nuevo marcador en una página válida de un documento.
///
/// # Parámetros
///
/// - `doc_id`: identificador del documento destino.
/// - `page`: número de página (base 1) donde crear el marcador.
/// - `name`: etiqueta opcional del marcador (puede estar vacía).
///
/// # Retorno
///
/// El `Bookmark` recién creado con su identificador `bm-*` y marca temporal.
///
/// # Errores
///
/// Devuelve error si la base de datos no está disponible, el documento no
/// existe, la página es inválida o falla la inserción SQL.
#[tauri::command]
pub async fn add_bookmark(doc_id: String, page: i64, name: String) -> Result<Bookmark, String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    // Confirma existencia del documento y validez de la página antes de generar el ID.
    validate_page(Some(page), require_document(pool, &doc_id).await?)?;
    let id = new_id("bm");
    let now = now_ms();
    sqlx::query(
        "INSERT INTO bookmarks (id, doc_id, page, name, created_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&doc_id)
    .bind(page)
    .bind(&name)
    .bind(now)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(Bookmark {
        id,
        doc_id,
        page,
        name,
        created_at: now,
    })
}

/// Elimina un marcador enviando previamente una instantánea a la papelera
/// lógica dentro de una transacción.
///
/// # Parámetros
///
/// - `id`: identificador del marcador (`bm-*`) a eliminar.
///
/// # Retorno
///
/// `Ok(())` cuando el marcador quedó archivado en papelera y borrado de
/// `bookmarks`.
///
/// # Errores
///
/// Devuelve error si el marcador no existe o falla cualquier paso de la
/// transacción SQL (lectura, inserción en papelera, borrado o commit).
///
/// # Casos límite
///
/// - Si falla `trash::push` o el `DELETE`, la transacción se revierte
///   automáticamente al salir de ámbito.
#[tauri::command]
pub async fn delete_bookmark(id: String) -> Result<(), String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    let mut transaction = pool.begin().await.map_err(|e| e.to_string())?;

    let bookmark: Option<Bookmark> =
        sqlx::query_as("SELECT id, doc_id, page, name, created_at FROM bookmarks WHERE id = ?")
            .bind(&id)
            .fetch_optional(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
    let Some(bookmark) = bookmark else {
        return Err("No se encontró el marcador".into());
    };

    // Registra el marcador en papelera dentro de la misma transacción para
    // permitir su restauración íntegra.
    crate::commands::trash::push(
        &mut transaction,
        "bookmark",
        &format!("Eliminar marcador de página {}", bookmark.page),
        &serde_json::json!({ "bookmark": bookmark }),
    )
    .await?;

    sqlx::query("DELETE FROM bookmarks WHERE id = ?")
        .bind(&id)
        .execute(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
    transaction.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}

/// Lista los comentarios de un documento, ubicando primero los ligados a página
/// (por página y antigüedad) y al final los comentarios generales (`page IS NULL`).
///
/// # Parámetros
///
/// - `doc_id`: identificador único del documento.
///
/// # Retorno
///
/// Vector ordenado de `Comment`.
///
/// # Errores
///
/// Devuelve error textual si falla el acceso al pool o la consulta SQL.
///
/// # Casos límite
///
/// - Si el documento no tiene comentarios o no existe, devuelve un vector vacío.
#[tauri::command]
pub async fn list_comments(doc_id: String) -> Result<Vec<Comment>, String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    // `page IS NULL` evalúa a 0/1 en SQLite, enviando los comentarios generales al final.
    let rows: Vec<Comment> = sqlx::query_as(
        "SELECT id, doc_id, page, text, created_at FROM comments WHERE doc_id = ? \
         ORDER BY page IS NULL, page ASC, created_at ASC",
    )
    .bind(&doc_id)
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(rows)
}

/// Crea y persiste un nuevo comentario asociado a un documento o a una página
/// específica.
///
/// # Parámetros
///
/// - `doc_id`: identificador del documento destino.
/// - `page`: página asociada (base 1), o `None` si es una nota general.
/// - `text`: texto del comentario; se recorta y debe no estar vacío.
///
/// # Retorno
///
/// El `Comment` persistido con su identificador `cm-*` y marca temporal.
///
/// # Errores
///
/// Devuelve error si el documento no existe, la página está fuera de rango, el
/// texto está en blanco o falla la inserción SQL.
#[tauri::command]
pub async fn add_comment(
    doc_id: String,
    page: Option<i64>,
    text: String,
) -> Result<Comment, String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    validate_page(page, require_document(pool, &doc_id).await?)?;
    let text = normalize_comment_text(text)?;
    let id = new_id("cm");
    let now = now_ms();
    sqlx::query("INSERT INTO comments (id, doc_id, page, text, created_at) VALUES (?, ?, ?, ?, ?)")
        .bind(&id)
        .bind(&doc_id)
        .bind(page)
        .bind(&text)
        .bind(now)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
    Ok(Comment {
        id,
        doc_id,
        page,
        text,
        created_at: now,
    })
}

/// Elimina un comentario archivándolo primero en la papelera lógica dentro de
/// una transacción atómica.
///
/// # Parámetros
///
/// - `id`: identificador del comentario (`cm-*`) a eliminar.
///
/// # Retorno
///
/// `Ok(())` cuando el comentario fue guardado en papelera y eliminado.
///
/// # Errores
///
/// Devuelve error si el comentario no existe o falla cualquier paso de la
/// transacción SQL.
///
/// # Casos límite
///
/// - Si la inserción en papelera o el `DELETE` fallan, la transacción se
///   revierte automáticamente.
#[tauri::command]
pub async fn delete_comment(id: String) -> Result<(), String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    let mut transaction = pool.begin().await.map_err(|e| e.to_string())?;

    let comment: Option<Comment> =
        sqlx::query_as("SELECT id, doc_id, page, text, created_at FROM comments WHERE id = ?")
            .bind(&id)
            .fetch_optional(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
    let Some(comment) = comment else {
        return Err("No se encontró el comentario".into());
    };

    // Archiva en papelera dentro de la misma transacción antes del borrado definitivo.
    crate::commands::trash::push(
        &mut transaction,
        "comment",
        "Eliminar comentario",
        &serde_json::json!({ "comment": comment }),
    )
    .await?;

    sqlx::query("DELETE FROM comments WHERE id = ?")
        .bind(&id)
        .execute(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
    transaction.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod validation_tests {
    use super::*;

    #[test]
    fn rejects_pages_below_one() {
        assert!(validate_page(Some(0), Some(120)).is_err());
        assert!(validate_page(Some(-3), Some(120)).is_err());
        assert!(validate_page(Some(1), Some(120)).is_ok());
        assert!(validate_page(Some(120), Some(120)).is_ok());
        assert!(validate_page(Some(121), Some(120)).is_err());
        assert!(validate_page(Some(120), Some(0)).is_ok());
        // Sin página el comentario es válido: cuelga del documento, no de una hoja.
        assert!(validate_page(None, Some(120)).is_ok());
    }

    #[test]
    fn trims_comment_text_and_rejects_blank() {
        assert_eq!(normalize_comment_text("  hola  ".into()).unwrap(), "hola");
        assert!(normalize_comment_text("   ".into()).is_err());
        assert!(normalize_comment_text("\n\t".into()).is_err());
        assert!(normalize_comment_text(String::new()).is_err());
    }
}
