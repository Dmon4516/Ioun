/**
 * Store reactivo del árbol de biblioteca (carpetas y asignación de documentos).
 *
 * Mantiene una representación incremental del árbol con carga perezosa al
 * expandir carpetas, índices derivados en memoria para consultas O(1) y
 * funciones de ordenación dependientes de `settings.librarySort`.
 */
import { SvelteSet } from "svelte/reactivity";
import type { DocumentRecord, FolderChildren, FolderRecord, LibrarySnapshot, LibrarySort } from "$lib/types";
import { listFolderChildren, listLibraryRoot } from "$lib/tauri/commands";
import { settings } from "./settings.svelte";
import { documents } from "./documents.svelte";

/** Estado reactivo con el snapshot vigente de carpetas y documentos de la biblioteca. */
export const library = $state<LibrarySnapshot>({
  folders: [],
  rootDocIds: [],
  folderDocs: {},
  folderChildCounts: {},
});

// Índice invertido `docId → folderId|null` para consultas O(1).
const docFolderIndex = $state<{ map: Map<string, string | null> }>({
  map: new Map(),
});

/**
 * Índices derivados de `library.folders`: `id → carpeta` y `parentId → hijos
 * ordenados`. Sin ellos, cada fila del árbol recorría la colección entera
 * (`folders.find`/`filter`) y pintar el árbol costaba O(n²). Son `$derived`, así
 * que se recalculan solos al cambiar la colección y solo si alguien los lee.
 */
const folderIndex = $derived.by(() => {
  const byId = new Map<string, FolderRecord>();
  const children = new Map<string | null, FolderRecord[]>();
  for (const folder of library.folders) {
    byId.set(folder.id, folder);
    const siblings = children.get(folder.parentId);
    if (siblings) siblings.push(folder);
    else children.set(folder.parentId, [folder]);
  }
  for (const siblings of children.values()) {
    siblings.sort((a, b) => a.position - b.position);
  }
  return { byId, children };
});

/** Carpetas cuyos hijos ya están en `library.folders`. */
const loadedFolders = new SvelteSet<string>();
/** Conjunto de carpetas con una petición `listFolderChildren` en curso (deduplicación). */
const loadingFolders = new Set<string>();

/**
 * Reemplaza completamente el estado de la biblioteca con un snapshot íntegro.
 *
 * Casos contemplados:
 * - Marca todas las carpetas presentes en `snap.folders` como cargadas.
 * - Reconstruye el índice invertido de documentos `docId → folderId | null`.
 *
 * @param snap Snapshot completo de la biblioteca proveniente del backend.
 */
export function applySnapshot(snap: LibrarySnapshot): void {
  library.folders = snap.folders;
  library.rootDocIds = snap.rootDocIds;
  library.folderDocs = snap.folderDocs;
  library.folderChildCounts = snap.folderChildCounts;
  loadedFolders.clear();
  for (const folder of snap.folders) loadedFolders.add(folder.id);
  rebuildDocIndex(snap);
}

/**
 * Fusiona un snapshot de raíces conservando las ramas descendientes ya cargadas.
 *
 * El árbol se carga al expandir, así que hay que conservar las ramas que ya
 * estaban cargadas (si no, cada `library-changed` colapsaría lo que el usuario
 * tenía abierto).
 *
 * Casos contemplados:
 * - Poda de `kept` cualquier rama huérfana cuyo ancestro raíz ya no exista.
 * - Elimina de `loadedFolders` los identificadores ausentes tras la fusión.
 * - Reconstruye el índice invertido de documentos con los datos del snapshot.
 *
 * @param snap Snapshot parcial centrado en las carpetas raíz y sus contadores.
 */
export function mergeRootSnapshot(snap: LibrarySnapshot): void {
  const roots = new Set(snap.folders.map((folder) => folder.id));
  const kept = keepLoadedBranches(snap.folders, library.folders.filter((f) => !roots.has(f.id)));
  library.folders = [...snap.folders, ...kept];
  library.rootDocIds = snap.rootDocIds;
  library.folderDocs = snap.folderDocs;
  library.folderChildCounts = snap.folderChildCounts;

  // Limpia de `loadedFolders` las carpetas que desaparecieron tras podar huérfanas.
  const present = new Set(library.folders.map((folder) => folder.id));
  for (const id of [...loadedFolders]) {
    if (!present.has(id)) loadedFolders.delete(id);
  }
  rebuildDocIndex(snap);
}

/**
 * Recorre iterativamente desde las carpetas raíz y conserva solo las carpetas
 * candidatas que siguen siendo descendientes alcanzables.
 *
 * Casos contemplados:
 * - Ignora candidatos sin `parentId` (se asumen raíces gestionadas por `roots`).
 * - Evita recursión profunda usando una pila explícita (`pending`).
 *
 * @param roots Carpetas raíz vigentes.
 * @param candidates Subcarpetas previamente cargadas en memoria.
 * @returns Subconjunto de `candidates` que cuelga de alguna raíz vigente.
 */
function keepLoadedBranches(roots: FolderRecord[], candidates: FolderRecord[]): FolderRecord[] {
  const byParent = new Map<string, FolderRecord[]>();
  for (const folder of candidates) {
    if (!folder.parentId) continue;
    const siblings = byParent.get(folder.parentId) ?? [];
    siblings.push(folder);
    byParent.set(folder.parentId, siblings);
  }

  // Recorrido en profundidad iterativo desde las raíces vigentes.
  const kept: FolderRecord[] = [];
  const pending = roots.map((folder) => folder.id);
  while (pending.length) {
    const parentId = pending.pop();
    for (const child of byParent.get(parentId ?? "") ?? []) {
      kept.push(child);
      pending.push(child.id);
    }
  }
  return kept;
}

/**
 * Reconstruye el mapa reactivo `docId → folderId | null` a partir de un snapshot.
 *
 * @param snap Snapshot con `rootDocIds` y `folderDocs`.
 */
function rebuildDocIndex(snap: LibrarySnapshot): void {
  const next = new Map<string, string | null>();
  for (const id of snap.rootDocIds) next.set(id, null);
  for (const [folderId, docs] of Object.entries(snap.folderDocs)) {
    for (const docId of docs) next.set(docId, folderId);
  }
  // Reemplaza la referencia de `map` para notificar reactivamente a los lectores.
  docFolderIndex.map = next;
}

/**
 * Sustituye los hijos directos conocidos de una carpeta y la marca como cargada.
 *
 * @param folderId Identificador de la carpeta padre.
 * @param children Conjunto de subcarpetas hijas devueltas por el backend.
 */
export function mergeFolderChildren(folderId: string, children: FolderChildren): void {
  library.folders = [
    ...library.folders.filter((folder) => folder.parentId !== folderId),
    ...children.folders,
  ];
  loadedFolders.add(folderId);
}

/**
 * Solicita los hijos directos frescos de una carpeta al expandirla.
 *
 * Casos contemplados:
 * - Si ya existe una carga en curso para el mismo `folderId`, retorna sin duplicar la petición.
 * - Si el IPC falla, registra el error y libera igualmente el candado en `finally`.
 *
 * @param folderId Identificador de la carpeta cuyos hijos se desean cargar.
 * @returns Promesa resuelta al completar o abortar la carga.
 */
export async function loadFolderChildren(folderId: string): Promise<void> {
  if (loadingFolders.has(folderId)) return;
  loadingFolders.add(folderId);
  try {
    mergeFolderChildren(folderId, await listFolderChildren(folderId));
  } catch (error) {
    console.error(`[sidebar] No se pudieron cargar los hijos de ${folderId}`, error);
  } finally {
    loadingFolders.delete(folderId);
  }
}

/**
 * Recarga de los caminos calientes (arranque, cambios de biblioteca): trae las
 * raíces y refresca en paralelo solo las carpetas que están expandidas, que son
 * las que se ven. Lo demás se pide al expandirlo.
 *
 * Casos contemplados:
 * - Si `listLibraryRoot()` falla, registra el error y conserva el estado previo.
 * - Si falla la recarga de una carpeta expandida concreta, conserva sus hijos
 *   previos en memoria sin interrumpir el resto del refresco.
 * - Deduplica carpetas por `id` al combinar raíces, ramas preservadas e hijos frescos.
 * - Preserva el estado de `loadedFolders` previo para las carpetas que sobreviven
 *   y añade las que se acaban de refrescar con éxito.
 *
 * @returns Promesa resuelta cuando concluye la recarga.
 */
export async function reloadLibrary(): Promise<void> {
  let rootSnap: LibrarySnapshot;
  try {
    rootSnap = await listLibraryRoot();
  } catch (error) {
    console.error("[library] No se pudo recargar la biblioteca", error);
    return;
  }
  const previouslyLoaded = new Set(loadedFolders);
  // Une las raíces expandidas del snapshot con las expandidas ya presentes en memoria.
  const expanded = [
    ...new Set([
      ...rootSnap.folders.filter((folder) => folder.expanded).map((folder) => folder.id),
      ...library.folders.filter((folder) => folder.expanded).map((folder) => folder.id),
    ]),
  ];
  const childrenResults = await Promise.all(
    expanded.map((id) =>
      listFolderChildren(id)
        .then((children) => ({ id, children, ok: true as const }))
        .catch((error) => {
          console.error(`[library] No se pudieron recargar los hijos de ${id}`, error);
          return { id, children: { folders: [] as FolderRecord[] }, ok: false as const };
        }),
    ),
  );

  const roots = new Set(rootSnap.folders.map((folder) => folder.id));
  const preserved = keepLoadedBranches(
    rootSnap.folders,
    library.folders.filter((folder) => !roots.has(folder.id)),
  );
  // Ante fallo parcial de una carpeta expandida, mantiene sus hijos anteriores en lugar de vaciarlos.
  const refreshedChildren = childrenResults.flatMap(({ id, children, ok }) =>
    ok ? children.folders : library.folders.filter((folder) => folder.parentId === id),
  );
  // El orden de inserción garantiza que `refreshedChildren` sobrescriba copias previas.
  const byId = new Map<string, FolderRecord>();
  for (const folder of [...rootSnap.folders, ...preserved, ...refreshedChildren]) {
    byId.set(folder.id, folder);
  }
  library.folders = [...byId.values()];
  library.rootDocIds = rootSnap.rootDocIds;
  library.folderDocs = rootSnap.folderDocs;
  library.folderChildCounts = rootSnap.folderChildCounts;
  loadedFolders.clear();
  for (const folder of library.folders) {
    if (previouslyLoaded.has(folder.id)) loadedFolders.add(folder.id);
  }
  for (const { id, ok } of childrenResults) if (ok) loadedFolders.add(id);
  rebuildDocIndex(rootSnap);
}

/**
 * Devuelve los identificadores de carpetas y documentos hijos de un contenedor,
 * ordenados según `settings.librarySort`.
 *
 * Casos contemplados:
 * - Si `folderId` es `null`, devuelve la raíz y siempre la considera cargada.
 * - Si la carpeta aún no tiene hijos en `folderDocs`, devuelve lista vacía.
 *
 * @param folderId Identificador de la carpeta padre, o `null` para la raíz.
 * @returns Objeto con IDs ordenados de `folders`, IDs de `docs` y bandera `loaded`.
 */
export function childrenOf(folderId: string | null): {
  folders: string[];
  docs: string[];
  loaded: boolean;
} {
  const folders = sortFolders(folderIndex.children.get(folderId) ?? []).map((f) => f.id);
  const docs = sortDocuments(folderId
    ? (library.folderDocs[folderId] ?? [])
    : library.rootDocIds);
  return { folders, docs, loaded: folderId === null || loadedFolders.has(folderId) };
}

/**
 * Ordena una copia de un arreglo de carpetas según el criterio global `settings.librarySort`.
 *
 * Casos contemplados:
 * - En modo `"manual"` respeta el orden recibido (ya ordenado por `position`).
 *
 * @param items Carpetas a ordenar sin mutar la entrada.
 * @returns Nuevo arreglo de carpetas ordenado.
 */
function sortFolders(items: FolderRecord[]): FolderRecord[] {
  const sorted = [...items];
  if (settings.librarySort === "manual") return sorted;
  return sorted.sort((a, b) => compareRecords(a, b, settings.librarySort));
}

/**
 * Ordena una copia de identificadores de documento según `settings.librarySort`.
 *
 * Casos contemplados:
 * - En modo `"manual"` conserva el orden original.
 * - Si algún documento no existe aún en `documents.items`, cae a comparación por ID.
 *
 * @param ids Identificadores de documento a ordenar.
 * @returns Nuevo arreglo de IDs ordenados.
 */
function sortDocuments(ids: string[]): string[] {
  const sorted = [...ids];
  if (settings.librarySort === "manual") return sorted;
  return sorted.sort((a, b) => {
    const left = documents.items.get(a);
    const right = documents.items.get(b);
    if (!left || !right) return a.localeCompare(b);
    return compareRecords(left, right, settings.librarySort);
  });
}

/**
 * Compara dos registros de carpeta o documento de acuerdo con el modo de ordenación.
 *
 * Casos contemplados:
 * - `"newest"` / `"oldest"`: compara `createdAt` (descendente o ascendente).
 * - `"type"`: solo aplica extensión a pares de documentos; desempata por título.
 * - Resto (`"name"` o `"type"` sobre carpetas): orden natural (`numeric: true`,
 *   insensible a mayúsculas/tildes base) por `title` o `name`.
 *
 * @param left Primer registro a comparar.
 * @param right Segundo registro a comparar.
 * @param mode Modo de ordenación configurado en la biblioteca.
 * @returns Valor negativo, cero o positivo compatible con `Array.prototype.sort`.
 */
function compareRecords(
  left: Pick<FolderRecord, "name" | "createdAt"> | Pick<DocumentRecord, "title" | "createdAt" | "path">,
  right: Pick<FolderRecord, "name" | "createdAt"> | Pick<DocumentRecord, "title" | "createdAt" | "path">,
  mode: LibrarySort,
): number {
  if (mode === "newest" || mode === "oldest") {
    const result = left.createdAt - right.createdAt;
    return mode === "newest" ? -result : result;
  }
  if ("title" in left && "title" in right && mode === "type") {
    const leftType = left.path.split(".").pop()?.toLocaleLowerCase() ?? "";
    const rightType = right.path.split(".").pop()?.toLocaleLowerCase() ?? "";
    const result = leftType.localeCompare(rightType, undefined, { numeric: true });
    if (result !== 0) return result;
    return left.title.localeCompare(right.title, undefined, { numeric: true, sensitivity: "base" });
  }
  const leftName = "title" in left ? left.title : left.name;
  const rightName = "title" in right ? right.title : right.name;
  return leftName.localeCompare(rightName, undefined, { numeric: true, sensitivity: "base" });
}

/**
 * Indica si los hijos directos de una carpeta ya fueron cargados en memoria.
 *
 * @param folderId Identificador de la carpeta.
 * @returns `true` si la carpeta consta en `loadedFolders`.
 */
export function hasLoadedChildren(folderId: string): boolean {
  return loadedFolders.has(folderId);
}

/**
 * Calcula el número total de elementos directos de una carpeta (documentos más
 * subcarpetas), incluso si sus subcarpetas todavía no están cargadas.
 *
 * @param folderId Identificador de la carpeta.
 * @returns Suma de documentos y subcarpetas reportadas por el backend.
 */
export function folderChildCount(folderId: string): number {
  return (library.folderDocs[folderId]?.length ?? 0) + (library.folderChildCounts[folderId] ?? 0);
}

/**
 * Busca una carpeta por su identificador en el índice derivado en O(1).
 *
 * @param id Identificador de la carpeta.
 * @returns El registro encontrado o `null` si no existe.
 */
export function findFolder(id: string) {
  return folderIndex.byId.get(id) ?? null;
}

/**
 * Obtiene la carpeta que contiene un documento mediante el índice invertido.
 *
 * @param docId Identificador del documento.
 * @returns ID de la carpeta contenedora, o `null` si está en la raíz o no existe.
 */
export function folderContaining(docId: string): string | null {
  return docFolderIndex.map.get(docId) ?? null;
}

/**
 * Comprueba si un documento pertenece actualmente a la biblioteca (raíz o carpeta).
 *
 * @param docId Identificador del documento.
 * @returns `true` si existe entrada para el documento en el índice invertido.
 */
export function isDocInLibrary(docId: string): boolean {
  return docFolderIndex.map.has(docId);
}
