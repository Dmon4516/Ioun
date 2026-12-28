/**
 * Utilidades geométricas para preservar el punto visual bajo el cursor (o el
 * centro del viewport) al cambiar el zoom del visor PDF.
 *
 * Flujo en dos pasos:
 * 1. Antes del cambio: `captureAnchor()` o `captureAnchorCenter()` guarda la
 *    posición relativa a una página concreta (`.page-slot[data-page]`).
 * 2. Tras el re-layout: `restoreAnchor()` recalcula y ajusta `scrollLeft` /
 *    `scrollTop` de forma instantánea (`scroll-behavior: auto !important`) para
 *    que ese mismo punto relativo permanezca en la posición original.
 */

/** Referencia geométrica capturada de un punto sobre una página antes de escalarla. */
export interface ZoomAnchor {
  /** Número de página (base 1) tomado de `data-page`. */
  page: number;
  /** Coordenada X del punto relativa al borde izquierdo del slot antes del zoom. */
  relX: number;
  /** Coordenada Y del punto relativa al borde superior del slot antes del zoom. */
  relY: number;
  /** Ancho del slot en píxeles antes del zoom. */
  oldWidth: number;
  /** Alto del slot en píxeles antes del zoom. */
  oldHeight: number;
  /** Coordenada X del punto relativa al borde izquierdo del contenedor de scroll. */
  viewportX: number;
  /** Coordenada Y del punto relativa al borde superior del contenedor de scroll. */
  viewportY: number;
}

/**
 * Captura un ancla de zoom en las coordenadas de pantalla del cursor.
 *
 * @param areaEl Contenedor desplazable del visor que aloja los `.page-slot`.
 * @param clientX Coordenada X del puntero en el viewport del navegador.
 * @param clientY Coordenada Y del puntero en el viewport del navegador.
 * @returns El `ZoomAnchor` capturado, o `null` si el punto está fuera de `areaEl`
 *          o no hay ningún slot válido visible.
 *
 * Casos contemplados:
 * - Si el cursor está fuera del rectángulo de `areaEl`, devuelve `null`.
 * - Primero intenta `document.elementFromPoint` verificando que el `.page-slot`
 *   encontrado pertenezca a `areaEl`.
 * - Si el cursor cae en el hueco entre páginas o en un overlay, busca el slot
 *   visible que intersecta `areaEl` con menor distancia euclidiana al cuadrado.
 * - Descarta slots con número de página no finito o dimensiones `<= 0`.
 */
export function captureAnchor(
  areaEl: HTMLElement,
  clientX: number,
  clientY: number,
): ZoomAnchor | null {
  const areaRect = areaEl.getBoundingClientRect();
  if (
    clientX < areaRect.left ||
    clientX > areaRect.right ||
    clientY < areaRect.top ||
    clientY > areaRect.bottom
  ) return null;

  const el = document.elementFromPoint(clientX, clientY);
  let slot = el?.closest(".page-slot") as HTMLElement | null;
  // Asegurar que el slot encontrado pertenece a este visor (no a otro panel/overlay).
  if (slot && !areaEl.contains(slot)) slot = null;

  if (!slot) {
    // Respaldo: seleccionar la página visible más cercana al puntero (p. ej. si está sobre un margen).
    let nearestDistance = Number.POSITIVE_INFINITY;
    for (const candidate of areaEl.querySelectorAll<HTMLElement>(".page-slot[data-page]")) {
      const rect = candidate.getBoundingClientRect();
      if (
        rect.width <= 0 ||
        rect.height <= 0 ||
        rect.right < areaRect.left ||
        rect.left > areaRect.right ||
        rect.bottom < areaRect.top ||
        rect.top > areaRect.bottom
      ) continue;

      // Distancia al borde más cercano del rectángulo (0 si el punto cae dentro).
      const dx = Math.max(rect.left - clientX, 0, clientX - rect.right);
      const dy = Math.max(rect.top - clientY, 0, clientY - rect.bottom);
      const distance = dx * dx + dy * dy;
      if (distance < nearestDistance) {
        nearestDistance = distance;
        slot = candidate;
      }
    }
  }
  if (!slot) return null;

  const page = Number(slot.dataset.page);
  if (!Number.isFinite(page)) return null;

  const slotRect = slot.getBoundingClientRect();

  if (slotRect.width <= 0 || slotRect.height <= 0) return null;

  return {
    page,
    relX: clientX - slotRect.left,
    relY: clientY - slotRect.top,
    oldWidth: slotRect.width,
    oldHeight: slotRect.height,
    viewportX: clientX - areaRect.left,
    viewportY: clientY - areaRect.top,
  };
}

/**
 * Recoloca el scroll de `areaEl` tras un cambio de escala para que el punto
 * representado por `anchor` conserve su posición en el viewport.
 *
 * @param areaEl Contenedor desplazable del visor.
 * @param anchor Ancla capturada previamente al cambio de escala.
 * @returns `true` si el slot existía con dimensiones válidas y se aplicó el ajuste;
 *          `false` en caso contrario.
 *
 * Casos contemplados:
 * - Si el slot fue desmontado o alguna dimensión antigua/nueva es `<= 0`, devuelve `false`.
 * - Escala `relX`/`relY` proporcionalmente al nuevo tamaño del slot y acota el
 *   scroll destino a `[0, maxLeft]` y `[0, maxTop]`.
 * - Fuerza temporalmente `scroll-behavior: auto !important` y restaura siempre
 *   el valor y prioridad originales en el bloque `finally` para evitar animación
 *   no deseada durante el reanclaje.
 * - Ignora microajustes `<= 0.05` px para evitar escrituras de scroll innecesarias.
 */
export function restoreAnchor(areaEl: HTMLElement, anchor: ZoomAnchor): boolean {
  const slot = areaEl.querySelector<HTMLElement>(
    `.page-slot[data-page="${anchor.page}"]`,
  );
  if (!slot) return false;

  const slotRect = slot.getBoundingClientRect();
  if (
    slotRect.width <= 0 ||
    slotRect.height <= 0 ||
    anchor.oldWidth <= 0 ||
    anchor.oldHeight <= 0
  ) return false;

  const scaleX = slotRect.width / anchor.oldWidth;
  const scaleY = slotRect.height / anchor.oldHeight;
  const areaRect = areaEl.getBoundingClientRect();
  // Nueva posición del punto anclado respecto al origen visible de `areaEl`.
  const pointX = slotRect.left - areaRect.left + anchor.relX * scaleX;
  const pointY = slotRect.top - areaRect.top + anchor.relY * scaleY;
  const maxLeft = Math.max(0, areaEl.scrollWidth - areaEl.clientWidth);
  const maxTop = Math.max(0, areaEl.scrollHeight - areaEl.clientHeight);
  const targetLeft = Math.min(
    maxLeft,
    Math.max(0, areaEl.scrollLeft + pointX - anchor.viewportX),
  );
  const targetTop = Math.min(
    maxTop,
    Math.max(0, areaEl.scrollTop + pointY - anchor.viewportY),
  );
  const previousScrollBehavior = areaEl.style.getPropertyValue("scroll-behavior");
  const previousScrollPriority = areaEl.style.getPropertyPriority("scroll-behavior");

  try {
    // Anular temporalmente `scroll-behavior: smooth` para que el reanclaje sea síncrono.
    areaEl.style.setProperty("scroll-behavior", "auto", "important");
    if (Math.abs(areaEl.scrollLeft - targetLeft) > 0.05) areaEl.scrollLeft = targetLeft;
    if (Math.abs(areaEl.scrollTop - targetTop) > 0.05) areaEl.scrollTop = targetTop;
  } finally {
    if (previousScrollBehavior) {
      areaEl.style.setProperty("scroll-behavior", previousScrollBehavior, previousScrollPriority);
    } else {
      areaEl.style.removeProperty("scroll-behavior");
    }
  }

  return true;
}

/**
 * Igual que `captureAnchor` pero tomando el centro del área visible interior
 * (descontando padding), pensado para zooms disparados por teclado o botones.
 *
 * @param areaEl Contenedor desplazable del visor.
 * @returns El `ZoomAnchor` sobre la página más cercana al centro visible, o
 *          `null` si no hay ninguna página válida.
 *
 * Casos contemplados:
 * - Calcula el centro descontando `paddingLeft/Right/Top/Bottom` computados.
 * - Si no encuentra un slot visible en la búsqueda directa, delega en `captureAnchor`
 *   con las coordenadas del centro como respaldo.
 * - Acota `anchorX`/`anchorY` al interior del rectángulo del slot elegido para
 *   que `relX`/`relY` siempre representen un punto real dentro de la página.
 */
export function captureAnchorCenter(areaEl: HTMLElement): ZoomAnchor | null {
  const rect = areaEl.getBoundingClientRect();
  const styles = getComputedStyle(areaEl);
  const paddingLeft = Number.parseFloat(styles.paddingLeft) || 0;
  const paddingRight = Number.parseFloat(styles.paddingRight) || 0;
  const paddingTop = Number.parseFloat(styles.paddingTop) || 0;
  const paddingBottom = Number.parseFloat(styles.paddingBottom) || 0;
  const clientX = rect.left + paddingLeft +
    (areaEl.clientWidth - paddingLeft - paddingRight) / 2;
  const clientY = rect.top + paddingTop +
    (areaEl.clientHeight - paddingTop - paddingBottom) / 2;
  const areaRight = rect.right;
  const areaBottom = rect.bottom;

  let nearestSlot: HTMLElement | null = null;
  let nearestDistance = Number.POSITIVE_INFINITY;
  for (const slot of areaEl.querySelectorAll<HTMLElement>(".page-slot[data-page]")) {
    const slotRect = slot.getBoundingClientRect();
    if (
      slotRect.width <= 0 ||
      slotRect.height <= 0 ||
      slotRect.right < rect.left ||
      slotRect.left > areaRight ||
      slotRect.bottom < rect.top ||
      slotRect.top > areaBottom
    ) continue;

    const dx = Math.max(slotRect.left - clientX, 0, clientX - slotRect.right);
    const dy = Math.max(slotRect.top - clientY, 0, clientY - slotRect.bottom);
    const distance = dx * dx + dy * dy;
    if (distance < nearestDistance) {
      nearestDistance = distance;
      nearestSlot = slot;
    }
  }

  if (!nearestSlot) return captureAnchor(areaEl, clientX, clientY);

  const slotRect = nearestSlot.getBoundingClientRect();
  // Clampear al borde del slot si el centro del viewport cayó en el margen entre páginas.
  const anchorX = Math.min(slotRect.right, Math.max(slotRect.left, clientX));
  const anchorY = Math.min(slotRect.bottom, Math.max(slotRect.top, clientY));
  const page = Number(nearestSlot.dataset.page);
  if (!Number.isFinite(page)) return null;

  return {
    page,
    relX: anchorX - slotRect.left,
    relY: anchorY - slotRect.top,
    oldWidth: slotRect.width,
    oldHeight: slotRect.height,
    viewportX: clientX - rect.left,
    viewportY: clientY - rect.top,
  };
}
