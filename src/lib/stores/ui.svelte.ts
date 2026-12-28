/**
 * Store reactivo del estado global de la interfaz de usuario.
 *
 * Agrupa la visibilidad de paneles (inspector, sidebar, lectura, búsqueda,
 * ajustes, papelera), la marca de última actividad para hibernación por
 * inactividad, el modo de vista del sidebar, el peek temporal y el menú contextual.
 */
import type { PanelName } from "$lib/types";

/** Descriptor de una acción individual dentro del menú contextual flotante. */
export interface ContextItem {
  /** Texto visible de la opción. */
  label: string;
  /** Marca visual para acciones destructivas. */
  danger?: boolean;
  /** Callback que se ejecuta al seleccionar la opción. */
  action: () => void;
}

/** Estado reactivo principal de la disposición y los modales de la interfaz. */
export const ui = $state({
  inspector: null as PanelName | null,
  showSidebar: true,
  reading: false,
  toolbarHidden: false,
  searchOpen: false,
  settingsOpen: false,
  trashOpen: false,
  lastActivity: Date.now(),
});

/** Modo de navegación activo en el panel lateral (`"tabs"` o `"categories"`). */
export const sidebarView = $state<{ mode: "tabs" | "categories" }>({
  mode: "tabs",
});

/** Estado temporal de asomo (peek) de la barra lateral cuando está oculta. */
export const sidebarPeek = $state<{ active: boolean }>({
  active: false,
});

/** Estado reactivo del menú contextual flotante (posición, visibilidad e ítems). */
export const contextMenu = $state<{
  open: boolean;
  x: number;
  y: number;
  items: ContextItem[];
}>({
  open: false,
  x: 0,
  y: 0,
  items: [],
});

/**
 * Abre el menú contextual en las coordenadas indicadas con la lista de acciones dada.
 *
 * @param x Coordenada horizontal en píxeles de la ventana.
 * @param y Coordenada vertical en píxeles de la ventana.
 * @param items Opciones que se mostrarán en el menú.
 */
export function showContextMenu(x: number, y: number, items: ContextItem[]): void {
  contextMenu.x = x;
  contextMenu.y = y;
  contextMenu.items = items;
  contextMenu.open = true;
}

/**
 * Cierra el menú contextual y vacía sus acciones para liberar referencias a cierres.
 */
export function hideContextMenu(): void {
  contextMenu.open = false;
  contextMenu.items = [];
}

/**
 * Alterna el panel del inspector: lo cierra si ya estaba activo o abre el solicitado.
 *
 * @param panel Nombre del panel lateral del inspector.
 */
export function toggleInspector(panel: PanelName): void {
  ui.inspector = ui.inspector === panel ? null : panel;
}

/**
 * Fuerza la apertura del panel del inspector indicado.
 *
 * @param panel Nombre del panel a mostrar.
 */
export function openInspector(panel: PanelName): void {
  ui.inspector = panel;
}

/**
 * Cierra cualquier panel abierto del inspector.
 */
export function closeInspector(): void {
  ui.inspector = null;
}

/**
 * Invierte la visibilidad de la barra lateral principal.
 */
export function toggleSidebar(): void {
  ui.showSidebar = !ui.showSidebar;
}

/**
 * Alterna el modo lectura.
 *
 * Casos contemplados:
 * - Al activar el modo lectura, cierra automáticamente el inspector lateral
 *   para despejar el área del documento.
 */
export function toggleReading(): void {
  ui.reading = !ui.reading;
  if (ui.reading) ui.inspector = null;
}

/**
 * Registra la marca temporal de la última interacción del usuario, usada para
 * decidir cuándo hibernar pestañas inactivas.
 */
export function markActivity(): void {
  ui.lastActivity = Date.now();
}
