//! Diagnóstico para las mediciones de desarrollo.
//!
//! Todo el módulo está detrás de `debug_assertions`: no se expone en builds de
//! producción, para no ampliar la superficie de comandos sin necesidad.

#[cfg(debug_assertions)]
use serde::Serialize;
#[cfg(debug_assertions)]
use sysinfo::{Pid, ProcessesToUpdate, System};

/// Métricas de consumo de memoria (en megabytes) del proceso de Ioun y su
/// árbol de procesos hijo.
#[cfg(debug_assertions)]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessMemory {
    /// RSS del proceso de la app (el lado Rust).
    pub rss_mb: f64,
    /// RSS del proceso y todos sus descendientes. En macOS el contenido del
    /// webview (donde vive pdf.js y la capa de texto) es un proceso hijo
    /// (`WebContent`), así que este es el número que hay que mirar para medir
    /// el visor. En Linux, el `WebKitWebProcess`.
    pub tree_rss_mb: f64,
    /// Memoria virtual del proceso principal de la aplicación en MiB.
    pub virtual_mb: f64,
}

/// Devuelve el consumo de memoria del proceso actual y de su descendencia.
/// Solo disponible en builds de desarrollo.
///
/// Ejecuta el muestreo con `sysinfo` dentro de `spawn_blocking` para no
/// bloquear el hilo del runtime asíncrono.
///
/// # Retorno
///
/// Estructura `ProcessMemory` con `rss_mb`, `tree_rss_mb` y `virtual_mb`.
///
/// # Errores
///
/// Devuelve error si falla el despacho de `spawn_blocking` o si `measure_memory`
/// no logra localizar el proceso actual en la tabla del sistema.
#[cfg(debug_assertions)]
#[tauri::command]
pub async fn get_process_rss() -> Result<ProcessMemory, String> {
    tokio::task::spawn_blocking(measure_memory)
        .await
        .map_err(|error| format!("spawn_blocking: {error}"))?
}

/// Mide la memoria residente (propia y de todo el árbol hijo) y la memoria
/// virtual del proceso actual usando `sysinfo`.
///
/// # Retorno
///
/// `ProcessMemory` expresado en MiB (`1024 * 1024` bytes).
///
/// # Errores
///
/// Devuelve error si `sysinfo::System` no encuentra la entrada correspondiente
/// al PID del proceso en curso.
///
/// # Casos límite
///
/// - Utiliza `saturating_add` al acumular bytes del árbol para evitar
///   desbordamientos.
/// - Solo incluye descendientes hasta una profundidad máxima de 16 niveles.
#[cfg(debug_assertions)]
fn measure_memory() -> Result<ProcessMemory, String> {
    let pid = Pid::from_u32(std::process::id());
    let mut system = System::new();
    // Refresca la tabla completa de procesos para poder recorrer hijos del webview.
    system.refresh_processes(ProcessesToUpdate::All, true);

    let own = system
        .process(pid)
        .ok_or_else(|| "no se encontró el proceso actual".to_string())?;

    // Acumula el RSS del proceso principal y de todos sus procesos descendientes.
    let mut tree_bytes: u64 = 0;
    for (candidate, process) in system.processes() {
        if *candidate == pid || is_descendant(&system, *candidate, pid) {
            tree_bytes = tree_bytes.saturating_add(process.memory());
        }
    }

    // `memory()` y `virtual_memory()` devuelven bytes.
    const BYTES_PER_MB: f64 = 1024.0 * 1024.0;
    Ok(ProcessMemory {
        rss_mb: own.memory() as f64 / BYTES_PER_MB,
        tree_rss_mb: tree_bytes as f64 / BYTES_PER_MB,
        virtual_mb: own.virtual_memory() as f64 / BYTES_PER_MB,
    })
}

/// Determina si `candidate` es un proceso descendiente de `root`.
///
/// Recorre la cadena de padres hacia arriba acotando la profundidad máxima a 16
/// niveles por si la jerarquía reportada por el sistema estuviera mal formada
/// o contuviera ciclos.
///
/// # Parámetros
///
/// - `system`: instantánea de procesos de `sysinfo`.
/// - `candidate`: PID a comprobar.
/// - `root`: PID ancestro buscado.
///
/// # Retorno
///
/// `true` si `root` aparece en la cadena de ancestros de `candidate` dentro de
/// 16 saltos; `false` en caso contrario.
///
/// # Casos límite
///
/// - Si `candidate == root`, solo devuelve `true` si existiera un ciclo (el
///   llamador evalúa explícitamente `*candidate == pid`).
#[cfg(debug_assertions)]
fn is_descendant(system: &System, candidate: Pid, root: Pid) -> bool {
    let mut current = system
        .process(candidate)
        .and_then(|process| process.parent());
    let mut depth = 0;
    while let Some(parent) = current {
        if parent == root {
            return true;
        }
        depth += 1;
        // Cota defensiva contra ciclos o árboles de procesos corruptos.
        if depth > 16 {
            return false;
        }
        current = system.process(parent).and_then(|process| process.parent());
    }
    false
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::measure_memory;

    #[test]
    fn measures_megabytes_not_kilobytes() {
        let memory = measure_memory().expect("medición");
        // Si `Process::memory()` devolviera KiB en vez de bytes, el valor saldría
        // 1024 veces más pequeño y esta cota lo detectaría.
        assert!(
            memory.rss_mb > 0.1,
            "rss_mb sospechosamente bajo: {}",
            memory.rss_mb
        );
        assert!(
            memory.rss_mb < 4096.0,
            "rss_mb fuera de rango: {}",
            memory.rss_mb
        );
        assert!(
            memory.tree_rss_mb >= memory.rss_mb,
            "el árbol ({}) no puede pesar menos que el propio proceso ({})",
            memory.tree_rss_mb,
            memory.rss_mb
        );
    }
}
