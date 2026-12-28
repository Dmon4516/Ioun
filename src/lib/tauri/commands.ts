/**
 * Wrappers tipados sobre los comandos IPC (`invoke`) expuestos por el backend
 * Rust de Tauri. Centraliza los nombres de comando y la normalización de
 * parámetros opcionales para el resto del frontend.
 */
import { invoke } from "@tauri-apps/api/core";
import type {
  Settings, DocumentRecord, DocumentView, FolderRecord, Bookmark, Comment, Category,
  LibrarySnapshot, FolderChildren, TrashItem, ImportSummary,
} from "$lib/types";

/* ───── Settings ───── */

/**
 * Carga la configuración persistida en el backend.
 *
 * @returns Objeto `Settings` almacenado o `null` si aún no existe configuración guardada.
 * @throws Propaga errores IPC o de lectura/deserialización desde Rust.
 */
export function loadSettings(): Promise<Settings | null> {
  return invoke("load_settings");
}

/**
 * Persiste el objeto completo de configuración en el backend.
 *
 * @param s Configuración actual a guardar.
 * @returns Promesa resuelta cuando Rust confirma la escritura.
 * @throws Propaga errores IPC o de persistencia desde Rust.
 */
export function saveSettings(s: Settings): Promise<void> {
  return invoke("save_settings", { settings: s });
}

/* ───── Library ───── */

/**
 * Recupera la instantánea completa de carpetas y asociaciones documento-carpeta.
 *
 * @returns Instantánea `LibrarySnapshot` con todo el árbol de biblioteca.
 * @throws Propaga errores IPC o de base de datos desde Rust.
 */
export function listLibrary(): Promise<LibrarySnapshot> {
  return invoke("list_library");
}

/**
 * Raíces del árbol + mapa completo `carpeta → documentos`.
 * Permite pintar la vista inicial y los contadores sin cargar subárboles cerrados.
 *
 * @returns Instantánea `LibrarySnapshot` acotada al nivel raíz y metadatos de conteo.
 * @throws Propaga errores IPC o de base de datos desde Rust.
 */
export function listLibraryRoot(): Promise<LibrarySnapshot> {
  return invoke("list_library_root");
}

/**
 * Carga bajo demanda las subcarpetas directas de una carpeta concreta.
 *
 * @param folderId Identificador de la carpeta padre.
 * @returns Objeto `FolderChildren` con sus carpetas hijas directas.
 * @throws Propaga errores IPC si la carpeta falla al consultarse en Rust.
 */
export function listFolderChildren(folderId: string): Promise<FolderChildren> {
  return invoke("list_folder_children", { folderId });
}

/**
 * Obtiene todos los registros de documentos almacenados en la base de datos.
 *
 * @returns Lista completa de `DocumentRecord`.
 * @throws Propaga errores IPC o de base de datos desde Rust.
 */
export function listDocuments(): Promise<DocumentRecord[]> {
  return invoke("list_documents");
}

/**
 * Registra un archivo del disco en la biblioteca (y opcionalmente dentro de una carpeta).
 *
 * @param path Ruta absoluta del archivo en el sistema.
 * @param folderId Carpeta destino opcional; si se omite o es `undefined`, se envía `null` (raíz).
 * @returns Registro `DocumentRecord` creado o actualizado por el backend.
 * @throws Propaga errores de validación, E/S o base de datos desde Rust.
 */
export function addFile(path: string, folderId?: string | null): Promise<DocumentRecord> {
  return invoke("add_file", { path, folderId: folderId ?? null });
}

/**
 * Crea una carpeta virtual (`temp`) o sincronizada con disco (`synced`).
 *
 * @param name Nombre visible de la carpeta.
 * @param kind Tipo de carpeta (`"temp"` o `"synced"`).
 * @param parentId Carpeta padre opcional; se normaliza a `null` para la raíz.
 * @param path Ruta real en disco para carpetas `"synced"`; se normaliza a `null` si se omite.
 * @returns Registro `FolderRecord` creado por el backend.
 * @throws Propaga errores de validación o persistencia desde Rust.
 */
export function addFolder(
  name: string,
  kind: "temp" | "synced",
  parentId?: string | null,
  path?: string | null,
): Promise<FolderRecord> {
  return invoke("add_folder", { name, kind, parentId: parentId ?? null, path: path ?? null });
}

/**
 * Marca un documento existente (por ejemplo de recientes) como perteneciente a la biblioteca.
 *
 * @param docId Identificador del documento a restaurar en la biblioteca.
 * @returns Promesa resuelta al actualizarse el registro.
 * @throws Propaga errores IPC o de base de datos desde Rust.
 */
export function restoreDocumentToLibrary(docId: string): Promise<void> {
  return invoke("restore_document_to_library", { docId });
}

/**
 * Arranca el sync de carpetas vinculadas y vuelve enseguida: el progreso llega
 * mediante el evento `sync-progress`.
 *
 * @returns Promesa resuelta cuando se inicia o solicita el ciclo de sincronización.
 * @throws Propaga errores IPC si no puede iniciarse la tarea de sync.
 */
export function syncSyncedFolders(): Promise<void> {
  return invoke("sync_synced_folders");
}

/**
 * Solicita la cancelación o pausa de la sincronización en curso de carpetas vinculadas.
 *
 * @returns Promesa resuelta cuando el backend registra la solicitud.
 * @throws Propaga errores IPC desde Rust.
 */
export function cancelSync(): Promise<void> {
  return invoke("cancel_sync");
}

/**
 * Consulta si la sincronización automática de carpetas está actualmente en pausa.
 *
 * @returns `true` si el backend mantiene el sync pausado.
 * @throws Propaga errores IPC desde Rust.
 */
export function isSyncPaused(): Promise<boolean> {
  return invoke("is_sync_paused");
}

/**
 * Renombra una carpeta existente en la biblioteca.
 *
 * @param id Identificador de la carpeta.
 * @param name Nuevo nombre visible.
 * @returns Promesa resuelta cuando se guarda el nuevo nombre.
 * @throws Propaga errores de validación o base de datos desde Rust.
 */
export function renameFolder(id: string, name: string): Promise<void> {
  return invoke("rename_folder", { id, name });
}

/**
 * Persiste el estado expandido/colapsado de una carpeta en el árbol lateral.
 *
 * @param id Identificador de la carpeta.
 * @param expanded `true` para expandida, `false` para colapsada.
 * @returns Promesa resuelta al completarse la actualización.
 * @throws Propaga errores IPC desde Rust.
 */
export function setFolderExpanded(id: string, expanded: boolean): Promise<void> {
  return invoke("set_folder_expanded", { id, expanded });
}

/**
 * Elimina una carpeta (enviándola a la papelera según la política del backend).
 *
 * @param id Identificador de la carpeta a eliminar.
 * @param deleteContents Si es `true`, también elimina los documentos contenidos; si es `false`, los conserva.
 * @returns Lista de IDs de documentos afectados/eliminados devuelta por Rust.
 * @throws Propaga errores IPC o de transacción desde Rust.
 */
export function deleteFolder(id: string, deleteContents: boolean): Promise<string[]> {
  return invoke("delete_folder", { id, deleteContents });
}

/**
 * Mueve un documento a una carpeta destino (o a la raíz si es `null`) en una posición dada.
 *
 * @param docId Identificador del documento movido.
 * @param folderId ID de la carpeta destino o `null` para mover a la raíz.
 * @param position Índice de ordenación deseado dentro del destino.
 * @returns Promesa resuelta al persistirse el nuevo orden.
 * @throws Propaga errores de validación o base de datos desde Rust.
 */
export function moveDoc(docId: string, folderId: string | null, position: number): Promise<void> {
  return invoke("move_doc", { docId, folderId, position });
}

/**
 * Mueve y reordena una carpeta dentro de otra carpeta padre o en la raíz.
 *
 * @param folderId Identificador de la carpeta movida.
 * @param parentId ID de la nueva carpeta padre o `null` para mover a la raíz.
 * @param position Índice de inserción entre las carpetas hermanas.
 * @param allowReparentSynced Permite reparentar raíces sincronizadas (por defecto `false`).
 * @returns Promesa resuelta al persistirse el cambio.
 * @throws Propaga errores si el movimiento crea ciclos o viola restricciones de carpetas sincronizadas.
 */
export function moveFolder(
  folderId: string,
  parentId: string | null,
  position: number,
  allowReparentSynced = false,
): Promise<void> {
  return invoke("move_folder", { folderId, parentId, position, allowReparentSynced });
}

/**
 * Elimina un documento de la aplicación/base de datos (o lo traslada a la papelera según backend).
 *
 * @param docId Identificador del documento.
 * @returns Promesa resuelta al completarse la operación.
 * @throws Propaga errores IPC o de base de datos desde Rust.
 */
export function removeDoc(docId: string): Promise<void> {
  return invoke("remove_doc", { docId });
}

/**
 * Retira un documento de la biblioteca manteniendo su registro fuera de ella (p. ej. si sigue en recientes).
 *
 * @param docId Identificador del documento.
 * @returns Promesa resuelta al completarse la actualización.
 * @throws Propaga errores IPC desde Rust.
 */
export function removeFromLibrary(docId: string): Promise<void> {
  return invoke("remove_from_library", { docId });
}

/**
 * Asigna una única categoría al documento o limpia la asignación si es `null`.
 *
 * @param docId Identificador del documento.
 * @param categoryId ID de la categoría o `null` para desasignar.
 * @returns Promesa resuelta al guardarse la relación.
 * @throws Propaga errores IPC desde Rust.
 */
export function assignCategory(docId: string, categoryId: string | null): Promise<void> {
  return invoke("assign_category", { docId, categoryId });
}

/**
 * Añade o retira una categoría específica en la relación muchos-a-muchos de un documento.
 *
 * @param docId Identificador del documento.
 * @param categoryId Identificador de la categoría.
 * @param assigned `true` para vincular la categoría, `false` para quitarla.
 * @returns Promesa resuelta al persistirse el cambio.
 * @throws Propaga errores IPC desde Rust.
 */
export function setDocumentCategory(
  docId: string,
  categoryId: string,
  assigned: boolean,
): Promise<void> {
  return invoke("set_document_category", { docId, categoryId, assigned });
}

/**
 * Elimina todas las categorías asignadas a un documento.
 *
 * @param docId Identificador del documento.
 * @returns Promesa resuelta al limpiarse sus asociaciones.
 * @throws Propaga errores IPC desde Rust.
 */
export function clearDocumentCategories(docId: string): Promise<void> {
  return invoke("clear_document_categories", { docId });
}

/**
 * Limpia la lista completa de documentos recientes.
 *
 * @returns Promesa resuelta al finalizar el borrado.
 * @throws Propaga errores IPC desde Rust.
 */
export function clearRecentDocs(): Promise<void> {
  return invoke("clear_recent_docs");
}

/**
 * Retira un documento concreto del historial de recientes.
 *
 * @param docId Identificador del documento.
 * @returns Promesa resuelta al completarse la actualización.
 * @throws Propaga errores IPC desde Rust.
 */
export function removeRecentDoc(docId: string): Promise<void> {
  return invoke("remove_recent_doc", { docId });
}

/**
 * Guarda los overrides de visualización (`pagesPerRow`, `continuousScroll`) de un documento.
 *
 * @param docId Identificador del documento.
 * @param view Objeto de preferencias específicas del documento.
 * @returns Promesa resuelta al persistirse la vista.
 * @throws Propaga errores IPC desde Rust.
 */
export function setDocView(docId: string, view: DocumentView): Promise<void> {
  return invoke("set_doc_view", { docId, view });
}

/**
 * Persiste la última página leída y el nivel de zoom de un documento.
 *
 * @param docId Identificador del documento.
 * @param page Número de página actual (base 1).
 * @param zoom Nivel de zoom porcentual actual.
 * @returns Promesa resuelta al persistirse el progreso.
 * @throws Propaga errores IPC desde Rust.
 */
export function saveDocumentProgress(
  docId: string,
  page: number,
  zoom: number,
): Promise<void> {
  return invoke("save_document_progress", { docId, page, zoom });
}

/**
 * Longitud real del PDF en disco: pdf.js la necesita antes de pedir rangos.
 *
 * @param path Ruta absoluta del archivo PDF.
 * @returns Tamaño total del archivo en bytes.
 * @throws Propaga errores de acceso o ruta inválida desde Rust.
 */
export function pdfFileLength(path: string): Promise<number> {
  return invoke("pdf_file_length", { path });
}

/**
 * Lee el rango de bytes `[begin, end)` del PDF en disco. `end` es exclusivo,
 * siguiendo la convención de rangos de lectura parcial.
 *
 * @param path Ruta absoluta del archivo PDF.
 * @param begin Desplazamiento inicial en bytes (inclusivo).
 * @param end Desplazamiento final en bytes (exclusivo).
 * @returns Buffer binario con el fragmento solicitado.
 * @throws Propaga errores de lectura, rango inválido o archivo inexistente desde Rust.
 */
export function readPdfRange(path: string, begin: number, end: number): Promise<ArrayBuffer> {
  return invoke("read_pdf_range", { path, begin, end });
}

/**
 * Actualiza el recuento total de páginas conocido para un documento una vez abierto.
 *
 * @param docId Identificador del documento.
 * @param pages Número total de páginas del archivo.
 * @returns Promesa resuelta al guardarse el contador.
 * @throws Propaga errores IPC desde Rust.
 */
export function updateDocumentPages(docId: string, pages: number): Promise<void> {
  return invoke("update_document_pages", { docId, pages });
}

/**
 * Drena la cola de archivos externos recibidos por el SO antes de que la UI
 * estuviera lista para escuchar eventos.
 *
 * @returns Lista de rutas pendientes entregadas y vaciadas por el backend.
 * @throws Propaga errores IPC desde Rust.
 */
export function drainPendingExternalFiles(): Promise<string[]> {
  return invoke("drain_pending_external_files");
}

/* ───── Trash ───── */

/**
 * Lista los elementos actualmente presentes en la papelera interna.
 *
 * @returns Arreglo de `TrashItem`.
 * @throws Propaga errores IPC desde Rust.
 */
export function listTrash(): Promise<TrashItem[]> {
  return invoke("list_trash");
}

/**
 * Restaura un elemento desde la papelera hacia la biblioteca.
 *
 * @param id Identificador del elemento en la papelera.
 * @returns Lista de IDs restaurados devuelta por Rust.
 * @throws Propaga errores IPC o si el elemento ya no existe.
 */
export function restoreFromTrash(id: string): Promise<string[]> {
  return invoke("restore_from_trash", { id });
}

/**
 * Vacía definitivamente todos los elementos de la papelera.
 *
 * @returns Promesa resuelta cuando concluye el borrado.
 * @throws Propaga errores IPC desde Rust.
 */
export function emptyTrash(): Promise<void> {
  return invoke("empty_trash");
}

/* ───── Export / Import ───── */

/**
 * Serializa la biblioteca completa en una cadena JSON.
 *
 * @returns Contenido JSON exportado por el backend.
 * @throws Propaga errores IPC o de serialización desde Rust.
 */
export function exportLibrary(): Promise<string> {
  return invoke("export_library");
}

/**
 * Importa una biblioteca desde una cadena JSON en modo fusión o reemplazo.
 *
 * @param json Contenido JSON a importar.
 * @param mode `"merge"` para combinar con los datos existentes o `"replace"` para sustituirlos.
 * @returns Resumen con el conteo de elementos insertados y omitidos.
 * @throws Propaga errores de formato o de base de datos desde Rust.
 */
export function importLibrary(json: string, mode: "merge" | "replace"): Promise<ImportSummary> {
  return invoke("import_library", { json, mode });
}

/**
 * Exporta la biblioteca abriendo un diálogo nativo de guardado; tanto el
 * diálogo de archivo como la escritura ocurren en Rust.
 *
 * @returns Ruta escrita o `null` si el usuario canceló el diálogo.
 * @throws Propaga errores de E/S o serialización desde Rust.
 */
export function exportLibraryToFile(): Promise<string | null> {
  return invoke("export_library_to_file");
}

/**
 * Abre un diálogo nativo de selección de archivo e importa la biblioteca elegida.
 *
 * @param mode `"merge"` para combinar o `"replace"` para reemplazar los datos actuales.
 * @returns Resumen de importación o `null` si el usuario canceló el diálogo.
 * @throws Propaga errores de lectura, formato o base de datos desde Rust.
 */
export function importLibraryFromFile(
  mode: "merge" | "replace",
): Promise<ImportSummary | null> {
  return invoke("import_library_from_file", { mode });
}

/* ───── Annotations ───── */

/**
 * Lista los marcadores asociados a un documento.
 *
 * @param docId Identificador del documento.
 * @returns Arreglo de marcadores `Bookmark`.
 * @throws Propaga errores IPC desde Rust.
 */
export function listBookmarks(docId: string): Promise<Bookmark[]> {
  return invoke("list_bookmarks", { docId });
}

/**
 * Crea un marcador nuevo en una página concreta de un documento.
 *
 * @param docId Identificador del documento.
 * @param page Número de página (base 1).
 * @param name Etiqueta visible del marcador.
 * @returns Marcador `Bookmark` creado por el backend.
 * @throws Propaga errores IPC desde Rust.
 */
export function addBookmark(docId: string, page: number, name: string): Promise<Bookmark> {
  return invoke("add_bookmark", { docId, page, name });
}

/**
 * Elimina un marcador por su identificador.
 *
 * @param id Identificador del marcador.
 * @returns Promesa resuelta al completarse el borrado.
 * @throws Propaga errores IPC desde Rust.
 */
export function deleteBookmark(id: string): Promise<void> {
  return invoke("delete_bookmark", { id });
}

/**
 * Lista los comentarios asociados a un documento.
 *
 * @param docId Identificador del documento.
 * @returns Arreglo de comentarios `Comment`.
 * @throws Propaga errores IPC desde Rust.
 */
export function listComments(docId: string): Promise<Comment[]> {
  return invoke("list_comments", { docId });
}

/**
 * Añade un comentario general (`page: null`) o vinculado a una página.
 *
 * @param docId Identificador del documento.
 * @param page Número de página opcional (`null` para nota general del documento).
 * @param text Contenido textual del comentario.
 * @returns Comentario `Comment` persistido por el backend.
 * @throws Propaga errores IPC desde Rust.
 */
export function addComment(docId: string, page: number | null, text: string): Promise<Comment> {
  return invoke("add_comment", { docId, page, text });
}

/**
 * Elimina un comentario por su identificador.
 *
 * @param id Identificador del comentario.
 * @returns Promesa resuelta al completarse el borrado.
 * @throws Propaga errores IPC desde Rust.
 */
export function deleteComment(id: string): Promise<void> {
  return invoke("delete_comment", { id });
}

/* ───── Categories ───── */

/**
 * Lista todas las categorías definidas por el usuario.
 *
 * @returns Arreglo de categorías `Category`.
 * @throws Propaga errores IPC desde Rust.
 */
export function listCategories(): Promise<Category[]> {
  return invoke("list_categories");
}

/**
 * Crea o actualiza una categoría existente.
 *
 * @param c Categoría a insertar o actualizar.
 * @returns Promesa resuelta al guardarse el registro.
 * @throws Propaga errores IPC desde Rust.
 */
export function upsertCategory(c: Category): Promise<void> {
  return invoke("upsert_category", { category: c });
}

/**
 * Elimina una categoría por su identificador.
 *
 * @param id Identificador de la categoría.
 * @returns Promesa resuelta al completarse el borrado.
 * @throws Propaga errores IPC desde Rust.
 */
export function deleteCategory(id: string): Promise<void> {
  return invoke("delete_category", { id });
}

/* ───── Diagnóstico (solo desarrollo) ───── */

/** Métricas de consumo de memoria del proceso de la aplicación. */
export interface ProcessMemory {
  /** RSS del proceso de la app. */
  rssMb: number;
  /** RSS del proceso y sus descendientes (incluye el proceso del webview). */
  treeRssMb: number;
  /** Memoria virtual reservada en MB. */
  virtualMb: number;
}

/**
 * Consulta la memoria actual del proceso (y su árbol de subprocesos).
 * Solo disponible en builds de desarrollo: el comando de Rust está detrás de
 * `debug_assertions`.
 *
 * @returns Métricas `ProcessMemory` en megabytes.
 * @throws Falla si se invoca en un build release donde el comando no está registrado.
 */
export function getProcessRss(): Promise<ProcessMemory> {
  return invoke("get_process_rss");
}

/* ───── Dialogs ───── */

/**
 * Abre el selector nativo de archivos PDF (selección múltiple).
 *
 * @returns Lista de rutas seleccionadas o `null` si el usuario canceló.
 * @throws Propaga errores IPC del plugin de diálogos en Rust.
 */
export function openPdfDialog(): Promise<string[] | null> {
  return invoke("open_pdf_dialog");
}

/**
 * Abre el selector nativo de carpetas del sistema operativo.
 *
 * @returns Ruta de la carpeta elegida o `null` si el usuario canceló.
 * @throws Propaga errores IPC del plugin de diálogos en Rust.
 */
export function openFolderDialog(): Promise<string | null> {
  return invoke("open_folder_dialog");
}
