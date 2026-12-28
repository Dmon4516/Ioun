# Backlog estructurado de Ioun

Vista operativa del alcance pendiente organizada por nivel de compromiso. El orden de fases y los criterios de cierre viven en [`plan-desarrollo.md`](./plan-desarrollo.md); la política para admitir nuevos elementos está en [`control-de-cambios.md`](./control-de-cambios.md).

**Leyenda de estado:** `Pendiente` · `En curso` · `Bloqueado` (indicar `DA-xx` o dependencia) · `Opt-in` (no bloquea `v1.0.0`).

---

## 1. Núcleo y deltas `v1.0.0` (comprometidos en Fases 0–7)

| ID | Elemento | Fase | Dependencia / Nota | Estado |
|---|---|---|---|---|
| `BL-001` | Cerrar mediciones manuales A2–A5 de la capa de texto (`docs/protocolo-capa-texto.md`) | Fase 0 | Requiere `npm run tauri:dev` | Pendiente |
| `BL-002` | Completar auditoría de diseño V5 y paridad de `src/styles/tokens.css` (149 variables, `#1D1B17`, `#005FC7`, `--border-strong`, Motion v2) | Fase 0 | Figma `474:35216` / `510:7556` | En curso |
| `BL-003` | Fixes en Figma vivo: *Lectura serena* → `Enfoque`, desduplicado `⌥⌘C` → `⇧⌘L`, `⌃⌘1–9`, `Meta / app/version`, Board 07 (`ADR-001..016`), Board 08 (`sqlx`) | Paralelo | Previo a Fase 5 | Pendiente |
| `BL-004` | `IounError` tipado + migración de comandos IPC + parser de mensajes accionables en frontend | Fase 1 | Pantalla `108` / Board 09 | Pendiente |
| `BL-005` | Migración `0014_path_normalized.sql` + copia automática pre-migración + guarda `DbSchemaTooNew` (`ADR-001`) | Fase 1 | Resuelve scan completo en Windows | Pendiente |
| `BL-006` | Watcher robusto (rutas canónicas, Unicode, dedup por contenido, correlación rename, debounce, documentos ausentes) | Fase 1 | `fs_watcher.rs` | Pendiente |
| `BL-007` | Contrato `FormatModule` + registro explícito (`canRead/canEdit/canAnnotate/canSearch/canCompile/canPrint/canSplit`), manteniendo `documents` + `kind` + `view_state` (`D2`, `ADR-015`) | Fase 1 | PDF como implementación referencia | Pendiente |
| `BL-008` | Base del modelo `spaces` y `space_documents` compartiendo `documents` sin duplicar archivos (`D4`, `D9`, `ADR-003`) | Fase 1 | Solo junto al selector de espacios | Pendiente |
| `BL-009` | Spike y selección del motor EPUB (`ADR-009`, `D3`) antes de implementar lectura | Fase 2 | Criterios: offline, CFI, peso, licencia | Pendiente |
| `BL-010` | Flujo vertical EPUB (`V5-91..99`, 4 modos incluyendo `Columnada`, creador de temas, marcador resistente a reflujo, Cuerpos) | Fase 2 | Depende de `BL-009` | Pendiente |
| `BL-011` | Flujo vertical Markdown (CodeMirror 6 + KaTeX, Fuente/Resultado/Dividida, vista editable, conflictos, backlinks, `Hojas`, temas) | Fase 2 | Depende de `BL-007` | Pendiente |
| `BL-012` | Workspace unificado con selector `Biblioteca ● ⌄` (`⌃⌘1–9`, `⌘K`), modo `Enfoque (⇧⌘F)` y barra flotante única `44 px` (`V5-142`) | Fase 2 | Depende de `BL-008` | Pendiente |
| `BL-013` | `La Vela` por horario (sin ubicación) y búsqueda global con filtros | Fase 2 | Pantallas `121`, `25` | Pendiente |
| `BL-014` | Modelo unificado `annotations` absorbiendo y migrando `bookmarks` y `comments` sin pérdida (`ADR-008`) | Fase 3 | Requiere anclas PDF + EPUB | Pendiente |
| `BL-015` | Política de persistencia PDF (`ADR-016`: incrustar / copia / solo Ioun), salvaguardas y deshacer `UNDO_WINDOW_MS = 10000` (`D5`) | Fase 3 | Pantallas `35–38`, `44–46` | Pendiente |
| `BL-016` | Precedencia flexible de ajustes `Documento > Formato (espacio) > Espacio > Formato (general) > Global` + `custom_themes` | Fase 3 | Depende de `BL-008` | Pendiente |
| `BL-017` | Estudio de Exportación (flujos por formato, perfiles de anotaciones) | Fase 3 / 6 | Sec. 20 (`V5-102..110`) | Pendiente |
| `BL-018` | Compilación local Typst y LaTeX (allowlist, límites, sin interpolación en shell, `El Taller`, consola tonal, última salida válida) | Fase 4 | Threat model compiladores | Pendiente |
| `BL-019` | Inspector vivo `Estilos (N)` y gestor de Motores/Paquetes (`V5-129`) | Fase 4 | Junto a Typst/LaTeX | Pendiente |
| `BL-020` | Funciones propias Markdown (`md_custom_functions`, `V5-104`, `V5-127`) | Fase 2 / 4 | Evaluar ubicación exacta al recalibrar | Pendiente |
| `BL-021` | Sesiones por espacio, menús nativos macOS (`109/110`), tabla de atajos sin conflictos y `Acerca de` con versión única | Fase 5 | `⌘,`, `⇧⌘F`, `⇧⌘R`, `⇧⌘H`, `⌥⌘C`, `⇧⌘L`, `⌘1–9`, `⌃⌘1–9` | Pendiente |
| `BL-022` | **Pantalla de configuración inicial con simulador en vivo (`V5-31`)** (vistas, formas/apariencias, múltiples espacios, `Enfoque`, módulos opt-in) sin escribir en `ioun.db` hasta confirmar | Fase 5 | `D10`, `RF-10` | Pendiente |
| `BL-023` | Impresión nativa conforme a contrato `canPrint` (`V5-144`) | Fase 5 | PDF/Typst/LaTeX nativo; MD `@media print` | Pendiente |
| `BL-024` | Backup zip con manifiesto y pausa, restauración transaccional merge/replace, updates firmados y **Export v5** (`export_version` independiente) | Fase 6 | Pre-requisito para distribución externa (`DA-08`) | Pendiente |
| `BL-025` | Auditoría final seguridad/rendimiento/accesibilidad, paginación `list_documents` si procede, firma/notarización y docs de release (`release-management.md`, `compatibilidad.md`, `ACCESSIBILITY.md`, `licencias.md`) | Fase 7 | Cierre de beta externa | Pendiente |

## 2. Núcleo `v1.1.0` (Fase 8, ratificado por `D1`)

| ID | Elemento | Referencia | Estado |
|---|---|---|---|
| `BL-101` | **Proyectos** (entidad propia sin reutilizar `folders`, conversión reversible, orden/roles, exclusiones, perfiles de exportación, **Export v6**) | [`features/projects.md`](./features/projects.md) | Pendiente |
| `BL-102` | **Editor de temas** por destino (App/EPUB/Markdown) con comprobación WCAG AA en vivo | Pantallas `92–97` | Pendiente |
| `BL-103` | **Vista dividida madura** (cápsula de grupo, pestañas con memoria de edición, foco elevado, aviso de reanudación de pareja) | Pantallas `07`, `16–20`, `119` | Pendiente |
| `BL-104` | **Feed de anotaciones e hilos** (filtros por color/etiqueta/formato, «Conectar…», selector con buscador) | Pantallas `112–116` | Pendiente |

## 3. Suites opt-in no bloqueantes (activables y simulables en `V5-31`)

No bloquean el cierre del núcleo `v1.0.0`. Solo se activan bajo consentimiento explícito del usuario y, si implican red, tras cerrar `ConsentGate` + `egress_log`.

| ID | Suite / Módulo | Alcance | Bloqueante para v1.0 | Estado |
|---|---|---|---|---|
| `OPT-01` | **Vida lectora** (`V5-01..09`, `V5-32`, `V5-105`) | Estantería visual (virtualizada para `5.240` libros), azar (`⇧⌘R`), ficha completa, diario y ritmo (`reading_sessions` con `space_id`, `reading_schedules`), Ex-Libris | No | Opt-in |
| `OPT-02` | **Conectores de metadatos y catálogos** (`V5-08`, `V5-09`) | Completar ficha, OPDS, recomendaciones StoryGraph (`book_metadata_cache`) — revisión previa antes de escribir en SQLite | No | Opt-in |
| `OPT-03` | **Privacidad de red: `ConsentGate` + `egress_log`** (`V5-36`, `V5-113`) | Puerta obligatoria antes de cualquier envío externo; registro auditable sin contenido extraído | No (sí bloquea cualquier salida de red) | Opt-in |
| `OPT-04` | **Traducción reanudable** (`V5-21`, `V5-22`) | `translation_jobs`, `translation_units`, `highlight/machine`; requiere `OPT-03` | No | Opt-in |
| `OPT-05` | **Sincronización LAN y confianza** (`V5-28`, `V5-35`) | Descubrimiento local, emparejamiento por código, `sync_outbox`, `lan_devices`, revocación | No | Opt-in |
| `OPT-06` | **Inteligencia documental / OCR / Liquify AST** (`V5-21`, `V5-145`) | Conversión 100 % local PDF → EPUB 3 fluido (MathML, SVG) y OCR | No | Opt-in |

## 4. Horizonte post-`v1.1.0` y elementos descartados del núcleo

**Evaluar tras `v1.1.0`:**
- Línea de tiempo (`117/118`) y registro de lectura ampliado (`123`).
- Vista previa de wikilink al pasar (primer paso de *Rayos X*).
- Extensiones nativas (*Buen vecino*), *Sellos* (solo insignia), *Libro común / Almanaque / Colofón*.
- Integración opcional con Pandoc.
- Colaboración/sincronización remota (`DA-05` — sin ganchos anticipados en esquema).

**Descartados del núcleo local-first:**
- Cuentas obligatorias, servidores propios y telemetría automática.
- *Manos/Handoff* dependiente de nube.
- Grafo visual global de notas.

## 5. Deuda técnica relevante vinculada

Ver detalle completo en [`../TECH_DEBT.md`](../TECH_DEBT.md): `lopdf::Document::load` (límite `512 MB`), paginación/refresco incremental de `list_documents`, inserción por lotes en `import_library`, `CategoryView` sin paginación (>5000 docs), cobertura de componentes del sidebar/viewer y `sectionTitle` en español (`DA-03`).
