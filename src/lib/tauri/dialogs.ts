/**
 * Wrappers multiplataforma para diálogos de confirmación y alerta.
 * Usan el plugin nativo `@tauri-apps/plugin-dialog` dentro de Tauri y caen a
 * `window.confirm` / `window.alert` al ejecutarse en navegador o tests web.
 */
import { confirm as tauriConfirm, message as tauriMessage } from "@tauri-apps/plugin-dialog";
import { isTauri } from "$lib/platform";

/**
 * Muestra un diálogo de confirmación y devuelve la elección del usuario.
 *
 * @param message Texto principal mostrado en el cuadro de confirmación.
 * @param options Título y severidad opcionales (`title` por defecto `"Ioun"`, `kind` por defecto `"warning"`).
 * @returns `true` si el usuario confirmó; `false` si canceló.
 *
 * Casos contemplados:
 * - Fuera de Tauri delega en `window.confirm(message)` ignorando `title` y `kind`.
 */
export async function confirmDialog(
  message: string,
  options: { title?: string; kind?: "info" | "warning" | "error" } = {},
): Promise<boolean> {
  if (!isTauri()) return window.confirm(message);
  return tauriConfirm(message, {
    title: options.title ?? "Ioun",
    kind: options.kind ?? "warning",
  });
}

/**
 * Muestra un diálogo informativo o de error con un único botón de aceptación.
 *
 * @param message Texto principal mostrado en el diálogo.
 * @param options Título y severidad opcionales (`title` por defecto `"Ioun"`, `kind` por defecto `"info"`).
 *
 * Casos contemplados:
 * - Fuera de Tauri delega en `window.alert(message)` ignorando `title` y `kind`.
 */
export async function alertDialog(
  message: string,
  options: { title?: string; kind?: "info" | "warning" | "error" } = {},
): Promise<void> {
  if (!isTauri()) {
    window.alert(message);
    return;
  }
  await tauriMessage(message, {
    title: options.title ?? "Ioun",
    kind: options.kind ?? "info",
  });
}
