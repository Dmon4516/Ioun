# ADR-015: Conservar `documents + kind + view_state` sin tabla genérica `files`

## Metadatos

| Campo | Valor |
|---|---|
| **ID** | ADR-015 |
| **Estado** | Aceptado |
| **Fecha** | 2026-12-28 |
| **Alcance** | Esquema SQLite, modelo de dominio de formatos |
| **Referencias** | [`src-tauri/migrations/0012_document_modules.sql`](../../src-tauri/migrations/0012_document_modules.sql), [`plan-desarrollo.md`](../plan-desarrollo.md) (`D2`, Fase 1), [`ADR-002`](./002-format-module-contract.md) |

## Contexto

La migración `0012_document_modules.sql` ya incorporó las columnas `kind` (por defecto `'pdf'`) y `view_state` (JSON, por defecto `'{}'`) en la tabla `documents`. Al diseñar el soporte multiformato (PDF, EPUB, Markdown, Typst, LaTeX), surgió la duda de si conviene introducir desde ya una tabla genérica `files` para abstraer cualquier archivo del sistema y migrar todas las claves foráneas existentes (`folder_docs`, `document_categories`, `bookmarks`, `comments`, papelera). Esta decisión se conocía previamente como `ADR-1` (`D2`).

## Decisión

**Conservar la tabla `documents` junto con `kind` y `view_state`.** No crear una tabla genérica `files` ni reescribir las relaciones existentes durante Fase 1.

- Cada formato serializa su estado específico versionado dentro de `view_state` (siguiendo [`ADR-002`](./002-format-module-contract.md)).
- Los proyectos y espacios referencian directamente `documents(id)` sin duplicar filas ni archivos en disco (`spaces` + `space_documents`, [`ADR-003`](./003-unified-workspace-spaces-enfoque.md)).
- Añadir `latex` a `DocumentKind` y `path_normalized` indexado (`0014_path_normalized.sql`) sobre la misma tabla `documents`.

## Alternativas consideradas

- **Crear ahora una tabla genérica `files` y migrar todas las FKs:** descartada por ser especulación prematura; obliga a tocar sync, papelera, exportación/importación y múltiples consultas probadas sin haber validado todavía un segundo formato real.
- **Una tabla distinta por formato (`pdfs`, `epubs`, `markdown_docs`):** descartada porque rompe la unicidad de la biblioteca, la búsqueda global FTS5 y el orden manual compartido en carpetas/espacios.

## Consecuencias

- **Positivas:** cero migraciones destructivas ni riesgo innecesario en Fase 1; reutilización total de sync, papelera, categorías múltiples y export/import actuales.
- **Negativas / costes:** columnas históricas como `pages`, `last_page` o `last_zoom` permanecen en `documents` (con valores neutros o nulos cuando no apliquen a formatos editables/reflujo) hasta que se justifique limpiarlas.
- **Riesgos y mitigación:** evitar sobrecargar `documents` con campos propios de un solo formato guardando las particularidades en `view_state` versionado.

## Trigger de revisión

Reevaluar **únicamente tras completar al menos dos formatos de extremo a extremo** (cierre de Fase 2: EPUB y Markdown validando el modelo real) si aparecen fricciones concretas en relaciones, recursos auxiliares o activos no documentales.
