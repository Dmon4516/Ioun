//! Comandos Tauri y lógica de dominio para la gestión de la biblioteca.
//!
//! Este módulo centraliza:
//! - El árbol de carpetas (`folders`), sus relaciones con documentos
//!   (`folder_docs`) y el ordenamiento de la raíz y de cada carpeta.
//! - La sincronización incremental de carpetas vinculadas (`synced`) con
//!   control de concurrencia, throttle, cancelación y re-pases con
//!   enfriamiento.
//! - La identidad de archivos en disco (dispositivo e inodo en Unix) para
//!   detectar movimientos y renombres externos, fusionando duplicados ante
//!   colisiones de ruta.
//! - El registro de rutas ignoradas (`ignored_synced_paths`) y los snapshots
//!   de papelera al eliminar carpetas o quitar documentos de la biblioteca.
//! - La exportación e importación completa de la biblioteca en formato JSON
//!   versionado, con validación topológica de la jerarquía de carpetas.

use crate::db::{
    self,
    models::{FolderRecord, LibrarySnapshot},
};
use crate::ids::new_id;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use tauri::Emitter;
use tauri_plugin_dialog::DialogExt;

/// Cerrojo global que serializa las ejecuciones de sincronización contra SQLite.
static SYNC_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
/// Instante de inicio del último pase de sincronización (manual, watcher o dirty).
static LAST_SYNC_AT: tokio::sync::Mutex<Option<std::time::Instant>> =
    tokio::sync::Mutex::const_new(None);
/// Indica si llegaron eventos mientras otro sync mantenía `SYNC_LOCK`.
static SYNC_DIRTY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Intervalo mínimo en milisegundos entre dos sincronizaciones iniciadas por el watcher.
const MIN_SYNC_INTERVAL_MS: u64 = 1000;
/// Pausa entre un sync que terminó con el flag `SYNC_DIRTY` y el re-pase, para
/// no encadenar escaneos completos sin descanso.
const SYNC_RERUN_COOLDOWN_MS: u64 = 2000;

/// Fila de `folders` tal como se guarda en un snapshot de papelera.
///
/// Orden de columnas: `id`, `parent_id`, `name`, `kind`, `path`, `expanded`,
/// `position` y `created_at`.
type FolderSnapshotRow = (
    String,
    Option<String>,
    String,
    String,
    Option<String>,
    bool,
    i64,
    i64,
);

/// Fila completa de `documents` tal como se guarda en un snapshot de papelera.
///
/// Incluye `category_ids` serializado como arreglo JSON para preservar
/// asignaciones múltiples al restaurar una carpeta eliminada.
#[derive(sqlx::FromRow)]
struct DocumentSnapshotRow {
    id: String,
    path: String,
    title: String,
    kind: String,
    pages: i64,
    size_bytes: Option<i64>,
    hash: Option<String>,
    category_id: Option<String>,
    category_ids: Option<String>,
    last_page: i64,
    last_zoom: f64,
    last_opened: Option<i64>,
    in_recent: bool,
    in_library: bool,
    created_at: i64,
    view_json: String,
    view_state: String,
    position: i64,
}

/// Determina el tipo lógico de documento a partir de la extensión de `path`.
///
/// # Parámetros
/// - `path`: Ruta absoluta o relativa del archivo.
///
/// # Retorno
/// Cadena estática con el tipo: `"markdown"`, `"typst"`, `"epub"` o `"pdf"`.
///
/// # Casos límite
/// - Comparación insensible a mayúsculas (`MD`, `Markdown`, `TYP`, `EPUB`).
/// - Rutas sin extensión, con extensión no UTF-8 o desconocida recaen en `"pdf"`.
fn kind_from_extension(path: &str) -> &'static str {
    match std::path::Path::new(path)
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("md") | Some("markdown") => "markdown",
        Some("typ") => "typst",
        Some("epub") => "epub",
        _ => "pdf",
    }
}

/// Obtiene la marca de tiempo actual en milisegundos desde la época Unix.
///
/// # Retorno
/// Milisegundos transcurridos desde `UNIX_EPOCH`, o `0` si el reloj del sistema
/// devuelve un valor anterior a la época.
fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Escapa los caracteres especiales de `LIKE` en SQLite usando `\` como escape.
///
/// # Parámetros
/// - `path`: Prefijo de ruta literal que se usará en una cláusula `LIKE ... ESCAPE '\\'`.
///
/// # Retorno
/// Cadena segura para usar como prefijo literal en `LIKE`.
///
/// # Casos límite
/// - Escapa primero `\` para no duplicar los escapes introducidos para `%` y `_`.
/// - No elimina la insensibilidad a mayúsculas de SQLite `LIKE`; quien llama
///   debe confirmar la pertenencia exacta en Rust (por ejemplo con `starts_with`
///   o `strip_prefix`).
fn like_prefix(path: &str) -> String {
    path.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

// ─────────────────────────────────────────────────────────────────────────────
// Sync de carpetas vinculadas
// ─────────────────────────────────────────────────────────────────────────────

/// El sync se puede cancelar: se consulta entre raíces y cada cierto número de
/// directorios, así que la transacción en curso termina pero no se empieza otra.
static SYNC_CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Impide que el watcher, el polling o un re-pase sucio inicien otro sync
/// después de que el usuario lo haya cancelado.
static SYNC_PAUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Cada cuántos elementos se comprueba la cancelación dentro de una raíz.
const SYNC_CANCEL_CHECK_EVERY: usize = 64;

/// Consulta si se ha solicitado la cancelación del sync en curso.
///
/// # Retorno
/// `true` si el flag `SYNC_CANCEL` está activo con ordenamiento `SeqCst`.
fn sync_cancelled() -> bool {
    SYNC_CANCEL.load(std::sync::atomic::Ordering::SeqCst)
}

/// Consulta si la sincronización automática permanece pausada tras una cancelación.
///
/// # Retorno
/// `true` si el flag `SYNC_PAUSED` está activo con ordenamiento `SeqCst`.
fn sync_paused() -> bool {
    SYNC_PAUSED.load(std::sync::atomic::Ordering::SeqCst)
}

/// Carga útil de progreso del sync emitida hacia la UI en el evento `sync-progress`.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SyncProgress {
    /// Fase actual (`"scan"`, `"done"` o `"error"`).
    phase: &'static str,
    /// Ruta de la raíz que se está escaneando, si aplica.
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    /// Mensaje de error cuando `phase` es `"error"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
    /// Indica si la base de datos cambió durante la sincronización.
    #[serde(skip_serializing_if = "Option::is_none")]
    changed: Option<bool>,
}

/// Emite un evento `sync-progress` hacia el frontend ignorando errores de envío.
///
/// # Parámetros
/// - `app`: Manejador de la aplicación Tauri.
/// - `progress`: Estado de progreso serializable.
fn emit_sync_progress(app: &tauri::AppHandle, progress: SyncProgress) {
    let _ = app.emit("sync-progress", progress);
}

/// Ejecuta una sincronización completa de carpetas vinculadas aplicando throttle.
///
/// # Parámetros
/// - `app`: Manejador de la aplicación Tauri para emitir progreso.
///
/// # Retorno
/// `Ok(true)` si se aplicaron cambios en la base de datos, `Ok(false)` si no
/// hubo cambios, si el sync está pausado, si está en cooldown o si otro sync ya
/// posee `SYNC_LOCK`.
///
/// # Errores
/// Propaga errores de acceso al pool o de sincronización de raíces.
pub async fn sync_synced_folders_throttled(app: &tauri::AppHandle) -> Result<bool, String> {
    sync_throttled(app, None).await
}

/// Variante del watcher: solo se resincronizan las raíces afectadas por las
/// rutas cambiadas. Evita reescanear carpetas grandes ajenas al cambio (la
/// causa de que una carpeta «ya cargada» se estuviera sincronizando sin parar).
///
/// # Parámetros
/// - `app`: Manejador de la aplicación Tauri para emitir progreso.
/// - `paths`: Lista de rutas reportadas como modificadas por el watcher.
///
/// # Retorno
/// `Ok(true)` si alguna raíz afectada cambió la biblioteca; `Ok(false)` en caso
/// contrario o cuando la ejecución se omite por pausa, throttle o bloqueo.
///
/// # Errores
/// Propaga errores de acceso a la base de datos o al sincronizar las raíces.
pub async fn sync_synced_folders_for_paths(
    app: &tauri::AppHandle,
    paths: &[std::path::PathBuf],
) -> Result<bool, String> {
    sync_throttled(app, Some(paths)).await
}

/// Implementación compartida de sincronización con pausa, throttle y `try_lock`.
///
/// # Parámetros
/// - `app`: Manejador de la aplicación Tauri.
/// - `paths`: Subconjunto de rutas modificadas (`Some`) o escaneo total (`None`).
///
/// # Retorno
/// `Ok(true)` si la sincronización produjo cambios persistidos, `Ok(false)` si
/// se omitió o no hubo diferencias.
///
/// # Errores
/// Propaga cualquier error producido por `sync_synced_folders_inner`.
///
/// # Casos
/// - Si `SYNC_PAUSED` está activo, retorna inmediatamente sin tocar `LAST_SYNC_AT`.
/// - Si no ha transcurrido `MIN_SYNC_INTERVAL_MS` desde el último intento, omite
///   el pase.
/// - Si `SYNC_LOCK` ya está ocupado, marca `SYNC_DIRTY = true` para programar un
///   re-pase diferido al liberar el cerrojo en lugar de bloquear al watcher.
/// - Al finalizar el pase, programa un posible re-pase dirty y emite el evento
///   final (`done` o `error`).
async fn sync_throttled(
    app: &tauri::AppHandle,
    paths: Option<&[std::path::PathBuf]>,
) -> Result<bool, String> {
    if sync_paused() {
        return Ok(false);
    }
    // Se actualiza la marca de tiempo antes de intentar adquirir SYNC_LOCK para
    // evitar ráfagas repetidas mientras vence MIN_SYNC_INTERVAL_MS.
    let mut last_sync_at = LAST_SYNC_AT.lock().await;
    let now = std::time::Instant::now();
    if last_sync_at.is_some_and(|last| {
        now.duration_since(last) < std::time::Duration::from_millis(MIN_SYNC_INTERVAL_MS)
    }) {
        return Ok(false);
    }
    *last_sync_at = Some(now);
    drop(last_sync_at);

    // try_lock: si otro sync está corriendo (típicamente uno disparado por el
    // comando manual), no bloqueamos el hilo del watcher. Marcamos el flag y
    // volvemos; el sync activo hará un pase extra al terminar.
    match SYNC_LOCK.try_lock() {
        Ok(guard) => {
            let result = sync_synced_folders_inner(app, paths).await;
            drop(guard);
            schedule_dirty_rerun(app);
            emit_sync_result(app, &result);
            result
        }
        Err(_) => {
            SYNC_DIRTY.store(true, std::sync::atomic::Ordering::SeqCst);
            Ok(false)
        }
    }
}

/// Re-pase por `SYNC_DIRTY`, con enfriamiento.
///
/// Si durante un sync siguen llegando eventos del watcher, encadenar otro
/// escaneo completo inmediatamente dejaba la biblioteca escaneando sin descanso
/// en carpetas con actividad continua (p. ej. iCloud Drive). Se espera un
/// enfriamiento y se hace **un solo** pase completo: los eventos que lleguen
/// durante ese pase volverán a marcar el flag y provocarán otro re-pase, pero
/// siempre espaciado por el enfriamiento.
///
/// # Parámetros
/// - `app`: Manejador de la aplicación Tauri clonado para la tarea en segundo plano.
///
/// # Casos límite
/// - Si `SYNC_PAUSED` está activo o `SYNC_DIRTY` ya era `false`, no agenda nada.
/// - Revalida `sync_paused()` tras el `sleep` porque el usuario pudo cancelar
///   durante el periodo de enfriamiento.
fn schedule_dirty_rerun(app: &tauri::AppHandle) {
    if sync_paused() || !SYNC_DIRTY.swap(false, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(SYNC_RERUN_COOLDOWN_MS)).await;
        if sync_paused() {
            return;
        }
        let _ = sync_synced_folders_force(&handle).await;
    });
}

/// Ejecuta una sincronización completa esperando a adquirir `SYNC_LOCK`.
///
/// # Parámetros
/// - `app`: Manejador de la aplicación Tauri para emitir eventos de progreso.
///
/// # Retorno
/// `Ok(true)` si hubo cambios en la base de datos, `Ok(false)` si el sync está
/// pausado o no se detectaron diferencias.
///
/// # Errores
/// Propaga errores devueltos por `sync_synced_folders_inner`.
///
/// # Casos
/// - Actualiza `LAST_SYNC_AT` bajo bloqueo para que el watcher respete el
///   enfriamiento inmediatamente después de un pase forzado.
async fn sync_synced_folders_force(app: &tauri::AppHandle) -> Result<bool, String> {
    if sync_paused() {
        return Ok(false);
    }
    let _guard = SYNC_LOCK.lock().await;
    // El reloj del throttle se mueve también aquí: un pase forzado (el comando
    // manual o el re-pase por `SYNC_DIRTY`) ya ha hecho el trabajo, así que el
    // watcher no tiene por qué volver a escanear en el mismo segundo.
    *LAST_SYNC_AT.lock().await = Some(std::time::Instant::now());
    let result = sync_synced_folders_inner(app, None).await;
    emit_sync_result(app, &result);
    result
}

/// Traduce el resultado final de un sync a un evento `sync-progress` de cierre.
///
/// # Parámetros
/// - `app`: Manejador de la aplicación Tauri.
/// - `result`: Resultado booleano (`changed`) o mensaje de error del sync.
fn emit_sync_result(app: &tauri::AppHandle, result: &Result<bool, String>) {
    match result {
        Ok(changed) => emit_sync_progress(
            app,
            SyncProgress {
                phase: "done",
                path: None,
                message: None,
                changed: Some(*changed),
            },
        ),
        Err(error) => emit_sync_progress(
            app,
            SyncProgress {
                phase: "error",
                path: None,
                message: Some(error.clone()),
                changed: None,
            },
        ),
    }
}

/// Arranca el sync y vuelve enseguida: con miles de archivos el `invoke` se
/// quedaba esperando y la app parecía colgada. El progreso llega por
/// `sync-progress` y la cancelación por `cancel_sync`.
///
/// # Parámetros
/// - `app`: Manejador de la aplicación Tauri.
///
/// # Retorno
/// `Ok(())` una vez despachada la tarea en segundo plano.
///
/// # Errores
/// No devuelve errores directos de escaneo; los fallos se registran en consola
/// y se notifican al frontend mediante el evento `sync-progress` (`phase = "error"`).
///
/// # Casos
/// - Actúa también como reanudación explícita: limpia `SYNC_PAUSED` y
///   `SYNC_CANCEL` y emite `sync-paused` con valor `false`.
#[tauri::command]
pub async fn sync_synced_folders(app: tauri::AppHandle) -> Result<(), String> {
    // Este comando es también la acción explícita de reanudar.
    SYNC_PAUSED.store(false, std::sync::atomic::Ordering::SeqCst);
    SYNC_CANCEL.store(false, std::sync::atomic::Ordering::SeqCst);
    if let Err(error) = app.emit("sync-paused", false) {
        eprintln!("[library] No se pudo emitir sync-paused: {error}");
    }
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = sync_synced_folders_force(&handle).await {
            eprintln!("[library] El sync falló: {error}");
        }
    });
    Ok(())
}

/// Solicita cancelar el sync en curso y pausa futuras sincronizaciones automáticas.
///
/// # Parámetros
/// - `app`: Manejador de la aplicación Tauri para emitir `sync-paused`.
///
/// # Retorno
/// Siempre `Ok(())`.
///
/// # Casos
/// - La transacción en curso concluye de forma segura antes de detener el bucle.
/// - El estado pausado persiste hasta que se invoque `sync_synced_folders`.
#[tauri::command]
pub async fn cancel_sync(app: tauri::AppHandle) -> Result<(), String> {
    SYNC_PAUSED.store(true, std::sync::atomic::Ordering::SeqCst);
    SYNC_CANCEL.store(true, std::sync::atomic::Ordering::SeqCst);
    if let Err(error) = app.emit("sync-paused", true) {
        eprintln!("[library] No se pudo emitir sync-paused: {error}");
    }
    Ok(())
}

/// Devuelve si la sincronización automática se encuentra actualmente pausada.
///
/// # Retorno
/// `Ok(true)` si `SYNC_PAUSED` está activo, `Ok(false)` en caso contrario.
#[tauri::command]
pub async fn is_sync_paused() -> Result<bool, String> {
    Ok(sync_paused())
}

/// Obtiene el pool global de SQLite y delega la sincronización en `sync_synced_folders_with_pool`.
///
/// # Parámetros
/// - `app`: Manejador de la aplicación Tauri.
/// - `paths`: Rutas cambiadas para acotar raíces, o `None` para escaneo completo.
///
/// # Retorno
/// `Ok(true)` si hubo modificaciones en la base de datos.
///
/// # Errores
/// Devuelve el error de inicialización del pool o el propagado por la sincronización.
async fn sync_synced_folders_inner(
    app: &tauri::AppHandle,
    paths: Option<&[std::path::PathBuf]>,
) -> Result<bool, String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    sync_synced_folders_with_pool(pool, Some(app), paths).await
}

/// Ejecuta la sincronización sobre un `SqlitePool` explícito.
///
/// # Parámetros
/// - `pool`: Pool de conexiones SQLite.
/// - `app`: Manejador opcional de Tauri (es `None` en pruebas sin UI).
/// - `paths`: Rutas afectadas (`Some`) o `None` para sincronizar todas las raíces.
///
/// # Retorno
/// `Ok(true)` si se realizaron cambios, `Ok(false)` si el sync está pausado o no
/// hubo diferencias.
///
/// # Errores
/// Propaga errores SQL o de lectura de raíces.
///
/// # Casos
/// - Reinicia `SYNC_CANCEL` al comenzar para que una cancelación previa no
///   bloquee indefinidamente los escaneos posteriores del watcher o polling.
async fn sync_synced_folders_with_pool(
    pool: &sqlx::SqlitePool,
    app: Option<&tauri::AppHandle>,
    paths: Option<&[std::path::PathBuf]>,
) -> Result<bool, String> {
    if sync_paused() {
        return Ok(false);
    }
    // Cada sync empieza con el flag limpio: la cancelación afecta al sync en
    // curso, no a todos los siguientes. Se limpia aquí y no en el comando
    // porque los syncs del watcher, el poll periódico y el re-pase por
    // `SYNC_DIRTY` entran por este camino, y si no se limpiara, cancelar una vez
    // los dejaba a todos saliendo al instante hasta reiniciar la app.
    SYNC_CANCEL.store(false, std::sync::atomic::Ordering::SeqCst);
    match paths {
        Some(paths) => sync_roots_containing(pool, app, paths).await,
        None => sync_all_roots(pool, app).await,
    }
}

/// Emite progreso de sincronización únicamente cuando existe un `AppHandle`.
///
/// # Parámetros
/// - `app`: Manejador opcional de Tauri.
/// - `progress`: Carga útil del evento `sync-progress`.
fn report(app: Option<&tauri::AppHandle>, progress: SyncProgress) {
    if let Some(app) = app {
        emit_sync_progress(app, progress);
    }
}

/// Sincroniza todas las raíces vinculadas. Del `AppHandle` solo hace falta para
/// emitir el progreso, así que los tests la llaman con `None` sobre un árbol
/// temporal y un pool en memoria.
///
/// Cada raíz se escribe en **una sola transacción** (`sync_root`): SQLite
/// serializa las escrituras, así que una transacción por archivo multiplicaba
/// por seis los commits de una biblioteca grande.
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
/// - `app`: Manejador opcional de Tauri para emitir progreso.
///
/// # Retorno
/// `Ok(true)` si al menos una raíz modificó la base de datos.
///
/// # Errores
/// Propaga errores al consultar raíces o al sincronizar alguna de ellas.
///
/// # Casos
/// - Comprueba `sync_cancelled()` entre raíces para detener el bucle sin
///   comenzar transacciones adicionales.
async fn sync_all_roots(
    pool: &sqlx::SqlitePool,
    app: Option<&tauri::AppHandle>,
) -> Result<bool, String> {
    let (roots, ignored_paths) = synced_roots(pool).await?;
    let mut changed = false;
    for (root_id, folder_path) in roots {
        if sync_cancelled() {
            break;
        }
        changed |= sync_one_root(pool, app, &root_id, &folder_path, &ignored_paths).await?;
    }
    Ok(changed)
}

/// Sincroniza únicamente las raíces que contienen alguno de los `changed_paths`.
///
/// El watcher sabe qué rutas cambiaron: volver a escanear todas las raíces (y en
/// especial una carpeta grande ya cargada) por un cambio en otra era la causa de
/// que la biblioteca se resincronizara sin parar en carpetas con actividad
/// continua (p. ej. iCloud Drive).
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
/// - `app`: Manejador opcional de Tauri para emitir progreso.
/// - `changed_paths`: Rutas notificadas como modificadas por el watcher.
///
/// # Retorno
/// `Ok(true)` si alguna raíz cambió o se desvinculó por volverse inaccesible.
///
/// # Errores
/// Propaga errores de consulta o de actualización en SQLite.
///
/// # Casos límite
/// - Si `changed_paths` está vacío, delega en un escaneo completo (`sync_all_roots`).
/// - Si una raíz no puede canonicalizarse (desapareció o perdió permisos),
///   elimina su subárbol con `remove_root_subtree` igual que en el sync completo.
/// - Si una ruta modificada no puede canonicalizarse (p. ej. fue borrada), usa
///   la ruta original para comprobar `starts_with` contra la raíz canónica.
async fn sync_roots_containing(
    pool: &sqlx::SqlitePool,
    app: Option<&tauri::AppHandle>,
    changed_paths: &[std::path::PathBuf],
) -> Result<bool, String> {
    if changed_paths.is_empty() {
        return sync_all_roots(pool, app).await;
    }
    let (roots, ignored_paths) = synced_roots(pool).await?;
    let mut changed = false;
    for (root_id, folder_path) in roots {
        if sync_cancelled() {
            break;
        }
        let Ok(root_path) = std::fs::canonicalize(&folder_path) else {
            // Raíz inaccesible: se desvincula igual que en el sync completo.
            remove_root_subtree(pool, &root_id).await?;
            changed = true;
            continue;
        };
        let affected = changed_paths.iter().any(|changed| {
            let canonical = std::fs::canonicalize(changed).unwrap_or_else(|_| changed.clone());
            canonical.starts_with(&root_path)
        });
        if !affected {
            continue;
        }
        changed |= sync_one_root(pool, app, &root_id, &folder_path, &ignored_paths).await?;
    }
    Ok(changed)
}

/// Raíces sincronizadas y rutas ignoradas, para un pase de sync.
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
///
/// # Retorno
/// Tupla con la lista de pares `(root_id, folder_path)` de carpetas raíz
/// sincronizadas y el conjunto de `PathBuf` registrados en `ignored_synced_paths`.
///
/// # Errores
/// Devuelve un error si falla cualquiera de las dos consultas `SELECT`.
async fn synced_roots(
    pool: &sqlx::SqlitePool,
) -> Result<(Vec<(String, String)>, Vec<std::path::PathBuf>), String> {
    let roots: Vec<(String, String)> = sqlx::query_as(
        "SELECT id, path FROM folders WHERE kind = 'synced' AND parent_id IS NULL AND path IS NOT NULL",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;
    let ignored_paths: Vec<std::path::PathBuf> =
        sqlx::query_scalar::<_, String>("SELECT path FROM ignored_synced_paths")
            .fetch_all(pool)
            .await
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(std::path::PathBuf::from)
            .collect();
    Ok((roots, ignored_paths))
}

/// Sincroniza una única raíz. Comparte el cuerpo entre el pase completo y el
/// pase acotado a las rutas que cambió el watcher.
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
/// - `app`: Manejador opcional de Tauri para emitir la fase `"scan"`.
/// - `root_id`: Identificador de la carpeta raíz sincronizada en `folders`.
/// - `folder_path`: Ruta en disco guardada en la fila de la raíz.
/// - `ignored_paths`: Lista de rutas excluidas del recorrido.
///
/// # Retorno
/// `Ok(true)` si hubo cambios persistidos o si la raíz se eliminó por ser
/// inaccesible; `Ok(false)` si la lectura del árbol falló o no hubo diferencias.
///
/// # Errores
/// Propaga errores SQL ocurridos al desvincular la raíz o al ejecutar `sync_root`.
///
/// # Casos
/// - El recorrido de disco se ejecuta en `spawn_blocking` para no bloquear el
///   runtime asíncrono.
/// - La propia raíz nunca se filtra por `ignored_paths`.
/// - Los directorios se ordenan por profundidad (`components().count()`) para
///   garantizar que cada padre exista antes que sus hijos en `sync_root`.
async fn sync_one_root(
    pool: &sqlx::SqlitePool,
    app: Option<&tauri::AppHandle>,
    root_id: &str,
    folder_path: &str,
    ignored_paths: &[std::path::PathBuf],
) -> Result<bool, String> {
    report(
        app,
        SyncProgress {
            phase: "scan",
            path: Some(folder_path.to_string()),
            message: None,
            changed: None,
        },
    );
    let root_path = match std::fs::canonicalize(folder_path) {
        Ok(path) => path,
        Err(error) => {
            eprintln!(
                "[library] No se puede acceder a la carpeta vinculada {folder_path}: {error}"
            );
            // La raíz ya no existe o no es accesible. Desvincular sus
            // documentos y eliminar el subárbol de carpetas para que no
            // queden fantasmas.
            remove_root_subtree(pool, root_id).await?;
            return Ok(true);
        }
    };
    let scan_root = root_path.clone();
    let (mut directories, mut files_by_directory) =
        match tokio::task::spawn_blocking(move || collect_folder_contents(&scan_root)).await {
            Ok(Ok(contents)) => contents,
            Ok(Err(error)) => {
                eprintln!(
                    "[library] No se pudo leer la carpeta sincronizada {folder_path}: {error}"
                );
                return Ok(false);
            }
            Err(error) => {
                eprintln!("[library] Falló la lectura de la carpeta sincronizada: {error}");
                return Ok(false);
            }
        };
    // La raíz vinculada no se filtra nunca: es el ancla del recorrido y, si su
    // propia ruta quedara marcada como ignorada (una fila obsoleta, o el borrado
    // de la carpeta antes de restaurarla), el sync daría por inexistente todo su
    // subárbol y lo borraría de la biblioteca.
    directories
        .retain(|directory| directory == &root_path || !is_ignored_path(directory, ignored_paths));
    files_by_directory.retain(|directory, files| {
        let directory_path = std::path::Path::new(directory);
        if is_ignored_path(directory_path, ignored_paths) {
            return false;
        }
        files.retain(|file| !is_ignored_path(std::path::Path::new(file), ignored_paths));
        !files.is_empty()
    });
    // Los padres se procesan antes que los hijos.
    directories.sort_by_key(|path| path.components().count());

    sync_root(pool, root_id, &root_path, &directories, &files_by_directory).await
}

/// Desvincula los documentos de un subárbol de carpetas y lo elimina en una transacción.
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
/// - `root_id`: Identificador de la carpeta raíz que se va a eliminar.
///
/// # Retorno
/// `Ok(())` cuando las relaciones, los documentos huérfanos y el subárbol han
/// sido actualizados y confirmados.
///
/// # Errores
/// Devuelve un error si falla alguna operación SQL o el commit de la transacción.
///
/// # Casos
/// - Borra primero `folder_docs` y después invoca `detach_documents`, de modo
///   que solo salen de la biblioteca los documentos que ya no pertenecen a
///   ninguna otra carpeta.
/// - Elimina las carpetas en orden inverso al recorrido recursivo (hojas antes
///   que padres) para respetar las restricciones de integridad.
async fn remove_root_subtree(pool: &sqlx::SqlitePool, root_id: &str) -> Result<(), String> {
    let mut transaction = pool.begin().await.map_err(|e| e.to_string())?;
    let child_folders = folder_subtree(&mut transaction, root_id).await?;
    let mut affected_docs = std::collections::HashSet::new();
    for folder in &child_folders {
        let docs: Vec<String> =
            sqlx::query_scalar("SELECT doc_id FROM folder_docs WHERE folder_id = ?")
                .bind(folder)
                .fetch_all(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;
        affected_docs.extend(docs);
    }
    for folder in &child_folders {
        sqlx::query("DELETE FROM folder_docs WHERE folder_id = ?")
            .bind(folder)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
    }
    // Después de borrar los vínculos: `detach_documents` solo suelta los
    // documentos que ya no estén en ninguna carpeta.
    detach_documents(&mut transaction, &affected_docs).await?;
    for folder in child_folders.iter().rev() {
        sqlx::query("DELETE FROM folders WHERE id = ?")
            .bind(folder)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
    }
    transaction.commit().await.map_err(|e| e.to_string())
}

/// Obtiene el identificador de una carpeta y de todo su subárbol descendiente.
///
/// # Parámetros
/// - `conn`: Conexión o transacción SQLite activa.
/// - `folder_id`: Identificador de la carpeta raíz del subárbol.
///
/// # Retorno
/// Lista de IDs comenzando por `folder_id` seguida de sus descendientes en
/// orden de expansión del CTE recursivo.
///
/// # Errores
/// Propaga errores SQL del `WITH RECURSIVE`.
async fn folder_subtree(
    conn: &mut sqlx::SqliteConnection,
    folder_id: &str,
) -> Result<Vec<String>, String> {
    sqlx::query_scalar(
        "WITH RECURSIVE folder_tree(id) AS ( \
           SELECT id FROM folders WHERE id = ? \
           UNION ALL \
           SELECT child.id FROM folders child \
           JOIN folder_tree parent ON child.parent_id = parent.id \
         ) \
         SELECT id FROM folder_tree",
    )
    .bind(folder_id)
    .fetch_all(conn)
    .await
    .map_err(|e| e.to_string())
}

/// Saca del índice de la biblioteca los documentos indicados, respetando los que
/// sigan vinculados a otra carpeta.
///
/// # Parámetros
/// - `conn`: Conexión o transacción SQLite activa.
/// - `doc_ids`: Conjunto de identificadores de documentos candidatos.
///
/// # Retorno
/// `Ok(())` al procesar todos los identificadores.
///
/// # Errores
/// Propaga errores SQL al ejecutar el `UPDATE` condicional.
async fn detach_documents(
    conn: &mut sqlx::SqliteConnection,
    doc_ids: &std::collections::HashSet<String>,
) -> Result<(), String> {
    for doc_id in doc_ids {
        sqlx::query(
            "UPDATE documents SET in_library = 0 WHERE id = ? \
             AND NOT EXISTS (SELECT 1 FROM folder_docs WHERE doc_id = ?)",
        )
        .bind(doc_id)
        .bind(doc_id)
        .execute(&mut *conn)
        .await
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Sincroniza una raíz completa dentro de **una única transacción**.
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
/// - `root_id`: Identificador de la carpeta raíz sincronizada.
/// - `root_path`: Ruta canónica de la raíz en disco.
/// - `directories`: Directorios hallados en disco, ordenados por profundidad.
/// - `files_by_directory`: Mapa de ruta de directorio a rutas de archivos PDF.
///
/// # Retorno
/// `Ok(true)` si se crearon, actualizaron o eliminaron carpetas o vínculos;
/// `Ok(false)` si el estado en SQLite ya coincidía con el disco.
///
/// # Errores
/// Propaga errores de lectura de archivos pendientes, inconsistencias de
/// jerarquía (padre faltante) o fallos SQL / commit.
///
/// # Casos
/// - Resuelve `collect_pending_files` (incluido el conteo de páginas de PDFs)
///   antes de abrir la transacción para no retener el lock de escritura.
/// - Detecta subcarpetas nuevas, renombradas o movidas dentro del árbol.
/// - Si `sync_cancelled()` se activa a mitad del recorrido, omite la poda de
///   carpetas obsoletas para no borrar entradas válidas por un escaneo parcial.
async fn sync_root(
    pool: &sqlx::SqlitePool,
    root_id: &str,
    root_path: &std::path::Path,
    directories: &[std::path::PathBuf],
    files_by_directory: &std::collections::HashMap<String, Vec<String>>,
) -> Result<bool, String> {
    let root = root_path.to_string_lossy().into_owned();
    // Contar páginas parsea el PDF entero. Se resuelve antes de abrir la
    // transacción para no retener el bloqueo de escritura de SQLite mientras se
    // leen cientos de PDFs.
    let pending = collect_pending_files(pool, directories, files_by_directory).await?;

    let mut transaction = pool.begin().await.map_err(|e| e.to_string())?;
    let mut cancelled = false;
    let mut changed = false;
    let mut folder_ids = std::collections::HashMap::from([(root.clone(), root_id.to_string())]);
    let mut all_synced_paths: std::collections::HashSet<String> =
        std::collections::HashSet::from([root.clone()]);

    // Una sola pasada por `directories` para las dos tareas: crear la carpeta de
    // cada directorio y conciliar sus documentos. `directories` viene ordenado
    // por profundidad, así que cuando toca un directorio su carpeta superior ya
    // tiene id asignado.
    for (index, directory) in directories.iter().enumerate() {
        if index % SYNC_CANCEL_CHECK_EVERY == 0 && sync_cancelled() {
            cancelled = true;
            break;
        }
        let directory_path = directory.to_string_lossy().into_owned();

        // 1. Subcarpetas nuevas, renombradas o movidas de sitio. La raíz no se
        //    toca: es la fila que se está sincronizando.
        if directory != root_path {
            all_synced_paths.insert(directory_path.clone());

            let existing: Option<(String, Option<String>, String)> = sqlx::query_as(
                "SELECT id, parent_id, name FROM folders WHERE kind = 'synced' AND path = ?",
            )
            .bind(&directory_path)
            .fetch_optional(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;

            let parent_path = directory
                .parent()
                .ok_or("La ruta de subcarpeta no tiene padre")?;
            let parent = parent_path.to_string_lossy().into_owned();
            let parent_id = folder_ids
                .get(&parent)
                .ok_or("No se encontró la carpeta superior sincronizada")?
                .clone();
            let name = directory
                .file_name()
                .and_then(std::ffi::OsStr::to_str)
                .unwrap_or("Carpeta")
                .to_string();

            match existing {
                // Si la carpeta ya existía pero cambió de padre o de nombre,
                // actualizarla. Esto cubre el caso de mover una subcarpeta
                // dentro del árbol sincronizado.
                Some((id, old_parent, old_name)) => {
                    if old_parent.as_deref() != Some(parent_id.as_str()) || old_name != name {
                        sqlx::query("UPDATE folders SET parent_id = ?, name = ? WHERE id = ?")
                            .bind(&parent_id)
                            .bind(&name)
                            .bind(&id)
                            .execute(&mut *transaction)
                            .await
                            .map_err(|e| e.to_string())?;
                        changed = true;
                    }
                    folder_ids.insert(directory_path.clone(), id);
                }
                None => {
                    let record = add_folder_inner(
                        &mut transaction,
                        name,
                        "synced".into(),
                        Some(parent_id),
                        Some(directory_path.clone()),
                        false,
                    )
                    .await?;
                    folder_ids.insert(directory_path.clone(), record.id);
                    changed = true;
                }
            }
        }

        // 2. Documentos del directorio: añadir los nuevos o modificados y
        //    desvincular los que ya no están en disco.
        let folder_id = folder_ids
            .get(&directory_path)
            .ok_or("No se encontró el destino de sincronización")?
            .clone();
        let expected: std::collections::HashSet<&String> = files_by_directory
            .get(&directory_path)
            .map(|files| files.iter().collect())
            .unwrap_or_default();

        for (file_index, file) in pending
            .get(&directory_path)
            .into_iter()
            .flatten()
            .enumerate()
        {
            if file_index.is_multiple_of(SYNC_CANCEL_CHECK_EVERY) && sync_cancelled() {
                cancelled = true;
                break;
            }
            changed |= apply_pending_file(&mut transaction, &folder_id, file).await?;
        }
        if cancelled {
            break;
        }

        let existing: Vec<(String, String)> = sqlx::query_as(
            "SELECT documents.id, documents.path FROM folder_docs \
             JOIN documents ON documents.id = folder_docs.doc_id \
             WHERE folder_docs.folder_id = ?",
        )
        .bind(&folder_id)
        .fetch_all(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
        // Desvincular únicamente documentos que ya no aparecen en el listado en
        // disco para este directorio; los vínculos en otras carpetas se respetan.
        for (doc_id, path) in existing {
            if expected.contains(&path) {
                continue;
            }
            detach_synced_document(&mut transaction, &folder_id, &doc_id).await?;
            changed = true;
        }
    }

    // 3. Carpetas del árbol sincronizado que ya no existen en disco. Con el sync
    //    cancelado a medias no se toca nada: `all_synced_paths` estaría
    //    incompleto y borraríamos carpetas que sí existen.
    let stale_for_root: Vec<(String, String)> = if cancelled {
        Vec::new()
    } else {
        // Prefiltro en SQL: el `LIKE` es un superconjunto de `starts_with`, así
        // que puede traer de más pero nunca de menos, y evita materializar las
        // carpetas de todas las raíces en cada sync.
        let candidates: Vec<(String, String)> = sqlx::query_as(
            "SELECT id, path FROM folders WHERE kind = 'synced' AND parent_id IS NOT NULL \
             AND path IS NOT NULL AND path LIKE ? || '%' ESCAPE '\\'",
        )
        .bind(like_prefix(&root))
        .fetch_all(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
        candidates
            .into_iter()
            .filter(|(_, path)| {
                std::path::Path::new(path).starts_with(root_path)
                    && !all_synced_paths.contains(path)
            })
            .collect()
    };
    if !stale_for_root.is_empty() {
        let mut affected_docs = std::collections::HashSet::new();
        for (id, _) in &stale_for_root {
            let child_docs: Vec<String> =
                sqlx::query_scalar("SELECT doc_id FROM folder_docs WHERE folder_id = ?")
                    .bind(id)
                    .fetch_all(&mut *transaction)
                    .await
                    .map_err(|e| e.to_string())?;
            affected_docs.extend(child_docs);
            sqlx::query("DELETE FROM folder_docs WHERE folder_id = ?")
                .bind(id)
                .execute(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;
        }
        detach_documents(&mut transaction, &affected_docs).await?;
        for (id, _) in &stale_for_root {
            sqlx::query("DELETE FROM folders WHERE id = ?")
                .bind(id)
                .execute(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;
        }
        changed = true;
    }

    transaction.commit().await.map_err(|e| e.to_string())?;
    Ok(changed)
}

/// Un archivo que hay que añadir o actualizar, con el recuento de páginas ya
/// resuelto.
struct PendingFile {
    /// Ruta absoluta canónica del archivo en disco.
    path: String,
    /// Tamaño del archivo en bytes.
    size: i64,
    /// Última fecha de modificación en milisegundos desde `UNIX_EPOCH`.
    modified: i64,
    /// Total de páginas del PDF (`0` si no pudo determinarse al indexar).
    pages: i64,
    /// Identificador de dispositivo del sistema de archivos (Unix).
    device_id: Option<i64>,
    /// Número de inodo del archivo (Unix) para detectar movimientos/renombres.
    inode: Option<i64>,
}

/// Extrae la identidad persistente `(device_id, inode)` de un archivo en Unix.
///
/// # Parámetros
/// - `metadata`: Metadatos obtenidos mediante `std::fs::metadata`.
///
/// # Retorno
/// En plataformas Unix devuelve `(Some(dev), Some(ino))`; en otras plataformas
/// devuelve `(None, None)`.
fn file_identity(metadata: &std::fs::Metadata) -> (Option<i64>, Option<i64>) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        (Some(metadata.dev() as i64), Some(metadata.ino() as i64))
    }
    #[cfg(not(unix))]
    {
        let _ = metadata;
        (None, None)
    }
}

/// Archivos de la raíz que cambiaron desde el último sync, agrupados por `directorio → archivos`.
///
/// # Parámetros
/// - `pool`: Pool SQLite para consultar vínculos actuales y `synced_file_state`.
/// - `directories`: Lista de directorios de la raíz en disco.
/// - `files_by_directory`: Mapa con las rutas de archivos encontradas por directorio.
///
/// # Retorno
/// Mapa con únicamente los archivos nuevos, modificados, con identidad cambiada
/// o aún no vinculados en `folder_docs`.
///
/// # Errores
/// Propaga errores SQL al leer `folder_docs`, `synced_file_state` o al resolver páginas.
///
/// # Casos límite
/// - Se ejecuta **antes** de abrir la transacción de escritura porque
///   `resolve_pages` parsea el PDF completo.
/// - Un archivo cuyo estado en `synced_file_state` registró un `error` previo
///   se considera al día si no cambió de tamaño, fecha, dispositivo ni inodo.
/// - Comprueba `sync_cancelled()` cada `SYNC_CANCEL_CHECK_EVERY` archivos; si se
///   cancela, devuelve los pendientes recopilados hasta ese momento.
/// - Si un archivo desaparece o falla `metadata` entre el escaneo y la
///   inspección, se omite y el siguiente sync confirmará su ausencia.
async fn collect_pending_files(
    pool: &sqlx::SqlitePool,
    directories: &[std::path::PathBuf],
    files_by_directory: &std::collections::HashMap<String, Vec<String>>,
) -> Result<std::collections::HashMap<String, Vec<PendingFile>>, String> {
    let mut pending: std::collections::HashMap<String, Vec<PendingFile>> =
        std::collections::HashMap::new();
    let mut checked = 0usize;
    for directory in directories {
        let directory_path = directory.to_string_lossy().into_owned();
        let Some(expected) = files_by_directory.get(&directory_path) else {
            continue;
        };
        let linked: std::collections::HashSet<String> = sqlx::query_scalar(
            "SELECT documents.path FROM folder_docs \
             JOIN documents ON documents.id = folder_docs.doc_id \
             JOIN folders ON folders.id = folder_docs.folder_id \
             WHERE folders.path = ?",
        )
        .bind(&directory_path)
        .fetch_all(pool)
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .collect();

        for path in expected {
            checked += 1;
            if checked.is_multiple_of(SYNC_CANCEL_CHECK_EVERY) && sync_cancelled() {
                return Ok(pending);
            }
            let metadata = match std::fs::metadata(path) {
                Ok(metadata) => metadata,
                Err(error) => {
                    eprintln!("[library] No se pudo comprobar {path}: {error}");
                    continue;
                }
            };
            let size = metadata.len() as i64;
            let modified = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_millis() as i64)
                .unwrap_or(0);
            let (device_id, inode) = file_identity(&metadata);
            // Tupla `(size_bytes, modified_at, error, device_id, inode)`.
            type SyncedFileStateRow = (i64, i64, Option<String>, Option<i64>, Option<i64>);
            let state: Option<SyncedFileStateRow> = sqlx::query_as(
                "SELECT size_bytes, modified_at, error, device_id, inode \
                 FROM synced_file_state WHERE path = ?",
            )
            .bind(path)
            .fetch_optional(pool)
            .await
            .map_err(|e| e.to_string())?;
            // Un archivo está al día si coinciden tamaño, fecha, dispositivo e
            // inodo; si no tuvo error previo también debe seguir vinculado a la carpeta.
            let up_to_date = state.as_ref().is_some_and(
                |(old_size, old_modified, error, old_device, old_inode)| {
                    *old_size == size
                        && *old_modified == modified
                        && *old_device == device_id
                        && *old_inode == inode
                        && (error.is_some() || linked.contains(path))
                },
            );
            if up_to_date {
                continue;
            }
            let pages = match resolve_pages(pool, path).await {
                Ok(pages) => pages,
                // El archivo desapareció entre el escaneo y la lectura: el
                // siguiente sync lo confirmará.
                Err(error) => {
                    eprintln!("[library] No se pudo comprobar {path}: {error}");
                    continue;
                }
            };
            pending
                .entry(directory_path.clone())
                .or_default()
                .push(PendingFile {
                    path: path.clone(),
                    size,
                    modified,
                    pages,
                    device_id,
                    inode,
                });
        }
    }
    Ok(pending)
}

/// Escribe en la base el resultado de sincronizar un archivo individual.
///
/// # Parámetros
/// - `conn`: Conexión o transacción SQLite activa.
/// - `folder_id`: Carpeta sincronizada destino.
/// - `file`: Metadatos y recuento de páginas previamente resueltos.
///
/// # Retorno
/// Siempre `Ok(true)` para indicar que la raíz sufrió cambios.
///
/// # Errores
/// Propaga errores al reasociar un archivo movido, insertarlo/actualizarlo o
/// hacer upsert en `synced_file_state`.
///
/// # Casos
/// - Invoca primero `rebind_moved_file` para conservar historial, posición,
///   anotaciones y categorías si el mismo inodo apareció en una ruta distinta.
async fn apply_pending_file(
    conn: &mut sqlx::SqliteConnection,
    folder_id: &str,
    file: &PendingFile,
) -> Result<bool, String> {
    rebind_moved_file(conn, &file.path, file.device_id, file.inode).await?;
    add_file_inner(conn, &file.path, Some(folder_id), file.pages).await?;
    sqlx::query(
        "INSERT INTO synced_file_state \
         (path, size_bytes, modified_at, error, device_id, inode) \
         VALUES (?, ?, ?, NULL, ?, ?) ON CONFLICT(path) DO UPDATE SET \
         size_bytes = excluded.size_bytes, modified_at = excluded.modified_at, \
         error = NULL, device_id = excluded.device_id, inode = excluded.inode",
    )
    .bind(&file.path)
    .bind(file.size)
    .bind(file.modified)
    .bind(file.device_id)
    .bind(file.inode)
    .execute(&mut *conn)
    .await
    .map_err(|e| e.to_string())?;
    Ok(true)
}

/// Reasocia un documento y su estado de sincronización si el archivo fue movido
/// o renombrado conservando `(device_id, inode)`.
///
/// # Parámetros
/// - `conn`: Conexión o transacción SQLite activa.
/// - `new_path`: Nueva ruta absoluta en disco.
/// - `device_id`: ID de dispositivo del archivo actual, si está disponible.
/// - `inode`: Número de inodo del archivo actual, si está disponible.
///
/// # Retorno
/// `Ok(())` tanto si se detectó y reasoció un movimiento como si no hubo coincidencia.
///
/// # Errores
/// Propaga errores SQL al consultar o actualizar `synced_file_state` y `documents`.
///
/// # Casos límite
/// - Si `device_id` o `inode` son `None` (p. ej. fuera de Unix), no hace nada.
/// - Si no existe una entrada previa en `synced_file_state` con el mismo par
///   `(device_id, inode)` y distinta ruta, retorna sin modificar registros.
/// - Actualiza `title` al nombre de archivo de `new_path` con fallback `"Documento.pdf"`.
async fn rebind_moved_file(
    conn: &mut sqlx::SqliteConnection,
    new_path: &str,
    device_id: Option<i64>,
    inode: Option<i64>,
) -> Result<(), String> {
    let (Some(device_id), Some(inode)) = (device_id, inode) else {
        return Ok(());
    };
    // Buscar otra ruta registrada para el mismo archivo físico en Unix.
    let old_path: Option<String> = sqlx::query_scalar(
        "SELECT path FROM synced_file_state \
         WHERE device_id = ? AND inode = ? AND path != ? LIMIT 1",
    )
    .bind(device_id)
    .bind(inode)
    .bind(new_path)
    .fetch_optional(&mut *conn)
    .await
    .map_err(|e| e.to_string())?;
    let Some(old_path) = old_path else {
        return Ok(());
    };

    let old_doc: Option<String> = sqlx::query_scalar("SELECT id FROM documents WHERE path = ?")
        .bind(&old_path)
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| e.to_string())?;
    if let Some(doc_id) = old_doc {
        let title = std::path::Path::new(new_path)
            .file_name()
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or("Documento.pdf");
        sqlx::query("UPDATE documents SET path = ?, title = ? WHERE id = ?")
            .bind(new_path)
            .bind(title)
            .bind(doc_id)
            .execute(&mut *conn)
            .await
            .map_err(|e| e.to_string())?;
    }
    sqlx::query("UPDATE synced_file_state SET path = ? WHERE path = ?")
        .bind(new_path)
        .bind(old_path)
        .execute(&mut *conn)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Páginas de un PDF: reutiliza el recuento si ya hay un documento con el mismo
/// tamaño y, si no, parsea el archivo. Un PDF corrupto o demasiado grande no
/// impide añadirlo: se indexa con 0 páginas y pdf.js corrige el total al abrirlo
/// (`update_document_pages`). Nunca se llama dentro de una transacción.
///
/// # Parámetros
/// - `pool`: Pool SQLite para consultar el caché de `pages`.
/// - `path`: Ruta del archivo PDF en disco.
///
/// # Retorno
/// Número de páginas detectado, o `0` si el conteo falla o el PDF no se pudo leer.
///
/// # Errores
/// Devuelve error si el archivo no existe, falla `metadata` o falla la consulta SQL.
///
/// # Casos límite
/// - Un valor cacheado de `0` se trata como desconocido y fuerza un nuevo intento
///   de conteo en `spawn_blocking`.
async fn resolve_pages(pool: &sqlx::SqlitePool, path: &str) -> Result<i64, String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len() as i64;
    let existing: Option<i64> =
        sqlx::query_scalar("SELECT pages FROM documents WHERE path = ? AND size_bytes = ?")
            .bind(path)
            .bind(size)
            .fetch_optional(pool)
            .await
            .map_err(|e| e.to_string())?;
    if let Some(pages) = existing {
        // `0` significa «aún no se sabe»: no lo cacheamos como definitivo.
        if pages > 0 {
            return Ok(pages);
        }
    }
    let count_path = path.to_string();
    match tokio::task::spawn_blocking(move || crate::commands::documents::count_pages(&count_path))
        .await
    {
        Ok(Ok(pages)) => Ok(pages),
        Ok(Err(error)) => {
            eprintln!("[library] No se pudieron contar las páginas de {path}: {error}");
            Ok(0)
        }
        Err(error) => {
            eprintln!("[library] No se pudieron contar las páginas de {path}: {error}");
            Ok(0)
        }
    }
}

/// Desvincula un documento de una carpeta sincronizada y compacta las posiciones.
///
/// # Parámetros
/// - `conn`: Conexión o transacción SQLite activa.
/// - `folder_id`: Carpeta de la que desapareció el archivo.
/// - `doc_id`: Identificador del documento a desvincular.
///
/// # Retorno
/// `Ok(())` tras actualizar `folder_docs` y, si procede, `documents.in_library`.
///
/// # Errores
/// Propaga errores SQL al leer, eliminar o renumerar posiciones.
///
/// # Casos
/// - Solo pone `in_library = 0` si el documento no conserva vínculos en ninguna
///   otra carpeta de `folder_docs`.
async fn detach_synced_document(
    conn: &mut sqlx::SqliteConnection,
    folder_id: &str,
    doc_id: &str,
) -> Result<(), String> {
    let old_position: Option<i64> =
        sqlx::query_scalar("SELECT position FROM folder_docs WHERE folder_id = ? AND doc_id = ?")
            .bind(folder_id)
            .bind(doc_id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(|e| e.to_string())?;
    sqlx::query("DELETE FROM folder_docs WHERE folder_id = ? AND doc_id = ?")
        .bind(folder_id)
        .bind(doc_id)
        .execute(&mut *conn)
        .await
        .map_err(|e| e.to_string())?;
    if let Some(position) = old_position {
        sqlx::query(
            "UPDATE folder_docs SET position = position - 1 \
             WHERE folder_id = ? AND position > ?",
        )
        .bind(folder_id)
        .bind(position)
        .execute(&mut *conn)
        .await
        .map_err(|e| e.to_string())?;
    }
    sqlx::query(
        "UPDATE documents SET in_library = 0 WHERE id = ? \
         AND NOT EXISTS (SELECT 1 FROM folder_docs WHERE doc_id = ?)",
    )
    .bind(doc_id)
    .bind(doc_id)
    .execute(&mut *conn)
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

// ─────────────────────────────────────────────────────────────────────────────
// Listado y comandos básicos
// ─────────────────────────────────────────────────────────────────────────────

/// Devuelve una instantánea completa de toda la estructura de la biblioteca.
///
/// # Retorno
/// `LibrarySnapshot` con todas las carpetas (raíces primero), documentos en raíz,
/// mapa `folder_docs` y conteo de subcarpetas por carpeta.
///
/// # Errores
/// Propaga errores al obtener el pool o al ejecutar las consultas SQL.
#[tauri::command]
pub async fn list_library() -> Result<LibrarySnapshot, String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    list_library_inner(pool).await
}

/// Construye el `LibrarySnapshot` completo usando un `SqlitePool` explícito.
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
///
/// # Retorno
/// Instantánea con la jerarquía entera de carpetas, `root_doc_ids`,
/// `folder_docs` y `folder_child_counts`.
///
/// # Errores
/// Propaga errores SQL de cualquiera de las consultas del snapshot.
pub async fn list_library_inner(pool: &sqlx::SqlitePool) -> Result<LibrarySnapshot, String> {
    let folders: Vec<FolderRecord> = sqlx::query_as(
        "SELECT id, parent_id, name, kind, path, expanded, position, created_at \
         FROM folders ORDER BY parent_id IS NULL DESC, position ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;

    Ok(LibrarySnapshot {
        folders,
        root_doc_ids: root_doc_ids(pool).await?,
        folder_docs: folder_docs_map(pool).await?,
        folder_child_counts: folder_child_counts(pool).await?,
    })
}

/// Solo las carpetas raíz, pero con el mapa `carpeta → documentos` **completo**:
/// así el índice `docId → carpeta` del frontend sigue siendo válido y los hijos
/// de cada carpeta se piden al expandirla (`list_folder_children`).
///
/// # Retorno
/// `LibrarySnapshot` cuya lista `folders` contiene únicamente carpetas raíz.
///
/// # Errores
/// Propaga errores de acceso al pool o de consulta SQL.
#[tauri::command]
pub async fn list_library_root() -> Result<LibrarySnapshot, String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    list_library_root_inner(pool).await
}

/// Implementación interna de `list_library_root` sobre un `SqlitePool` explícito.
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
///
/// # Retorno
/// Instantánea con solo carpetas donde `parent_id IS NULL`, manteniendo
/// completos `root_doc_ids`, `folder_docs` y `folder_child_counts`.
///
/// # Errores
/// Propaga errores SQL al consultar carpetas, vínculos o contadores.
pub async fn list_library_root_inner(pool: &sqlx::SqlitePool) -> Result<LibrarySnapshot, String> {
    let folders: Vec<FolderRecord> = sqlx::query_as(
        "SELECT id, parent_id, name, kind, path, expanded, position, created_at \
         FROM folders WHERE parent_id IS NULL ORDER BY position ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;

    Ok(LibrarySnapshot {
        folders,
        root_doc_ids: root_doc_ids(pool).await?,
        folder_docs: folder_docs_map(pool).await?,
        folder_child_counts: folder_child_counts(pool).await?,
    })
}

/// Respuesta de carga diferida con las subcarpetas directas de una carpeta.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderChildren {
    /// Subcarpetas hijas ordenadas por `position` ascendente.
    pub folders: Vec<FolderRecord>,
}

/// Hijos directos de una carpeta. Los documentos de la carpeta ya vienen en
/// `folderDocs`, así que aquí solo hacen falta las subcarpetas.
///
/// # Parámetros
/// - `folder_id`: Identificador de la carpeta padre que se expande.
///
/// # Retorno
/// Estructura `FolderChildren` con las subcarpetas directas.
///
/// # Errores
/// Propaga errores de acceso al pool o de consulta SQL.
#[tauri::command]
pub async fn list_folder_children(folder_id: String) -> Result<FolderChildren, String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    list_folder_children_inner(pool, &folder_id).await
}

/// Consulta las subcarpetas directas de `folder_id` usando un `SqlitePool` explícito.
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
/// - `folder_id`: Identificador de la carpeta padre.
///
/// # Retorno
/// `FolderChildren` ordenado por `position ASC`.
///
/// # Errores
/// Propaga errores SQL si falla la consulta.
pub async fn list_folder_children_inner(
    pool: &sqlx::SqlitePool,
    folder_id: &str,
) -> Result<FolderChildren, String> {
    let folders: Vec<FolderRecord> = sqlx::query_as(
        "SELECT id, parent_id, name, kind, path, expanded, position, created_at \
         FROM folders WHERE parent_id = ? ORDER BY position ASC",
    )
    .bind(folder_id)
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;

    Ok(FolderChildren { folders })
}

/// Número de subcarpetas de cada carpeta: con el árbol bajo demanda el frontend
/// no las conoce hasta expandir, pero el contador de cada fila debe ser exacto.
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
///
/// # Retorno
/// Mapa `parent_id → cantidad de hijas directas`. Las carpetas hoja no aparecen
/// en el mapa (su cuenta implícita es `0`).
///
/// # Errores
/// Propaga errores SQL o de lectura de columnas del resultado.
async fn folder_child_counts(
    pool: &sqlx::SqlitePool,
) -> Result<std::collections::HashMap<String, i64>, String> {
    let rows = sqlx::query(
        "SELECT parent_id AS folder_id, COUNT(*) AS children FROM folders \
         WHERE parent_id IS NOT NULL GROUP BY parent_id",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;

    let mut counts: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
    for row in rows {
        let folder_id: String = row.try_get("folder_id").map_err(|e| e.to_string())?;
        let children: i64 = row.try_get("children").map_err(|e| e.to_string())?;
        counts.insert(folder_id, children);
    }
    Ok(counts)
}

/// Lista los IDs de documentos visibles en la raíz de la biblioteca.
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
///
/// # Retorno
/// IDs de documentos con `in_library = 1` sin vínculo en `folder_docs`,
/// ordenados por `position ASC, created_at ASC, rowid ASC`.
///
/// # Errores
/// Propaga errores SQL al ejecutar la consulta.
async fn root_doc_ids(pool: &sqlx::SqlitePool) -> Result<Vec<String>, String> {
    sqlx::query_scalar(
        "SELECT id FROM documents \
         WHERE in_library = 1 AND id NOT IN (SELECT doc_id FROM folder_docs) \
         ORDER BY position ASC, created_at ASC, rowid ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())
}

/// Calcula la siguiente posición libre al final de la raíz de la biblioteca.
///
/// # Parámetros
/// - `conn`: Conexión o transacción SQLite activa.
///
/// # Retorno
/// `0` si la raíz está vacía, o `MAX(position) + 1` entre los documentos raíz
/// con `in_library = 1`.
///
/// # Errores
/// Propaga errores SQL del agregado.
async fn next_root_position(conn: &mut sqlx::SqliteConnection) -> Result<i64, String> {
    sqlx::query_scalar(
        "SELECT COALESCE(MAX(position), -1) + 1 FROM documents \
     WHERE in_library = 1 AND id NOT IN (SELECT doc_id FROM folder_docs)",
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| e.to_string())
}

/// Desvincula un documento de su carpeta actual (si pertenece a alguna) y
/// compacta las posiciones de los hermanos restantes.
///
/// # Parámetros
/// - `conn`: Conexión o transacción SQLite activa.
/// - `doc_id`: Identificador del documento a desvincular.
///
/// # Retorno
/// `Some((folder_id, old_position))` si el documento estaba en una carpeta;
/// `None` si ya estaba en la raíz.
///
/// # Errores
/// Propaga errores SQL al consultar, borrar o reordenar `folder_docs`.
async fn unlink_document_from_folder(
    conn: &mut sqlx::SqliteConnection,
    doc_id: &str,
) -> Result<Option<(String, i64)>, String> {
    let current: Option<(String, i64)> =
        sqlx::query_as("SELECT folder_id, position FROM folder_docs WHERE doc_id = ?")
            .bind(doc_id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(|e| e.to_string())?;
    unlink_document_from_folder_at(conn, doc_id, current).await
}

/// Variante de `unlink_document_from_folder` que recibe la posición actual ya
/// consultada para evitar un `SELECT` redundante.
///
/// # Parámetros
/// - `conn`: Conexión o transacción SQLite activa.
/// - `doc_id`: Identificador del documento.
/// - `current`: Tupla opcional `(folder_id, position)` conocida de antemano.
///
/// # Retorno
/// La misma tupla `current` si existía un vínculo que se eliminó, o `None`.
///
/// # Errores
/// Propaga errores SQL al eliminar la fila o decrementar las posiciones
/// posteriores dentro de la carpeta.
async fn unlink_document_from_folder_at(
    conn: &mut sqlx::SqliteConnection,
    doc_id: &str,
    current: Option<(String, i64)>,
) -> Result<Option<(String, i64)>, String> {
    let Some((folder_id, position)) = current else {
        return Ok(None);
    };

    sqlx::query("DELETE FROM folder_docs WHERE doc_id = ?")
        .bind(doc_id)
        .execute(&mut *conn)
        .await
        .map_err(|e| e.to_string())?;
    sqlx::query(
        "UPDATE folder_docs SET position = position - 1 \
     WHERE folder_id = ? AND position > ?",
    )
    .bind(&folder_id)
    .bind(position)
    .execute(&mut *conn)
    .await
    .map_err(|e| e.to_string())?;

    Ok(Some((folder_id, position)))
}

/// Construye el mapa completo `folder_id → Vec<doc_id>` para los documentos en
/// biblioteca.
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
///
/// # Retorno
/// Mapa con los IDs de documentos (`in_library = 1`) ordenados por `position ASC`
/// dentro de cada carpeta.
///
/// # Errores
/// Propaga errores SQL o de extracción de columnas.
async fn folder_docs_map(
    pool: &sqlx::SqlitePool,
) -> Result<std::collections::HashMap<String, Vec<String>>, String> {
    let folder_docs_rows = sqlx::query(
        "SELECT folder_docs.folder_id, folder_docs.doc_id \
         FROM folder_docs JOIN documents ON documents.id = folder_docs.doc_id \
         WHERE documents.in_library = 1 ORDER BY folder_docs.folder_id, folder_docs.position ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;

    let mut folder_docs: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();
    for row in folder_docs_rows {
        let fid: String = row.try_get("folder_id").map_err(|e| e.to_string())?;
        let did: String = row.try_get("doc_id").map_err(|e| e.to_string())?;
        folder_docs.entry(fid).or_default().push(did);
    }
    Ok(folder_docs)
}

/// Transfiere los vínculos de `folder_docs` de un documento duplicado al
/// documento ganador durante una fusión por colisión de rutas.
///
/// # Parámetros
/// - `tx`: Transacción SQLite activa.
/// - `from_doc_id`: ID del documento duplicado que será eliminado.
/// - `to_doc_id`: ID del documento que permanece.
///
/// # Retorno
/// `Ok(())` una vez migrados o descartados los vínculos y reindexadas las carpetas.
///
/// # Errores
/// Propaga errores SQL al consultar, actualizar, borrar o reindexar `folder_docs`.
///
/// # Casos límite
/// - Si `to_doc_id` ya tiene un vínculo en `folder_docs`, se elimina el vínculo
///   de `from_doc_id` para evitar duplicidad.
/// - Tras cada carpeta afectada se llama a `reindex_folder_docs` para no dejar huecos.
async fn merge_folder_links(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    from_doc_id: &str,
    to_doc_id: &str,
) -> Result<(), String> {
    let links: Vec<(String, i64)> =
        sqlx::query_as("SELECT folder_id, position FROM folder_docs WHERE doc_id = ?")
            .bind(from_doc_id)
            .fetch_all(&mut **tx)
            .await
            .map_err(|e| e.to_string())?;

    for (folder_id, _) in &links {
        let target_exists: Option<String> =
            sqlx::query_scalar("SELECT folder_id FROM folder_docs WHERE doc_id = ?")
                .bind(to_doc_id)
                .fetch_optional(&mut **tx)
                .await
                .map_err(|e| e.to_string())?;
        if target_exists.is_some() {
            sqlx::query("DELETE FROM folder_docs WHERE folder_id = ? AND doc_id = ?")
                .bind(folder_id)
                .bind(from_doc_id)
                .execute(&mut **tx)
                .await
                .map_err(|e| e.to_string())?;
        } else {
            sqlx::query("UPDATE folder_docs SET doc_id = ? WHERE folder_id = ? AND doc_id = ?")
                .bind(to_doc_id)
                .bind(folder_id)
                .bind(from_doc_id)
                .execute(&mut **tx)
                .await
                .map_err(|e| e.to_string())?;
        }
        reindex_folder_docs(tx, folder_id).await?;
    }
    Ok(())
}

/// Renumera consecutivamente (`0..N`) las posiciones de los documentos de una carpeta.
///
/// # Parámetros
/// - `tx`: Transacción SQLite activa.
/// - `folder_id`: Identificador de la carpeta a compactar.
///
/// # Retorno
/// `Ok(())` al actualizar todas las filas ordenadas por `(position, doc_id)`.
///
/// # Errores
/// Propaga errores SQL de lectura o actualización.
async fn reindex_folder_docs(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    folder_id: &str,
) -> Result<(), String> {
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT doc_id FROM folder_docs WHERE folder_id = ? ORDER BY position, doc_id",
    )
    .bind(folder_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(|e| e.to_string())?;
    for (position, doc_id) in ids.iter().enumerate() {
        sqlx::query("UPDATE folder_docs SET position = ? WHERE folder_id = ? AND doc_id = ?")
            .bind(position as i64)
            .bind(folder_id)
            .bind(doc_id)
            .execute(&mut **tx)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Añade o refresca un archivo PDF en la biblioteca y opcionalmente lo vincula
/// a una carpeta.
///
/// # Parámetros
/// - `path`: Ruta local del archivo PDF.
/// - `folder_id`: Carpeta destino opcional (`None` lo coloca en la raíz).
///
/// # Retorno
/// El `DocumentRecord` creado o actualizado.
///
/// # Errores
/// Devuelve error si la ruta no es un PDF válido, falla la lectura de metadatos
/// o falla alguna operación SQLite.
///
/// # Casos
/// - Resuelve el conteo de páginas fuera de la transacción SQLite para evitar
///   retener el bloqueo de escritura al parsear PDFs grandes.
#[tauri::command]
pub async fn add_file(
    path: String,
    folder_id: Option<String>,
) -> Result<crate::db::models::DocumentRecord, String> {
    validate_imported_pdf_path(&path)?;
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    // Contar páginas parsea el PDF entero: fuera de la transacción para no
    // retener el bloqueo de escritura de SQLite.
    let pages = resolve_pages(pool, &path).await?;
    let mut transaction = pool.begin().await.map_err(|e| e.to_string())?;
    let record = add_file_inner(&mut transaction, &path, folder_id.as_deref(), pages).await?;
    transaction.commit().await.map_err(|e| e.to_string())?;
    Ok(record)
}

/// Valida que la ruta indicada corresponda a un archivo PDF regular y con
/// cabecera mágica `%PDF-`.
///
/// # Parámetros
/// - `path`: Ruta del archivo proporcionada por el usuario o la UI.
///
/// # Retorno
/// `Ok(())` si cumple extensión, tipo de archivo y firma binaria.
///
/// # Errores
/// Devuelve un mensaje legible en español si la extensión no es `.pdf`, no es
/// un archivo regular, no puede leerse o carece de los 5 bytes `%PDF-`.
fn validate_imported_pdf_path(path: &str) -> Result<(), String> {
    let file_path = std::path::Path::new(path);
    let extension_is_pdf = file_path
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"));
    if !extension_is_pdf {
        return Err("Solo se pueden añadir archivos PDF".into());
    }
    let metadata = std::fs::metadata(file_path).map_err(|e| e.to_string())?;
    if !metadata.is_file() {
        return Err("La ruta no es un archivo".into());
    }
    // Verificar firma binaria para rechazar archivos renombrados a .pdf sin contenido PDF.
    let mut file = std::fs::File::open(file_path).map_err(|e| e.to_string())?;
    let mut header = [0u8; 5];
    use std::io::Read;
    let bytes_read = file.read(&mut header).map_err(|e| e.to_string())?;
    if bytes_read < header.len() || &header != b"%PDF-" {
        return Err("El archivo no parece ser un PDF válido".into());
    }
    Ok(())
}

/// Añade (o refresca) un documento y lo vincula a `folder_id`. Trabaja sobre una
/// conexión, así que el sync puede meter cientos de archivos en la misma
/// transacción. `pages` se resuelve fuera (`resolve_pages`).
///
/// # Parámetros
/// - `conn`: Conexión o transacción SQLite activa.
/// - `path`: Ruta del archivo en disco.
/// - `folder_id`: Carpeta destino opcional (`None` mueve el documento a la raíz).
/// - `pages`: Número de páginas ya resuelto (`0` conserva `last_page` sin acotar).
///
/// # Retorno
/// El `DocumentRecord` persistido tras el upsert y la actualización de vínculos.
///
/// # Errores
/// Propaga errores de `metadata`, consultas SQL o vinculación a `folder_id`.
///
/// # Casos
/// - Usa `INSERT OR IGNORE` seguido de `UPDATE` para preservar IDs, anotaciones
///   y preferencias de lectura si la ruta ya existía en la base.
/// - Si `pages > 0`, acota `last_page` al rango ``1..=pages``.
/// - Si se mueve desde una carpeta a la raíz o es nuevo en la raíz, le asigna
///   `next_root_position`.
/// - Al finalizar limpia entradas exactas o ancestras en `ignored_synced_paths`.
async fn add_file_inner(
    conn: &mut sqlx::SqliteConnection,
    path: &str,
    folder_id: Option<&str>,
    pages: i64,
) -> Result<crate::db::models::DocumentRecord, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let size = meta.len() as i64;

    let title = std::path::Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Documento.pdf")
        .to_string();

    let doc_id = new_id("doc");
    let now = now_ms();

    let next_position = next_root_position(conn).await?;
    let existing_folder: Option<String> =
        sqlx::query_scalar("SELECT folder_id FROM folder_docs WHERE doc_id = (SELECT id FROM documents WHERE path = ?)")
            .bind(path)
            .fetch_optional(&mut *conn)
            .await
            .map_err(|e| e.to_string())?;

    // Inserta solo si la ruta no existe aún; luego el UPDATE sincroniza
    // metadatos y reactiva `in_library` preservando id, zoom y anotaciones.
    let insert_result = sqlx::query(
        "INSERT OR IGNORE INTO documents \
         (id, path, title, kind, pages, size_bytes, hash, category_id, last_page, last_zoom, last_opened, in_recent, created_at, view_json, view_state, position) \
         VALUES (?, ?, ?, ?, ?, ?, NULL, NULL, 1, 100, NULL, 0, ?, '{}', '{}', ?)",
    )
    .bind(&doc_id)
    .bind(path)
    .bind(&title)
    .bind(kind_from_extension(path))
    .bind(pages)
    .bind(size)
    .bind(now)
    .bind(next_position)
    .execute(&mut *conn)
    .await
    .map_err(|e| e.to_string())?;

    sqlx::query(
        "UPDATE documents SET title = ?, kind = ?, pages = ?, size_bytes = ?, \
         last_page = CASE WHEN ? > 0 THEN MIN(MAX(last_page, 1), ?) ELSE last_page END, \
         in_library = 1 WHERE path = ?",
    )
    .bind(&title)
    .bind(kind_from_extension(path))
    .bind(pages)
    .bind(size)
    .bind(pages)
    .bind(pages)
    .bind(path)
    .execute(&mut *conn)
    .await
    .map_err(|e| e.to_string())?;

    let stored_id: String = sqlx::query_scalar("SELECT id FROM documents WHERE path = ?")
        .bind(path)
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| e.to_string())?;

    if folder_id.is_none() {
        unlink_document_from_folder(conn, &stored_id).await?;
        if insert_result.rows_affected() > 0 || existing_folder.is_some() {
            sqlx::query("UPDATE documents SET position = ? WHERE path = ? AND in_library = 1")
                .bind(next_position)
                .bind(path)
                .execute(&mut *conn)
                .await
                .map_err(|e| e.to_string())?;
        }
    }

    if let Some(fid) = folder_id {
        let current_folder: Option<String> =
            sqlx::query_scalar("SELECT folder_id FROM folder_docs WHERE doc_id = ?")
                .bind(&stored_id)
                .fetch_optional(&mut *conn)
                .await
                .map_err(|e| e.to_string())?;

        if current_folder.as_deref() != Some(fid) {
            unlink_document_from_folder(conn, &stored_id).await?;
            let pos: i64 = sqlx::query_scalar(
                "SELECT COALESCE(MAX(position), -1) + 1 FROM folder_docs WHERE folder_id = ?",
            )
            .bind(fid)
            .fetch_one(&mut *conn)
            .await
            .unwrap_or(0);
            sqlx::query(
                "INSERT OR IGNORE INTO folder_docs (folder_id, doc_id, position) \
                 SELECT ?, id, ? FROM documents WHERE path = ?",
            )
            .bind(fid)
            .bind(pos)
            .bind(path)
            .execute(&mut *conn)
            .await
            .map_err(|e| {
                format!("No se pudo vincular el documento {stored_id} a la carpeta {fid}: {e}")
            })?;
        }
    }

    let record: crate::db::models::DocumentRecord = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {} FROM documents WHERE path = ?",
        crate::db::models::DOCUMENT_COLUMNS
    )))
    .bind(path)
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| e.to_string())?;

    clear_ignored_paths_for_file(conn, std::path::Path::new(path)).await?;
    Ok(record)
}

/// Borra la entrada exacta del archivo en `ignored_synced_paths` y, si acaso,
/// las entradas ancestro que lo contengan. NO borra hermanos: añadir
/// `/libro/cap1.pdf` no debe des-ignorar `/libro/cap2.pdf`.
///
/// Se llama una vez por archivo dentro del sync, así que la consulta prefiltra
/// en SQL en lugar de leer la tabla entera: el `LIKE` es un **superconjunto** de
/// `starts_with` (no distingue mayúsculas y los comodines del patrón pueden
/// traer de más) y el descarte exacto se sigue haciendo en Rust.
///
/// # Parámetros
/// - `conn`: Conexión o transacción SQLite activa.
/// - `file_path`: Ruta del archivo recién añadido o resincronizado.
///
/// # Retorno
/// `Ok(())` una vez eliminadas las entradas coincidentes.
///
/// # Errores
/// Propaga errores SQL al consultar o borrar filas de `ignored_synced_paths`.
///
/// # Casos límite
/// - Si `file_path` no es UTF-8 válido, retorna `Ok(())` sin consultar la tabla.
/// - Solo elimina directorios ancestro que sigan existiendo como directorio en
///   disco (`is_dir()`) y sean prefijo real de `file_path`.
async fn clear_ignored_paths_for_file(
    conn: &mut sqlx::SqliteConnection,
    file_path: &std::path::Path,
) -> Result<(), String> {
    let Some(file_path_str) = file_path.to_str() else {
        return Ok(());
    };
    let ignored: Vec<String> = sqlx::query_scalar(
        "SELECT path FROM ignored_synced_paths WHERE ?1 LIKE \
             replace(replace(replace(path, '\\', '\\\\'), '%', '\\%'), '_', '\\_') || '%' \
             ESCAPE '\\'",
    )
    .bind(file_path_str)
    .fetch_all(&mut *conn)
    .await
    .map_err(|error| error.to_string())?;

    let mut to_clear: Vec<String> = Vec::new();
    let file_path_buf = file_path.to_path_buf();
    for path in ignored {
        let ignored_path = std::path::Path::new(&path);
        if ignored_path == file_path {
            to_clear.push(path);
            continue;
        }
        // Solo los ancestros de file_path (directorios que lo contienen).
        if ignored_path.is_dir() && file_path_buf.starts_with(ignored_path) {
            to_clear.push(path);
        }
    }

    for path in to_clear {
        sqlx::query("DELETE FROM ignored_synced_paths WHERE path = ?")
            .bind(path)
            .execute(&mut *conn)
            .await
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Crea una nueva carpeta temporal o sincronizada en la biblioteca.
///
/// # Parámetros
/// - `name`: Nombre visible de la carpeta (se recorta con `trim`).
/// - `kind`: Tipo de carpeta (`"temp"` o `"synced"`).
/// - `parent_id`: Carpeta padre opcional (`None` crea una carpeta raíz).
/// - `path`: Ruta en disco obligatoria cuando `kind` es `"synced"`.
///
/// # Retorno
/// El `FolderRecord` recién insertado.
///
/// # Errores
/// Devuelve error si el nombre está vacío, el tipo es inválido, la ruta
/// sincronizada no existe o ya está vinculada, o si falla SQLite.
///
/// # Casos
/// - Las carpetas creadas explícitamente por el usuario nacen expandidas
///   (`expanded = true`), a diferencia de las subcarpetas creadas por el sync.
#[tauri::command]
pub async fn add_folder(
    name: String,
    kind: String,
    parent_id: Option<String>,
    path: Option<String>,
) -> Result<FolderRecord, String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    let mut transaction = pool.begin().await.map_err(|e| e.to_string())?;
    let record = add_folder_inner(&mut transaction, name, kind, parent_id, path, true).await?;
    transaction.commit().await.map_err(|e| e.to_string())?;
    Ok(record)
}

/// Inserta una carpeta en `folders` validando nombre, tipo y unicidad de ruta sincronizada.
///
/// `expanded`: el sync crea cientos de subcarpetas de golpe, así que nacen
/// colapsadas para que el primer pintado del árbol no las abra todas. Las
/// carpetas que crea el usuario siguen naciendo expandidas.
///
/// # Parámetros
/// - `conn`: Conexión o transacción SQLite activa.
/// - `name`: Nombre visible de la carpeta.
/// - `kind`: Tipo lógico (`"temp"` o `"synced"`).
/// - `parent_id`: Identificador opcional de la carpeta padre.
/// - `path`: Ruta local en disco (requerida y canonicalizada para `"synced"`).
/// - `expanded`: Estado inicial de expansión en el árbol.
///
/// # Retorno
/// Registro `FolderRecord` persistido en la tabla `folders`.
///
/// # Errores
/// Devuelve error si la validación falla, la ruta sincronizada ya está
/// vinculada (comparando rutas canónicas) o falla una consulta SQL.
///
/// # Casos
/// - Al vincular una nueva raíz sincronizada (`kind == "synced"` y
///   `parent_id.is_none()`), limpia las entradas previas bajo esa ruta en
///   `ignored_synced_paths`.
async fn add_folder_inner(
    conn: &mut sqlx::SqliteConnection,
    name: String,
    kind: String,
    parent_id: Option<String>,
    mut path: Option<String>,
    expanded: bool,
) -> Result<FolderRecord, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("El nombre de la carpeta no puede estar vacío".into());
    }
    if kind != "temp" && kind != "synced" {
        return Err("Tipo de carpeta no válido".into());
    }
    if kind == "synced" {
        let folder_path = path
            .as_deref()
            .ok_or("La carpeta sincronizada necesita una ruta")?;
        let canonical_path = std::fs::canonicalize(folder_path)
            .map_err(|_| "La ruta seleccionada no es una carpeta válida".to_string())?;
        if !canonical_path.is_dir() {
            return Err("La ruta seleccionada no es una carpeta válida".into());
        }
        path = Some(canonical_path.to_string_lossy().into_owned());
        let linked_paths: Vec<String> = sqlx::query_scalar(
            "SELECT path FROM folders WHERE kind = 'synced' AND path IS NOT NULL",
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| e.to_string())?;
        if linked_paths.into_iter().any(|linked| {
            std::fs::canonicalize(&linked)
                .map(|canonical| canonical == canonical_path)
                .unwrap_or_else(|_| std::path::Path::new(&linked) == canonical_path)
        }) {
            return Err("Esa carpeta ya está vinculada a la biblioteca".into());
        }
    }
    let id = new_id("folder");
    let now = now_ms();

    let pos: i64 = match &parent_id {
        Some(p) => sqlx::query_scalar(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM folders WHERE parent_id = ?",
        )
        .bind(p)
        .fetch_one(&mut *conn)
        .await
        .unwrap_or(0),
        None => sqlx::query_scalar(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM folders WHERE parent_id IS NULL",
        )
        .fetch_one(&mut *conn)
        .await
        .unwrap_or(0),
    };

    sqlx::query(
        "INSERT INTO folders (id, parent_id, name, kind, path, expanded, position, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id).bind(&parent_id).bind(&name).bind(&kind).bind(&path).bind(expanded).bind(pos).bind(now)
    .execute(&mut *conn).await.map_err(|e| e.to_string())?;

    if kind == "synced"
        && parent_id.is_none()
        && let Some(root_path) = path.as_deref()
    {
        clear_ignored_paths_under(conn, std::path::Path::new(root_path)).await?;
    }

    Ok(FolderRecord {
        id,
        parent_id,
        name,
        kind,
        path,
        expanded,
        position: pos,
        created_at: now,
    })
}

/// Elimina de `ignored_synced_paths` todas las rutas ubicadas bajo `root_path`.
///
/// # Parámetros
/// - `conn`: Conexión o transacción SQLite activa.
/// - `root_path`: Ruta canónica de la carpeta raíz recién vinculada.
///
/// # Retorno
/// `Ok(())` una vez eliminadas las entradas coincidentes.
///
/// # Errores
/// Propaga errores SQL al consultar o borrar filas en `ignored_synced_paths`.
///
/// # Casos límite
/// - Usa `LIKE` escapado como superconjunto y confirma con `Path::starts_with`
///   en Rust para evitar falsos positivos por mayúsculas o prefijos parciales.
async fn clear_ignored_paths_under(
    conn: &mut sqlx::SqliteConnection,
    root_path: &std::path::Path,
) -> Result<(), String> {
    // Prefiltro en SQL: como en el renombrado, es un superconjunto de
    // `starts_with` (`LIKE` no distingue mayúsculas y `%`/`_` son comodines), así
    // que puede traer de más pero nunca de menos. `starts_with` decide.
    let prefix = root_path
        .to_string_lossy()
        .trim_end_matches(['/', '\\'])
        .to_string();
    let ignored: Vec<String> = sqlx::query_scalar(
        "SELECT path FROM ignored_synced_paths WHERE path LIKE ? || '%' ESCAPE '\\'",
    )
    .bind(like_prefix(&prefix))
    .fetch_all(&mut *conn)
    .await
    .map_err(|error| error.to_string())?;
    for path in ignored {
        if std::path::Path::new(&path).starts_with(root_path) {
            sqlx::query("DELETE FROM ignored_synced_paths WHERE path = ?")
                .bind(path)
                .execute(&mut *conn)
                .await
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

/// Restaura un documento previamente quitado para que vuelva a aparecer en la raíz.
///
/// # Parámetros
/// - `doc_id`: Identificador del documento en `documents`.
///
/// # Retorno
/// `Ok(())` cuando `in_library` queda en `1` al final de la raíz.
///
/// # Errores
/// Devuelve error si `doc_id` está vacío, no existe en `documents` o falla SQLite.
#[tauri::command]
pub async fn restore_document_to_library(doc_id: String) -> Result<(), String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    restore_document_to_library_inner(pool, doc_id).await
}

/// Implementación interna de `restore_document_to_library` sobre un `SqlitePool` explícito.
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
/// - `doc_id`: Identificador del documento a restaurar.
///
/// # Retorno
/// `Ok(())` tras actualizar `in_library = 1` y asignar `next_root_position`.
///
/// # Errores
/// Devuelve error si `doc_id` está vacío o solo contiene espacios, si ninguna
/// fila fue afectada o si falla la transacción.
pub(crate) async fn restore_document_to_library_inner(
    pool: &sqlx::SqlitePool,
    doc_id: String,
) -> Result<(), String> {
    if doc_id.trim().is_empty() {
        return Err("El id del documento no puede estar vacío".into());
    }
    let mut transaction = pool.begin().await.map_err(|e| e.to_string())?;
    let next_position = next_root_position(&mut transaction).await?;
    let result = sqlx::query("UPDATE documents SET in_library = 1, position = ? WHERE id = ?")
        .bind(next_position)
        .bind(doc_id)
        .execute(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
    if result.rows_affected() == 0 {
        return Err("No se encontró el documento".into());
    }
    transaction.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}

/// Renombra una carpeta existente en la tabla `folders`.
///
/// # Parámetros
/// - `id`: Identificador de la carpeta.
/// - `name`: Nuevo nombre visible para la carpeta.
///
/// # Retorno
/// `Ok(())` tras ejecutar el `UPDATE`.
///
/// # Errores
/// Propaga errores de acceso al pool o de actualización SQL.
#[tauri::command]
pub async fn rename_folder(id: String, name: String) -> Result<(), String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    sqlx::query("UPDATE folders SET name = ? WHERE id = ?")
        .bind(&name)
        .bind(&id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Persiste el estado expandido/colapsado de una carpeta en el árbol de la UI.
///
/// # Parámetros
/// - `id`: Identificador de la carpeta.
/// - `expanded`: `true` para expandida, `false` para colapsada.
///
/// # Retorno
/// `Ok(())` tras guardar el valor (`1` o `0`) en SQLite.
///
/// # Errores
/// Propaga errores de acceso al pool o de actualización SQL.
#[tauri::command]
pub async fn set_folder_expanded(id: String, expanded: bool) -> Result<(), String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    sqlx::query("UPDATE folders SET expanded = ? WHERE id = ?")
        .bind(if expanded { 1 } else { 0 })
        .bind(&id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

// ─────────────────────────────────────────────────────────────────────────────
// Borrado de carpeta con snapshot en papelera
// ─────────────────────────────────────────────────────────────────────────────

/// Elimina una carpeta (y su subárbol) guardando antes un snapshot en papelera.
///
/// # Parámetros
/// - `id`: Identificador de la carpeta a eliminar.
/// - `delete_contents`: Si es `true`, borra también los documentos exclusivos
///   del subárbol; si es `false`, los deja en la raíz de la biblioteca.
///
/// # Retorno
/// Lista de IDs de documentos efectivamente eliminados (vacía cuando
/// `delete_contents` es `false`).
///
/// # Errores
/// Devuelve error si `id` está vacío o si falla cualquier paso de la transacción.
#[tauri::command]
pub async fn delete_folder(id: String, delete_contents: bool) -> Result<Vec<String>, String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    delete_folder_inner(pool, id, delete_contents).await
}

/// Implementación transaccional de `delete_folder` sobre un `SqlitePool` explícito.
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
/// - `id`: Identificador de la carpeta raíz del subárbol a eliminar.
/// - `delete_contents`: Indica si se borran los documentos exclusivos del subárbol.
///
/// # Retorno
/// Vector con los IDs de documentos eliminados de `documents`.
///
/// # Errores
/// Devuelve error si `id` está vacío/en blanco, falla el registro en papelera o
/// falla alguna sentencia SQL / commit.
///
/// # Casos
/// - Registra siempre en `ignored_synced_paths` las rutas de carpetas `synced`
///   eliminadas para impedir que el sync las recree.
/// - Construye el snapshot completo (carpetas por profundidad, vínculos
///   `folder_docs` y documentos con sus `category_ids`) antes de ejecutar `DELETE`.
/// - Si `delete_contents` es `false`, reubica los documentos exclusivos al final
///   de la raíz asignándoles posiciones consecutivas desde `next_root_position`.
/// - Si `delete_contents` es `true`, marca también como ignorados los paths de
///   documentos bajo alguna raíz sincronizada eliminada.
pub(crate) async fn delete_folder_inner(
    pool: &sqlx::SqlitePool,
    id: String,
    delete_contents: bool,
) -> Result<Vec<String>, String> {
    if id.trim().is_empty() {
        return Err("El id de la carpeta no puede estar vacío".into());
    }
    let mut transaction = pool.begin().await.map_err(|e| e.to_string())?;
    let mut deleted_document_ids = Vec::new();

    // Recogemos siempre el subárbol, independientemente de `delete_contents`.
    // Los paths de carpetas sincronizadas se marcan como ignorados para que
    // el sync no las recree en el siguiente ciclo.
    let folders: Vec<(String, String)> = sqlx::query_as(
        "WITH RECURSIVE folder_tree(id, path, kind) AS ( \
           SELECT id, path, kind FROM folders WHERE id = ? \
           UNION ALL \
           SELECT child.id, child.path, child.kind FROM folders child \
           JOIN folder_tree parent ON child.parent_id = parent.id \
         ) \
         SELECT path, kind FROM folder_tree WHERE path IS NOT NULL",
    )
    .bind(&id)
    .fetch_all(&mut *transaction)
    .await
    .map_err(|e| e.to_string())?;

    let synced_paths: Vec<String> = folders
        .iter()
        .filter(|(_, kind)| kind == "synced")
        .map(|(path, _)| path.clone())
        .collect();
    for path in &synced_paths {
        sqlx::query("INSERT OR IGNORE INTO ignored_synced_paths (path) VALUES (?)")
            .bind(path)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
    }

    // Snapshot para la papelera. Se toma antes de los DELETE, dentro de la
    // misma transacción: si algo falla, se revierte también el snapshot.
    let folder_row: Option<FolderRecord> = sqlx::query_as(
        "SELECT id, parent_id, name, kind, path, expanded, position, created_at \
         FROM folders WHERE id = ?",
    )
    .bind(&id)
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|e| e.to_string())?;

    if let Some(folder_row) = folder_row {
        // Subárbol completo de carpetas, ordenado por profundidad para poder
        // restaurarlo insertando padres antes que hijos. Sin esto, restaurar una
        // carpeta con subcarpetas dejaba fuera las hijas y sus documentos
        // acababan colgando de la raíz (o perdidos).
        let folders_snapshot: Vec<serde_json::Value> = {
            let rows: Vec<FolderSnapshotRow> = sqlx::query_as(
                "WITH RECURSIVE folder_tree(id, depth) AS ( \
                   SELECT id, 0 FROM folders WHERE id = ? \
                   UNION ALL \
                   SELECT child.id, parent.depth + 1 FROM folders child \
                   JOIN folder_tree parent ON child.parent_id = parent.id \
                 ) \
                 SELECT folders.id, folders.parent_id, folders.name, folders.kind, folders.path, \
                        folders.expanded, folders.position, folders.created_at \
                 FROM folders JOIN folder_tree ON folder_tree.id = folders.id \
                 ORDER BY folder_tree.depth ASC",
            )
            .bind(&id)
            .fetch_all(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;

            rows.into_iter()
                .map(
                    |(id, parent_id, name, kind, path, expanded, position, created_at)| {
                        serde_json::json!({
                            "id": id, "parentId": parent_id, "name": name, "kind": kind,
                            "path": path, "expanded": expanded, "position": position,
                            "createdAt": created_at,
                        })
                    },
                )
                .collect()
        };

        let folder_docs_snapshot: Vec<(String, String, i64)> = sqlx::query_as(
            "WITH RECURSIVE folder_tree(id) AS ( \
               SELECT id FROM folders WHERE id = ? \
               UNION ALL \
               SELECT child.id FROM folders child \
               JOIN folder_tree parent ON child.parent_id = parent.id \
             ) \
             SELECT folder_id, doc_id, position FROM folder_docs \
             WHERE folder_id IN (SELECT id FROM folder_tree)",
        )
        .bind(&id)
        .fetch_all(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;

        let documents_snapshot: Vec<serde_json::Value> = {
            let rows: Vec<DocumentSnapshotRow> = sqlx::query_as(
                "WITH RECURSIVE folder_tree(id) AS ( \
                   SELECT id FROM folders WHERE id = ? \
                   UNION ALL \
                   SELECT child.id FROM folders child \
                   JOIN folder_tree parent ON child.parent_id = parent.id \
                 ) \
                 SELECT DISTINCT documents.id, documents.path, documents.title, documents.kind, documents.pages, \
                        documents.size_bytes, documents.hash, documents.category_id, \
                        COALESCE((SELECT json_group_array(category_id) FROM document_categories \
                                  WHERE doc_id = documents.id), '[]') AS category_ids, documents.last_page, \
                        documents.last_zoom, documents.last_opened, documents.in_recent, \
                        documents.in_library, documents.created_at, documents.view_json, documents.view_state, documents.position \
                 FROM documents JOIN folder_docs ON folder_docs.doc_id = documents.id \
                 WHERE folder_docs.folder_id IN (SELECT id FROM folder_tree)",
            )
            .bind(&id)
            .fetch_all(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;

            rows.into_iter().map(|row| {
                        serde_json::json!({
                            "id": row.id, "path": row.path, "title": row.title, "kind": row.kind, "pages": row.pages,
                            "sizeBytes": row.size_bytes, "hash": row.hash, "categoryId": row.category_id,
                            "categoryIds": serde_json::from_str::<Vec<String>>(
                                row.category_ids.as_deref().unwrap_or("[]"),
                            )
                                .unwrap_or_default(),
                            "lastPage": row.last_page, "lastZoom": row.last_zoom, "lastOpened": row.last_opened,
                            "inRecent": row.in_recent, "inLibrary": row.in_library, "createdAt": row.created_at,
                            "view": row.view_json, "viewState": row.view_state, "position": row.position,
                        })
                    }).collect()
        };

        crate::commands::trash::push(
            &mut transaction,
            "folder",
            &format!("Eliminar carpeta «{}»", folder_row.name),
            &serde_json::json!({
                "folder": folder_row,
                "folders": folders_snapshot,
                "folderDocs": folder_docs_snapshot.into_iter().map(|(f, d, p)| serde_json::json!({
                    "folderId": f, "docId": d, "position": p
                })).collect::<Vec<_>>(),
                "documents": documents_snapshot,
            }),
        )
        .await?;
    }

    // Cuando no se borran contenidos, los documentos exclusivos quedarán en la
    // raíz al desaparecer `folder_docs`, así que capturamos sus IDs antes del DELETE.
    let orphaned_document_ids = if delete_contents {
        Vec::new()
    } else {
        documents_in_subtree(&mut *transaction, &id)
            .await
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|(doc_id, _)| doc_id)
            .collect()
    };
    let mut orphan_position = if orphaned_document_ids.is_empty() {
        None
    } else {
        Some(next_root_position(&mut transaction).await?)
    };

    if delete_contents {
        let documents: Vec<(String, String)> = documents_in_subtree(&mut *transaction, &id)
            .await
            .map_err(|e| e.to_string())?;

        for (doc_id, path) in documents {
            let under_synced = synced_paths
                .iter()
                .any(|root| std::path::Path::new(&path).starts_with(root));
            if under_synced {
                sqlx::query("INSERT OR IGNORE INTO ignored_synced_paths (path) VALUES (?)")
                    .bind(&path)
                    .execute(&mut *transaction)
                    .await
                    .map_err(|e| e.to_string())?;
            }
            sqlx::query("DELETE FROM documents WHERE id = ?")
                .bind(&doc_id)
                .execute(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;
            deleted_document_ids.push(doc_id);
        }
    }

    sqlx::query("DELETE FROM folders WHERE id = ?")
        .bind(&id)
        .execute(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;

    if let Some(mut position) = orphan_position.take() {
        for doc_id in orphaned_document_ids {
            sqlx::query("UPDATE documents SET position = ? WHERE id = ? AND in_library = 1")
                .bind(position)
                .bind(doc_id)
                .execute(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;
            position += 1;
        }
    }

    transaction.commit().await.map_err(|e| e.to_string())?;
    Ok(deleted_document_ids)
}

/// Documentos que cuelgan exclusivamente del subárbol de `root_id`.
/// Excluye documentos que también pertenecen a carpetas fuera del subárbol.
///
/// # Parámetros
/// - `executor`: Ejecutor SQLite (pool, conexión o transacción).
/// - `root_id`: Identificador de la carpeta raíz del subárbol.
///
/// # Retorno
/// Lista de pares `(doc_id, path)` únicos y exclusivos de ese subárbol.
///
/// # Errores
/// Propaga `sqlx::Error` si falla la consulta recursiva.
async fn documents_in_subtree<'e, E>(
    executor: E,
    root_id: &str,
) -> Result<Vec<(String, String)>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    sqlx::query_as(
        "WITH RECURSIVE folder_tree(id) AS ( \
           SELECT id FROM folders WHERE id = ? \
           UNION ALL \
           SELECT child.id FROM folders child \
           JOIN folder_tree parent ON child.parent_id = parent.id \
         ) \
         SELECT DISTINCT documents.id, documents.path FROM documents \
         JOIN folder_docs selected ON selected.doc_id = documents.id \
         WHERE selected.folder_id IN (SELECT id FROM folder_tree) \
         AND NOT EXISTS ( \
           SELECT 1 FROM folder_docs other \
           WHERE other.doc_id = documents.id \
           AND other.folder_id NOT IN (SELECT id FROM folder_tree) \
         )",
    )
    .bind(root_id)
    .fetch_all(executor)
    .await
}

// ─────────────────────────────────────────────────────────────────────────────
// Reordenado
// ─────────────────────────────────────────────────────────────────────────────

/// Mueve o reordena un documento dentro de una carpeta o en la raíz de la biblioteca.
///
/// # Parámetros
/// - `doc_id`: Identificador del documento a mover.
/// - `folder_id`: Carpeta destino, o `None` para ubicarlo en la raíz.
/// - `position`: Índice destino solicitado (basado en la lista visible actual).
///
/// # Retorno
/// `Ok(())` al confirmar la reordenación en SQLite.
///
/// # Errores
/// Propaga errores de acceso al pool o de la transacción de `move_doc_inner`.
#[tauri::command]
pub async fn move_doc(
    doc_id: String,
    folder_id: Option<String>,
    position: i64,
) -> Result<(), String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    move_doc_inner(pool, doc_id, folder_id, position).await
}

/// Implementación transaccional de `move_doc` sobre un `SqlitePool` explícito.
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
/// - `doc_id`: Identificador del documento.
/// - `folder_id`: Carpeta destino (`Some`) o raíz (`None`).
/// - `position`: Índice destino (acotado automáticamente a los límites válidos).
///
/// # Retorno
/// `Ok(())` una vez actualizadas y compactadas las posiciones.
///
/// # Errores
/// Propaga errores SQL si el documento no existe al leer su posición en raíz o
/// si falla alguna actualización / commit.
///
/// # Casos límite
/// - Al mover hacia abajo dentro de la **misma** carpeta o dentro de la raíz,
///   descuenta `1` al índice recibido porque al retirar el elemento los
///   siguientes se desplazan una posición hacia arriba.
/// - Acota `position` al rango `0..=cantidad_elementos`.
/// - Si ya estaba en la raíz y `target == current_position`, evita `UPDATE`s innecesarios.
pub(crate) async fn move_doc_inner(
    pool: &sqlx::SqlitePool,
    doc_id: String,
    folder_id: Option<String>,
    position: i64,
) -> Result<(), String> {
    let mut transaction = pool.begin().await.map_err(|e| e.to_string())?;

    let current = unlink_document_from_folder(&mut transaction, &doc_id).await?;

    match folder_id {
        Some(folder_id) => {
            let target_position = match &current {
                Some((old_folder_id, old_position))
                    if old_folder_id == &folder_id && *old_position < position =>
                {
                    position - 1
                }
                _ => position,
            }
            .max(0);
            let item_count: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM folder_docs WHERE folder_id = ?")
                    .bind(&folder_id)
                    .fetch_one(&mut *transaction)
                    .await
                    .map_err(|e| e.to_string())?;
            let target_position = target_position.min(item_count);

            sqlx::query(
                "UPDATE folder_docs SET position = position + 1 \
                 WHERE folder_id = ? AND position >= ?",
            )
            .bind(&folder_id)
            .bind(target_position)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
            sqlx::query("INSERT INTO folder_docs (folder_id, doc_id, position) VALUES (?, ?, ?)")
                .bind(&folder_id)
                .bind(&doc_id)
                .bind(target_position)
                .execute(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;
            reindex_document_children(&mut transaction, &folder_id).await?;
        }
        None => {
            // Documento a la raíz: actualizar `position` en `documents`.
            // Antes se ignoraba `position` y era un no-op silencioso.
            let current_position: i64 =
                sqlx::query_scalar("SELECT position FROM documents WHERE id = ?")
                    .bind(&doc_id)
                    .fetch_one(&mut *transaction)
                    .await
                    .map_err(|e| e.to_string())?;

            let max_index: i64 = sqlx::query_scalar(
                "SELECT COALESCE(MAX(position), -1) FROM documents \
                 WHERE in_library = 1 AND id != ? \
                 AND id NOT IN (SELECT doc_id FROM folder_docs)",
            )
            .bind(&doc_id)
            .fetch_one(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;

            // El ajuste `-1` solo vale cuando el documento **ya estaba en la
            // raíz** y se mueve hacia abajo: al quitarlo de la lista, los
            // siguientes se desplazan un puesto y el índice recibido (calculado
            // sobre la lista con el documento todavía dentro) queda uno de más.
            // Viniendo de una carpeta no estaba en esa lista, así que el índice es
            // el destino tal cual.
            let target = if current.is_none() && current_position < position {
                position - 1
            } else {
                position
            }
            .clamp(0, max_index + 1);

            if current.is_some() {
                // Venimos de una carpeta: abrir hueco en la raíz.
                sqlx::query(
                    "UPDATE documents SET position = position + 1 \
                     WHERE in_library = 1 AND position >= ? \
                     AND id NOT IN (SELECT doc_id FROM folder_docs)",
                )
                .bind(target)
                .execute(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;
                sqlx::query("UPDATE documents SET position = ? WHERE id = ?")
                    .bind(target)
                    .bind(&doc_id)
                    .execute(&mut *transaction)
                    .await
                    .map_err(|e| e.to_string())?;
            } else if target != current_position {
                // Ya estaba en la raíz: reordenar.
                if target > current_position {
                    sqlx::query(
                        "UPDATE documents SET position = position - 1 \
                         WHERE in_library = 1 AND position > ? AND position <= ? \
                         AND id != ? AND id NOT IN (SELECT doc_id FROM folder_docs)",
                    )
                    .bind(current_position)
                    .bind(target)
                    .bind(&doc_id)
                    .execute(&mut *transaction)
                    .await
                    .map_err(|e| e.to_string())?;
                } else {
                    sqlx::query(
                        "UPDATE documents SET position = position + 1 \
                         WHERE in_library = 1 AND position >= ? AND position < ? \
                         AND id != ? AND id NOT IN (SELECT doc_id FROM folder_docs)",
                    )
                    .bind(target)
                    .bind(current_position)
                    .bind(&doc_id)
                    .execute(&mut *transaction)
                    .await
                    .map_err(|e| e.to_string())?;
                }
                sqlx::query("UPDATE documents SET position = ? WHERE id = ?")
                    .bind(target)
                    .bind(&doc_id)
                    .execute(&mut *transaction)
                    .await
                    .map_err(|e| e.to_string())?;
            }
        }
    }

    // La carpeta de origen ya quedó compactada arriba (justo después de sacar el
    // documento): repetirlo aquí era un `SELECT` + N `UPDATE` de más por cada
    // movimiento, porque nada de lo que hay en medio toca sus filas.
    transaction.commit().await.map_err(|e| e.to_string())
}

/// Compacta las posiciones (`0..N`) de los documentos vinculados a `folder_id`.
///
/// # Parámetros
/// - `transaction`: Transacción SQLite activa.
/// - `folder_id`: Identificador de la carpeta cuyos vínculos se reindexan.
///
/// # Retorno
/// `Ok(())` al actualizar todas las filas ordenadas por `position ASC, doc_id ASC`.
///
/// # Errores
/// Propaga errores SQL al leer o actualizar `folder_docs`.
async fn reindex_document_children(
    transaction: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    folder_id: &str,
) -> Result<(), String> {
    let doc_ids: Vec<String> = sqlx::query_scalar(
        "SELECT doc_id FROM folder_docs WHERE folder_id = ? \
         ORDER BY position ASC, doc_id ASC",
    )
    .bind(folder_id)
    .fetch_all(&mut **transaction)
    .await
    .map_err(|e| e.to_string())?;

    for (position, doc_id) in doc_ids.iter().enumerate() {
        sqlx::query("UPDATE folder_docs SET position = ? WHERE folder_id = ? AND doc_id = ?")
            .bind(position as i64)
            .bind(folder_id)
            .bind(doc_id)
            .execute(&mut **transaction)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Compacta las posiciones (`0..N`) de las carpetas hermanas bajo `parent_id`.
///
/// # Parámetros
/// - `transaction`: Transacción SQLite activa.
/// - `parent_id`: Padre común (`None` para carpetas raíz).
///
/// # Retorno
/// `Ok(())` tras renumerar las filas ordenadas por `position ASC, created_at ASC, id ASC`.
///
/// # Errores
/// Propaga errores SQL al consultar o actualizar `folders`.
async fn reindex_folder_children(
    transaction: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    parent_id: &Option<String>,
) -> Result<(), String> {
    let folder_ids: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM folders \
         WHERE ((? IS NULL AND parent_id IS NULL) OR parent_id = ?) \
         ORDER BY position ASC, created_at ASC, id ASC",
    )
    .bind(parent_id)
    .bind(parent_id)
    .fetch_all(&mut **transaction)
    .await
    .map_err(|e| e.to_string())?;

    for (position, folder_id) in folder_ids.iter().enumerate() {
        sqlx::query("UPDATE folders SET position = ? WHERE id = ?")
            .bind(position as i64)
            .bind(folder_id)
            .execute(&mut **transaction)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Mueve o reordena una carpeta dentro de otra carpeta o en la raíz.
///
/// # Parámetros
/// - `folder_id`: Identificador de la carpeta que se mueve.
/// - `parent_id`: Nueva carpeta padre, o `None` para moverla a la raíz.
/// - `position`: Índice destino entre las carpetas hermanas.
/// - `allow_reparent_synced`: Permite anidar una raíz sincronizada bajo otra
///   carpeta si el usuario confirmó explícitamente desactivar su sincronización.
///
/// # Retorno
/// `Ok(())` cuando la jerarquía y las posiciones quedan actualizadas.
///
/// # Errores
/// Devuelve error si el movimiento introduce un ciclo, intenta mover una raíz
/// sincronizada sin permiso o falla alguna consulta SQLite.
#[tauri::command]
pub async fn move_folder(
    folder_id: String,
    parent_id: Option<String>,
    position: i64,
    allow_reparent_synced: Option<bool>,
) -> Result<(), String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    move_folder_inner(pool, folder_id, parent_id, position, allow_reparent_synced).await
}

/// Implementación transaccional de `move_folder` sobre un `SqlitePool` explícito.
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
/// - `folder_id`: Identificador de la carpeta que se desplaza.
/// - `parent_id`: Padre destino (`None` para la raíz).
/// - `position`: Posición deseada entre las carpetas hermanas del destino.
/// - `allow_reparent_synced`: Si es `Some(true)`, autoriza mover una raíz
///   `synced` bajo otra carpeta (desactivando su sincronización automática).
///
/// # Retorno
/// `Ok(())` tras validar y compactar tanto el padre origen como el destino.
///
/// # Errores
/// Devuelve error si detecta un ciclo en la cadena de padres, si intenta mover
/// la carpeta dentro de sí misma, si intenta anidar una raíz sincronizada sin
/// `allow_reparent_synced`, si la carpeta no existe o si falla SQLite.
///
/// # Casos
/// - Usa temporalmente `position = 999999` para sacar la carpeta del orden
///   anterior antes de reindexar hermanos del padre antiguo y del nuevo.
/// - Si `old_parent == parent_id` y `old_position < position`, descuenta `1` al
///   índice destino y lo acota a `0..=siblings.len()`.
pub async fn move_folder_inner(
    pool: &sqlx::SqlitePool,
    folder_id: String,
    parent_id: Option<String>,
    position: i64,
    allow_reparent_synced: Option<bool>,
) -> Result<(), String> {
    // Evitar ciclo: parent_id no debe ser descendiente del folder
    if let Some(p) = &parent_id {
        let mut cur = Some(p.clone());
        let mut visited = std::collections::HashSet::new();
        while let Some(cid) = cur {
            if !visited.insert(cid.clone()) {
                return Err("No se puede mover una carpeta: la jerarquía contiene un ciclo".into());
            }
            if cid == folder_id {
                return Err("No se puede mover una carpeta dentro de sí misma".into());
            }
            cur = sqlx::query_scalar::<_, Option<String>>(
                "SELECT parent_id FROM folders WHERE id = ?",
            )
            .bind(&cid)
            .fetch_optional(pool)
            .await
            .map_err(|e| e.to_string())?
            .flatten();
        }
    }

    // Una carpeta sincronizada raíz se sincroniza solo si sigue siendo raíz.
    // Moverla bajo otra carpeta la desactiva, así que exige confirmación.
    if parent_id.is_some() && !allow_reparent_synced.unwrap_or(false) {
        let kind: Option<String> = sqlx::query_scalar("SELECT kind FROM folders WHERE id = ?")
            .bind(&folder_id)
            .fetch_optional(pool)
            .await
            .map_err(|e| e.to_string())?;
        if kind.as_deref() == Some("synced") {
            let is_root: Option<i64> =
                sqlx::query_scalar("SELECT 1 FROM folders WHERE id = ? AND parent_id IS NULL")
                    .bind(&folder_id)
                    .fetch_optional(pool)
                    .await
                    .map_err(|e| e.to_string())?;
            if is_root.is_some() {
                return Err("Mover una carpeta sincronizada raíz la desactiva. \
                     Activa «Permitir mover raíces sincronizadas» en Configuración \
                     para continuar."
                    .into());
            }
        }
    }

    let mut transaction = pool.begin().await.map_err(|e| e.to_string())?;
    let current: Option<(Option<String>, i64)> =
        sqlx::query_as("SELECT parent_id, position FROM folders WHERE id = ?")
            .bind(&folder_id)
            .fetch_optional(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
    let Some((old_parent, old_position)) = current else {
        return Err("No se encontró la carpeta".into());
    };
    let target_position = if old_parent == parent_id && old_position < position {
        position - 1
    } else {
        position
    }
    .max(0);

    sqlx::query("UPDATE folders SET parent_id = ?, position = 999999 WHERE id = ?")
        .bind(&parent_id)
        .bind(&folder_id)
        .execute(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
    if old_parent != parent_id {
        reindex_folder_children(&mut transaction, &old_parent).await?;
    }

    let mut siblings: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM folders \
         WHERE ((? IS NULL AND parent_id IS NULL) OR parent_id = ?) AND id != ? \
         ORDER BY position ASC, created_at ASC, id ASC",
    )
    .bind(&parent_id)
    .bind(&parent_id)
    .bind(&folder_id)
    .fetch_all(&mut *transaction)
    .await
    .map_err(|e| e.to_string())?;
    // Insertar el identificador en la nueva posición y renumerar todos los hermanos.
    siblings.insert(
        (target_position as usize).min(siblings.len()),
        folder_id.clone(),
    );

    for (position, sibling_id) in siblings.iter().enumerate() {
        sqlx::query("UPDATE folders SET position = ? WHERE id = ?")
            .bind(position as i64)
            .bind(sibling_id)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
    }
    transaction.commit().await.map_err(|e| e.to_string())
}

/// Elimina definitivamente un registro de la tabla `documents`.
///
/// # Parámetros
/// - `doc_id`: Identificador del documento a borrar.
///
/// # Retorno
/// `Ok(())` tras ejecutar el `DELETE` (idempotente si el registro no existe).
///
/// # Errores
/// Propaga errores de acceso al pool o de ejecución SQL.
#[tauri::command]
pub async fn remove_doc(doc_id: String) -> Result<(), String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    sqlx::query("DELETE FROM documents WHERE id = ?")
        .bind(&doc_id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Quita un documento de la vista de biblioteca guardando un snapshot en papelera.
///
/// # Parámetros
/// - `doc_id`: Identificador del documento a retirar.
///
/// # Retorno
/// `Ok(())` cuando `in_library` pasa a `0` y el vínculo de carpeta se elimina.
///
/// # Errores
/// Devuelve error si `doc_id` está vacío, el documento no existe o falla la transacción.
#[tauri::command]
pub async fn remove_from_library(doc_id: String) -> Result<(), String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    remove_from_library_inner(pool, doc_id).await
}

/// Implementación transaccional de `remove_from_library` sobre un `SqlitePool` explícito.
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
/// - `doc_id`: Identificador del documento a quitar de Archivos.
///
/// # Retorno
/// `Ok(())` una vez guardado el snapshot, actualizado `in_library = 0` y
/// desvinculado de su carpeta.
///
/// # Errores
/// Devuelve error si `doc_id` está vacío, si el documento no se encuentra o si
/// falla alguna sentencia SQL / commit.
///
/// # Casos
/// - Si el documento estaba en una carpeta con `kind = 'synced'`, añade su ruta
///   a `ignored_synced_paths` para que el siguiente sync no lo vuelva a importar.
/// - Desvincula el registro usando `unlink_document_from_folder_at` para evitar
///   un segundo `SELECT` sobre `folder_docs`.
pub(crate) async fn remove_from_library_inner(
    pool: &sqlx::SqlitePool,
    doc_id: String,
) -> Result<(), String> {
    if doc_id.trim().is_empty() {
        return Err("El id del documento no puede estar vacío".into());
    }
    let mut transaction = pool.begin().await.map_err(|e| e.to_string())?;

    // Snapshot antes del cambio.
    let doc: Option<crate::db::models::DocumentRecord> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {} FROM documents WHERE id = ?",
            crate::db::models::DOCUMENT_COLUMNS
        )))
        .bind(&doc_id)
        .fetch_optional(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
    let Some(doc) = doc else {
        return Err("No se encontró el documento".into());
    };

    let folder_doc: Option<(String, String, i64)> =
        sqlx::query_as("SELECT folder_id, doc_id, position FROM folder_docs WHERE doc_id = ?")
            .bind(&doc_id)
            .fetch_optional(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;

    crate::commands::trash::push(
        &mut transaction,
        "document",
        &format!("Quitar «{}» de Archivos", doc.title),
        &serde_json::json!({
            "document": doc,
            "folderDoc": folder_doc.as_ref().map(|(f, d, p)| serde_json::json!({
                "folderId": f, "docId": d, "position": p
            })),
        }),
    )
    .await?;

    let in_synced_folder: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM folder_docs \
         JOIN folders ON folders.id = folder_docs.folder_id \
         WHERE folder_docs.doc_id = ? AND folders.kind = 'synced' LIMIT 1",
    )
    .bind(&doc_id)
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|e| e.to_string())?;

    let result = sqlx::query("UPDATE documents SET in_library = 0 WHERE id = ?")
        .bind(&doc_id)
        .execute(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
    if result.rows_affected() == 0 {
        return Err("No se encontró el documento".into());
    }

    unlink_document_from_folder_at(
        &mut transaction,
        &doc_id,
        folder_doc
            .as_ref()
            .map(|(folder_id, _, position)| (folder_id.clone(), *position)),
    )
    .await?;
    if in_synced_folder.is_some() {
        sqlx::query("INSERT OR IGNORE INTO ignored_synced_paths (path) VALUES (?)")
            .bind(&doc.path)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
    }
    transaction.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}

/// Reemplaza la categoría asignada a un documento en `document_categories`.
///
/// # Parámetros
/// - `doc_id`: Identificador del documento.
/// - `category_id`: Nueva categoría principal, o `None` para dejarlo sin categoría.
///
/// # Retorno
/// `Ok(())` cuando `document_categories` y la columna heredada
/// `documents.category_id` quedan sincronizadas.
///
/// # Errores
/// Devuelve error si el documento no existe en `documents` o si falla SQLite.
///
/// # Casos
/// - Actualiza `documents.category_id` con el primer registro restante en
///   `document_categories` ordenado por `rowid` para mantener compatibilidad.
#[tauri::command]
pub async fn assign_category(doc_id: String, category_id: Option<String>) -> Result<(), String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    let mut transaction = pool.begin().await.map_err(|e| e.to_string())?;
    let result = sqlx::query("DELETE FROM document_categories WHERE doc_id = ?")
        .bind(&doc_id)
        .execute(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
    if result.rows_affected() == 0
        && sqlx::query_scalar::<_, i64>("SELECT 1 FROM documents WHERE id = ?")
            .bind(&doc_id)
            .fetch_optional(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?
            .is_none()
    {
        return Err("No se encontró el documento".into());
    }
    if let Some(category_id) = category_id {
        sqlx::query(
            "INSERT OR IGNORE INTO document_categories (doc_id, category_id) VALUES (?, ?)",
        )
        .bind(&doc_id)
        .bind(category_id)
        .execute(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
    }
    sqlx::query(
        "UPDATE documents SET category_id = ( \
           SELECT category_id FROM document_categories \
           WHERE doc_id = ? ORDER BY rowid LIMIT 1 \
         ) WHERE id = ?",
    )
    .bind(&doc_id)
    .bind(&doc_id)
    .execute(&mut *transaction)
    .await
    .map_err(|e| e.to_string())?;
    transaction.commit().await.map_err(|e| e.to_string())
}

/// Limpia la lista de documentos recientes (`in_recent = 0`, `last_opened = NULL`).
///
/// # Retorno
/// `Ok(())` tras actualizar todos los registros de `documents`.
///
/// # Errores
/// Propaga errores de acceso al pool o de ejecución SQL.
#[tauri::command]
pub async fn clear_recent_docs() -> Result<(), String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    sqlx::query("UPDATE documents SET in_recent = 0, last_opened = NULL")
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Quita un único documento de la lista de recientes sin borrarlo de la biblioteca.
///
/// # Parámetros
/// - `doc_id`: Identificador del documento.
///
/// # Retorno
/// `Ok(())` si se actualizó la fila del documento.
///
/// # Errores
/// Devuelve error si el documento no existe (`rows_affected() == 0`) o falla SQLite.
#[tauri::command]
pub async fn remove_recent_doc(doc_id: String) -> Result<(), String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    let result = sqlx::query("UPDATE documents SET in_recent = 0 WHERE id = ?")
        .bind(doc_id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
    if result.rows_affected() == 0 {
        return Err("No se encontró el documento".into());
    }
    Ok(())
}

// ─────────────────────────────────────────────────────────────────────────────
// Renombrado externo con detección de colisiones
// ─────────────────────────────────────────────────────────────────────────────

/// Actualiza en base de datos las rutas afectadas tras un renombrado externo en disco.
///
/// # Parámetros
/// - `old_path`: Ruta anterior del archivo o directorio.
/// - `new_path`: Nueva ruta en disco (se canonicaliza si es posible).
///
/// # Retorno
/// `Ok(true)` si se actualizaron registros; `Ok(false)` si la ruta no cambió,
/// no existe en destino o no había entradas coincidentes en SQLite.
///
/// # Errores
/// Propaga errores de acceso al pool o de `update_paths_after_rename_inner`.
pub async fn update_paths_after_rename(
    old_path: &std::path::Path,
    new_path: &std::path::Path,
) -> Result<bool, String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    let normalized_new = std::fs::canonicalize(new_path).unwrap_or_else(|_| new_path.to_path_buf());
    update_paths_after_rename_inner(pool, old_path, &normalized_new).await
}

/// Implementación transaccional de `update_paths_after_rename` sobre un `SqlitePool` explícito.
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
/// - `old_path`: Ruta previa del archivo o carpeta.
/// - `new_path`: Ruta nueva (ya normalizada/canónica) que debe existir en disco.
///
/// # Retorno
/// `Ok(true)` si al menos un documento, carpeta, estado de sync o ruta ignorada
/// fue reubicado; `Ok(false)` si no hubo cambios aplicables.
///
/// # Errores
/// Propaga errores SQL ocurridos al consultar, fusionar o actualizar rutas.
///
/// # Casos
/// - Usa `LIKE` escapado como superconjunto y filtra con `rebase_path`
///   (`Path::strip_prefix`) en Rust para evitar falsos positivos de prefijo.
/// - Ante colisión de documentos (`new_path` ya existe bajo otro `id`), fusiona
///   marcadores, comentarios, vínculos de carpeta, categorías y el máximo de
///   `in_recent`, y luego elimina el duplicado.
/// - Ante colisión en `folders`, conserva el registro existente y registra aviso.
/// - Ante colisión en `synced_file_state` o `ignored_synced_paths`, elimina la
///   fila antigua para evitar violar unicidad.
pub async fn update_paths_after_rename_inner(
    pool: &sqlx::SqlitePool,
    old_path: &std::path::Path,
    new_path: &std::path::Path,
) -> Result<bool, String> {
    if old_path == new_path || !new_path.exists() {
        return Ok(false);
    }

    // El filtro SQL es un **superconjunto** de `strip_prefix`: `LIKE` no
    // distingue mayúsculas y trata `%` y `_` del patrón como comodines, así que
    // puede traer de más (`/libros` para `/lib`) pero nunca de menos. El
    // `rebase_path` de abajo decide. El separador final se recorta porque
    // `Path::strip_prefix("/lib/")` también acepta `/lib`.
    let prefix = old_path
        .to_string_lossy()
        .trim_end_matches(['/', '\\'])
        .to_string();

    let documents: Vec<(String, String)> =
        sqlx::query_as("SELECT id, path FROM documents WHERE path LIKE ? || '%' ESCAPE '\\'")
            .bind(like_prefix(&prefix))
            .fetch_all(pool)
            .await
            .map_err(|e| e.to_string())?;
    let folders: Vec<(String, String)> = sqlx::query_as(
        "SELECT id, path FROM folders WHERE path IS NOT NULL AND path LIKE ? || '%' ESCAPE '\\'",
    )
    .bind(like_prefix(&prefix))
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;
    let file_states: Vec<String> = sqlx::query_scalar(
        "SELECT path FROM synced_file_state WHERE path LIKE ? || '%' ESCAPE '\\'",
    )
    .bind(like_prefix(&prefix))
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;
    let ignored_paths: Vec<String> = sqlx::query_scalar(
        "SELECT path FROM ignored_synced_paths WHERE path LIKE ? || '%' ESCAPE '\\'",
    )
    .bind(like_prefix(&prefix))
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;

    let rebased_documents: Vec<(String, String)> = documents
        .into_iter()
        .filter_map(|(id, path)| {
            rebase_path(std::path::Path::new(&path), old_path, new_path)
                .map(|new| (id, new.to_string_lossy().into_owned()))
        })
        .collect();
    let rebased_folders: Vec<(String, String)> = folders
        .into_iter()
        .filter_map(|(id, path)| {
            rebase_path(std::path::Path::new(&path), old_path, new_path)
                .map(|new| (id, new.to_string_lossy().into_owned()))
        })
        .collect();
    let rebased_states: Vec<(String, String)> = file_states
        .into_iter()
        .filter_map(|path| {
            rebase_path(std::path::Path::new(&path), old_path, new_path)
                .map(|new| (path, new.to_string_lossy().into_owned()))
        })
        .collect();
    let rebased_ignored_paths: Vec<(String, String)> = ignored_paths
        .into_iter()
        .filter_map(|path| {
            rebase_path(std::path::Path::new(&path), old_path, new_path)
                .map(|new| (path, new.to_string_lossy().into_owned()))
        })
        .collect();

    if rebased_documents.is_empty()
        && rebased_folders.is_empty()
        && rebased_states.is_empty()
        && rebased_ignored_paths.is_empty()
    {
        return Ok(false);
    }

    let mut transaction = pool.begin().await.map_err(|e| e.to_string())?;

    for (id, path) in &rebased_documents {
        let title = std::path::Path::new(path)
            .file_name()
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or("Documento.pdf");

        // Colisión: la nueva ruta ya está registrada bajo otro id. Fusionamos
        // anotaciones y categoría, y eliminamos el registro duplicado. Antes
        // se dejaba con `UPDATE OR IGNORE` y el siguiente sync podía duplicar.
        let collision: Option<String> =
            sqlx::query_scalar("SELECT id FROM documents WHERE path = ? AND id != ?")
                .bind(path)
                .bind(id)
                .fetch_optional(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;

        if let Some(other_id) = collision {
            sqlx::query("UPDATE bookmarks SET doc_id = ? WHERE doc_id = ?")
                .bind(&other_id)
                .bind(id)
                .execute(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;
            sqlx::query("UPDATE comments SET doc_id = ? WHERE doc_id = ?")
                .bind(&other_id)
                .bind(id)
                .execute(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;
            merge_folder_links(&mut transaction, id, &other_id).await?;
            sqlx::query(
                "INSERT OR IGNORE INTO document_categories (doc_id, category_id) \
                 SELECT ?, category_id FROM document_categories WHERE doc_id = ?",
            )
            .bind(&other_id)
            .bind(id)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
            sqlx::query(
                "UPDATE documents SET category_id = ( \
                   SELECT category_id FROM document_categories \
                   WHERE doc_id = ? ORDER BY rowid LIMIT 1 \
                 ) WHERE id = ?",
            )
            .bind(&other_id)
            .bind(&other_id)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
            sqlx::query("UPDATE documents SET in_recent = MAX(in_recent, (SELECT in_recent FROM documents WHERE id = ?)) WHERE id = ?")
                .bind(id).bind(&other_id)
                .execute(&mut *transaction).await.map_err(|e| e.to_string())?;
            sqlx::query("DELETE FROM documents WHERE id = ?")
                .bind(id)
                .execute(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;
            eprintln!(
                "[rename] Documento {id} fusionado con {other_id} por colisión de ruta {path}"
            );
            continue;
        }

        let result = sqlx::query("UPDATE documents SET path = ?, title = ? WHERE id = ?")
            .bind(path)
            .bind(title)
            .bind(id)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
        if result.rows_affected() == 0 {
            eprintln!("[rename] Documento {id} no actualizado");
        }
    }

    // Tras los documentos, actualizar carpetas, estado de sync y rutas ignoradas
    // resolviendo colisiones de clave única sin abortar la transacción.
    for (id, path) in &rebased_folders {
        let name = std::path::Path::new(path)
            .file_name()
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or("Carpeta");
        let collision: Option<String> =
            sqlx::query_scalar("SELECT id FROM folders WHERE path = ? AND id != ?")
                .bind(path)
                .bind(id)
                .fetch_optional(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;
        if collision.is_some() {
            eprintln!("[rename] Carpeta {id} no actualizada (colisión con {path})");
            continue;
        }
        sqlx::query("UPDATE folders SET path = ?, name = ? WHERE id = ?")
            .bind(path)
            .bind(name)
            .bind(id)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
    }

    for (old, new) in &rebased_states {
        let collision: Option<String> =
            sqlx::query_scalar("SELECT path FROM synced_file_state WHERE path = ?")
                .bind(new)
                .fetch_optional(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;
        if collision.is_some() {
            sqlx::query("DELETE FROM synced_file_state WHERE path = ?")
                .bind(old)
                .execute(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;
            continue;
        }
        sqlx::query("UPDATE synced_file_state SET path = ? WHERE path = ?")
            .bind(new)
            .bind(old)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
    }

    for (old, new) in &rebased_ignored_paths {
        let collision: Option<String> =
            sqlx::query_scalar("SELECT path FROM ignored_synced_paths WHERE path = ?")
                .bind(new)
                .fetch_optional(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;
        if collision.is_some() {
            sqlx::query("DELETE FROM ignored_synced_paths WHERE path = ?")
                .bind(old)
                .execute(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;
            continue;
        }
        sqlx::query("UPDATE ignored_synced_paths SET path = ? WHERE path = ?")
            .bind(new)
            .bind(old)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
    }

    transaction.commit().await.map_err(|e| e.to_string())?;
    Ok(true)
}

/// Sustituye el prefijo `old_path` de `path` por `new_path` a nivel de componentes.
///
/// # Parámetros
/// - `path`: Ruta almacenada candidata a reubicarse.
/// - `old_path`: Prefijo de directorio o archivo renombrado.
/// - `new_path`: Nuevo prefijo de destino.
///
/// # Retorno
/// `Some(nueva_ruta)` si `old_path` es prefijo real de `path`, o `None` en caso contrario.
///
/// # Casos límite
/// - Cuando `path == old_path` (sufijo vacío), devuelve `new_path` directamente
///   en lugar de llamar a `join("")`, que añadiría un separador final.
fn rebase_path(
    path: &std::path::Path,
    old_path: &std::path::Path,
    new_path: &std::path::Path,
) -> Option<std::path::PathBuf> {
    let suffix = path.strip_prefix(old_path).ok()?;
    // `join("")` añadiría un separador final; la ruta renombrada es la ruta.
    if suffix.as_os_str().is_empty() {
        return Some(new_path.to_path_buf());
    }
    Some(new_path.join(suffix))
}

/// Comprueba si `path` coincide con o desciende de alguna ruta ignorada.
///
/// # Parámetros
/// - `path`: Ruta a evaluar.
/// - `ignored_paths`: Lista de rutas excluidas almacenadas en `ignored_synced_paths`.
///
/// # Retorno
/// `true` si algún elemento de `ignored_paths` es prefijo por componentes de `path`.
fn is_ignored_path(path: &std::path::Path, ignored_paths: &[std::path::PathBuf]) -> bool {
    ignored_paths
        .iter()
        .any(|ignored| path.starts_with(ignored))
}

/// Contenido de una carpeta: sus subcarpetas y, por directorio, sus PDF.
type FolderContents = (
    Vec<std::path::PathBuf>,
    std::collections::HashMap<String, Vec<String>>,
);

/// Recorre recursivamente una carpeta devolviendo subdirectorios y archivos PDF agrupados.
///
/// # Parámetros
/// - `folder`: Ruta del directorio raíz a inspeccionar.
///
/// # Retorno
/// Tupla `(directories, files_by_directory)` con `folder` incluido como primer directorio.
///
/// # Errores
/// Devuelve `std::io::Error` (`NotFound`) si `folder` no es un directorio, o
/// cualquier error de E/S al leer entradas con `std::fs::read_dir`.
///
/// # Casos límite
/// - Solo incluye archivos regulares (`file_type.is_file()`) cuya extensión sea
///   `.pdf` (comparación insensible a mayúsculas).
/// - Usa `entry.file_type()` para no seguir symlinks de directorio indefinidamente.
fn collect_folder_contents(folder: &std::path::Path) -> std::io::Result<FolderContents> {
    /// Recorre recursivamente un directorio acumulando subdirectorios y rutas PDF.
    fn visit(
        dir: &std::path::Path,
        directories: &mut Vec<std::path::PathBuf>,
        files: &mut std::collections::HashMap<String, Vec<String>>,
    ) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let file_type = entry.file_type()?;
            let path = entry.path();
            if file_type.is_dir() {
                directories.push(path.clone());
                visit(&path, directories, files)?;
            } else if file_type.is_file()
                && path
                    .extension()
                    .and_then(std::ffi::OsStr::to_str)
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
            {
                files
                    .entry(dir.to_string_lossy().into_owned())
                    .or_default()
                    .push(path.to_string_lossy().into_owned());
            }
        }
        Ok(())
    }

    if !folder.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "la ruta vinculada ya no existe",
        ));
    }
    let mut directories = vec![folder.to_path_buf()];
    let mut files = std::collections::HashMap::new();
    visit(folder, &mut directories, &mut files)?;
    Ok((directories, files))
}

// ─────────────────────────────────────────────────────────────────────────────
// Export / Import
// ─────────────────────────────────────────────────────────────────────────────

/// Carga útil JSON completa generada al exportar la biblioteca.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPayload {
    /// Versión del esquema de exportación (`EXPORT_VERSION`).
    pub version: u32,
    /// Marca de tiempo de exportación en milisegundos desde `UNIX_EPOCH`.
    pub exported_at: i64,
    /// Categorías configuradas en la biblioteca.
    pub categories: Vec<ExportCategory>,
    /// Carpetas temporales y sincronizadas.
    pub folders: Vec<ExportFolder>,
    /// Documentos registrados junto con metadatos y preferencias de lectura.
    pub documents: Vec<ExportDocument>,
    /// Vínculos y posiciones entre carpetas y documentos.
    pub folder_docs: Vec<ExportFolderDoc>,
    /// Marcadores guardados por documento.
    pub bookmarks: Vec<ExportBookmark>,
    /// Comentarios o notas asociadas a documentos y páginas.
    pub comments: Vec<ExportComment>,
    /// Rutas ignoradas de carpetas sincronizadas (compatibilidad con v1+).
    #[serde(default)]
    pub ignored_synced_paths: Vec<String>,
    /// Caché de estado de archivos sincronizados para evitar re-escaneos innecesarios.
    #[serde(default)]
    pub synced_file_state: Vec<ExportSyncedFileState>,
}

/// Estado serializable de un archivo sincronizado dentro del archivo de exportación.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ExportSyncedFileState {
    pub path: String,
    pub size_bytes: i64,
    pub modified_at: i64,
    pub error: Option<String>,
    #[serde(default)]
    pub device_id: Option<i64>,
    #[serde(default)]
    pub inode: Option<i64>,
}

/// Categoría serializable dentro de `ExportPayload`.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ExportCategory {
    pub id: String,
    pub name: String,
    pub color: String,
    pub position: i64,
}

/// Carpeta serializable dentro de `ExportPayload`.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ExportFolder {
    pub id: String,
    pub parent_id: Option<String>,
    pub name: String,
    pub kind: String,
    pub path: Option<String>,
    pub expanded: bool,
    pub position: i64,
    pub created_at: i64,
}

/// Documento serializable dentro de `ExportPayload`.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ExportDocument {
    pub id: String,
    pub path: String,
    pub title: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    pub pages: i64,
    pub size_bytes: Option<i64>,
    #[serde(default, skip_serializing)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub category_ids: sqlx::types::Json<Vec<String>>,
    pub last_page: i64,
    pub last_zoom: f64,
    pub in_library: bool,
    pub in_recent: bool,
    pub created_at: i64,
    /// Campos añadidos en la versión 2 del formato. `serde(default)` mantiene la
    /// lectura de los archivos de la versión 1, que no los traían: antes se
    /// perdían al exportar (huella, última apertura, vista y orden de la raíz).
    #[serde(default)]
    pub hash: Option<String>,
    #[serde(default)]
    pub last_opened: Option<i64>,
    #[serde(default)]
    pub view: Option<serde_json::Value>,
    #[serde(default)]
    pub position: i64,
    #[serde(default)]
    pub view_state: Option<serde_json::Value>,
}

/// Valor por defecto para `ExportDocument::kind` al deserializar exportaciones antiguas.
///
/// # Retorno
/// La cadena `"pdf"`.
fn default_kind() -> String {
    "pdf".to_string()
}

/// Vínculo serializable entre carpeta y documento (`folder_docs`).
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ExportFolderDoc {
    pub folder_id: String,
    pub doc_id: String,
    pub position: i64,
}

/// Marcador serializable dentro de `ExportPayload`.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ExportBookmark {
    pub id: String,
    pub doc_id: String,
    pub page: i64,
    pub name: String,
    pub created_at: i64,
}

/// Comentario o nota serializable dentro de `ExportPayload`.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ExportComment {
    pub id: String,
    pub doc_id: String,
    pub page: Option<i64>,
    pub text: String,
    pub created_at: i64,
}

/// Resumen estadístico devuelto al finalizar una importación de biblioteca.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    /// Registros nuevos insertados (o categorías actualizadas por upsert).
    pub inserted: usize,
    /// Registros existentes reutilizados o relaciones omitidas por inconsistencia.
    pub skipped: usize,
}

/// Versión del formato de exportación. La 4 añade el tipo de documento y el
/// estado de vista específico del módulo, manteniendo compatibilidad con los
/// formatos anteriores.
const EXPORT_VERSION: u32 = 4;

/// Exporta la totalidad de la biblioteca a una cadena JSON formateada.
///
/// # Retorno
/// Documento JSON (`ExportPayload`) listo para guardarse o respaldarse.
///
/// # Errores
/// Propaga errores de acceso al pool, consultas SQL o serialización `serde_json`.
#[tauri::command]
pub async fn export_library() -> Result<String, String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    export_library_inner(pool).await
}

/// Implementación interna de `export_library` sobre un `SqlitePool` explícito.
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
///
/// # Retorno
/// JSON indentado con todas las tablas exportables y `EXPORT_VERSION`.
///
/// # Errores
/// Propaga errores SQL al leer cada tabla o errores de serialización JSON.
///
/// # Casos
/// - Incluye `category_ids` como arreglo JSON mediante `json_group_array`
///   manteniendo además `category_id` para compatibilidad con esquemas previos.
/// - Exporta `ignored_synced_paths` y `synced_file_state` ordenados por `path`
///   para que la salida sea determinista.
async fn export_library_inner(pool: &sqlx::SqlitePool) -> Result<String, String> {
    let categories: Vec<ExportCategory> =
        sqlx::query_as("SELECT id, name, color, position FROM categories ORDER BY position ASC")
            .fetch_all(pool)
            .await
            .map_err(|e| e.to_string())?;

    let folders: Vec<ExportFolder> = sqlx::query_as(
        "SELECT id, parent_id, name, kind, path, expanded, position, created_at \
         FROM folders ORDER BY parent_id IS NULL DESC, position ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;

    let documents: Vec<ExportDocument> = sqlx::query_as(
        "SELECT id, path, title, kind, pages, size_bytes, category_id, \
                COALESCE((SELECT json_group_array(category_id) \
                          FROM document_categories WHERE doc_id = documents.id), '[]') \
                    AS category_ids, \
                last_page, last_zoom, in_library, in_recent, created_at, hash, last_opened, \
                view_json AS view, position, view_state \
         FROM documents ORDER BY created_at ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;

    let folder_docs: Vec<ExportFolderDoc> = sqlx::query_as(
        "SELECT folder_id, doc_id, position FROM folder_docs \
         ORDER BY folder_id, position ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;

    let bookmarks: Vec<ExportBookmark> =
        sqlx::query_as("SELECT id, doc_id, page, name, created_at FROM bookmarks")
            .fetch_all(pool)
            .await
            .map_err(|e| e.to_string())?;

    let comments: Vec<ExportComment> =
        sqlx::query_as("SELECT id, doc_id, page, text, created_at FROM comments")
            .fetch_all(pool)
            .await
            .map_err(|e| e.to_string())?;
    let ignored_synced_paths: Vec<String> =
        sqlx::query_scalar("SELECT path FROM ignored_synced_paths ORDER BY path")
            .fetch_all(pool)
            .await
            .map_err(|e| e.to_string())?;
    let synced_file_state: Vec<ExportSyncedFileState> = sqlx::query_as(
        "SELECT path, size_bytes, modified_at, error, device_id, inode \
         FROM synced_file_state ORDER BY path",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;

    let payload = ExportPayload {
        version: EXPORT_VERSION,
        exported_at: now_ms(),
        categories,
        folders,
        documents,
        folder_docs,
        bookmarks,
        comments,
        ignored_synced_paths,
        synced_file_state,
    };

    serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())
}

/// Diagnóstico de un conjunto de carpetas que no se pudieron ordenar.
/// Separa las causas para que el mensaje al usuario sea accionable.
struct TopologyError {
    /// Carpetas cuyo `parent_id` no existe en el payload: `(id, name, parent_id)`.
    missing_parents: Vec<(String, String, String)>,
    /// Carpetas involucradas en algún ciclo de herencia: `(id, name)`.
    cycles: Vec<(String, String)>,
}

impl TopologyError {
    /// Indica si no se detectaron padres faltantes ni ciclos.
    ///
    /// # Retorno
    /// `true` cuando ambas listas de error están vacías.
    fn is_empty(&self) -> bool {
        self.missing_parents.is_empty() && self.cycles.is_empty()
    }

    /// Formatea el diagnóstico en un mensaje legible para mostrar al usuario.
    ///
    /// # Retorno
    /// Texto en español describiendo cada carpeta huérfana y/o en ciclo.
    fn render(&self) -> String {
        let mut parts: Vec<String> = Vec::new();

        if !self.missing_parents.is_empty() {
            let items: Vec<String> = self
                .missing_parents
                .iter()
                .map(|(id, name, parent)| format!("«{name}» ({id}) → padre {parent} no presente"))
                .collect();
            parts.push(format!(
                "Carpetas con padre inexistente: {}",
                items.join("; ")
            ));
        }

        if !self.cycles.is_empty() {
            let items: Vec<String> = self
                .cycles
                .iter()
                .map(|(id, name)| format!("«{name}» ({id})"))
                .collect();
            parts.push(format!("Carpetas en un ciclo: {}", items.join("; ")));
        }

        format!("No se puede importar. {}", parts.join(" "))
    }
}

/// Analiza la integridad del grafo de carpetas antes de importarlo.
///
/// # Parámetros
/// - `folders`: Lista de carpetas deserializadas desde `ExportPayload`.
///
/// # Retorno
/// Estructura `TopologyError` con padres inexistentes y ciclos detectados.
///
/// # Casos límite
/// - Las carpetas que ya reportan padre inexistente se excluyen del chequeo de
///   ciclos para evitar diagnósticos redundantes.
/// - Ordena y deduplica `cycles` para producir mensajes estables.
fn analyze_topology(folders: &[ExportFolder]) -> TopologyError {
    use std::collections::{HashMap, HashSet};

    // Índice id → &ExportFolder para evitar O(N²) en las búsquedas.
    let by_id: HashMap<&str, &ExportFolder> = folders.iter().map(|f| (f.id.as_str(), f)).collect();
    let ids: HashSet<&str> = by_id.keys().copied().collect();

    let mut missing_parents: Vec<(String, String, String)> = Vec::new();
    let mut folder_ids_with_missing_parent: HashSet<&str> = HashSet::new();
    for folder in folders {
        if let Some(parent) = folder.parent_id.as_deref()
            && !ids.contains(parent)
        {
            missing_parents.push((folder.id.clone(), folder.name.clone(), parent.to_string()));
            folder_ids_with_missing_parent.insert(folder.id.as_str());
        }
    }

    // Detección de ciclos: seguir la cadena de padres desde cada carpeta.
    // Excluimos las que ya tienen padre inexistente.
    let mut cycles: Vec<(String, String)> = Vec::new();
    for folder in folders {
        if folder_ids_with_missing_parent.contains(folder.id.as_str()) {
            continue;
        }
        let mut visited: HashSet<&str> = HashSet::new();
        let mut current = Some(folder.id.as_str());
        let mut in_cycle = false;
        while let Some(id) = current {
            if !visited.insert(id) {
                in_cycle = true;
                break;
            }
            let Some(f) = by_id.get(id) else {
                break;
            };
            current = f.parent_id.as_deref();
        }
        if in_cycle {
            cycles.push((folder.id.clone(), folder.name.clone()));
        }
    }
    cycles.sort();
    cycles.dedup();

    TopologyError {
        missing_parents,
        cycles,
    }
}

/// Ordena carpetas por profundidad para que un padre siempre se inserte antes
/// que sus hijos. Devuelve error si alguna carpeta tiene un padre inexistente
/// o si el grafo forma un ciclo.
///
/// # Parámetros
/// - `folders`: Lista de carpetas a ordenar.
///
/// # Retorno
/// Vector de referencias a `ExportFolder` en orden topológico (algoritmo de Kahn).
///
/// # Errores
/// Devuelve el mensaje renderizado por `TopologyError::render` si la jerarquía
/// es inválida, o un error interno si tras el recorrido quedara alguna carpeta
/// sin procesar.
fn topological_sort_folders(folders: &[ExportFolder]) -> Result<Vec<&ExportFolder>, String> {
    let topology = analyze_topology(folders);
    if !topology.is_empty() {
        return Err(topology.render());
    }

    use std::collections::{HashMap, VecDeque};

    // Kahn: las raíces entran en la cola y cada carpeta se emite cuando ya lo ha
    // hecho su padre. Antes se recalculaban las profundidades por pasadas hasta
    // que no hubiera progreso, lo que es O(N²) con una cadena larga.
    let mut children: HashMap<&str, Vec<&ExportFolder>> = HashMap::new();
    let mut queue: VecDeque<&ExportFolder> = VecDeque::new();
    for folder in folders {
        match folder.parent_id.as_deref() {
            None => queue.push_back(folder),
            Some(parent) => children.entry(parent).or_default().push(folder),
        }
    }

    let mut ordered: Vec<&ExportFolder> = Vec::with_capacity(folders.len());
    while let Some(folder) = queue.pop_front() {
        ordered.push(folder);
        if let Some(kids) = children.remove(folder.id.as_str()) {
            queue.extend(kids);
        }
    }

    if ordered.len() != folders.len() {
        let missing: Vec<&str> = folders
            .iter()
            .filter(|f| !ordered.iter().any(|seen| seen.id == f.id))
            .map(|f| f.id.as_str())
            .collect();
        return Err(format!(
            "Error interno: {} carpetas sin orden asignado tras la validación: {}",
            missing.len(),
            missing.join(", "),
        ));
    }

    Ok(ordered)
}

/// Importa una biblioteca desde una cadena JSON en modo `"merge"` o `"replace"`.
///
/// # Parámetros
/// - `json`: Contenido JSON de un `ExportPayload`.
/// - `mode`: `"replace"` borra la biblioteca actual antes de importar; cualquier
///   otro valor fusiona con los datos existentes.
///
/// # Retorno
/// `ImportSummary` con los contadores de elementos insertados y omitidos.
///
/// # Errores
/// Propaga errores de acceso al pool, JSON inválido, versión no soportada,
/// topología inválida o fallos SQLite.
#[tauri::command]
pub async fn import_library(json: String, mode: String) -> Result<ImportSummary, String> {
    let pool = db::pool().await.map_err(|e| e.to_string())?;
    import_library_inner(pool, json, mode).await
}

/// Implementación transaccional de `import_library` sobre un `SqlitePool` explícito.
///
/// # Parámetros
/// - `pool`: Pool SQLite de la biblioteca.
/// - `json`: Cadena JSON con la carga `ExportPayload`.
/// - `mode`: `"replace"` para reemplazo total o `"merge"` para fusión.
///
/// # Retorno
/// `ImportSummary` indicando elementos `inserted` y `skipped`.
///
/// # Errores
/// Devuelve error si el JSON no deserializa, si `payload.version > EXPORT_VERSION`,
/// si la jerarquía de carpetas contiene ciclos o padres faltantes, o si falla
/// alguna sentencia SQL / commit.
///
/// # Casos
/// - En modo `"replace"`, limpia todas las tablas en orden seguro e inserta una
///   categoría `"General"` por defecto si el payload no incluye categorías.
/// - Remapea IDs de carpetas y documentos cuando ya existe una fila con la
///   misma ruta en modo fusión.
/// - Ignora relaciones documento-categoría cuya categoría no exista (compatible
///   con exportaciones antiguas).
/// - Al finalizar renormaliza las posiciones (`0..N`) de los documentos en la raíz.
async fn import_library_inner(
    pool: &sqlx::SqlitePool,
    json: String,
    mode: String,
) -> Result<ImportSummary, String> {
    let payload: ExportPayload =
        serde_json::from_str(&json).map_err(|e| format!("JSON inválido: {e}"))?;
    if payload.version > EXPORT_VERSION {
        return Err(format!(
            "El archivo es de una versión más nueva ({}) que esta app ({})",
            payload.version, EXPORT_VERSION,
        ));
    }

    // Validar la topología antes de abrir la transacción para no dejar la BD
    // a medias si el JSON tiene un ciclo o un padre inexistente.
    let ordered_folders = topological_sort_folders(&payload.folders)?;

    let mut transaction = pool.begin().await.map_err(|e| e.to_string())?;
    let mut inserted = 0usize;
    let mut skipped = 0usize;
    let mut document_ids = std::collections::HashMap::<String, String>::new();
    let mut folder_ids = std::collections::HashMap::<String, String>::new();

    if mode == "replace" {
        for table in [
            "bookmarks",
            "comments",
            "folder_docs",
            "folders",
            "documents",
            "categories",
            // Rutas que ya no existen tras el reemplazo. Limpiarlas evita que
            // el sync ignore archivos nuevos por rutas antiguas.
            "ignored_synced_paths",
            "synced_file_state",
        ] {
            // Los nombres vienen de la lista literal de arriba, no del usuario.
            sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM {table}")))
                .execute(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;
        }
        if payload.categories.is_empty() {
            sqlx::query(
                "INSERT INTO categories (id, name, color, position) \
                 VALUES ('category-default', 'General', '#888888', 0)",
            )
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
            inserted += 1;
        }
    }

    for category in &payload.categories {
        let result = sqlx::query(
            "INSERT INTO categories (id, name, color, position) VALUES (?, ?, ?, ?) \
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, \
             color = excluded.color, position = excluded.position",
        )
        .bind(&category.id)
        .bind(&category.name)
        .bind(&category.color)
        .bind(category.position)
        .execute(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
        if result.rows_affected() > 0 {
            inserted += 1;
        } else {
            skipped += 1;
        }
    }

    // Reutilizar el ID existente por coincidencia de id o ruta evita duplicar
    // carpetas sincronizadas al fusionar dos bibliotecas.
    for folder in ordered_folders {
        let stored_id: Option<String> = sqlx::query_scalar(
            "SELECT id FROM folders WHERE id = ? OR (path IS NOT NULL AND path = ?)",
        )
        .bind(&folder.id)
        .bind(&folder.path)
        .fetch_optional(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
        let stored_id = if let Some(id) = stored_id {
            sqlx::query(
                "UPDATE folders SET parent_id = ?, name = ?, kind = ?, path = ?, \
                 expanded = ?, position = ?, created_at = ? WHERE id = ?",
            )
            .bind(
                folder
                    .parent_id
                    .as_ref()
                    .and_then(|id| folder_ids.get(id))
                    .or(folder.parent_id.as_ref()),
            )
            .bind(&folder.name)
            .bind(&folder.kind)
            .bind(&folder.path)
            .bind(folder.expanded)
            .bind(folder.position)
            .bind(folder.created_at)
            .bind(&id)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
            skipped += 1;
            id
        } else {
            let parent_id = folder
                .parent_id
                .as_ref()
                .and_then(|id| folder_ids.get(id))
                .or(folder.parent_id.as_ref());
            sqlx::query(
                "INSERT INTO folders \
                 (id, parent_id, name, kind, path, expanded, position, created_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&folder.id)
            .bind(parent_id)
            .bind(&folder.name)
            .bind(&folder.kind)
            .bind(&folder.path)
            .bind(folder.expanded)
            .bind(folder.position)
            .bind(folder.created_at)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
            inserted += 1;
            folder.id.clone()
        };
        folder_ids.insert(folder.id.clone(), stored_id);
    }

    // Remapear también documentos por id o path y mantener sincronizadas las
    // asignaciones en `document_categories` y la columna heredada `category_id`.
    for doc in &payload.documents {
        let stored_id: Option<String> =
            sqlx::query_scalar("SELECT id FROM documents WHERE id = ? OR path = ?")
                .bind(&doc.id)
                .bind(&doc.path)
                .fetch_optional(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;
        let stored_id = if let Some(id) = stored_id {
            sqlx::query(
                "UPDATE documents SET path = ?, title = ?, kind = ?, pages = ?, size_bytes = ?, \
                 hash = ?, last_page = ?, last_zoom = ?, last_opened = ?, in_recent = ?, \
                 in_library = ?, created_at = ?, view_json = ?, view_state = ?, position = ? \
                 WHERE id = ?",
            )
            .bind(&doc.path)
            .bind(&doc.title)
            .bind(&doc.kind)
            .bind(doc.pages)
            .bind(doc.size_bytes)
            .bind(&doc.hash)
            .bind(doc.last_page)
            .bind(doc.last_zoom)
            .bind(doc.last_opened)
            .bind(doc.in_recent)
            .bind(doc.in_library)
            .bind(doc.created_at)
            .bind(
                doc.view
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_else(|| "{}".into()),
            )
            .bind(
                doc.view_state
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_else(|| "{}".into()),
            )
            .bind(doc.position)
            .bind(&id)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
            sqlx::query("DELETE FROM document_categories WHERE doc_id = ?")
                .bind(&id)
                .execute(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;
            skipped += 1;
            id
        } else {
            sqlx::query(
                "INSERT INTO documents \
             (id, path, title, kind, pages, size_bytes, hash, category_id, last_page, \
              last_zoom, last_opened, in_recent, in_library, created_at, view_json, view_state, position) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&doc.id)
            .bind(&doc.path)
            .bind(&doc.title)
            .bind(&doc.kind)
            .bind(doc.pages)
            .bind(doc.size_bytes)
            .bind(&doc.hash)
            .bind(doc.category_ids.0.first().or(doc.category_id.as_ref()))
            .bind(doc.last_page)
            .bind(doc.last_zoom)
            .bind(doc.last_opened)
            .bind(doc.in_recent)
            .bind(doc.in_library)
            .bind(doc.created_at)
            .bind(
                doc.view
                    .as_ref()
                    .map(|view| view.to_string())
                    .unwrap_or_else(|| "{}".to_string()),
            )
            .bind(
                doc.view_state
                    .as_ref()
                    .map(|state| state.to_string())
                    .unwrap_or_else(|| "{}".to_string()),
            )
            .bind(doc.position)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
            inserted += 1;
            doc.id.clone()
        };
        document_ids.insert(doc.id.clone(), stored_id.clone());

        {
            let category_ids = if doc.category_ids.0.is_empty() {
                doc.category_id
                    .as_ref()
                    .into_iter()
                    .cloned()
                    .collect::<Vec<_>>()
            } else {
                doc.category_ids.0.clone()
            };
            for category_id in category_ids {
                let category_exists: Option<i64> =
                    sqlx::query_scalar("SELECT 1 FROM categories WHERE id = ?")
                        .bind(&category_id)
                        .fetch_optional(&mut *transaction)
                        .await
                        .map_err(|e| e.to_string())?;
                if category_exists.is_none() {
                    // Older exports can contain a document-category relation
                    // without the category itself. Ignore that relation rather
                    // than letting SQLite abort the whole import.
                    skipped += 1;
                    continue;
                }
                sqlx::query(
                    "INSERT OR IGNORE INTO document_categories (doc_id, category_id) \
                     VALUES (?, ?)",
                )
                .bind(&stored_id)
                .bind(category_id)
                .execute(&mut *transaction)
                .await
                .map_err(|e| e.to_string())?;
            }
            sqlx::query(
                "UPDATE documents SET category_id = ( \
                   SELECT category_id FROM document_categories \
                   WHERE doc_id = ? ORDER BY rowid LIMIT 1 \
                 ) WHERE id = ?",
            )
            .bind(&stored_id)
            .bind(&stored_id)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
        }
    }

    for fd in &payload.folder_docs {
        let folder_id = folder_ids
            .get(&fd.folder_id)
            .cloned()
            .unwrap_or_else(|| fd.folder_id.clone());
        let Some(doc_id) = document_ids.get(&fd.doc_id) else {
            skipped += 1;
            continue;
        };
        let result = sqlx::query(
            "INSERT OR IGNORE INTO folder_docs (folder_id, doc_id, position) \
             VALUES (?, ?, ?)",
        )
        .bind(&folder_id)
        .bind(doc_id)
        .bind(fd.position)
        .execute(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
        if result.rows_affected() > 0 {
            inserted += 1;
        } else {
            skipped += 1;
        }
    }

    for bm in &payload.bookmarks {
        let Some(doc_id) = document_ids.get(&bm.doc_id) else {
            skipped += 1;
            continue;
        };
        let result = sqlx::query(
            "INSERT OR IGNORE INTO bookmarks (id, doc_id, page, name, created_at) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&bm.id)
        .bind(doc_id)
        .bind(bm.page)
        .bind(&bm.name)
        .bind(bm.created_at)
        .execute(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
        if result.rows_affected() > 0 {
            inserted += 1;
        } else {
            skipped += 1;
        }
    }

    for cm in &payload.comments {
        let Some(doc_id) = document_ids.get(&cm.doc_id) else {
            skipped += 1;
            continue;
        };
        let result = sqlx::query(
            "INSERT OR IGNORE INTO comments (id, doc_id, page, text, created_at) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&cm.id)
        .bind(doc_id)
        .bind(cm.page)
        .bind(&cm.text)
        .bind(cm.created_at)
        .execute(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
        if result.rows_affected() > 0 {
            inserted += 1;
        } else {
            skipped += 1;
        }
    }

    for path in &payload.ignored_synced_paths {
        sqlx::query("INSERT OR IGNORE INTO ignored_synced_paths (path) VALUES (?)")
            .bind(path)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
    }
    for state in &payload.synced_file_state {
        sqlx::query(
            "INSERT INTO synced_file_state \
             (path, size_bytes, modified_at, error, device_id, inode) \
             VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT(path) DO UPDATE SET \
             size_bytes = excluded.size_bytes, modified_at = excluded.modified_at, \
             error = excluded.error, device_id = excluded.device_id, inode = excluded.inode",
        )
        .bind(&state.path)
        .bind(state.size_bytes)
        .bind(state.modified_at)
        .bind(&state.error)
        .bind(state.device_id)
        .bind(state.inode)
        .execute(&mut *transaction)
        .await
        .map_err(|e| e.to_string())?;
    }

    // Imported root positions may contain gaps, duplicate values, or positions
    // from a different library. Normalize them after all folder links exist.
    let root_ids: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM documents \
         WHERE in_library = 1 AND id NOT IN (SELECT doc_id FROM folder_docs) \
         ORDER BY position ASC, created_at ASC, id ASC",
    )
    .fetch_all(&mut *transaction)
    .await
    .map_err(|e| e.to_string())?;
    for (position, id) in root_ids.iter().enumerate() {
        sqlx::query("UPDATE documents SET position = ? WHERE id = ?")
            .bind(position as i64)
            .bind(id)
            .execute(&mut *transaction)
            .await
            .map_err(|e| e.to_string())?;
    }

    transaction.commit().await.map_err(|e| e.to_string())?;
    Ok(ImportSummary { inserted, skipped })
}

// ─────────────────────────────────────────────────────────────────────────────
// Export / Import a archivo
// ─────────────────────────────────────────────────────────────────────────────

/// Exporta la biblioteca a un archivo elegido por el usuario.
///
/// Devuelve la ruta escrita, o `None` si el usuario cancela el diálogo.
/// El acceso a disco se queda en Rust: la webview no recibe permisos de `fs`.
///
/// # Parámetros
/// - `app`: Manejador de la aplicación Tauri para abrir el diálogo nativo.
///
/// # Retorno
/// `Ok(Some(ruta))` si el archivo se escribió correctamente, o `Ok(None)` si el
/// usuario canceló el selector.
///
/// # Errores
/// Devuelve error si falla la exportación JSON, la apertura del diálogo en
/// `spawn_blocking`, la conversión de ruta o la escritura en disco.
#[tauri::command]
pub async fn export_library_to_file(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let json = export_library().await?;
    let choice = tokio::task::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("Exportar biblioteca")
            .set_file_name("ioun-library.json")
            .add_filter("JSON", &["json"])
            .blocking_save_file()
    })
    .await
    .map_err(|error| format!("El diálogo no se pudo abrir: {error}"))?;

    let Some(path) = choice else { return Ok(None) };
    let path = path.into_path().map_err(|e| e.to_string())?;
    tokio::fs::write(&path, json)
        .await
        .map_err(|e| format!("No se pudo escribir el archivo: {e}"))?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// Importa una biblioteca desde un archivo elegido por el usuario.
///
/// `mode` es `"merge"` o `"replace"`. Devuelve `None` si el usuario cancela.
///
/// # Parámetros
/// - `app`: Manejador de la aplicación Tauri para abrir el diálogo nativo.
/// - `mode`: Estrategia de importación (`"merge"` o `"replace"`).
///
/// # Retorno
/// `Ok(Some(summary))` tras importar el JSON seleccionado, o `Ok(None)` si el
/// usuario canceló el diálogo.
///
/// # Errores
/// Devuelve error si falla el diálogo en `spawn_blocking`, la conversión de ruta,
/// la lectura del archivo o la validación/importación en `import_library`.
#[tauri::command]
pub async fn import_library_from_file(
    app: tauri::AppHandle,
    mode: String,
) -> Result<Option<ImportSummary>, String> {
    let choice = tokio::task::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("Importar biblioteca")
            .add_filter("JSON", &["json"])
            .blocking_pick_file()
    })
    .await
    .map_err(|error| format!("El diálogo no se pudo abrir: {error}"))?;

    let Some(path) = choice else { return Ok(None) };
    let path = path.into_path().map_err(|e| e.to_string())?;
    let json = tokio::fs::read_to_string(&path)
        .await
        .map_err(|e| format!("No se pudo leer el archivo: {e}"))?;
    import_library(json, mode).await.map(Some)
}

// ─────────────────────────────────────────────────────────────────────────────
// Tests
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod path_rename_tests {
    use super::rebase_path;
    use std::path::{Path, PathBuf};

    #[test]
    fn rebases_file_paths_under_renamed_directory() {
        assert_eq!(
            rebase_path(
                Path::new("/library/old/report.pdf"),
                Path::new("/library/old"),
                Path::new("/library/new")
            ),
            Some(PathBuf::from("/library/new/report.pdf"))
        );
    }

    #[test]
    fn does_not_rebase_a_similarly_prefixed_sibling() {
        assert_eq!(
            rebase_path(
                Path::new("/library/old-docs/report.pdf"),
                Path::new("/library/old"),
                Path::new("/library/new")
            ),
            None
        );
    }

    #[test]
    fn ignores_descendants_but_not_similarly_prefixed_siblings() {
        let ignored_paths = vec![PathBuf::from("/library/hidden")];

        assert!(super::is_ignored_path(
            Path::new("/library/hidden/book.pdf"),
            &ignored_paths
        ));
        assert!(!super::is_ignored_path(
            Path::new("/library/hidden-copy/book.pdf"),
            &ignored_paths
        ));
    }

    #[tokio::test]
    async fn folder_contents_query_keeps_documents_linked_outside_the_subtree() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        for statement in [
            "CREATE TABLE folders (id TEXT PRIMARY KEY, parent_id TEXT)",
            "CREATE TABLE documents (id TEXT PRIMARY KEY, path TEXT NOT NULL)",
            "CREATE TABLE folder_docs (folder_id TEXT NOT NULL, doc_id TEXT NOT NULL)",
            "INSERT INTO folders VALUES ('root', NULL), ('child', 'root'), ('other', NULL)",
            "INSERT INTO documents VALUES ('root-doc', '/root/a.pdf'), ('child-doc', '/root/child/b.pdf'), ('shared-doc', '/root/child/c.pdf')",
            "INSERT INTO folder_docs VALUES ('root', 'root-doc'), ('child', 'child-doc'), ('child', 'shared-doc'), ('other', 'shared-doc')",
        ] {
            sqlx::query(statement).execute(&pool).await.unwrap();
        }

        let selected = super::documents_in_subtree(&pool, "root").await.unwrap();
        let selected: std::collections::HashSet<String> =
            selected.into_iter().map(|(id, _)| id).collect();
        assert_eq!(
            selected,
            std::collections::HashSet::from(["root-doc".into(), "child-doc".into()])
        );
    }
}

#[cfg(test)]
mod add_folder_tests {
    use super::*;
    use crate::db::test_pool;

    async fn seed_folder(pool: &sqlx::SqlitePool, id: &str, parent: Option<&str>, kind: &str) {
        sqlx::query(
            "INSERT INTO folders (id, parent_id, name, kind, path, expanded, position, created_at) \
             VALUES (?, ?, ?, ?, NULL, 1, 0, 0)",
        )
        .bind(id)
        .bind(parent)
        .bind(id)
        .bind(kind)
        .execute(pool)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn synced_subfolders_are_created_collapsed() {
        let pool = test_pool().await;
        seed_folder(&pool, "root", None, "synced").await;

        let dir = std::env::temp_dir().to_string_lossy().into_owned();
        let mut conn = pool.acquire().await.unwrap();
        let record = add_folder_inner(
            &mut conn,
            "sub".into(),
            "synced".into(),
            Some("root".into()),
            Some(dir),
            false,
        )
        .await
        .unwrap();
        drop(conn);

        assert!(!record.expanded);
        let stored: bool = sqlx::query_scalar("SELECT expanded FROM folders WHERE id = ?")
            .bind(&record.id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(!stored);
    }

    /// El prefiltro SQL (`LIKE 'prefijo%'`) trae de más: una carpeta ignorada con
    /// el mismo texto inicial pero fuera de la raíz no se debe des-ignorar.
    #[tokio::test]
    async fn linking_a_root_only_clears_the_ignored_paths_under_it() {
        let pool = test_pool().await;

        let raw_tmp = std::env::temp_dir().join(format!(
            "ioun-ignore-scope-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(raw_tmp.join("lib/sub")).unwrap();
        std::fs::create_dir_all(raw_tmp.join("library")).unwrap();
        let tmp = std::fs::canonicalize(&raw_tmp).unwrap_or(raw_tmp);
        let root = tmp.join("lib");
        for path in [
            root.join("sub/interno.pdf"),
            tmp.join("library/externo.pdf"),
        ] {
            sqlx::query("INSERT INTO ignored_synced_paths (path) VALUES (?)")
                .bind(path.to_str().unwrap())
                .execute(&pool)
                .await
                .unwrap();
        }

        let mut conn = pool.acquire().await.unwrap();
        add_folder_inner(
            &mut conn,
            "Vinculada".into(),
            "synced".into(),
            None,
            Some(root.to_str().unwrap().into()),
            false,
        )
        .await
        .unwrap();
        drop(conn);

        let remaining: Vec<String> = sqlx::query_scalar("SELECT path FROM ignored_synced_paths")
            .fetch_all(&pool)
            .await
            .unwrap();
        assert_eq!(
            remaining,
            vec![
                tmp.join("library/externo.pdf")
                    .to_string_lossy()
                    .into_owned()
            ]
        );

        std::fs::remove_dir_all(&tmp).ok();
    }

    #[tokio::test]
    async fn folders_created_by_the_user_still_start_expanded() {
        let pool = test_pool().await;

        let record = {
            let mut conn = pool.acquire().await.unwrap();
            add_folder_inner(&mut conn, "Nueva".into(), "temp".into(), None, None, true)
                .await
                .unwrap()
        };

        assert!(record.expanded);
    }
}

#[cfg(test)]
mod add_file_tests {
    use super::*;
    use crate::db::test_pool;

    #[tokio::test]
    async fn refreshing_a_zero_page_document_preserves_the_last_page() {
        let pool = test_pool().await;
        let path = std::env::temp_dir().join(format!(
            "ioun-add-file-{}.pdf",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::write(&path, b"%PDF-1.4 test").unwrap();
        sqlx::query(
            "INSERT INTO documents (id, path, title, pages, size_bytes, last_page, last_zoom, \
                                    in_recent, in_library, created_at, view_json, position) \
             VALUES ('doc-1', ?, 'test.pdf', 0, 1, 57, 100, 0, 1, 0, '{}', 0)",
        )
        .bind(path.to_string_lossy().as_ref())
        .execute(&pool)
        .await
        .unwrap();

        let mut conn = pool.acquire().await.unwrap();
        add_file_inner(&mut conn, path.to_string_lossy().as_ref(), None, 0)
            .await
            .unwrap();
        drop(conn);
        let last_page: i64 =
            sqlx::query_scalar("SELECT last_page FROM documents WHERE id = 'doc-1'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(last_page, 57);
        std::fs::remove_file(path).ok();
    }
}

#[cfg(test)]
mod root_position_tests {
    use super::*;
    use crate::db::test_pool;

    async fn insert_document(pool: &sqlx::SqlitePool, id: &str, in_library: i64, position: i64) {
        sqlx::query(
            "INSERT INTO documents \
             (id, path, title, pages, size_bytes, last_page, last_zoom, in_recent, in_library, \
              created_at, view_json, position) \
             VALUES (?, ?, ?, 1, 1, 1, 100, 0, ?, 0, '{}', ?)",
        )
        .bind(id)
        .bind(format!("/{id}.pdf"))
        .bind(id)
        .bind(in_library)
        .bind(position)
        .execute(pool)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn deleting_a_folder_without_contents_appends_orphans_to_the_root() {
        let pool = test_pool().await;
        let folder_id = {
            let mut conn = pool.acquire().await.unwrap();
            add_folder_inner(&mut conn, "Carpeta".into(), "temp".into(), None, None, true)
                .await
                .unwrap()
                .id
        };
        insert_document(&pool, "root-doc", 1, 0).await;
        insert_document(&pool, "orphan-doc", 1, 42).await;
        sqlx::query("INSERT INTO folder_docs (folder_id, doc_id, position) VALUES (?, ?, 0)")
            .bind(&folder_id)
            .bind("orphan-doc")
            .execute(&pool)
            .await
            .unwrap();

        delete_folder_inner(&pool, folder_id, false).await.unwrap();

        let positions: Vec<(String, i64)> = sqlx::query_as(
            "SELECT id, position FROM documents WHERE in_library = 1 \
             AND id NOT IN (SELECT doc_id FROM folder_docs) ORDER BY position",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(
            positions,
            vec![("root-doc".to_string(), 0), ("orphan-doc".to_string(), 1)]
        );
    }

    #[tokio::test]
    async fn restoring_a_removed_document_appends_it_to_the_root() {
        let pool = test_pool().await;
        insert_document(&pool, "root-doc", 1, 0).await;
        insert_document(&pool, "removed-doc", 0, 99).await;

        restore_document_to_library_inner(&pool, "removed-doc".into())
            .await
            .unwrap();

        let positions: Vec<(String, i64)> = sqlx::query_as(
            "SELECT id, position FROM documents WHERE in_library = 1 \
             AND id NOT IN (SELECT doc_id FROM folder_docs) ORDER BY position",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(
            positions,
            vec![("root-doc".to_string(), 0), ("removed-doc".to_string(), 1)]
        );
    }
}

#[cfg(test)]
mod lazy_tree_tests {
    use super::*;
    use crate::db::test_pool;

    async fn seed(pool: &sqlx::SqlitePool) {
        for statement in [
            "INSERT INTO folders (id, parent_id, name, kind, expanded, position, created_at) \
             VALUES ('root', NULL, 'Root', 'synced', 1, 0, 0), \
                    ('sub-a', 'root', 'A', 'synced', 0, 0, 0), \
                    ('sub-b', 'root', 'B', 'synced', 0, 1, 0), \
                    ('deep', 'sub-a', 'Deep', 'synced', 0, 0, 0)",
            "INSERT INTO documents (id, path, title, pages, created_at, in_library, position) \
             VALUES ('root-doc', '/r.pdf', 'r', 1, 0, 1, 0), \
                    ('deep-doc', '/d.pdf', 'd', 1, 0, 1, 0)",
            "INSERT INTO folder_docs (folder_id, doc_id, position) VALUES ('deep', 'deep-doc', 0)",
        ] {
            sqlx::query(statement).execute(pool).await.unwrap();
        }
    }

    #[tokio::test]
    async fn root_snapshot_brings_roots_and_the_complete_document_map() {
        let pool = test_pool().await;
        seed(&pool).await;

        let snapshot = list_library_root_inner(&pool).await.unwrap();

        let ids: Vec<&str> = snapshot.folders.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, vec!["root"]);
        // El mapa de documentos sigue completo: el índice docId → carpeta del
        // frontend depende de él.
        assert_eq!(
            snapshot.folder_docs.get("deep"),
            Some(&vec!["deep-doc".to_string()])
        );
        assert_eq!(snapshot.root_doc_ids, vec!["root-doc".to_string()]);
    }

    #[tokio::test]
    async fn children_are_loaded_one_level_at_a_time() {
        let pool = test_pool().await;
        seed(&pool).await;

        let children = list_folder_children_inner(&pool, "root").await.unwrap();
        let ids: Vec<&str> = children.folders.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, vec!["sub-a", "sub-b"]);

        let deep = list_folder_children_inner(&pool, "sub-a").await.unwrap();
        let ids: Vec<&str> = deep.folders.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, vec!["deep"]);
    }
}

#[cfg(test)]
mod move_folder_tests {
    use super::*;
    use crate::db::test_pool;

    async fn seed_folder(pool: &sqlx::SqlitePool, id: &str, parent: Option<&str>, kind: &str) {
        sqlx::query(
            "INSERT INTO folders (id, parent_id, name, kind, path, expanded, position, created_at) \
             VALUES (?, ?, ?, ?, NULL, 1, 0, 0)",
        )
        .bind(id)
        .bind(parent)
        .bind(id)
        .bind(kind)
        .execute(pool)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn moving_synced_root_without_flag_is_rejected() {
        let pool = test_pool().await;
        seed_folder(&pool, "root", None, "synced").await;
        seed_folder(&pool, "dest", None, "temp").await;

        let result = move_folder_inner(&pool, "root".into(), Some("dest".into()), 0, None).await;
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("sincronizada raíz"), "error inesperado: {err}");

        let parent: Option<String> =
            sqlx::query_scalar("SELECT parent_id FROM folders WHERE id = 'root'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!(parent.is_none());
    }

    #[tokio::test]
    async fn moving_synced_root_with_flag_is_allowed() {
        let pool = test_pool().await;
        seed_folder(&pool, "root", None, "synced").await;
        seed_folder(&pool, "dest", None, "temp").await;

        move_folder_inner(&pool, "root".into(), Some("dest".into()), 0, Some(true))
            .await
            .expect("move permitido");

        let parent: Option<String> =
            sqlx::query_scalar("SELECT parent_id FROM folders WHERE id = 'root'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(parent.as_deref(), Some("dest"));

        let kind: String = sqlx::query_scalar("SELECT kind FROM folders WHERE id = 'root'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(kind, "synced");
    }

    #[tokio::test]
    async fn moving_synced_subfolder_is_allowed_without_flag() {
        let pool = test_pool().await;
        seed_folder(&pool, "root", None, "synced").await;
        seed_folder(&pool, "child", Some("root"), "synced").await;
        seed_folder(&pool, "dest", None, "temp").await;

        move_folder_inner(&pool, "child".into(), Some("dest".into()), 0, None)
            .await
            .expect("subcarpeta sincronizada movible");

        let parent: Option<String> =
            sqlx::query_scalar("SELECT parent_id FROM folders WHERE id = 'child'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(parent.as_deref(), Some("dest"));
    }

    #[tokio::test]
    async fn moving_folder_into_itself_is_rejected() {
        let pool = test_pool().await;
        seed_folder(&pool, "a", None, "temp").await;

        let result = move_folder_inner(&pool, "a".into(), Some("a".into()), 0, Some(true)).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn moving_folder_into_descendant_is_rejected() {
        let pool = test_pool().await;
        seed_folder(&pool, "a", None, "temp").await;
        seed_folder(&pool, "b", Some("a"), "temp").await;
        seed_folder(&pool, "c", Some("b"), "temp").await;

        let result = move_folder_inner(&pool, "a".into(), Some("c".into()), 0, Some(true)).await;
        assert!(result.is_err());
    }
}

#[cfg(test)]
mod import_topology_tests {
    use super::{ExportFolder, topological_sort_folders};

    fn folder(id: &str, parent: Option<&str>) -> ExportFolder {
        ExportFolder {
            id: id.into(),
            parent_id: parent.map(|s| s.into()),
            name: id.into(),
            kind: "temp".into(),
            path: None,
            expanded: true,
            position: 0,
            created_at: 0,
        }
    }

    #[test]
    fn orders_parents_before_children() {
        let folders = vec![
            folder("c", Some("b")),
            folder("b", Some("a")),
            folder("a", None),
        ];
        let ordered = topological_sort_folders(&folders).unwrap();
        let ids: Vec<&str> = ordered.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "b", "c"]);
    }

    #[test]
    fn orders_a_deep_chain_parent_before_child() {
        // Cadena larga: el algoritmo anterior asignaba profundidades por pasadas
        // hasta que no hubiera progreso, así que con N eslabones hacía N pasadas.
        let depth = 500;
        let folders: Vec<ExportFolder> = (0..depth)
            .map(|index| {
                folder(
                    &format!("f{index}"),
                    (index > 0).then(|| format!("f{}", index - 1)).as_deref(),
                )
            })
            .collect();

        let ordered = topological_sort_folders(&folders).unwrap();
        let ids: Vec<String> = ordered.iter().map(|f| f.id.clone()).collect();
        let expected: Vec<String> = (0..depth).map(|index| format!("f{index}")).collect();
        assert_eq!(ids, expected);
    }

    #[test]
    fn handles_multiple_roots_and_branches() {
        let folders = vec![
            folder("child1", Some("root1")),
            folder("root2", None),
            folder("child2", Some("root2")),
            folder("root1", None),
        ];
        let ordered = topological_sort_folders(&folders).unwrap();
        let pos = |id: &str| ordered.iter().position(|f| f.id == id).unwrap();
        assert!(pos("root1") < pos("child1"));
        assert!(pos("root2") < pos("child2"));
    }

    #[test]
    fn rejects_missing_parent() {
        let folders = vec![folder("a", None), folder("orphan", Some("nonexistent"))];
        let error = topological_sort_folders(&folders).unwrap_err();
        assert!(error.contains("padre inexistente"), "mensaje: {error}");
        assert!(error.contains("orphan"));
    }

    #[test]
    fn rejects_cycle() {
        let folders = vec![folder("a", Some("b")), folder("b", Some("a"))];
        let error = topological_sort_folders(&folders).unwrap_err();
        assert!(error.contains("ciclo"), "mensaje: {error}");
    }

    #[test]
    fn rejects_self_reference() {
        let folders = vec![folder("a", Some("a"))];
        let error = topological_sort_folders(&folders).unwrap_err();
        assert!(error.contains("ciclo"));
        assert!(!error.contains("padre inexistente"), "mensaje: {error}");
    }

    #[test]
    fn reports_both_missing_parent_and_cycle() {
        let folders = vec![
            folder("a", Some("b")),
            folder("b", Some("a")),
            folder("c", Some("ghost")),
            folder("root", None),
        ];
        let error = topological_sort_folders(&folders).unwrap_err();
        assert!(error.contains("padre inexistente"), "mensaje: {error}");
        assert!(error.contains("ciclo"), "mensaje: {error}");
        assert!(error.contains("ghost"), "mensaje: {error}");
    }

    #[test]
    fn empty_input_is_ok() {
        let ordered = topological_sort_folders(&[]).unwrap();
        assert!(ordered.is_empty());
    }

    #[test]
    fn deep_chain() {
        let mut folders = vec![folder("f0", None)];
        for i in 1..100 {
            let parent = format!("f{}", i - 1);
            let child = format!("f{}", i);
            folders.push(folder(&child, Some(&parent)));
        }
        let ordered = topological_sort_folders(&folders).unwrap();
        assert_eq!(ordered.len(), 100);
        for (i, f) in ordered.iter().enumerate() {
            assert_eq!(f.id, format!("f{i}"));
        }
    }
}

#[cfg(test)]
mod rename_tests {
    use super::*;
    use crate::db::test_pool;

    async fn insert_doc(pool: &sqlx::SqlitePool, id: &str, path: &str) {
        sqlx::query(
            "INSERT INTO documents \
             (id, path, title, pages, size_bytes, hash, category_id, last_page, last_zoom, \
              last_opened, in_recent, in_library, created_at, view_json, position) \
             VALUES (?, ?, ?, 1, 0, NULL, NULL, 1, 100, NULL, 0, 1, 0, '{}', 0)",
        )
        .bind(id)
        .bind(path)
        .bind(path)
        .execute(pool)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn rename_merges_documents_when_target_path_already_exists() {
        let pool = test_pool().await;

        let tmp = std::env::temp_dir().join(format!(
            "ioun-rename-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&tmp).unwrap();
        let old_path = tmp.join("old.pdf");
        let new_path = tmp.join("new.pdf");
        std::fs::write(&old_path, b"%PDF-1.4 old").unwrap();
        std::fs::write(&new_path, b"%PDF-1.4 new").unwrap();

        insert_doc(&pool, "doc-old", old_path.to_str().unwrap()).await;
        insert_doc(&pool, "doc-new", new_path.to_str().unwrap()).await;

        sqlx::query(
            "INSERT INTO bookmarks (id, doc_id, page, name, created_at) \
             VALUES ('bm-1', 'doc-old', 3, '', 0)",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO comments (id, doc_id, page, text, created_at) \
             VALUES ('cm-1', 'doc-old', 2, 'nota', 0)",
        )
        .execute(&pool)
        .await
        .unwrap();

        update_paths_after_rename_inner(&pool, &old_path, &new_path)
            .await
            .unwrap();

        let doc_old_exists: Option<i64> =
            sqlx::query_scalar("SELECT 1 FROM documents WHERE id = 'doc-old'")
                .fetch_optional(&pool)
                .await
                .unwrap();
        assert!(doc_old_exists.is_none());

        let bm_doc: String = sqlx::query_scalar("SELECT doc_id FROM bookmarks WHERE id = 'bm-1'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(bm_doc, "doc-new");

        let cm_doc: String = sqlx::query_scalar("SELECT doc_id FROM comments WHERE id = 'cm-1'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(cm_doc, "doc-new");

        std::fs::remove_dir_all(&tmp).ok();
    }

    /// El prefiltro SQL (`LIKE 'prefijo%'`) trae de más: una carpeta hermana que
    /// empieza por el mismo texto no se debe tocar.
    #[tokio::test]
    async fn rename_only_rebases_the_subtree() {
        let pool = test_pool().await;

        let tmp = std::env::temp_dir().join(format!(
            "ioun-rename-subtree-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let old_path = tmp.join("lib");
        let new_path = tmp.join("lib-renombrada");
        std::fs::create_dir_all(old_path.join("sub")).unwrap();
        std::fs::create_dir_all(tmp.join("library")).unwrap();
        std::fs::create_dir_all(&new_path).unwrap();

        insert_doc(
            &pool,
            "doc-inside",
            old_path.join("a.pdf").to_str().unwrap(),
        )
        .await;
        insert_doc(
            &pool,
            "doc-nested",
            old_path.join("sub/b.pdf").to_str().unwrap(),
        )
        .await;
        insert_doc(
            &pool,
            "doc-sibling",
            tmp.join("library/x.pdf").to_str().unwrap(),
        )
        .await;
        sqlx::query(
            "INSERT INTO folders (id, parent_id, name, kind, path, expanded, position, created_at) \
             VALUES ('f-root', NULL, 'lib', 'synced', ?, 1, 0, 0)",
        )
        .bind(old_path.to_str().unwrap())
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO folders (id, parent_id, name, kind, path, expanded, position, created_at) \
             VALUES ('f-sub', 'f-root', 'sub', 'synced', ?, 1, 0, 0)",
        )
        .bind(old_path.join("sub").to_str().unwrap())
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO synced_file_state (path, size_bytes, modified_at, error) VALUES (?, 1, 1, NULL)",
        )
        .bind(old_path.join("sub/b.pdf").to_str().unwrap())
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO ignored_synced_paths (path) VALUES (?)")
            .bind(old_path.join("ignorado.pdf").to_str().unwrap())
            .execute(&pool)
            .await
            .unwrap();

        assert!(
            update_paths_after_rename_inner(&pool, &old_path, &new_path)
                .await
                .unwrap()
        );

        let docs: Vec<(String, String)> =
            sqlx::query_as("SELECT id, path FROM documents ORDER BY id")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(
            docs,
            vec![
                (
                    "doc-inside".to_string(),
                    new_path.join("a.pdf").to_string_lossy().into_owned()
                ),
                (
                    "doc-nested".to_string(),
                    new_path.join("sub/b.pdf").to_string_lossy().into_owned()
                ),
                (
                    "doc-sibling".to_string(),
                    tmp.join("library/x.pdf").to_string_lossy().into_owned()
                ),
            ]
        );

        let folders: Vec<(String, String)> =
            sqlx::query_as("SELECT id, path FROM folders ORDER BY id")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(
            folders,
            vec![
                (
                    "f-root".to_string(),
                    new_path.to_string_lossy().into_owned()
                ),
                (
                    "f-sub".to_string(),
                    new_path.join("sub").to_string_lossy().into_owned()
                ),
            ]
        );

        let state: String = sqlx::query_scalar("SELECT path FROM synced_file_state")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(state, new_path.join("sub/b.pdf").to_string_lossy());
        let ignored: String = sqlx::query_scalar("SELECT path FROM ignored_synced_paths")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(ignored, new_path.join("ignorado.pdf").to_string_lossy());

        std::fs::remove_dir_all(&tmp).ok();
    }

    #[tokio::test]
    async fn rename_updates_path_without_collision() {
        let pool = test_pool().await;

        let tmp = std::env::temp_dir().join(format!(
            "ioun-rename-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&tmp).unwrap();
        let old_path = tmp.join("old.pdf");
        let new_path = tmp.join("new.pdf");
        std::fs::write(&old_path, b"%PDF-1.4").unwrap();
        std::fs::write(&new_path, b"%PDF-1.4").unwrap();

        insert_doc(&pool, "doc-1", old_path.to_str().unwrap()).await;

        update_paths_after_rename_inner(&pool, &old_path, &new_path)
            .await
            .unwrap();

        let stored: String = sqlx::query_scalar("SELECT path FROM documents WHERE id = 'doc-1'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(stored, new_path.to_str().unwrap());

        let title: String = sqlx::query_scalar("SELECT title FROM documents WHERE id = 'doc-1'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(title, "new.pdf");

        std::fs::remove_dir_all(&tmp).ok();
    }

    #[tokio::test]
    async fn rename_collision_merges_folder_links_without_unique_violation() {
        let pool = test_pool().await;
        let tmp = std::env::temp_dir().join(format!(
            "ioun-rename-links-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&tmp).unwrap();
        let old_path = tmp.join("old.pdf");
        let new_path = tmp.join("new.pdf");
        std::fs::write(&old_path, b"%PDF-1.4 old").unwrap();
        std::fs::write(&new_path, b"%PDF-1.4 new").unwrap();

        insert_doc(&pool, "doc-old", old_path.to_str().unwrap()).await;
        insert_doc(&pool, "doc-new", new_path.to_str().unwrap()).await;
        for (id, name) in [("folder-old", "Old"), ("folder-new", "New")] {
            sqlx::query(
                "INSERT INTO folders (id, parent_id, name, kind, path, expanded, position, created_at) \
                 VALUES (?, NULL, ?, 'temp', NULL, 1, 0, 0)",
            )
            .bind(id)
            .bind(name)
            .execute(&pool)
            .await
            .unwrap();
        }
        sqlx::query(
            "INSERT INTO folder_docs (folder_id, doc_id, position) \
             VALUES ('folder-old', 'doc-old', 0), ('folder-new', 'doc-new', 0)",
        )
        .execute(&pool)
        .await
        .unwrap();

        update_paths_after_rename_inner(&pool, &old_path, &new_path)
            .await
            .unwrap();

        let links: Vec<(String, String)> =
            sqlx::query_as("SELECT folder_id, doc_id FROM folder_docs ORDER BY folder_id")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(
            links,
            vec![("folder-new".to_string(), "doc-new".to_string())]
        );
        std::fs::remove_dir_all(&tmp).ok();
    }
}

#[cfg(test)]
mod export_tests {
    use super::*;
    use crate::db::test_pool;

    async fn seed(pool: &sqlx::SqlitePool) {
        sqlx::query(
            "INSERT INTO documents (id, path, title, kind, pages, size_bytes, hash, category_id, \
                                    last_page, last_zoom, last_opened, in_recent, in_library, \
                                    created_at, view_json, view_state, position) \
             VALUES ('doc-1', '/a.pdf', 'a.pdf', 'pdf', 10, 2048, 'huella-1', NULL, \
                     5, 175.0, 999, 1, 1, 7, '{\"pagesPerRow\":3}', \
                     '{\"page\":5,\"zoom\":175,\"continuousScroll\":true}', 4)",
        )
        .execute(pool)
        .await
        .unwrap();
    }

    /// La exportación dejaba fuera la huella, la última apertura, la vista por
    /// documento y la posición en la raíz: al importar en otro equipo se perdían
    /// en silencio.
    #[tokio::test]
    async fn export_and_import_round_trip_keeps_every_document_field() {
        let source = test_pool().await;
        seed(&source).await;
        let json = export_library_inner(&source).await.unwrap();

        let destination = test_pool().await;
        import_library_inner(&destination, json, "merge".to_string())
            .await
            .unwrap();

        let (kind, hash, last_opened, view, view_state, position): (
            String,
            Option<String>,
            Option<i64>,
            String,
            String,
            i64,
        ) = sqlx::query_as(
            "SELECT kind, hash, last_opened, view_json, view_state, position \
                 FROM documents WHERE id = 'doc-1'",
        )
        .fetch_one(&destination)
        .await
        .unwrap();

        assert_eq!(kind, "pdf");
        assert_eq!(hash.as_deref(), Some("huella-1"));
        assert_eq!(last_opened, Some(999));
        assert_eq!(view, "{\"pagesPerRow\":3}");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&view_state).unwrap(),
            serde_json::json!({"page": 5, "zoom": 175, "continuousScroll": true})
        );
        assert_eq!(position, 0);
    }

    /// Un archivo de la versión 1 no trae esos campos: se sigue importando, con
    /// los valores por defecto.
    #[tokio::test]
    async fn import_accepts_a_version_1_file() {
        let pool = test_pool().await;
        let json = serde_json::json!({
            "version": 1,
            "exportedAt": 0,
            "categories": [],
            "folders": [],
            "documents": [{
                "id": "doc-1", "path": "/a.pdf", "title": "a.pdf", "pages": 10,
                "sizeBytes": 2048, "categoryId": null, "lastPage": 5, "lastZoom": 175.0,
                "inLibrary": true, "inRecent": true, "createdAt": 7
            }],
            "folderDocs": [],
            "bookmarks": [],
            "comments": []
        })
        .to_string();

        let summary = import_library_inner(&pool, json, "merge".to_string())
            .await
            .unwrap();
        assert_eq!(summary.inserted, 1);

        let (hash, view, position): (Option<String>, String, i64) =
            sqlx::query_as("SELECT hash, view_json, position FROM documents WHERE id = 'doc-1'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(hash, None);
        assert_eq!(view, "{}");
        assert_eq!(position, 0);
    }

    #[tokio::test]
    async fn merge_import_remaps_relations_when_document_path_collides() {
        let pool = test_pool().await;
        sqlx::query(
            "INSERT INTO categories (id, name, color, position) VALUES ('cat-1', 'Trabajo', '#fff', 0)",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO folders (id, parent_id, name, kind, path, expanded, position, created_at) \
             VALUES ('folder-1', NULL, 'Importada', 'temp', NULL, 1, 0, 0)",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO documents (id, path, title, pages, size_bytes, hash, category_id, \
                                    last_page, last_zoom, in_recent, in_library, created_at, \
                                    view_json, position) \
             VALUES ('stored-doc', '/shared.pdf', 'shared.pdf', 1, 1, NULL, NULL, 1, 100, 0, 1, 0, '{}', 0)",
        )
        .execute(&pool)
        .await
        .unwrap();

        let json = serde_json::json!({
            "version": 3,
            "exportedAt": 0,
            "categories": [],
            "folders": [],
            "documents": [{
                "id": "imported-doc", "path": "/shared.pdf", "title": "shared.pdf",
                "pages": 1, "sizeBytes": 1, "categoryId": "cat-1", "categoryIds": ["cat-1"],
                "lastPage": 1, "lastZoom": 100, "inLibrary": true, "inRecent": false,
                "createdAt": 0, "hash": null, "lastOpened": null, "view": {}, "position": 0
            }],
            "folderDocs": [{"folderId": "folder-1", "docId": "imported-doc", "position": 0}],
            "bookmarks": [{"id": "bm-imported", "docId": "imported-doc", "page": 1, "name": "B", "createdAt": 0}],
            "comments": [{"id": "cm-imported", "docId": "imported-doc", "page": 1, "text": "C", "createdAt": 0}]
        }).to_string();

        import_library_inner(&pool, json, "merge".to_string())
            .await
            .unwrap();

        let bookmark_doc: String =
            sqlx::query_scalar("SELECT doc_id FROM bookmarks WHERE id = 'bm-imported'")
                .fetch_one(&pool)
                .await
                .unwrap();
        let comment_doc: String =
            sqlx::query_scalar("SELECT doc_id FROM comments WHERE id = 'cm-imported'")
                .fetch_one(&pool)
                .await
                .unwrap();
        let folder_doc: String =
            sqlx::query_scalar("SELECT doc_id FROM folder_docs WHERE folder_id = 'folder-1'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(bookmark_doc, "stored-doc");
        assert_eq!(comment_doc, "stored-doc");
        assert_eq!(folder_doc, "stored-doc");
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM document_categories WHERE doc_id = 'stored-doc' AND category_id = 'cat-1'",
            )
            .fetch_one(&pool)
            .await
            .unwrap(),
            1
        );
    }
}

#[cfg(test)]
mod sync_tests {
    use super::*;
    use crate::db::test_pool;

    /// Árbol temporal con una raíz vinculada ya creada en la base.
    struct SyncedTree {
        dir: std::path::PathBuf,
        pool: sqlx::SqlitePool,
        root_id: String,
    }

    impl SyncedTree {
        async fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "ioun-sync-{name}-{}",
                uuid::Uuid::new_v4().simple()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            let pool = test_pool().await;
            let root_id = {
                let mut conn = pool.acquire().await.unwrap();
                // La raíz se guarda ya canonizada para que las rutas del árbol
                // coincidan con las que escribe el sync (`canonicalize`).
                let canonical = std::fs::canonicalize(&dir)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                add_folder_inner(
                    &mut conn,
                    "Vinculada".into(),
                    "synced".into(),
                    None,
                    Some(canonical),
                    false,
                )
                .await
                .unwrap()
                .id
            };
            Self { dir, pool, root_id }
        }

        /// Ruta canónica, que es la que guarda el sync (`canonicalize`).
        fn canonical(&self, relative: &str) -> String {
            std::fs::canonicalize(self.dir.join(relative))
                .unwrap()
                .to_string_lossy()
                .into_owned()
        }

        /// El contenido no es un PDF válido, así que se indexa con 0 páginas; el
        /// recuento lo corrige pdf.js al abrirlo (`update_document_pages`).
        fn write(&self, relative: &str) {
            self.write_bytes(relative, b"%PDF-1.4 test");
        }

        fn write_bytes(&self, relative: &str, contents: &[u8]) {
            let path = self.dir.join(relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, contents).unwrap();
        }

        fn remove(&self, relative: &str) {
            let path = self.dir.join(relative);
            if path.is_dir() {
                std::fs::remove_dir_all(&path).unwrap();
            } else {
                std::fs::remove_file(&path).unwrap();
            }
        }

        async fn sync(&self) -> Result<bool, String> {
            sync_all_roots(&self.pool, None).await
        }

        /// Documentos en la biblioteca, por título.
        async fn library_docs(&self) -> Vec<(String, String)> {
            sqlx::query_as(
                "SELECT documents.title, folders.path FROM documents \
                 JOIN folder_docs ON folder_docs.doc_id = documents.id \
                 JOIN folders ON folders.id = folder_docs.folder_id \
                 WHERE documents.in_library = 1 ORDER BY folders.path, documents.title",
            )
            .fetch_all(&self.pool)
            .await
            .unwrap()
        }

        async fn folder_paths(&self) -> Vec<String> {
            let mut paths: Vec<String> =
                sqlx::query_scalar("SELECT path FROM folders WHERE path IS NOT NULL")
                    .fetch_all(&self.pool)
                    .await
                    .unwrap();
            paths.sort();
            paths
        }
    }

    impl Drop for SyncedTree {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[tokio::test]
    async fn imports_the_whole_tree_and_then_has_nothing_to_do() {
        let tree = SyncedTree::new("import").await;
        tree.write("a.pdf");
        tree.write("sub/b.pdf");
        tree.write("sub/nested/c.pdf");

        assert!(tree.sync().await.unwrap());

        assert_eq!(
            tree.folder_paths().await,
            vec![
                tree.canonical(""),
                tree.canonical("sub"),
                tree.canonical("sub/nested"),
            ]
        );
        let docs = tree.library_docs().await;
        assert_eq!(docs.len(), 3);
        assert_eq!(
            docs.iter()
                .map(|(title, _)| title.as_str())
                .collect::<Vec<_>>(),
            vec!["a.pdf", "b.pdf", "c.pdf"]
        );
        // Cada documento queda en su carpeta.
        assert_eq!(docs[0].1, tree.canonical(""));
        assert_eq!(docs[1].1, tree.canonical("sub"));
        assert_eq!(docs[2].1, tree.canonical("sub/nested"));

        // Las posiciones dentro de cada carpeta no se repiten.
        let positions: Vec<i64> =
            sqlx::query_scalar("SELECT position FROM folder_docs ORDER BY folder_id, position")
                .fetch_all(&tree.pool)
                .await
                .unwrap();
        assert_eq!(positions, vec![0, 0, 0]);

        // Segundo pase: nada cambió, así que no hay escrituras.
        assert!(!tree.sync().await.unwrap());
        assert_eq!(tree.library_docs().await.len(), 3);
        let state_rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM synced_file_state")
            .fetch_one(&tree.pool)
            .await
            .unwrap();
        assert_eq!(state_rows, 3);
    }

    #[tokio::test]
    async fn scoped_sync_only_rescans_roots_that_contain_the_changed_path() {
        let tree = SyncedTree::new("scoped").await;
        tree.write("a.pdf");
        assert!(tree.sync().await.unwrap());
        assert_eq!(tree.library_docs().await.len(), 1);

        // Un cambio nuevo dentro de la raíz…
        tree.write("b.pdf");

        // …no se indexa si el pase acotado recibe solo rutas ajenas a la raíz.
        let unrelated =
            std::env::temp_dir().join(format!("ioun-unrelated-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&unrelated).unwrap();
        assert!(
            !sync_roots_containing(&tree.pool, None, std::slice::from_ref(&unrelated))
                .await
                .unwrap()
        );
        assert_eq!(tree.library_docs().await.len(), 1);

        // Con la ruta cambiada dentro de la raíz, el pase acotado sí la recoge.
        assert!(
            sync_roots_containing(
                &tree.pool,
                None,
                &[std::path::PathBuf::from(tree.canonical("b.pdf"))],
            )
            .await
            .unwrap()
        );
        assert_eq!(tree.library_docs().await.len(), 2);

        std::fs::remove_dir_all(&unrelated).ok();
    }

    /// Eliminar una carpeta sincronizada deja sus rutas en `ignored_synced_paths`
    /// (para que el sync no las recree). Restaurarla desde la papelera tiene que
    /// deshacer ese "ignorar": si no, el siguiente sync filtra el subárbol entero
    /// y borra de la biblioteca lo que se acaba de restaurar.
    /// Un documento que viene de una carpeta **no** estaba en la lista de la raíz,
    /// así que el índice que manda la interfaz ya es el destino: restarle uno lo
    /// dejaba una posición antes de donde el usuario lo soltó. El ajuste `-1` solo
    /// vale cuando el documento ya estaba en esa misma lista y se mueve hacia
    /// abajo (porque al quitarlo, los siguientes se desplazan).
    #[tokio::test]
    async fn moving_a_document_from_a_folder_to_the_root_respects_the_drop_index() {
        let pool = test_pool().await;
        for (id, position) in [("doc-a", 0), ("doc-b", 1), ("doc-c", 2)] {
            sqlx::query(
                "INSERT INTO documents (id, path, title, pages, size_bytes, hash, category_id, \
                                        last_page, last_zoom, last_opened, in_recent, in_library, \
                                        created_at, view_json, position) \
                 VALUES (?, ?, ?, 1, 1, NULL, NULL, 1, 100.0, NULL, 0, 1, 0, '{}', ?)",
            )
            .bind(id)
            .bind(format!("/{id}.pdf"))
            .bind(id)
            .bind(position)
            .execute(&pool)
            .await
            .unwrap();
        }
        let folder_id = {
            let mut conn = pool.acquire().await.unwrap();
            add_folder_inner(
                &mut conn,
                "Carpeta".into(),
                "temp".into(),
                None,
                None,
                false,
            )
            .await
            .unwrap()
            .id
        };
        // `doc-d` vive en la carpeta; su `position` de la raíz es un resto viejo.
        sqlx::query(
            "INSERT INTO documents (id, path, title, pages, size_bytes, hash, category_id, \
                                    last_page, last_zoom, last_opened, in_recent, in_library, \
                                    created_at, view_json, position) \
             VALUES ('doc-d', '/doc-d.pdf', 'doc-d', 1, 1, NULL, NULL, 1, 100.0, NULL, 0, 1, 0, '{}', 0)",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO folder_docs (folder_id, doc_id, position) VALUES (?, 'doc-d', 0)")
            .bind(&folder_id)
            .execute(&pool)
            .await
            .unwrap();

        // La interfaz manda el índice entre `doc-a` y `doc-b`: el 1.
        move_doc_inner(&pool, "doc-d".into(), None, 1)
            .await
            .unwrap();

        let root: Vec<String> = sqlx::query_scalar(
            "SELECT id FROM documents WHERE in_library = 1 \
             AND id NOT IN (SELECT doc_id FROM folder_docs) ORDER BY position",
        )
        .fetch_all(&pool)
        .await
        .unwrap();

        assert_eq!(
            root,
            vec!["doc-a", "doc-d", "doc-b", "doc-c"],
            "el documento aterrizó en un índice distinto del que se soltó"
        );
    }

    #[tokio::test]
    async fn restoring_a_deleted_synced_folder_survives_the_next_sync() {
        let tree = SyncedTree::new("restore-folder").await;
        tree.write("sub/b.pdf");
        assert!(tree.sync().await.unwrap());
        assert_eq!(tree.library_docs().await.len(), 1);

        delete_folder_inner(&tree.pool, tree.root_id.clone(), true)
            .await
            .unwrap();
        assert!(tree.library_docs().await.is_empty());

        let trash_id: String = sqlx::query_scalar("SELECT id FROM trash LIMIT 1")
            .fetch_one(&tree.pool)
            .await
            .unwrap();
        crate::commands::trash::restore_from_trash_inner(&tree.pool, &trash_id)
            .await
            .unwrap();

        // El siguiente sync no debe llevarse por delante lo restaurado.
        tree.sync().await.unwrap();

        assert_eq!(
            tree.library_docs().await.len(),
            1,
            "el sync borró el documento restaurado"
        );
        assert!(
            tree.folder_paths().await.contains(&tree.canonical("sub")),
            "el sync borró la subcarpeta restaurada"
        );
    }

    #[tokio::test]
    async fn restoring_a_removed_synced_document_clears_its_ignore_marker() {
        let tree = SyncedTree::new("restore-document").await;
        tree.write("a.pdf");
        assert!(tree.sync().await.unwrap());
        let doc_id: String = sqlx::query_scalar("SELECT id FROM documents WHERE path = ?")
            .bind(tree.canonical("a.pdf"))
            .fetch_one(&tree.pool)
            .await
            .unwrap();

        remove_from_library_inner(&tree.pool, doc_id.clone())
            .await
            .unwrap();
        let trash_id: String = sqlx::query_scalar("SELECT id FROM trash LIMIT 1")
            .fetch_one(&tree.pool)
            .await
            .unwrap();
        crate::commands::trash::restore_from_trash_inner(&tree.pool, &trash_id)
            .await
            .unwrap();

        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM ignored_synced_paths WHERE path = ?",
            )
            .bind(tree.canonical("a.pdf"))
            .fetch_one(&tree.pool)
            .await
            .unwrap(),
            0
        );
        let _ = tree.sync().await.unwrap();
        let (in_library, links): (i64, i64) = sqlx::query_as(
            "SELECT documents.in_library, COUNT(folder_docs.doc_id) \
             FROM documents LEFT JOIN folder_docs ON folder_docs.doc_id = documents.id \
             WHERE documents.id = ? GROUP BY documents.id",
        )
        .bind(doc_id)
        .fetch_one(&tree.pool)
        .await
        .unwrap();
        assert_eq!(in_library, 1);
        assert_eq!(links, 1);
    }

    #[tokio::test]
    async fn a_paused_sync_does_not_scan_until_resumed() {
        struct PauseGuard;

        impl Drop for PauseGuard {
            fn drop(&mut self) {
                SYNC_PAUSED.store(false, std::sync::atomic::Ordering::SeqCst);
                SYNC_CANCEL.store(false, std::sync::atomic::Ordering::SeqCst);
            }
        }

        let tree = SyncedTree::new("paused").await;
        tree.write("a.pdf");

        SYNC_PAUSED.store(true, std::sync::atomic::Ordering::SeqCst);
        let _guard = PauseGuard;
        assert!(
            !sync_synced_folders_with_pool(&tree.pool, None, None)
                .await
                .unwrap()
        );
        assert!(tree.library_docs().await.is_empty());

        SYNC_PAUSED.store(false, std::sync::atomic::Ordering::SeqCst);
        assert!(
            sync_synced_folders_with_pool(&tree.pool, None, None)
                .await
                .unwrap()
        );
        assert_eq!(tree.library_docs().await.len(), 1);
    }

    #[tokio::test]
    async fn a_modified_file_is_refreshed_instead_of_duplicated() {
        let tree = SyncedTree::new("modified").await;
        tree.write("a.pdf");
        tree.sync().await.unwrap();
        let doc_id: String = sqlx::query_scalar("SELECT id FROM documents")
            .fetch_one(&tree.pool)
            .await
            .unwrap();

        let grown = b"%PDF-1.4 test con mas bytes que antes";
        tree.write_bytes("a.pdf", grown);
        assert!(tree.sync().await.unwrap());

        assert_eq!(tree.library_docs().await.len(), 1);
        let stored: (String, i64) = sqlx::query_as(
            "SELECT documents.id, synced_file_state.size_bytes FROM documents \
             JOIN synced_file_state ON synced_file_state.path = documents.path",
        )
        .fetch_one(&tree.pool)
        .await
        .unwrap();
        assert_eq!(stored.0, doc_id);
        assert_eq!(stored.1, grown.len() as i64);
    }

    #[tokio::test]
    async fn updating_a_file_inside_a_folder_keeps_its_position() {
        let tree = SyncedTree::new("keep-position").await;
        tree.write("a.pdf");
        tree.write("b.pdf");
        tree.write("c.pdf");
        tree.sync().await.unwrap();

        let positions_before: Vec<(String, i64)> = sqlx::query_as(
            "SELECT d.title, fd.position FROM folder_docs fd \
             JOIN documents d ON d.id = fd.doc_id ORDER BY fd.position",
        )
        .fetch_all(&tree.pool)
        .await
        .unwrap();

        tree.write_bytes("b.pdf", b"%PDF-1.4 actualizado");
        tree.sync().await.unwrap();

        let positions_after: Vec<(String, i64)> = sqlx::query_as(
            "SELECT d.title, fd.position FROM folder_docs fd \
             JOIN documents d ON d.id = fd.doc_id ORDER BY fd.position",
        )
        .fetch_all(&tree.pool)
        .await
        .unwrap();
        assert_eq!(
            positions_before, positions_after,
            "cambiar el contenido no debe mover el documento al final"
        );
    }

    #[tokio::test]
    async fn deleting_a_file_detaches_it_without_touching_the_rest() {
        let tree = SyncedTree::new("delete-file").await;
        tree.write("a.pdf");
        tree.write("sub/b.pdf");
        tree.sync().await.unwrap();

        tree.remove("a.pdf");
        assert!(tree.sync().await.unwrap());

        assert_eq!(tree.library_docs().await.len(), 1);
        // El documento no se borra: deja de estar en la biblioteca.
        let orphaned: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM documents WHERE in_library = 0")
                .fetch_one(&tree.pool)
                .await
                .unwrap();
        assert_eq!(orphaned, 1);
        let links: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM folder_docs")
            .fetch_one(&tree.pool)
            .await
            .unwrap();
        assert_eq!(links, 1);
    }

    #[tokio::test]
    async fn deleting_a_folder_removes_it_from_the_tree() {
        let tree = SyncedTree::new("delete-folder").await;
        tree.write("gone/x.pdf");
        tree.write("kept/y.pdf");
        tree.sync().await.unwrap();
        assert_eq!(tree.folder_paths().await.len(), 3);

        tree.remove("gone");
        assert!(tree.sync().await.unwrap());

        assert_eq!(
            tree.folder_paths().await,
            vec![tree.canonical(""), tree.canonical("kept")]
        );
        assert_eq!(tree.library_docs().await.len(), 1);
    }

    #[tokio::test]
    async fn a_root_nested_in_another_root_is_reused_instead_of_duplicated() {
        let tree = SyncedTree::new("nested-roots").await;
        tree.write("inner/a.pdf");
        // La carpeta interna se vincula también como raíz propia: la ruta ya
        // existe como carpeta `synced`, así que el sync externo debe reutilizar
        // esa fila en vez de chocar con el índice único de `folders(path)`.
        let _inner_root_id = {
            let mut conn = tree.pool.acquire().await.unwrap();
            add_folder_inner(
                &mut conn,
                "Interna".into(),
                "synced".into(),
                None,
                Some(tree.canonical("inner")),
                false,
            )
            .await
            .unwrap()
            .id
        };

        assert!(tree.sync().await.unwrap());

        let duplicates: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM folders WHERE path = ?")
            .bind(tree.canonical("inner"))
            .fetch_one(&tree.pool)
            .await
            .unwrap();
        assert_eq!(duplicates, 1);
        let adopted_children: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM folders WHERE parent_id = ?")
                .bind(&tree.root_id)
                .fetch_one(&tree.pool)
                .await
                .unwrap();
        assert_eq!(adopted_children, 1, "la raíz externa adopta la interna");
        assert_eq!(tree.library_docs().await.len(), 1);
    }

    #[tokio::test]
    async fn a_root_that_cannot_be_written_rolls_back_whole() {
        let tree = SyncedTree::new("atomic").await;
        tree.write("sub/deep/x.pdf");
        // Una carpeta con la misma ruta pero de otro tipo: el INSERT del
        // subárbol falla y, al ser una única transacción, no debe quedar ni la
        // carpeta intermedia ni el documento.
        sqlx::query(
            "INSERT INTO folders (id, parent_id, name, kind, path, expanded, position, created_at) \
             VALUES ('temp-shadow', NULL, 'deep', 'temp', ?, 1, 0, 0)",
        )
        .bind(tree.canonical("sub/deep"))
        .execute(&tree.pool)
        .await
        .unwrap();

        assert!(tree.sync().await.is_err());

        let created: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM folders WHERE path = ?")
            .bind(tree.canonical("sub"))
            .fetch_one(&tree.pool)
            .await
            .unwrap();
        assert_eq!(
            created, 0,
            "la transacción de la raíz debería deshacerse entera"
        );
        let docs: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM documents")
            .fetch_one(&tree.pool)
            .await
            .unwrap();
        assert_eq!(docs, 0);
    }

    #[tokio::test]
    async fn a_vanished_root_is_unlinked() {
        let tree = SyncedTree::new("vanished").await;
        tree.write("a.pdf");
        tree.sync().await.unwrap();

        std::fs::remove_dir_all(&tree.dir).unwrap();
        assert!(tree.sync().await.unwrap());

        let folders: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM folders")
            .fetch_one(&tree.pool)
            .await
            .unwrap();
        assert_eq!(folders, 0);
        let in_library: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM documents WHERE in_library = 1")
                .fetch_one(&tree.pool)
                .await
                .unwrap();
        assert_eq!(in_library, 0);
    }
}
