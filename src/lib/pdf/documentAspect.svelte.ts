/**
 * Almacén reactivo de la relación de aspecto (ancho / alto) de la página 1 de
 * cada documento PDF abierto.
 *
 * Permite compartir una única medición inicial realizada en `loader.ts` entre
 * el visor principal y el panel de miniaturas, evitando aperturas redundantes y
 * saltos de layout al conocerse el tamaño real del documento.
 */
import { SvelteMap } from "svelte/reactivity";
import { DEFAULT_ASPECT_RATIO } from "$lib/constants";

/**
 * Proporción (ancho/alto) de la página 1 de cada documento abierto. La mide
 * `loader.ts` nada más abrir el PDF, y la comparten el visor (para colocar las
 * páginas) y las miniaturas: así ninguna de las dos tiene que abrir una página
 * por su cuenta, ni la primera colocación da un salto al llegar la medida real.
 */
export const documentAspect = new SvelteMap<string, number>();

/**
 * Indica si ya se registró una proporción medida para el documento indicado.
 *
 * @param docId Identificador único del documento.
 * @returns `true` si existe una entrada en `documentAspect`.
 */
export function hasDocumentAspect(docId: string): boolean {
  return documentAspect.has(docId);
}

/**
 * Registra la relación de aspecto (ancho / alto) de un documento.
 *
 * @param docId Identificador único del documento.
 * @param width Ancho de referencia de la página en unidades PDF/CSS.
 * @param height Alto de referencia de la página en unidades PDF/CSS.
 *
 * Casos límite:
 * - Si `width` o `height` no son positivos o son `NaN`, ignora la actualización
 *   (la comparación `!(x > 0)` descarta `0`, negativos y `NaN` en un solo paso).
 */
export function setDocumentAspect(docId: string, width: number, height: number): void {
  if (!(width > 0) || !(height > 0)) return;
  documentAspect.set(docId, width / height);
}

/**
 * Obtiene la relación de aspecto almacenada para un documento o el valor por
 * defecto (`DEFAULT_ASPECT_RATIO`) si aún no se conoce.
 *
 * @param docId Identificador del documento, o `null`/`undefined`.
 * @returns Proporción positiva `ancho / alto`.
 *
 * Casos límite:
 * - `docId` nulo, indefinido o vacío devuelve `DEFAULT_ASPECT_RATIO`.
 * - Valores ausentes o no positivos en el mapa caen a `DEFAULT_ASPECT_RATIO`.
 */
export function getDocumentAspect(docId: string | null | undefined): number {
  const value = docId ? documentAspect.get(docId) : undefined;
  return value !== undefined && value > 0 ? value : DEFAULT_ASPECT_RATIO;
}
