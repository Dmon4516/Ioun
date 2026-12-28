/**
 * Reglas de resolución de vista por documento: combina las preferencias
 * específicas (`doc.view`) con los ajustes globales (`settings`) y calcula la
 * página inicial de cada pliego o fila.
 */
import type { DocumentRecord } from "$lib/types";
import { settings } from "$lib/stores/settings.svelte";

/**
 * Obtiene el número efectivo de páginas por fila para un documento.
 *
 * @param doc Documento activo, o `null`/`undefined` si no hay ninguno.
 * @returns Override `doc.view.pagesPerRow` o, en su defecto, `settings.pagesPerRow`.
 */
export function effectivePagesPerRow(
  doc: DocumentRecord | null | undefined,
): 1 | 2 | 3 | 4 {
  return doc?.view?.pagesPerRow ?? settings.pagesPerRow;
}

/**
 * Determina si el documento debe renderizarse en modo de desplazamiento continuo.
 *
 * @param doc Documento activo, o `null`/`undefined` si no hay ninguno.
 * @returns Override `doc.view.continuousScroll` o, en su defecto, `settings.continuousScroll`.
 */
export function effectiveContinuousScroll(
  doc: DocumentRecord | null | undefined,
): boolean {
  return doc?.view?.continuousScroll ?? settings.continuousScroll;
}

/**
 * Indica si un documento define al menos un override propio de visualización.
 *
 * @param doc Documento a inspeccionar, o `null`/`undefined`.
 * @returns `true` cuando `pagesPerRow` o `continuousScroll` están explícitamente definidos.
 */
export function docHasViewOverrides(doc: DocumentRecord | null | undefined): boolean {
  return doc?.view?.pagesPerRow !== undefined ||
    doc?.view?.continuousScroll !== undefined;
}

/**
 * Calcula la primera página del pliego/fila que contiene a `activePage`,
 * asegurando que el último pliego no se salga del total de páginas.
 *
 * @param activePage Página actualmente activa (base 1).
 * @param totalPages Total de páginas del documento.
 * @param pagesPerRow Número de páginas visibles por fila (`1` a `4`).
 * @returns Número de página inicial (base 1) alineado al inicio de fila.
 *
 * Casos contemplados:
 * - Redondea y fuerza `page >= 1` ante valores fraccionarios o inferiores a 1.
 * - Si `totalPages < pagesPerRow`, `maxStart` se acota a `1` para devolver siempre la primera página.
 */
export function spreadStartPage(
  activePage: number,
  totalPages: number,
  pagesPerRow: 1 | 2 | 3 | 4,
): number {
  const page = Math.max(1, Math.round(activePage));
  // Alinea la página al múltiplo inicial de su fila (1, 1+N, 1+2N, ...).
  const rowStart = Math.floor((page - 1) / pagesPerRow) * pagesPerRow + 1;
  const maxStart = Math.max(1, totalPages - pagesPerRow + 1);
  return Math.min(rowStart, maxStart);
}
