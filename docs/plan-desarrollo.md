# Ioun — Plan de desarrollo profesional v1.0 / v1.1
**Documento maestro.** Sustituye el plan previo; las especificaciones de
arquitectura y Proyectos siguen siendo complementarias.
Fecha de revisión: 2026-12-28 · Estado: alcance V5 ratificado como baseline
V5/1.0; calendario pendiente

## Baseline editorial-metro V5

Desde esta revisión, [`Ioun_Design_System_and_Rules.md`](./Ioun_Design_System_and_Rules.md),
la sección «V5 / Ioun 1.0 — Editorial-Metro v2», y
[`cambios-v4-a-v5.md`](./cambios-v4-a-v5.md) prevalecen sobre referencias
anteriores de V4. Los requisitos verificables están compilados en
[`requisitos-v1.md`](./requisitos-v1.md).

El objetivo Ioun 1.0 es un workspace local-first unificado para PDF, EPUB,
Markdown, Typst y LaTeX. V5 consolida un **workspace unificado con múltiples
espacios configurables** (compartiendo el inventario único `documents`, con
ajustes generales o por espacio) y modo **`Enfoque (⇧⌘F)`**. El diseño objetivo
comprende **60 secciones (30 claras + 30 oscuras)**, **147 pantallas canónicas
y 294 frames**, **10 tableros de contratos**, **70 componentes maestros**,
**149 variables activas en 8 colecciones** y **22 estilos tipográficos**.

**Precedencia de alcance V5**

1. Núcleo 1.0: formatos, biblioteca, múltiples espacios, sesiones, guardado
   seguro, privacidad, accesibilidad, pantalla de configuración inicial con
   simulador en vivo (`V5-31`), distribución y migraciones `sqlx` (`0014+`).
2. Opt-in no bloqueante: Estantería/Vida lectora, conectores OPDS/StoryGraph,
   traducción en la nube, sincronización LAN, OCR/Liquify AST. Todo módulo no
   bloqueante y modo opcional debe poder probarse desde el simulador inicial.
3. Horizonte 1.1+: proyectos, temas avanzados, vista dividida madura y
   colaboración local ampliada.

Fuentes reconciliadas:
- Código: 112 archivos de producción (Svelte 5 + Tauri 2 + Rust + SQLite + pdf.js), v0.1.0.
- Diseño V5: 60 secciones (30 claras + 30 oscuras) · 147 pantallas canónicas ·
  294 frames · 10 tableros de contratos · 149 variables activas · 70 maestros.
- `Ioun · V5 · Espacios y Vida Lectora` (`474:35216`) prevalece sobre el
  lienzo V4 protegido.
- `Ioun · Contratos · Sistema y Estados` (`510:7556`) contiene los contratos
  vinculantes de tokens, estados, atajos, esquema y errores.
- Planes previos: `docs/architecture.md`, `docs/features/projects.md`, `README.md`
  (roadmap v0.2.0→v1.1.0), matriz de cobertura del diseño (pág. 28 y 31 del PDF).

---

## 1. Evaluación del proyecto

### 1.1 Lo que ya existe (auditoría del código)

**Lo que está bien — y es excepcional para un desarrollo en solitario:**

| Área | Evidencia en el código |
|---|---|
| Disciplina de migraciones | 13 migraciones versionadas, inmutables, con README; política documentada tras los errores 0007/0009 |
| Robustez del sync | Sync en una transacción por raíz, cancelación/pausa persistente, re-pase con enfriamiento, pase acotado por rutas (`sync_roots_containing`), rebind por `device_id+inode` |
| Transporte PDF por rangos | `rangeTransport.ts` con fábrica por `instanceof`, límite de 16 MB por bloque, fallo de lectura propagado (no queda colgado), tests con PDF real parseado |
| Papelera real | Snapshots JSON por transacción, códigos de error estructurados (`TRASH_*`), restauración con warnings, panel UI |
| Hibernación y memoria | LRU de documentos acoplado a `maxLoadedTabs`, LRU de páginas con páginas protegidas, estimación de memoria con DPR, `whenDocumentLoaded` con timeout |
| Calidad de frontend | Stores sin ciclos (`viewerCommands` como módulo hoja), un `ResizeObserver` compartido para marquees, virtualización con altura exacta, foco trap corregido, debounces en rutas calientes |
| Tests | Suite Rust (sync con árbol temporal, papelera, renombros, export/import) + Vitest con mocks de Tauri; CI en 3 SO |
| Seguridad base | CSP estricta, capacidades mínimas, protocolo `ioun-pdf` con comprobación de registro (403 probado por tests), sin dependencias huérfanas de Tauri |

**Deuda conocida y honesta (de `TECH_DEBT.md`, toda ella menor y trazada):**
`lopdf::Document::load` carga el PDF entero para contar páginas (límite 512 MB); falta ejecutar E2E localmente porque no está instalado el navegador de Playwright (CI instala Chromium); `list_documents` devuelve la biblioteca entera; `import_library` inserta fila a fila; medición A2–A5 de la capa de texto pendiente; falta columna de ruta normalizada con índice en Windows.

### 1.2 Brecha diseño ↔ código

El baseline V5 define **147 pantallas canónicas y 294 frames** organizados en
60 variantes claro/oscuro y 10 tableros de contratos. El código cubre hoy, de
extremo a extremo, el núcleo PDF y partes de Biblioteca/Sesiones; los flujos
EPUB, Markdown, Typst/LaTeX, vida lectora y estudio unificado requieren
trabajo vertical.

Brechas concretas en el código actual:
- Admisión real solo PDF: `validate_imported_pdf_path` rechaza todo lo demás; `is_supported_document` solo acepta `pdf`; el diálogo filtra «PDF»; el registro de módulos tiene solo `pdf`.
- `kind` y `view_state` ya existen en la base de datos (migración 0012) pero no hay contrato de formato que los use.
- Ajustes planos (`settings.json` v23); el diseño pide valores por formato con precedencia documento > tipo > global.
- Export v4 sin anotaciones unificadas, sesiones, ajustes por formato ni proyectos.
- Sin entidad Proyectos (correcto según spec, pero la spec ya está escrita en `docs/features/projects.md`).

### 1.3 Brecha diseño ↔ plan (el hallazgo principal)

Este hallazgo fue identificado sobre el diseño anterior y debe recalibrarse
en Fase 0 antes de comprometer estimaciones finales: V5 añade workspace
unificado con múltiples espacios, simulador de configuración inicial (`V5-31`),
147 pantallas canónicas, migraciones `sqlx` (`0014+`), barras adaptativas
`44 px`, impresión `canPrint`, `ConsentGate`/`egress_log`, inspector vivo
`Estilos (N)`, funciones propias Markdown, Estudio de Exportación, vida lectora
(opt-in no bloqueante) y módulos opt-in. Las cifras siguientes se conservan
como línea base histórica del alcance V4, no como estimación final V5.

Hay **73,5 días de trabajo ya diseñado en el tablero que ningún plan presupuesta**:

| Bloque diseñado no presupuestado | Días | Destino en este plan |
|---|---|---|
| Búsqueda en documento (25) | 10,5 | Fase 2 (v0.3.0) |
| Guardar en el PDF con salvaguardas (29–37) | 12 | Fase 3 (v0.4.0) |
| Vista dividida (07, 16–20) | 9 | Fase 8 (v1.1.0) |
| Opciones de visualización EPUB (68–71) | 4 | Fase 2 (v0.3.0) |
| Barras por tipo (111) | 5 | Repartido por formato |
| Proyectos y exportación por perfiles (36–43, 12) | 14 | Fase 8 (v1.1.0) |
| Temas y editor de temas (92–97) | 9 | Fase 8 (v1.1.0) |
| Menús nativos macOS (109–110) | 4 | Fase 5 (v0.6.0) |
| Nuevo documento, convertir, estados (03, 38, 44–46, 73–74, 81, 83) | 6 | Fases 2–5 |

Más **23 días de funciones nuevas ya decididas** en la iteración de integración del diseño:
Sesiones (4) · La Vela por horario sin ubicación (2) · Cuerpos de EPUB (3) → v0.6.0/v0.3.0 ·
Feed de anotaciones (9) · Hilos (5) → v1.1.0, con 12 pantallas nuevas en Figma (112–123).

### 1.4 Decisión de alcance ratificada

Las estimaciones se expresan en días-persona; no se convierten a semanas hasta
definir la capacidad efectiva.

| Escenario | v1.0 | v1.1 | Total |
|---|---|---|---|
| **A — Ratificada: v1.0 = núcleo (v0.2–v0.7 + Sesiones/Vela/Cuerpos)** | **255,5 días** | **46 días** | **301,5 días** |
| B — Todo en v1.0 | 301,5 días | — | 301,5 días |

La opción A mantiene Proyectos, temas y vista dividida en v1.1.0, conservando la
especificación completa (`docs/features/projects.md`). No se comprometen fechas
de calendario ni se comparan escenarios por semanas hasta declarar disponibilidad
efectiva y recalibrar las estimaciones.

---

## 2. El plan por fases

Convención: cada fase cierra con CI verde, migraciones probadas N-1/N-2, paridad
claro/oscuro en sus estados y documentación actualizada. «Flujo vertical» = modelo +
migración + caso de uso + interfaz + estados de error + pruebas. El trabajo nuevo
entra a una fase solo con problema, criterio de aceptación verificable, estimación,
dependencias y decisión arquitectónica asociada cuando corresponda (Definition of
Ready); los cambios al alcance se registran antes de modificar el plan.

La gobernanza será proporcional a un proyecto de una persona: no se añaden RACI,
story points, procesos PMBOK, dashboard de KPIs, staging de servidor ni feature
flags remotas sin un problema concreto que los justifique.

Al refinar cada fase se explicitarán su motivo y dependencias, gates de salida,
fallos previsibles y recuperación, métricas útiles, sombreros responsables y
costes aplicables. Al cierre se revisarán ADRs, riesgos, estimación real, calidad,
documentación y validación de usuarios para que los hilos abiertos pasen a la
siguiente fase con responsable y trigger. Las métricas cuantitativas serán líneas
base hasta tener datos; no se convierten en gates con umbrales arbitrarios.

### FASE 0 — Línea base, calidad y dirección (16 días) · Hito 0
0. Consolidar V5 como baseline y retirar supuestos V4 contradictorios.
   Reconciliar `requisitos-v1.md`, `Ioun_Design_System_and_Rules.md`,
   `cambios-v4-a-v5.md`, `plan-desarrollo.md` y `architecture.md`.
1. Verificar Node ≥ 20 en desarrollo local y ejecutar E2E. El entorno actual usa Node 23.9.0; instalar Chromium de Playwright si falta (`npx playwright install chromium`), ya que el último intento no llegó a lanzar los tests por ese motivo.
2. Ejecutar validación completa: `npm run validate` + `cargo fmt/clippy/test` + E2E; registrar excepciones.
3. Redactar política de migraciones `sqlx::migrate!` (`0014+`, copia automática pre-migración de `ioun.db`, guarda `DbSchemaTooNew`, `export_version` independiente, N-1/N-2) y crear fixtures de BD.
4. Ejecutar el protocolo de la capa de texto (`docs/protocolo-capa-texto.md`, criterios A2–A5): decide si el valor por defecto se mantiene.
5. Auditar el contraste del texto secundario: el token actual `#656d78` sobre `--bg-content` (`#dfe3e8`) da 4,06:1, no 4,39:1. Evaluar los pares semánticos usados por la interfaz y ajustar los que no alcancen 4,5:1 para texto normal.
6. Fixtures anonimizados para tests de formatos, watcher y migraciones.
7. **Dirección del proyecto (~10 días adicionales):** crear `docs/adr/README.md` y `docs/adr/000-template.md`; capturar **`ADR-001` a `ADR-016`** (alineados con Board 07 de Figma y las decisiones `D1–D10`). Registrar en el proceso cuándo se requiere un ADR (decisión arquitectónica, de producto que afecte más de una fase o reversión de una decisión) y revisarlo al cierre de fase. Crear `docs/decisiones-abiertas.md` con la fase bloqueante de cada decisión, no fechas calendario; trasladar allí las propuestas pendientes de §3.1.
8. Crear `docs/control-de-cambios.md` y `docs/backlog.md`, con Definition of Ready. Revisar cada propuesta por impacto en alcance, dependencias, calidad, riesgos y esfuerzo antes de incorporarla.
9. Crear `docs/riesgos.md` con probabilidad/impacto, trigger, respuesta, estado y responsable; inicializarlo en esta fase y revisarlo mensualmente. Incluir demanda/validación, capacidad de una sola persona, migraciones/datos, entradas no confiables, dependencias y distribución.
10. Definir el método de estimación en `docs/estimacion.md` y crear `PROGRESS.md`: registrar rangos (optimista/probable/pesimista) para trabajo futuro y esfuerzo real por fase para calibrar estimaciones. No fijar buffers porcentuales, fechas ni SLA de respuesta sin datos de capacidad.
11. Crear `docs/continuidad.md` con instrucciones para retomar el proyecto, decisiones, deuda y publicación; no incluir credenciales ni secretos.
12. Crear `docs/validacion-usuarios.md` con hipótesis de producto y protocolo de entrevistas/feedback. Preparar una beta pequeña antes de v1.0 cuando haya flujos utilizables; objetivo inicial 3–5 personas, sin telemetría automática ni métricas de actividad sin consentimiento.
13. Consolidar `docs/testing-strategy.md`, con mapa de pruebas y fixtures; registrar tendencias de defectos y regresiones en `PROGRESS.md` cuando haya releases, sin fijar cuotas de cobertura o SLA antes de tener una línea base. Definir los criterios manuales de salida y el primer threat model de documentos locales, base de datos, compiladores, dependencias y actualizaciones. Preparar borradores factuales de `SECURITY.md` y `PRIVACY.md`, verificados contra el comportamiento real; añadir código de conducta cuando se abra la contribución externa.
14. Migrar la auditoría de diseño a V5: 147 pantallas canónicas, 294 frames,
   8 colecciones activas/149 variables, 22 estilos tipográficos y el contrato
   único de barra flotante 44 px.
15. Auditar `src/styles/tokens.css` contra las 149 variables activas (incluyendo `#1D1B17` para `surface/paper-warm` oscuro, `#005FC7` para `accent/text` claro y Motion v2) y retirar referencias heredadas de V1–V4 sin romper bindings existentes.
16. **Contrato de planos y elevación (revisión V5):** añadir
   `--border-strong`; inventariar separadores planos, superficies elevadas,
   documentos y páginas sobre fondo cálido/fotográfico. Crear una matriz visual
   que exige 1 px `border/default`, sombra solo en superficies elevadas,
   `border/strong` solo en superficies difíciles y `showShadowBehindNode:
   false/true` según corresponda.

### FASE 1 — v0.2.0 Estabilización y cimientos (16 días) · Hitos 0–1
1. `IounError` tipado (Db/Io/Validation/Sync/NotFound/Conflict/Motor) + variantes de compatibilidad + parser en frontend con mensajes accionables (pantalla 108).
2. Migrar comandos existentes a `Result<T, IounError>`; logging estructurado; diagnósticos sin contenido privado.
3. Watcher: rutas canónicas, normalización Unicode, dedup por contenido, correlación rename, debounce configurable, reintentos, lista de documentos ausentes.
4. **Migración 0014**: columna `path_normalized` con índice (resuelve el scan completo en Windows en `read_pdf_range`/`is_registered_document`), junto con la **copia automática pre-migración** de `ioun.db` y la guarda **`DbSchemaTooNew`** en `db/mod.rs` (`ADR-001`).
5. Contrato `FormatModule` + registro explícito (id, extensiones incluyendo `latex` en `DocumentKind`, capacidades `canRead/canEdit/canAnnotate/canSearch/canCompile/canPrint/canSplit`, estado serializable versionado, vista); adaptar PDF como referencia. **Decisión documentada (`ADR-015`): no tabla `files` genérica todavía**; `documents` + `kind` + `view_state` hasta que el mapeo esté probado con dos formatos.
6. Pruebas de contrato por formato y de restauración/hibernación; política de migración `sqlx` con tests N-1/N-2.
7. Trasladar a `TECH_DEBT.md` lo cerrado; fijar `rust-toolchain` y Node en CI.
8. Antes de ampliar las superficies de interfaz, decidir la estrategia de i18n; documentar entornos (`docs/entornos.md`) y política de actualización de tooling (`docs/tooling.md`) junto con la decisión.
9. No añadir infraestructura de feature flags hasta que exista un consumidor concreto y un caso de rollout que no pueda resolverse con configuración de producto o ramas de desarrollo.
10. Introducir la base del modelo **`spaces`** (tabla `spaces` con espacio por defecto y `space_documents`, compartiendo `documents` sin duplicar archivos) únicamente junto al selector de espacios y las migraciones aditivas `sqlx` necesarias (`D4`).

### FASE 2 — v0.3.0 Multiformato I: EPUB + Markdown + Biblioteca avanzada (85 días) · Hitos 3, 4, 6
La fase crítica. Dos formatos nuevos de extremo a extremo validan el contrato.
La secuencia prevista es EPUB primero y Markdown después: valida el contrato con
lectura antes de añadir edición y conflictos. Se conserva una sola fase y el
alcance/estimación de 85 días; una subdivisión publicable requiere revisión en
Fase 0, no se presupone una versión `v0.3.0a/b`.

1. **Sesión y biblioteca**: modo Enfoque (nombre único «Enfoque», pantallas 23/52), restauración básica de pestañas, búsqueda global con filtros (pantalla 25), etiquetas `#` (5.4), menús contextuales, refinamiento de drag & drop (zona de soltado con token semántico, pantalla 16). La persistencia completa de sesiones/layout se cierra en Fase 5.
2. **EPUB** (pantallas 64–74): **`ADR-009` motor** (spike al inicio de Fase 2: motor propio sobre el contenedor OPF con render propio, o epub.js empaquetado — criterios: offline total, CFI, peso y licencia). Índice discreto en margen, posición CFI, marcador de progreso anclado al texto (65–67), Claro/Sepia/Oscuro, tamaño de fuente, metadatos, estados de apertura/error (73/74). **Cuerpos de EPUB** (pantalla 122: Novela/Ensayo/Técnico/Poesía) y ajustes EPUB (85).
3. **Markdown** (pantallas 48–54): CodeMirror 6 + KaTeX, modos Fuente/Resultado/Dividida, índice por encabezados, autoguardado con debounce, detección de cambio externo y conflicto (98, 100–101), barra de estado, undo/redo, enlaces relativos y backlinks.
4. **La Vela por horario** (pantalla 121, sin ubicación) + opción en Temas; píldora de anulación en el menú de vista del EPUB.
5. Nuevo documento / convertir / estados (03, 12 parcial, 47 ausente, 51 codificación).
6. Pruebas: EPUB sin índice, dañado, Unicode, recursos inseguros; Markdown grande, conflicto real con watcher propio.
7. Empezar dogfooding y recoger feedback cualitativo de flujos completos. La propuesta de beta externa se valida con usuarios antes de comprometer alcance de v1.0; no se requiere analítica remota.
8. V5 consolida el workspace unificado con **múltiples espacios**: integrar
   selector `Biblioteca ● ⌄` (`⌃⌘1–9` / `⌘K`), modo **`Enfoque (⇧⌘F)`**, árbol
   lateral real y barra flotante única `44 px` (`V5-142`) con divisores
   discretos y sin sub-barras apiladas.

### FASE 3 — v0.4.0 Anotaciones, guardado y exportación (38 días) · Hito 7
1. Modelo común `annotations` (bookmark, subrayado con rango/color, nota, ancla por formato, fecha), **absorbiendo y migrando de forma no destructiva `bookmarks` y `comments` existentes** (`ADR-008`).
2. Subrayados PDF con página + texto + posición aproximada; subrayado huérfano (42) y reasignación; anotaciones en EPUB.
3. **Política explícita de persistencia** (`ADR-016`): incrustar en el PDF / copia / solo Ioun; nunca escritura destructiva sin confirmación y copia segura (pantallas 35–37, 44–46: protegido, dañado, solo lectura, en uso, firmado).
4. Descartar con deshacer (38); **constante única `UNDO_WINDOW_MS = 10000` (10 s)**.
5. Exportar anotaciones Markdown/JSON (43) y por perfil; exportación Markdown del editor (55–58).
6. Ajustes **generales o por espacio** con precedencia determinista `Documento > Formato (override de espacio) > Espacio > Formato (general) > Global` (incluyendo tabla `custom_themes` como base de temas).

### FASE 4 — v0.5.0 Compilación local: Typst y LaTeX (42 días) · Hito 5
1. Adaptadores separados con detección de motores, allowlist de ejecutables/argumentos, límites de tiempo/memoria, sin interpolación de contenido en shell.
2. Diagnósticos tipados enlazados a archivo/línea; última salida válida conservada; advertencias en línea.
3. **El Taller** (59/60): fuente/resultado dividida con scroll sincronizado; «error a línea»; permisos explícitos de descarga (Tectonic 186 MB ya diseñado, 87–89 gestor de paquetes con cache).
4. En v1.0, resolver `#include`/`#import`/`![[...]]` bajo la carpeta raíz autorizada del documento fuente (sin requerir aún una entidad Proyecto); compilar al guardar tras debounce/cancelación. Esta fase cubre compilación de documentos individuales; la selección/orden de varios documentos, exclusiones y perfiles de proyecto se integran en v1.1.
5. Pruebas en macOS/Windows/Linux con motores reales instalados; compilación concurrente y cancelación.

### FASE 5 — v0.6.0 Sesiones, macOS, impresión y configuración inicial (24 días) · pantallas 109–110, 119–120, V5-31
1. **Sesiones por espacio**: persistir por espacio y documento página, scroll, zoom, layout, paneles, herramienta activa; «Reanudar sesión…» en Archivo (120) y en la paleta de comandos; almacenamiento local incluido en la copia de seguridad.
2. Menús nativos macOS (109/110) replicando barra flotante; overlay de atajos (corregir «⌘00/⌘90» → «⌘0/⌘9», 104).
3. «Acerca de» (107): versión/build como **variable de Figma y de código** (una sola fuente), rutas de datos, telemetría desactivada.
4. La Vela y Cuerpos (si no se cerraron en Fase 2) + barras por tipo completas.
5. Sustituir tablas antiguas de atajos por la auditoría V5 sin conflictos:
   `⌘,` Ajustes, `⇧⌘R` ¿Qué leer ahora? (Azar), `⇧⌘H` subrayar, `⌥⌘C` copiar
   cita con origen, `⇧⌘L` cita enlazada, `⇧⌘F` **Enfoque**, `⌘1–9` pestañas y
   `⌃⌘1–9` espacios.
6. **Pantalla de configuración inicial con simulador en vivo (`V5-31`):**
   simular en tiempo real vistas (árbol/lista, galería/estantería, vista
   dividida), formas/apariencias (*Ambientes*, esmerilado/opaco, densidad, barra
   `44 px`, «La Vela») y modos/módulos no bloqueantes (múltiples espacios, modo
   `Enfoque`, *Vida lectora*, *Taller académico*, *Inteligencia y Red local*)
   sin escribir en `ioun.db` hasta confirmar. Re-accesible desde Ajustes y Ayuda.

### FASE 6 — v0.7.0 Datos, copia de seguridad y actualizaciones (18 días) · Hito 8
1. Copia de seguridad local única (zip con manifiesto y versión): biblioteca, anotaciones, sesiones, ajustes; crear/restaurar con comprobación; **copia en curso** pausable (81/83); documentos ausentes marcados.
2. Restauración transaccional tras interrupción; modos merge/replace con vista previa y remapeo (extender lo ya existente).
3. Actualizaciones: canal estable, comprobación al inicio, descarga con consentimiento, firma (82).
4. **Export v5** (formato de exportación con versionado): añade anotaciones, sesiones, ajustes por formato. Los proyectos llegarán con la v6 en v1.1.

### FASE 7 — v1.0.0 Validación y salida (16,5 días) · Hitos 10–11
1. Seguridad: auditoría de capacidades/permisos, sanitización de rutas/ZIP/EPUB/diagnósticos, análisis de dependencias y licencias en CI.
2. Rendimiento: medir PDFs grandes, bibliotecas de miles de entradas (paginar `list_documents` si procede), aperturas repetidas, memoria real con el comando de diagnóstico.
3. Accesibilidad: teclado completo, lector de pantalla sobre la capa de texto (cambiar `role`/`aria-hidden` si A2–A5 lo permiten), contraste verificado, reducción de movimiento.
4. Distribución: instaladores reproducibles macOS/Windows/Linux, firma y notarización, asociación de formatos por doble clic, actualización limpia desde versiones previas, desinstalación que conserva datos.
5. Antes de la primera distribución externa: `docs/release-management.md` (release, hotfix, retirada y deprecación), `docs/compatibilidad.md` para SQLite/export/IPC y `docs/comunicacion.md`. Usar canales beta/estable cuando sean necesarios. No se requiere un entorno «staging» de servidor para una app de escritorio; la beta es el canal de pre-release.
6. Documentación de usuario y de desarrollo, `docs/onboarding.md`, guía de contribución y notas de versión. Añadir `SECURITY.md`, `PRIVACY.md` y `ACCESSIBILITY.md` con afirmaciones comprobadas; publicar canal privado de reporte de vulnerabilidades y `docs/licencias.md` con atribuciones y política de aceptación.
7. Antes de comprometer la distribución, estimar costes reales de firma/notarización, tiendas, dominio y CI según las plataformas elegidas; verificar precios vigentes, sin tratar estimaciones históricas como presupuesto.
8. Revisar las hipótesis de producto con feedback de usuarios; documentar la decisión de continuar, ajustar o aplazar el alcance. Registrar incidencias relevantes y un post-mortem breve cuando un incidente produzca aprendizaje accionable.

### FASE 8 — v1.1.0 Proyectos, temas, vista dividida y memoria (46 días) · Hito 2 + 112–118
1. **Proyectos** (spec completa en `docs/features/projects.md`): modelo y migración (entidad propia, sin reutilizar `folders`), creación y conversión reversibles, árbol, orden/roles, patrones de exclusión, salidas recientes, perfiles Borrador/Entrega/Solo texto (pantallas 36–43, 12). Export v6.
2. **Editor de temas y por destino** (92–97): temas de aplicación/EPUB/Markdown, WCAG AA en vivo (ya diseñado: «Texto secundario pasó de 3,9:1 a 6,2:1»).
3. **Vista dividida** (07, 16–20): cápsula de grupo, pestañas con memoria de edición, foco con barra acentuada; aviso de reanudación de pareja (119).
4. **Feed de anotaciones e hilos** (112–116): conmutador Documentos/Anotaciones, filtros por color/etiqueta/formato, tarjeta con «Conectar…», selector de destino con buscador y «Nueva nota» (sustituye al desplegable de 41).
5. Línea de tiempo (117/118) y registro de lectura (123) **opcionales → v1.2**: diseñar ya, construir después.

### Módulos V5 opt-in y horizonte

- Estantería, vida lectora, metadatos opt-in y recomendadores: Fases 7–8 o
  v1.1 según validación de producto.
- ConsentGate, `egress_log`, sincronización LAN y traducción con anclaje:
  no se activan hasta que su amenaza y modelo de recuperación estén cerrados.
- Inspector vivo de estilos, gestor de motores/paquetes y consola tonal:
  ampliar en Typst/LaTeX tras validar el compilador básico.
- Liquify AST, impresión avanzada y exportación unificada: evaluar como
  horizonte o verticales propias, no dentro de la estabilización sin gate.

### Razón del orden y recuperación ante bloqueos

| Fase | Por qué va aquí | Si el gate no se cumple |
|---|---|---|
| 0 — Línea base | Detecta riesgos técnicos y valida la gestión antes de ampliar el producto | Corregir o acotar el gate fallido; no comenzar nuevos formatos por calendario |
| 1 — Cimientos | Errores tipados, watcher y contrato hacen seguro el trabajo multi-formato | Ajustar el contrato o los tests con PDF antes de añadir otro formato |
| 2 — EPUB y Markdown | Valida lectura y después edición/conflicto sobre el contrato, en ese orden | Aislar el fallo del formato; registrar el impacto antes de reordenar alcance o releases |
| 3 — Anotaciones | Requiere anclas de más de un formato para diseñar un modelo común | Mantener anclas específicas por formato; no persistir datos con semántica ambigua |
| 4 — Compilación | Introduce procesos externos y una nueva superficie de seguridad | Bloquear ejecución/distribución hasta corregir escape de raíz, allowlist o fallo de aislamiento |
| 5 — Sesiones/macOS | Persiste el estado cuando los flujos principales ya están definidos | No declarar restauración completa si pierde o mezcla estado entre documentos |
| 6 — Datos y updates | Backup y actualización segura preparan cualquier distribución externa | Bloquear distribución externa hasta que restore e integridad pasen pruebas |
| 7 — v1.0 | Consolida calidad, accesibilidad, seguridad y evidencia de uso sin ampliar scope | Diferir el tag ante defectos críticos de datos, seguridad o accesibilidad |
| 8 — v1.1 | Implementa lo aplazado sobre una base estable | Repriorizar o diferir funciones si la spec o la demanda no justifican el coste |

**Backlog posterior a v1.1** (del manifiesto, ya depurado): Manos/Handoff (choca con «sin cuenta, sin nube»),
Páginas gastadas, Rayos X (primer paso: vista previa de wikilink al pasar, v1.1), Buen vecino
(extensiones nativas), Sellos (solo insignia), Libro común/Almanaque/Colofón (v1.2/v1.5),
grafo visual (descartado por ahora), Pandoc (evaluar), nube/colaboración (descartado del núcleo).

---

## 3. Decisiones ratificadas y acuerdos de ejecución

| # | Decisión | Acuerdo |
|---|---|---|
| D1 | Alcance de v1.0/v1.1 | **Ratificado:** opción A; Proyectos, temas y vista dividida en v1.1.0 |
| D2 | Modelo de formatos | **Ratificado:** conservar `documents` + `kind` + `view_state`; no crear tabla genérica `files` hasta validar al menos dos formatos completos (`ADR-015`) |
| D3 | Motor EPUB | **Acordado:** hacer el análisis comparativo al inicio de la Fase 2; seleccionar motor por soporte offline, CFI, peso y licencia antes de implementarlo (`ADR-009`) |
| D4 | Migraciones aditivas bajo demanda | **Ratificado:** ninguna tabla o migración (`spaces`, `projects`, etc.) se añade sin su primer consumidor real; `sqlx::migrate!` (`0014+`) con copia pre-migración y `DbSchemaTooNew` (`ADR-001`) |
| D5 | Ventana de deshacer | **Ratificado:** 10 s mediante `UNDO_WINDOW_MS`; corregir el valor de 17 s en Figma |
| D6 | Nombre del modo | **Ratificado:** **`Enfoque`** (`⇧⌘F`) en toda la documentación y en Figma |
| D7 | Conversión de esfuerzo a calendario | **Criterio ratificado:** conservar días-persona y no tratar las semanas como fechas; recalcular cuando se conozcan horas por jornada y disponibilidad efectiva |
| D8 | Separación de planos y elevación | **Ratificado:** los separadores usan 1 px `border/default` sin sombra; las superficies elevadas usan `border/default` más sombra de elevación; `border/strong` solo se usa sobre foto o `surface/paper-warm` (`#1D1B17` oscuro); los shadows permanecen desactivados en planos |
| D9 | Múltiples espacios y configuración | **Ratificado:** workspace unificado con tabla `spaces` compartiendo `documents` (sin duplicar archivos). Los ajustes pueden ser generales o por espacio (`Documento > Formato (espacio) > Espacio > Formato (general) > Global`) (`ADR-003`) |
| D10 | Configuración inicial con simulador | **Ratificado:** toda capacidad no bloqueante o modo opcional se previsualiza en tiempo real en la pantalla de configuración inicial (`V5-31`: vistas, formas, modos y módulos) sin alterar `ioun.db` hasta confirmar |

### 3.1 Propuestas de segunda ronda pendientes de ratificación

Estas propuestas no alteran todavía versiones, arquitectura, esquema, export ni
las estimaciones consolidadas. Se registrarán en `docs/decisiones-abiertas.md`
durante la Fase 0, con su fase bloqueante; no tienen fecha de calendario.

| Propuesta | Tratamiento provisional | Qué falta para decidir |
|---|---|---|
| Dividir la Fase 2 en una entrega EPUB y otra Markdown/biblioteca | Mantener el orden EPUB → Markdown dentro de v0.3.0; no crear subversiones ni cambiar los 85 días por ahora | Desglose de dependencias, valor de poder publicar EPUB antes y nueva estimación basada en capacidad |
| Añadir días de gobernanza en cada fase, además de los 10 días de Fase 0 | No incluidos aún en el total de 301,5 días-persona | La segunda ronda suma 24 días hasta v1.1.0, elevando su propio acumulado a 325,5; validar qué trabajo es incremental y evitar contar dos veces tareas ya planificadas |
| Implementar i18n ES/EN en v0.6.0 | La decisión arquitectónica se mantiene antes de ampliar la interfaz; no se comprometen idiomas ni fecha de implementación | Necesidad de usuarios, alcance de idiomas, tecnología y coste de migrar strings |
| Crear feature flags durante Markdown | No construir infraestructura sin un flujo real que la consuma | Definir un caso de rollout, ciclo de retirada y diferencia frente a configuración normal |
| Añadir colaboración/sincronización en v1.2.0 y preparar ganchos ahora (`document_uuid`, timestamps, versión de `view_state`, origen de exportación, ajustes por dispositivo) | No añadir tablas/campos, red, migraciones ni requisitos al export para una colaboración hipotética; no forma parte del alcance ratificado | Evidencia de demanda después de v1.1.0, threat model, modelo de privacidad y ADR de producto/arquitectura |
| Adoptar umbrales numéricos de cobertura, rendimiento, NPS, tamaño de beta o cero defectos por severidad | Usar mediciones como línea base; no convertir los valores de la segunda ronda en gates | Línea base reproducible, definición del método y criterio de aceptación apropiado para cada métrica |
| Reorganizar ahora todo el código a `src/features`, `src/formats` y nuevos dominios Rust | Evolucionar desde los seams existentes, creando módulos cuando haya implementación concreta; no hacer una migración masiva anticipada | Verificación contra `docs/architecture.md`, consumidores reales y plan de migración incremental |
| Fijar presupuesto o distribución pública en v0.7.0 | Sin compromiso; los costes de certificados, dominio, CI y tiendas se verificarán antes de distribuir | Plataformas objetivo, precios vigentes, política de firma y gates de backup/actualización |

## 4. Workstream Figma (paralelo, antes de cada fase que lo consuma)

1. **Correcciones detectadas en Figma vivo (`474:35216`, `510:7556`):**
   - Renombrar *Lectura serena* / *Serena* → **`Enfoque`** en `V5-141`, `V5-05`, `V5-53`, `V5-78` y referencias relacionadas.
   - En `V5-141`: desduplicar `⌥⌘C` moviendo *Cita enlazada* a **`⇧⌘L`**, añadir **`⌃⌘1–9`** para cambio de espacio y vincular `Ayuda → Notas de la versión` a la variable única `Meta / app/version` (`1.0.0`).
   - En `V5-31`: ampliar la pantalla de configuración inicial con el **simulador interactivo en vivo** de vistas, formas/apariencias, múltiples espacios, modo `Enfoque` y módulos opt-in no bloqueantes.
   - En Contratos `Board 07`: alinear `ADR-001..016` (actualizar `ADR-001`, `ADR-003`, `ADR-008` y añadir `ADR-015` y `ADR-016`).
   - En Contratos `Board 08`: actualizar el esquema SQLite a `sqlx::migrate!` (`0014+`) e incorporar `spaces`, `space_documents`, `custom_themes`, `md_custom_functions`, `sessions`, `egress_log`, `lan_devices` y FTS5.
2. **Fixes históricos verificados** (1–2 días): 7 «Quitar de la biblioteca»; 99 estado vacío con los 5 formatos; 104 «⌘0/⌘9»; 107 versión como variable; 03 telón 45 % + CTA deshabilitado; 16 zona de soltado discontinua + cruceta; texto secundario ≥ 4,5:1 en claro; 41 selector → 116.
3. **Pantallas nuevas 112–123 con gemela oscura el mismo día** (12 pantallas, ~14 días repartidos
   en las fases que las consumen): 112–116 feed/hilos (v1.1), 117–118 línea de tiempo (v1.2),
   119 aviso pareja (v1.1), 120 Archivo › Reanudar (v0.6.0), 121 Vela por horario (v0.3.0),
   122 Cuerpos EPUB (v0.3.0), 123 Registro de lectura (v1.2).
4. **Matriz de cobertura V5 actualizada** con las versiones de este plan;
   verificar **60 secciones (30 claras + 30 oscuras)** y **147 pantallas canónicas / 294 frames**.
5. Añadir a El Taller (59/60) «error a línea» y scroll sincronizado (v0.5.0); unificar el undo (`D5`, `10 s`).
6. Usar `Ioun · V5 · Espacios y Vida Lectora` (`474:35216`) como canvas activo
   y `Ioun · Contratos · Sistema y Estados` (`510:7556`) como fuente de verdad
   para tokens, estados, atajos y esquema.
7. Mantener paridad claro/oscuro y aplicar una auditoría común de superficies:
   planos sin sombra y con `border/default`; menús, tarjetas, popovers, modales
   y toasts con elevación detrás del nodo; páginas con `elevation/3`; líneas
   fuertes exclusivamente sobre fotografía o `surface/paper-warm` (`#1D1B17` en
   oscuro); divisores verticales discretos permitidos dentro de la cápsula
   `44 px` (`V5-142`).

## 5. Estimaciones consolidadas

| Fase | Versión | Días-persona |
|---|---|---:|
| 0 | Línea base, calidad y dirección | 16 |
| 1 | v0.2.0 | 16 |
| 2 | v0.3.0 | 85 |
| 3 | v0.4.0 | 38 |
| 4 | v0.5.0 | 42 |
| 5 | v0.6.0 | 24 |
| 6 | v0.7.0 | 18 |
| 7 | **v1.0.0** | **16,5** |
| | **Subtotal v1.0** | **255,5** |
| 8 | v1.1.0 | 46 |
| | **Total** | **301,5** |

El trabajo de dirección añade aproximadamente 10 días-persona a la Fase 0
existente. Las cifras son la **línea base heredada de V4** (estimaciones de
alcance, no fechas ni compromisos). Durante la Fase 0 se establecerá la
capacidad efectiva, se registrarán rangos y se **recalibrarán las fases**
incorporando los deltas V5 (*Múltiples espacios*, *Simulador de configuración
inicial `V5-31`*, *Impresión `canPrint`*, *`ConsentGate`/`egress_log`*,
*Inspector vivo `Estilos (N)`*, *Funciones propias Markdown* y *Estudio de
Exportación*). No se convierten días a semanas hasta contar con horas efectivas
por jornada, disponibilidad semanal y ausencias previstas.

## 6. Riesgos y mitigaciones

La Fase 0 convertirá esta lista inicial en un registro vivo: puntuación de
probabilidad e impacto (1–5), trigger, respuesta, responsable y estado. Se revisa
mensualmente y al cierre de fase; las puntuaciones iniciales no se tratarán como
mediciones objetivas.

| Riesgo inicial | Trigger | Respuesta prevista |
|---|---|---|
| Alcance/capacidad excede lo sostenible | Dos hitos consecutivos se desvían de su rango probable | Reducir o reordenar alcance mediante control de cambios; no extender fechas supuestas |
| Motor EPUB inadecuado | El spike no demuestra offline, CFI, licencia y peso aceptables | Comparar alternativas mediante ADR antes de implementar |
| Compiladores Typst/LaTeX amplían superficie de ataque | Ejecución o resolución de rutas fuera de la raíz autorizada | Allowlist, límites, aislamiento y pruebas en los tres SO |
| Migración o restauración daña datos locales | Falla de actualización/restauración o pérdida de integridad | N-1/N-2, backup previo, pruebas de interrupción y rollback transaccional |
| Dependencia crítica cambia o queda comprometida | Aviso de seguridad, abandono o incompatibilidad de actualización | Revisar cambios/licencias; fijar versiones y preparar alternativa cuando sea crítico |
| Validación de demanda insuficiente | Entrevistas contradicen la hipótesis o no se recluta beta | Revisar propuesta de valor antes de ampliar alcance; documentar decisión |
| Continuidad de una persona | No se puede retomar una tarea o publicar usando solo documentación | Guía de continuidad, ADRs, proceso reproducible y deuda priorizada |
| Calidad o accesibilidad se degrada | Fallos escapados, regresión medible o barrera reportada | CI, revisión manual, registro de defectos y post-mortem ligero si procede |

## 7. Próximos pasos

1. Cerrar la Fase 0: baseline técnica y documentos mínimos de dirección, validación y continuidad.
2. Registrar **`ADR-001` a `ADR-016`** en `docs/adr/` durante la Fase 0 y mantener un registro de decisiones abiertas con sus fases bloqueantes.
3. Aplicar los ajustes de Figma (§4), incluido el renombrado a `Enfoque`, desduplicado `⌥⌘C` → `⇧⌘L`, versión `app/version` y el simulador interactivo de `V5-31`.
4. Abrir `0014_path_normalized.sql` junto con la copia pre-migración y la guarda `DbSchemaTooNew` (`ADR-001`): es la primera migración del plan, es aditiva y desbloquea Windows.
5. Iniciar Fase 1 con el enum `IounError` en Rust y la variante de compatibilidad `Legacy(String)`.
6. Trasladar las propuestas pendientes de §3.1 al registro de decisiones abiertas; no implementar ganchos de colaboración ni cambiar el esquema antes de una decisión.
7. No convertir días-persona en semanas ni fechas hasta medir capacidad efectiva y recalibrar las estimaciones.

## 8. Definición de «hecho» (global, se aplica a toda fase)

- CI verde: typecheck, svelte-check, lint, tests frontend, fmt/clippy/tests Rust, build en 3 SO.
- Migraciones nuevas: aditivas, con prueba de actualización desde la versión anterior y de conservación de datos.
- Ningún formato se declara soportado hasta que su flujo diseño está completo (admisión → apertura → estados de error).
- Paridad claro/oscuro y estados vacío/carga/error en todo recorrido nuevo.
- Errores tipados con mensaje accionable; nunca `unwrap` que llegue al usuario.
- Documentación: ADR si hay decisión, TECH_DEBT actualizado, spec de flujo si es nuevo.
- Superficie visual: separadores con `border/default` y sin sombra; superficies
  elevadas con sombra detrás del nodo y borde tenue; `border/strong` solo sobre
  foto o papel cálido; páginas con elevación de documento correspondiente.
