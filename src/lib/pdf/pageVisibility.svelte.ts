/**
 * Registro centralizado de visibilidad para los contenedores de página del visor.
 *
 * Agrupa la observación de todos los `PageSlot` bajo un único
 * `IntersectionObserver` con margen vertical anticipado para precargar páginas
 * antes de que entren en el área visible.
 */

/** Callback invocado cuando cambia la intersección de una página observada. */
type VisibilityCallback = (
  visible: boolean,
  entry: IntersectionObserverEntry,
) => void;

/**
 * Registro compartido de visibilidad para todos los PageSlot.
 * Un único IntersectionObserver por visor en lugar de uno por página.
 */
export class PageVisibilityRegistry {
  /** Observador compartido activo, o `null` cuando no está acoplado a un visor. */
  #observer: IntersectionObserver | null = null;
  /** Mapa de elementos registrados a sus callbacks de visibilidad. */
  #callbacks = new Map<Element, VisibilityCallback>();
  /** Elemento raíz de desplazamiento usado como viewport del observador. */
  #root: HTMLElement | null = null;

  /**
   * Asocia el registro a un contenedor raíz y recrea el `IntersectionObserver`
   * volviendo a suscribir todos los elementos ya registrados.
   *
   * @param root Elemento de scroll raíz, o `null` para observar respecto al viewport de la ventana.
   * @param margin Margen CSS (`rootMargin`) para anticipar la carga; por defecto `"600px 0px"`.
   *
   * Casos contemplados:
   * - Si ya existía un observador previo, se desconecta antes de crear el nuevo.
   * - Los elementos registrados antes de llamar a `attach()` quedan observados automáticamente.
   */
  attach(root: HTMLElement | null, margin = "600px 0px"): void {
    this.#root = root;
    this.#recreate(margin);
  }

  /**
   * Desconecta el observador y suelta la referencia al contenedor raíz.
   *
   * Casos límite:
   * - Conserva el mapa `#callbacks` para que un `attach()` posterior vuelva a
   *   observar los slots que sigan montados.
   */
  detach(): void {
    this.#observer?.disconnect();
    this.#observer = null;
    this.#root = null;
  }

  /**
   * Registra un elemento para recibir notificaciones de entrada/salida del
   * área visible ampliada por `rootMargin`.
   *
   * @param element Elemento DOM del slot de página.
   * @param callback Función invocada con `(visible, entry)` en cada transición.
   * @returns Función de limpieza que elimina el callback y deja de observar el elemento.
   *
   * Casos límite:
   * - Si se llama antes de `attach()`, el callback queda guardado y empezará a
   *   notificarse en cuanto se acoplen el raíz y el observador.
   */
  observe(element: Element, callback: VisibilityCallback): () => void {
    this.#callbacks.set(element, callback);
    this.#observer?.observe(element);
    return () => {
      this.#callbacks.delete(element);
      this.#observer?.unobserve(element);
    };
  }

  /**
   * Reconstruye la instancia de `IntersectionObserver` con la raíz y margen
   * actuales y vuelve a suscribir todos los elementos registrados.
   *
   * @param margin Valor de `rootMargin` aplicado al observador.
   */
  #recreate(margin: string): void {
    this.#observer?.disconnect();
    this.#observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          this.#callbacks.get(entry.target)?.(entry.isIntersecting, entry);
        }
      },
      { root: this.#root, rootMargin: margin, threshold: 0 },
    );
    // Resuscribir los slots registrados previamente para no perder notificaciones.
    for (const element of this.#callbacks.keys()) {
      this.#observer.observe(element);
    }
  }
}
