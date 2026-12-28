/**
 * Store reactivo de la papelera de reciclaje interna.
 *
 * Encapsula la consulta, restauración (con formateo de avisos y traducción de
 * códigos de error estructurados del backend Tauri) y vaciado completo de la
 * papelera, sincronizando biblioteca y documentos tras restaurar elementos.
 */
import { listTrash, restoreFromTrash, emptyTrash } from "$lib/tauri/commands";
import type { TrashItem } from "$lib/types";
import { showToast } from "./toast.svelte";
import { reloadLibrary } from "./library.svelte";
import { reconcileDocuments } from "./documents.svelte";
import { listDocuments } from "$lib/tauri/commands";

/** Estado reactivo con los elementos actualmente presentes en la papelera. */
export const trash = $state<{ items: TrashItem[] }>({ items: [] });

/** Códigos de error y aviso estructurados emitidos por el backend de papelera. */
const TRASH_ERROR_CODES = {
  TRASH_PATH_COLLISION: "TRASH_PATH_COLLISION",
  TRASH_ID_COLLISION: "TRASH_ID_COLLISION",
  TRASH_MISSING_PARENT: "TRASH_MISSING_PARENT",
  TRASH_MISSING_RELATION: "TRASH_MISSING_RELATION",
  TRASH_NOT_FOUND: "TRASH_NOT_FOUND",
  TRASH_UNKNOWN_KIND: "TRASH_UNKNOWN_KIND",
} as const;

/**
 * Extrae el código estructurado y el mensaje de un error serializado como
 * `"CODIGO:mensaje"` por el backend.
 *
 * Casos contemplados:
 * - Si no hay separador `:` válido o el prefijo no pertenece a `TRASH_ERROR_CODES`,
 *   devuelve `code: null` y el texto original íntegro.
 *
 * @param raw Error desconocido capturado en una llamada IPC.
 * @returns Objeto con el código reconocido (o `null`) y el texto del mensaje.
 */
function parseBackendError(raw: unknown): { code: string | null; message: string } {
  const text = String(raw);
  const separator = text.indexOf(":");
  if (separator <= 0) return { code: null, message: text };
  const code = text.slice(0, separator);
  const message = text.slice(separator + 1);
  const known: string[] = Object.values(TRASH_ERROR_CODES);
  if (!known.includes(code)) return { code: null, message: text };
  return { code, message };
}

/**
 * Convierte un aviso crudo devuelto al restaurar en una frase legible para el usuario.
 *
 * Casos contemplados:
 * - Traduce el prefijo `TRASH_MISSING_RELATION:<relación>:<id>` a un mensaje descriptivo.
 * - Devuelve sin cambios cualquier aviso cuyo formato no reconozca.
 *
 * @param warning Cadena de aviso devuelta por `restoreFromTrash`.
 * @returns Texto legible listo para mostrarse en un toast.
 */
function formatRestoreWarning(warning: string): string {
  const prefix = `${TRASH_ERROR_CODES.TRASH_MISSING_RELATION}:`;
  if (warning.startsWith(prefix)) {
    const [, relation, id] = warning.split(":");
    return `Se omitió una relación ${relation ?? "desconocida"} inexistente${id ? ` (${id})` : ""}.`;
  }
  return warning;
}

/**
 * Recarga la lista de elementos en la papelera desde el backend.
 *
 * Casos contemplados:
 * - Ante error IPC, registra el fallo y conserva la lista previa en memoria.
 *
 * @returns Promesa resuelta al concluir la consulta.
 */
export async function refreshTrash(): Promise<void> {
  try {
    trash.items = await listTrash();
  } catch (error) {
    console.error("[trash] No se pudo cargar la papelera", error);
  }
}

/**
 * Restaura un elemento desde la papelera, sincroniza el estado global y muestra
 * retroalimentación al usuario (incluyendo avisos parciales o errores tipificados).
 *
 * Casos contemplados:
 * - Tras restaurar, ejecuta en paralelo `refreshTrash`, `reloadLibrary` y la
 *   reconciliación de documentos usando `Promise.allSettled` para no fallar todo
 *   si uno de los refrescos auxiliares da error.
 * - Si el backend devuelve avisos, los formatea y extiende el toast a 6000 ms.
 * - En caso de error con código de colisión o padre faltante, expone el mensaje
 *   exacto del backend; para `TRASH_NOT_FOUND` usa texto específico y para el
 *   resto un mensaje genérico.
 *
 * @param id Identificador del registro de papelera a restaurar.
 * @returns Promesa resuelta cuando concluyen restauración, refresco y notificación.
 */
export async function restoreItem(id: string): Promise<void> {
  try {
    const warnings = (await restoreFromTrash(id)) ?? [];
    await Promise.allSettled([
      refreshTrash(),
      reloadLibrary(),
      listDocuments().then((docs) => reconcileDocuments(docs)),
    ]);
    if (warnings.length > 0) {
      showToast(
        `Elemento restaurado con avisos: ${warnings.map(formatRestoreWarning).join(" ")}`,
        6000,
      );
    } else {
      showToast("Elemento restaurado.");
    }
  } catch (error) {
    console.error("[trash] No se pudo restaurar", error);
    const { code, message } = parseBackendError(error);
    // Los errores de colisión y padre ausente contienen detalles útiles del backend.
    const text = code === TRASH_ERROR_CODES.TRASH_PATH_COLLISION ||
      code === TRASH_ERROR_CODES.TRASH_ID_COLLISION ||
      code === TRASH_ERROR_CODES.TRASH_MISSING_PARENT
      ? message
      : code === TRASH_ERROR_CODES.TRASH_NOT_FOUND
      ? "El elemento ya no está en la papelera."
      : "No se pudo restaurar el elemento.";
    showToast(text, code ? 5000 : 2200);
  }
}

/**
 * Vacía definitivamente todos los elementos de la papelera y refresca la vista.
 *
 * Casos contemplados:
 * - Si falla el vaciado o la recarga posterior, registra el error y muestra un
 *   toast de fallo sin propagar la excepción.
 *
 * @returns Promesa resuelta al finalizar la operación y la notificación.
 */
export async function emptyAll(): Promise<void> {
  try {
    await emptyTrash();
    await refreshTrash();
    showToast("Papelera vaciada.");
  } catch (error) {
    console.error("[trash] No se pudo vaciar", error);
    showToast("No se pudo vaciar la papelera.");
  }
}
