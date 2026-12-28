/**
 * Utilidades de validación y manipulación de colores hexadecimales, además de
 * funciones auxiliares para acotar valores numéricos dentro de un rango.
 */

/** Expresión regular para colores hexadecimales válidos de 3, 4, 6 u 8 dígitos. */
export const HEX_RE = /^#(?:[0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/;

/**
 * Devuelve el color recibido si cumple el formato hexadecimal; en caso
 * contrario devuelve un gris neutro de respaldo.
 *
 * @param c Cadena de color candidata.
 * @returns El mismo color si coincide con `HEX_RE`, o `"#888888"`.
 */
export function safeColor(c: string): string {
  return HEX_RE.test(c) ? c : "#888888";
}

/**
 * Añade o establece un sufijo alfa (dos dígitos hexadecimales) sobre un color hex.
 *
 * @param hex Color base en formato hexadecimal (`#RGB`, `#RGBA`, `#RRGGBB` o `#RRGGBBAA`).
 * @param alpha Canal alfa en formato hexadecimal de dos caracteres (por ejemplo `"80"`).
 * @returns Color hexadecimal con alfa aplicado, o la cadena original sin cambios si ya incluía 8 dígitos o no es hex válido.
 *
 * Casos contemplados:
 * - Si no coincide con `HEX_RE`, devuelve `hex` intacto.
 * - Si es de 3 o 4 dígitos (`#RGB`/`#RGBA`), expande los 3 canales RGB y reemplaza el alfa por `alpha`.
 * - Si es de 6 dígitos (`#RRGGBB`), concatena `alpha`.
 * - Si ya tiene 8 dígitos (`#RRGGBBAA`), conserva el valor original sin sobrescribir su alfa.
 */
export function hexWithAlpha(hex: string, alpha: string): string {
  if (!HEX_RE.test(hex)) return hex;
  const value = hex.slice(1);
  if (value.length === 3 || value.length === 4) {
    // Expande formato corto (#RGB / #RGBA) a #RRGGBB antes de añadir el nuevo alfa.
    return `#${value.slice(0, 3).split("").map((part) => part + part).join("")}${alpha}`;
  }
  if (value.length === 6) return `${hex}${alpha}`;
  return hex;
}

/**
 * Acota un número al intervalo cerrado `[min, max]`.
 *
 * @param v Valor numérico a acotar.
 * @param min Límite inferior permitido.
 * @param max Límite superior permitido.
 * @returns Valor resultante dentro de `[min, max]`.
 */
export function clamp(v: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, v));
}

/**
 * Valida, trunca y acota un valor desconocido como entero dentro de `[min, max]`.
 *
 * @param v Valor de entrada potencialmente no numérico o no finito.
 * @param min Límite inferior permitido.
 * @param max Límite superior permitido.
 * @param fallback Valor devuelto cuando `v` no es un número finito.
 * @returns Entero acotado en `[min, max]` o `fallback`.
 *
 * Casos contemplados:
 * - Rechaza `NaN`, `Infinity`, `-Infinity` y cualquier tipo distinto de `"number"`.
 * - Usa `Math.trunc` para descartar decimales sin redondear hacia arriba.
 */
export function clampInt(v: unknown, min: number, max: number, fallback: number): number {
  if (typeof v !== "number" || !Number.isFinite(v)) return fallback;
  return Math.min(max, Math.max(min, Math.trunc(v)));
}
