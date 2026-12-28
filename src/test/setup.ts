/**
 * Configuración global del entorno de pruebas Vitest.
 * Registra matchers de jest-dom, stubs de observadores ausentes en jsdom y
 * mocks por defecto para los módulos IPC, eventos y ventana de Tauri.
 */
import "@testing-library/jest-dom/vitest";
import { vi } from "vitest";

/**
 * Implementación nula para observadores del navegador (`ResizeObserver` e
 * `IntersectionObserver`), que jsdom no proporciona pero los paneles requieren.
 */
class NoopObserver {
  /** Registra un elemento sin realizar ninguna acción en pruebas. */
  observe(): void {}
  /** Deja de observar un elemento sin realizar ninguna acción en pruebas. */
  unobserve(): void {}
  /** Desconecta el observador sin realizar ninguna acción en pruebas. */
  disconnect(): void {}
}
vi.stubGlobal("ResizeObserver", NoopObserver);
vi.stubGlobal("IntersectionObserver", NoopObserver);

// Registro mutable de respuestas simuladas por nombre de comando Tauri.
const invokeMocks = new Map<string, (args: unknown) => unknown>();

/**
 * Registra o sobrescribe el handler simulado para un comando IPC de Tauri.
 *
 * @param command Nombre exacto del comando que invoca el código bajo prueba.
 * @param handler Función que recibe los argumentos del comando y devuelve su resultado.
 *
 * Casos contemplados:
 * - Si ya existe un mock para `command`, se reemplaza silenciosamente.
 * - Si `handler` lanza de forma síncrona, el mock de `invoke` convierte la excepción en promesa rechazada.
 */
export function setInvokeMock(
  command: string,
  handler: (args: unknown) => unknown,
): void {
  invokeMocks.set(command, handler);
}

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn((command: string, args?: unknown) => {
    const handler = invokeMocks.get(command);
    // Rechazar comandos no registrados evita que una prueba pase con `undefined` accidental.
    if (!handler) {
      return Promise.reject(new Error(`[test] invoke("${command}") sin mock registrado`));
    }
    try {
      return Promise.resolve(handler(args));
    } catch (error) {
      return Promise.reject(error);
    }
  }),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn().mockResolvedValue(() => {}),
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    onDragDropEvent: vi.fn().mockResolvedValue(() => {}),
    onResized: vi.fn().mockResolvedValue(() => {}),
    onCloseRequested: vi.fn().mockResolvedValue(() => {}),
    isFullscreen: vi.fn().mockResolvedValue(false),
    destroy: vi.fn().mockResolvedValue(undefined),
  }),
}));
