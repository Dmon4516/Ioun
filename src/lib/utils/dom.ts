/**
 * Utilidades mínimas de sincronización con el ciclo de pintado del navegador
 * mediante `requestAnimationFrame`.
 */

/**
 * Envuelve una función para que se ejecute como máximo una vez por fotograma
 * de animación (`requestAnimationFrame`).
 *
 * @param fn Función objetivo a invocar de forma limitada.
 * @returns Función throttled con la misma lista de parámetros que `fn`.
 *
 * Casos contemplados:
 * - Si ya hay un fotograma programado, descarta las llamadas intermedias hasta que se ejecute el callback pendiente.
 */
export function rafThrottle<A extends unknown[]>(fn: (...args: A) => void): (...args: A) => void {
  let raf = 0;
  return (...args: A) => {
    if (raf) return;
    raf = requestAnimationFrame(() => {
      raf = 0;
      fn(...args);
    });
  };
}

/**
 * Devuelve una promesa que se resuelve en el siguiente `requestAnimationFrame`.
 *
 * @returns Promesa resuelta justo antes del próximo repintado del navegador.
 */
export function nextTick(): Promise<void> {
  return new Promise((r) => requestAnimationFrame(() => r()));
}
