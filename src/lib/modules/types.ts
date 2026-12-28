/**
 * Contratos TypeScript para los módulos de visualización de documentos
 * registrados en `registry.ts`.
 */
import type { Component } from "svelte";
import type { DocumentRecord, Tab } from "$lib/types";

/** Descriptor de un módulo capaz de renderizar un formato de documento concreto. */
export interface DocumentModule {
  /** Tipo de documento soportado por el módulo. */
  kind: DocumentRecord["kind"];
  /** Componente Svelte encargado de renderizar el documento dentro de una pestaña. */
  View: Component<{ doc: DocumentRecord; tab: Tab }>;
}
