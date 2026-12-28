/**
 * Validación de extensiones de archivo admitidas por el visor de Ioun.
 */

// Extensiones normalizadas en minúsculas que la aplicación puede abrir actualmente.
const SUPPORTED_EXTENSIONS = ["pdf"] as const;

/**
 * Comprueba si la ruta proporcionada corresponde a un formato de documento soportado.
 *
 * @param path Ruta o nombre de archivo a evaluar.
 * @returns `true` si la extensión en minúsculas pertenece a `SUPPORTED_EXTENSIONS`.
 *
 * Casos contemplados:
 * - Es insensible a mayúsculas/minúsculas (p. ej. `.PDF` es válido).
 * - Si la ruta no contiene punto o termina en punto, extrae una cadena que no coincide (o coincide solo si la ruta completa fuera `"pdf"`).
 */
export function isSupportedDocument(path: string): boolean {
  const extension = path.toLowerCase().split(".").pop() ?? "";
  return (SUPPORTED_EXTENSIONS as readonly string[]).includes(extension);
}
