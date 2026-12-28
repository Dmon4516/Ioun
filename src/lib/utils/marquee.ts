/**
 * Utilidades para calcular los parámetros de animación del efecto marquee
 * aplicado a títulos de documento más anchos que su contenedor.
 */

/** Configuración geométrica y temporal de la animación marquee. */
export interface MarqueeConfig {
  /** Desplazamiento horizontal total en píxeles que debe recorrer el texto. */
  distance: number;
  /** Duración total del ciclo de animación en segundos. */
  duration: number;
}

/**
 * Calcula si un elemento de texto desborda suficientemente su contenedor para
 * activar el desplazamiento marquee y determina su distancia y duración.
 *
 * @param textEl Elemento que contiene el texto medido con `scrollWidth`.
 * @param containerEl Contenedor visible medido con `clientWidth`.
 * @returns Configuración `MarqueeConfig` o `null` cuando el desbordamiento es de 8 px o menor.
 *
 * Casos contemplados:
 * - Ignora desbordamientos `<= 8` px para evitar animar títulos que prácticamente caben completos.
 * - Acota la duración al intervalo `[16, 48]` segundos para mantener una lectura pausada y constante.
 */
export function computeMarquee(
  textEl: HTMLElement,
  containerEl: HTMLElement,
): MarqueeConfig | null {
  const overflow = textEl.scrollWidth - containerEl.clientWidth;
  if (overflow <= 8) return null;
  return {
    distance: overflow,
    // Ritmo pausado: 12 s de base más ~15 px de recorrido extra por segundo.
    duration: Math.min(48, Math.max(16, 12 + overflow / 15)),
  };
}
