<script lang="ts">
  /**
   * Rejilla continua virtualizada de páginas PDF.
   *
   * Calcula una ventana de filas alrededor de las páginas visibles registradas
   * en el store `viewer` (más un margen `PAGE_WINDOW_MARGIN_ROWS`) y solo monta
   * los componentes `PageSlot` incluidos en esa ventana. El espacio de las filas
   * fuera de rango se reserva mediante espaciadores superior e inferior para
   * mantener intacta la altura total y la posición del scroll en documentos largos.
   */
  import type { DocumentRecord } from "$lib/types";
  import PageSlot from "./PageSlot.svelte";
  import { viewer } from "$lib/stores/viewer.svelte";
  import { getActiveTab } from "$lib/stores/tabs.svelte";
  import {
    PAGE_WINDOW_MARGIN_ROWS,
    pageWindow,
    pageWindowSpacers,
  } from "$lib/utils/pageWindow";

  /** Documento PDF activo cuyas páginas se representan en la rejilla. */
  let { doc }: { doc: DocumentRecord } = $props();

  /** Pestaña activa actual para determinar la página resaltada y el fallback de la ventana. */
  const activeTab = $derived(getActiveTab());

  /**
   * Solo se montan las páginas de la ventana visible. Montar una por página
   * (900 en un libro) son 900 componentes con sus efectos, dos canvas y su
   * suscripción al registro de visibilidad cada uno.
   *
   * Casos límite:
   * - Filtra `viewer.visiblePages` por el prefijo `${doc.id}:` para ignorar
   *   claves residuales de otros documentos abiertos o recién cambiados.
   * - Descarta números de página no enteros o `<= 0`.
   * - Si no hay páginas visibles registradas (por ejemplo, al montar o tras un
   *   salto rápido), usa `activeTab?.page ?? 1` como ancla inicial.
   */
  const window = $derived.by(() => {
    const prefix = `${doc.id}:`;
    // Extrae los números de página válidos pertenecientes exclusivamente a este documento.
    const visible = [...viewer.visiblePages]
      .filter((key) => key.startsWith(prefix))
      .map((key) => Number(key.slice(prefix.length)))
      .filter((page) => Number.isInteger(page) && page > 0);
    // Usa la página activa (o 1 si no hay pestaña) cuando todavía no se reportan visibles.
    const fallback = activeTab?.page ?? 1;
    const first = visible.length ? Math.min(...visible) : fallback;
    const last = visible.length ? Math.max(...visible) : fallback;
    return pageWindow(
      first,
      last,
      viewer.dims.pagesPerRow,
      doc.pages,
      PAGE_WINDOW_MARGIN_ROWS,
    );
  });

  /**
   * Lista ordenada de números de página que deben permanecer montados dentro de
   * la ventana calculada (`window.firstPage` .. `window.lastPage`).
   */
  const mountedPages = $derived.by(() => {
    const result: number[] = [];
    for (let page = window.firstPage; page <= window.lastPage; page++) result.push(page);
    return result;
  });

  /**
   * Alturas en píxeles de los espaciadores superior e inferior que compensan
   * las filas no montadas para preservar el tamaño total del área desplazable.
   */
  const spacers = $derived(
    pageWindowSpacers(
      window.firstRow,
      window.lastRow,
      doc.pages,
      viewer.dims.pagesPerRow,
      viewer.dims.pageHeight,
      viewer.dims.gap,
    ),
  );
</script>

<div
  class="continuous-grid"
  style:--gap={`${viewer.dims.gap}px`}
  style:grid-template-columns={`repeat(${viewer.dims.pagesPerRow}, ${viewer.dims.pageWidth}px)`}
>
  {#if spacers.top > 0}
    <div class="row-spacer" style:height={`${spacers.top}px`} aria-hidden="true"></div>
  {/if}
  {#each mountedPages as p (`${doc.id}:${p}`)}
    <PageSlot page={p} docId={doc.id} current={p === activeTab?.page} />
  {/each}
  {#if spacers.bottom > 0}
    <div class="row-spacer" style:height={`${spacers.bottom}px`} aria-hidden="true"></div>
  {/if}
</div>

<style>
  .row-spacer {
    grid-column: 1 / -1;
    pointer-events: none;
  }

  .continuous-grid {
    display: grid;
    gap: var(--gap);
    justify-content: center;
    align-items: start;
    width: max-content;
    min-width: 100%;
    margin: 0 auto;
  }
</style>
