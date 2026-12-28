/**
 * Generador de identificadores únicos transitorios para entidades creadas en
 * el frontend con el mismo formato hexadecimal que usa el backend Rust.
 */

/**
 * Genera un ID con el mismo formato que el backend (`prefix-` + 32 caracteres hexadecimales).
 * Solo los datos transitorios (pestañas) se generan en el frontend; los
 * persistentes los genera Rust.
 *
 * @param prefix Prefijo descriptivo antepuesto al identificador (por defecto `"id"`).
 * @returns Cadena única con formato `<prefix>-<32-hex>`.
 *
 * Casos contemplados:
 * - Usa `crypto.getRandomValues` cuando está disponible para entropía criptográfica.
 * - Si el entorno carece de Web Crypto, recurre a `Math.random()` byte a byte como respaldo.
 */
export function uid(prefix = "id"): string {
  const bytes = new Uint8Array(16);
  if (typeof crypto !== "undefined" && "getRandomValues" in crypto) {
    crypto.getRandomValues(bytes);
  } else {
    // Respaldo para entornos antiguos o pruebas sin `crypto.getRandomValues`.
    for (let i = 0; i < bytes.length; i++) bytes[i] = Math.floor(Math.random() * 256);
  }
  const hex = Array.from(bytes, (b) => (b ?? 0).toString(16).padStart(2, "0")).join("");
  return `${prefix}-${hex}`;
}
