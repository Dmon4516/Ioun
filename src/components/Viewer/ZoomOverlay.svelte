<script lang="ts">
  /**
   * Superposición flotante que muestra temporalmente el porcentaje de zoom actual.
   *
   * Permanece oculta en reposo y aparece durante 900 ms cada vez que el zoom
   * de la pestaña activa varía en al menos `0.5` puntos porcentuales respecto
   * al último valor mostrado, evitando parpadeos por redondeos mínimos.
   */
  import { getActiveTab } from "$lib/stores/tabs.svelte";

  /** Pestaña activa actual. */
  const activeTab = $derived(getActiveTab());
  /** Nivel de zoom porcentual de la pestaña activa (`100` por defecto). */
  const zoom = $derived(activeTab?.zoom ?? 100);

  /** Indica si la etiqueta de zoom se muestra en pantalla. */
  let visible = $state(false);
  /** Último zoom notificado, usado como umbral para ignorar variaciones menores a `0.5`. */
  let lastZoom = 100;
  /** Temporizador que oculta la superposición tras un periodo de inactividad. */
  let timer = 0;

  // Detecta cambios significativos de zoom y reinicia el temporizador de ocultación.
  // Casos límite: ignora deltas `< 0.5` para evitar mostrar el overlay al montar
  // o por fluctuaciones de coma flotante; si hay cambios rápidos sucesivos,
  // reprograma la ocultación a 900 ms desde el último cambio.
  $effect(() => {
    const z = zoom;
    if (Math.abs(z - lastZoom) < 0.5) return;
    lastZoom = z;
    visible = true;
    clearTimeout(timer);
    timer = window.setTimeout(() => {
      visible = false;
    }, 900);
  });

  // Cancela el temporizador pendiente si el componente se desmonta.
  $effect(() => () => clearTimeout(timer));
</script>

<div class="zoom-overlay" class:show={visible} aria-live="polite">
  {Math.round(zoom)}%
</div>

<style>
  .zoom-overlay {
    position: fixed;
    top: max(12px, calc(var(--titlebar-offset) + 6px));
    left: 50%;
    transform: translateX(-50%) translateY(-8px);
    z-index: 89;
    border: 1px solid var(--border);
    background: var(--custom-bar-frosted, var(--bg-menu));
    color: var(--text-primary);
    border-radius: var(--radius-bar);
    padding: 8px 12px;
    box-shadow: var(--shadow);
    opacity: 0;
    pointer-events: none;
    transition:
      opacity var(--animation-normal),
      transform var(--animation-normal);
    font-size: 13px;
    font-weight: 600;
    backdrop-filter: blur(16px);
  }

  :global(body.opaque-surfaces) .zoom-overlay {
    background: var(--custom-bar-opaque, var(--opaque-panel));
    backdrop-filter: none;
  }

  .zoom-overlay.show {
    opacity: 1;
    transform: translateX(-50%) translateY(0);
  }
</style>
