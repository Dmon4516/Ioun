/**
 * Cálculo de virtualización (ventana de filas y espaciadores superior/inferior)
 * para listas y rejillas de páginas o miniaturas en vista continua.
 */

/** Margen de filas que se montan además de las visibles, a cada lado. */
export const PAGE_WINDOW_MARGIN_ROWS = 3;

/** Rango inclusivo de filas (base 0) y páginas (base 1) que deben mantenerse montadas. */
export interface PageWindow {
  /** Primera página montada (base 1). */
  firstPage: number;
  /** Última página montada (base 1). */
  lastPage: number;
  /** Primera fila montada (base 0). */
  firstRow: number;
  /** Última fila montada (base 0). */
  lastRow: number;
}

/**
 * Calcula el rango de páginas a montar en la vista continua: la ventana
 * visible más un margen de filas por arriba y por abajo. Sin ventana, un
 * documento de 900 páginas monta 900 componentes simultáneamente.
 *
 * @param firstVisiblePage Primera página actualmente visible (base 1).
 * @param lastVisiblePage Última página actualmente visible (base 1).
 * @param pagesPerRow Número de páginas por fila.
 * @param totalPages Total de páginas del documento.
 * @param marginRows Filas adicionales de overscan a cada lado de la zona visible.
 * @returns Objeto `PageWindow` con límites inclusivos de filas y páginas.
 *
 * Casos contemplados:
 * - Normaliza `pagesPerRow` y `totalPages` a enteros `>= 1`.
 * - Acota `firstVisiblePage` a `[1, total]` (fallback `1` si es `0`/`NaN`) y `lastVisiblePage` a `[first, total]`.
 * - Nunca devuelve filas fuera de `[0, totalRows - 1]` ni páginas mayores que `total`.
 */
export function pageWindow(
  firstVisiblePage: number,
  lastVisiblePage: number,
  pagesPerRow: number,
  totalPages: number,
  marginRows: number,
): PageWindow {
  const perRow = Math.max(1, Math.floor(pagesPerRow));
  const total = Math.max(1, Math.floor(totalPages));
  const totalRows = Math.ceil(total / perRow);
  const first = Math.min(Math.max(1, Math.floor(firstVisiblePage) || 1), total);
  const last = Math.min(Math.max(first, Math.floor(lastVisiblePage) || first), total);
  const firstRow = Math.max(0, Math.floor((first - 1) / perRow) - marginRows);
  const lastRow = Math.min(totalRows - 1, Math.floor((last - 1) / perRow) + marginRows);
  return {
    firstRow,
    lastRow,
    firstPage: firstRow * perRow + 1,
    lastPage: Math.min(total, (lastRow + 1) * perRow),
  };
}

/**
 * Calcula la altura de los huecos superior e inferior que sustituyen a las
 * filas no montadas, para que la barra de scroll y la posición no cambien al
 * mover la ventana.
 *
 * @param firstRow Primera fila montada (base 0).
 * @param lastRow Última fila montada (base 0).
 * @param totalPages Total de páginas del documento.
 * @param pagesPerRow Número de páginas por fila.
 * @param pageHeight Altura de una fila de página o miniatura en píxeles.
 * @param gap Separación vertical entre filas en píxeles.
 * @returns Alturas en píxeles `{ top, bottom }` acotadas a valores `>= 0`.
 *
 * Casos contemplados:
 * - Normaliza `pagesPerRow` y `totalPages` a enteros `>= 1`.
 * - Descuenta un `gap` en cada espaciador porque el contenedor flex/grid añade un `gap` propio entre el espaciador y la fila adyacente montada.
 * - Cuando no hay filas ocultas arriba o abajo, acota el resultado a `0`.
 */
export function pageWindowSpacers(
  firstRow: number,
  lastRow: number,
  totalPages: number,
  pagesPerRow: number,
  pageHeight: number,
  gap: number,
): { top: number; bottom: number } {
  const perRow = Math.max(1, Math.floor(pagesPerRow));
  const totalRows = Math.ceil(Math.max(1, Math.floor(totalPages)) / perRow);
  const pitch = pageHeight + gap;
  // El hueco sustituye filas enteras dentro de una rejilla con `gap`: entre el
  // hueco y la primera miniatura montada la rejilla añade un `gap` más, así que
  // la altura del hueco debe descontar ese hueco para que la fila `r` quede
  // exactamente en `r * pitch` (sin esto, todo el contenido se desplazaba un
  // `gap` hacia abajo en cuanto el hueco superior existía).
  return {
    top: Math.max(0, firstRow * pitch - gap),
    bottom: Math.max(0, (totalRows - 1 - lastRow) * pitch - gap),
  };
}
