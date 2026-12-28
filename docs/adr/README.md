# Registro de decisiones de arquitectura (ADR) — Ioun

Este directorio reúne el registro único **`ADR-001` a `ADR-016`**, alineado con [`Ioun_Design_System_and_Rules.md` §9](../Ioun_Design_System_and_Rules.md), [`plan-desarrollo.md`](../plan-desarrollo.md) y el tablero `Board 07` de Figma (*Ioun · Contratos · Sistema y Estados*).

## Índice de decisiones

| ID | Título | Estado | Trigger de revisión | Enlace |
|---|---|---|---|---|
| ADR-001 | SQLite local-first (`WAL + FTS5`) y migraciones `sqlx::migrate!` (`0014+`) | Aceptado | Corrupción, downgrade no cubierto o necesidad de motor embebido alternativo | [001-sqlite-wal-fts5-sqlx.md](./001-sqlite-wal-fts5-sqlx.md) |
| ADR-002 | Contrato `FormatModule` agnóstico para 5 formatos | Aceptado | Un sexto formato o una capacidad transversal no encaje en el contrato | [002-format-module-contract.md](./002-format-module-contract.md) |
| ADR-003 | Workspace unificado con múltiples espacios (`spaces`) y Modo `Enfoque` | Aceptado | Feedback de usuarios mostrando fricción con precedencia o aislamiento de espacios | [003-unified-workspace-spaces-enfoque.md](./003-unified-workspace-spaces-enfoque.md) |
| ADR-004 | Impresión nativa con PDFium y excepción Markdown `@media print` | Aceptado | Límite de memoria superado, cambio de licencia PDFium o soporte de impresión EPUB | [004-native-print-pdfium.md](./004-native-print-pdfium.md) |
| ADR-005 | Flujo de conflictos no destructivo y deshacer de `10 s` | Aceptado | Pérdida de datos reportada, falsos conflictos recurrentes o edición concurrente | [005-non-destructive-conflict-flow.md](./005-non-destructive-conflict-flow.md) |
| ADR-006 | Traducción y pronunciación local-first con `ConsentGate` y `egress_log` | Aceptado | Nuevo proveedor remoto o cambio legal/de privacidad en salidas de red | [006-local-first-translation-consent-gate.md](./006-local-first-translation-consent-gate.md) |
| ADR-007 | CodeMirror 6 como editor de código fuente | Aceptado | Degradación en archivos grandes o requisito IDE no cubierto por extensiones CM6 | [007-codemirror-6-editor.md](./007-codemirror-6-editor.md) |
| ADR-008 | Modelo unificado `annotations` y migración de `bookmarks`/`comments` | Aceptado | Tasa elevada de anclas `Requiere reanclar` o necesidad de anotaciones colaborativas | [008-unified-annotations-model.md](./008-unified-annotations-model.md) |
| ADR-009 | Selección de motor EPUB | Spike Fase 2 | Inicio de Fase 2 (`v0.3.0`) tras evaluar pruebas de concepto comparativas | [009-epub-engine-selection.md](./009-epub-engine-selection.md) |
| ADR-010 | Sincronización LAN opcional con `sync_outbox` idempotente | Propuesto | Demanda validada tras `v1.1.0` o requisito de coedición concurrente (evaluar CRDT) | [010-lan-peer-sync-outbox.md](./010-lan-peer-sync-outbox.md) |
| ADR-011 | Vigilancia de archivos con `notify`, debounce `250 ms` y filtros | Aceptado | Tormentas de eventos en almacenamiento en nube o missed events en Windows/Linux | [011-file-watcher-notify.md](./011-file-watcher-notify.md) |
| ADR-012 | Hilo dedicado PDFium con techo de DPI y memoria | Aceptado | Bloqueos de UI, picos OOM o migración de renderizador en pantalla | [012-pdfium-dedicated-worker.md](./012-pdfium-dedicated-worker.md) |
| ADR-013 | Estrategia de pronunciación TTS nativa y `kokoro-micro` opcional | Propuesto | Apertura del hito de Traducción y evaluación de calidad/peso offline | [013-pronunciation-tts-strategy.md](./013-pronunciation-tts-strategy.md) |
| ADR-014 | Motor OCR local (`ocrs` / macOS Vision) con salida posicionada | Propuesto | Apertura del hito de Inteligencia documental (`Liquify AST` / OCR) | [014-local-ocr-engine.md](./014-local-ocr-engine.md) |
| ADR-015 | Conservar `documents + kind + view_state` sin tabla genérica `files` | Aceptado | Completar al menos dos formatos de extremo a extremo (cierre de Fase 2) | [015-documents-table-over-generic-files.md](./015-documents-table-over-generic-files.md) |
| ADR-016 | Política explícita de persistencia de anotaciones PDF | Aceptado | Compatibilidad con visores externos o cambios en PDFium/firmas digitales | [016-pdf-annotation-persistence-policy.md](./016-pdf-annotation-persistence-policy.md) |

## Cuándo crear un nuevo ADR

Crear un archivo numerado a partir de [`000-template.md`](./000-template.md) cuando una decisión:

1. Afecte a la arquitectura técnica, el esquema SQLite, la seguridad o la privacidad local-first.
2. Impacte a más de una fase de [`plan-desarrollo.md`](../plan-desarrollo.md) o cambie el alcance ratificado.
3. Revierta, reemplace o acote una decisión ya aceptada (en ese caso, marcar el ADR anterior como `Reemplazado por ADR-XXX` sin borrar su archivo).

No hace falta un ADR para cambios locales de estilo, correcciones de errores puntuales ni refactors internos que respeten los contratos vigentes.

## Revisión al cierre de fase

Al cerrar cada fase del plan maestro, revisar en una pasada breve:

- **Vigencia:** comprobar si algún `Propuesto` o `Spike` debe pasar a `Aceptado` o `Descartado`.
- **Triggers:** verificar si se disparó algún trigger de revisión (ej. completar dos formatos para `ADR-015` o arrancar Fase 2 para `ADR-009`).
- **Coherencia:** confirmar que el código real, el esquema `sqlx`, `Board 07` de Figma y este índice reflejan el mismo estado.

## Convenciones

- Nomenclatura: `NNN-titulo-corto-en-kebab-case.md` (con tres dígitos).
- Estados válidos: `Propuesto`, `Spike Fase N`, `Aceptado`, `Reemplazado por ADR-XXX`, `Descartado`.
- Un ADR aceptado no se reescribe para borrar historia: si cambia la decisión, se añade un nuevo ADR que lo referencie.
