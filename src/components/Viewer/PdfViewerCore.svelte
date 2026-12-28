<script lang="ts">
  /**
   * Núcleo interactivo del visor de documentos PDF.
   *
   * Orquesta el contenedor desplazable (`#viewerArea`), alterna entre rejilla
   * continua virtualizada (`ContinuousGrid`) y vista por pliegos (`SpreadView`),
   * y centraliza:
   * - El registro compartido de visibilidad (`PageVisibilityRegistry`) vía contexto.
   * - La medición reactiva de la proporción de página y del área útil (`ResizeObserver`).
   * - El cálculo de dimensiones (`computeDims`) y la ejecución de comandos de zoom
   *   y centrado mediante `ZoomController`.
   * - El desplazamiento inicial, programático y la detección de página actual y
   *   páginas visibles durante el scroll.
   */
  import { onDestroy, setContext, untrack } from "svelte";
  import { ZoomController } from "$lib/pdf/zoomController.svelte";
  import { PageVisibilityRegistry } from "$lib/pdf/pageVisibility.svelte";
  import ContinuousGrid from "./ContinuousGrid.svelte";
  import SpreadView from "./SpreadView.svelte";
  import ZoomOverlay from "./ZoomOverlay.svelte";
  import {
    viewer,
    computeDims,
    setVisiblePages,
    viewerCommands,
  } from "$lib/stores/viewer.svelte";
  import type { ScrollAlign } from "$lib/stores/viewer.svelte";
  import { getDocumentAspect, hasDocumentAspect } from "$lib/pdf/documentAspect.svelte";
  import { DEFAULT_ASPECT_RATIO } from "$lib/constants";
  import { getActiveTab, updateTabPage } from "$lib/stores/tabs.svelte";
  import { settings } from "$lib/stores/settings.svelte";
  import { documents } from "$lib/stores/documents.svelte";
  import { openDocument as loadPdfDocument } from "$lib/pdf/loader";
  import { getPageCached } from "$lib/pdf/renderPage";
  import {
    effectiveContinuousScroll,
    effectivePagesPerRow,
  } from "$lib/utils/documentView";
  import { scrollbar } from "$lib/actions";
  import { clamp } from "$lib/utils/colors";

  /** Elemento raíz desplazable del visor (`#viewerArea`). */
  let areaEl: HTMLDivElement | null = $state(null);
  /** Bloquea temporalmente la detección de página por scroll durante saltos programáticos. */
  let scrollLocked = false;
  /** Temporizador de respaldo para liberar `scrollLocked` si no se dispara `scrollend`. */
  let scrollLockTimer = 0;
  /** Identificador de `requestAnimationFrame` para agrupar eventos de scroll. */
  let scrollRaf = 0;
  /** ID de la pestaña para la que ya se ejecutó el posicionamiento inicial. */
  let initialScrollDoneFor = "";
  /** Temporizador que reciente la página tras redimensionar el contenedor. */
  let centerAnchorTimer = 0;
  /** Último token procesado del comando `viewerCommands.zoomToCenter`. */
  let lastZoomCommand = 0;
  /** Último token procesado del comando `viewerCommands.fitPreserveCenter`. */
  let lastFitCommand = 0;
  /** Relación ancho/alto usada para calcular dimensiones de página en el layout. */
  let pageAspectRatio = $state(DEFAULT_ASPECT_RATIO);
  /** ID del documento cuya proporción inicial ya fue sembrada en `pageAspectRatio`. */
  let aspectDocumentId = "";

  /** Pestaña activa actual. */
  const activeTab = $derived(getActiveTab());
  /** Documento correspondiente a la pestaña activa, o `null` si no existe. */
  const doc = $derived(activeTab ? documents.items.get(activeTab.docId) ?? null : null);
  /** Nivel de zoom porcentual vigente (`100` por defecto). */
  const zoom = $derived(activeTab?.zoom ?? 100);
  /** Número efectivo de páginas por fila según el documento y la configuración. */
  const pagesPerRow = $derived(effectivePagesPerRow(doc));
  /** Indica si el documento actual se presenta en scroll continuo o por pliegos. */
  const continuousLayout = $derived(effectiveContinuousScroll(doc));
  /** Indica si la vista actual es continua de una sola columna (activa marcadores laterales). */
  const singleColumnContinuous = $derived(continuousLayout && pagesPerRow === 1);
  /** Controlador que gestiona zoom con rueda, centrado y preservación del layout. */
  const zoomCtl = new ZoomController({ area: () => areaEl });

  /** Registro compartido de `IntersectionObserver` consumido por cada `PageSlot`. */
  const pageVisibility = new PageVisibilityRegistry();
  setContext<PageVisibilityRegistry>("pageVisibility", pageVisibility);

  // Conecta el registro de visibilidad al contenedor desplazable actual y lo
  // desconecta al desmontar o al cambiar la referencia de `areaEl`.
  $effect(() => {
    const area = areaEl;
    if (!area) return;
    pageVisibility.attach(area);
    return () => pageVisibility.detach();
  });

  // Actualiza `pageAspectRatio` al cambiar de documento o de página (cuando el
  // ajuste de tamaño uniforme está desactivado). Cancela escrituras obsoletas
  // mediante la bandera `cancelled` si el usuario navega antes de resolver la carga.
  $effect(() => {
    let cancelled = false;
    const currentDoc = doc;
    const pageNumber = settings.consistentPageSize ? 1 : (activeTab?.page ?? 1);
    if (!currentDoc) {
      pageAspectRatio = DEFAULT_ASPECT_RATIO;
      aspectDocumentId = "";
      return;
    }
    // Proporción medida al abrir el documento: se aplica al instante, sin
    // esperar a cargar una página, y se refresca sola cuando llega la medida.
    const preloaded = getDocumentAspect(currentDoc.id);
    if (aspectDocumentId !== currentDoc.id) {
      aspectDocumentId = currentDoc.id;
      pageAspectRatio = preloaded;
    } else if (pageNumber === 1) {
      pageAspectRatio = preloaded;
    }
    // La página 1 ya viene medida por el cargador: no hay nada que abrir.
    if (pageNumber === 1 && hasDocumentAspect(currentDoc.id)) return;
    void (async () => {
      try {
        const pdf = await loadPdfDocument(currentDoc.id, currentDoc.path);
        if (cancelled) return;
        // `getPageCached` y no `pdf.getPage`: el proxy queda en el caché
        // compartido (con su límite y su liberación) en vez de crear uno nuevo
        // por cada cambio de página que nadie vuelve a soltar.
        const page = await getPageCached(pdf, pageNumber, currentDoc.id);
        if (cancelled) return;
        const viewport = page.getViewport({ scale: 1 });
        pageAspectRatio = viewport.width / viewport.height;
      } catch (error) {
        if (!cancelled) console.error("[viewer] No se pudo medir el formato del documento", error);
      }
    })();
    return () => { cancelled = true; };
  });

  /**
   * Padding real del área de contenido, medido en el `ResizeObserver` que ya
   * existe. Se guarda aquí para que el manejador de scroll no tenga que llamar a
   * `getComputedStyle` en cada evento (el observador se dispara también cuando
   * cambia el padding porque observa la caja de contenido).
   */
  let areaPadding = { top: 0, bottom: 0, left: 0, right: 0 };

  // ── Medir el área de contenido ────────────────────────────────────
  // Observa cambios de tamaño y padding en `#viewerArea` para actualizar el
  // store `viewer` y, si `settings.recenterOnToggle` está activo, recentrar la
  // página actual tras 120 ms sin interferir con gestos de zoom o bloqueos de scroll.
  $effect(() => {
    if (!areaEl) return;
    const el = areaEl;

    let previousWidth = 0;
    let previousHeight = 0;
    let firstMeasure = true;

    /**
     * Lee el padding computado y calcula las dimensiones útiles del visor.
     *
     * Casos contemplados:
     * - Impone mínimos (`240px` ancho, `200px` alto) para evitar dimensiones
     *   degeneradas cuando la ventana o el panel lateral colapsan.
     * - Solo programa el recentrado si hubo un cambio real después de la
     *   primera medición y `settings.recenterOnToggle` está habilitado.
     * - Lee el estado de la pestaña y del zoom dentro de `untrack` al dispararse
     *   el temporizador para no re-ejecutar el efecto del observador.
     */
    function measure() {
      const styles = getComputedStyle(el);
      const pl = parseFloat(styles.paddingLeft) || 0;
      const pr = parseFloat(styles.paddingRight) || 0;
      const pt = parseFloat(styles.paddingTop) || 0;
      const pb = parseFloat(styles.paddingBottom) || 0;
      areaPadding = { top: pt, bottom: pb, left: pl, right: pr };
      const contentWidth = Math.max(240, el.clientWidth - pl - pr);
      const contentHeight = Math.max(200, el.clientHeight - pt - pb);
      const sizeChanged = !firstMeasure &&
        (contentWidth !== previousWidth || contentHeight !== previousHeight);
      previousWidth = contentWidth;
      previousHeight = contentHeight;
      firstMeasure = false;

      viewer.contentWidth = contentWidth;
      viewer.contentHeight = contentHeight;
      viewer.viewportPaddingTop = pt;

      if (!sizeChanged) return;
      if (!settings.recenterOnToggle) return;
      clearTimeout(centerAnchorTimer);
      centerAnchorTimer = window.setTimeout(() => {
        untrack(() => {
          const tab = getActiveTab();
          if (
            !areaEl ||
            !tab ||
            zoomCtl.isBusy ||
            viewer.zooming ||
            scrollLocked
          ) return;
          doScrollToPage(tab.page, false, "center");
        });
      }, 120);
    }

    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  });

  // ── Empujar dims al store cuando cambia algo relevante ────────────
  // Solo asigna `viewer.dims` cuando cambia realmente algún valor geométrico
  // para evitar invalidaciones reactivas innecesarias en los slots.
  $effect(() => {
    const dims = computeDims(
      zoom,
      pagesPerRow,
      settings.fitMode,
      viewer.contentWidth,
      viewer.contentHeight,
      pageAspectRatio,
    );
    if (
      dims.pageWidth !== viewer.dims.pageWidth ||
      dims.pageHeight !== viewer.dims.pageHeight ||
      dims.pagesPerRow !== viewer.dims.pagesPerRow
    ) {
      viewer.dims = dims;
    }
  });

  // Ejecuta cada comando `zoomToCenter` una sola vez validando su token monotónico.
  $effect(() => {
    const command = viewerCommands.zoomToCenter;
    if (!command || command.token === lastZoomCommand || !activeTab) return;
    lastZoomCommand = command.token;
    zoomCtl.command(command.zoom);
  });

  // Ejecuta cada comando `fitPreserveCenter` una sola vez validando su token.
  $effect(() => {
    const command = viewerCommands.fitPreserveCenter;
    if (!command || command.token === lastFitCommand) return;
    lastFitCommand = command.token;
    zoomCtl.preserveLayout();
  });

  // Cancela cualquier animación de zoom y reinicia el scroll inicial al cambiar de pestaña.
  $effect(() => {
    void activeTab?.id;
    zoomCtl.cancel();
    initialScrollDoneFor = "";
  });

  // ── Scroll inicial al cambiar de pestaña ──────────────────────────
  $effect(() => {
    // Deps
    void viewer.dims.pageHeight;
    void viewer.dims.pageWidth;
    if (!activeTab || !areaEl) return;
    if (viewer.contentWidth <= 0) return;
    if (initialScrollDoneFor === activeTab.id) return;

    initialScrollDoneFor = activeTab.id;
    // Doble rAF: garantiza que el ResizeObserver ya disparó y los slots
    // tienen su tamaño final antes de posicionar el scroll.
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        if (!areaEl || !activeTab) return;
        doScrollToPage(activeTab.page, false);
      }),
    );
  });

  // ── Scroll programático solicitado por otros componentes ──────────
  $effect(() => {
    const target = viewer.scrollTarget;
    if (!target || !areaEl) return;
    viewer.scrollTarget = null;
    doScrollToPage(target.page, target.smooth, target.align);
  });

  /**
   * Desplaza el contenedor `#viewerArea` hasta la página indicada en modo continuo.
   *
   * Acota el número de página al rango válido, calcula la posición destino usando
   * la caja real del slot (o la geometría teórica de la rejilla si la virtualización
   * aún no le dio caja) y corrige posibles desfasajes tras el montaje o el fin
   * del desplazamiento suave.
   *
   * @param page Número de página objetivo (base 1).
   * @param smooth Indica si el desplazamiento debe animarse (`"smooth"`) o ser instantáneo.
   * @param align Alineación vertical solicitada dentro del área útil (`"top"` por defecto o `"center"`).
   *
   * Casos contemplados y límite:
   * - Si no hay contenedor o documento, retorna sin hacer nada.
   * - Si el controlador de zoom está ocupado, lo asienta primero (`settle(true)`).
   * - En vista por pliegos (`!continuousLayout`), libera `scrollLocked` y retorna
   *   porque `SpreadView` responde directamente a `activeTab.page`.
   * - Si una página es más alta que el área útil y se pide `align === "top"`,
   *   ignora el padding superior para aprovechar toda la altura visible.
   * - Durante el desplazamiento bloquea la detección automática de página por
   *   scroll (`scrollLocked`) y usa `scrollend` más un temporizador de respaldo
   *   de 800 ms para garantizar el desbloqueo.
   */
  function doScrollToPage(page: number, smooth: boolean, align: ScrollAlign = "top") {
    if (!areaEl || !doc) return;
    if (zoomCtl.isBusy) zoomCtl.settle(true);
    const upper = doc.pages > 0 ? doc.pages : Number.POSITIVE_INFINITY;
    const target = clamp(page, 1, upper);
    // SpreadView renderiza exactamente un conjunto horizontal a la vez y sigue
    // directamente a `activeTab.page`, así que aplicar aquí el cálculo de filas
    // de la rejilla continua desplazaría el contenedor vacío hacia la primera fila.
    if (!continuousLayout) {
      scrollLocked = false;
      return;
    }
    const pageSlot = areaEl.querySelector<HTMLElement>(`[data-page="${target}"]`);
    const areaRect = areaEl.getBoundingClientRect();
    const { top: paddingTop, bottom: paddingBottom, left: paddingLeft, right: paddingRight } =
      areaPadding;
    const contentWidth = Math.max(0, areaEl.clientWidth - paddingLeft - paddingRight);
    const contentHeight = Math.max(0, areaEl.clientHeight - paddingTop - paddingBottom);
    const slotRect = pageSlot?.getBoundingClientRect() ?? null;
    // Con `content-visibility: auto` el slot puede no tener caja todavía:
    // en ese caso calculamos la posición a partir de la rejilla.
    const usableRect =
      slotRect && slotRect.height > 0 && slotRect.width > 0 ? slotRect : null;
    const oversizedPage = usableRect
      ? usableRect.height > contentHeight
      : viewer.dims.pageHeight > contentHeight;
    const topBoundary = align === "top" && oversizedPage ? 0 : paddingTop;
    const centeredTop =
      align === "center" && usableRect ? (contentHeight - usableRect.height) / 2 : 0;
    const targetTop = usableRect
      ? areaEl.scrollTop + usableRect.top - areaRect.top - topBoundary - centeredTop
      : Math.floor((target - 1) / viewer.dims.pagesPerRow) *
        (viewer.dims.pageHeight + viewer.dims.gap);
    const targetLeft = usableRect
      ? areaEl.scrollLeft + usableRect.left - areaRect.left - paddingLeft -
        (contentWidth - usableRect.width) / 2
      : areaEl.scrollLeft;

    /**
     * Reajusta de forma instantánea el scroll usando la caja real ya montada del
     * slot destino, acotando los valores mínimos a `0`.
     */
    const settleTargetPosition = () => {
      if (!areaEl) return;
      const currentSlot = areaEl.querySelector<HTMLElement>(`[data-page="${target}"]`);
      if (!currentSlot) return;
      const currentAreaRect = areaEl.getBoundingClientRect();
      const currentSlotRect = currentSlot.getBoundingClientRect();
      if (currentSlotRect.height <= 0 || currentSlotRect.width <= 0) return;
      const currentContentHeight = Math.max(
        0,
        areaEl.clientHeight - areaPadding.top - areaPadding.bottom,
      );
      const currentContentWidth = Math.max(
        0,
        areaEl.clientWidth - areaPadding.left - areaPadding.right,
      );
      const currentOversizedPage = currentSlotRect.height > currentContentHeight;
      const currentTopBoundary =
        align === "top" && currentOversizedPage ? 0 : areaPadding.top;
      const currentCenteredTop =
        align === "center"
          ? (currentContentHeight - currentSlotRect.height) / 2
          : 0;
      const correctedTop =
        areaEl.scrollTop +
        currentSlotRect.top -
        currentAreaRect.top -
        currentTopBoundary -
        currentCenteredTop;
      const correctedLeft =
        areaEl.scrollLeft +
        currentSlotRect.left -
        currentAreaRect.left -
        areaPadding.left -
        (currentContentWidth - currentSlotRect.width) / 2;
      areaEl.scrollTo({
        top: Math.max(0, correctedTop),
        left: Math.max(0, correctedLeft),
        behavior: "instant",
      });
    };

    scrollLocked = true;
    clearTimeout(scrollLockTimer);

    /**
     * Programa la corrección final tras dos frames de animación para dar tiempo
     * a que los slots virtualizados recién montados estabilicen su geometría.
     */
    const settleAfterMount = () => {
      requestAnimationFrame(() => {
        requestAnimationFrame(() => {
          if (areaEl && activeTab && !scrollLocked) {
            // La posición inicial puede quedar desfasada por la virtualización
            // o por el desplazamiento suave. Se corrige al terminar usando la
            // caja real del destino, sin quitar la animación.
            settleTargetPosition();
          }
        });
      });
    };

    if (smooth) {
      areaEl.scrollTo({ top: targetTop, left: targetLeft, behavior: "smooth" });
      /**
       * Libera el bloqueo de scroll al concluir el desplazamiento suave (o al
       * vencer el respaldo de 800 ms), recalcula las páginas visibles y corrige
       * el posicionamiento final.
       */
      const unlock = () => {
        scrollLocked = false;
        clearTimeout(scrollLockTimer);
        // La ventana de páginas montadas depende de las páginas visibles: tras
        // un salto programático hay que recalcularlas o el destino queda hueco.
        updateCurrentPageFromScroll();
        settleAfterMount();
      };
      if ("onscrollend" in areaEl) {
        areaEl.addEventListener("scrollend", unlock, { once: true });
      }
      scrollLockTimer = window.setTimeout(unlock, 800);
    } else {
      areaEl.scrollTo({ top: targetTop, left: targetLeft, behavior: "instant" });
      requestAnimationFrame(() => {
        scrollLocked = false;
        updateCurrentPageFromScroll();
        settleAfterMount();
      });
    }
  }

  // ── Detección de página actual por scroll ─────────────────────────
  /**
   * Manejador del evento `scroll` del área principal con agrupamiento por `requestAnimationFrame`.
   *
   * Casos límite:
   * - Descarta invocaciones adicionales mientras ya hay un frame pendiente (`scrollRaf`).
   * - Omite el recálculo si un salto programático o un asentamiento de zoom está en curso.
   */
  function handleScroll() {
    if (scrollRaf) return;
    scrollRaf = requestAnimationFrame(() => {
      scrollRaf = 0;
      if (scrollLocked || zoomCtl.isSettling) return;
      updateCurrentPageFromScroll();
    });
  }

  /**
   * Determina la página más cercana al centro del viewport, actualiza el estado
   * de los extremos de scroll y sincroniza la ventana de páginas visibles.
   *
   * Casos contemplados y límite:
   * - Actualiza siempre `viewer.scrollAtTop` y `viewer.scrollAtBottom` (con
   *   tolerancia de `1px`) si `areaEl` existe, incluso antes de las guardias.
   * - No altera la página activa durante operaciones de zoom, bloqueo de scroll
   *   o fuera de modo continuo.
   * - En columna única (`pagesPerRow === 1`) usa un cálculo O(1) por altura de fila.
   * - En múltiples columnas mide la distancia euclídea al cuadrado desde el centro
   *   del viewport hasta cada slot montado en las tres filas centrales (`centerRow ± 1`).
   */
  function updateCurrentPageFromScroll() {
    if (areaEl) {
      // Extremos del scroll: deshabilitan los botones arriba/abajo.
      viewer.scrollAtTop = areaEl.scrollTop <= 1;
      viewer.scrollAtBottom =
        areaEl.scrollTop + areaEl.clientHeight >= areaEl.scrollHeight - 1;
    }
    if (
      zoomCtl.isBusy ||
      zoomCtl.isSettling ||
      viewer.zooming ||
      scrollLocked ||
      !areaEl ||
      !activeTab ||
      !doc ||
      !continuousLayout
    ) return;
    const dims = viewer.dims;
    const paddingTop = areaPadding.top;
    const paddingBottom = areaPadding.bottom;
    const rowHeight = dims.pageHeight + dims.gap;
    const totalRows = Math.ceil(doc.pages / dims.pagesPerRow);
    const usableHeight = areaEl.clientHeight - paddingTop - paddingBottom;
    // El centro del viewport en coordenadas de scroll.
    const gridY = areaEl.scrollTop + areaEl.clientHeight / 2;
    const centerRow = clamp(
      Math.round((gridY - paddingTop - dims.pageHeight / 2) / rowHeight),
      0,
      Math.max(0, totalRows - 1),
    );

    if (dims.pagesPerRow === 1) {
      const upper = doc.pages > 0 ? doc.pages : Number.POSITIVE_INFINITY;
      const current = clamp(centerRow + 1, 1, upper);
      if (current !== activeTab.page) {
        updateTabPage(activeTab.id, current, activeTab.zoom);
      }
      // Reporta todas las filas que intersectan verticalmente con el viewport.
      updateVisiblePagesFromRows(
        Math.max(0, Math.floor((areaEl.scrollTop - paddingTop) / rowHeight)),
        Math.min(
          totalRows - 1,
          Math.floor((areaEl.scrollTop - paddingTop + areaEl.clientHeight) / rowHeight),
        ),
      );
      return;
    }

    const rowFrom = Math.max(0, centerRow - 1);
    const rowTo = Math.min(totalRows - 1, centerRow + 1);
    const areaRect = areaEl.getBoundingClientRect();
    const viewportCenterX = areaRect.left + areaEl.clientWidth / 2;
    const viewportCenterY = areaRect.top + paddingTop + usableHeight / 2;
    let nearestPage = activeTab.page;
    let nearestDistance = Number.POSITIVE_INFINITY;

    // Compara distancias al cuadrado (evita `Math.sqrt`) en las filas vecinas al centro.
    for (let row = rowFrom; row <= rowTo; row++) {
      const base = row * dims.pagesPerRow + 1;
      for (let col = 0; col < dims.pagesPerRow; col++) {
        const pageNumber = base + col;
        if (pageNumber > doc.pages) break;
        const slot = areaEl.querySelector<HTMLElement>(`[data-page="${pageNumber}"]`);
        if (!slot) continue;
        const rect = slot.getBoundingClientRect();
        const dx = rect.left + rect.width / 2 - viewportCenterX;
        const dy = rect.top + rect.height / 2 - viewportCenterY;
        const distance = dx * dx + dy * dy;
        if (distance < nearestDistance) {
          nearestDistance = distance;
          nearestPage = pageNumber;
        }
      }
    }

    const upper = doc.pages > 0 ? doc.pages : Number.POSITIVE_INFINITY;
    const current = clamp(nearestPage, 1, upper);
    if (current !== activeTab.page) {
      updateTabPage(activeTab.id, current, activeTab.zoom);
    }
    updateVisiblePagesFromRows(rowFrom, rowTo);
  }

  /**
   * Construye el conjunto de números de página comprendidos entre dos filas
   * inclusivas y lo publica en el store `viewer` para la virtualización.
   *
   * @param firstRow Índice de fila inicial (base 0).
   * @param lastRow Índice de fila final inclusivo (base 0).
   *
   * Casos límite:
   * - Si no hay documento activo, retorna sin modificar el store.
   * - Detiene la iteración al superar `doc.pages` en la última fila parcial.
   */
  function updateVisiblePagesFromRows(firstRow: number, lastRow: number): void {
    if (!doc) return;
    const visible = new Set<number>();
    const perRow = viewer.dims.pagesPerRow;
    for (let row = firstRow; row <= lastRow; row++) {
      for (let col = 0; col < perRow; col++) {
        const page = row * perRow + col + 1;
        if (page > doc.pages) break;
        visible.add(page);
      }
    }
    setVisiblePages(doc.id, visible);
  }

  // ── Zoom con Ctrl + rueda ─────────────────────────────────────────
  /**
   * Delega eventos de rueda al controlador de zoom y cancela el scroll nativo
   * cuando el gesto corresponde a un zoom (por ejemplo, `Ctrl`/pellizco + rueda).
   *
   * @param e Evento `WheelEvent` disparado sobre `#viewerArea`.
   */
  function handleWheel(e: WheelEvent) {
    if (zoomCtl.handleWheel(e)) e.preventDefault();
  }

  // Libera el controlador de zoom y cancela temporizadores/frames pendientes al desmontar.
  onDestroy(() => {
    zoomCtl.destroy();
    clearTimeout(scrollLockTimer);
    clearTimeout(centerAnchorTimer);
    if (scrollRaf) cancelAnimationFrame(scrollRaf);
  });
</script>

<section class="viewer-wrap">
  <div
    class="viewer-area custom-scroll"
    class:continuous={continuousLayout}
    class:single-continuous={singleColumnContinuous}
    class:wheel-zooming={viewer.zooming}
    id="viewerArea"
    bind:this={areaEl}
    use:scrollbar={{ always: settings.scrollbarMode === "always" }}
    onscroll={handleScroll}
    onwheel={handleWheel}
    tabindex="-1"
    aria-label="Área del documento"
  >
    {#if doc && activeTab}
      {#if continuousLayout}
        <ContinuousGrid {doc} />
      {:else}
        <SpreadView {doc} />
      {/if}
    {:else}
      <div class="empty-state">
        <h2>Ninguna pestaña activa</h2>
        <p>
          Abre un documento desde la barra de documentos o usa la búsqueda.
          Las pestañas hibernadas se restauran al seleccionarlas.
        </p>
      </div>
    {/if}
  </div>

  <ZoomOverlay />
</section>

<style>
  .viewer-wrap {
    flex: 1;
    min-width: 0;
    position: relative;
    display: flex;
    flex-direction: column;
    background: var(--bg-content);
  }

  .viewer-area {
    flex: 1;
    overflow: auto;
    padding: calc(var(--titlebar-offset) + 10px) 28px 98px;
    padding-left: calc(var(--content-left, 0px) + 28px);
    padding-right: calc(var(--content-right, 0px) + 28px);
    outline: none;
    overscroll-behavior: contain;
    scroll-behavior: auto !important;
    transition:
      padding-left var(--animation-normal),
      padding-right var(--animation-normal);
  }

  .viewer-area.wheel-zooming :global(.page-slot),
  .viewer-area.wheel-zooming :global(canvas) {
    transition: none !important;
    scroll-behavior: auto !important;
  }

  .viewer-area.wheel-zooming :global(.page-canvas) {
    image-rendering: pixelated;
  }

  .empty-state {
    width: min(620px, 100%);
    margin: 6vh auto 0;
    border: 1px solid var(--border);
    background: var(--bg-card);
    border-radius: 26px;
    padding: 30px;
    box-shadow: var(--shadow);
  }

  .empty-state h2 {
    margin: 0 0 8px;
    font-size: 24px;
    letter-spacing: -0.03em;
  }

  .empty-state p {
    margin: 0;
    color: var(--text-secondary);
    line-height: 1.6;
  }
</style>
