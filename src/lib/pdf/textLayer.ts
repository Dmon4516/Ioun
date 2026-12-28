/**
 * Utilidad ligera para extraer fragmentos de texto posicionados desde un
 * `PDFPageProxy` sin construir una capa DOM de pdf.js.
 */
import type { PDFPageProxy } from "pdfjs-dist";

/** Fragmento de texto extraído con su posición de traslación y dimensiones. */
export interface TextItem {
  /** Contenido textual del fragmento. */
  str: string;
  /** Coordenada horizontal (`transform[4]`) en el sistema de coordenadas del PDF. */
  x: number;
  /** Coordenada vertical (`transform[5]`) en el sistema de coordenadas del PDF. */
  y: number;
  /** Ancho del fragmento reportado por pdf.js. */
  width: number;
  /** Alto del fragmento reportado por pdf.js. */
  height: number;
}

/**
 * Extrae todos los elementos textuales de una página PDF junto con su posición
 * y tamaño básicos.
 *
 * @param page Proxy de la página PDF a inspeccionar.
 * @returns Lista de fragmentos de texto normalizados.
 *
 * Casos límite:
 * - Ignora entradas de `content.items` que no sean texto (`TextMarkedContent`, sin propiedad `str`).
 * - Si `transform[4]` o `transform[5]` están ausentes, usa `0` como respaldo.
 */
export async function extractText(page: PDFPageProxy): Promise<TextItem[]> {
  const content = await page.getTextContent();
  const items: TextItem[] = [];
  for (const item of content.items) {
    // pdf.js mezcla marcadores estructurales sin `str` con fragmentos de texto.
    if (!("str" in item)) continue;
    const t = item.transform;
    items.push({
      str: item.str,
      x: t[4] ?? 0,
      y: t[5] ?? 0,
      width: item.width,
      height: item.height,
    });
  }
  return items;
}
