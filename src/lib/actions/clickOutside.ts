/**
 * Acción de Svelte que notifica cuando se produce un clic (`mousedown`) fuera
 * del elemento anfitrión. Se registra en fase de captura para detectar el clic
 * antes de que algún hijo detenga la propagación.
 */

/**
 * Ejecuta `handler` cuando el usuario pulsa con el ratón fuera de `node`.
 *
 * @param node Elemento contenedor que define el área "interior".
 * @param handler Callback invocado con el `MouseEvent` cuando el clic ocurre fuera de `node`.
 * @returns Objeto de ciclo de vida Svelte con `destroy()` para retirar el listener.
 *
 * Casos contemplados:
 * - Si `event.target` es nulo, ignora el evento.
 * - Usa fase de captura (`true`) para reaccionar incluso si un componente interno hace `stopPropagation()`.
 * - Al desmontar el nodo, elimina el listener de `document`.
 */
export function clickOutside(
  node: HTMLElement,
  handler: (event: MouseEvent) => void,
) {
  /**
   * Evalúa si el destino del `mousedown` cae fuera de `node` y delega en `handler`.
   *
   * @param event Evento de ratón capturado a nivel de documento.
   */
  function listener(event: MouseEvent) {
    const target = event.target as Node | null;
    if (!target) return;
    if (!node.contains(target)) handler(event);
  }
  // Fase de captura para anticiparse a posibles stopPropagation() en elementos internos.
  document.addEventListener("mousedown", listener, true);
  return {
    /** Desregistra el listener global al desmontar el elemento. */
    destroy() {
      document.removeEventListener("mousedown", listener, true);
    },
  };
}
