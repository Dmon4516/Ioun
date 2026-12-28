/**
 * Store reactivo del estado de sincronización de carpetas vinculadas.
 *
 * Refleja los eventos de progreso y pausa emitidos por el backend Tauri y
 * expone una ayuda para presentar el nombre compacto de la carpeta activa.
 */
import type { SyncProgress } from "$lib/tauri/events";

/** Estado visible del sync de carpetas vinculadas. */
export const syncStatus = $state<{ active: boolean; paused: boolean; path: string }>({
  active: false,
  paused: false,
  path: "",
});

/**
 * Actualiza el estado de sincronización a partir de un evento `SyncProgress`.
 *
 * Casos contemplados:
 * - Considera el sync activo únicamente durante la fase `"scan"`.
 * - Conserva el `path` anterior si el evento no incluye una ruta no vacía.
 *
 * @param progress Payload del evento de progreso emitido por el backend.
 */
export function applySyncProgress(progress: SyncProgress): void {
  syncStatus.active = progress.phase === "scan";
  if (progress.path) syncStatus.path = progress.path;
}

/**
 * Actualiza el indicador de pausa de la sincronización.
 *
 * Casos contemplados:
 * - Al pausar (`paused === true`), desactiva inmediatamente `syncStatus.active`
 *   para no mostrar un indicador de escaneo en curso contradictorio.
 *
 * @param paused `true` si la sincronización está en pausa.
 */
export function applySyncPaused(paused: boolean): void {
  syncStatus.paused = paused;
  if (paused) syncStatus.active = false;
}

/**
 * Extrae el nombre de la carpeta que se está sincronizando (el path completo no cabe).
 *
 * Casos contemplados:
 * - Soporta separadores POSIX (`/`) y Windows (`\`), eliminando barras finales.
 * - Devuelve cadena vacía si `syncStatus.path` está vacío.
 *
 * @returns Último segmento no vacío de la ruta o cadena vacía.
 */
export function syncingFolderName(): string {
  // Normaliza eliminando separadores finales antes de dividir por `/` o `\`.
  return syncStatus.path.replace(/[\\/]+$/, "").split(/[\\/]/).at(-1) ?? "";
}
