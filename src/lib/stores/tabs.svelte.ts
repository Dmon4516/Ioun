/**
 * Store reactivo de pestañas abiertas, historial de cerradas y ciclo de vida PDF.
 *
 * Coordina apertura, activación, cierre, restauración desde hibernación, límites
 * de cantidad y memoria RAM, persistencia diferida del progreso de lectura y
 * sincronización opcional de zoom global (`consistentDocZoom`).
 */
import type { Tab } from "$lib/types";
import { uid } from "$lib/utils/id";
import { MAX_ZOOM, MIN_ZOOM } from "$lib/constants";
import { documents } from "./documents.svelte";
import { settings, updateSettings } from "./settings.svelte";
import { closeDocument } from "$lib/pdf/loader";
import { renderDpr } from "$lib/pdf/renderPage";
import {
  clearRecentDocs as clearRecentDocsCommand,
  saveDocumentProgress,
} from "$lib/tauri/commands";
import { showToast } from "./toast.svelte";
import { ui } from "./ui.svelte";
import { clearViewerPages, viewer } from "./viewer.svelte";
import { whenDocumentLoaded } from "$lib/pdf/documentState.svelte";

/** Estado reactivo de pestañas vivas, pestaña activa y cola de cerradas recientemente. */
export const tabs = $state<{
  items: Tab[];
  activeId: string | null;
  /** Pestañas cerradas recientemente; `zoom` solo se restaura cuando
   * `consistentDocZoom` está desactivado. */
  recentlyClosed: { docId: string; page: number; zoom: number }[];
}>({
  items: [],
  activeId: null,
  recentlyClosed: [],
});

/** Tope de espera al restaurar una pestaña: si el PDF no llega, la pestaña se da
 *  por lista igualmente para no dejarla bloqueada. */
const RESTORE_TIMEOUT_MS = 8000;

/** Temporizadores de debounce (250 ms) para guardar progreso por `docId`. */
const progressTimers = new Map<string, ReturnType<typeof setTimeout>>();
/** Promesas en vuelo de `saveDocumentProgress` para drenarlas en flush/limpieza. */
const progressWrites = new Set<Promise<void>>();
/** Temporizador de debounce (300 ms) para persistir el zoom compartido en todas las pestañas. */
let sharedZoomTimer: ReturnType<typeof setTimeout> | null = null;

/**
 * Actualiza el progreso de lectura en memoria sin tocar `lastOpened` y programa
 * su persistencia con debounce de 250 ms.
 *
 * Casos contemplados:
 * - Si el documento ya no existe en `documents.items`, retorna sin efecto.
 * - Cuando `consistentDocZoom` está activo, persiste `settings.globalZoom` acotado
 *   a `[MIN_ZOOM, MAX_ZOOM]` en vez del zoom individual de la pestaña.
 * - Muta `lastPage`/`lastZoom` en el sitio para **no** notificar a `SvelteMap`
 *   (evita invalidar miniaturas, inspector, búsqueda y filas en cada scroll).
 * - Si el documento desaparece antes de vencer el temporizador, omite la llamada IPC.
 *
 * @param tab Pestaña cuyo progreso de página/zoom debe guardarse.
 */
function scheduleProgress(tab: Tab): void {
  const doc = documents.items.get(tab.docId);
  if (!doc) return;
  // Con `consistentDocZoom`, el zoom compartido es el que se persiste, no el
  // individual de la pestaña. Antes se guardaba `doc.lastZoom` (valor viejo).
  const persistedZoom = settings.consistentDocZoom
    ? Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, settings.globalZoom))
    : tab.zoom;
  // Se mutan los campos en el sitio en vez de reemplazar el objeto. `SvelteMap`
  // avisa por **identidad** de valor (los valores no se proxifican), así que
  // sustituirlo invalidaría a todo el que lee el documento —miniaturas,
  // inspector, búsqueda, filas del sidebar— en cada cambio de página, mientras
  // que mutarlo no despierta a nadie. `lastPage`/`lastZoom` no los lee nadie de
  // forma reactiva (el visor usa `tab.page`/`tab.zoom`), así que aquí lo que se
  // quiere es precisamente no notificar.
  doc.lastPage = Math.max(1, Math.round(tab.page));
  doc.lastZoom = persistedZoom;

  const existingTimer = progressTimers.get(doc.id);
  if (existingTimer) clearTimeout(existingTimer);
  progressTimers.set(doc.id, setTimeout(() => {
    progressTimers.delete(doc.id);
    const current = documents.items.get(doc.id);
    if (!current) return;
    const write = saveDocumentProgress(doc.id, current.lastPage, current.lastZoom);
    progressWrites.add(write);
    void write
      .catch((error: unknown) => {
        console.error("[documents] No se pudo guardar la última posición", error);
      })
      .finally(() => progressWrites.delete(write));
  }, 250));
}

/**
 * Marca el documento como abierto recientemente (`inRecent`, `lastOpened`) y
 * programa el guardado de su progreso actual.
 *
 * Casos contemplados:
 * - Si el documento no existe en el store, no hace nada.
 *
 * @param tab Pestaña asociada al documento que se acaba de abrir o activar.
 */
function touchDocumentOpen(tab: Tab): void {
  const doc = documents.items.get(tab.docId);
  if (!doc) return;
  // Aquí sí hay que pasar por `set`: `RecentList` deriva su lista de `inRecent` y
  // `lastOpened`, y mutarlos en el sitio no avisaría a nadie (los valores de
  // `SvelteMap` no son reactivos), así que el orden de «Recientes» no se
  // actualizaba al abrir un documento. Es un camino frío —abrir o activar una
  // pestaña—, no el de cada cambio de página, así que invalidar a los lectores
  // del documento aquí no cuesta nada.
  documents.items.set(doc.id, {
    ...doc,
    lastOpened: Date.now(),
    inRecent: true,
  });
  scheduleProgress(tab);
}

/**
 * Cancela los temporizadores de progreso pendientes, espera las escrituras en
 * vuelo y persiste el progreso de todas las pestañas abiertas.
 * Usado por `flushOnClose` al cerrar la aplicación.
 *
 * Casos contemplados:
 * - Utiliza `Promise.allSettled` para garantizar que un fallo puntual no aborte
 *   el guardado del resto de documentos.
 * - Omite pestañas cuyo documento ya fue eliminado del store.
 *
 * @returns Promesa resuelta cuando concluyen todos los intentos de escritura.
 */
export async function flushPendingProgress(): Promise<void> {
  for (const timer of progressTimers.values()) clearTimeout(timer);
  progressTimers.clear();
  await Promise.allSettled([...progressWrites]);
  const writes: Promise<void>[] = [];
  for (const tab of tabs.items) {
    const doc = documents.items.get(tab.docId);
    if (!doc) continue;
    writes.push(
      saveDocumentProgress(doc.id, doc.lastPage, doc.lastZoom).catch((error: unknown) => {
        console.error("[documents] No se pudo guardar el progreso al cerrar", error);
      }),
    );
  }
  await Promise.allSettled(writes);
}

/**
 * Vacía el historial de documentos recientes tanto en el backend como en memoria.
 *
 * Casos contemplados:
 * - Cancela temporizadores y espera escrituras en vuelo antes de limpiar el
 *   historial para evitar que un guardado retrasado vuelva a poblar `Recientes`.
 * - Actualiza solo las entradas que tenían `inRecent` o `lastOpened` mediante
 *   `set` para notificar reactivamente por clave sin reemplazar todo el mapa.
 *
 * @returns Promesa resuelta cuando el backend confirma el borrado.
 * @throws Error si falla la llamada IPC `clearRecentDocsCommand`.
 */
export async function clearRecentHistory(): Promise<void> {
  for (const timer of progressTimers.values()) clearTimeout(timer);
  progressTimers.clear();
  await Promise.allSettled([...progressWrites]);
  await clearRecentDocsCommand();
  // Se muta el mapa en vez de reasignarlo: `SvelteMap` avisa por clave, así que
  // solo se recalculan las filas que cambian, y quien tenga una referencia al
  // mapa (los efectos que leen `documents.items`) sigue viendo los datos.
  for (const [id, doc] of [...documents.items]) {
    if (!doc.inRecent && doc.lastOpened === null) continue;
    documents.items.set(id, { ...doc, inRecent: false, lastOpened: null });
  }
}

/**
 * Pasa la pestaña activa actual a estado `"idle"` y deja `tabs.activeId` en `null`.
 *
 * Casos contemplados:
 * - Si no hay pestaña activa, no realiza cambios.
 */
export function deactivateActiveTab(): void {
  const tab = getActiveTab();
  if (!tab) return;
  tab.status = "idle";
  tab.lastActive = Date.now();
  tabs.activeId = null;
}

/**
 * Devuelve la pestaña actualmente seleccionada como activa.
 *
 * @returns La pestaña activa o `null` si no hay ninguna.
 */
export function getActiveTab(): Tab | null {
  return tabs.items.find((t) => t.id === tabs.activeId) ?? null;
}

/**
 * Busca una pestaña abierta asociada al documento indicado.
 *
 * @param docId Identificador del documento.
 * @returns La pestaña encontrada o `null` si el documento no está abierto.
 */
export function getTabByDocId(docId: string): Tab | null {
  return tabs.items.find((t) => t.docId === docId) ?? null;
}

/**
 * Finaliza la transición de estado `"restoring"` tras cargarse el PDF o vencer
 * el tiempo de espera, siempre que el token siga vigente.
 *
 * Casos contemplados:
 * - Ignora resultados obsoletos si la pestaña se cerró, cambió de estado o
 *   inició una restauración posterior (`_restoreToken !== token`).
 *
 * @param tabId Identificador de la pestaña restaurada.
 * @param token Token de generación capturado al iniciar la restauración.
 */
function finishRestore(tabId: string, token: number): void {
  const current = tabs.items.find((t) => t.id === tabId);
  if (!current || current._restoreToken !== token) return;
  if (current.status !== "restoring") return;
  current.status = tabs.activeId === tabId ? "active" : "idle";
  current.lastActive = Date.now();
}

/**
 * Abre un documento en una pestaña nueva o enfoca su pestaña existente.
 *
 * Casos contemplados:
 * - Si el documento no existe en `documents.items`, no hace nada.
 * - Si ya tiene pestaña abierta, la activa (incluyendo restaurarla si estaba hibernada).
 * - Cuando `openLastLocation` está activo, acota `lastPage` a `[1, doc.pages]`
 *   si `doc.pages > 0`, o mínimo `1` si todavía no se conoce el total.
 * - Cuando `consistentDocZoom` está activo, impone `settings.globalZoom`; en caso
 *   contrario respeta `lastZoom` (si `openLastLocation` y finito) o `100`.
 * - Aplica límites de pestañas y RAM salvo que `applyLimits` sea `false`.
 *
 * @param docId Identificador del documento a abrir.
 * @param applyLimits Indica si debe ejecutarse `enforceLimits()` tras abrir.
 */
export function openDocument(docId: string, applyLimits = true): void {
  const doc = documents.items.get(docId);
  if (!doc) return;

  const existing = getTabByDocId(docId);
  if (existing) {
    setActiveTab(existing.id);
    return;
  }

  const previous = getActiveTab();
  if (previous && previous.status === "active") {
    previous.status = "idle";
    previous.lastActive = Date.now();
  }

  const tab: Tab = {
    id: uid("tab"),
    docId,
    // Acota la página inicial solo cuando ya se conoce `doc.pages > 0`.
    page: settings.openLastLocation
      ? (doc.pages > 0
          ? Math.min(Math.max(Number.isFinite(doc.lastPage) ? Math.round(doc.lastPage) : 1, 1), doc.pages)
          : (Number.isFinite(doc.lastPage) ? Math.max(1, Math.round(doc.lastPage)) : 1))
      : 1,
    zoom: settings.consistentDocZoom
      ? settings.globalZoom
      : settings.openLastLocation
        ? (Number.isFinite(doc.lastZoom) ? doc.lastZoom : 100)
        : 100,
    status: "active",
    lastActive: Date.now(),
    _restoreToken: 0,
  };

  tabs.items.push(tab);
  tabs.activeId = tab.id;
  touchDocumentOpen(tab);
  if (applyLimits) enforceLimits();
}

/**
 * Activa una pestaña abierta, restaurándola de forma asíncrona si estaba hibernada.
 *
 * Casos contemplados:
 * - Si `tabId` no existe, retorna sin cambios.
 * - Pasa a `"idle"` la pestaña activa anterior antes de cambiar.
 * - Para pestañas hibernadas, transiciona a `"restoring"`, incrementa `_restoreToken`
 *   y espera `whenDocumentLoaded(..., RESTORE_TIMEOUT_MS)`; al resolver, valida
 *   que la pestaña siga existiendo y el token coincida antes de finalizar.
 *
 * @param tabId Identificador de la pestaña a activar.
 */
export function setActiveTab(tabId: string): void {
  const tab = tabs.items.find((t) => t.id === tabId);
  if (!tab) return;

  const previous = getActiveTab();
  if (previous && previous.id !== tab.id && previous.status === "active") {
    previous.status = "idle";
    previous.lastActive = Date.now();
  }

  if (tab.status === "hibernated") {
    tabs.activeId = tab.id;
    tab.status = "restoring";
    touchDocumentOpen(tab);
    // Token monotónico para descartar resoluciones de restauraciones superadas.
    tab._restoreToken += 1;
    const token = tab._restoreToken;

    // Esperar a que el PDF pinte de verdad en lugar de a un tiempo fijo.
    void (async () => {
      await whenDocumentLoaded(tab.docId, RESTORE_TIMEOUT_MS);
      const current = tabs.items.find((t) => t.id === tabId);
      if (!current || current._restoreToken !== token) return;
      finishRestore(tabId, token);
    })();
    return;
  }

  tabs.activeId = tab.id;
  tab.status = "active";
  tab.lastActive = Date.now();
  touchDocumentOpen(tab);
}

/**
 * Cierra una pestaña, la apila en `recentlyClosed` y libera recursos del PDF si
 * ya no queda ninguna pestaña abierta para ese documento.
 *
 * Casos contemplados:
 * - Si `tabId` no existe, retorna sin efecto.
 * - Recorta `recentlyClosed` al máximo configurado en `settings.maxClosedTabs`.
 * - Si se cierra la pestaña activa, activa preferentemente una no hibernada o
 *   la primera restante.
 * - Difiere el cierre del documento PDF en `queueMicrotask` y vuelve a comprobar
 *   `getTabByDocId` para evitar cerrarlo si otra operación lo reabrió de inmediato.
 *
 * @param tabId Identificador de la pestaña a cerrar.
 */
export function closeTab(tabId: string): void {
  const index = tabs.items.findIndex((t) => t.id === tabId);
  if (index === -1) return;
  const tab = tabs.items[index]!;

  tabs.recentlyClosed.unshift({ docId: tab.docId, page: tab.page, zoom: tab.zoom });
  if (tabs.recentlyClosed.length > settings.maxClosedTabs) {
    tabs.recentlyClosed.length = settings.maxClosedTabs;
  }

  tabs.items.splice(index, 1);

  if (tabs.activeId === tabId) {
    const replacement = tabs.items.find((t) => t.status !== "hibernated") ?? tabs.items[0] ?? null;
    tabs.activeId = null;
    if (replacement) setActiveTab(replacement.id);
  }

  if (!getTabByDocId(tab.docId)) {
    // Espera un microtask para no destruir la caché si el mismo docId se reabre síncronamente.
    queueMicrotask(() => {
      if (!getTabByDocId(tab.docId)) {
        clearViewerPages(tab.docId);
        void closeDocument(tab.docId);
      }
    });
  }
}

/**
 * Cierra todas las pestañas abiertas y purga el historial `recentlyClosed`
 * correspondientes a los documentos indicados (por ejemplo, tras eliminarlos).
 *
 * @param docIds Lista de identificadores de documento a olvidar.
 */
export function forgetDocuments(docIds: string[]): void {
  const forgotten = new Set(docIds);
  // Itera sobre copia porque `closeTab` modifica `tabs.items`.
  for (const tab of [...tabs.items]) {
    if (forgotten.has(tab.docId)) closeTab(tab.id);
  }
  tabs.recentlyClosed = tabs.recentlyClosed.filter((item) => !forgotten.has(item.docId));
}

/**
 * Restaura la pestaña cerrada más reciente cuyo documento aún exista en memoria.
 *
 * Casos contemplados:
 * - Descarta entradas huérfanas de `recentlyClosed` cuyo documento ya no existe.
 * - Si no queda ninguna restaurable, muestra aviso por toast y devuelve `false`.
 * - Si el documento ya está abierto en otra pestaña, simplemente la enfoca.
 * - Respeta `consistentDocZoom` imponiendo `settings.globalZoom` en lugar del
 *   zoom guardado al cerrarse.
 * - Ejecuta `enforceLimits()` tras restaurar la pestaña.
 *
 * @returns `true` si se restauró o enfocó una pestaña; `false` si no había candidatas válidas.
 */
export function restoreLastClosedTab(): boolean {
  let item: (typeof tabs.recentlyClosed)[number] | undefined;
  // Descarta entradas cuyos documentos fueron eliminados tras cerrarse la pestaña.
  for (let index = 0; index < tabs.recentlyClosed.length;) {
    const candidate = tabs.recentlyClosed[index]!;
    if (!documents.items.has(candidate.docId)) {
      tabs.recentlyClosed.splice(index, 1);
      continue;
    }
    item = candidate;
    tabs.recentlyClosed.splice(index, 1);
    break;
  }
  if (!item) {
    showToast("No se puede restaurar la pestaña: el documento ya no está disponible.");
    return false;
  }

  const existing = getTabByDocId(item.docId);
  if (existing) {
    setActiveTab(existing.id);
    showToast("Pestaña restaurada.");
    return true;
  }

  const previous = getActiveTab();
  if (previous && previous.status === "active") {
    previous.status = "idle";
    previous.lastActive = Date.now();
  }

  const tab: Tab = {
    id: uid("tab"),
    docId: item.docId,
    page: item.page,
    zoom: settings.consistentDocZoom ? settings.globalZoom : item.zoom,
    status: "active",
    lastActive: Date.now(),
    _restoreToken: 0,
  };
  tabs.items.push(tab);
  tabs.activeId = tab.id;
  touchDocumentOpen(tab);
  enforceLimits();
  showToast("Pestaña restaurada.");
  return true;
}

/**
 * Hiberna manualmente una pestaña inactiva liberando sus páginas y el documento PDF.
 *
 * Casos contemplados:
 * - No hace nada si la pestaña no existe, ya está hibernada o es la pestaña activa.
 *
 * @param tabId Identificador de la pestaña a hibernar.
 */
export function hibernateTab(tabId: string): void {
  const tab = tabs.items.find((t) => t.id === tabId);
  if (!tab || tab.status === "hibernated") return;
  if (tab.id === tabs.activeId) return;
  tab.status = "hibernated";
  clearViewerPages(tab.docId);
  void closeDocument(tab.docId);
}

/**
 * Aplica secuencialmente los límites de archivos abiertos (`maxActiveFiles`),
 * pestañas cargadas (`maxLoadedTabs`) y memoria RAM (`enforceMemoryLimit`),
 * expulsando o hibernando siempre las pestañas menos recientemente activas.
 *
 * Casos contemplados:
 * - Nunca cierra ni hiberna la pestaña activa actual.
 * - Mantiene al menos 1 pestaña cargada mientras existan pestañas no hibernadas.
 */
export function enforceLimits(): void {
  // 1) Cierra las pestañas más antiguas si se excede el total de archivos activos.
  while (tabs.items.length > settings.maxActiveFiles) {
    const candidate = tabs.items
      .filter((t) => t.id !== tabs.activeId)
      .sort((a, b) => a.lastActive - b.lastActive)[0];
    if (!candidate) break;
    closeTab(candidate.id);
  }

  // 2) Hiberna las pestañas menos recientes si se supera el máximo cargado.
  while (true) {
    const loaded = tabs.items.filter((t) => t.status !== "hibernated");
    if (loaded.length <= settings.maxLoadedTabs || loaded.length <= 1) break;
    const candidate = loaded
      .filter((t) => t.id !== tabs.activeId)
      .sort((a, b) => a.lastActive - b.lastActive)[0];
    if (!candidate) break;
    candidate.status = "hibernated";
    clearViewerPages(candidate.docId);
    void closeDocument(candidate.docId);
  }
  enforceMemoryLimit();
}

/**
 * Estima el consumo aproximado de memoria RAM (en MiB) de las pestañas cargadas
 * y de los lienzos de páginas renderizadas actualmente.
 *
 * Casos contemplados:
 * - Omite pestañas hibernadas y documentos sin `sizeBytes`.
 * - Multiplica por `1.5` el tamaño de cada archivo como estimación de sobrecarga en pdf.js.
 * - Incluye doble búfer RGBA (`* 4 * 2`) escalado por `dpr²` para no subestimar en Retina.
 *
 * @returns Memoria estimada en MiB.
 */
export function estimateMemoryMb(): number {
  let bytes = 0;
  for (const tab of tabs.items) {
    if (tab.status === "hibernated") continue;
    const doc = documents.items.get(tab.docId);
    if (doc?.sizeBytes) bytes += Math.round(doc.sizeBytes * 1.5);
  }
  // Cada página montada ocupa dos lienzos (doble búfer) de `ancho * dpr` por
  // `alto * dpr` píxeles; sin el DPR la estimación se quedaba corta por `dpr²`
  // (hasta 4× en pantallas Retina) y el límite de RAM no llegaba a activarse.
  const { pageWidth, pageHeight } = viewer.dims;
  const dpr = renderDpr();
  bytes += viewer.loadedPages.size * pageWidth * dpr * pageHeight * dpr * 4 * 2;
  return bytes / (1024 * 1024);
}

/**
 * Hiberna las pestañas menos recientes hasta situar la memoria estimada por
 * debajo de `settings.ramLimitMB`.
 *
 * Casos contemplados:
 * - Si `ramLimitMB` no es finito o es `<= 0`, desactiva el control.
 * - Usa `guard` acotado a `tabs.items.length` para evitar bucles infinitos.
 * - Protege la pestaña activa y las que están en transición `"restoring"`.
 */
export function enforceMemoryLimit(): void {
  const limitMb = settings.ramLimitMB;
  if (!Number.isFinite(limitMb) || limitMb <= 0) return;
  let guard = 0;
  while (estimateMemoryMb() > limitMb && guard++ < tabs.items.length) {
    const candidate = tabs.items
      .filter((tab) =>
        tab.id !== tabs.activeId &&
        tab.status !== "hibernated" &&
        tab.status !== "restoring"
      )
      .sort((a, b) => a.lastActive - b.lastActive)[0];
    if (!candidate) break;
    candidate.status = "hibernated";
    clearViewerPages(candidate.docId);
    void closeDocument(candidate.docId);
  }
}

/**
 * Hiberna las pestañas en segundo plano que superen el tiempo de inactividad
 * configurado en `settings.inactiveTimeoutSec`.
 *
 * Casos contemplados:
 * - Si el timeout no es finito o es `<= 0`, no hiberna ninguna pestaña.
 * - Si hubo actividad reciente global del usuario (`ui.lastActivity`), pospone
 *   la hibernación hasta que toda la app supere el umbral.
 * - Excluye la pestaña activa, las ya hibernadas y las que se están restaurando.
 */
export function hibernateInactiveTabs(): void {
  const timeoutSec = settings.inactiveTimeoutSec;
  if (!Number.isFinite(timeoutSec) || timeoutSec <= 0) return;
  if (Date.now() - ui.lastActivity < timeoutSec * 1000) return;
  const cutoff = Date.now() - timeoutSec * 1000;
  for (const tab of tabs.items) {
    if (
      tab.id === tabs.activeId ||
      tab.status === "hibernated" ||
      tab.status === "restoring"
    ) continue;
    if (tab.lastActive > cutoff) continue;
    tab.status = "hibernated";
    clearViewerPages(tab.docId);
    void closeDocument(tab.docId);
  }
}

/**
 * Actualiza la página y el zoom de una pestaña, programa su persistencia y,
 * cuando `consistentDocZoom` está activo, propaga el zoom al resto de pestañas.
 *
 * Casos contemplados:
 * - Si la pestaña no existe, retorna sin cambios.
 * - Con `doc.pages === 0` no impone límite superior para no bloquear navegación
 *   antes de que pdf.js reporte el total real.
 * - Valores no finitos de `page` caen a `1`; valores no finitos de `zoom` caen a `100`
 *   y los finitos se acotan a `[MIN_ZOOM, MAX_ZOOM]`.
 * - En modo zoom compartido, actualiza las demás pestañas al instante y difiere
 *   su persistencia 300 ms sin tocar `lastOpened` (evita alterar «Recientes»).
 *
 * @param tabId Identificador de la pestaña actualizada.
 * @param page Nueva página actual (base 1).
 * @param zoom Nuevo porcentaje de zoom.
 */
export function updateTabPage(tabId: string, page: number, zoom: number): void {
  const tab = tabs.items.find((t) => t.id === tabId);
  if (!tab) return;
  const doc = documents.items.get(tab.docId);
  // Con `pages = 0` todavía no hay límite superior: pdf.js corregirá el total
  // al abrir el documento. Acotar en este estado bloquea la navegación.
  const upper = doc && doc.pages > 0 ? doc.pages : Number.POSITIVE_INFINITY;
  const safePage = Number.isFinite(page) ? Math.round(page) : 1;
  tab.page = doc
    ? Math.min(Math.max(safePage, 1), upper)
    : safePage;
  const nextZoom = Number.isFinite(zoom) ? Math.min(Math.max(zoom, MIN_ZOOM), MAX_ZOOM) : 100;
  const zoomChanged = tab.zoom !== nextZoom;
  tab.zoom = nextZoom;
  tab.lastActive = Date.now();
  scheduleProgress(tab);

  if (zoomChanged && settings.consistentDocZoom) {
    if (settings.globalZoom !== nextZoom) updateSettings("globalZoom", nextZoom);
    for (const otherTab of tabs.items) {
      if (otherTab.id === tab.id || otherTab.zoom === nextZoom) continue;
      otherTab.zoom = nextZoom;
    }

    if (sharedZoomTimer) clearTimeout(sharedZoomTimer);
    sharedZoomTimer = setTimeout(() => {
      sharedZoomTimer = null;
      // Actualizar el zoom compartido no debe mover todos los documentos a
      // «Recientes». Solo se persiste el progreso cambiado; abrir/activar una
      // pestaña es la operación que actualiza `lastOpened`.
      for (const otherTab of tabs.items) scheduleProgress(otherTab);
    }, 300);
  }
}

/**
 * Reacota el número de página de todas las pestañas abiertas de un documento
 * una vez que se conoce su recuento definitivo de páginas.
 *
 * Casos contemplados:
 * - Si `pages` no es finito o es `<= 0`, no modifica nada.
 * - Solo programa persistencia para pestañas cuya página cambió efectivamente.
 *
 * @param docId Identificador del documento.
 * @param pages Número total definitivo de páginas reportado por pdf.js.
 */
export function clampPagesForDocument(docId: string, pages: number): void {
  if (!Number.isFinite(pages) || pages <= 0) return;
  for (const tab of tabs.items) {
    if (tab.docId !== docId) continue;
    const nextPage = Math.min(
      Math.max(Number.isFinite(tab.page) ? Math.round(tab.page) : 1, 1),
      Math.floor(pages),
    );
    if (tab.page === nextPage) continue;
    tab.page = nextPage;
    scheduleProgress(tab);
  }
}

/**
 * Activa o desactiva el modo de zoom consistente entre documentos.
 *
 * Casos contemplados:
 * - Si el valor coincide con `settings.consistentDocZoom`, retorna sin efecto.
 * - Al desactivar, cancela el `sharedZoomTimer` pendiente y restaura en cada
 *   pestaña el `lastZoom` guardado de su documento.
 * - Al activar, toma el zoom de la pestaña activa (o `globalZoom`), lo acota al
 *   rango `[40, 999]` (o `100` si no es finito) y lo aplica a todas las pestañas.
 *
 * @param enabled `true` para compartir el mismo zoom entre todas las pestañas.
 */
export function setConsistentDocZoom(enabled: boolean): void {
  if (enabled === settings.consistentDocZoom) return;
  const activeTab = getActiveTab();
  const sharedZoom = activeTab?.zoom ?? settings.globalZoom;
  updateSettings("consistentDocZoom", enabled);

  if (!enabled) {
    if (sharedZoomTimer) clearTimeout(sharedZoomTimer);
    sharedZoomTimer = null;
    for (const tab of tabs.items) {
      tab.zoom = documents.items.get(tab.docId)?.lastZoom ?? tab.zoom;
      scheduleProgress(tab);
    }
    return;
  }

  // Acota el zoom compartido capturado antes de sincronizar todas las pestañas abiertas.
  settings.globalZoom = Number.isFinite(sharedZoom)
    ? Math.min(999, Math.max(40, sharedZoom))
    : 100;
  updateSettings("globalZoom", settings.globalZoom);
  for (const tab of tabs.items) {
    tab.zoom = settings.globalZoom;
  }
}
