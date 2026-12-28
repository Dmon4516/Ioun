/**
 * Store reactivo de geometría, paginación y comandos del visor PDF.
 *
 * Rastrea dimensiones del viewport, páginas cargadas/visibles/en renderizado,
 * control de presupuesto de renders concurrentes y órdenes puntuales de zoom o
 * reencuadre. No importa `tabs.svelte.ts` para evitar ciclos de dependencias.
 */
import type { FitMode } from "$lib/types";
import { DEFAULT_ASPECT_RATIO, PAGE_GAP, VIEWER_PADDING_TOP } from "$lib/constants";
import { SvelteSet } from "svelte/reactivity";

/** Geometría calculada de página y rejilla para el visor. */
export interface PageDims {
  pageWidth: number;
  pageHeight: number;
  pagesPerRow: number;
  gap: number;
}

/** `top` deja la página al principio del área; `center` la centra (recentrado). */
export type ScrollAlign = "top" | "center";

/** Solicitud de desplazamiento programático consumida por `Viewer.svelte`. */
export interface ScrollTarget {
  page: number;
  smooth: boolean;
  align: ScrollAlign;
}

interface ViewerState {
  contentWidth: number;
  contentHeight: number;
  dims: PageDims;
  /** Claves `"docId:page"` para separar páginas de distintos documentos. */
  loadedPages: SvelteSet<string>;
  visiblePages: SvelteSet<string>;
  inFlightRenders: SvelteSet<string>;
  scrollTarget: ScrollTarget | null;
  viewportPaddingTop: number;
  scrollAtTop: boolean;
  scrollAtBottom: boolean;
  zooming: boolean;
  renderBudgetFull: boolean;
}

/** Estado reactivo compartido entre el visor PDF, los slots de página y el estimador de RAM. */
export const viewer = $state<ViewerState>({
  contentWidth: 800,
  contentHeight: 800,
  dims: { pageWidth: 760, pageHeight: 1000, pagesPerRow: 1, gap: PAGE_GAP },
  loadedPages: new SvelteSet<string>(),
  visiblePages: new SvelteSet<string>(),
  inFlightRenders: new SvelteSet<string>(),
  scrollTarget: null,
  viewportPaddingTop: VIEWER_PADDING_TOP,
  scrollAtTop: true,
  scrollAtBottom: false,
  zooming: false,
  renderBudgetFull: false,
});

/**
 * Órdenes efímeras con `token` monotónico para que el visor reaccione incluso si
 * se repite el mismo comando o nivel de zoom consecutivamente.
 */
export const viewerCommands = $state<{
  zoomToCenter: { zoom: number; token: number } | null;
  fitPreserveCenter: { token: number } | null;
}>({
  zoomToCenter: null,
  fitPreserveCenter: null,
});

/** Contador incremental que distingue ejecuciones repetidas de un comando. */
let nextCommandToken = 0;

/**
 * Solicita aplicar un nivel de zoom manteniendo centrado el punto actual de lectura.
 *
 * @param zoom Nivel de zoom objetivo en porcentaje.
 */
export function commandZoomToCenter(zoom: number): void {
  viewerCommands.zoomToCenter = { zoom, token: ++nextCommandToken };
}

/**
 * Solicita reajustar el encaje de página preservando el centro visible actual.
 */
export function commandFitPreserveCenter(): void {
  viewerCommands.fitPreserveCenter = { token: ++nextCommandToken };
}

/**
 * Calcula las dimensiones de página dadas las condiciones actuales.
 * Es pura: no lee ni escribe el store.
 *
 * Casos contemplados:
 * - Si `pageAspectRatio` no es finito o es `<= 0`, usa `DEFAULT_ASPECT_RATIO`.
 * - Protege anchos/altos resultantes con un mínimo de `1` píxel para evitar divisiones
 *   o lienzos degenerados cuando el viewport está colapsado.
 * - Soporta los tres modos de ajuste: `"page"` (cabe completa), `"fill"` (rellena
 *   la mayor dimensión) y `"spread"` / resto (ajusta al ancho de la fila).
 *
 * @param zoom Zoom actual en porcentaje.
 * @param pagesPerRow Número de páginas mostradas por fila.
 * @param fitMode Modo de encaje (`"spread"`, `"page"` o `"fill"`).
 * @param contentWidth Ancho disponible del contenedor en píxeles.
 * @param contentHeight Alto disponible del contenedor en píxeles.
 * @param pageAspectRatio Relación ancho/alto de la página.
 * @returns Dimensiones enteras redondeadas de página, columnas y separación.
 */
export function computeDims(
  zoom: number,
  pagesPerRow: number,
  fitMode: FitMode,
  contentWidth: number,
  contentHeight: number,
  pageAspectRatio = DEFAULT_ASPECT_RATIO,
): PageDims {
  const gap = PAGE_GAP;
  // Evita divisiones por cero o proporciones inválidas procedentes de metadatos corruptos.
  const aspectRatio = Number.isFinite(pageAspectRatio) && pageAspectRatio > 0
    ? pageAspectRatio
    : DEFAULT_ASPECT_RATIO;
  const widthForRow = Math.max(1, contentWidth - (pagesPerRow - 1) * gap) /
    pagesPerRow;
  const heightForPage = Math.max(1, contentHeight) * aspectRatio;
  let baseWidth: number;

  switch (fitMode) {
    case "page":
      baseWidth = Math.min(widthForRow, heightForPage);
      break;
    case "fill":
      baseWidth = Math.max(widthForRow, heightForPage);
      break;
    default:
      baseWidth = widthForRow;
  }

  const pageWidth = Math.max(1, Math.round(baseWidth * (zoom / 100)));
  const pageHeight = Math.max(1, Math.round(pageWidth / aspectRatio));
  return { pageWidth, pageHeight, pagesPerRow, gap };
}

/**
 * Construye la clave compartida `"docId:page"` usada por los conjuntos del visor.
 *
 * @param docId Identificador del documento.
 * @param page Número de página (base 1).
 * @returns Clave compuesta única por documento y página.
 */
export function pageKey(docId: string, page: number): string {
  return `${docId}:${page}`;
}

/**
 * Marca una página como cargada en memoria para el seguimiento de RAM.
 *
 * @param docId Identificador del documento.
 * @param page Número de página.
 */
export function registerLoaded(docId: string, page: number): void {
  viewer.loadedPages.add(pageKey(docId, page));
}

/**
 * Retira una página del conjunto de páginas cargadas en memoria.
 *
 * @param docId Identificador del documento.
 * @param page Número de página.
 */
export function unregisterLoaded(docId: string, page: number): void {
  viewer.loadedPages.delete(pageKey(docId, page));
}

/**
 * Registra el inicio del renderizado de una página y actualiza la bandera de presupuesto.
 *
 * @param docId Identificador del documento.
 * @param page Número de página.
 * @param maxInFlight Límite máximo de renders simultáneos permitidos.
 */
export function beginRender(docId: string, page: number, maxInFlight: number): void {
  viewer.inFlightRenders.add(pageKey(docId, page));
  syncRenderBudget(maxInFlight);
}

/**
 * Registra el fin del renderizado de una página y recalcula la bandera de presupuesto.
 *
 * @param docId Identificador del documento.
 * @param page Número de página.
 * @param maxInFlight Límite máximo de renders simultáneos permitidos.
 */
export function endRender(docId: string, page: number, maxInFlight: number): void {
  viewer.inFlightRenders.delete(pageKey(docId, page));
  syncRenderBudget(maxInFlight);
}

/**
 * Refresca el aviso de "presupuesto de renders lleno". Es un booleano y no
 * `inFlightRenders.size` a propósito: los slots lo observan para reintentar lo
 * que se saltaron por presupuesto, y leer el tamaño haría que cada
 * `beginRender`/`endRender` de cualquier slot invalidara el efecto de todos los
 * demás. Al ser un booleano, solo avisa al llenarse y al liberarse.
 *
 * @param maxInFlight Límite máximo de renders simultáneos (`<= 0` o no finito desactiva el tope).
 */
function syncRenderBudget(maxInFlight: number): void {
  viewer.renderBudgetFull =
    Number.isFinite(maxInFlight) && maxInFlight > 0 && viewer.inFlightRenders.size >= maxInFlight;
}

/**
 * Determina si se debe diferir el renderizado de una página por presupuesto agotado.
 *
 * Casos contemplados:
 * - Si `max` no es finito o es `<= 0`, no aplica límite y devuelve `false`.
 * - Las páginas actualmente visibles nunca se bloquean para priorizar el viewport activo.
 *
 * @param docId Identificador del documento.
 * @param max Número máximo de renders concurrentes permitidos.
 * @param page Número de página candidata.
 * @returns `true` si el presupuesto está lleno y la página no es visible actualmente.
 */
export function isRenderBudgetExhausted(docId: string, max: number, page: number): boolean {
  if (!Number.isFinite(max) || max <= 0) return false;
  return viewer.inFlightRenders.size >= max &&
    !viewer.visiblePages.has(pageKey(docId, page));
}

/**
 * Reemplaza el conjunto de páginas visibles para un documento concreto sin afectar
 * las claves registradas de otros documentos.
 *
 * @param docId Identificador del documento.
 * @param pages Conjunto de números de página actualmente visibles.
 */
export function setVisiblePages(docId: string, pages: Set<number>): void {
  const prefix = `${docId}:`;
  for (const key of [...viewer.visiblePages]) {
    if (key.startsWith(prefix)) viewer.visiblePages.delete(key);
  }
  for (const page of pages) viewer.visiblePages.add(pageKey(docId, page));
}

/**
 * Limpia todas las páginas registradas (cargadas, visibles y en vuelo) de un
 * documento que ya no está montado.
 *
 * @param docId Identificador del documento a purgar de los conjuntos del visor.
 */
export function clearViewerPages(docId: string): void {
  const prefix = `${docId}:`;
  for (const set of [viewer.loadedPages, viewer.visiblePages, viewer.inFlightRenders]) {
    for (const key of [...set]) {
      if (key.startsWith(prefix)) set.delete(key);
    }
  }
}

/**
 * Desplaza el visor una fracción de su alto (una pantalla por defecto), que es
 * el paso que usan las flechas del teclado y los botones arriba/abajo.
 *
 * Casos contemplados:
 * - Si el contenedor `#viewerArea` no está montado en el DOM, no hace nada.
 * - Garantiza un desplazamiento mínimo `minStep` cuando el contenedor es muy bajo.
 *
 * @param direction Sentido del desplazamiento (`1` abajo, `-1` arriba).
 * @param fraction Fracción del alto visible a desplazar (por defecto `0.85`).
 * @param minStep Paso mínimo en píxeles (por defecto `80`).
 */
export function scrollViewerBy(
  direction: 1 | -1,
  fraction = 0.85,
  minStep = 80,
): void {
  const area = document.getElementById("viewerArea");
  if (!area) return;
  const step = Math.max(minStep, area.clientHeight * fraction);
  area.scrollBy({ top: direction * step, behavior: "smooth" });
}
