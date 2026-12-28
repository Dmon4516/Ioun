/**
 * Estado reactivo y coordinación de operaciones drag-and-drop en la biblioteca.
 * Mantiene el elemento arrastrado, valida destinos prohibidos (como soltar un
 * documento dentro de otro o crear ciclos de carpetas) y delega la persistencia
 * a los comandos IPC de Tauri.
 */
import {library,
    findFolder,
  } from "$lib/stores/library.svelte";
import { settings } from "$lib/stores/settings.svelte";
import { moveDoc, moveFolder } from "$lib/tauri/commands";
import {
  computeTargetIndex as computeTargetIndexPure,
  isDescendant as isDescendantPure,
  type DragKind,
  type DropPosition,
} from "./dnd.utils";

/** Estado reactivo del arrastre en curso y del destino bajo el cursor. */
export interface DragState {
  active: boolean;
  kind: DragKind | null;
  id: string | null;
  targetId: string | null;
  targetKind: DragKind | null;
  targetPosition: DropPosition | null;
}

export type { DragKind, DropPosition } from "./dnd.utils";

/** Instancia global reactiva de drag-and-drop compartida entre filas y contenedores del sidebar. */
export const dnd = $state<DragState>({
  active: false,
  kind: null,
  id: null,
  targetId: null,
  targetKind: null,
  targetPosition: null,
});

// Temporizador de gracia para evitar parpadeos del indicador de destino al cruzar huecos.
let dragLeaveTimer = 0;

/**
 * Inicia una sesión de arrastre limpiando cualquier destino previo.
 *
 * @param kind Tipo de elemento arrastrado (`"doc"` o `"folder"`).
 * @param id Identificador del elemento arrastrado.
 */
export function startDrag(kind: DragKind, id: string): void {
  dnd.active = true;
  dnd.kind = kind;
  dnd.id = id;
  dnd.targetId = null;
  dnd.targetKind = null;
  dnd.targetPosition = null;
}

/**
 * Finaliza la sesión de arrastre, limpia el destino y cancela el temporizador
 * pendiente de `clearDropTarget`.
 */
export function endDrag(): void {
  dnd.active = false;
  dnd.kind = null;
  dnd.id = null;
  dnd.targetId = null;
  dnd.targetKind = null;
  dnd.targetPosition = null;
  clearTimeout(dragLeaveTimer);
}

/**
 * Registra el destino actual del arrastre si la combinación origen/destino es válida.
 *
 * @param targetId Identificador del elemento bajo el cursor.
 * @param targetKind Tipo del elemento bajo el cursor (`"doc"` o `"folder"`).
 * @param position Posición relativa propuesta (`"before"`, `"after"` o `"inside"`).
 *
 * Casos contemplados:
 * - Si no hay arrastre activo o falta `dnd.id`, retorna sin cambios.
 * - Soltar un elemento sobre sí mismo limpia el destino.
 * - Nunca permite `position === "inside"` sobre un documento.
 * - Impide mover una carpeta dentro de sí misma o de cualquiera de sus descendientes.
 * - Si el destino es válido, cancela cualquier limpieza diferida en curso.
 */
export function setDropTarget(
  targetId: string,
  targetKind: DragKind,
  position: DropPosition,
): void {
  if (!dnd.active || !dnd.id) return;
  if (dnd.id === targetId && dnd.kind === targetKind) {
    clearDropTarget();
    return;
  }

  // Nunca permitir "inside" sobre un documento.
  if (position === "inside" && targetKind === "doc") {
    clearDropTarget();
    return;
  }

  // Una carpeta no puede anidarse dentro de sí misma ni de un descendiente suyo.
  if (dnd.kind === "folder" && targetKind === "folder" && position === "inside") {
    if (dnd.id === targetId || isDescendant(targetId, dnd.id)) {
      clearDropTarget();
      return;
    }
  }

  // Cancelar el clear pendiente: el cursor sigue sobre un destino válido.
  clearTimeout(dragLeaveTimer);

  dnd.targetId = targetId;
  dnd.targetKind = targetKind;
  dnd.targetPosition = position;
}

/**
 * Programa la limpieza del destino actual tras un breve retardo (30 ms).
 * El retardo evita parpadeos cuando el cursor atraviesa pequeños huecos entre filas.
 *
 * Casos contemplados:
 * - Si se invoca repetidamente, reinicia el temporizador anterior.
 */
export function clearDropTarget(): void {
  // Delay para evitar parpadeos cuando el cursor pasa por un hueco.
  clearTimeout(dragLeaveTimer);
  dragLeaveTimer = window.setTimeout(() => {
    dnd.targetId = null;
    dnd.targetKind = null;
    dnd.targetPosition = null;
  }, 30);
}

/**
 * Comprueba si `candidateId` es descendiente de `ancestorId` usando el store actual.
 *
 * @param candidateId Identificador de la carpeta candidata.
 * @param ancestorId Identificador de la posible carpeta ancestro.
 * @returns `true` si existe una cadena `parentId` que conecta ambas carpetas.
 */
function isDescendant(candidateId: string, ancestorId: string): boolean {
  return isDescendantPure(library.folders, candidateId, ancestorId);
}

/**
 * Calcula el índice destino dentro de la lista correspondiente al elemento arrastrado.
 *
 * @param targetId Identificador del elemento destino.
 * @param targetKind Tipo del elemento destino.
 * @param position Posición relativa respecto al destino.
 * @param destFolderId Carpeta contenedora destino (`null` para la raíz).
 * @returns Índice entero de inserción en la lista de destino.
 */
function computeTargetIndex(
  targetId: string,
  targetKind: DragKind,
  position: DropPosition,
  destFolderId: string | null,
): number {
  return computeTargetIndexPure(
    library,
    dnd.kind as DragKind,
    targetId,
    targetKind,
    position,
    destFolderId,
  );
}

/**
 * Resuelve la carpeta contenedora en la que se insertará el elemento soltado.
 *
 * @param targetId Identificador del elemento destino.
 * @param targetKind Tipo del elemento destino.
 * @param position Posición relativa respecto al destino.
 * @returns ID de la carpeta destino o `null` si el destino es la raíz de la biblioteca.
 *
 * Casos contemplados:
 * - Si `position === "inside"`, la carpeta destino es el propio `targetId`.
 * - Si el destino es una carpeta (`before`/`after`), devuelve su `parentId` o `null`.
 * - Si el destino es un documento, busca qué entrada de `library.folderDocs` lo contiene; si no aparece, asume raíz (`null`).
 */
async function targetFolderOf(
  targetId: string,
  targetKind: DragKind,
  position: DropPosition,
): Promise<string | null> {
  if (position === "inside") return targetId;
  if (targetKind === "folder") {
    const f = findFolder(targetId);
    return f?.parentId ?? null;
  }
  // targetKind === "doc": buscamos su carpeta contenedora.
  for (const [fid, docs] of Object.entries(library.folderDocs)) {
    if (docs.includes(targetId)) return fid;
  }
  return null;
}

/**
 * Ejecuta en el backend el movimiento correspondiente al arrastre activo y
 * siempre cierra la sesión de drag-and-drop en el bloque `finally`.
 *
 * @returns `true` si el comando IPC se completó con éxito; `false` si no había arrastre válido o falló el movimiento.
 *
 * Casos contemplados:
 * - Si no hay arrastre activo o faltan `id`/`kind`, devuelve `false` sin llamar al backend.
 * - Si no hay destino específico (drop sobre área vacía), mueve el elemento al final de la raíz.
 * - Para carpetas, respeta `settings.allowReparentSyncedRoot`.
 * - Captura y registra errores IPC devolviendo `false`, garantizando `endDrag()` para no dejar la UI bloqueada.
 */
export async function performDrop(): Promise<boolean> {
  if (!dnd.active || !dnd.id || !dnd.kind) return false;
  // Sin destino concreto: interpretar como soltar al final de la raíz.
  if (!dnd.targetId || !dnd.targetKind || !dnd.targetPosition) {
    try {
      if (dnd.kind === "doc") {
        await moveDoc(dnd.id, null, library.rootDocIds.length);
      } else {
        const rootFolders = library.folders.filter((folder) => folder.parentId === null).length;
        await moveFolder(dnd.id, null, rootFolders, settings.allowReparentSyncedRoot);
      }
      return true;
    } catch (err) {
      console.error("[dnd] root end drop error", err);
      return false;
    } finally {
      endDrag();
    }
  }

  try {
    // Resolver carpeta e índice antes de invocar el comando de movimiento correspondiente.
    const destFolder = await targetFolderOf(dnd.targetId, dnd.targetKind, dnd.targetPosition);
    const index = computeTargetIndex(dnd.targetId, dnd.targetKind, dnd.targetPosition, destFolder);
    if (dnd.kind === "doc") {
      await moveDoc(dnd.id, destFolder, index);
    } else {
      await moveFolder(dnd.id, destFolder, index, settings.allowReparentSyncedRoot);
    }
    return true;
  } catch (err) {
    console.error("[dnd] move error", err);
    return false;
  } finally {
    endDrag();
  }
}
