/**
 * Barril de re-exportación para las acciones reutilizables de Svelte usadas en
 * los componentes de Ioun (`scrollbar`, `clickOutside`, `focusOnMount`,
 * `portal` y `focusTrap`).
 */

/** Acción de barras de desplazamiento personalizadas superpuestas. */
export { scrollbar } from "./scrollbar";

/** Acción para detectar clics fuera de un elemento contenedor. */
export { clickOutside } from "./clickOutside";

/** Acción para enfocar (y seleccionar si es campo de texto) un nodo al montarse. */
export { focusOnMount } from "./focus";

/** Acción para teletransportar un nodo a `document.body` conservando su limpieza. */
export { portal } from "./portal";

/** Acción para confinar la navegación con `Tab` dentro de un diálogo modal. */
export { focusTrap } from "./focusTrap";
