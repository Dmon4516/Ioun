//! Agrupación de los módulos de comandos IPC expuestos al frontend de Ioun.
//!
//! Cada submódulo concentra las operaciones de un dominio funcional (anotaciones,
//! categorías, documentos, biblioteca, configuración y papelera). El módulo
//! `diagnostics` se compila únicamente cuando `debug_assertions` está activo.

/// Gestión de marcadores y comentarios asociados a documentos.
pub mod annotations;
/// Gestión de categorías y sus asignaciones a documentos.
pub mod categories;
/// Comandos de diagnóstico de memoria disponibles solo en desarrollo.
#[cfg(debug_assertions)]
pub mod diagnostics;
/// Consulta, progreso, diálogos nativos y lectura por rangos de documentos PDF.
pub mod documents;
/// Gestión y sincronización de la biblioteca y carpetas vinculadas.
pub mod library;
/// Lectura y guardado de preferencias persistentes de la aplicación.
pub mod settings;
/// Operaciones de papelera de reciclaje lógica y restauración de entidades.
pub mod trash;
