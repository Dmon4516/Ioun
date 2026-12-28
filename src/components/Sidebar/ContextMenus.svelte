<script lang="ts">
  /**
   * Menú contextual ligero y autocontenido para acciones de la barra lateral.
   *
   * Se monta en el documento al mostrarse y se destruye al cerrarse. Atrapa el foco
   * mediante `focusTrap`, se cierra al hacer clic fuera (`clickOutside`) y ajusta su
   * posición automáticamente para permanecer dentro de los límites del viewport.
   */
  import { clickOutside, focusTrap } from "$lib/actions";

  /** Entrada individual mostrada en el menú contextual. */
  interface Item {
    /** Texto visible de la opción (se usa también como clave en el bloque `#each`). */
    label: string;
    /** Indica si la acción es destructiva para aplicar estilo de advertencia. */
    danger?: boolean;
    /** Callback síncrono ejecutado antes de cerrar el menú. */
    action: () => void;
  }

  let {
    items = [],
    x = 0,
    y = 0,
    onClose,
  }: { items: Item[]; x: number; y: number; onClose: () => void } = $props();

  let el: HTMLElement | null = $state(null);
  let posX = $state(0);
  let posY = $state(0);

  // Recalcula las coordenadas efectivas del menú cuando el elemento está montado o
  // cambian `x`/`y`, acotándolas con un margen de 8 px respecto al viewport.
  // Si la ventana es más pequeña que el menú, `Math.max(8, ...)` evita coordenadas negativas.
  $effect(() => {
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const maxX = Math.max(8, window.innerWidth - rect.width - 8);
    const maxY = Math.max(8, window.innerHeight - rect.height - 8);
    posX = Math.min(Math.max(8, x), maxX);
    posY = Math.min(Math.max(8, y), maxY);
  });
</script>

<div
  class="context-menu"
  bind:this={el}
  role="menu"
  tabindex="-1"
  style:left={`${posX}px`}
  style:top={`${posY}px`}
  use:focusTrap
  use:clickOutside={() => onClose()}
>
  {#each items as item (item.label)}
    <button
      class="context-item"
      class:danger={item.danger}
      type="button"
      role="menuitem"
      onclick={() => {
        item.action();
        onClose();
      }}
    >
      {item.label}
    </button>
  {/each}
</div>

<style>
  .context-menu {
    position: fixed;
    z-index: 200;
    min-width: 220px;
    border-radius: var(--radius-bar);
    border: 1px solid var(--border);
    background: var(--custom-bar-frosted, var(--bg-menu));
    box-shadow: var(--shadow-lg);
    padding: 6px;
    backdrop-filter: blur(18px);
  }

  :global(body.opaque-surfaces) .context-menu {
    background: var(--custom-bar-opaque, var(--opaque-panel));
    backdrop-filter: none;
  }

  .context-item {
    display: block;
    width: 100%;
    padding: 9px 10px;
    border: none;
    border-radius: 9px;
    background: transparent;
    color: var(--text-primary);
    font-size: 13px;
    text-align: left;
    cursor: pointer;
  }

  .context-item:hover {
    background: var(--bg-active);
  }

  .context-item.danger {
    color: var(--danger);
  }
</style>
