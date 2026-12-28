/**
 * Constantes compartidas de geometría, zoom, desplazamiento y temporización
 * del visor de documentos de Ioun.
 */

/** Separación vertical y horizontal en píxeles entre páginas del visor. */
export const PAGE_GAP = 26;

/** Relleno superior del área del visor en píxeles para librar la barra superior. */
export const VIEWER_PADDING_TOP = 74;

/** Paso de desplazamiento del visor: algo menos de una pantalla (botones
 * arriba/abajo de la barra y Shift+flecha). */
export const SCROLL_STEP_PAGE = { fraction: 0.85, minPx: 80 };

/** Paso corto, para moverse "un poco" con las flechas del teclado. */
export const SCROLL_STEP_FINE = { fraction: 0.15, minPx: 40 };

/** Porcentaje mínimo de zoom permitido en el visor. */
export const MIN_ZOOM = 40;

/** Porcentaje máximo de zoom permitido en el visor. */
export const MAX_ZOOM = 999;

/** Proporción ancho/alto de reserva para páginas cuya geometría aún no se conoce. */
export const DEFAULT_ASPECT_RATIO = 760 / 1000;

/** Tiempo de inactividad en milisegundos tras el cual se da por terminada una ráfaga de rueda. */
export const WHEEL_IDLE_MS = 180;

/** Duración estándar en milisegundos para animaciones provocadas por comandos de navegación. */
export const COMMAND_DURATION_MS = 160;

/** Ventana de bloqueo en milisegundos para evitar que eventos de scroll intermedios sobrescriban el estado asentado. */
export const SETTLE_LOCK_MS = 160;
