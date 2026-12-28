/**
 * Acción de Svelte que mueve temporalmente un nodo a `document.body` para
 * escapar contextos de apilamiento (`overflow: hidden` o `transform`) y lo
 * devuelve a su posición original antes de desmontarlo.
 */

/**
 * Reubica `node` como hijo directo de `document.body` dejando un comentario
 * marcador en su ubicación original.
 *
 * @param node Elemento HTML que se desea renderizar en el nivel superior del documento.
 * @returns Objeto de ciclo de vida Svelte con `destroy()` para restaurar el nodo y eliminar el marcador.
 *
 * Casos contemplados:
 * - Si `node` o el marcador pierden su `parentNode` antes de desmontar, el encadenamiento opcional evita errores al restaurar.
 */
export function portal(node: HTMLElement) {
  // Comentario ancla para que Svelte encuentre el punto exacto al desmontar el nodo.
  const placeholder = document.createComment("portal");
  node.parentNode?.insertBefore(placeholder, node);
  document.body.appendChild(node);

  return {
    /** Reintegra el nodo junto al marcador original y elimina dicho marcador. */
    destroy() {
      placeholder.parentNode?.insertBefore(node, placeholder);
      placeholder.remove();
    },
  };
}
