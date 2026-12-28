/**
 * Manejador del evento de cierre de ventana para volcar cambios pendientes
 * (ajustes y progreso de lectura) antes de destruir definitivamente la ventana.
 */

/** Contrato mínimo del evento de cierre emitido por Tauri o por mocks de prueba. */
export interface CloseRequestEvent {
  /** Cancela el cierre inmediato para dar tiempo al guardado asíncrono. */
  preventDefault(): void;
}

/**
 * Intercepta la solicitud de cierre de ventana y ejecuta en paralelo los flushes
 * pendientes antes de llamar a `destroy()`.
 *
 * @param event Evento de solicitud de cierre con `preventDefault()`.
 * @param flushOnClose Si es `false`, permite el cierre nativo inmediato sin interceptar.
 * @param flushSettings Promesa que persiste ajustes diferidos.
 * @param flushPendingProgress Promesa que persiste el progreso de lectura pendiente.
 * @param destroy Promesa que cierra/destruye la ventana una vez concluido el volcado.
 * @param reportError Callback opcional para registrar errores de guardado sin impedir el cierre.
 *
 * Casos contemplados:
 * - Si `flushOnClose` es `false`, no llama a `preventDefault()` ni a `destroy()`.
 * - Ambos flushes se ejecutan en paralelo con `Promise.all`.
 * - Aunque falle alguno de los guardados, se invoca `reportError` y `finally` destruye igualmente la ventana para no dejar al usuario atrapado.
 */
export async function handleCloseRequested(
  event: CloseRequestEvent,
  flushOnClose: boolean,
  flushSettings: () => Promise<unknown>,
  flushPendingProgress: () => Promise<unknown>,
  destroy: () => Promise<unknown>,
  reportError: (error: unknown) => void = (error) => {
    console.error("[ioun] No se pudo completar el flush al cerrar", error);
  },
): Promise<void> {
  if (!flushOnClose) return;
  // Bloquea el cierre nativo hasta terminar los guardados asíncronos.
  event.preventDefault();
  try {
    await Promise.all([flushSettings(), flushPendingProgress()]);
  } catch (error) {
    reportError(error);
  } finally {
    // Cerrar siempre la ventana aunque el flush falle, evitando bloquear la salida de la app.
    await destroy();
  }
}
