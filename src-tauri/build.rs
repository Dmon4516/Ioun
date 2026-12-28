//! Script de compilación de Cargo para la aplicación Tauri de Ioun.
//!
//! Cargo ejecuta este archivo antes de compilar el crate principal con el fin
//! de generar artefactos y metadatos requeridos por Tauri (configuración
//! embebida, permisos, iconos y recursos de la plataforma).

/// Punto de entrada del script de compilación de Cargo.
///
/// Delega en `tauri_build::build` la preparación completa del entorno de
/// compilación de Tauri antes de compilar el binario y la librería.
///
/// # Casos límite
///
/// - Si falta configuración válida de Tauri o falla la generación de recursos,
///   `tauri_build::build` aborta la compilación con un código de error distinto
///   de cero.
fn main() {
    // Ejecuta las comprobaciones y generación de archivos de Tauri en tiempo de build.
    tauri_build::build()
}
