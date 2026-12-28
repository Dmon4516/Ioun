//! Modelos de datos persistentes y de transferencia IPC de Ioun.
//!
//! Define las estructuras mapeadas desde SQLite mediante `sqlx::FromRow` y
//! serializadas en `camelCase` hacia el frontend Tauri, junto con la lista
//! canónica de columnas usada para hidratar `DocumentRecord`.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Registro completo de un documento almacenado en la tabla `documents`.
///
/// Reúne metadatos del archivo, progreso de lectura, pertenencia a biblioteca o
/// recientes, categorías asociadas y preferencias de visualización. Se serializa
/// en formato `camelCase` para el frontend.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct DocumentRecord {
    /// Identificador único del documento (`doc-*`).
    pub id: String,
    /// Ruta del archivo PDF en el sistema de archivos local.
    pub path: String,
    /// Título visible del documento en la biblioteca.
    pub title: String,
    /// Tipo de documento (por ejemplo `"pdf"`).
    pub kind: String,
    /// Número total de páginas; `0` indica que aún no se ha indexado.
    pub pages: i64,
    /// Tamaño del archivo en bytes si pudo obtenerse del disco.
    pub size_bytes: Option<i64>,
    /// Huella o hash de contenido si fue calculado.
    pub hash: Option<String>,
    /// Lista de IDs de categorías vinculadas en `document_categories`.
    pub category_ids: sqlx::types::Json<Vec<String>>,
    /// Última página abierta por el usuario (base 1 una vez leído).
    pub last_page: i64,
    /// Último porcentaje de zoom guardado para el documento.
    pub last_zoom: f64,
    /// Marca temporal en milisegundos desde epoch de la última apertura.
    pub last_opened: Option<i64>,
    /// Indica si el documento aparece en la vista de recientes.
    pub in_recent: bool,
    /// Indica si el documento está activo dentro de la biblioteca.
    pub in_library: bool,
    /// Marca temporal de creación del registro en milisegundos desde epoch.
    pub created_at: i64,
    /// Configuración de vista serializada como JSON (por ejemplo `pagesPerRow`).
    pub view: serde_json::Value,
    /// Estado adicional de visualización serializado como JSON.
    pub view_state: serde_json::Value,
    /// Posición de ordenación manual dentro de su contenedor.
    pub position: i64,
}

/// Lista SQL de columnas empleada por las consultas que hidratan
/// `DocumentRecord`.
///
/// Calcula `category_ids` como arreglo JSON a partir de `document_categories`
/// (devolviendo `[]` cuando no existen asociaciones) y expone `view_json` bajo
/// el alias `view`.
pub const DOCUMENT_COLUMNS: &str = "\
    documents.id, documents.path, documents.title, documents.kind, documents.pages, \
    documents.size_bytes, documents.hash, documents.category_id, \
    COALESCE((SELECT json_group_array(category_id) FROM document_categories \
              WHERE doc_id = documents.id), '[]') AS category_ids, \
    documents.last_page, documents.last_zoom, documents.last_opened, \
    documents.in_recent, documents.in_library, documents.created_at, \
    documents.view_json AS view, documents.view_state, documents.position";

/// Registro de una carpeta virtual o vinculada a disco dentro de `folders`.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct FolderRecord {
    /// Identificador único de la carpeta (`folder-*`).
    pub id: String,
    /// ID de la carpeta padre, o `None` si reside en la raíz de la biblioteca.
    pub parent_id: Option<String>,
    /// Nombre visible de la carpeta.
    pub name: String,
    /// Tipo de carpeta (por ejemplo virtual o `"synced"`).
    pub kind: String,
    /// Ruta en disco cuando la carpeta está sincronizada con el sistema de archivos.
    pub path: Option<String>,
    /// Estado expandido o contraído en el árbol lateral del frontend.
    pub expanded: bool,
    /// Posición de ordenación respecto a sus carpetas hermanas.
    pub position: i64,
    /// Marca temporal de creación en milisegundos desde epoch.
    pub created_at: i64,
}

/// Marcador asociado a una página específica de un documento.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Bookmark {
    /// Identificador único del marcador (`bm-*`).
    pub id: String,
    /// ID del documento propietario del marcador.
    pub doc_id: String,
    /// Número de página (base 1) al que apunta el marcador.
    pub page: i64,
    /// Etiqueta opcional del marcador; una cadena vacía es válida.
    pub name: String,
    /// Marca temporal de creación en milisegundos desde epoch.
    pub created_at: i64,
}

/// Comentario o nota textual asociada a un documento o a una página concreta.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Comment {
    /// Identificador único del comentario (`cm-*`).
    pub id: String,
    /// ID del documento al que pertenece el comentario.
    pub doc_id: String,
    /// Página asociada (base 1), o `None` si el comentario es general del documento.
    pub page: Option<i64>,
    /// Contenido textual del comentario ya recortado y no vacío.
    pub text: String,
    /// Marca temporal de creación en milisegundos desde epoch.
    pub created_at: i64,
}

/// Categoría de clasificación de documentos con color hexadecimal y orden.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    /// Identificador único de la categoría (`cat-*`).
    pub id: String,
    /// Nombre visible de la categoría.
    pub name: String,
    /// Color hexadecimal válido (`#rgb`, `#rgba`, `#rrggbb` o `#rrggbbaa`).
    pub color: String,
    /// Posición de ordenación en la lista de categorías.
    pub position: i64,
}

/// Instantánea estructural de la biblioteca usada para hidratar el árbol de
/// carpetas y las relaciones de documentos sin cargar todo el contenido.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySnapshot {
    /// Carpetas incluidas en la instantánea.
    pub folders: Vec<FolderRecord>,
    /// IDs de los documentos ubicados directamente en la raíz.
    pub root_doc_ids: Vec<String>,
    /// Mapa de ID de carpeta a la lista ordenada de IDs de documentos que contiene.
    pub folder_docs: std::collections::HashMap<String, Vec<String>>,
    /// Subcarpetas de cada carpeta, para poder mostrar el contador sin cargarlas.
    pub folder_child_counts: std::collections::HashMap<String, i64>,
}
