/**
 * Utilidades de teclado y etiquetas de modificadores dependientes de la
 * plataforma para atajos globales de la aplicación.
 */

/** Indica si el `navigator.userAgent` corresponde a una plataforma Apple. */
export const isMac = typeof navigator !== "undefined" && /Mac|iPhone|iPad|iPod/.test(navigator.userAgent);

/** Símbolo del modificador principal (`⌘` en Apple, `Ctrl+` en el resto). */
export const MOD = isMac ? "⌘" : "Ctrl+";

/** Símbolo del modificador Shift (`⇧` en Apple, `Shift+` en el resto). */
export const SHIFT = isMac ? "⇧" : "Shift+";

/**
 * Comprueba si el destino de un evento de teclado es un campo editable donde
 * no deberían dispararse atajos de navegación de una sola tecla.
 *
 * @param el `event.target` recibido en un listener de teclado.
 * @returns `true` si es `INPUT`, `TEXTAREA`, `SELECT` o un elemento con `isContentEditable`.
 *
 * Casos contemplados:
 * - Si no existe `HTMLElement` (entornos no DOM) o `el` es `null`/no es elemento HTML, devuelve `false`.
 */
export function isTypingTarget(el: EventTarget | null): boolean {
  if (typeof HTMLElement === "undefined" || !(el instanceof HTMLElement)) return false;
  const tag = el.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || el.isContentEditable;
}
