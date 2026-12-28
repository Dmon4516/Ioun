/**
 * Registro de módulos de visualización por tipo de documento (`DocumentKind`).
 * Permite resolver dinámicamente qué componente Svelte renderiza cada formato
 * soportado por Ioun.
 */
import type { DocumentKind } from "$lib/types";
import type { DocumentModule } from "./types";
import PdfView from "$components/Viewer/PdfView.svelte";

const pdfModule: DocumentModule = {
  kind: "pdf",
  View: PdfView,
};

// Mapa parcial porque todavía no todos los tipos declarados en `DocumentKind` tienen visor implementado.
const modules: Partial<Record<DocumentKind, DocumentModule>> = {
  pdf: pdfModule,
};

/**
 * Obtiene el módulo de visualización registrado para un tipo de documento.
 *
 * @param kind Formato de documento a resolver (`"pdf"`, `"markdown"`, `"typst"`, `"epub"`).
 * @returns Definición del módulo correspondiente o `null` si ese formato aún no está implementado.
 *
 * Casos contemplados:
 * - Devuelve `null` para cualquier `kind` sin entrada registrada en `modules`.
 */
export function getModule(kind: DocumentKind): DocumentModule | null {
  return modules[kind] ?? null;
}
