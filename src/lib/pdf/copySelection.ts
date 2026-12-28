/**
 * Normalización del texto copiado desde la capa de texto de pdf.js.
 *
 * Intercepta el evento global `copy` cuando la selección activa pertenece a un
 * contenedor `.page-text-layer`, opcionalmente descarta líneas repetidas que
 * coincidan con marcas de agua y reconstruye párrafos uniendo líneas partidas
 * por el layout visual del PDF.
 */
import { settings } from "$lib/stores/settings.svelte";

/**
 * Normaliza el texto copiado desde la capa de texto.
 *
 * pdf.js crea un `span` por línea visual, así que copiar un párrafo entrega un
 * salto de línea entre cada línea. Aquí se unen las líneas que pertenecen al
 * mismo párrafo con un espacio, y se mantiene el salto solo cuando la línea
 * anterior cierra frase (`.`, `!`, `?`, `:`, `;`, guion de diálogo) o la
 * siguiente empieza en mayúscula. El guion de separación silábica se elimina.
 *
 * @param raw Texto plano tal como lo devuelve la selección del navegador.
 * @param ignoreWatermark Si es `true`, filtra líneas repetidas que cumplen la heurística de marca de agua.
 * @returns Texto normalizado con párrafos reconstruidos y saltos limpios.
 *
 * Casos contemplados:
 * - Entradas con saltos CRLF (`\r\n`) o LF (`\n`).
 * - Cadena vacía: devuelve cadena vacía.
 * - `ignoreWatermark` desactivado: omite el filtrado y solo recompone párrafos.
 */
export function normalizeCopiedText(raw: string, ignoreWatermark: boolean): string {
  const lines = raw.split(/\r?\n/);
  const filtered = ignoreWatermark ? dropWatermarkLines(lines) : lines;
  return joinParagraphLines(filtered);
}

/**
 * Quita las líneas que se repiten idénticas varias veces, que es la firma de una
 * marca de agua (aparece una vez por página). Es una heurística conservadora: se
 * exige al menos dos apariciones, longitud ≤ 80 y sin dígitos, para no tocar
 * encabezados numerados ni texto legítimo.
 *
 * @param lines Líneas de texto ya divididas por salto de línea.
 * @returns Subconjunto de líneas sin aquellas consideradas marca de agua.
 *
 * Casos límite:
 * - Las líneas en blanco siempre se preservan porque actúan como separadores de párrafo.
 * - Las líneas con más de 80 caracteres o que contienen dígitos se excluyen del conteo y se conservan.
 * - Una línea que aparece una sola vez se mantiene íntegra.
 */
function dropWatermarkLines(lines: string[]): string[] {
  const counts = new Map<string, number>();
  // Primera pasada: contar únicamente candidatas plausibles a marca de agua.
  for (const line of lines) {
    const key = line.trim();
    if (!key || key.length > 80 || /\d/.test(key)) continue;
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  // Segunda pasada: conservar vacías, no candidatas y candidatas con menos de dos apariciones.
  return lines.filter((line) => {
    const key = line.trim();
    return !key || !counts.has(key) || (counts.get(key) ?? 0) < 2;
  });
}

/**
 * Recompone párrafos uniendo líneas visuales que pertenecen a una misma frase.
 *
 * Agrupa bloques separados por líneas vacías y los une con doble salto de línea
 * (`\n\n`). Dentro de un bloque decide en cada transición si unir sin espacio
 * (guion de corte silábico), con espacio (continuación en minúscula/número/signo
 * de apertura tras línea abierta) o con salto simple (cierre de frase o inicio
 * en mayúscula).
 *
 * @param lines Secuencia de líneas filtradas.
 * @returns Texto con párrafos reconstruidos y espacios finales eliminados por línea.
 *
 * Casos contemplados:
 * - Múltiples líneas vacías consecutivas no producen párrafos vacíos intermedios.
 * - Guion final (`-`) elimina el guion y concatena directamente la siguiente línea.
 * - Líneas con solo espacios en blanco se tratan como separador de párrafo.
 * - El último párrafo acumulado se añade explícitamente al salir del bucle.
 */
function joinParagraphLines(lines: string[]): string {
  const paragraphs: string[] = [];
  let current = "";
  let previousEndsOpen = false;

  for (const rawLine of lines) {
    // Elimina únicamente espacios al final para no alterar indentación relevante al inicio.
    const line = rawLine.replace(/\s+$/, "");
    if (line === "") {
      if (current !== "") paragraphs.push(current);
      current = "";
      previousEndsOpen = false;
      continue;
    }
    if (current === "") {
      current = line;
    } else if (current.endsWith("-")) {
      // Separación silábica al final de línea: unir sin espacio.
      current = current.slice(0, -1) + line;
    } else if (previousEndsOpen && /^[a-záéíóúñü0-9("'¿¡]/.test(line)) {
      // La frase anterior no cierra y esta sigue en minúscula: misma frase.
      current += " " + line;
    } else {
      // Cierre de frase o inicio en mayúscula: párrafo nuevo (salto simple).
      current += "\n" + line;
    }
    // Se considera abierta si no termina en puntuación de cierre ni raya de diálogo.
    previousEndsOpen = !/[.!?:;¿¡"—]\s*$/.test(line);
  }
  if (current !== "") paragraphs.push(current);
  return paragraphs.join("\n\n");
}

/**
 * Comprueba si la selección actual del documento se origina dentro de la capa
 * de texto del visor PDF (`.page-text-layer`).
 *
 * @returns `true` si el nodo ancla de la selección desciende de `.page-text-layer`.
 *
 * Casos límite:
 * - Sin selección disponible o sin rangos (`rangeCount === 0`): devuelve `false`.
 * - Si `anchorNode` es un nodo de texto, sube a `parentElement` antes de usar `closest()`.
 */
function selectionIsInTextLayer(): boolean {
  const selection = window.getSelection();
  if (!selection || selection.rangeCount === 0) return false;
  const node = selection.anchorNode;
  const element = node instanceof Element ? node : node?.parentElement;
  return element?.closest(".page-text-layer") != null;
}

/**
 * Manejador del evento `copy` que reescribe `text/plain` en el portapapeles
 * cuando el usuario copia texto seleccionado desde el visor PDF.
 *
 * @param event Evento de portapapeles disparado por el navegador.
 *
 * Casos contemplados:
 * - Selección fuera de `.page-text-layer` o texto vacío: no interfiere.
 * - Si el texto normalizado coincide con el original: evita llamar a `preventDefault()`.
 * - Aplica la preferencia vigente `settings.ignoreWatermarkOnCopy`.
 */
function onCopy(event: ClipboardEvent): void {
  if (!selectionIsInTextLayer()) return;
  const raw = window.getSelection()?.toString() ?? "";
  if (!raw) return;
  const normalized = normalizeCopiedText(raw, settings.ignoreWatermarkOnCopy);
  if (normalized === raw) return;
  event.preventDefault();
  event.clipboardData?.setData("text/plain", normalized);
}

/** Guarda global para garantizar un único listener `copy` activo en el documento. */
let installed = false;

/**
 * Instala el único manejador global de copiado del visor. Es idempotente:
 * llamadas sucesivas mientras siga instalado no registran listeners duplicados.
 *
 * @returns Función de limpieza que desinstala el listener y restablece el estado interno.
 *
 * Casos límite:
 * - Si ya estaba instalado, devuelve una función vacía (`() => {}`) para que
 *   el invocador duplicado no retire por error el listener original.
 */
export function installPdfCopyNormalization(): () => void {
  if (installed) return () => {};
  installed = true;
  document.addEventListener("copy", onCopy);
  return () => {
    installed = false;
    document.removeEventListener("copy", onCopy);
  };
}
