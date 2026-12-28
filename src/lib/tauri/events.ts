/**
 * Suscripciones tipadas a los eventos emitidos por la ventana y el backend de
 * Tauri (arrastre de archivos externos, cambios de biblioteca, sincronización,
 * fallos de arranque, apertura externa y estado de pantalla completa).
 */
import { getCurrentWindow } from "@tauri-apps/api/window";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Datos entregados cuando el usuario suelta archivos del sistema sobre la ventana. */
export interface FileDropPayload {
  /** Rutas absolutas de los archivos soltados. */
  paths: string[];
  /** Coordenadas del cursor en el momento del drop. */
  position: { x: number; y: number };
}

/**
 * Escucha el evento nativo de soltar archivos externos sobre la ventana actual.
 *
 * @param handler Callback invocado únicamente en la fase `"drop"` con rutas y posición.
 * @returns Función asíncrona para cancelar la suscripción.
 *
 * Casos contemplados:
 * - Ignora fases intermedias (`enter`, `over`, `leave`) de `onDragDropEvent`.
 */
export async function onFileDrop(handler: (payload: FileDropPayload) => void): Promise<UnlistenFn> {
  return getCurrentWindow().onDragDropEvent((event) => {
    if (event.payload.type === "drop") {
      handler({ paths: event.payload.paths, position: event.payload.position });
    }
  });
}

/**
 * Se suscribe a notificaciones `"library-changed"` emitidas por el backend.
 *
 * @param handler Callback ejecutado cuando cambia la estructura o metadatos de la biblioteca.
 * @returns Función para cancelar la suscripción.
 */
export async function onLibraryChanged(handler: () => void): Promise<UnlistenFn> {
  return listen("library-changed", handler);
}

/** Estado de avance de una operación de sincronización de carpetas vinculadas. */
export interface SyncProgress {
  phase: "scan" | "done" | "error";
  path?: string;
  message?: string;
  changed?: boolean;
}

/**
 * Escucha el progreso del sync de carpetas vinculadas (`"sync-progress"`).
 *
 * @param handler Callback que recibe cada payload `SyncProgress`.
 * @returns Función para cancelar la suscripción.
 */
export async function onSyncProgress(
  handler: (progress: SyncProgress) => void,
): Promise<UnlistenFn> {
  return listen<SyncProgress>("sync-progress", (event) => handler(event.payload));
}

/**
 * Escucha los cambios de estado de pausa del sincronizador (`"sync-paused"`).
 *
 * @param handler Callback invocado con `true` si el sync está pausado o `false` si se reanudó.
 * @returns Función para cancelar la suscripción.
 */
export async function onSyncPaused(
  handler: (paused: boolean) => void,
): Promise<UnlistenFn> {
  return listen<boolean>("sync-paused", (event) => handler(event.payload));
}

/**
 * Avisa cuando el backend no pudo inicializar la base de datos (`"db-init-failed"`).
 *
 * @param handler Callback que recibe el mensaje descriptivo del fallo.
 * @returns Función para cancelar la suscripción.
 */
export async function onDbInitFailed(
  handler: (message: string) => void,
): Promise<UnlistenFn> {
  return listen<string>("db-init-failed", (event) => handler(event.payload));
}

/**
 * Avisa cuando el observador de archivos del backend no pudo arrancar (`"watcher-init-failed"`).
 *
 * @param handler Callback que recibe el mensaje descriptivo del fallo.
 * @returns Función para cancelar la suscripción.
 */
export async function onWatcherInitFailed(
  handler: (message: string) => void,
): Promise<UnlistenFn> {
  return listen<string>("watcher-init-failed", (event) => handler(event.payload));
}

/**
 * Escucha solicitudes del sistema operativo para abrir un archivo externo (`"open-file-external"`).
 *
 * @param handler Callback que recibe la ruta absoluta del archivo solicitado.
 * @returns Función para cancelar la suscripción.
 */
export async function onExternalFileOpen(
  handler: (path: string) => void,
): Promise<UnlistenFn> {
  return listen<string>("open-file-external", (event) => handler(event.payload));
}

/**
 * Avisa del estado de pantalla completa de la ventana.
 * En macOS el semáforo desaparece y su hueco queda libre para el título.
 *
 * @param handler Callback invocado inicialmente y tras cada redimensionado con el estado actual.
 * @returns Función para dejar de escuchar los cambios de tamaño.
 *
 * Casos contemplados:
 * - Tauri no ofrece un evento dedicado en todas las plataformas, por lo que consulta `win.isFullscreen()` al suscribirse y en cada `onResized`.
 * - Si la consulta `isFullscreen()` falla, registra un aviso y no interrumpe la suscripción.
 */
export async function onFullscreenChange(handler: (fullscreen: boolean) => void): Promise<UnlistenFn> {
  const win = getCurrentWindow();
  // Consulta bajo demanda el estado real tras cada resize y al inicializar.
  const sync = async () => {
    try {
      handler(await win.isFullscreen());
    } catch (error) {
      console.warn("[window] No se pudo consultar la pantalla completa", error);
    }
  };
  const unlisten = await win.onResized(() => void sync());
  await sync();
  return unlisten;
}
