<script lang="ts">
  /**
   * Adaptador de vista para documentos PDF dentro del registro de módulos.
   *
   * Mantiene la firma común `{ doc, tab }` exigida por `ModuleView` en
   * `Viewer.svelte` y delega toda la lógica de renderizado, navegación y zoom
   * a `PdfViewerCore`, que consume directamente la pestaña y el documento activos
   * desde los stores reactivos.
   */
  import type { DocumentRecord, Tab } from "$lib/types";
  import PdfViewerCore from "./PdfViewerCore.svelte";

  /** Props requeridas por el contrato de módulo; se reciben sin usarse porque el núcleo lee los stores globales. */
  let { doc: _doc, tab: _tab }: { doc: DocumentRecord; tab: Tab } = $props();
</script>

<PdfViewerCore />
