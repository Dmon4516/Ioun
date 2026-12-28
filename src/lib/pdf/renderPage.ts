/**
 * Caché LRU de proxies de página (`PDFPageProxy`) y renderizado cancelable de
 * páginas PDF sobre `<canvas>`.
 *
 * Responsabilidades:
 * - Mantener hasta `MAX_PAGES_PER_DOC` páginas cacheadas por documento usando
 *   un `WeakMap` ligado al ciclo de vida de cada `PDFDocumentProxy`.
 * - Respetar las páginas protegidas (`protectedPages.ts`) al expulsar del LRU
 *   y al limpiar explícitamente una página.
 * - Acotar el DPR efectivo para no superar los límites de tamaño/área de canvas
 *   en navegadores/webviews.
 * - Permitir cancelación limpia antes y durante `page.render()`.
 */
import type { PDFDocumentProxy, PDFPageProxy } from "pdfjs-dist";
import { isPageProtected, unprotectPage } from "./protectedPages";

/** Dimensiones lógicas (CSS) y físicas (píxeles de canvas) de una página renderizada. */
export interface RenderedInfo {
  /** Ancho lógico en píxeles CSS al factor de escala solicitado. */
  cssWidth: number;
  /** Alto lógico en píxeles CSS al factor de escala solicitado. */
  cssHeight: number;
  /** Ancho real del buffer del `<canvas>` en píxeles. */
  pageWidth: number;
  /** Alto real del buffer del `<canvas>` en píxeles. */
  pageHeight: number;
}

/** Límite blando de páginas cacheadas simultáneamente por documento en el LRU. */
const MAX_PAGES_PER_DOC = 80;

/**
 * Factor de resolución de los canvas, acotado a 2. Lo comparten el render de
 * `PageSlot` y la estimación de memoria: el lienzo guarda `ancho * dpr` por
 * `alto * dpr` píxeles, así que ignorarlo subestima la memoria por `dpr²`.
 *
 * @returns DPR efectivo en el rango `[1, 2]` (o el `devicePixelRatio` si es menor que 2).
 *
 * Casos límite:
 * - Si `window.devicePixelRatio` es `0` o `undefined`, usa `1` como respaldo.
 */
export function renderDpr(): number {
  return Math.min(window.devicePixelRatio || 1, 2);
}

/** Entrada del caché LRU de páginas de un documento. */
interface PageEntry {
  /** Promesa de `pdf.getPage(pageNumber)` compartida entre llamadores concurrentes. */
  promise: Promise<PDFPageProxy>;
  /** Marca lógica monotónica de último acceso (`pageAccessCounter`). */
  lastUsed: number;
}

/** Caché de páginas por documento; al destruirse/recolectarse el proxy se libera la referencia. */
const pageCache = new WeakMap<PDFDocumentProxy, Map<number, PageEntry>>();
/** Contador lógico incremental para ordenar expulsiones LRU de páginas. */
let pageAccessCounter = 0;

/**
 * Recupera una página PDF del caché LRU del documento o solicita su carga a
 * `pdf.getPage()`, ejecutando expulsión cuando se supera `MAX_PAGES_PER_DOC`.
 *
 * @param pdf Proxy del documento PDF abierto.
 * @param pageNumber Número de página (base 1).
 * @param docId Identificador del documento usado para consultar `isPageProtected`.
 * @returns Promesa que resuelve al `PDFPageProxy` solicitado.
 *
 * Casos contemplados:
 * - Llamadas concurrentes a la misma página comparten la misma promesa en caché.
 * - Si `pdf.getPage()` rechaza, elimina la entrada solo si sigue siendo la misma promesa.
 * - En la expulsión LRU omite páginas protegidas (visibles o en render). Si todas
 *   lo están, sale del bucle permitiendo crecer temporalmente por encima del límite.
 */
function getPage(
  pdf: PDFDocumentProxy,
  pageNumber: number,
  docId: string,
): Promise<PDFPageProxy> {
  let map = pageCache.get(pdf);
  if (!map) {
    map = new Map();
    pageCache.set(pdf, map);
  }

  const existing = map.get(pageNumber);
  if (existing) {
    existing.lastUsed = ++pageAccessCounter;
    return existing.promise;
  }

  const promise = pdf.getPage(pageNumber);
  map.set(pageNumber, { promise, lastUsed: ++pageAccessCounter });
  // Si la carga falla, retirar la entrada fallida para permitir reintentos posteriores.
  void promise.catch(() => {
    const entry = map?.get(pageNumber);
    if (entry?.promise === promise) map?.delete(pageNumber);
  });

  while (map.size > MAX_PAGES_PER_DOC) {
    let oldest: number | null = null;
    let oldestTime = Infinity;
    for (const [num, entry] of map) {
      // Las páginas visibles o en render no se expulsan. Si todas lo están, el
      // bucle sale sin candidato: el caché crece por encima del límite de forma
      // temporal, que es preferible a invalidar recursos en uso.
      if (isPageProtected(docId, num)) continue;
      if (entry.lastUsed < oldestTime) {
        oldestTime = entry.lastUsed;
        oldest = num;
      }
    }
    if (oldest === null) break;
    const victim = map.get(oldest);
    map.delete(oldest);
    void victim?.promise.then((page) => page.cleanup()).catch(() => undefined);
  }

  return promise;
}

/**
 * Alias público para obtener un `PDFPageProxy` a través del caché LRU compartido.
 *
 * @param pdf Proxy del documento PDF abierto.
 * @param pageNumber Número de página (base 1).
 * @param docId Identificador único del documento.
 * @returns Promesa que resuelve al `PDFPageProxy` solicitado.
 */
export function getPageCached(
  pdf: PDFDocumentProxy,
  pageNumber: number,
  docId: string,
): Promise<PDFPageProxy> {
  return getPage(pdf, pageNumber, docId);
}

/** Manejador devuelto por `renderPageToCanvas` para esperar o cancelar el render. */
export interface RenderHandle {
  /** Promesa que resuelve con las dimensiones renderizadas o rechaza si se cancela/falla. */
  promise: Promise<RenderedInfo>;
  /** Solicita la cancelación cooperativa del render y de la tarea de pdf.js en curso. */
  cancel: () => void;
}

/**
 * Renderiza una página PDF en un elemento `<canvas>` con control de límites de
 * tamaño/área y soporte de cancelación.
 *
 * @param pdf Proxy del documento PDF abierto.
 * @param pageNumber Número de página (base 1).
 * @param canvas Elemento `<canvas>` destino donde se pintará la página.
 * @param scale Escala CSS deseada.
 * @param dpr Factor de densidad de píxeles deseado antes de aplicar los límites de canvas.
 * @param docId Identificador único del documento para el caché LRU.
 * @returns Manejador con `promise` y `cancel()`.
 * @throws La promesa rechaza con `Error("Render cancelled")` si se canceló antes de iniciar
 *         o durante el render, o con `Error("[renderPage] no 2d context")` si no hay contexto 2D.
 *
 * Casos contemplados:
 * - Acota `effectiveDpr` al mínimo entre `dpr`, `8192 / max(ancho, alto)` y `sqrt(32_000_000 / area)`
 *   para no agotar memoria ni exceder límites de backing store del webview.
 * - Garantiza al menos `1x1` píxeles y rellena el fondo en blanco opaco (`alpha: false`).
 * - Solo redimensiona `canvas.width`/`canvas.height` si cambiaron para evitar limpiar/reasignar innecesariamente.
 * - Verifica `cancelled` tras `getPage()` y justo antes de `page.render()`.
 * - `cancel()` absorbe errores si la tarea de pdf.js ya estaba cancelada o finalizada.
 */
export function renderPageToCanvas(
  pdf: PDFDocumentProxy,
  pageNumber: number,
  canvas: HTMLCanvasElement,
  scale: number,
  dpr: number,
  docId: string,
): RenderHandle {
  let cancelled = false;
  let renderTask: { cancel: () => void; promise: Promise<unknown> } | null = null;

  const promise = (async () => {
    const page = await getPage(pdf, pageNumber, docId);
    if (cancelled) throw new Error("Render cancelled");

    const cssViewport = page.getViewport({ scale });
    // Límites conservadores para evitar canvas que fallen silenciosamente o consuman demasiada VRAM.
    const maxCanvasEdge = 8192;
    const maxCanvasPixels = 32_000_000;
    const maxDprByEdge = maxCanvasEdge / Math.max(cssViewport.width, cssViewport.height);
    const maxDprByArea = Math.sqrt(maxCanvasPixels / (cssViewport.width * cssViewport.height));
    // El DPR real del render es el menor entre el de pantalla y los límites del canvas.
    const effectiveDpr = Math.min(dpr, maxDprByEdge, maxDprByArea);
    const pxViewport = page.getViewport({ scale: scale * effectiveDpr });

    const pxWidth = Math.max(1, Math.ceil(pxViewport.width));
    const pxHeight = Math.max(1, Math.ceil(pxViewport.height));

    canvas.style.removeProperty("width");
    canvas.style.removeProperty("height");
    if (canvas.width !== pxWidth) canvas.width = pxWidth;
    if (canvas.height !== pxHeight) canvas.height = pxHeight;

    // Contexto opaco (`alpha: false`) porque las páginas PDF se pintan sobre fondo blanco sólido.
    const ctx = canvas.getContext("2d", { alpha: false });
    if (!ctx) throw new Error("[renderPage] no 2d context");

    ctx.fillStyle = "#ffffff";
    ctx.fillRect(0, 0, pxWidth, pxHeight);
    if (cancelled) throw new Error("Render cancelled");

    renderTask = page.render({ canvasContext: ctx, viewport: pxViewport });
    await renderTask.promise;

    return {
      cssWidth: cssViewport.width,
      cssHeight: cssViewport.height,
      pageWidth: pxWidth,
      pageHeight: pxHeight,
    };
  })();

  return {
    promise,
    cancel() {
      cancelled = true;
      try { renderTask?.cancel(); } catch { /* ya cancelado */ }
    },
  };
}

/**
 * Reduce un `<canvas>` a `1x1` y elimina sus estilos en línea para devolver
 * rápidamente su memoria de bitmap cuando un slot sale de la ventana activa.
 *
 * @param canvas Elemento `<canvas>` a liberar.
 */
export function releaseCanvas(canvas: HTMLCanvasElement): void {
  canvas.width = 1;
  canvas.height = 1;
  canvas.style.removeProperty("width");
  canvas.style.removeProperty("height");
}

/**
 * Elimina una página concreta del caché LRU, retira su protección e invoca
 * `page.cleanup()` en pdf.js.
 *
 * @param pdf Proxy del documento PDF abierto.
 * @param pageNumber Número de página (base 1).
 * @param docId Identificador único del documento.
 *
 * Casos límite:
 * - Si el documento o la página no están en caché, retorna de inmediato.
 * - Carrera de visibilidad: si la página vuelve a quedar protegida mientras se
 *   esperaba `entry.promise`, la reinyecta en el caché y omite `page.cleanup()`.
 * - Absorbe errores si la página ya se liberó o el documento se cerró.
 */
export async function cleanupPage(
  pdf: PDFDocumentProxy,
  pageNumber: number,
  docId: string,
): Promise<void> {
  const map = pageCache.get(pdf);
  if (!map) return;
  const entry = map.get(pageNumber);
  if (!entry) return;
  map.delete(pageNumber);
  unprotectPage(docId, pageNumber);
  try {
    const page = await entry.promise;
    if (isPageProtected(docId, pageNumber)) {
      // La página volvió a ser visible mientras esperaba getPage(); no se debe
      // limpiar un recurso que acaba de quedar protegido por otro slot.
      map.set(pageNumber, entry);
      return;
    }
    page.cleanup();
  } catch {
    // La página ya se había liberado o el documento se cerró.
  }
}

/**
 * Vacía el caché LRU de un documento y llama a `page.cleanup()` en todas las
 * páginas que estuvieran cargadas o en vuelo.
 *
 * @param pdf Proxy del documento PDF a limpiar antes de `pdf.destroy()`.
 *
 * Casos contemplados:
 * - Si no hay entradas cacheadas para `pdf`, retorna sin trabajo.
 * - Usa `Promise.allSettled` para que un fallo en una página no interrumpa la
 *   limpieza de las demás.
 */
export async function cleanupAllPages(pdf: PDFDocumentProxy): Promise<void> {
  const map = pageCache.get(pdf);
  if (!map) return;
  const pages = [...map.values()];
  map.clear();
  await Promise.allSettled(
    pages.map((entry) =>
      entry.promise.then((page) => page.cleanup()).catch(() => undefined),
    ),
  );
}
