/**
 * Registro de páginas protegidas contra la expulsión del caché LRU de
 * `renderPage.ts`.
 *
 * Una página se considera protegida mientras es visible en el visor o tiene un
 * render en curso, evitando que `page.cleanup()` invalide recursos activos.
 */

/**
 * Conjunto global de claves `"${docId}:${page}"` actualmente protegidas.
 *
 * Vive fuera de pdf.js para poder limpiarlo sin tocar el caché de páginas.
 */
const protectedPages = new Set<string>();

/**
 * Construye la clave compuesta única para una página de un documento.
 *
 * @param docId Identificador único del documento.
 * @param page Número de página (base 1).
 * @returns Clave con formato `"docId:page"`.
 */
function key(docId: string, page: number): string {
  return `${docId}:${page}`;
}

/**
 * Marca una página como protegida para impedir que el LRU la expulse o limpie.
 *
 * @param docId Identificador único del documento.
 * @param page Número de página (base 1).
 */
export function protectPage(docId: string, page: number): void {
  protectedPages.add(key(docId, page));
}

/**
 * Retira la protección de una página, permitiendo que el LRU la expulse o
 * que `cleanupPage` libere sus recursos.
 *
 * @param docId Identificador único del documento.
 * @param page Número de página (base 1).
 */
export function unprotectPage(docId: string, page: number): void {
  protectedPages.delete(key(docId, page));
}

/**
 * Comprueba si una página está actualmente protegida.
 *
 * @param docId Identificador único del documento.
 * @param page Número de página (base 1).
 * @returns `true` si la página figura en el conjunto de protegidas.
 */
export function isPageProtected(docId: string, page: number): boolean {
  return protectedPages.has(key(docId, page));
}

/**
 * Limpia todas las entradas de protección de un documento. Usar al cerrarlo
 * o hibernarlo.
 *
 * @param docId Identificador único del documento.
 *
 * Casos límite:
 * - Recolecta primero las claves coincidentes en un arreglo temporal para no
 *   depender de borrados durante la iteración del `Set`.
 * - Usa el prefijo `"${docId}:"` para no afectar otros documentos con prefijo similar.
 */
export function clearProtectedPages(docId: string): void {
  const prefix = `${docId}:`;
  const stale: string[] = [];
  for (const entry of protectedPages) {
    if (entry.startsWith(prefix)) stale.push(entry);
  }
  for (const entry of stale) protectedPages.delete(entry);
}
