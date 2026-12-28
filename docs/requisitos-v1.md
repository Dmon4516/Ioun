# Ioun 1.0 — Requisitos consolidados V5

Fecha de corte: 2026-12-28

Este documento convierte el diseño V5 y las reglas de producto en requisitos
verificables. Prevalece sobre estimaciones, pantallas y notas de V4 que entren
en conflicto. Su especificación visual complementaria es
[`Ioun_Design_System_and_Rules.md`](./Ioun_Design_System_and_Rules.md); el plan
de entrega está en [`plan-desarrollo.md`](./plan-desarrollo.md).

## 1. Alcance del producto

Ioun será una aplicación de escritorio local-first para leer, escribir y estudiar
documentos PDF, EPUB, Markdown, Typst y LaTeX en un único workspace.

Fuera del núcleo:

- los motores de nube, traducción, OCR, recomendaciones y sincronización LAN
  requieren activación explícita;
- no habrá cuentas obligatorias, servidores propios ni telemetría automática;
- los originales se mantienen intactos salvo una acción explícita de guardado,
  exportación o escritura autorizada;
- la colaboración remota no forma parte de Ioun 1.0.

## 2. Requisitos funcionales

### RF-01 Biblioteca y archivos

- Mantener documentos, carpetas sincronizadas, etiquetas, citas y papelera en
  SQLite.
- Preservar el orden manual de la biblioteca y no reordenar documentos al
  abrirlos o editarlos.
- Permitir buscar, abrir, mover, renombrar, duplicar, eliminar y restaurar desde
  el árbol lateral.
- Mostrar estados vacío, carga, resultado, ausencia, error, conflicto y fuera
  de línea sin mensajes de éxito falsos.

### RF-02 Workspace unificado, múltiples espacios y modo Enfoque

- El workspace tendrá un selector `Biblioteca ● ⌄`, navegación superior, árbol
  lateral y barras integradas al documento activo.
- Soportará **múltiples espacios configurables** (`spaces`) compartiendo el
  inventario único `documents` (sin duplicar archivos en disco), con cambio
  rápido desde el selector `Biblioteca`, `⌘K` y **`⌃⌘1–9`**.
- Los ajustes (incluidos *Ambiente*, tema, «La Vela», módulos activos y valores
  por formato) podrán configurarse a nivel **general** o **por espacio**, con
  resolución determinista:
  `Documento > Formato (override de espacio) > Espacio > Formato (general) > Global`.
- El modo **`Enfoque (⇧⌘F)`** ocultará el cromo superior para concentración sin
  perder el acceso a la vista dividida.
- Una vista dividida podrá combinar PDF/EPUB con Markdown u otro documento.
- El lector conservará posición, zoom, modo de vista y estado del panel por
  documento.

### RF-03 Formatos

- Cada formato implementará un `FormatModule` con capacidades declaradas:
  leer, editar, anotar, buscar, compilar, imprimir y dividir (`DocumentKind`
  incluye `pdf`, `epub`, `markdown`, `typst` y `latex`).
- Una capacidad no disponible no se simulará ni se mostrará como disponible.
- PDF soportará navegación, texto, búsqueda, zoom, anotación e impresión
  conforme al contrato `canPrint`.
- EPUB soportará CFI, índice, reflujo, marcadores resistentes al cambio de
  tipografía, columnas, temas y estados de apertura segura.
- Markdown soportará fuente/resultado/dividida, índice, guardado, conflicto,
  enlaces relativos y vista previa editable.
- Typst y LaTeX tendrán detección de motores, compilación cancelable,
  diagnósticos con ubicación y conservación del último PDF válido.

### RF-04 Guardado y conflictos

- No sobrescribir un original silenciosamente.
- Detectar cambios externos con una ventana de resolución basada en hash.
- Resolver mediante conservar local, aceptar disco o guardar como copia.
- Mantener una copia de respaldo y ofrecer deshacer durante 10 s.
- No borrar borradores al cambiar de pestaña, hibernar o cerrar una operación.

### RF-05 Anotaciones y citas

- `annotations` unificará marcadores, subrayados y notas con anclajes por
  formato (CFI EPUB, rectángulo/página PDF y offsets Markdown), absorbiendo y
  migrando sin pérdida los registros existentes de `bookmarks` y `comments`
  (`ADR-008`).
- Mantener texto, nota, color, etiquetas y fecha.
- Los anclajes huérfanos pasarán a `Requiere reanclar`.
- Permitir exportar citas y anotaciones en formatos locales documentados.

### RF-06 Sesiones y memoria

- Persistir pestañas, espacio activo, documento activo, página/CFI/cursor,
  zoom, paneles y disposición sin depender del estado interno de un formato.
- Aplicar hibernación LRU dentro del límite configurable de pestañas.
- Restaurar una sesión sin cambiar accidentalmente la posición de lectura.

### RF-07 Privacidad y consentimiento

- Ningún texto, documento o traducción podrá salir del equipo sin acción y
  consentimiento explícitos.
- Registrar solo metadatos autorizados en `egress_log` (documento, alcance,
  proveedor y tiempos); nunca contenido extraído.
- La compatibilidad con LAN no se activará sin emparejamiento y revocación.

### RF-08 Vida lectora opt-in (no bloqueante)

- Como suite **opt-in no bloqueante** para v1.0, ofrecer Estantería, estados de
  lectura, azar (`⇧⌘R`), recuentos, horarios y ficha de libro como módulo
  activable.
- Toda búsqueda de metadatos o recomendación será opt-in y requerirá revisión
  antes de escribir en SQLite.

### RF-09 Exportación e impresión

- Exportación en formatos versionados (`export_version` independiente del
  esquema interno SQLite) con manifiesto y opciones por perfil.
- Imprimir solo donde `canPrint` sea verdadero; explicar las limitaciones sin
  fingir soporte.
- PDF, Typst y LaTeX podrán usar el flujo nativo; Markdown tendrá una hoja
  dedicada con `@media print`.

### RF-10 Configuración inicial con simulador en vivo (`V5-31`)

- Ofrecer una pantalla de configuración inicial interactiva que **simule en
  tiempo real** todas las opciones no bloqueantes y modos disponibles antes de
  aplicarlos:
  - **Vistas:** árbol/lista, galería/estantería y vista dividida.
  - **Formas y apariencia:** *Ambientes*, material esmerilado/opaco, densidad,
    barra flotante `44 px` y «La Vela».
  - **Modos y módulos:** múltiples espacios (configuración general o por
    espacio), modo `Enfoque (⇧⌘F)` y activación/desactivación de las suites
    opt-in (*Vida lectora*, *Taller académico*, *Inteligencia y Red local*).
- La simulación será pura en memoria: no escribirá ni alterará `ioun.db` hasta
  que el usuario confirme.
- Seguirá accesible en cualquier momento desde `Ajustes → Aplicación y módulos`
  y `Ayuda → Guía de inicio rápido`.

## 3. Requisitos de datos

- SQLite con `journal_mode=WAL`, `foreign_keys=ON`, `synchronous=NORMAL` y
  `busy_timeout=5000`.
- **`sqlx::migrate!` (`0014+`) como única fuente de verdad** del versionado de
  esquema, con **copia automática pre-migración** de `ioun.db` antes de aplicar
  migraciones pendientes, guarda **`DbSchemaTooNew`** ante downgrade y
  **`export_version`** independiente para backups y exportaciones (`ADR-001`).
- FTS5 para búsqueda de biblioteca y contenido permitido.
- Tabla `spaces` compartiendo el inventario único `documents` (sin duplicar
  archivos en disco), más tablas aditivas `space_documents`, `annotations`
  (migrando `bookmarks` y `comments`), `conflicts`, `custom_themes`,
  `md_custom_functions`, `sessions`, `egress_log`, `book_metadata_cache`,
  `reading_sessions` (con `space_id`), `reading_schedules`, `translation_jobs`,
  `translation_units`, `sync_outbox` y `lan_devices`.
- Regla `D4`: cada migración se añade **únicamente** junto a su primer
  consumidor real, conserva datos existentes y tendrá pruebas N-1/N-2.
- Las exportaciones deben validar integridad y poder restaurarse
  transaccionalmente.

## 4. Requisitos visuales e interacción

- Separación mediante tres planos tonales; no líneas divisorias duras en todos
  los paneles.
- Barra flotante única de 44 px, radio 22 px y borde neutro tenue (`1 px`),
  con divisores verticales discretos entre grupos funcionales (`V5-142`).
- Máximo 8–9 controles primarios; el resto irá a desbordamiento.
- Cada barra tendrá un único acento activo de formato (`PDF` coral, `EPUB` verde
  salvia, `Markdown` azul cobalto, `Typst` violeta, `LaTeX` ámbar).
- `×` cerrará el nivel contextual; `←` volverá a la biblioteca.
- El estado externo (errores, avisos, compilación y motor) quedará fuera de la
  píldora de acción.
- Se usarán anillos circulares compactos para progreso.
- Los separadores de planos tendrán `showShadowBehindNode: false`.
- Las superficies elevadas tendrán `showShadowBehindNode: true`.
- `border/default` (`--border`) será el borde de 1 px en separadores y superficies elevadas.
- `border/strong` (`--border-strong`) será sólido de 1 px solo sobre fotos o
  `surface/paper-warm` (`#F7F3E9` claro / `#1D1B17` oscuro) donde la línea tenue
  desaparezca.
- Se aplicarán 8 colecciones de variables activas (149 variables, incluyendo
  `accent/text #005FC7` claro y Motion v2) y 22 estilos tipográficos conforme
  al contrato V5.

## 5. Requisitos no funcionales

### RNF-01 Accesibilidad y contraste

- Texto normal con contraste WCAG AA mínimo 4.5:1.
- Navegación completa por teclado y foco visible.
- Estados y acciones tendrán nombres accesibles.
- `prefers-reduced-motion` eliminará animaciones no esenciales.
- Atajos no colisionarán con menús nativos de macOS.

### RNF-02 Rendimiento y memoria

- La biblioteca virtualizará grandes colecciones; el objetivo de validación es
  5.240 documentos.
- Las páginas PDF seguirán límites de memoria configurables y carga progresiva.
- Los trabajos pesados no congelarán la interfaz ni perderán progreso.
- Las búsquedas y actualizaciones frecuentes tendrán debounce medido.

### RNF-03 Seguridad local

- Validar rutas, ZIP/EPUB, argumentos de compilador y entradas IPC.
- Usar allowlist de motores y no interpolar texto en shell.
- Mantener capacidades Tauri mínimas y auditoría reproducible.
- No registrar contenido privado en logs o diagnósticos.

### RNF-04 Calidad y plataformas

- CI verificará frontend, Rust, migraciones y build en macOS, Windows y Linux.
- Toda capacidad nueva tendrá pruebas unitarias, de componente e integración
  donde sea relevante.
- Los recorridos principales tendrán pruebas E2E en claro y oscuro.
- Una instalación firmada/no-tarizada conservará datos y podrá migrar desde
  versiones compatibles.

### RNF-05 Contrato visual de bordes y elevación

- Separadores: `1 px`, `--border`, sin sombra detrás del nodo.
- Superficies elevadas: `--shadow` o `--shadow-lg`, con sombra detrás del nodo
  y `1 px solid --border`.
- Páginas/documentos: `--shadow-page`; no usar sombra de menú/modal.
- Superficies sobre foto o papel cálido: `1 px solid --border-strong` solo
  cuando el borde tenue no sea legible.
- El modo claro usa `#8A94A6` y el modo oscuro `#596375` para
  `--border-strong`; `surface/paper-warm` oscuro usa `#1D1B17` y `accent/text`
  claro usa `#005FC7` (WCAG AA).
- Motion v2: `--dur-micro: 90ms`, `--dur-control: 140ms`,
  `--dur-surface: 190ms`, `--dur-atmosphere: 260ms`, con `--ease-calm`,
  `--ease-exit`, `--ease-detent` y degradación inmediata bajo
  `prefers-reduced-motion`.

## 6. Atajos maestros

| Acción | Atajo | Alcance |
|---|---|---|
| Ajustes | `⌘,` | Global |
| Búsqueda/comandos | `⌘K` | Global |
| Barra lateral | `⌘B` | Global |
| Modo Enfoque | `⇧⌘F` | Global |
| Vista dividida | `⌘\` | Global |
| Cambiar de pestaña abierta | `⌘1–9` | Ventana |
| Cambiar de espacio | `⌃⌘1–9` | Global (también vía `Biblioteca` y `⌘K`) |
| Una / dos páginas PDF | `⌥⌘1` / `⌥⌘2` | PDF |
| Elegir libro al azar | `⇧⌘R` | Vida lectora (Reanudar sesión en `Archivo` y `⌘K`) |
| Subrayar selección | `⇧⌘H` | Anotar |
| Copiar cita con origen | `⌥⌘C` | Edición |
| Cita enlazada | `⇧⌘L` | Anotar |
| Compilar / recargar | `⌘R` | Taller / Global |
| Guardar fuente | `⌘S` | Editor |
| Imprimir | `⌘P` | Global |

## 7. Criterios de aceptación de Ioun 1.0

Ioun 1.0 estará listo cuando:

1. los recorridos PDF, EPUB, Markdown, Typst y LaTeX estén implementados como
   capacidades reales, no pantallas aisladas;
2. las migraciones `sqlx` (`0014+`, con copia pre-migración y guarda
   `DbSchemaTooNew`), restauración, papelera y conflictos sean resistentes a
   cierres interrumpidos;
3. la arquitectura visual V5 y el simulador de configuración inicial (`V5-31`)
   superen la auditoría claro/oscuro y accesibilidad;
4. los motores de salida, internet y LAN tengan ConsentGate verificable;
5. los installers sean reproducibles y se actualicen sin perder datos;
6. la documentación de usuario, privacidad, seguridad y continuidad corresponda
   al comportamiento real;
7. los gates técnicos, de migración y E2E de
   [`plan-desarrollo.md`](./plan-desarrollo.md) estén verdes.
