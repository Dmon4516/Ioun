
<script lang="ts">
  /**
   * @module OutlinePanel
   * Panel del inspector que construye y renderiza de forma recursiva el índice
   * (outline) del documento PDF activo.
   *
   * Calcula y ajusta automáticamente `--inspector-outline-width` midiendo el texto
   * real de cada fila visible con las fuentes cargadas, respetando un mínimo
   * compacto y un máximo proporcional al ancho de la ventana.
   */
  import type { DocumentRecord } from "$lib/types";
  import type { OutlineNode } from "$lib/pdf/outline";
  import { buildOutline } from "$lib/pdf/outline";
  import { openDocument } from "$lib/pdf/loader";
  import { requestScrollToPage } from "$lib/stores/viewerCommands.svelte";
  import { nextTick } from "$lib/utils/dom";
  import OutlineNodeComponent from "./OutlineNode.svelte";

  let { doc }: { doc: DocumentRecord } = $props();

  // El store reemplaza el objeto del documento en cada zoom o cambio de página.
  // Con `$derived` estas claves solo cambian cuando cambia el valor, así que
  // volver a hacer zoom no vuelve a construir el índice.
  const docId = $derived(doc.id);
  const docPath = $derived(doc.path);

  let tree = $state<OutlineNode[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let listEl: HTMLDivElement | null = $state(null);
  let destroyed = false;

  // El ancho del panel se adapta al título más largo del índice cargado.
  const OUTLINE_MIN_WIDTH = 324;
  const OUTLINE_WIDTH_RATIO = 0.9;
  const PANEL_CHROME = 10 + 14 + 1; // padding de la fila, del panel y borde

  /**
   * Escribe la variable CSS global que controla el ancho del inspector en modo índice.
   *
   * @param value Valor CSS válido (por ejemplo `"420px"`).
   */
  function setOutlineWidth(value: string): void {
    document.body.style.setProperty("--inspector-outline-width", value);
  }

  /**
   * Calcula el ancho mínimo compacto del panel de índice acotado por la ventana.
   *
   * @returns Ancho en píxeles redondeado, nunca mayor que `OUTLINE_WIDTH_RATIO` del viewport.
   */
  function compactOutlineWidth(): number {
    const max = window.innerWidth * OUTLINE_WIDTH_RATIO;
    return Math.round(Math.min(OUTLINE_MIN_WIDTH, max));
  }

  /**
   * Mide el ancho necesario en píxeles para mostrar sin truncamiento el título más
   * largo de las filas actualmente renderizadas en el índice.
   *
   * @returns Ancho requerido en píxeles, o `0` si aún no hay filas medibles.
   *
   * Casos contemplados:
   * - Usa un `span` sonda fuera de pantalla para replicar tipografía exacta
   *   (`fontFamily`, `fontSize`, `fontWeight`, `letterSpacing`) sin alterar el layout.
   * - Considera la sangría real de cada fila (`title.left - panelLeft`), el ancho
   *   del indicador de página (si existe) y el cromo del panel (`PANEL_CHROME`).
   * - Filtra filas sin elemento `.title` o sin texto.
   * - Siempre elimina la sonda del DOM antes de retornar.
   */
  function requiredOutlineWidth(): number {
    const list = listEl;
    const panel = document.getElementById("inspectorEl");
    const rows = list?.querySelectorAll<HTMLElement>(".outline-row") ?? [];
    const panelLeft = panel?.getBoundingClientRect().left ?? 0;

    // Sonda oculta fuera de pantalla para medir la anchura intrínseca sin afectar al flujo.
    const probe = document.createElement("span");
    probe.style.cssText =
      "position:absolute;top:-9999px;left:-9999px;visibility:hidden;white-space:pre;width:max-content;pointer-events:none;";
    document.body.appendChild(probe);

    let required = 0;
    for (const row of rows) {
      const title = row.querySelector<HTMLElement>(".title");
      const label = title?.textContent ?? "";
      if (!title || !label) continue;
      // Copia la tipografía computada para que la medición coincida con negritas y niveles.
      const styles = getComputedStyle(title);
      probe.style.fontFamily = styles.fontFamily;
      probe.style.fontSize = styles.fontSize;
      probe.style.fontWeight = styles.fontWeight;
      probe.style.letterSpacing = styles.letterSpacing;
      probe.textContent = label;
      const page = row.querySelector<HTMLElement>(".page");
      // Reserva 6px de separación extra cuando la fila muestra etiqueta de página.
      const pageWidth = page ? page.getBoundingClientRect().width + 6 : 0;
      required = Math.max(
        required,
        title.getBoundingClientRect().left -
          panelLeft +
          probe.getBoundingClientRect().width +
          pageWidth +
          PANEL_CHROME,
      );
    }
    probe.remove();
    return required;
  }

  /**
   * Aplica el ancho óptimo del panel de índice acotándolo entre el mínimo compacto
   * y el máximo permitido respecto al ancho de la ventana.
   *
   * Casos límite:
   * - Componente ya desmontado (`destroyed`): aborta para no reescribir la variable CSS.
   * - Sin filas medibles (`required <= 0`): aplica directamente `compactOutlineWidth()`.
   */
  function applyOutlineWidth(): void {
    if (destroyed) return;
    const required = requiredOutlineWidth();
    const max = window.innerWidth * OUTLINE_WIDTH_RATIO;
    if (required <= 0) {
      setOutlineWidth(`${compactOutlineWidth()}px`);
      return;
    }
    const width = Math.round(Math.min(Math.max(required, compactOutlineWidth()), max));
    setOutlineWidth(`${width}px`);
  }

  // Recalcula el ancho tras pintar el árbol cuando finaliza la carga del índice.
  $effect(() => {
    void tree;
    if (loading) return;
    void nextTick().then(applyOutlineWidth);
  });

  // Observa expansiones/colapsos del DOM, redimensionados y carga de fuentes web.
  $effect(() => {
    const list = listEl;
    if (!list) {
      applyOutlineWidth();
      return;
    }
    let alive = true;
    const observer = new MutationObserver(() => applyOutlineWidth());
    observer.observe(list, { childList: true, subtree: true });
    /**
     * Reajusta el ancho del índice al cambiar el tamaño horizontal de la ventana.
     */
    const onResize = () => applyOutlineWidth();
    window.addEventListener("resize", onResize);
    // Vuelve a medir cuando las fuentes terminan de cargarse para evitar cortes tardíos.
    void document.fonts?.ready.then(() => {
      if (alive) applyOutlineWidth();
    });
    return () => {
      alive = false;
      observer.disconnect();
      window.removeEventListener("resize", onResize);
    };
  });

  // Limpia la variable CSS global y evita actualizaciones tardías al desmontar el panel.
  $effect(() => {
    return () => {
      destroyed = true;
      document.body.style.removeProperty("--inspector-outline-width");
    };
  });

  // Carga y construye el árbol de índice cuando cambian el `id` o la ruta del documento.
  $effect(() => {
    const id = docId;
    const path = docPath;
    // Bandera de cancelación para descartar promesas si cambia el documento o se desmonta.
    let cancelled = false;
    loading = true;
    error = null;
    tree = [];
    void (async () => {
      try {
        const pdf = await openDocument(id, path);
        if (!pdf || cancelled) return;
        const outline = await buildOutline(pdf);
        if (cancelled) return;
        tree = outline;
      } catch (err) {
        if (!cancelled) error = err instanceof Error ? err.message : String(err);
      } finally {
        if (!cancelled) loading = false;
      }
    })();
    return () => { cancelled = true; };
  });

  /**
   * Solicita al visor desplazarse suavemente a la página destino del nodo seleccionado.
   *
   * @param page Número de página destino (base 1) o `null` si el nodo carece de destino.
   *
   * Casos límite:
   * - Si `page` es `null` o `0`, no realiza ninguna navegación.
   */
  function goTo(page: number | null) {
    if (!page) return;
    requestScrollToPage(page, true);
  }
</script>

<div class="panel-title">Índice</div>

{#if loading}
  <div class="hint">Cargando índice…</div>
{:else if error}
  <div class="hint">Error: {error}</div>
{:else if tree.length === 0}
  <div class="hint">Este documento no tiene índice.</div>
{:else}
  <div class="outline-list" bind:this={listEl}>
    {#each tree as node, i (i)}
      <OutlineNodeComponent {node} level={1} onNavigate={goTo} />
    {/each}
  </div>
{/if}

<style>
  .panel-title { font-size: 17px; font-weight: 700; letter-spacing: -0.02em; margin: 2px 0 14px; }
  .hint { color: var(--text-secondary); font-size: 13px; padding: 4px 0; }
  .outline-list { display: grid; gap: 2px; }
</style>
