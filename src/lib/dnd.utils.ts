/**
 * Utilidades puras para calcular posiciones, índices de inserción y relaciones
 * de ancestría en las operaciones drag-and-drop de la biblioteca.
 */
import type { FolderRecord } from "$lib/types";

/** Tipo de entidad que participa en drag-and-drop. */
export type DragKind = "doc" | "folder";

/** Posición de inserción relativa al destino sobre el que se suelta. */
export type DropPosition = "before" | "after" | "inside";

/** Proyección mínima de la biblioteca requerida por los cálculos de drag-and-drop. */
export interface DndLibrary {
  folders: FolderRecord[];
  rootDocIds: string[];
  folderDocs: Record<string, string[]>;
}

/**
 * Obtiene el índice actual de un documento o carpeta dentro de su lista hermana.
 *
 * @param lib Instantánea mínima de la biblioteca.
 * @param folderId Carpeta contenedora o `null` para el nivel raíz.
 * @param kind Tipo de elemento buscado.
 * @param id Identificador del elemento.
 * @returns Índice basado en cero o `-1` si no se encuentra en esa carpeta.
 *
 * Casos contemplados:
 * - Las carpetas se ordenan por `position` antes de buscar su índice porque `lib.folders` es una lista plana.
 * - Si una carpeta no tiene entrada en `lib.folderDocs`, se trata como lista vacía.
 */
export function positionWithin(
  lib: DndLibrary,
  folderId: string | null,
  kind: DragKind,
  id: string,
): number {
  if (kind === "folder") {
    const siblings = lib.folders
      .filter((folder) => folder.parentId === folderId)
      .sort((a, b) => a.position - b.position);
    return siblings.findIndex((folder) => folder.id === id);
  }
  const docs = folderId ? (lib.folderDocs[folderId] ?? []) : lib.rootDocIds;
  return docs.indexOf(id);
}

/**
 * Cuenta cuántos hermanos del mismo tipo existen en una carpeta dada.
 *
 * @param lib Instantánea mínima de la biblioteca.
 * @param folderId Carpeta contenedora o `null` para la raíz.
 * @param kind Tipo de elementos a contar.
 * @returns Total de elementos hermanos de tipo `kind`.
 */
function siblingCount(
  lib: DndLibrary,
  folderId: string | null,
  kind: DragKind,
): number {
  if (kind === "folder") {
    return lib.folders.filter((f) => f.parentId === folderId).length;
  }
  return (folderId ? (lib.folderDocs[folderId] ?? []) : lib.rootDocIds).length;
}

/**
 * Determina el índice de inserción final para el elemento movido dentro de
 * `destFolderId`.
 *
 * @param lib Instantánea mínima de la biblioteca.
 * @param movedKind Tipo del elemento que se está moviendo.
 * @param targetId Identificador del elemento destino.
 * @param targetKind Tipo del elemento destino.
 * @param position Posición relativa respecto al destino.
 * @param destFolderId Carpeta contenedora final o `null` para la raíz.
 * @returns Índice no negativo donde insertar el elemento movido.
 *
 * Casos contemplados:
 * - Si `position === "inside"`, siempre inserta al inicio (`0`).
 * - Si `targetKind !== movedKind`, inserta al final de la lista propia del elemento movido.
 * - Si no encuentra `targetId` entre los hermanos, devuelve `0` como respaldo seguro.
 * - Para `"after"` suma 1 al índice del destino; para `"before"` conserva el mismo índice.
 */
export function computeTargetIndex(
  lib: DndLibrary,
  movedKind: DragKind,
  targetId: string,
  targetKind: DragKind,
  position: DropPosition,
  destFolderId: string | null,
): number {
  if (position === "inside") return 0;
  // El destino y el elemento movido pueden ser de tipos distintos. En ese
  // caso no hay correspondencia 1:1 entre los índices de las dos listas:
  // colocamos el elemento al final de su propia lista.
  if (targetKind !== movedKind) {
    return siblingCount(lib, destFolderId, movedKind);
  }
  const index = positionWithin(lib, destFolderId, targetKind, targetId);
  if (index === -1) return 0;
  return position === "after" ? index + 1 : index;
}

/**
 * Verifica si una carpeta es descendiente directa o indirecta de otra,
 * protegiendo el recorrido contra posibles ciclos en `parentId`.
 *
 * @param folders Lista plana de carpetas de la biblioteca.
 * @param candidateId ID de la carpeta que podría estar anidada dentro de `ancestorId`.
 * @param ancestorId ID de la posible carpeta ancestro.
 * @returns `true` si `ancestorId` aparece en la cadena de padres de `candidateId`.
 *
 * Casos contemplados:
 * - Usa un conjunto `visited` para evitar bucles infinitos ante datos corruptos con ciclos.
 * - Si algún nodo intermedio no existe en `folders`, detiene el recorrido y devuelve `false`.
 */
export function isDescendant(
  folders: FolderRecord[],
  candidateId: string,
  ancestorId: string,
): boolean {
  let current: string | null = candidateId;
  const visited = new Set<string>();
  while (current && !visited.has(current)) {
    visited.add(current);
    const folder = folders.find((item) => item.id === current);
    if (!folder) return false;
    if (folder.parentId === ancestorId) return true;
    current = folder.parentId;
  }
  return false;
}
