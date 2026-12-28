/**
 * Cargador y caché LRU de documentos PDF abiertos mediante `pdfjs-dist`.
 *
 * Responsabilidades principales:
 * - Importar `pdfjs-dist` bajo demanda y configurar su Web Worker.
 * - Deduplicar aperturas concurrentes del mismo `(docId, path)`.
 * - Preferir transporte por rangos (`PDFDataRangeTransport`) sobre disco con
 *   respaldo al protocolo `ioun-pdf://`.
 * - Mantener un límite LRU alineado con `settings.maxLoadedTabs` sin expulsar
 *   cargas en vuelo.
 * - Sincronizar conteo de páginas con el backend y precargar la relación de
 *   aspecto de la página 1.
 * - Liberar páginas, protecciones y `PDFDocumentProxy` al cerrar.
 */
import type { PDFDataRangeTransport, PDFDocumentProxy } from "pdfjs-dist";
import { convertFileSrc } from "@tauri-apps/api/core";
import { settings } from "$lib/stores/settings.svelte";
import { pdfFileLength } from "$lib/tauri/commands";
import { createRangeTransport } from "./rangeTransport";
import { setDocumentAspect } from "./documentAspect.svelte";
import { unmarkDocumentLoaded } from "./documentState.svelte";

/** Módulo de `pdfjs-dist` una vez resuelto para retornos síncronos. */
let pdfjsModule: typeof import("pdfjs-dist") | null = null;
/** Promesa en curso de la importación dinámica para evitar descargas duplicadas. */
let pdfjsPromise: Promise<typeof import("pdfjs-dist")> | null = null;

/**
 * Importa de forma perezosa `pdfjs-dist` y configura `GlobalWorkerOptions.workerSrc`
 * una sola vez.
 *
 * @returns Promesa con el módulo de `pdfjs-dist` ya configurado.
 * @throws Propaga el error de importación tras limpiar `pdfjsPromise` para permitir reintentos.
 *
 * Casos contemplados:
 * - Llamadas posteriores a la carga devuelven el módulo cacheado.
 * - Llamadas concurrentes comparten la misma promesa en vuelo.
 * - Si el `import()` falla, se reinicia `pdfjsPromise` a `null` para no envenenar futuros intentos.
 */
async function loadPdfJs(): Promise<typeof import("pdfjs-dist")> {
  if (pdfjsModule) return pdfjsModule;
  if (!pdfjsPromise) {
    pdfjsPromise = import("pdfjs-dist").then((mod) => {
      // El worker se resuelve relativo a este módulo para que el empaquetador lo incluya aparte.
      mod.GlobalWorkerOptions.workerSrc = new URL(
        "pdfjs-dist/build/pdf.worker.min.mjs",
        import.meta.url,
      ).toString();
      pdfjsModule = mod;
      return mod;
    }).catch((error) => {
      pdfjsPromise = null;
      throw error;
    });
  }
  return pdfjsPromise;
}

/** Entrada del caché LRU de documentos abiertos. */
interface CachedDoc {
  /** Ruta absoluta del archivo en disco asociada a este proxy. */
  path: string;
  /** Promesa de apertura compartida entre llamadores concurrentes. */
  promise: Promise<PDFDocumentProxy>;
  /** Marca lógica monotónica de último acceso (`accessCounter`). */
  lastUsed: number;
  /** `true` cuando la promesa resolvió; impide expulsar cargas todavía en vuelo. */
  ready: boolean;
}

/** Capacidad por defecto del LRU si la preferencia no es un número positivo finito. */
const DEFAULT_MAX_OPEN_DOCS = 5;

/**
 * Cuántos documentos se mantienen abiertos a la vez. Se sigue de
 * `settings.maxLoadedTabs` para que el LRU y el límite de pestañas cargadas no se
 * contradigan: con un `maxLoadedTabs` mayor, el LRU expulsaba documentos cuyas
 * pestañas seguían «cargadas» y había que reabrirlos en el siguiente render.
 *
 * @returns Límite entero de documentos simultáneos, con un mínimo de 2.
 *
 * Casos límite:
 * - Valores no finitos o `<= 0` en `settings.maxLoadedTabs` caen a `DEFAULT_MAX_OPEN_DOCS`.
 * - Siempre garantiza al menos 2 documentos abiertos para evitar thrashing al alternar pestañas.
 */
function maxOpenDocs(): number {
  const configured = settings.maxLoadedTabs;
  if (!Number.isFinite(configured) || configured <= 0) return DEFAULT_MAX_OPEN_DOCS;
  return Math.max(2, Math.round(configured));
}
/** Mapa activo de documentos abiertos indexado por `docId`. */
const openDocs = new Map<string, CachedDoc>();
/** Contador lógico incremental para ordenar expulsiones LRU. */
let accessCounter = 0;

/**
 * Destruye en segundo plano un `PDFDocumentProxy` sin propagar errores de
 * apertura o liberación.
 *
 * @param promise Promesa del documento a destruir una vez resuelva.
 */
function destroyQuietly(promise: Promise<PDFDocumentProxy>): void {
  void promise.then((pdf) => pdf.destroy()).catch(() => undefined);
}

/**
 * Expulsa los documentos menos recientemente usados cuando `openDocs.size` supera
 * `maxOpenDocs()`.
 *
 * Invariante de concurrencia: nunca expulsa una entrada con `ready === false`
 * (carga en vuelo), de modo que llamadores concurrentes continúen compartiendo
 * la misma promesa de apertura en lugar de duplicarla.
 *
 * Casos límite:
 * - Si todas las entradas actuales están en vuelo, sale sin expulsar ninguna y
 *   el caché puede exceder temporalmente el límite hasta que alguna termine.
 * - Al expulsar un documento también se invoca `unmarkDocumentLoaded` para que
 *   futuras restauraciones no lo consideren ya listo.
 */
function evictIfNeeded(): void {
  while (openDocs.size > maxOpenDocs()) {
    let oldestId: string | null = null;
    let oldest = Infinity;
    for (const [id, entry] of openDocs) {
      // Never evict an in-flight load. Keeping it in the cache is what makes
      // concurrent callers share the same promise instead of opening twice.
      if (!entry.ready) continue;
      if (entry.lastUsed < oldest) {
        oldest = entry.lastUsed;
        oldestId = id;
      }
    }
    if (!oldestId) return;
    const entry = openDocs.get(oldestId);
    openDocs.delete(oldestId);
    // El documento sale del LRU: si se quedara marcado como cargado, la espera
    // de restauración lo daría por listo sin tener el PDF abierto.
    unmarkDocumentLoaded(oldestId);
    if (entry) destroyQuietly(entry.promise);
  }
}

/**
 * Cómo pedir el PDF a pdf.js.
 *
 * Con el esquema propio (`ioun-pdf://`) pdf.js no usa `Range` y se trae el
 * archivo entero, así que se prefiere el transporte por rangos sobre el disco.
 * Si no se puede conocer la longitud (por ejemplo si el documento ya no está
 * registrado), se cae a la URL del protocolo, que sigue funcionando aunque
 * materialice el archivo completo.
 *
 * @param pdfjs Módulo `pdfjs-dist` ya cargado (necesario para heredar de su clase `PDFDataRangeTransport`).
 * @param path Ruta absoluta del PDF en disco.
 * @returns Fuente por rangos si se conoce el tamaño positivo, o URL del protocolo `ioun-pdf://` como respaldo.
 *
 * Casos límite:
 * - Si `pdfFileLength` devuelve `<= 0` o lanza error IPC, registra advertencia/error y cae al protocolo completo.
 */
async function documentSource(
  pdfjs: typeof import("pdfjs-dist"),
  path: string,
): Promise<{ url: string } | { range: PDFDataRangeTransport }> {
  try {
    const length = await pdfFileLength(path);
    if (length > 0) {
      return { range: createRangeTransport(pdfjs.PDFDataRangeTransport, path, length) };
    }
    // Sin longitud (archivo vacío o ya no registrado) no hay rangos posibles.
    console.warn(`[pdf] ${path} sin longitud legible; se sirve por protocolo`);
  } catch (error) {
    console.error(`[pdf] Sin lectura por rangos para ${path}; se sirve por protocolo`, error);
  }
  return { url: convertFileSrc(path, "ioun-pdf") };
}

/**
 * Carga el módulo de pdf.js (y su chunk) sin abrir ningún documento. Sirve para
 * precalentarlo al arrancar el visor y para el smoke test de extremo a extremo.
 *
 * @returns Promesa con el módulo `pdfjs-dist` listo para usar.
 */
export function warmUpPdfJs(): Promise<typeof import("pdfjs-dist")> {
  return loadPdfJs();
}

/**
 * Abre un documento PDF o reutiliza su entrada existente en el caché LRU.
 *
 * Al completar la apertura, programa en una microtara la sincronización del
 * número de páginas con el backend y la precarga de la relación de aspecto de
 * la página 1 para no bloquear el retorno al llamador.
 *
 * @param docId Identificador lógico del documento en la biblioteca.
 * @param path Ruta absoluta al archivo PDF.
 * @returns Promesa que resuelve al `PDFDocumentProxy` abierto.
 * @throws Propaga errores de carga de `pdfjs-dist` o de `getDocument().promise`,
 *         retirando antes la entrada fallida si sigue siendo la vigente.
 *
 * Casos contemplados:
 * - Misma pareja `(docId, path)` en caché: actualiza `lastUsed` y devuelve la misma promesa (deduplica concurrencia).
 * - Mismo `docId` con `path` distinto: reemplaza la entrada y destruye silenciosamente la anterior.
 * - Desactiva `eval` (`isEvalSupported: false`) por seguridad y desactiva `autoFetch` para leer solo bloques demandados en chunks de 64 KiB.
 * - Solo marca `entry.ready = true` y reevalúa expulsión LRU si la promesa completada sigue registrada como la entrada actual.
 */
export async function openDocument(docId: string, path: string): Promise<PDFDocumentProxy> {
  const existing = openDocs.get(docId);
  if (existing && existing.path === path) {
    existing.lastUsed = ++accessCounter;
    return existing.promise;
  }
  if (existing) {
    // La ruta cambió para el mismo docId: descartar el proxy obsoleto antes de abrir el nuevo.
    openDocs.delete(docId);
    destroyQuietly(existing.promise);
  }

  const promise = (async () => {
    const pdfjs = await loadPdfJs();
    const pdf = await pdfjs.getDocument({
      ...(await documentSource(pdfjs, path)),
      isEvalSupported: false,
      useSystemFonts: true,
      disableRange: false,
      disableStream: false,
      disableAutoFetch: true,
      rangeChunkSize: 64 * 1024,
    }).promise;

    // Tareas secundarias fuera del camino crítico de apertura.
    queueMicrotask(() => {
      void syncPageCountWithBackend(docId, pdf.numPages);
      void preloadDocumentAspect(docId, pdf, promise);
    });

    return pdf;
  })();

  const entry: CachedDoc = { path, promise, lastUsed: ++accessCounter, ready: false };
  openDocs.set(docId, entry);
  void promise.then(
    () => {
      if (openDocs.get(docId)?.promise !== promise) return;
      entry.ready = true;
      evictIfNeeded();
    },
    () => undefined,
  );
  evictIfNeeded();

  try {
    return await promise;
  } catch (err) {
    // Solo borrar si no fue sustituida por una apertura posterior para el mismo docId.
    const current = openDocs.get(docId);
    if (current?.promise === promise) openDocs.delete(docId);
    throw err;
  }
}

/**
 * Mide la proporción de la página 1 en cuanto se abre el documento. El visor y
 * las miniaturas la comparten, así que la colocación inicial ya es la correcta
 * y ninguna de las dos tiene que abrir una página por su cuenta.
 *
 * @param docId Identificador del documento.
 * @param pdf Proxy del documento recién abierto.
 * @param promise Identidad de la promesa registrada en `openDocs` para validar vigencia.
 *
 * Casos límite:
 * - Si el documento se cierra o es expulsado del LRU antes o durante `getPageCached`,
 *   aborta silenciosamente sin registrar aspecto ni ruido en consola.
 */
async function preloadDocumentAspect(
  docId: string,
  pdf: PDFDocumentProxy,
  promise: Promise<PDFDocumentProxy>,
): Promise<void> {
  // Si el documento se cierra (o lo expulsa el LRU) mientras se mide, `pdf` ya
  // no es el vigente: medir sobre un documento destruido solo deja ruido en la
  // consola y una entrada de un documento que ya no está abierto.
  const isCurrent = (): boolean => openDocs.get(docId)?.promise === promise;
  if (!isCurrent()) return;

  try {
    const { getPageCached } = await import("./renderPage");
    const page = await getPageCached(pdf, 1, docId);
    if (!isCurrent()) return;
    const viewport = page.getViewport({ scale: 1 });
    setDocumentAspect(docId, viewport.width, viewport.height);
  } catch (error) {
    if (isCurrent()) console.error(`[pdf] No se pudo medir el formato de ${docId}`, error);
  }
}

/**
 * Sincroniza el número real de páginas leído por pdf.js con el backend SQLite,
 * el store `documents` y las pestañas abiertas que referencian el documento.
 *
 * @param docId Identificador único del documento.
 * @param pages Número total de páginas reportado por `pdf.numPages`.
 *
 * Casos contemplados:
 * - Ignora valores no finitos o `<= 0` y documentos ausentes en el store.
 * - Si el conteo ya coincide, solo asegura el clamping en las pestañas abiertas.
 * - Persiste primero en backend; si falla la llamada IPC, no muta el store local.
 * - Revalida el documento tras el `await` para no pisar cambios concurrentes.
 * - Si `lastPage` excede el nuevo total, lo acota a `[1, pages]` y lo persiste de forma asíncrona.
 */
async function syncPageCountWithBackend(docId: string, pages: number): Promise<void> {
  if (!Number.isFinite(pages) || pages <= 0) return;
  const { documents } = await import("$lib/stores/documents.svelte");
  const doc = documents.items.get(docId);
  if (!doc) return;
  if (doc.pages === pages) {
    const { clampPagesForDocument } = await import("$lib/stores/tabs.svelte");
    clampPagesForDocument(docId, pages);
    return;
  }

  // Persistir primero. Si la BD falla, no tocamos el store.
  const { updateDocumentPages } = await import("$lib/tauri/commands");
  try {
    await updateDocumentPages(docId, pages);
  } catch (error) {
    console.error("[pdf] No se pudo persistir el número de páginas", error);
    return;
  }
  const current = documents.items.get(docId);
  if (!current || current.pages === pages) return;
  const clampedLastPage = Math.min(
    Math.max(Number.isFinite(current.lastPage) ? Math.round(current.lastPage) : 1, 1),
    pages,
  );
  documents.items.set(docId, { ...current, pages, lastPage: clampedLastPage });
  if (current.lastPage !== clampedLastPage) {
    const { saveDocumentProgress } = await import("$lib/tauri/commands");
    void saveDocumentProgress(docId, clampedLastPage, current.lastZoom).catch((error: unknown) => {
      console.error("[pdf] No se pudo acotar la última página", error);
    });
  }
  const { clampPagesForDocument } = await import("$lib/stores/tabs.svelte");
  clampPagesForDocument(docId, pages);
}

/**
 * Cierra un documento abierto y libera todos sus recursos asociados: entrada en
 * el LRU, estado de carga, páginas protegidas, caché de páginas en `renderPage`
 * y el propio `PDFDocumentProxy`.
 *
 * @param docId Identificador único del documento a cerrar.
 *
 * Casos contemplados:
 * - Si el documento no está abierto, retorna sin hacer nada.
 * - Retira la entrada de `openDocs` y desmarca el documento de forma síncrona
 *   antes de cualquier `await`.
 * - Un fallo al importar perezosamente `renderPage` o `protectedPages` nunca
 *   impide ejecutar `pdf.destroy()` en el bloque `finally`.
 * - Si la promesa de apertura había fallado, captura y registra el error sin relanzar.
 */
export async function closeDocument(docId: string): Promise<void> {
  const entry = openDocs.get(docId);
  if (!entry) return;
  openDocs.delete(docId);
  unmarkDocumentLoaded(docId);
  try {
    const pdf = await entry.promise;
    try {
      const { cleanupAllPages } = await import("./renderPage");
      const { clearProtectedPages } = await import("./protectedPages");
      clearProtectedPages(docId);
      await cleanupAllPages(pdf);
    } catch (error) {
      // A failed lazy chunk must not prevent the underlying PDF proxy from
      // being released.
      console.error(`[pdf] No se pudieron limpiar las páginas de ${docId}`, error);
    } finally {
      await pdf.destroy();
    }
  } catch (error) {
    console.error(`[pdf] No se pudo liberar el documento ${docId}`, error);
  }
}

/**
 * Obtiene el `PDFDocumentProxy` de un documento ya presente en el caché LRU,
 * refrescando su marca de último uso.
 *
 * @param docId Identificador único del documento.
 * @returns El proxy cargado, o `null` si no está en caché o si su apertura falló.
 *
 * Casos límite:
 * - No inicia una nueva apertura si el documento no existe en `openDocs`.
 * - Absorbe rechazos de la promesa devolviendo `null`.
 */
export async function getLoadedDocument(docId: string): Promise<PDFDocumentProxy | null> {
  const entry = openDocs.get(docId);
  if (!entry) return null;
  entry.lastUsed = ++accessCounter;
  try {
    return await entry.promise;
  } catch {
    return null;
  }
}
