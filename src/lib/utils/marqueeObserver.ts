/**
 * Observador compartido para los títulos con efecto marquee del sidebar.
 * Mantiene un único `ResizeObserver` global para todos los títulos: con 1.000
 * archivos, uno por fila implicaba 1.000 observers nativos; aquí hay uno solo
 * y los recálculos se agrupan en un `requestAnimationFrame` común.
 */

/** Callback invocado cuando cambia el ancho disponible de un elemento observado. */
type MarqueeCallback = () => void;

/** Registro de suscripción para un elemento individual. */
interface Subscription {
  callback: MarqueeCallback;
  /** Último ancho observado, para no recalcular si solo cambió el alto. */
  width: number;
}

const subscriptions = new Map<Element, Subscription>();
const dirty = new Set<Element>();
let observer: ResizeObserver | null = null;
let frame = 0;

/**
 * Ejecuta en lote los callbacks de todos los elementos cuyo ancho cambió desde
 * el último fotograma.
 *
 * Casos contemplados:
 * - Copia y vacía `dirty` antes de iterar para admitir nuevas marcas reentrantes.
 * - Si un elemento se dio de baja antes del fotograma, el encadenamiento opcional evita errores.
 */
function flush(): void {
  frame = 0;
  // Instantánea local para que cualquier mutación durante los callbacks no altere la iteración.
  const pending = [...dirty];
  dirty.clear();
  for (const element of pending) {
    subscriptions.get(element)?.callback();
  }
}

/**
 * Handler común del `ResizeObserver`: filtra cambios que solo afectan al alto
 * y programa un único `requestAnimationFrame` para despachar los avisos.
 *
 * @param entries Lista de entradas reportadas por el navegador.
 *
 * Casos contemplados:
 * - Ignora elementos ya eliminados de `subscriptions`.
 * - Solo marca `dirty` cuando `entry.contentRect.width` difiere del último ancho registrado.
 */
function onResize(entries: ResizeObserverEntry[]): void {
  for (const entry of entries) {
    const subscription = subscriptions.get(entry.target);
    if (!subscription) continue;
    // El marquee depende del ancho disponible del título, no de su alto.
    const width = entry.contentRect.width;
    if (width === subscription.width) continue;
    subscription.width = width;
    dirty.add(entry.target);
  }
  if (dirty.size > 0 && frame === 0) {
    frame = requestAnimationFrame(flush);
  }
}

/**
 * Avisa cuando cambia el ancho de `element`. Devuelve la función para darse de
 * baja; el observer se destruye cuando no queda ninguna suscripción.
 *
 * @param element Elemento del DOM cuyo ancho se desea monitorizar.
 * @param callback Función a ejecutar cuando cambie el ancho del elemento.
 * @returns Función de limpieza que cancela la suscripción y libera el observer si queda vacío.
 *
 * Casos contemplados:
 * - Inicializa `width` en `-1` para garantizar que la primera notificación de tamaño dispare `callback`.
 * - Crea `observer` de forma perezosa y lo desconecta/anula al retirar la última suscripción.
 * - Si no quedan suscripciones, también cancela cualquier `requestAnimationFrame` pendiente.
 */
export function observeMarquee(element: Element, callback: MarqueeCallback): () => void {
  observer ??= new ResizeObserver(onResize);
  subscriptions.set(element, { callback, width: -1 });
  observer.observe(element);

  return () => {
    subscriptions.delete(element);
    dirty.delete(element);
    observer?.unobserve(element);
    // Evita conservar un ResizeObserver o rAF vivos cuando el sidebar se desmonta.
    if (subscriptions.size === 0) {
      observer?.disconnect();
      observer = null;
      if (frame !== 0) {
        cancelAnimationFrame(frame);
        frame = 0;
      }
    }
  };
}
