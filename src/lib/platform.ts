/**
 * Detección del entorno de ejecución (web o Tauri) y del sistema operativo
 * actual, con sincronización sobre `document.documentElement.dataset.platform`
 * para habilitar reglas CSS y comportamiento específico por plataforma.
 */
const TAURI_INTERNALS = "__TAURI_INTERNALS__";

/**
 * Indica si la aplicación se está ejecutando dentro del runtime de Tauri.
 *
 * @returns `true` cuando `window.__TAURI_INTERNALS__` está presente.
 *
 * Casos contemplados:
 * - En entornos sin DOM (SSR o tests Node puros) devuelve `false` sin lanzar.
 */
export function isTauri(): boolean {
  return typeof window !== "undefined" && TAURI_INTERNALS in window;
}

/**
 * Estima de forma síncrona la plataforma actual a partir del `userAgent`.
 * Se usa antes del montaje para aplicar estilos de plataforma sin esperar IPC.
 *
 * @returns Identificador normalizado (`"web"`, `"macos"`, `"windows"`, `"android"`, `"ios"`, `"linux"` o `"unknown"`).
 *
 * Casos contemplados:
 * - Fuera de Tauri devuelve `"web"` inmediatamente.
 * - Comprueba Android antes que Linux porque muchos `userAgent` de Android incluyen `"linux"`.
 * - Si no coincide con ninguna firma conocida devuelve `"unknown"`.
 */
export function detectPlatformSync(): string {
  if (!isTauri()) return "web";
  const userAgent = navigator.userAgent.toLowerCase();
  if (userAgent.includes("mac os") || userAgent.includes("macintosh") || userAgent.includes("darwin")) return "macos";
  if (userAgent.includes("windows")) return "windows";
  // Android debe evaluarse antes que Linux porque comparte esa subcadena en el userAgent.
  if (userAgent.includes("android")) return "android";
  if (userAgent.includes("iphone") || userAgent.includes("ipad") || userAgent.includes("ipod")) return "ios";
  if (userAgent.includes("linux") || userAgent.includes("x11")) return "linux";
  return "unknown";
}

/**
 * Confirma el sistema operativo con `@tauri-apps/plugin-os` cuando está en
 * Tauri y actualiza `document.documentElement.dataset.platform`.
 *
 * @returns Promesa resuelta con el identificador final de plataforma.
 *
 * Casos contemplados:
 * - Reutiliza `dataset.platform` si ya fue inicializado; en caso contrario usa `detectPlatformSync()`.
 * - Si falla la importación dinámica o la llamada al plugin de Tauri, conserva el valor heurístico y emite un aviso.
 */
export async function detectPlatform(): Promise<string> {
  let detected = document.documentElement.dataset.platform || detectPlatformSync();
  if (isTauri()) {
    try {
      // Importación dinámica para evitar cargar el plugin nativo en builds o tests web.
      const { platform } = await import("@tauri-apps/plugin-os");
      detected = await platform();
    } catch (error) {
      console.warn("[platform] No se pudo confirmar el sistema operativo con Tauri", error);
    }
  }
  document.documentElement.dataset.platform = detected;
  return detected;
}

/**
 * Obtiene la plataforma cacheada actualmente en el atributo `data-platform`.
 *
 * @returns Identificador almacenado en el documento o `"web"` como respaldo.
 *
 * Casos contemplados:
 * - Sin `document` (entornos no DOM) o sin `dataset.platform` definido devuelve `"web"`.
 */
export function currentPlatform(): string {
  return typeof document === "undefined" ? "web" : document.documentElement.dataset.platform ?? "web";
}

/**
 * Comprueba si la plataforma activa cacheada corresponde a macOS.
 *
 * @returns `true` si `currentPlatform()` es exactamente `"macos"`.
 */
export function isMac(): boolean {
  return currentPlatform() === "macos";
}
