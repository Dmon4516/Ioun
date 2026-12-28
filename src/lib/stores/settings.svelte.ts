/**
 * Store reactivo de configuración y apariencia de la aplicación.
 *
 * Gestiona la carga desde disco (`hydrateSettings`) con migración de claves
 * heredadas, persistencia con debounce (`saveSoon` / `flushSettings`), overrides
 * de color por tema y sincronización directa con atributos/clases del DOM.
 */
import type { Settings, ColorOverrides } from "$lib/types";
import { saveSettings as persist, loadSettings } from "$lib/tauri/commands";
import { hexWithAlpha, safeColor } from "$lib/utils/colors";
import { validateSettings } from "./settingsValidation";
import { COLOR_DEFS, DEFAULT_SETTINGS } from "./settingsDefaults";

export { COLOR_DEFS, DEFAULT_SETTINGS } from "./settingsDefaults";

/** Estado reactivo con los ajustes activos, inicializado con copia profunda de los defaults. */
export const settings = $state<Settings>(structuredClone(DEFAULT_SETTINGS));

/** Temporizador del guardado diferido (debounce de 300 ms). */
let saveTimer: ReturnType<typeof setTimeout> | null = null;

/**
 * Programa la persistencia de los ajustes tras 300 ms de inactividad para agrupar
 * cambios rápidos (como arrastrar controles deslizantes o selectores de color).
 *
 * Casos contemplados:
 * - Si ya existe un temporizador activo, lo reinicia.
 * - Captura y registra errores de persistencia sin rechazar ni interrumpir la UI.
 * - Usa `$state.snapshot(settings)` para serializar un objeto plano sin proxies de Svelte.
 */
function saveSoon(): void {
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    saveTimer = null;
    void persist($state.snapshot(settings)).catch((error: unknown) => {
      console.error("[settings] No se pudieron guardar los ajustes", error);
    });
  }, 300);
}

/**
 * Actualiza una clave concreta del store reactivo de ajustes y programa su guardado.
 *
 * @param key Clave válida del objeto `Settings`.
 * @param value Nuevo valor tipado para la clave indicada.
 */
export function updateSettings<K extends keyof Settings>(key: K, value: Settings[K]): void {
  settings[key] = value;
  saveSoon();
}

/**
 * Cancela el guardado diferido y persiste los ajustes inmediatamente.
 * Usado al cerrar la ventana para evitar perder cambios recientes.
 *
 * Casos contemplados:
 * - Captura errores de IPC y los registra en consola para no abortar el cierre.
 *
 * @returns Promesa resuelta cuando concluye el intento de guardado.
 */
export async function flushSettings(): Promise<void> {
  if (saveTimer) {
    clearTimeout(saveTimer);
    saveTimer = null;
  }
  await persist($state.snapshot(settings)).catch((error: unknown) => {
    console.error("[settings] No se pudieron guardar los ajustes al cerrar", error);
  });
}

/**
 * Restaura todos los ajustes a los valores por defecto, reaplica la apariencia
 * en el DOM y programa la persistencia en disco.
 */
export function resetSettingsToDefaults(): void {
  Object.assign(settings, structuredClone(DEFAULT_SETTINGS));
  applyAppearance();
  saveSoon();
}

/**
 * Define un color personalizado para un tema (`light` o `dark`) y programa el guardado.
 *
 * @param theme Tema destino donde se guarda el override.
 * @param key Clave del token de color dentro de `ColorOverrides`.
 * @param value Color en formato de cadena (habitualmente hexadecimal).
 */
export function setColorOverride(theme: "light" | "dark", key: keyof ColorOverrides, value: string): void {
  settings.colors[theme][key] = value;
  saveSoon();
}

/**
 * Elimina todos los colores personalizados de un tema y programa el guardado.
 *
 * @param theme Tema cuyos overrides se desean limpiar.
 */
export function resetColors(theme: "light" | "dark"): void {
  settings.colors[theme] = {};
  saveSoon();
}

/**
 * Resuelve el tema efectivo (`"light"` o `"dark"`) considerando la preferencia
 * del sistema cuando `themeMode` es `"system"`.
 *
 * @returns Tema efectivo activo en la interfaz.
 */
export function effectiveTheme(): "light" | "dark" {
  const mode = settings.themeMode;
  if (mode === "system") {
    return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  }
  return mode === "light" ? "light" : "dark";
}

/**
 * Consulta si el sistema operativo prefiere esquema de color oscuro mediante `matchMedia`.
 *
 * @returns `true` cuando el sistema reporta `prefers-color-scheme: dark`.
 */
function systemPrefersDark(): boolean {
  return window.matchMedia("(prefers-color-scheme: dark)").matches;
}

/**
 * Aplica al documento HTML el tema efectivo, las variables CSS de color
 * personalizadas y las clases/atributos de apariencia del `body`.
 *
 * Casos contemplados:
 * - Intenta reflejar el tema en `localStorage` para el script anti-FOUC de
 *   `index.html`, ignorando fallos si el almacenamiento no está disponible.
 * - Trata de forma especial `barColor` (opaco y traslúcido), `selectionColor`
 *   y `activeBgColor` (mezclas con transparencia usando `color-mix`).
 * - Elimina las variables CSS personalizadas cuando un override se vacía o falta.
 */
export function applyAppearance(): void {
  const root = document.documentElement;
  const theme = effectiveTheme();
  root.dataset.theme = theme;
  try {
    // Espejo del tema para el script inline de `index.html`, que lo aplica antes
    // del primer pintado. La clave está duplicada allí a propósito: ese script
    // no puede importar nada.
    localStorage.setItem("ioun-theme", theme);
  } catch {
    // Sin localStorage el tema se aplica igual, solo se pierde el anti-FOUC.
  }
  const overrides = settings.colors[theme] ?? {};

  for (const def of COLOR_DEFS) {
    const value = overrides[def.key];
    if (def.key === "barColor") {
      // Las barras usan variante esmerilada (alfa E6) y variante opaca.
      if (value) {
        root.style.setProperty("--custom-bar-frosted", hexWithAlpha(value, "E6"));
        root.style.setProperty("--custom-bar-opaque", value);
      } else {
        root.style.removeProperty("--custom-bar-frosted");
        root.style.removeProperty("--custom-bar-opaque");
      }
      continue;
    }
    if (def.key === "selectionColor") {
      // Necesita transparencia para que se lea el texto que hay debajo.
      if (value) {
        root.style.setProperty("--selection-bg", `color-mix(in srgb, ${safeColor(value)} ${def.alpha ?? 34}%, transparent)`);
      } else {
        root.style.removeProperty("--selection-bg");
      }
      continue;
    }
    if (def.key === "activeBgColor") {
      // Mezcla con transparencia para mantener legibilidad sobre hover/activo.
      if (value) {
        root.style.setProperty("--bg-active", `color-mix(in srgb, ${safeColor(value)} ${def.alpha ?? 14}%, transparent)`);
      } else {
        root.style.removeProperty("--bg-active");
      }
      continue;
    }
    if (value && def.cssVar) root.style.setProperty(def.cssVar, value);
    else if (def.cssVar) root.style.removeProperty(def.cssVar);
  }

  // Sincroniza clases utilitarias y modo de rutas sobre `document.body`.
  document.body.classList.toggle("opaque-surfaces", settings.surfaceStyle === "opaque");
  document.body.classList.toggle("hide-titlebar-always", settings.titlebarVisibility === "always");
  document.body.classList.toggle("hide-titlebar-auto", settings.titlebarVisibility === "auto");
  document.body.classList.toggle("hide-titlebar-fullscreen", settings.titlebarVisibility === "fullscreen");
  document.body.classList.toggle("no-titlebar-path", !settings.showTitlebarPath);
  document.body.classList.toggle("hide-icons", !settings.showIcons);
  document.body.dataset.pathsMode = settings.pathDisplay;
}

/**
 * Resuelve el tema objetivo para edición de paleta de colores.
 *
 * @returns `"light"` o `"dark"` según `themeMode` y preferencia del sistema.
 */
function pickColorTheme(): "light" | "dark" {
  const mode = settings.themeMode;
  if (mode === "system") return systemPrefersDark() ? "dark" : "light";
  return mode === "light" ? "light" : "dark";
}

/**
 * Devuelve el tema (`"light"` o `"dark"`) sobre el que operan actualmente los
 * controles de personalización de color.
 *
 * @returns Tema activo de edición.
 */
export function currentEditTheme(): "light" | "dark" {
  return pickColorTheme();
}

/**
 * Comprueba si un tema tiene al menos un color personalizado no vacío.
 *
 * @param theme Tema a inspeccionar (`"light"` o `"dark"`).
 * @returns `true` si existe alguna entrada de cadena con longitud mayor que cero.
 */
export function hasCustomColors(theme: "light" | "dark"): boolean {
  const c = settings.colors[theme];
  return Object.values(c).some((v) => typeof v === "string" && v.length > 0);
}

/**
 * Carga los ajustes persistidos en el backend, los valida, migra claves antiguas
 * de visibilidad de barra de título y aplica la apariencia resultante.
 *
 * Casos contemplados:
 * - Si `loadSettings()` falla o devuelve `null`, primitivos o un arreglo, mantiene
 *   los valores por defecto y aplica igualmente la apariencia.
 * - Migra las propiedades heredadas `hideTitlebarInReading`,
 *   `hideTitlebarInFullscreen` y `trafficHideFullscreen` solo cuando
 *   `titlebarVisibility` no está definida en el JSON cargado.
 *
 * @returns Promesa resuelta al finalizar la hidratación y aplicación al DOM.
 */
export async function hydrateSettings(): Promise<void> {
  let stored: Awaited<ReturnType<typeof loadSettings>> = null;
  try {
    stored = await loadSettings();
  } catch (error) {
    console.error("[settings] No se pudieron leer los ajustes", error);
  }
  // `loadSettings` reads JSON from the backend; old/corrupt versions may
  // return primitives or arrays, which must not reach the migration below.
  if (stored && typeof stored === "object" && !Array.isArray(stored)) {
    const restored = validateSettings(stored);
    // Migración desde flags booleanos heredados hacia el enum `titlebarVisibility`.
    const legacyReading = Reflect.get(stored, "hideTitlebarInReading");
    const legacyFullscreen = Reflect.get(stored, "hideTitlebarInFullscreen");
    if (Reflect.get(stored, "titlebarVisibility") === undefined) {
      if (legacyReading === true && legacyFullscreen === true) {
        restored.titlebarVisibility = "always";
      } else if (legacyReading === true) {
        restored.titlebarVisibility = "auto";
      } else if (legacyFullscreen === true || Reflect.get(stored, "trafficHideFullscreen") === true) {
        restored.titlebarVisibility = "fullscreen";
      } else if (legacyReading === false || legacyFullscreen === false) {
        restored.titlebarVisibility = "never";
      }
    }
    Object.assign(settings, restored);
  }
  applyAppearance();
}
