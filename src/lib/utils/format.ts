/**
 * Funciones de formateo para mostrar rutas abreviadas, títulos de documento,
 * tamaños de archivo y nombres de sección en la interfaz.
 */

/**
 * Resume la ruta de carpetas padre de un archivo respetando una profundidad máxima.
 *
 * @param path Ruta como cadena (separadores `/` o `\`) o como arreglo de segmentos.
 * @param maxDepth Número máximo de carpetas finales a mostrar; `<= 0` muestra la ruta completa.
 * @returns Cadena separada por `" / "`, con prefijo `"… / "` cuando se recorta.
 *
 * Casos contemplados:
 * - Siempre descarta el último segmento (el nombre del archivo) mediante `pop()`.
 * - Si tras descartar el archivo no quedan carpetas padre, devuelve `""`.
 * - No muta el arreglo original cuando `path` se pasa como `string[]`.
 */
export function pathSummary(path: string[] | string, maxDepth: number): string {
  const arr = Array.isArray(path)
    ? [...path]
    : String(path).split(/[\\/]/).filter(Boolean);
  // Descarta el nombre de archivo para resumir únicamente los directorios contenedores.
  arr.pop();
  if (!arr.length) return "";
  if (!maxDepth || maxDepth <= 0) return arr.join(" / ");
  if (arr.length <= maxDepth) return arr.join(" / ");
  return `… / ${arr.slice(-maxDepth).join(" / ")}`;
}

/**
 * Devuelve el título del documento mostrando u ocultando la extensión final.
 *
 * @param title Nombre o título original del documento.
 * @param showExt Si es `true`, conserva el texto completo; si es `false`, elimina una extensión de 1 a 6 caracteres alfanuméricos.
 * @returns Título listo para mostrar en pantalla.
 */
export function displayTitle(title: string, showExt: boolean): string {
  if (showExt) return title;
  return title.replace(/\.[a-zA-Z0-9]{1,6}$/, "");
}

/**
 * Formatea una cantidad de bytes en una unidad legible (`B`, `KB`, `MB`, `GB`).
 *
 * @param bytes Tamaño en bytes o `null` cuando no está disponible.
 * @returns Representación textual formateada o `"—"` si `bytes` es `null`/`undefined`.
 *
 * Casos contemplados:
 * - Usa base binaria (1024).
 * - Muestra 0 decimales en bytes, 1 decimal en KB/MB y 2 decimales en GB.
 */
export function formatBytes(bytes: number | null): string {
  if (bytes == null) return "—";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GB`;
}

/**
 * Devuelve una etiqueta descriptiva de sección rotando sobre un catálogo fijo
 * de nombres académicos estándar.
 *
 * @param section Índice de sección basado en 1.
 * @returns Título correspondiente o `"Sección"` como respaldo si el índice resulta fuera de rango.
 */
export function sectionTitle(section: number): string {
  const titles = [
    "Portada", "Resumen", "Introducción", "Estado del arte",
    "Marco conceptual", "Metodología", "Implementación", "Experimentos",
    "Resultados", "Discusión", "Conclusiones", "Referencias",
  ];
  return titles[(section - 1) % titles.length] ?? "Sección";
}
