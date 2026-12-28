/**
 * Cálculos geométricos puros para dimensionar celdas y hojas dentro de la
 * rejilla de miniaturas del panel lateral, preservando la proporción de cada
 * página sin deformaciones ni desbordes.
 */
import { DEFAULT_ASPECT_RATIO } from "$lib/constants";

/** Proporción (ancho/alto) de reserva mientras no se conoce la real: la misma que
 *  usa el visor, para que la miniatura y la página no tengan formas distintas
 *  antes de medirse. */
export const FALLBACK_PAGE_ASPECT = DEFAULT_ASPECT_RATIO;

/**
 * Valida una relación de aspecto y sustituye valores no finitos o no positivos
 * por `FALLBACK_PAGE_ASPECT`.
 *
 * @param aspect Relación ancho/alto candidata.
 * @returns Relación válida estrictamente positiva.
 */
function validAspect(aspect: number): number {
  return Number.isFinite(aspect) && aspect > 0 ? aspect : FALLBACK_PAGE_ASPECT;
}

/**
 * Proporción ancho/alto de una página a partir de su viewport en pdf.js.
 *
 * @param width Ancho de la página en unidades de viewport.
 * @param height Alto de la página en unidades de viewport.
 * @returns Cociente `width / height` o `FALLBACK_PAGE_ASPECT` si alguna dimensión no es válida o `<= 0`.
 *
 * Casos contemplados:
 * - Protege frente a `NaN`, `0` o valores negativos mediante `!(width > 0)` / `!(height > 0)`.
 */
export function pageAspect(width: number, height: number): number {
  if (!(width > 0) || !(height > 0)) return FALLBACK_PAGE_ASPECT;
  return width / height;
}

/**
 * Alto de fila para que la hoja más alta de la rejilla entre completa.
 *
 * @param cellWidth Ancho disponible de la celda en píxeles.
 * @param aspect Relación ancho/alto de referencia (la más alta/estrecha).
 * @returns Altura redondeada en píxeles (mínimo `1`).
 */
export function thumbRowHeight(cellWidth: number, aspect: number): number {
  return Math.max(1, Math.round(cellWidth / validAspect(aspect)));
}

/**
 * Tamaño de la hoja dentro de la celda de una miniatura: se ajusta al hueco
 * disponible conservando su proporción, sin deformarla ni desbordar la fila.
 *
 * @param boxWidth Ancho interior máximo de la caja en píxeles.
 * @param boxHeight Alto interior máximo de la caja en píxeles.
 * @param aspect Relación ancho/alto de la página.
 * @returns Dimensiones enteras `{ width, height }` ajustadas dentro del rectángulo disponible.
 *
 * Casos contemplados:
 * - Si `boxWidth` o `boxHeight` no son mayores que cero (incluye `NaN`), devuelve `{ width: 0, height: 0 }`.
 * - Limita primero el ancho por `Math.min(boxWidth, boxHeight * ratio)` y garantiza un mínimo de `1×1` px en cajas positivas.
 */
export function thumbSheetSize(
  boxWidth: number,
  boxHeight: number,
  aspect: number,
): { width: number; height: number } {
  if (!(boxWidth > 0) || !(boxHeight > 0)) return { width: 0, height: 0 };
  const ratio = validAspect(aspect);
  const width = Math.max(1, Math.floor(Math.min(boxWidth, boxHeight * ratio)));
  return { width, height: Math.max(1, Math.floor(width / ratio)) };
}
