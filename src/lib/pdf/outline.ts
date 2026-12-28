/**
 * Transformación del índice (bookmarks / outline) de un PDF desde la estructura
 * cruda de `pdfjs-dist` a un árbol plano y tipado con números de página base 1.
 */
import type { PDFDocumentProxy } from "pdfjs-dist";

/** Nodo normalizado del índice/tabla de contenidos de un documento PDF. */
export interface OutlineNode {
  /** Título visible de la entrada del índice. */
  title: string;
  /** Número de página destino (base 1), o `null` si no pudo resolverse. */
  page: number | null;
  /** Entradas hijas anidadas. */
  children: OutlineNode[];
  /** Indica si el PDF marca esta entrada en negrita. */
  bold: boolean;
}

/**
 * Resuelve un destino de índice PDF (nombre simbólico o arreglo explícito) a un
 * número de página base 1.
 *
 * @param pdf Proxy del documento PDF abierto.
 * @param dest Destino con nombre (`string`), arreglo explícito o `null`.
 * @returns Número de página base 1, o `null` si el destino no existe o no es resoluble.
 *
 * Casos límite:
 * - Destino nulo o arreglo vacío devuelve `null`.
 * - Si la primera entrada es un objeto de referencia PDF, se traduce mediante `getPageIndex`.
 * - Si la primera entrada es un índice numérico (base 0), se suma 1 directamente.
 * - Errores de pdf.js al consultar destinos o referencias rotas se absorben devolviendo `null`.
 */
async function resolveDest(
  pdf: PDFDocumentProxy,
  dest: string | unknown[] | null,
): Promise<number | null> {
  if (!dest) return null;

  let explicit: unknown[] | null = null;
  if (typeof dest === "string") {
    try {
      explicit = (await pdf.getDestination(dest)) as unknown[] | null;
    } catch {
      return null;
    }
  } else if (Array.isArray(dest)) {
    explicit = dest;
  }
  if (!explicit || explicit.length === 0) return null;

  const ref = explicit[0];
  try {
    if (typeof ref === "object" && ref !== null) {
      const idx = await pdf.getPageIndex(ref as Parameters<PDFDocumentProxy["getPageIndex"]>[0]);
      return idx + 1;
    }
    if (typeof ref === "number") return ref + 1;
  } catch {
    return null;
  }
  return null;
}

/**
 * Construye el árbol de índice completo de un documento PDF resolviendo cada
 * destino a su número de página base 1.
 *
 * @param pdf Proxy del documento PDF abierto.
 * @returns Arreglo raíz de nodos del índice; arreglo vacío si el PDF no contiene marcadores.
 *
 * Casos contemplados:
 * - Documentos sin outline devuelven `[]`.
 * - Entradas con título vacío usan `"Sin título"` como respaldo.
 * - Recorre recursivamente subárboles `item.items` de cualquier profundidad.
 */
export async function buildOutline(pdf: PDFDocumentProxy): Promise<OutlineNode[]> {
  const raw = await pdf.getOutline();
  if (!raw) return [];

  /**
   * Recorre recursivamente una lista de elementos de outline crudos de pdf.js.
   *
   * @param items Nivel actual de entradas del outline.
   * @returns Nodos normalizados con sus páginas resueltas y descendientes.
   */
  async function walk(items: typeof raw): Promise<OutlineNode[]> {
    const out: OutlineNode[] = [];
    for (const item of items ?? []) {
      const page = await resolveDest(pdf, item.dest);
      const children = item.items ? await walk(item.items) : [];
      out.push({
        title: item.title || "Sin título",
        page,
        children,
        bold: !!item.bold,
      });
    }
    return out;
  }

  return walk(raw);
}
