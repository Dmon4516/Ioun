<script lang="ts">
  /**
   * Indicador flotante del número de página actual.
   *
   * Responde al modo configurado en `settings.pageIndicatorMode` (`never`,
   * `always` o transitorio al cambiar de página dentro del mismo documento) y
   * respeta el formato `settings.pageIndicatorFormat` (solo número o etiqueta
   * `"Página N"`). Se anuncia de forma accesible mediante `aria-live="polite"`.
   */
  import { getActiveTab } from "$lib/stores/tabs.svelte";
  import { documents } from "$lib/stores/documents.svelte";
  import { settings } from "$lib/stores/settings.svelte";

  /** Controla la visibilidad actual de la píldora flotante. */
  let visible = $state(false);
  /** Identificador del temporizador de ocultación automática en modo transitorio. */
  let indicatorTimer = 0;
  /** Último documento observado para distinguir un cambio de página de un cambio de pestaña. */
  let lastDocId = "";
  /** Último número de página observado para detectar transiciones reales. */
  let lastPage = 0;

  /** Pestaña activa actual. */
  const activeTab = $derived(getActiveTab());
  /** Documento asociado a la pestaña activa, o `null` si no existe. */
  const doc = $derived(activeTab ? documents.items.get(activeTab.docId) ?? null : null);

  // Efecto reactivo que actualiza la visibilidad del indicador según el modo
  // configurado y si hubo cambio de página dentro del mismo documento.
  // Casos contemplados:
  // - Sin documento activo o modo "never": oculta inmediatamente y cancela temporizadores.
  // - Modo "always": permanece visible mientras haya un documento activo.
  // - Modo transitorio: solo se muestra cuando `docId === lastDocId` y `page !== lastPage`
  //   (evita parpadear al abrir o cambiar de pestaña) y se oculta tras 1100 ms.
  $effect(() => {
    const docId = activeTab?.docId ?? "";
    const page = activeTab?.page ?? 0;
    const mode = settings.pageIndicatorMode;
    const pageChanged = docId === lastDocId && page !== lastPage;
    lastDocId = docId;
    lastPage = page;

    // Cancela cualquier ocultación pendiente antes de aplicar el nuevo estado.
    clearTimeout(indicatorTimer);
    indicatorTimer = 0;
    if (!docId || mode === "never") {
      visible = false;
    } else if (mode === "always") {
      visible = true;
    } else if (pageChanged) {
      visible = true;
      indicatorTimer = window.setTimeout(() => {
        visible = false;
        indicatorTimer = 0;
      }, 1100);
    } else {
      visible = false;
    }

  });

  // Limpia el temporizador pendiente si el componente se desmonta antes de vencer.
  $effect(() => () => clearTimeout(indicatorTimer));
</script>

{#if visible && activeTab && doc}
  <div
    class="page-indicator"
    aria-live="polite"
    aria-atomic="true"
  >
    {settings.pageIndicatorFormat === "page" ? `Página ${activeTab.page}` : activeTab.page}
  </div>
{/if}

<style>
  .page-indicator {
    position: fixed;
    top: calc(var(--titlebar-offset, 0px) + 12px);
    left: 50%;
    transform: translateX(-50%);
    z-index: 89;
    padding: 7px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius-bar);
    background: var(--custom-bar-frosted, var(--bg-titlebar));
    color: var(--text-primary);
    box-shadow: var(--shadow);
    backdrop-filter: blur(16px);
    font-size: 12px;
    font-weight: 650;
    font-variant-numeric: tabular-nums;
    pointer-events: none;
    user-select: none;
  }

  :global(body.opaque-surfaces) .page-indicator {
    background: var(--custom-bar-opaque, var(--opaque-panel));
    backdrop-filter: none;
  }
</style>
