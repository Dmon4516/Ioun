//! Raíz de la librería del backend Tauri de Ioun.
//!
//! Configura e inicia el runtime de escritorio: registra plugins, el protocolo
//! personalizado `ioun-pdf`, la inicialización de la base de datos SQLite, la
//! vigilancia de archivos en disco, el respaldo periódico de sincronización, la
//! cola de archivos abiertos externamente y todos los comandos IPC expuestos al
//! frontend.

mod commands;
mod db;
mod fs_watcher;
mod ids;
mod pdf_protocol;
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};
use tauri::{Emitter, Manager};

/// Búfer sincronizado para archivos PDF solicitados antes de que el frontend
/// esté listo para recibir eventos `open-file-external`.
///
/// Mientras `ready` es `false`, las rutas entrantes (argumentos de CLI,
/// segunda instancia o eventos `Opened` del sistema operativo) se encolan en
/// `buffer`. Cuando el frontend invoca `drain_pending_external_files`, `ready`
/// pasa a `true` y las aperturas posteriores se emiten directamente.
struct ExternalFiles {
    /// Cola de rutas pendientes acumuladas antes de que la interfaz termine de montar.
    buffer: Mutex<Vec<String>>,
    /// Indica si el frontend ya drenó la cola y escucha `open-file-external`.
    ready: AtomicBool,
}

impl ExternalFiles {
    /// Crea un nuevo estado `ExternalFiles` vacío y marcado como no listo.
    ///
    /// # Retorno
    ///
    /// Una instancia con `buffer` vacío y `ready` en `false`.
    fn new() -> Self {
        Self {
            buffer: Mutex::new(Vec::new()),
            ready: AtomicBool::new(false),
        }
    }

    /// Registra o emite inmediatamente la apertura externa de un documento.
    ///
    /// Si el frontend ya llamó a `drain_pending_external_files`, emite el
    /// evento `open-file-external` fuera del lock del mutex para evitar
    /// interbloqueos con listeners síncronos. En caso contrario, agrega `path`
    /// al búfer pendiente.
    ///
    /// # Parámetros
    ///
    /// - `app`: identificador de la aplicación Tauri usado para emitir eventos.
    /// - `path`: ruta local del archivo PDF que se desea abrir.
    ///
    /// # Casos límite
    ///
    /// - La lectura de `ready` ocurre bajo el mismo mutex que `drain_and_ready`
    ///   modifica, evitando perder una ruta entre el drenado y la emisión.
    /// - Los errores de emisión del evento se descartan silenciosamente porque
    ///   el frontend podría estar cerrándose.
    /// - Si el mutex está envenenado, `unwrap` provoca un pánico controlado.
    fn on_open(&self, app: &tauri::AppHandle, path: String) {
        // Decide bajo el lock si se emite de inmediato o se encola para evitar carreras
        // con `drain_and_ready`.
        let send_now = {
            let mut buffer = self.buffer.lock().unwrap();
            if self.ready.load(Ordering::SeqCst) {
                true
            } else {
                buffer.push(path.clone());
                false
            }
        };
        // Se emite fuera del lock para no mantener retenido el mutex durante IPC.
        if send_now {
            let _ = app.emit("open-file-external", path);
        }
    }

    /// Marca el frontend como listo y vacía de forma atómica las rutas en cola.
    ///
    /// # Retorno
    ///
    /// Vector con todas las rutas acumuladas antes de esta llamada, en orden
    /// de llegada.
    ///
    /// # Casos límite
    ///
    /// - Llamadas posteriores devuelven un vector vacío y mantienen `ready` en
    ///   `true`.
    /// - Si el mutex está envenenado, `unwrap` provoca un pánico.
    fn drain_and_ready(&self) -> Vec<String> {
        let mut buffer = self.buffer.lock().unwrap();
        self.ready.store(true, Ordering::SeqCst);
        std::mem::take(&mut *buffer)
    }
}

/// Comprueba si una ruta corresponde a un formato de documento soportado por
/// la aplicación (actualmente solo PDF).
///
/// La comparación de extensión no distingue entre mayúsculas y minúsculas
/// usando reglas ASCII.
///
/// # Parámetros
///
/// - `path`: ruta del archivo a evaluar.
///
/// # Retorno
///
/// `true` si la extensión es `pdf` en cualquier combinación de mayúsculas o
/// minúsculas; `false` en caso contrario.
///
/// # Casos límite
///
/// - Rutas vacías, sin extensión o con extensión no UTF-8 devuelven `false`.
fn is_supported_document(path: &str) -> bool {
    matches!(
        std::path::Path::new(path)
            .extension()
            .and_then(std::ffi::OsStr::to_str)
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("pdf"),
    )
}

/// Entrega al frontend los archivos externos pendientes y habilita la emisión
/// en tiempo real de futuras aperturas.
///
/// # Parámetros
///
/// - `app`: identificador de la aplicación Tauri del que se obtiene el estado
///   gestionado `ExternalFiles`.
///
/// # Retorno
///
/// Lista de rutas PDF que llegaron antes de que la interfaz terminara de
/// inicializarse.
///
/// # Errores
///
/// Actualmente no genera errores propios; la firma devuelve `Result` para
/// mantener uniformidad con los demás comandos Tauri.
///
/// # Casos límite
///
/// - Si no había archivos pendientes o el comando se invoca más de una vez,
///   devuelve un vector vacío.
#[tauri::command]
async fn drain_pending_external_files(app: tauri::AppHandle) -> Result<Vec<String>, String> {
    Ok(app.state::<ExternalFiles>().drain_and_ready())
}

/// Construye, configura y ejecuta la aplicación Tauri de Ioun.
///
/// Registra los plugins de instancia única, almacén, diálogos nativos,
/// información de sistema operativo y persistencia de estado de ventana; monta
/// el protocolo asíncrono `ioun-pdf`; inicializa la base de datos y la
/// vigilancia de archivos con un poll periódico de respaldo de 30 segundos; y
/// conecta todos los comandos IPC.
///
/// # Casos límite
///
/// - Argumentos de línea de comandos que empiezan con `-` (flags) se ignoran
///   al buscar PDFs externos.
/// - En compilaciones release (`not(debug_assertions)`), el comando
///   `commands::diagnostics::get_process_rss` no se registra.
/// - Si falla la inicialización de la base de datos, se emite el evento
///   `db-init-failed` al frontend y no se inician ni el watcher ni el poll
///   periódico para evitar fallos en cascada.
/// - Si falla el inicio de `fs_watcher`, la aplicación continúa operativa y
///   emite `watcher-init-failed`.
/// - Los eventos `tauri::RunEvent::Opened` solo se procesan en macOS e iOS.
/// - Si la construcción del contexto Tauri falla, `expect` detiene el arranque.
pub fn run() {
    tauri::Builder::default()
        .manage(ExternalFiles::new())
        // Asegura una sola instancia de escritorio: enfoca la ventana existente y
        // reenvía cualquier ruta PDF recibida en la segunda invocación.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
            }
            // Omite `argv[0]` (ruta del ejecutable) y descarta opciones/flags.
            for arg in argv.iter().skip(1) {
                if arg.starts_with('-') {
                    continue;
                }
                if is_supported_document(arg) {
                    app.state::<ExternalFiles>().on_open(app, arg.clone());
                }
            }
        }))
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        // Despacha peticiones de `ioun-pdf://` en tareas asíncronas para no bloquear el hilo UI.
        .register_asynchronous_uri_scheme_protocol("ioun-pdf", |_app, request, responder| {
            tauri::async_runtime::spawn(async move {
                responder.respond(pdf_protocol::handle(request).await);
            });
        })
        .setup(|app| {
            // Procesa rutas PDF recibidas como argumentos en el arranque inicial.
            let args_handle = app.handle();
            for arg in std::env::args().skip(1) {
                if arg.starts_with('-') {
                    continue;
                }
                if is_supported_document(&arg) {
                    app.state::<ExternalFiles>().on_open(args_handle, arg);
                }
            }

            let handle = app.handle().clone();
            // Inicialización: base de datos y watcher. El watcher reacciona a
            // cambios en disco; el poll de 30 s es un respaldo por si el
            // watcher pierde eventos y además sincroniza carpetas vinculadas
            // periódicamente.
            tauri::async_runtime::block_on(async move {
                match db::init(&handle).await {
                    Ok(()) => {
                        if let Err(error) = fs_watcher::start(handle.clone()).await {
                            eprintln!("[ioun] No se pudo iniciar la vigilancia de archivos: {error}");
                            let _ = handle.emit(
                                "watcher-init-failed",
                                format!("La vigilancia de archivos no pudo iniciarse: {error}"),
                            );
                        }
                        let sync_handle = handle.clone();
                        tauri::async_runtime::spawn(async move {
                            let mut interval =
                                tokio::time::interval(std::time::Duration::from_secs(30));
                            // Consume el primer tick inmediato para esperar 30 s reales
                            // antes de la primera resincronización periódica.
                            interval.tick().await;
                            loop {
                                interval.tick().await;
                                if let Err(error) = fs_watcher::refresh().await {
                                    eprintln!(
                                        "[ioun] No se pudieron actualizar las rutas vigiladas: {error}"
                                    );
                                }
                                // Solo emite `library-changed` cuando la sincronización
                                // detecta cambios efectivos.
                                match commands::library::sync_synced_folders_throttled(&sync_handle).await
                                {
                                    Ok(true) => {
                                        if let Err(error) = sync_handle.emit("library-changed", ()) {
                                            eprintln!(
                                                "[ioun] No se notificó la biblioteca sincronizada: {error}"
                                            );
                                        }
                                    }
                                    Ok(false) => {}
                                    Err(error) => {
                                        eprintln!("[ioun] Error al sincronizar carpetas: {error}")
                                    }
                                }
                            }
                        });
                    }
                    Err(e) => {
                        eprintln!("[ioun] db init error: {e}");
                        // Notificar al frontend para que muestre un estado degradado.
                        // No arrancamos el watcher ni el poll: sin BD todo fallaría.
                        let _ = handle.emit("db-init-failed", e.to_string());
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::settings::load_settings,
            commands::settings::save_settings,
            commands::library::list_library,
            commands::library::list_library_root,
            commands::library::list_folder_children,
            commands::library::add_file,
            commands::library::add_folder,
            commands::library::restore_document_to_library,
            commands::library::sync_synced_folders,
            commands::library::cancel_sync,
            commands::library::is_sync_paused,
            commands::library::rename_folder,
            commands::library::set_folder_expanded,
            commands::library::delete_folder,
            commands::library::move_doc,
            commands::library::move_folder,
            commands::library::remove_doc,
            commands::library::remove_from_library,
            commands::library::export_library,
            commands::library::import_library,
            commands::library::export_library_to_file,
            commands::library::import_library_from_file,
            commands::documents::list_documents,
            commands::documents::set_doc_view,
            commands::documents::save_document_progress,
            commands::documents::update_document_pages,
            commands::documents::open_pdf_dialog,
            commands::documents::open_folder_dialog,
            commands::documents::pdf_file_length,
            commands::documents::read_pdf_range,
            commands::library::assign_category,
            commands::library::clear_recent_docs,
            commands::library::remove_recent_doc,
            commands::annotations::list_bookmarks,
            commands::annotations::add_bookmark,
            commands::annotations::delete_bookmark,
            commands::annotations::list_comments,
            commands::annotations::add_comment,
            commands::annotations::delete_comment,
            commands::categories::list_categories,
            commands::categories::upsert_category,
            commands::categories::delete_category,
            commands::categories::set_document_category,
            commands::categories::clear_document_categories,
            commands::trash::list_trash,
            commands::trash::restore_from_trash,
            commands::trash::empty_trash,
            #[cfg(debug_assertions)]
            commands::diagnostics::get_process_rss,
            drain_pending_external_files,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            #[cfg(any(target_os = "macos", target_os = "ios"))]
            {
                if let tauri::RunEvent::Opened { urls } = event {
                    for url in urls {
                        if let Ok(path) = url.to_file_path() {
                            let path = path.to_string_lossy().into_owned();
                            if is_supported_document(&path) {
                                app_handle
                                    .state::<ExternalFiles>()
                                    .on_open(app_handle, path);
                            }
                        }
                    }
                }
            }
            #[cfg(not(any(target_os = "macos", target_os = "ios")))]
            {
                let _ = (app_handle, event);
            }
        });
}

#[cfg(test)]
mod external_files_tests {
    use super::is_supported_document;

    #[test]
    fn accepts_pdf_case_insensitively() {
        assert!(is_supported_document("/libros/manual.pdf"));
        assert!(is_supported_document("/libros/MANUAL.PDF"));
        assert!(is_supported_document("/libros/Manual.Pdf"));
    }

    #[test]
    fn rejects_other_extensions_and_bare_paths() {
        assert!(!is_supported_document("/libros/guia.md"));
        assert!(!is_supported_document("/libros/notas.txt"));
        assert!(!is_supported_document("/libros/README"));
        assert!(!is_supported_document(""));
    }
}
