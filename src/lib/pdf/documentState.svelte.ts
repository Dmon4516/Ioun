/**
 * Registro reactivo y mecanismo de espera para los documentos que ya pintaron
 * al menos una página en el visor.
 *
 * Se mantiene como módulo hoja sin dependencias de otros stores para romper
 * posibles ciclos de importación entre `loader.ts`, `tabs.svelte.ts` y
 * `viewer.svelte.ts`.
 */
import { SvelteSet } from "svelte/reactivity";

/**
 * Documentos que ya han pintado alguna página.
 *
 * Vive en un módulo hoja a propósito: así `loader.ts` puede marcar y desmarcar
 * documentos al abrirlos, cerrarlos o expulsarlos del LRU sin crear un ciclo de
 * imports con los stores (`stores/viewer.svelte.ts` importa `tabs`, que importa
 * `loader`).
 */
export const loadedDocuments = new SvelteSet<string>();

/**
 * Marca un documento como cargado y despierta a todas las esperas pendientes
 * registradas mediante `whenDocumentLoaded`.
 *
 * @param docId Identificador único del documento.
 */
export function markDocumentLoaded(docId: string): void {
  loadedDocuments.add(docId);
  settleWaiters(docId);
}

/**
 * Desmarca un documento al cerrarlo, hibernarlo o expulsarlo del LRU.
 *
 * Si se quedara marcado, una restauración de pestaña se daría por lista antes
 * de que el PDF vuelva a cargarse.
 *
 * @param docId Identificador único del documento.
 */
export function unmarkDocumentLoaded(docId: string): void {
  loadedDocuments.delete(docId);
}

/**
 * Consulta reactiva de si un documento ya pintó alguna página.
 *
 * @param docId Identificador único del documento.
 * @returns `true` si el documento está registrado en `loadedDocuments`.
 */
export function isDocumentLoaded(docId: string): boolean {
  return loadedDocuments.has(docId);
}

/** Entrada interna que representa una promesa pendiente con su temporizador límite. */
interface Waiter {
  /** Resuelve la promesa asociada a `whenDocumentLoaded`. */
  resolve: () => void;
  /** Temporizador que evita esperas indefinidas si el documento no llega a cargar. */
  timer: ReturnType<typeof setTimeout>;
}

/**
 * Esperas de "documento cargado". Permiten que quien hiberna y restaura una
 * pestaña espere al evento real en lugar de sondear `isDocumentLoaded` cada
 * pocos milisegundos.
 */
const waiters = new Map<string, Set<Waiter>>();

/**
 * Resuelve y cancela los temporizadores de todas las esperas pendientes para
 * un documento dado.
 *
 * @param docId Identificador único del documento.
 *
 * Casos límite:
 * - Si no hay esperas para `docId`, retorna sin hacer nada.
 * - Elimina el conjunto del mapa antes de iterar para evitar reentrancia sobre
 *   la misma colección.
 */
function settleWaiters(docId: string): void {
  const pending = waiters.get(docId);
  if (!pending) return;
  waiters.delete(docId);
  for (const waiter of pending) {
    clearTimeout(waiter.timer);
    waiter.resolve();
  }
}

/**
 * Se resuelve cuando el documento pinta su primera página, o cuando vence
 * `timeoutMs` (nunca se queda colgada). El temporizador retira la espera, así que
 * un documento que no llega a cargarse no deja residuos.
 *
 * @param docId Identificador único del documento a esperar.
 * @param timeoutMs Tiempo máximo de espera en milisegundos antes de resolver igualmente.
 * @returns Promesa que se resuelve al cargarse el documento o al expirar el plazo.
 *
 * Casos contemplados:
 * - Si el documento ya estaba en `loadedDocuments`, devuelve una promesa ya resuelta sin crear temporizador.
 * - Múltiples invocadores concurrentes para el mismo `docId` comparten un `Set<Waiter>` y se resuelven juntos.
 * - Al vencer el tiempo límite, cada `Waiter` se autoelimina del conjunto pendiente.
 */
export function whenDocumentLoaded(docId: string, timeoutMs: number): Promise<void> {
  if (loadedDocuments.has(docId)) return Promise.resolve();
  return new Promise<void>((resolve) => {
    const waiter: Waiter = {
      resolve,
      timer: setTimeout(() => {
        waiters.get(docId)?.delete(waiter);
        resolve();
      }, timeoutMs),
    };
    const pending = waiters.get(docId);
    if (pending) pending.add(waiter);
    else waiters.set(docId, new Set([waiter]));
  });
}
