<script lang="ts">
  /**
   * Slot individual de página PDF con doble buffer de canvas y capa de texto opcional.
   *
   * Gestiona todo el ciclo de vida de una página dentro del visor:
   * - Se suscribe al registro compartido de visibilidad (`PageVisibilityRegistry`)
   *   para renderizar cuando entra al viewport, protegerla en el caché LRU y
   *   liberar memoria cuando queda muy fuera de pantalla.
   * - Usa doble buffer (`canvasA` / `canvasB`) para evitar parpadeos al
   *   re-renderizar por cambios de zoom o dimensiones, liberando el canvas
   *   anterior tras un pequeño retraso.
   * - Construye bajo demanda la capa de texto seleccionable de `pdf.js` mediante
   *   importación dinámica y la oculta mientras cambia la geometría o dura un
   *   gesto de zoom para que la selección nunca se desalinee.
   * - Respeta el presupuesto de páginas renderizadas y descarta renders obsoletos
   *   mediante un contador de secuencia (`renderSeq`).
   */
  import { onDestroy, untrack } from "svelte";
  import {
    viewer,
    registerLoaded,
    unregisterLoaded,
    beginRender,
    endRender,
    isRenderBudgetExhausted,
  } from "$lib/stores/viewer.svelte";
  import { getContext } from "svelte";
  import { getActiveTab } from "$lib/stores/tabs.svelte";
  import { settings } from "$lib/stores/settings.svelte";
  import { openDocument as loadPdfDocument, getLoadedDocument } from "$lib/pdf/loader";
  import { documents } from "$lib/stores/documents.svelte";
  import {
    cleanupPage,
    getPageCached,
    renderDpr,
    renderPageToCanvas,
    releaseCanvas,
  } from "$lib/pdf/renderPage";
  import { protectPage, unprotectPage } from "$lib/pdf/protectedPages";
  import { getDocumentAspect } from "$lib/pdf/documentAspect.svelte";
  import { markDocumentLoaded } from "$lib/pdf/documentState.svelte";
  import type { PageTextLayer } from "$lib/pdf/textLayer.svelte";
  import type { PageVisibilityRegistry } from "$lib/pdf/pageVisibility.svelte";

  /** Props del slot: número de página (base 1), ID del documento y si es la página activa. */
  let {
    page,
    docId,
    current = false,
  }: { page: number; docId: string; current?: boolean } = $props();

  /** Contenedor raíz del slot observado por el registro de visibilidad. */
  let rootEl: HTMLDivElement | null = $state(null);
  /** Primer canvas del doble buffer. */
  let canvasA: HTMLCanvasElement | null = $state(null);
  /** Segundo canvas del doble buffer. */
  let canvasB: HTMLCanvasElement | null = $state(null);
  /** Buffer actualmente visible en pantalla, o `null` si aún no hay render válido. */
  let visibleCanvas = $state<"a" | "b" | null>(null);
  /** Indica si la página ya tiene un canvas pintado y listo para mostrarse. */
  let hasContent = $state(false);
  // Sembrado con la proporción que midió el cargador al abrir el documento: el
  // hueco de la página ya tiene su forma antes de que llegue el primer render.
  // El slot se recrea al cambiar de documento, así que basta el valor inicial.
  //
  // El `untrack` es a propósito: si el efecto reaccionara a la proporción global
  // del documento, al llegar la medición (o la de otra página del mismo
  // documento) recalcularía y volvería a pintar el hueco. La forma real de *esta*
  // página la fija `doRender` con el viewport de pdf.js, que es más exacto que la
  // proporción del documento, así que aquí solo interesa el valor inicial.
  let pageAspectRatio = $state(untrack(() => getDocumentAspect(docId)));

  /**
   * Capa de texto (`settings.textLayerEnabled`, encendida por defecto).
   * Se construye después de pintar el canvas, sobre las medidas reales de ese
   * canvas, y se destruye al limpiar el slot.
   */
  let textLayerEl: HTMLDivElement | null = $state(null);
  let textLayer: PageTextLayer | null = null;
  let textLayerCssLoaded = false;
  /** Firma de la capa ya construida, para no reconstruirla si nada cambió. */
  let textLayerKey = "";
  let failedTextLayerKey = "";
  /**
   * La capa solo se muestra cuando coincide con el canvas actual. Se apaga en
   * cuanto cambia la geometría (zoom/dimensiones) y vuelve cuando `buildTextLayer`
   * la reconstruye: así el subrayado nunca se pinta sobre posiciones viejas, ni
   * durante el zoom ni en el lapso entre que acaba el gesto y termina el render.
   */
  let textLayerInSync = $state(false);
  /** Dimensiones base (escala 1) del viewport de la página obtenidas de pdf.js. */
  let pageViewportSize = { width: 0, height: 0 };

  /**
   * Construye o sincroniza la capa de texto seleccionable sobre el canvas recién pintado.
   *
   * Carga de forma diferida el módulo `textLayer.svelte` y la hoja de estilos oficial
   * de `pdf.js` la primera vez que se necesita, ajusta la posición y el tamaño del
   * contenedor `textLayerEl` a la caja real del canvas y solo marca `textLayerInSync`
   * cuando la instancia resultante corresponde al render más reciente (`renderSeq`).
   *
   * @param pdf Documento PDF ya abierto con `pdf.js`.
   * @param canvas Canvas visible sobre el que se superpondrán los `span` de texto.
   * @returns Promesa que se resuelve al terminar el montaje, reutilización o descarte.
   *
   * Casos contemplados:
   * - Si no hay contenedor `host`, el ajuste está desactivado o aún no se conoce
   *   el tamaño del viewport base, retorna inmediatamente.
   * - Usa `canvas.clientWidth/clientHeight` porque CSS escala el canvas; si aún no
   *   hay layout, cae al tamaño del mapa de bits dividido por `renderDpr()`.
   * - Si falla la importación dinámica inicial, NO marca `textLayerCssLoaded` ni
   *   envenena `failedTextLayerKey`, permitiendo reintentar en un render posterior.
   * - Reutiliza la capa existente si la firma `docId|page|widthxheight` coincide.
   * - Descarta operaciones si cambió `renderSeq` o si se apagó `settings.textLayerEnabled`
   *   durante las esperas asíncronas.
   * - Si falla `layer.render`, registra la firma en `failedTextLayerKey` para evitar
   *   bucles de error repetidos para la misma geometría.
   */
  async function buildTextLayer(
    pdf: Awaited<ReturnType<typeof loadPdfDocument>>,
    canvas: HTMLCanvasElement,
  ): Promise<void> {
    const seq = renderSeq;
    const host = textLayerEl;
    // Guardia temprana: requiere contenedor montado, capa habilitada y viewport base medido.
    if (!host || !settings.textLayerEnabled || pageViewportSize.width <= 0) return;
    // El canvas se ajusta por CSS (`max-width/height`), así que la escala real es
    // la de la caja visible; si aún no hay layout, se usa el tamaño del mapa de
    // bits dividido por el DPR del render.
    const dpr = renderDpr();
    const width = canvas.clientWidth || canvas.width / dpr;
    const height = canvas.clientHeight || canvas.height / dpr;
    if (width <= 0 || height <= 0) return;

    if (!textLayerCssLoaded) {
      // Solo al activarla: ni el módulo de la capa (que importa pdf.js) ni las
      // reglas oficiales de `.textLayer` forman parte del arranque.
      try {
        await Promise.all([
          import("$lib/pdf/textLayer.svelte"),
          import("pdfjs-dist/web/pdf_viewer.css"),
        ]);
      } catch (error) {
        console.error(`[PageSlot ${page}] no se pudo cargar la capa de texto`, error);
        // No envenena el slot de forma permanente: un render posterior puede
        // reintentar el chunk tras un fallo transitorio de importación o red.
        textLayerCssLoaded = false;
        failedTextLayerKey = "";
        return;
      }
      textLayerCssLoaded = true;
    }
    let PageTextLayer: typeof import("$lib/pdf/textLayer.svelte").PageTextLayer;
    try {
      ({ PageTextLayer } = await import("$lib/pdf/textLayer.svelte"));
    } catch (error) {
      console.error(`[PageSlot ${page}] no se pudo cargar la capa de texto`, error);
      failedTextLayerKey = "";
      return;
    }
    // El usuario pudo desactivar la capa mientras esperaba la importación.
    if (!settings.textLayerEnabled) return;

    // Alinea el host exactamente sobre la posición visual del canvas dentro del slot.
    const slotRect = rootEl?.getBoundingClientRect();
    const canvasRect = canvas.getBoundingClientRect();
    if (slotRect) {
      host.style.left = `${canvasRect.left - slotRect.left}px`;
      host.style.top = `${canvasRect.top - slotRect.top}px`;
    }
    host.style.width = `${width}px`;
    host.style.height = `${height}px`;

    const key = `${docId}|${page}|${width}x${height}`;
    if (failedTextLayerKey === key) return;
    if (textLayer && textLayerKey === key) {
      // Ya está construida para esta geometría exacta.
      if (seq === renderSeq) textLayerInSync = true;
      return;
    }
    // Descarta si un render más reciente invalidó esta llamada durante el await.
    if (seq !== renderSeq) return;

    textLayer?.destroy();
    const layer = new PageTextLayer();
    textLayer = layer;
    textLayerKey = key;
    try {
      await layer.render(pdf, docId, page, width / pageViewportSize.width, host);
      // Solo marca sincronía si ninguna otra construcción reemplazó a esta instancia.
      if (textLayer === layer) textLayerInSync = true;
    } catch (error) {
      if (textLayer === layer) {
        failedTextLayerKey = key;
        textLayer = null;
        textLayerInSync = false;
      }
      console.error(`[PageSlot ${page}] text layer error`, error);
    }
  }

  // Secuencia y estado de coordinación para descartar renders obsoletos y evitar reentrancia.
  let renderSeq = 0;
  let renderInFlight = false;
  let lastRenderedKey = "";
  let clearAfterRender = false;
  let cleanupTimer = 0;
  let renderTimer = 0;
  let renderRaf = 0;
  let activeRenderTask: { cancel: () => void } | null = null;

  /** Registro compartido de `IntersectionObserver` provisto por `PdfViewerCore`. */
  const visibility = getContext<PageVisibilityRegistry | undefined>("pageVisibility");

  /** Pestaña activa actual para leer el zoom y el estado de restauración. */
  const activeTab = $derived(getActiveTab());
  /** Nivel de zoom porcentual vigente (`100` por defecto). */
  const zoom = $derived(activeTab?.zoom ?? 100);
  /** Estado de la pestaña activa; en `"restoring"` se suspenden los renders. */
  const tabStatus = $derived(activeTab?.status ?? null);
  /** Dimensiones globales de página calculadas por el store del visor. */
  const dims = $derived(viewer.dims);
  /** Altura efectiva del slot: uniforme si `consistentPageSize` está activo, o proporcional al aspecto real de esta página (mínimo `1px`). */
  const pageHeight = $derived(
    settings.consistentPageSize
      ? dims.pageHeight
      : Math.max(1, Math.round(dims.pageWidth / pageAspectRatio)),
  );

  /** Radio de borde proporcional al ancho de la página, acotado entre `6px` y `20px`. */
  const radius = $derived(
    Math.min(20, Math.max(6, Math.round(dims.pageWidth / 95))),
  );

  /**
   * Genera la clave de firma que identifica un render exacto para este slot.
   *
   * @returns Cadena con formato `docId|page|zoom(2 dec.)|pageWidth`.
   *
   * Casos contemplados:
   * - Se redondea `zoom` a dos decimales para evitar re-renders por ruido mínimo
   *   de coma flotante.
   */
  function renderKey(): string {
    return `${docId}|${page}|${zoom.toFixed(2)}|${dims.pageWidth}`;
  }

  /**
   * Renderiza la página PDF en el canvas inactivo del doble buffer y lo promueve a visible.
   *
   * Coordina la apertura del documento, el cálculo de proporción y escala reales,
   * el registro de presupuesto de renderizado, la actualización de estado global
   * y la construcción diferida de la capa de texto.
   *
   * @returns Promesa que se resuelve al concluir el render, cancelarse o abortarse.
   *
   * Casos contemplados y límite:
   * - Aborta si faltan los canvas, hay un zoom interactivo en curso o la pestaña
   *   está en estado `"restoring"`.
   * - Si la geometría no cambió respecto a `lastRenderedKey` y ya hay canvas visible,
   *   no re-renderiza y solo vuelve a mostrar la capa de texto existente.
   * - Evita concurrencia mediante `renderInFlight` y respeta el límite de memoria
   *   comprobando `isRenderBudgetExhausted`.
   * - Si `seq !== renderSeq` tras un `await` o el render termina con error, no
   *   promueve el buffer incompleto; el bloque `finally` siempre llama a `endRender`.
   * - Si `clearContent()` fue invocado durante el render (`clearAfterRender`),
   *   ejecuta la limpieza al finalizar; si la clave de render cambió entretanto
   *   y no hay zoom activo, programa un nuevo render en el siguiente frame.
   * - Libera el canvas anterior tras 180 ms solo si dejó de ser el visible.
   */
  async function doRender(): Promise<void> {
    if (!canvasA || !canvasB || viewer.zooming || tabStatus === "restoring") return;
    const key = renderKey();
    if (visibleCanvas && lastRenderedKey === key) {
      // Geometría sin cambios: si la capa ya estaba construida, vuelve a mostrarse
      // (un zoom de ida y vuelta exacto la había ocultado sin reconstruir).
      if (textLayer) textLayerInSync = true;
      return;
    }
    if (renderInFlight) return;
    if (isRenderBudgetExhausted(docId, settings.maxPagesLoaded, page)) return;

    // Cancela una posible liberación retrasada del canvas previo antes de reusar el buffer.
    clearTimeout(cleanupTimer);
    const seq = ++renderSeq;
    renderInFlight = true;
    beginRender(docId, page, settings.maxPagesLoaded);
    const previousVisible = visibleCanvas;
    // Selecciona el buffer opuesto al visible para hacer el intercambio sin parpadeo.
    const targetName = visibleCanvas === "a" ? "b" : "a";
    const targetCanvas = targetName === "a" ? canvasA : canvasB;

    try {
      const doc = documents.items.get(docId);
      if (!doc) return;
      const pdf = await loadPdfDocument(docId, doc.path);
      // Descarta si el slot fue desmontado o reiniciado mientras abría el PDF.
      if (seq !== renderSeq) return;

      // El mismo proxy que va a usar `renderPageToCanvas`: pedirlo aparte
      // creaba dos proxies de la misma página por cada render.
      const pdfPage = await getPageCached(pdf, page, docId);
      const baseViewport = pdfPage.getViewport({ scale: 1 });
      pageAspectRatio = baseViewport.width / baseViewport.height;
      pageViewportSize = { width: baseViewport.width, height: baseViewport.height };
      const scale = dims.pageWidth / baseViewport.width;
      const dpr = renderDpr();

      const handle = renderPageToCanvas(pdf, page, targetCanvas, scale, dpr, docId);
      activeRenderTask = handle;
      try {
        await handle.promise;
      } finally {
        if (activeRenderTask === handle) activeRenderTask = null;
      }
      if (seq !== renderSeq) return;

      // Promueve el nuevo buffer, actualiza métricas y dispara la capa de texto.
      visibleCanvas = targetName;
      hasContent = true;
      lastRenderedKey = key;
      registerLoaded(docId, page);
      markDocumentLoaded(docId);
      if (settings.textLayerEnabled) void buildTextLayer(pdf, targetCanvas);
      if (previousVisible) {
        const previousCanvas = previousVisible === "a" ? canvasA : canvasB;
        cleanupTimer = window.setTimeout(() => {
          if (visibleCanvas !== previousVisible) releaseCanvas(previousCanvas);
        }, 180);
      }
    } catch (err) {
      console.error(`[PageSlot ${page}] render error`, err);
    } finally {
      // Garantiza liberar el cupo de render aunque se haya abortado o lanzado error.
      endRender(docId, page, settings.maxPagesLoaded);
      if (seq === renderSeq) {
        renderInFlight = false;
        if (clearAfterRender) {
          clearAfterRender = false;
          clearContent();
        } else if (!viewer.zooming && key !== renderKey()) {
          // La geometría volvió a cambiar durante el render: encadena otro frame.
          requestAnimationFrame(() => void doRender());
        }
      }
    }
  }

  /**
   * Libera los recursos de renderizado, capa de texto y caché LRU asociados a este slot.
   *
   * Si hay un render en curso, lo cancela y difiere la limpieza mediante
   * `clearAfterRender` hasta que el bloque `finally` de `doRender` libere el estado.
   *
   * Casos límite:
   * - Si alguno de los dos canvas no está montado, no realiza acciones.
   * - Destruye la capa de texto antes de soltar los canvas para cancelar cualquier
   *   extracción de texto pendiente.
   * - Consulta `getLoadedDocument` en lugar de `loadPdfDocument` para no reabrir
   *   un PDF que pueda haber sido hibernado.
   */
  function clearContent(): void {
    if (!canvasA || !canvasB) return;
    if (renderInFlight) {
      activeRenderTask?.cancel();
      activeRenderTask = null;
      clearAfterRender = true;
      return;
    }
    clearTimeout(cleanupTimer);
    // Antes de soltar los canvas: el render de la capa en curso debe cancelarse.
    textLayer?.destroy();
    textLayer = null;
    textLayerKey = "";
    failedTextLayerKey = "";
    textLayerInSync = false;
    releaseCanvas(canvasA);
    releaseCanvas(canvasB);
    visibleCanvas = null;
    hasContent = false;
    lastRenderedKey = "";
    unregisterLoaded(docId, page);
    unprotectPage(docId, page);
    // Liberar la página del caché de pdf.js. Se consulta el documento ya
    // cargado: reabrirlo aquí cargaría un PDF que puede estar hibernado,
    // justo lo contrario de lo que busca la hibernación.
    void getLoadedDocument(docId).then((pdf) => {
      if (!pdf) return;
      return cleanupPage(pdf, page, docId);
    });
  }

  // ── Visibilidad compartida: renderiza cuando entra, libera cuando sale ─
  // Observa el nodo raíz en el registro compartido. Cuando no intersecta, evita
  // liberar durante gestos de zoom; fuera de zoom, libera de inmediato si quedó
  // por encima del viewport o con un colchón de 2000 px si quedó por debajo.
  $effect(() => {
    if (!rootEl || !visibility) return;
    const rootElRef = rootEl;
    return visibility.observe(rootElRef, (isIntersecting, entry) => {
      if (isIntersecting) {
        // Visible: el LRU no debe expulsar esta página.
        protectPage(docId, page);
        void doRender();
        return;
      }
      if (viewer.zooming) return;
      const scrollRoot = document.getElementById("viewerArea");
      const viewportHeight = scrollRoot?.clientHeight ?? 0;
      if (entry.boundingClientRect.bottom < 0) {
        // Slot completamente por encima del viewport → liberar
        unprotectPage(docId, page);
        clearContent();
        return;
      }
      if (entry.boundingClientRect.top > viewportHeight + 2000) {
        // Slot muy por debajo → liberar
        unprotectPage(docId, page);
        clearContent();
      }
    });
  });

  // ── La capa de texto sigue al ajuste, también cuando cambia en caliente ──
  //
  // Al apagarla, el `{#if}` desmonta el contenedor, pero la instancia que pdf.js
  // llenó de `span` sigue viva apuntando a un nodo desprendido: sin este efecto
  // solo se liberaba si la página se volvía a pintar, así que apagar el ajuste en
  // un documento largo dejaba una capa colgando por cada página ya pintada.
  //
  // La única dependencia es el ajuste: todo lo demás se lee dentro de `untrack`
  // porque el efecto escribe ese mismo estado y se invalidaría a sí mismo.
  $effect(() => {
    const enabled = settings.textLayerEnabled;
    untrack(() => {
      if (!enabled) {
        if (textLayer) {
          textLayer.destroy();
          textLayer = null;
          textLayerKey = "";
          textLayerInSync = false;
        }
        return;
      }
      // Se acaba de encender: reconstruir sobre la página ya pintada para que el
      // texto sea seleccionable sin tener que hacer zoom.
      if (!hasContent || textLayerInSync || renderInFlight) return;
      const canvas = visibleCanvas === "a"
        ? canvasA
        : visibleCanvas === "b"
          ? canvasB
          : null;
      const doc = documents.items.get(docId);
      if (!canvas || !doc) return;
      void loadPdfDocument(docId, doc.path).then((pdf) => {
        if (canvas.isConnected) void buildTextLayer(pdf, canvas);
      });
    });
  });

  // ── Re-render al cambiar zoom o dimensiones, si está visible ────────
  // Oculta la capa de texto al primer cambio de geometría y programa el
  // re-render con un retardo escalonado según la distancia al centro del
  // viewport (`100 ms` hasta `400 ms`) para priorizar las páginas centrales.
  $effect(() => {
    void zoom;
    void dims.pageWidth;
    void viewer.zooming;
    void tabStatus;
    void viewer.renderBudgetFull;
    // Primer síntoma de geometría cambiada: ocultar la capa ya, sin esperar a que
    // el render termine (o empiece: con `zooming` el render se pospone).
    if (hasContent && lastRenderedKey !== renderKey()) textLayerInSync = false;
    if (viewer.zooming) return;
    if (!rootEl) return;
    const scrollRoot = document.getElementById("viewerArea");
    if (!scrollRoot) return;

    const rect = rootEl.getBoundingClientRect();
    const scrollRect = scrollRoot.getBoundingClientRect();
    // Incluye un margen vertical de 700 px para pre-renderizar páginas adyacentes.
    const nearVisible =
      rect.bottom > scrollRect.top - 700 &&
      rect.top < scrollRect.bottom + 700;

    if (nearVisible) {
      const centerDistance = Math.abs(
        (rect.top + rect.bottom) / 2 -
        (scrollRect.top + scrollRect.bottom) / 2,
      );
      renderTimer = window.setTimeout(() => {
        renderRaf = requestAnimationFrame(() => void doRender());
      }, 100 + Math.min(centerDistance * 0.06, 300));
    }
    return () => {
      clearTimeout(renderTimer);
      cancelAnimationFrame(renderRaf);
    };
  });

  // Limpieza integral al desmontar el slot: invalida renders en vuelo, cancela
  // tareas y temporizadores, destruye la capa de texto y libera ambos canvas.
  onDestroy(() => {
    renderSeq++;
    // Sin esto, `viewer.loadedPages` crecía sin límite al recorrer un documento
    // largo (la ventana monta y desmonta slots) e inflaba la estimación de
    // memoria que usa `enforceMemoryLimit`.
    unregisterLoaded(docId, page);
    unprotectPage(docId, page);
    activeRenderTask?.cancel();
    activeRenderTask = null;
    clearTimeout(cleanupTimer);
    clearTimeout(renderTimer);
    cancelAnimationFrame(renderRaf);
    textLayer?.destroy();
    textLayer = null;
    textLayerKey = "";
    textLayerInSync = false;
    if (canvasA) releaseCanvas(canvasA);
    if (canvasB) releaseCanvas(canvasB);
  });
</script>

<div
  class="page-slot"
  class:loaded={hasContent}
  class:current={current}
  bind:this={rootEl}
  data-page={page}
  role="img"
  aria-current={current ? "page" : undefined}
  aria-label={`Página ${page}${current ? " (actual)" : ""}`}
  style:width={`${dims.pageWidth}px`}
  style:height={`${pageHeight}px`}
  style:border-radius={`${radius}px`}
>
  <span class="page-marker" aria-hidden="true"></span>
  <span class="page-current-indicator" aria-hidden="true"></span>
  <canvas class="page-canvas" class:visible={visibleCanvas === "a"} bind:this={canvasA} aria-hidden="true"></canvas>
  <canvas class="page-canvas" class:visible={visibleCanvas === "b"} bind:this={canvasB} aria-hidden="true"></canvas>
  <!-- Con el zoom en marcha la geometría de los spans es la vieja y el subrayado
       de la selección se desplaza en diagonal hasta que el render reconstruye la
       capa: se oculta mientras dura el gesto. -->
  {#if settings.textLayerEnabled}
    <div
      class="page-text-layer textLayer"
      class:visible={hasContent && textLayerInSync}
      class:selectable={settings.textLayerSelectable}
      bind:this={textLayerEl}
      aria-hidden={settings.textLayerSelectable ? undefined : "true"}
    ></div>
  {/if}
</div>

<style>
  .page-slot {
    position: relative;
    overflow: visible;
    background: #ffffff;
    /* Solo la capa de texto es seleccionable: el hueco blanco (slot y canvas) no
       debe entrar nunca en la selección, ni al arrastrar entre páginas. */
    user-select: none;
    -webkit-user-select: none;
    /* El tamaño es explícito (width/height inline), así que no se necesita
       `contain-intrinsic-size`; `content-visibility` ya implica containment. */
    content-visibility: auto;
  }

  .page-slot:not(.loaded) {
    background: color-mix(in srgb, var(--bg-card) 52%, transparent);
    border: 1px dashed color-mix(in srgb, var(--border) 82%, transparent);
    box-shadow: none;
  }

  .page-slot.loaded { background: transparent; }

  .page-canvas {
    user-select: none;
    -webkit-user-select: none;
    position: absolute;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    display: block;
    max-width: 100%;
    max-height: 100%;
    width: auto;
    height: auto;
    object-fit: contain;
    background: #ffffff;
    border-radius: inherit;
    box-shadow: var(--shadow-page);
    opacity: 0;
  }

  .page-canvas.visible { opacity: 1; }

  /* La geometría de los spans la pone `pdf_viewer.css`; aquí solo se coloca el
     contenedor sobre el canvas y se deja que el texto sea seleccionable. */
  .page-text-layer {
    position: absolute;
    z-index: 2;
    /* Sin `selectable` la capa existe para buscar y para accesibilidad, pero no
       captura el ratón: el gesto sigue siendo de scroll. */
    pointer-events: none;
    user-select: none;
    opacity: 0;
    transition: opacity var(--animation-fast);
  }
  .page-text-layer.selectable {
    pointer-events: auto;
    user-select: text;
    -webkit-user-select: text;
    touch-action: auto;
  }

  .page-text-layer.selectable :global(span),
  .page-text-layer.selectable :global(br) {
    pointer-events: auto;
    user-select: text;
    -webkit-user-select: text;
  }

  .page-text-layer.selectable :global(span)::selection,
  .page-text-layer.selectable :global(br)::selection {
    background: var(--selection-bg, color-mix(in srgb, var(--accent) 34%, transparent));
    color: transparent;
  }
  .page-text-layer.visible { opacity: 1; }

  .page-slot::after {
    content: "";
    position: absolute;
    left: 50%;
    bottom: -8px;
    width: 24px;
    height: 2px;
    border-radius: 2px;
    background: color-mix(in srgb, var(--text-secondary) 25%, transparent);
    transform: translateX(-50%);
    transition: width var(--animation-fast), background var(--animation-fast);
  }

  .page-slot.current::after {
    width: 36px;
    background: var(--accent);
  }

  .page-current-indicator {
    position: absolute;
    top: 8px;
    bottom: 8px;
    left: -7px;
    width: 3px;
    border-radius: 3px;
    background: var(--accent);
    opacity: 0;
    transform: scaleY(0.72);
    transition: opacity var(--animation-fast), transform var(--animation-fast);
    pointer-events: none;
  }

  .page-slot.current .page-current-indicator {
    opacity: 1;
    transform: scaleY(1);
  }

  :global(.viewer-area.single-continuous) .page-slot::after {
    display: none;
  }

  :global(.viewer-area.single-continuous) .page-current-indicator {
    display: none;
  }

  .page-marker {
    display: none;
  }

  :global(.viewer-area.single-continuous) .page-marker {
    position: sticky;
    top: 14px;
    z-index: 5;
    display: block;
    width: 3px;
    height: min(19px, calc(100vh - 28px), max(0px, calc(100% - 24px)));
    margin-left: -10px;
    margin-bottom: max(0px, calc(24px - 100%));
    border-radius: 3px;
    background: var(--text-secondary);
    pointer-events: none;
  }

  :global(.viewer-area.single-continuous) .page-slot.current .page-marker {
    background: var(--accent);
  }

</style>
