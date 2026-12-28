//! Pruebas de integración de migraciones SQLite N-2 y N-1 hacia el esquema actual.
//!
//! Verifican que actualizar una base de datos real desde dos versiones atrás
//! (`0001..0011`) o desde la versión inmediatamente anterior (`0001..0012`)
//! conserva todos los registros, relaciones, posiciones, categorías, anotaciones
//! y entradas de la papelera sin pérdida de datos.

use sqlx::migrate::Migrator;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};
use std::borrow::Cow;
use std::str::FromStr;

/// Crea un pool SQLite en memoria con claves foráneas activadas.
async fn memory_pool() -> SqlitePool {
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            SqliteConnectOptions::from_str("sqlite::memory:")
                .expect("URL sqlite en memoria válida")
                .foreign_keys(true),
        )
        .await
        .expect("pool sqlite en memoria creado")
}

/// Construye un `Migrator` que solo ejecuta las migraciones hasta `max_version`.
fn migrator_up_to(max_version: i64) -> Migrator {
    let base = sqlx::migrate!("./migrations");
    let subset: Vec<_> = base
        .migrations
        .iter()
        .filter(|m| m.version <= max_version)
        .cloned()
        .collect();
    let mut migrator = base;
    migrator.migrations = Cow::Owned(subset);
    migrator
}

#[tokio::test]
async fn upgrade_from_n_minus_2_preserves_all_data_and_populates_view_state() {
    let pool = memory_pool().await;

    // Inicializar base de datos en N-2 (migraciones 0001..0011).
    migrator_up_to(11)
        .run(&pool)
        .await
        .expect("migraciones hasta 0011 aplicadas");

    sqlx::query("INSERT INTO categories (id, name, color, position) VALUES (?, ?, ?, ?)")
        .bind("cat-1")
        .bind("Universidad")
        .bind("#005fc7")
        .bind(0_i64)
        .execute(&pool)
        .await
        .unwrap();

    sqlx::query(
        "INSERT INTO documents \
         (id, path, title, pages, size_bytes, hash, category_id, last_page, last_zoom, last_opened, in_recent, in_library, created_at, view_json, position) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind("doc-1")
    .bind("/biblioteca/calculo.pdf")
    .bind("Cálculo")
    .bind(48_i64)
    .bind(12_345_i64)
    .bind("sha-demo")
    .bind("cat-1")
    .bind(12_i64)
    .bind(125.0_f64)
    .bind(999_i64)
    .bind(1_i64)
    .bind(1_i64)
    .bind(100_i64)
    .bind("{\"pagesPerRow\":2}")
    .bind(3_i64)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query("INSERT INTO document_categories (doc_id, category_id) VALUES (?, ?)")
        .bind("doc-1")
        .bind("cat-1")
        .execute(&pool)
        .await
        .unwrap();

    sqlx::query(
        "INSERT INTO folders (id, parent_id, name, kind, path, expanded, position, created_at) \
         VALUES (?, NULL, ?, ?, ?, ?, ?, ?)",
    )
    .bind("fol-1")
    .bind("Matemáticas")
    .bind("synced")
    .bind("/biblioteca")
    .bind(1_i64)
    .bind(0_i64)
    .bind(100_i64)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query("INSERT INTO folder_docs (folder_id, doc_id, position) VALUES (?, ?, ?)")
        .bind("fol-1")
        .bind("doc-1")
        .bind(0_i64)
        .execute(&pool)
        .await
        .unwrap();

    sqlx::query(
        "INSERT INTO bookmarks (id, doc_id, page, name, created_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind("bm-1")
    .bind("doc-1")
    .bind(12_i64)
    .bind("Derivadas")
    .bind(200_i64)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query("INSERT INTO comments (id, doc_id, page, text, created_at) VALUES (?, ?, ?, ?, ?)")
        .bind("cm-1")
        .bind("doc-1")
        .bind(12_i64)
        .bind("Repasar demostración")
        .bind(201_i64)
        .execute(&pool)
        .await
        .unwrap();

    sqlx::query("INSERT INTO trash (id, kind, label, payload, created_at) VALUES (?, ?, ?, ?, ?)")
        .bind("tr-1")
        .bind("bookmark")
        .bind("Marcador borrado")
        .bind("{\"id\":\"bm-old\"}")
        .bind(300_i64)
        .execute(&pool)
        .await
        .unwrap();

    // Ejecutar actualización completa hasta la migración más reciente (0013).
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("actualización desde N-2 completada");

    let doc = sqlx::query(
        "SELECT title, kind, last_page, last_zoom, view_json, view_state, position \
         FROM documents WHERE id = 'doc-1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    assert_eq!(doc.get::<String, _>("title"), "Cálculo");
    assert_eq!(doc.get::<String, _>("kind"), "pdf");
    assert_eq!(doc.get::<i64, _>("last_page"), 12);
    assert!((doc.get::<f64, _>("last_zoom") - 125.0).abs() < f64::EPSILON);
    assert_eq!(doc.get::<String, _>("view_json"), "{\"pagesPerRow\":2}");
    assert_eq!(doc.get::<i64, _>("position"), 3);

    let view_state: serde_json::Value =
        serde_json::from_str(&doc.get::<String, _>("view_state")).unwrap();
    assert_eq!(view_state["page"], 12);
    assert_eq!(view_state["zoom"], 125.0);

    let cat_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM document_categories WHERE doc_id = 'doc-1'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let folder_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM folder_docs WHERE doc_id = 'doc-1'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let bookmark_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM bookmarks WHERE id = 'bm-1'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let comment_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM comments WHERE id = 'cm-1'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let trash_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM trash WHERE id = 'tr-1'")
        .fetch_one(&pool)
        .await
        .unwrap();

    assert_eq!(cat_count, 1);
    assert_eq!(folder_count, 1);
    assert_eq!(bookmark_count, 1);
    assert_eq!(comment_count, 1);
    assert_eq!(trash_count, 1);
}

#[tokio::test]
async fn upgrade_from_n_minus_1_adds_nullable_file_identity_without_data_loss() {
    let pool = memory_pool().await;

    // Inicializar base de datos en N-1 (migraciones 0001..0012).
    migrator_up_to(12)
        .run(&pool)
        .await
        .expect("migraciones hasta 0012 aplicadas");

    sqlx::query(
        "INSERT INTO synced_file_state (path, size_bytes, modified_at, error) \
         VALUES (?, ?, ?, NULL)",
    )
    .bind("/biblioteca/calculo.pdf")
    .bind(2048_i64)
    .bind(1_700_000_000_i64)
    .execute(&pool)
    .await
    .unwrap();

    // Ejecutar actualización completa hasta 0013.
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("actualización desde N-1 completada");

    let row = sqlx::query(
        "SELECT size_bytes, modified_at, device_id, inode \
         FROM synced_file_state WHERE path = '/biblioteca/calculo.pdf'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    assert_eq!(row.get::<i64, _>("size_bytes"), 2048);
    assert_eq!(row.get::<i64, _>("modified_at"), 1_700_000_000);
    assert!(row.get::<Option<i64>, _>("device_id").is_none());
    assert!(row.get::<Option<i64>, _>("inode").is_none());
}
