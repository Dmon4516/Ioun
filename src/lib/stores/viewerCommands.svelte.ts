/**
 * Módulo puente para comandos de navegación que cruzan `viewer` y `tabs`.
 *
 * Vive fuera de `viewer.svelte.ts` a propósito: `viewer` no debe depender de
 * `tabs` (que sí depende de `viewer` para estimar memoria). Este módulo es el
 * único punto donde ambos se tocan, y no lo importa ninguno de los dos.
 */
import { viewer, type ScrollAlign } from "./viewer.svelte";
import { getActiveTab, updateTabPage } from "./tabs.svelte";

/**
 * Solicita un scroll programático a una página. `Viewer.svelte` observa
 * `viewer.scrollTarget` y ejecuta el scroll real.
 *
 * Casos contemplados:
 * - Si existe una pestaña activa y su página difiere del destino, sincroniza
 *   `tab.page` inmediatamente preservando el zoom actual.
 * - Si no hay pestaña activa, aún fija `viewer.scrollTarget` sin lanzar error.
 *
 * @param page Número de página destino (base 1).
 * @param smooth Indica si la animación de scroll debe ser suave.
 * @param align Alineación vertical de la página dentro del viewport (`"top"` o `"center"`).
 */
export function requestScrollToPage(
  page: number,
  smooth = true,
  align: ScrollAlign = "top",
): void {
  viewer.scrollTarget = { page, smooth, align };
  const tab = getActiveTab();
  // Sincroniza el estado de la pestaña para que el indicador de página y el progreso no queden atrasados.
  if (tab && tab.page !== page) {
    updateTabPage(tab.id, page, tab.zoom);
  }
}
