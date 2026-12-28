//! Inicialización y acceso compartido al pool de base de datos SQLite.
//!
//! Gestiona un único `SqlitePool` almacenado en un `OnceCell` asíncrono, crea
//! el directorio de datos de la aplicación si no existe, configura WAL y claves
//! foráneas y aplica las migraciones embebidas de `./migrations`.

pub mod models;

use anyhow::Result;
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::str::FromStr;
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// Pool global inicializado una sola vez durante el arranque de la aplicación.
static POOL: tokio::sync::OnceCell<SqlitePool> = tokio::sync::OnceCell::const_new();

/// Inicializa el pool global de SQLite en el directorio de datos de la app y
/// ejecuta las migraciones pendientes.
///
/// Crea el directorio `app_data_dir`, abre o crea `ioun.db` con `max_connections`
/// igual a 5, activa claves foráneas, modo de diario `WAL`, sincronización
/// `Normal` y un `busy_timeout` de 5 segundos.
///
/// # Parámetros
///
/// - `app`: identificador de la aplicación Tauri usado para resolver
///   `app_data_dir`.
///
/// # Retorno
///
/// `Ok(())` cuando el pool quedó listo y las migraciones se aplicaron.
///
/// # Errores
///
/// Devuelve un error si falla la resolución o creación del directorio de datos,
/// el parseo de la URL SQLite, la conexión al archivo o la ejecución de alguna
/// migración.
///
/// # Casos límite
///
/// - La operación es idempotente respecto al pool global: si `POOL` ya estaba
///   inicializado, `set` falla y el pool recién creado se descarta conservando
///   el original.
/// - El archivo `ioun.db` se crea automáticamente si aún no existe.
pub async fn init(app: &AppHandle) -> Result<()> {
    // Resuelve y garantiza la existencia del directorio persistente de datos.
    let dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&dir)?;
    let db_path = dir.join("ioun.db");
    let url = format!("sqlite://{}", db_path.display());

    // WAL + synchronous=Normal equilibran concurrencia de lectura y durabilidad;
    // `busy_timeout` evita errores inmediatos ante bloqueos breves de escritura.
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(
            SqliteConnectOptions::from_str(&url)?
                .create_if_missing(true)
                .foreign_keys(true)
                .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
                .synchronous(sqlx::sqlite::SqliteSynchronous::Normal)
                .busy_timeout(Duration::from_secs(5)),
        )
        .await?;

    // Aplica el esquema embebido antes de publicar el pool global.
    sqlx::migrate!("./migrations").run(&pool).await?;
    // `set` falla si ya había un pool: el primero manda y este se descarta. Es el
    // comportamiento que se quiere (la inicialización es idempotente), así que el
    // error se ignora a propósito.
    let _ = POOL.set(pool);
    Ok(())
}

/// Obtiene una referencia estática al pool global de SQLite ya inicializado.
///
/// # Retorno
///
/// Referencia `'static` al `SqlitePool` compartido.
///
/// # Errores
///
/// Devuelve error con el mensaje `"db no inicializada"` si se invoca antes de
/// que `init` haya finalizado con éxito.
///
/// # Casos límite
///
/// - Es seguro invocarla desde múltiples tareas asíncronas concurrentes.
pub async fn pool() -> Result<&'static SqlitePool> {
    POOL.get()
        .ok_or_else(|| anyhow::anyhow!("db no inicializada"))
}

#[cfg(test)]
pub async fn test_pool() -> SqlitePool {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            SqliteConnectOptions::from_str("sqlite::memory:")
                .expect("valid in-memory url")
                .foreign_keys(true),
        )
        .await
        .expect("in-memory pool");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("migrations apply");
    pool
}
