//! Binario ejecutable de escritorio para Ioun.
//!
//! Delega la inicialización completa de la ventana, los plugins, la base de
//! datos y los comandos IPC en `ioun_lib::run`. En compilaciones de producción
//! para Windows oculta la consola adjunta mediante `windows_subsystem`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// Punto de entrada del binario de escritorio de Ioun.
///
/// Invoca `ioun_lib::run` para arrancar el ciclo de vida de la aplicación Tauri.
///
/// # Casos límite
///
/// - En Windows con compilación release (`not(debug_assertions)`), la aplicación
///   se inicia sin ventana de consola.
/// - En macOS y Linux el atributo `windows_subsystem` no tiene efecto.
fn main() {
    ioun_lib::run()
}
