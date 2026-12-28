/**
 * Registro compartido de visibilidad y cambios de layout para el panel de
 * miniaturas.
 *
 * Combina un único `IntersectionObserver` (con margen de precarga vertical) y
 * un `ResizeObserver` opcional sobre la cuadrícula para evitar crear
 * observadores individuales por cada miniatura.
 */

/** Callback invocado cuando cambia la visibilidad de una miniatura observada. */
type VisibilityCallback = (visible: boolean) => void;
/** Callback invocado cuando cambia el tamaño o layout de la cuadrícula de miniaturas. */
type LayoutCallback = () => void;

/**
 * Coordinador de observadores para las miniaturas de un documento.
 *
 * Mantiene los suscriptores registrados aunque se desacople y vuelva a acoplar
 * el contenedor de scroll o la cuadrícula.
 */
export class ThumbVisibility {
  /** Observador de intersección compartido por todas las miniaturas. */
  #intersect: IntersectionObserver | null = null;
  /** Observador de tamaño sobre la cuadrícula de miniaturas, si fue provista. */
  #grid: ResizeObserver | null = null;
  /** Mapa de elementos de miniatura a sus callbacks de visibilidad. */
  #visibility = new Map<Element, VisibilityCallback>();
  /** Conjunto de suscriptores interesados en cambios de layout de la cuadrícula. */
  #layout = new Set<LayoutCallback>();

  /**
   * Conecta los observadores al contenedor de scroll y opcionalmente a la
   * cuadrícula de miniaturas, resuscribiendo todos los elementos previos.
   *
   * @param scrollRoot Elemento raíz de desplazamiento, o `null` para usar el viewport.
   * @param grid Elemento de la cuadrícula cuyo cambio de tamaño dispara `notifyLayoutChange()`.
   *
   * Casos contemplados:
   * - Llama primero a `detach()` para evitar observadores duplicados.
   * - Aplica `rootMargin: "400px 0px"` y `threshold: 0.01` para precargar miniaturas cercanas.
   */
  attach(scrollRoot: HTMLElement | null, grid: HTMLElement | null): void {
    this.detach();
    this.#intersect = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          this.#visibility.get(entry.target)?.(entry.isIntersecting);
        }
      },
      {
        root: scrollRoot ?? undefined,
        rootMargin: "400px 0px",
        threshold: 0.01,
      },
    );
    // Resuscribir miniaturas que ya estaban registradas antes de (re)acoplar.
    for (const element of this.#visibility.keys()) {
      this.#intersect.observe(element);
    }

    if (grid) {
      this.#grid = new ResizeObserver(() => this.notifyLayoutChange());
      this.#grid.observe(grid);
    }
  }

  /**
   * Desconecta ambos observadores y libera sus referencias internas.
   *
   * Casos límite:
   * - Conserva las colecciones de callbacks para que un `attach()` posterior
   *   reanude las notificaciones sin requerir re-registro manual.
   */
  detach(): void {
    this.#intersect?.disconnect();
    this.#grid?.disconnect();
    this.#intersect = null;
    this.#grid = null;
  }

  /**
   * Suscribe un elemento de miniatura a cambios de visibilidad dentro del área
   * de scroll ampliada.
   *
   * @param element Elemento DOM de la miniatura.
   * @param onVisible Callback invocado con `true` al entrar o `false` al salir de intersección.
   * @returns Función de limpieza para cancelar la observación y borrar el callback.
   */
  observe(element: Element, onVisible: VisibilityCallback): () => void {
    this.#visibility.set(element, onVisible);
    this.#intersect?.observe(element);
    return () => {
      this.#visibility.delete(element);
      this.#intersect?.unobserve(element);
    };
  }

  /**
   * Registra un listener para cambios de tamaño/disposición de la cuadrícula.
   *
   * @param callback Función invocada cuando el `ResizeObserver` detecta cambios
   *                 o cuando se llama manualmente a `notifyLayoutChange()`.
   * @returns Función de limpieza que elimina la suscripción.
   */
  onLayoutChange(callback: LayoutCallback): () => void {
    this.#layout.add(callback);
    return () => {
      this.#layout.delete(callback);
    };
  }

  /**
   * Notifica de forma síncrona a todos los suscriptores de cambios de layout.
   */
  notifyLayoutChange(): void {
    for (const callback of this.#layout) callback();
  }
}
