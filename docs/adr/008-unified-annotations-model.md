# ADR-008: Modelo unificado `annotations` y migración de `bookmarks`/`comments`

## Metadatos

| Campo | Valor |
|---|---|
| **ID** | ADR-008 |
| **Estado** | Aceptado |
| **Fecha** | 2026-12-28 |
| **Alcance** | Esquema SQLite, anotaciones multiformato, migración sin pérdida |
| **Referencias** | [`src-tauri/migrations/0001_init.sql`](../../src-tauri/migrations/0001_init.sql), [`Ioun_Design_System_and_Rules.md` §8.2](../Ioun_Design_System_and_Rules.md), [`plan-desarrollo.md`](../plan-desarrollo.md) (Fase 3) |

## Contexto

El esquema actual (`0001_init.sql`) separa `bookmarks` y `comments` con columnas rígidas pensadas únicamente para `page` en PDF. Con EPUB (reflujo por CFI), Markdown (offsets/encabezados), subrayados con color, notas al margen, pines de traducción automática y el archivo global de citas, mantener tablas aisladas por formato impediría unificar búsqueda, exportación y vistas cruzadas.

## Decisión

Introducir en Fase 3 (`v0.4.0`, cuando existan al menos dos formatos consumidores) la tabla unificada `annotations`:

- **Anclas polimórficas por formato:** `anchor_kind` (`cfi | pdf_rect | text_offset | bookmark`) + `anchor_json` (EPUB CFI, PDF `{page, rects[]}`, Markdown `{offset, length, heading_path}`).
- **Tipos y atribución:** `kind` (`bookmark | highlight | note | machine_translation_pin`), `color_token` (distinguiendo `highlight/user` de `highlight/machine`), `quote_text`, `note_markdown`, `tags_json` y borrado suave (`deleted_at`).
- **Migración no destructiva:** la migración SQLite `sqlx` **absorbe y migra todos los registros de `bookmarks` y `comments` existentes sin pérdida**, verificando conteos e integridad en pruebas N-1/N-2 antes de retirar la lectura directa de las tablas heredadas.
- **Resiliencia ante cambios del archivo:** columna `needs_reanchor` para marcar explícitamente en la UI el estado **`Requiere reanclar`** cuando un PDF o EPUB cambia externamente y un ancla deja de coincidir (`T12`).

## Alternativas consideradas

- **Una tabla distinta por formato (`pdf_highlights`, `epub_cfi_notes`, `md_annotations`):** descartada porque duplica lógica de búsqueda, papelera, etiquetas, citas y exportación.
- **Mantener `bookmarks` y `comments` en paralelo indefinidamente:** descartado por riesgo de divergencia, doble escritura y complejidad innecesaria en los comandos IPC.

## Consecuencias

- **Positivas:** archivo global de citas, feed de anotaciones e hilos (v1.1) y exportación Markdown/JSON sobre una sola fuente de verdad; cero pérdida de datos históricos de usuarios v0.1.0.
- **Negativas / costes:** el payload `anchor_json` requiere validación estricta por `anchor_kind` en Rust/TS y migración cuidadosa de la base existente.
- **Riesgos y mitigación:** se mitiga con copia automática pre-migración ([`ADR-001`](./001-sqlite-wal-fts5-sqlx.md)), pruebas de round-trip con datos reales y estado visible `Requiere reanclar` en lugar de descartar subrayados huérfanos.

## Trigger de revisión

Reevaluar si se observa una tasa elevada de anotaciones en `Requiere reanclar` tras ediciones normales (mejorar heurísticas de anclaje) o si una futura sincronización exige un registro de eventos/operaciones por campo.
