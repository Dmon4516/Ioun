/**
 * Acción de Svelte para enfocar automáticamente un elemento recién montado y,
 * si es un campo de texto, seleccionar su contenido.
 */

/**
 * Enfoca `node` en el siguiente `requestAnimationFrame` tras montarse en el DOM.
 *
 * @param node Elemento HTML que recibirá el foco.
 *
 * Casos contemplados:
 * - Espera un fotograma con `requestAnimationFrame` para asegurar que el nodo ya esté visible y conectado.
 * - En `HTMLInputElement` y `HTMLTextAreaElement`, además de enfocar, invoca `select?.()` para agilizar el renombrado o búsqueda.
 * - En cualquier otro elemento, solo llama a `focus()` si existe dicha función.
 */
export function focusOnMount(node: HTMLElement) {
  requestAnimationFrame(() => {
    if (node instanceof HTMLInputElement || node instanceof HTMLTextAreaElement) {
      node.focus();
      node.select?.();
    } else if (typeof (node as HTMLElement).focus === "function") {
      (node as HTMLElement).focus();
    }
  });
}
