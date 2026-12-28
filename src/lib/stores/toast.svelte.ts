/**
 * Store reactivo de notificaciones efímeras (toast).
 *
 * Mantiene un único mensaje visible con autocierre temporizado, cancelando el
 * temporizador previo cuando llega un aviso nuevo o al ocultar manualmente.
 */

/** Temporizador activo del autocierre del toast, si existe. */
let timer: ReturnType<typeof setTimeout> | undefined;

/** Estado reactivo del toast actualmente mostrado. */
export const toast = $state({
  message: "",
  visible: false,
});

/**
 * Muestra un mensaje de notificación y programa su ocultación automática.
 *
 * Casos contemplados:
 * - Si ya había un toast visible o un temporizador pendiente, los reemplaza y
 *   reinicia la cuenta atrás para evitar cierres prematuros.
 *
 * @param message Texto que se presentará en el toast.
 * @param duration Tiempo de permanencia en milisegundos antes de ocultarse.
 */
export function showToast(message: string, duration = 2200): void {
  toast.message = message;
  toast.visible = true;
  if (timer) clearTimeout(timer);
  timer = setTimeout(() => {
    toast.visible = false;
    timer = undefined;
  }, duration);
}

/**
 * Oculta inmediatamente el toast actual y cancela cualquier temporizador pendiente.
 */
export function hideToast(): void {
  if (timer) clearTimeout(timer);
  timer = undefined;
  toast.visible = false;
}
