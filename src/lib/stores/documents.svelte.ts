/**
 * Store reactivo de documentos, marcadores, comentarios y categorías.
 *
 * Centraliza la caché en memoria indexada por `docId` mediante `SvelteMap`
 * y serializa las escrituras concurrentes de vista (`DocumentView`) y de
 * asignación de categorías para evitar condiciones de carrera con el backend
 * Tauri, aplicando actualizaciones optimistas con reversión ante error.
 */
import type { DocumentRecord, DocumentView, Bookmark, Comment, Category } from "$lib/types";
import { SvelteMap } from "svelte/reactivity";
import { setDocView, setDocumentCategory } from "$lib/tauri/commands";

/**
 * Estado reactivo compartido de los registros documentales y sus metadatos asociados.
 *
 * `items`, `bookmarks` y `comments` se almacenan en `SvelteMap` para que la
 * reactividad se dispare por clave (por identidad de valor) y no invalide todo
 * el árbol al actualizar un único documento.
 */
export const documents = $state<{
  items: SvelteMap<string, DocumentRecord>;
  bookmarks: SvelteMap<string, Bookmark[]>;
  comments: SvelteMap<string, Comment[]>;
  categories: Category[];
}>({
  items: new SvelteMap(),
  bookmarks: new SvelteMap(),
  comments: new SvelteMap(),
  categories: [],
});

/** Cola de promesas de persistencia de `DocumentView` por documento para serializar escrituras. */
const documentViewWrites = new Map<string, Promise<void>>();
/** Cola de promesas de persistencia de categorías por documento para evitar carreras. */
const categoryWrites = new Map<string, Promise<void>>();

/**
 * Aplica de forma optimista una actualización a la vista de un documento y
 * encola su persistencia secuencial en el backend.
 *
 * Casos contemplados:
 * - Si el documento no existe al iniciar o al ejecutarse la escritura en cola, lanza error.
 * - Serializa múltiples escrituras sobre el mismo `docId` encadenando promesas
 *   previas (absorbiendo errores anteriores para no bloquear la cola).
 * - Si `setDocView` falla, revierte `view` a `previousView` únicamente si no hubo
 *   otra actualización posterior que ya haya reemplazado `nextView`.
 * - Limpia la entrada en `documentViewWrites` en `finally` solo si la promesa
 *   sigue siendo la última registrada para ese documento.
 *
 * @param docId Identificador del documento cuya vista se modifica.
 * @param update Función pura que transforma la vista actual en la nueva vista.
 * @returns Promesa resuelta cuando la escritura finaliza en el backend.
 * @throws Error si el documento no existe o si falla la llamada IPC `setDocView`.
 */
async function persistDocumentView(
  docId: string,
  update: (current: DocumentView) => DocumentView,
): Promise<void> {
  const doc = documents.items.get(docId);
  if (!doc) throw new Error(`No existe el documento ${docId}`);

  // Actualización optimista inmediata en memoria antes de esperar la escritura IPC.
  const previousView = doc.view;
  const nextView = update(previousView);
  documents.items.set(docId, {
    ...doc,
    view: nextView,
  });

  // Encadena la nueva escritura detrás de la anterior para preservar el orden cronológico.
  const previous = documentViewWrites.get(docId) ?? Promise.resolve();
  const write = previous.catch(() => undefined).then(async () => {
    // Revalida existencia por si el documento se eliminó mientras esperaba en la cola.
    if (!documents.items.has(docId)) throw new Error(`No existe el documento ${docId}`);
    await setDocView(docId, nextView);
  });
  documentViewWrites.set(docId, write);

  try {
    await write;
  } catch (error) {
    // Revierte solo si ninguna escritura posterior sobrescribió la vista optimista.
    const current = documents.items.get(docId);
    if (current?.view === nextView) {
      documents.items.set(docId, {
        ...current,
        view: previousView,
      });
    }
    throw error;
  } finally {
    // Evita borrar la referencia si ya se encoló otra escritura más reciente.
    if (documentViewWrites.get(docId) === write) documentViewWrites.delete(docId);
  }
}

/**
 * Recupera un registro documental por su identificador.
 *
 * Casos contemplados:
 * - Devuelve `undefined` si el documento no está presente en el store.
 *
 * @param id Identificador único del documento.
 * @returns El registro del documento o `undefined` si no existe.
 */
export function getDocument(id: string): DocumentRecord | undefined {
  return documents.items.get(id);
}

/**
 * Inserta o reemplaza un documento en el mapa reactivo usando su `id` como clave.
 *
 * @param doc Registro completo del documento a almacenar.
 */
export function upsertDocument(doc: DocumentRecord): void {
  documents.items.set(doc.id, doc);
}

/**
 * Reconcilia el mapa de documentos en memoria con un listado fresco del backend.
 *
 * Casos contemplados:
 * - Si `list` está vacía y `allowEmpty` es `false`, ignora la reconciliación para
 *   proteger la caché frente a respuestas vacías transitorias o fallidas.
 * - Elimina del store cualquier documento ausente en la nueva lista.
 * - Conserva el campo `view` local si hay una escritura de vista en vuelo para
 *   ese `docId`, evitando que un snapshot antiguo pise el cambio optimista.
 *
 * @param list Lista autoritativa de documentos devuelta por el backend.
 * @param allowEmpty Indica si una lista vacía debe vaciar realmente el store.
 */
export function reconcileDocuments(list: DocumentRecord[], allowEmpty = false): void {
  if (list.length === 0 && !allowEmpty) return;
  const present = new Set(list.map((doc) => doc.id));
  // Se itera sobre una copia de claves porque se muta el mapa durante el recorrido.
  for (const id of [...documents.items.keys()]) {
    if (!present.has(id)) documents.items.delete(id);
  }
  for (const doc of list) {
    const current = documents.items.get(doc.id);
    // Si hay una escritura de vista pendiente, preserva el `view` optimista en memoria.
    documents.items.set(
      doc.id,
      current && documentViewWrites.has(doc.id)
        ? { ...doc, view: current.view }
        : doc,
    );
  }
}

/**
 * Fusiona un parche parcial sobre la configuración de vista de un documento y lo persiste.
 *
 * @param docId Identificador del documento.
 * @param patch Subconjunto de campos de `DocumentView` a sobrescribir.
 * @returns Promesa que se resuelve al persistirse el cambio.
 * @throws Error si el documento no existe o falla la persistencia IPC.
 */
export function updateDocView(docId: string, patch: DocumentView): Promise<void> {
  return persistDocumentView(docId, (current) => ({ ...current, ...patch }));
}

/**
 * Restablece la vista de un documento a un objeto vacío y persiste el cambio.
 *
 * @param docId Identificador del documento.
 * @returns Promesa que se resuelve al persistirse el borrado de la vista.
 * @throws Error si el documento no existe o falla la persistencia IPC.
 */
export function clearDocView(docId: string): Promise<void> {
  return persistDocumentView(docId, () => ({}));
}

/**
 * Elimina un documento del store junto con sus marcadores y comentarios en caché.
 *
 * Casos contemplados:
 * - Es idempotente: si el identificador no existe en alguno de los mapas, no lanza error.
 *
 * @param id Identificador del documento a eliminar.
 */
export function removeDocument(id: string): void {
  documents.items.delete(id);
  documents.bookmarks.delete(id);
  documents.comments.delete(id);
}

/**
 * Reemplaza la lista de marcadores en caché asociada a un documento.
 *
 * @param docId Identificador del documento.
 * @param list Nueva lista de marcadores del documento.
 */
export function setBookmarks(docId: string, list: Bookmark[]): void {
  documents.bookmarks.set(docId, list);
}

/**
 * Reemplaza la lista de comentarios en caché asociada a un documento.
 *
 * @param docId Identificador del documento.
 * @param list Nueva lista de comentarios del documento.
 */
export function setComments(docId: string, list: Comment[]): void {
  documents.comments.set(docId, list);
}

/**
 * Sustituye el catálogo global de categorías disponibles en el store.
 *
 * @param list Lista actualizada de categorías.
 */
export function setCategories(list: Category[]): void {
  documents.categories = list;
}

/**
 * Alterna la asignación de una categoría en un documento con actualización optimista
 * y serialización por documento.
 *
 * Casos contemplados:
 * - Encola las operaciones por `docId` absorbiendo errores previos para que un
 *   fallo puntual no bloquee alternancias posteriores.
 * - Si el documento no existe al ejecutarse el turno en cola, lanza error.
 * - Si `setDocumentCategory` falla en el backend, revierte `categoryIds` a
 *   `previousIds` siempre que el documento siga en el mapa.
 * - Limpia la entrada en `categoryWrites` solo si esta escritura sigue siendo la última.
 *
 * @param docId Identificador del documento.
 * @param categoryId Identificador de la categoría a añadir o quitar.
 * @returns Promesa resuelta cuando la operación termina en el backend.
 * @throws Error si el documento no existe o falla la llamada IPC `setDocumentCategory`.
 */
export async function toggleDocCategory(docId: string, categoryId: string): Promise<void> {
  // Serializa alternancias sobre el mismo documento para evitar lecturas de `categoryIds` obsoletas.
  const previous = categoryWrites.get(docId) ?? Promise.resolve();
  const write = previous.catch(() => undefined).then(async () => {
    const doc = documents.items.get(docId);
    if (!doc) throw new Error(`No existe el documento ${docId}`);
    const previousIds = [...doc.categoryIds];
    const assigned = !previousIds.includes(categoryId);
    const nextIds = assigned
      ? [...previousIds, categoryId]
      : previousIds.filter((id) => id !== categoryId);
    // Aplica el cambio de forma optimista antes del IPC.
    documents.items.set(docId, { ...doc, categoryIds: nextIds });
    try {
      await setDocumentCategory(docId, categoryId, assigned);
    } catch (error) {
      // Revierte al estado previo si el backend rechazó la actualización.
      const current = documents.items.get(docId);
      if (current) documents.items.set(docId, { ...current, categoryIds: previousIds });
      throw error;
    }
  });
  categoryWrites.set(docId, write);
  try {
    await write;
  } finally {
    if (categoryWrites.get(docId) === write) categoryWrites.delete(docId);
  }
}
