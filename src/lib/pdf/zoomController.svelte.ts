/**
 * Máquina de estados que coordina las transiciones de zoom del visor PDF,
 * tanto por comandos discretos (botones/teclado) como por gestos continuos de
 * rueda/trackpad (`Ctrl`/`Cmd` + wheel).
 *
 * Responsabilidades:
 * - Mantener anclaje geométrico consistente (`zoomAnchor.ts`) entre cambios de
 *   escala y `tick()` de Svelte.
 * - Exponer `viewer.zooming` y un periodo de asentamiento (`SETTLE_LOCK_MS`)
 *   para que otros subsistemas (observadores de página, renderizado HD) esperen
 *   a que el zoom se estabilice.
 * - Invalidar con tokens monotónicos cualquier animación, `requestAnimationFrame`
 *   o temporizador obsoleto ante cambios de pestaña, cancelaciones o nuevos gestos.
 */
import { tick } from "svelte";
import { getActiveTab, updateTabPage } from "$lib/stores/tabs.svelte";
import { viewer } from "$lib/stores/viewer.svelte";
import {
  captureAnchor,
  captureAnchorCenter,
  restoreAnchor,
  type ZoomAnchor,
} from "$lib/pdf/zoomAnchor";
import { clamp } from "$lib/utils/colors";
import {
  COMMAND_DURATION_MS,
  MAX_ZOOM,
  MIN_ZOOM,
  SETTLE_LOCK_MS,
  WHEEL_IDLE_MS,
} from "$lib/constants";

/** Estado activo de la máquina de zoom. */
type ZoomState = "idle" | "wheel" | "command";
/** Proveedor perezoso del contenedor desplazable del visor. */
type AreaProvider = () => HTMLElement | null;

/** Opciones de configuración para instanciar `ZoomController`. */
interface ZoomControllerOptions {
  /** Función que devuelve el elemento de scroll vigente del visor o `null`. */
  area: AreaProvider;
  /** Callback opcional invocado cada vez que una transición de zoom termina de asentarse. */
  onSettled?: () => void;
}

/** Tope de seguridad en milisegundos para forzar el cierre de un zoom por comando. */
const COMMAND_TIMEOUT_MS = 800;

/**
 * Controlador de zoom con soporte de animación por comandos, suavizado exponencial
 * de gestos de rueda y preservación de layout tras cambios externos (como
 * alternar paneles laterales o modos de ajuste).
 */
export class ZoomController {
  /** Proveedor del contenedor desplazable del visor. */
  #area: AreaProvider;
  /** Notificación opcional al completar o cancelar un ciclo de zoom. */
  #onSettled: (() => void) | undefined;
  /** Estado actual: reposo, gesto de rueda o transición por comando/layout. */
  #state: ZoomState = "idle";
  /** Ancla geométrica compartida durante la transición activa. */
  #anchor: ZoomAnchor | null = null;
  /** Identificador de la pestaña sobre la que inició la transición. */
  #tabId: string | null = null;
  /** Acumulador normalizado y acotado del delta de rueda pendiente de consumir. */
  #wheelDelta = 0;
  /** Última coordenada X de cursor recibida en un evento `wheel`. */
  #wheelCursorX = 0;
  /** Última coordenada Y de cursor recibida en un evento `wheel`. */
  #wheelCursorY = 0;
  /** Identificador del `requestAnimationFrame` pendiente de la cola de rueda. */
  #wheelRaf = 0;
  /** Temporizador de inactividad que cierra el gesto de rueda tras `WHEEL_IDLE_MS`. */
  #wheelIdleTimer = 0;
  /** Temporizador de seguridad que fuerza la finalización de un comando o preservación. */
  #commandTimer = 0;
  /** Token monotónico que invalida animaciones y microtareas de comandos anteriores. */
  #commandToken = 0;
  /** Token monotónico que invalida continuaciones `tick()` de gestos de rueda anteriores. */
  #wheelToken = 0;
  /** Evita solapar múltiples frames mientras se espera al `tick()` de Svelte en rueda. */
  #wheelTickPending = false;
  /** Identificador del `requestAnimationFrame` pendiente de la animación de comando. */
  #commandRaf = 0;
  /** Marca `performance.now()` del último asentamiento para evaluar `isSettling`. */
  #settledAt = Number.NEGATIVE_INFINITY;
  /** Zoom inicial al arrancar la animación por comando. */
  #commandStartZoom = 0;
  /** Zoom objetivo final de la animación por comando. */
  #commandTargetZoom = 0;
  /** Instante de inicio (`performance.now()`) de la animación por comando. */
  #commandStartTime = 0;

  /**
   * Crea un controlador vinculado al proveedor de contenedor de scroll del visor.
   *
   * @param options Opciones con el proveedor `area` y el callback opcional `onSettled`.
   */
  constructor(options: ZoomControllerOptions) {
    this.#area = options.area;
    this.#onSettled = options.onSettled;
  }

  /** Indica si hay un gesto de rueda, animación o preservación de layout en curso. */
  get isBusy(): boolean {
    return this.#state !== "idle";
  }

  /**
   * Indica si el visor todavía está dentro de la ventana de bloqueo posterior al
   * último asentamiento (`SETTLE_LOCK_MS`).
   */
  get isSettling(): boolean {
    return performance.now() - this.#settledAt < SETTLE_LOCK_MS;
  }

  /**
   * Inicia o encadena una transición animada (ease-out cúbico) hacia `targetZoom`
   * anclada al centro del área visible.
   *
   * @param targetZoom Nivel de zoom solicitado; se acota a `[MIN_ZOOM, MAX_ZOOM]`.
   *
   * Casos contemplados:
   * - Sin contenedor o pestaña activa: retorna sin cambios.
   * - Si había un gesto de rueda activo, lo finaliza preservando su ancla antes de iniciar.
   * - Diferencias menores a `0.01` respecto al zoom actual se ignoran.
   * - Si se encadena sobre otro comando en la misma pestaña, reutiliza el ancla existente.
   * - Si no es posible capturar ancla, limpia el estado a `idle` y apaga `viewer.zooming`.
   * - Programa un temporizador de seguridad (`COMMAND_TIMEOUT_MS`) para evitar bloqueos.
   */
  command(targetZoom: number): void {
    const area = this.#area();
    const tab = getActiveTab();
    if (!area || !tab) return;
    if (this.#state === "wheel") this.#finishWheel(true);
    const nextZoom = clamp(targetZoom, MIN_ZOOM, MAX_ZOOM);
    if (Math.abs(nextZoom - tab.zoom) < 0.01) return;

    // Al pulsar +/- repetidamente, conservar el ancla evita deriva progresiva del centro.
    const continuing = this.#state === "command" &&
      this.#tabId === tab.id &&
      this.#anchor !== null;
    this.#invalidateCommand();
    const anchor = continuing ? this.#anchor : captureAnchorCenter(area);
    if (!anchor) {
      this.#anchor = null;
      this.#tabId = null;
      this.#state = "idle";
      viewer.zooming = false;
      return;
    }

    this.#state = "command";
    viewer.zooming = true;
    this.#anchor = anchor;
    this.#tabId = tab.id;
    this.#commandStartZoom = tab.zoom;
    this.#commandTargetZoom = nextZoom;
    this.#commandStartTime = performance.now();
    const token = this.#commandToken;
    this.#commandRaf = requestAnimationFrame(() => this.#animateCommand(token));
    this.#commandTimer = window.setTimeout(() => {
      if (token === this.#commandToken && this.#state === "command") {
        this.#finishCommand(true, token);
      }
    }, COMMAND_TIMEOUT_MS);
  }

  /**
   * Captura el centro visible y restaura su posición tras el próximo `tick()` de
   * Svelte, útil cuando cambia el layout del contenedor sin cambiar el zoom por comando.
   *
   * Casos límite:
   * - Finaliza cualquier gesto de rueda previo preservando su ancla.
   * - Protege la espera con el mismo `COMMAND_TIMEOUT_MS` en caso de que el ciclo
   *   reactivo no se complete con normalidad.
   */
  preserveLayout(): void {
    const area = this.#area();
    const tab = getActiveTab();
    if (!area || !tab) return;
    if (this.#state === "wheel") this.#finishWheel(true);
    this.#invalidateCommand();
    this.#state = "command";
    viewer.zooming = true;
    this.#anchor = captureAnchorCenter(area);
    this.#tabId = tab.id;
    this.#scheduleCommandRestore();
  }

  /**
   * Procesa un evento `wheel` de zoom (`Ctrl` o `Meta` pulsado), acumulando su
   * delta para consumirlo progresivamente en `#processWheelQueue`.
   *
   * @param event Evento de rueda del navegador.
   * @returns `true` si el evento fue consumido como zoom; `false` si debe seguir
   *          su comportamiento de desplazamiento normal.
   *
   * Casos contemplados:
   * - Normaliza `DOM_DELTA_LINE` (`* 16`) y `DOM_DELTA_PAGE` (`* clientHeight`),
   *   con respaldo a `deltaX` cuando `deltaY` es `0`.
   * - Rechaza deltas no finitos, nulos o pestañas en estado `"restoring"`.
   * - Reutiliza el ancla de la misma pestaña o captura bajo el cursor (con respaldo al centro).
   * - Cancela cualquier comando animado previo para dar prioridad inmediata al gesto manual.
   * - Usa mayor sensibilidad para pasos finos de trackpad (`|delta| < 12`) y acota
   *   el acumulado a `[-1.2, 1.2]`.
   */
  handleWheel(event: WheelEvent): boolean {
    if (!event.ctrlKey && !event.metaKey) return false;
    const area = this.#area();
    const tab = getActiveTab();
    if (!area || !tab || tab.status === "restoring") return false;

    let delta = event.deltaY;
    if (event.deltaMode === WheelEvent.DOM_DELTA_LINE) delta *= 16;
    else if (event.deltaMode === WheelEvent.DOM_DELTA_PAGE) delta *= area.clientHeight;
    if (!delta && event.deltaX) delta = event.deltaX;
    if (!Number.isFinite(delta) || delta === 0) return false;

    const anchor = this.#anchor && this.#tabId === tab.id
      ? this.#anchor
      : captureAnchor(area, event.clientX, event.clientY) ?? captureAnchorCenter(area);
    if (!anchor) return false;

    if (this.#state === "command") {
      this.#invalidateCommand();
      this.#anchor = null;
      viewer.zooming = false;
    }
    this.#wheelCursorX = event.clientX;
    this.#wheelCursorY = event.clientY;

    if (this.#state !== "wheel" || this.#tabId !== tab.id) {
      if (this.#state === "wheel") this.#finishWheel(true);
      this.#state = "wheel";
      this.#anchor = anchor;
      this.#tabId = tab.id;
      viewer.zooming = true;
    }

    // Trackpad/pinch suele emitir deltas pequeños; rueda discreta emite saltos mayores.
    const sensitivity = Math.abs(delta) < 12 ? 0.0075 : 0.0018;
    this.#wheelDelta = clamp(this.#wheelDelta + delta * sensitivity, -1.2, 1.2);
    clearTimeout(this.#wheelIdleTimer);
    this.#wheelIdleTimer = window.setTimeout(() => {
      if (!this.#wheelRaf && !this.#wheelTickPending) this.#finishWheel();
    }, WHEEL_IDLE_MS);
    if (!this.#wheelRaf && !this.#wheelTickPending) {
      this.#wheelRaf = requestAnimationFrame(() => this.#processWheelQueue());
    }
    return true;
  }

  /**
   * Finaliza de forma síncrona cualquier transición de zoom activa.
   *
   * @param preserve Si es `true`, aplica el zoom objetivo pendiente (en modo comando)
   *                 y restaura el ancla geométrica antes de limpiar el estado.
   *
   * Casos contemplados:
   * - En estado `"idle"`, no hace nada.
   * - En estado `"wheel"`, delega en `#finishWheel(preserve)`.
   * - En estado `"command"`, solo confirma `#commandTargetZoom` si la pestaña activa
   *   sigue siendo `#tabId` y la diferencia supera `0.01`.
   */
  settle(preserve = true): void {
    if (this.#state === "idle") return;
    if (this.#state === "wheel") {
      this.#finishWheel(preserve);
      return;
    }
    const tab = getActiveTab();
    const shouldCommitTarget =
      preserve &&
      this.#state === "command" &&
      tab?.id === this.#tabId &&
      Math.abs(tab.zoom - this.#commandTargetZoom) >= 0.01;
    this.#invalidateCommand();
    if (shouldCommitTarget && tab) {
      updateTabPage(tab.id, tab.page, this.#commandTargetZoom);
    }
    if (preserve && this.#anchor) {
      const area = this.#area();
      if (area) restoreAnchor(area, this.#anchor);
    }
    this.#anchor = null;
    this.#tabId = null;
    this.#state = "idle";
    viewer.zooming = false;
    this.#markSettled();
  }

  /**
   * Cancela cualquier transición en curso sin aplicar el objetivo pendiente ni
   * restaurar el ancla.
   */
  cancel(): void {
    this.settle(false);
  }

  /**
   * Libera los recursos activos del controlador al desmontar el visor: cancela
   * animaciones/tokens pendientes y limpia el temporizador de inactividad de rueda.
   */
  destroy(): void {
    this.cancel();
    clearTimeout(this.#wheelIdleTimer);
  }

  /**
   * Registra el instante de asentamiento e invoca el callback externo `#onSettled`.
   */
  #markSettled(): void {
    this.#settledAt = performance.now();
    this.#onSettled?.();
  }

  /**
   * Ejecuta un fotograma de la animación cúbica ease-out de `command()`,
   * actualizando el zoom y restaurando el ancla tras el `tick()` de Svelte.
   *
   * @param token Identidad de la ejecución para abortar si fue invalidada.
   *
   * Casos límite:
   * - Aborta si cambió el token, el estado, la pestaña activa o ya no existe el slot anclado.
   * - Rebasea el ancla en cada fotograma para reflejar cambios reales del slot antes de escalar.
   * - Cuando `t >= 1`, cierra el comando; de lo contrario agenda el siguiente `rAF`.
   */
  #animateCommand(token: number): void {
    this.#commandRaf = 0;
    if (token !== this.#commandToken || this.#state !== "command") return;
    const area = this.#area();
    const tab = getActiveTab();
    if (!area || !this.#anchor || !tab || tab.id !== this.#tabId) {
      this.#finishCommand(false, token);
      return;
    }
    const pointX = area.getBoundingClientRect().left + this.#anchor.viewportX;
    const pointY = area.getBoundingClientRect().top + this.#anchor.viewportY;
    if (!this.#rebaseAnchorAt(area, pointX, pointY)) {
      this.#finishCommand(false, token);
      return;
    }

    const elapsed = performance.now() - this.#commandStartTime;
    const t = Math.min(1, elapsed / COMMAND_DURATION_MS);
    // Curva ease-out cúbica: inicio ágil y frenado suave al llegar al zoom destino.
    const eased = 1 - Math.pow(1 - t, 3);
    const nextZoom = this.#commandStartZoom +
      (this.#commandTargetZoom - this.#commandStartZoom) * eased;
    updateTabPage(tab.id, tab.page, nextZoom);
    void tick().then(() => {
      if (token !== this.#commandToken || this.#state !== "command") return;
      const areaNow = this.#area();
      if (areaNow && this.#anchor) restoreAnchor(areaNow, this.#anchor);
      if (t >= 1) this.#finishCommand(false, token);
      else this.#commandRaf = requestAnimationFrame(() => this.#animateCommand(token));
    });
  }

  /**
   * Cierra una animación por comando, aplicando opcionalmente el zoom objetivo
   * exacto y restaurando el ancla tras un `tick()` antes de completar el estado.
   *
   * @param commitTarget Si es `true` y falta diferencia apreciable (`>= 0.01`), confirma `#commandTargetZoom`.
   * @param token Token de la transición que solicita el cierre.
   */
  #finishCommand(commitTarget: boolean, token: number): void {
    if (token !== this.#commandToken || this.#state !== "command") return;
    if (this.#commandRaf) cancelAnimationFrame(this.#commandRaf);
    this.#commandRaf = 0;
    clearTimeout(this.#commandTimer);
    this.#commandTimer = 0;
    const tab = getActiveTab();
    if (
      commitTarget &&
      tab &&
      tab.id === this.#tabId &&
      Math.abs(tab.zoom - this.#commandTargetZoom) >= 0.01
    ) {
      // Nuevo token para invalidar cualquier callback anterior mientras se confirma el valor final.
      const completionToken = ++this.#commandToken;
      updateTabPage(tab.id, tab.page, this.#commandTargetZoom);
      void tick().then(() => {
        if (completionToken !== this.#commandToken || this.#state !== "command") return;
        const area = this.#area();
        if (area && this.#anchor) restoreAnchor(area, this.#anchor);
        this.#completeCommand(completionToken);
      });
      return;
    }
    this.#completeCommand(token);
  }

  /**
   * Restablece el estado interno a `"idle"`, apaga `viewer.zooming` y notifica
   * el asentamiento si el token sigue siendo vigente.
   *
   * @param token Token de la transición a cerrar.
   */
  #completeCommand(token: number): void {
    if (token !== this.#commandToken || this.#state !== "command") return;
    clearTimeout(this.#commandTimer);
    this.#commandTimer = 0;
    this.#anchor = null;
    this.#tabId = null;
    this.#state = "idle";
    viewer.zooming = false;
    this.#markSettled();
  }

  /**
   * Programa la restauración de ancla tras `tick()` para `preserveLayout()`,
   * respaldada por un temporizador de seguridad (`COMMAND_TIMEOUT_MS`).
   */
  #scheduleCommandRestore(): void {
    this.#invalidateCommand();
    const token = this.#commandToken;
    if (!this.#area() || !this.#anchor) {
      this.#state = "idle";
      viewer.zooming = false;
      this.#markSettled();
      return;
    }
    void tick().then(() => {
      if (token !== this.#commandToken || this.#state !== "command") return;
      const area = this.#area();
      if (area && this.#anchor) restoreAnchor(area, this.#anchor);
      this.#anchor = null;
      this.#tabId = null;
      this.#state = "idle";
      viewer.zooming = false;
      this.#markSettled();
    });
    this.#commandTimer = window.setTimeout(() => {
      if (token !== this.#commandToken || this.#state !== "command") return;
      this.#invalidateCommand();
      this.#anchor = null;
      this.#tabId = null;
      this.#state = "idle";
      viewer.zooming = false;
      this.#markSettled();
    }, COMMAND_TIMEOUT_MS);
  }

  /**
   * Incrementa `#commandToken` y cancela cualquier `requestAnimationFrame` o
   * temporizador de comando pendiente.
   */
  #invalidateCommand(): void {
    this.#commandToken++;
    if (this.#commandRaf) cancelAnimationFrame(this.#commandRaf);
    this.#commandRaf = 0;
    if (this.#commandTimer) clearTimeout(this.#commandTimer);
    this.#commandTimer = 0;
  }

  /**
   * Consume en cada fotograma una fracción amortiguada del delta acumulado de
   * rueda, actualiza el zoom de forma exponencial y reancla el scroll tras el
   * `tick()` de Svelte.
   *
   * Casos contemplados:
   * - Se detiene si hay un `tick()` en vuelo (`#wheelTickPending`), si se salió
   *   del estado `"wheel"`, si el delta residual es `< 0.0005`, si cambió la
   *   pestaña o si no se puede rebasear el ancla.
   * - Consume el 35 % del delta pendiente por frame (o el 100 % si `|delta| < 0.01`)
   *   para lograr suavizado fluido.
   * - Aplica factor exponencial (`Math.exp(-delta)`) para que acercar y alejar
   *   sean simétricos en escala logarítmica.
   * - Si el zoom queda acotado y la variación es `< 0.01`, vacía `#wheelDelta`
   *   y finaliza el gesto.
   */
  #processWheelQueue(): void {
    this.#wheelRaf = 0;
    if (this.#wheelTickPending || this.#state !== "wheel") return;
    const area = this.#area();
    const tab = getActiveTab();
    if (
      !area ||
      !this.#anchor ||
      Math.abs(this.#wheelDelta) < 0.0005 ||
      !tab ||
      tab.status === "restoring" ||
      tab.id !== this.#tabId ||
      !this.#rebaseAnchorAt(area, this.#wheelCursorX, this.#wheelCursorY)
    ) {
      this.#finishWheel();
      return;
    }

    const delta = Math.abs(this.#wheelDelta) < 0.01
      ? this.#wheelDelta
      : this.#wheelDelta * 0.35;
    this.#wheelDelta -= delta;
    const nextZoom = clamp(tab.zoom * Math.exp(-delta), MIN_ZOOM, MAX_ZOOM);
    if (Math.abs(nextZoom - tab.zoom) < 0.01) {
      this.#wheelDelta = 0;
      this.#finishWheel();
      return;
    }

    updateTabPage(tab.id, tab.page, nextZoom);
    this.#wheelTickPending = true;
    const token = this.#wheelToken;
    void tick().then(() => {
      if (token !== this.#wheelToken) return;
      this.#wheelTickPending = false;
      if (this.#state !== "wheel" || !this.#anchor) return;
      const areaNow = this.#area();
      if (!areaNow || !this.#anchor) {
        this.#finishWheel();
        return;
      }
      restoreAnchor(areaNow, this.#anchor);
      if (Math.abs(this.#wheelDelta) < 0.0005) this.#finishWheel();
      else if (!this.#wheelRaf) {
        this.#wheelRaf = requestAnimationFrame(() => this.#processWheelQueue());
      }
    });
  }

  /**
   * Actualiza las métricas del ancla vigente usando el rectángulo actual de su
   * `.page-slot` y las coordenadas de pantalla indicadas.
   *
   * @param area Contenedor desplazable del visor.
   * @param clientX Coordenada X actual de referencia en pantalla.
   * @param clientY Coordenada Y actual de referencia en pantalla.
   * @returns `true` si el slot existe con dimensiones positivas y el ancla fue
   *          recalculada; `false` en caso contrario.
   */
  #rebaseAnchorAt(area: HTMLElement, clientX: number, clientY: number): boolean {
    if (!this.#anchor) return false;
    const slot = area.querySelector<HTMLElement>(
      `.page-slot[data-page="${this.#anchor.page}"]`,
    );
    if (!slot) return false;
    const slotRect = slot.getBoundingClientRect();
    if (slotRect.width <= 0 || slotRect.height <= 0) return false;
    const areaRect = area.getBoundingClientRect();
    this.#anchor = {
      page: this.#anchor.page,
      relX: clientX - slotRect.left,
      relY: clientY - slotRect.top,
      oldWidth: slotRect.width,
      oldHeight: slotRect.height,
      viewportX: clientX - areaRect.left,
      viewportY: clientY - areaRect.top,
    };
    return true;
  }

  /**
   * Cierra el gesto de rueda activo, invalida su token, cancela `rAF` y
   * temporizadores pendientes y opcionalmente restaura el ancla final.
   *
   * @param preserveAnchor Si es `true` y la pestaña activa coincide con `#tabId`,
   *                       ejecuta una última restauración de scroll.
   */
  #finishWheel(preserveAnchor = false): void {
    this.#wheelToken++;
    this.#wheelTickPending = false;
    if (this.#wheelRaf) cancelAnimationFrame(this.#wheelRaf);
    clearTimeout(this.#wheelIdleTimer);
    this.#wheelRaf = 0;
    if (preserveAnchor) {
      const area = this.#area();
      const tab = getActiveTab();
      if (area && this.#anchor && tab?.id === this.#tabId) {
        restoreAnchor(area, this.#anchor);
      }
    }
    this.#anchor = null;
    this.#tabId = null;
    this.#wheelDelta = 0;
    this.#state = "idle";
    viewer.zooming = false;
    this.#markSettled();
  }
}
