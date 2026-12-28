//! Vigilancia del sistema de archivos para mantener sincronizada la biblioteca.
//!
//! Observa recursivamente las raíces de carpetas vinculadas (`kind = 'synced'`)
//! y de forma no recursiva los directorios contenedores de documentos sueltos.
//! Agrupa ráfagas de eventos durante 200 ms, empareja renombrados para
//! actualizar rutas en la base de datos, resincroniza únicamente las rutas
//! afectadas y emite `library-changed` al frontend cuando hay cambios reales.

use notify::{
    Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher,
    event::{ModifyKind, RenameMode},
};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::OnceLock,
    time::Duration,
};
use tauri::{AppHandle, Emitter};
use tokio::sync::{Mutex, mpsc};

/// Estado interno protegido por mutex del observador `notify` activo.
struct WatcherState {
    /// Instancia del watcher nativo proporcionado por `notify`.
    watcher: RecommendedWatcher,
    /// Conjunto de directorios vigilados actualmente junto con su modo de recursividad.
    paths: HashMap<PathBuf, RecursiveMode>,
}

/// Instancia global única del watcher del sistema de archivos.
static WATCHER: OnceLock<Mutex<WatcherState>> = OnceLock::new();

/// Clasifica un evento del sistema de archivos en relevante (afecta a la
/// biblioteca) o ignorable (accesos, metadatos, otros).
///
/// Solo los eventos relevantes justifican una resincronización y la emisión de
/// `library-changed`.
///
/// # Parámetros
///
/// - `event`: evento emitido por `notify`.
///
/// # Retorno
///
/// `true` para creaciones, eliminaciones, cambios de nombre/datos o eventos
/// genéricos (`Any`); `false` para accesos, metadatos y `Other`.
///
/// # Casos límite
///
/// - Variantes futuras de `ModifyKind` no contempladas se ignoran por defecto
///   (`_ => false`).
fn is_relevant(event: &Event) -> bool {
    match &event.kind {
        EventKind::Create(_) => true,
        EventKind::Remove(_) => true,
        EventKind::Modify(kind) => match kind {
            ModifyKind::Name(_) => true,
            ModifyKind::Data(_) => true,
            ModifyKind::Any => true,
            // Metadata incluye accesos, cambios de permisos, timestamps: no
            // afectan a la biblioteca lógica.
            ModifyKind::Metadata(_) => false,
            _ => false,
        },
        EventKind::Access(_) => false,
        EventKind::Any => true,
        EventKind::Other => false,
    }
}

/// Inicia la vigilancia de archivos y lanza el bucle asíncrono que procesa
/// lotes de eventos con debounce.
///
/// Crea un canal ilimitado para desacoplar el callback de `notify` del runtime
/// de Tokio, registra el estado global en `WATCHER`, calcula las rutas
/// iniciales mediante `refresh` y lanza una tarea que espera 200 ms por ráfaga
/// antes de emparejar renombrados y resincronizar.
///
/// # Parámetros
///
/// - `app`: identificador de la aplicación Tauri usado para sincronizar la
///   biblioteca y emitir `library-changed`.
///
/// # Retorno
///
/// `Ok(())` si el watcher quedó iniciado o ya estaba activo previamente.
///
/// # Errores
///
/// Devuelve un error textual si falla la creación del watcher nativo, el
/// registro en `WATCHER` o la primera actualización de rutas en `refresh`.
///
/// # Casos límite
///
/// - Es idempotente cuando `WATCHER` ya contiene una instancia: devuelve
///   `Ok(())` sin duplicar tareas.
/// - Los errores al actualizar rutas renombradas, resincronizar o refrescar
///   el watcher se registran en `stderr` sin detener el bucle principal.
/// - Si todos los eventos de una ráfaga son irrelevantes (accesos o
///   metadatos), `changed_paths` queda vacío y se omite el escaneo de la
///   biblioteca.
pub async fn start(app: AppHandle) -> Result<(), String> {
    if WATCHER.get().is_some() {
        return Ok(());
    }

    // Canal sin bloqueo: el hilo interno de `notify` solo encola eventos.
    let (sender, mut receiver) = mpsc::unbounded_channel();
    let watcher = notify::recommended_watcher(move |result: notify::Result<Event>| match result {
        Ok(event) => {
            let _ = sender.send(event);
        }
        Err(error) => eprintln!("[fs-watcher] Error de vigilancia: {error}"),
    })
    .map_err(|error| error.to_string())?;

    WATCHER
        .set(Mutex::new(WatcherState {
            watcher,
            paths: HashMap::new(),
        }))
        .map_err(|_| "La vigilancia de archivos ya estaba iniciada".to_string())?;
    refresh().await?;

    tauri::async_runtime::spawn(async move {
        while let Some(first) = receiver.recv().await {
            // Ventana de coalescencia de 200 ms para agrupar ráfagas de cambios
            // (por ejemplo, escrituras atómicas o pares `From`/`To` de rename).
            let mut events = vec![first];
            tokio::time::sleep(Duration::from_millis(200)).await;
            while let Ok(event) = receiver.try_recv() {
                events.push(event);
            }

            let (renames, consumed_events) = rename_pairs(&events);
            // Solo consideramos "cambio" si hay eventos relevantes fuera de los
            // renombrados ya procesados, o si algún rename actualizó rutas.
            // Las rutas afectadas se pasan al sync para no reescanear raíces
            // ajenas al cambio (en especial, carpetas grandes ya cargadas).
            let mut changed = false;
            let mut changed_paths: Vec<PathBuf> = Vec::new();
            for (i, event) in events.iter().enumerate() {
                if consumed_events.contains(&i) {
                    continue;
                }
                if is_relevant(event) {
                    changed = true;
                    changed_paths.extend(event.paths.iter().cloned());
                }
            }

            // Aplica cada rename detectado en BD antes de sincronizar las carpetas.
            for (old_path, new_path) in renames {
                changed_paths.push(old_path.clone());
                changed_paths.push(new_path.clone());
                match crate::commands::library::update_paths_after_rename(&old_path, &new_path)
                    .await
                {
                    Ok(updated) => changed |= updated,
                    Err(error) => eprintln!(
                        "[fs-watcher] No se pudo actualizar la ruta {} → {}: {error}",
                        old_path.display(),
                        new_path.display()
                    ),
                }
            }

            // Sin rutas cambiadas (eventos irrelevantes: accesos, metadatos) no
            // hay nada que resincronizar: antes se lanzaba un scan completo por
            // cada ráfaga, también por eventos que no afectan a la biblioteca.
            if !changed_paths.is_empty() {
                match crate::commands::library::sync_synced_folders_for_paths(&app, &changed_paths)
                    .await
                {
                    Ok(synced) => changed |= synced,
                    Err(error) => {
                        eprintln!("[fs-watcher] No se pudo sincronizar la biblioteca: {error}")
                    }
                }
            }
            // Recalcula las rutas vigiladas por si se añadieron, movieron o quitaron carpetas.
            if let Err(error) = refresh().await {
                eprintln!("[fs-watcher] No se pudieron actualizar las rutas vigiladas: {error}");
            }
            if changed && let Err(error) = app.emit("library-changed", ()) {
                eprintln!("[fs-watcher] No se notificó el cambio: {error}");
            }
        }
    });
    Ok(())
}

/// Reconcilia el conjunto de rutas vigiladas por `notify` con el estado actual
/// de la base de datos.
///
/// Vigila recursivamente cada carpeta raíz sincronizada (y de forma no
/// recursiva su directorio padre para detectar renombrados de la propia raíz).
/// Para documentos fuera de esas raíces, vigila de forma no recursiva su
/// directorio padre y abuelo.
///
/// # Retorno
///
/// `Ok(())` al completar la conciliación o si el watcher aún no fue iniciado.
///
/// # Errores
///
/// Devuelve un error textual si la base de datos no está disponible o falla
/// alguna de las consultas SQL sobre `folders` o `documents`.
///
/// # Casos límite
///
/// - Si `WATCHER` aún no está inicializado, retorna `Ok(())` sin hacer nada.
/// - Los directorios que dejaron de existir en disco (`!path.is_dir()`) se
///   omiten al registrar nuevas vigilancias.
/// - Si un directorio cambia entre modo recursivo y no recursivo, se retira
///   primero con `unwatch` antes de volver a registrarlo.
/// - Los errores individuales de `watch`/`unwatch` se registran en `stderr` sin
///   abortar el resto de rutas.
pub async fn refresh() -> Result<(), String> {
    let Some(state) = WATCHER.get() else {
        return Ok(());
    };
    let pool = crate::db::pool().await.map_err(|error| error.to_string())?;
    // Consulta raíces sincronizadas de primer nivel y documentos activos o recientes.
    let roots: Vec<String> = sqlx::query_scalar(
        "SELECT path FROM folders WHERE kind = 'synced' AND parent_id IS NULL AND path IS NOT NULL",
    )
    .fetch_all(pool)
    .await
    .map_err(|error| error.to_string())?;
    let documents: Vec<String> =
        sqlx::query_scalar("SELECT path FROM documents WHERE in_library = 1 OR in_recent = 1")
            .fetch_all(pool)
            .await
            .map_err(|error| error.to_string())?;

    let mut desired = HashMap::new();
    let mut recursive_roots = Vec::new();
    // Las raíces sincronizadas requieren vigilancia recursiva; su padre se vigila
    // sin recursión para captar renames o eliminaciones de la propia raíz.
    for root in roots {
        let path = PathBuf::from(root);
        recursive_roots.push(path.clone());
        desired.insert(path.clone(), RecursiveMode::Recursive);
        if let Some(parent) = path.parent() {
            desired
                .entry(parent.to_path_buf())
                .or_insert(RecursiveMode::NonRecursive);
        }
    }
    // Documentos ya cubiertos por una raíz recursiva se omiten; para el resto
    // se vigilan su padre y su abuelo en modo no recursivo.
    for document in documents {
        let document_path = Path::new(&document);
        if recursive_roots
            .iter()
            .any(|root| document_path.starts_with(root))
        {
            continue;
        }
        let Some(parent) = document_path.parent() else {
            continue;
        };
        desired
            .entry(parent.to_path_buf())
            .or_insert(RecursiveMode::NonRecursive);
        if let Some(grandparent) = parent.parent() {
            desired
                .entry(grandparent.to_path_buf())
                .or_insert(RecursiveMode::NonRecursive);
        }
    }

    // Adquiere el mutex después de terminar las consultas SQL para no bloquear
    // otras operaciones durante E/S de base de datos.
    let mut state = state.lock().await;
    // Deja de vigilar rutas que ya no pertenecen al conjunto deseado.
    let removed: Vec<PathBuf> = state
        .paths
        .keys()
        .filter(|path| !desired.contains_key(*path))
        .cloned()
        .collect();
    for path in removed {
        if let Err(error) = state.watcher.unwatch(&path) {
            eprintln!(
                "[fs-watcher] No se pudo dejar de vigilar {}: {error}",
                path.display()
            );
        }
        state.paths.remove(&path);
    }

    // Alta o cambio de modo de vigilancia para las rutas deseadas.
    for (path, mode) in desired {
        if state.paths.get(&path) == Some(&mode) {
            continue;
        }
        if !path.is_dir() {
            continue;
        }
        if state.paths.contains_key(&path) {
            if let Err(error) = state.watcher.unwatch(&path) {
                eprintln!(
                    "[fs-watcher] No se pudo cambiar la vigilancia de {}: {error}",
                    path.display()
                );
            }
            state.paths.remove(&path);
        }
        match state.watcher.watch(&path, mode) {
            Ok(()) => {
                state.paths.insert(path, mode);
            }
            Err(error) => eprintln!(
                "[fs-watcher] No se pudo vigilar {}: {error}",
                path.display()
            ),
        }
    }
    Ok(())
}

/// Extrae pares `(ruta_origen, ruta_destino)` de eventos de renombrado dentro
/// de una ráfaga y devuelve los índices de eventos consumidos.
///
/// Soporta tanto eventos unificados (`RenameMode::Both` / `RenameMode::Any`
/// con dos rutas) como secuencias separadas `RenameMode::From` seguidas de
/// `RenameMode::To` emparejadas en orden FIFO.
///
/// # Parámetros
///
/// - `events`: secuencia de eventos capturados en la ventana de debounce.
///
/// # Retorno
///
/// Tupla con el vector de pares `(old_path, new_path)` y el conjunto de
/// índices de `events` que quedaron emparejados y no deben reprocesarse como
/// eventos genéricos.
///
/// # Casos límite
///
/// - Eventos `From` sin su correspondiente `To` (por ejemplo, mover un archivo
///   fuera del árbol vigilado) no se marcan como consumidos y se procesarán como
///   eventos relevantes ordinarios.
/// - Eventos con un número de rutas inesperado se ignoran.
fn rename_pairs(events: &[Event]) -> (Vec<(PathBuf, PathBuf)>, HashSet<usize>) {
    let mut pairs = Vec::new();
    let mut consumed = HashSet::new();
    // Cola FIFO para emparejar eventos `From` y `To` emitidos por separado.
    let mut from_paths = VecDeque::new();

    for (index, event) in events.iter().enumerate() {
        let EventKind::Modify(ModifyKind::Name(mode)) = &event.kind else {
            continue;
        };
        match mode {
            RenameMode::Both | RenameMode::Any if event.paths.len() == 2 => {
                pairs.push((event.paths[0].clone(), event.paths[1].clone()));
                consumed.insert(index);
            }
            RenameMode::From if event.paths.len() == 1 => {
                from_paths.push_back((index, event.paths[0].clone()));
            }
            RenameMode::To if event.paths.len() == 1 => {
                if let Some((from_index, old_path)) = from_paths.pop_front() {
                    pairs.push((old_path, event.paths[0].clone()));
                    consumed.insert(from_index);
                    consumed.insert(index);
                }
            }
            _ => {}
        }
    }

    (pairs, consumed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_single_event_with_both_rename_paths() {
        let event = Event::new(EventKind::Modify(ModifyKind::Name(RenameMode::Both)))
            .add_path(PathBuf::from("/docs/old.pdf"))
            .add_path(PathBuf::from("/docs/new.pdf"));

        let (pairs, consumed) = rename_pairs(&[event]);

        assert_eq!(
            pairs,
            vec![(
                PathBuf::from("/docs/old.pdf"),
                PathBuf::from("/docs/new.pdf")
            )]
        );
        assert_eq!(consumed, HashSet::from([0]));
    }

    #[test]
    fn pairs_separate_from_and_to_rename_events() {
        let from = Event::new(EventKind::Modify(ModifyKind::Name(RenameMode::From)))
            .add_path(PathBuf::from("/docs/old.pdf"));
        let to = Event::new(EventKind::Modify(ModifyKind::Name(RenameMode::To)))
            .add_path(PathBuf::from("/docs/new.pdf"));

        let (pairs, consumed) = rename_pairs(&[from, to]);

        assert_eq!(
            pairs,
            vec![(
                PathBuf::from("/docs/old.pdf"),
                PathBuf::from("/docs/new.pdf")
            )]
        );
        assert_eq!(consumed, HashSet::from([0, 1]));
    }

    #[test]
    fn access_and_metadata_events_are_ignored() {
        let access = Event::new(EventKind::Access(notify::event::AccessKind::Read))
            .add_path(PathBuf::from("/docs/file.pdf"));
        let metadata = Event::new(EventKind::Modify(ModifyKind::Metadata(
            notify::event::MetadataKind::AccessTime,
        )))
        .add_path(PathBuf::from("/docs/file.pdf"));

        assert!(!is_relevant(&access));
        assert!(!is_relevant(&metadata));
    }

    #[test]
    fn create_and_data_modifications_are_relevant() {
        let create = Event::new(EventKind::Create(notify::event::CreateKind::File))
            .add_path(PathBuf::from("/docs/file.pdf"));
        let data = Event::new(EventKind::Modify(ModifyKind::Data(
            notify::event::DataChange::Content,
        )))
        .add_path(PathBuf::from("/docs/file.pdf"));

        assert!(is_relevant(&create));
        assert!(is_relevant(&data));
    }
}
