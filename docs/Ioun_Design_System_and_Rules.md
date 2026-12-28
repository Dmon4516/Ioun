# Ioun — Sistema de diseño V5, Motion System v2 y Reglas de producto

**Documento maestro de diseño vigente (corte: `2026-12-28`).** Unifica la arquitectura de producto, el sistema visual Editorial-Metro v2, los tokens, el sistema de movimiento, los flujos especializados, el contrato SQLite, el registro `ADR-001`–`ADR-016` y la tabla maestra de atajos sin conflictos.

Sincronizado con:
- Figma vivo: [**Ioun · V5 · Espacios y Vida Lectora**](https://www.figma.com/design/mbRQl5Etzxm6DOmZRDtxF3/Iuon-Viewer?node-id=474-35216) (`474:35216`) — **60 secciones (`30 Light` + `30 Dark`: `01–26` + `03B`, `17B`, `18B`, `19B`), 147 pantallas canónicas / 294 frames**.
- Figma Contratos: [**Ioun · Contratos · Sistema y Estados**](https://www.figma.com/design/mbRQl5Etzxm6DOmZRDtxF3/Iuon-Viewer?node-id=510-7556) (`510:7556`) — **10 tableros de contratos y 70 componentes maestros**.
- Base histórica V4 (solo lectura): `Ioun · Diseño` (`87:1895`).
- Documentación complementaria: [`plan-desarrollo.md`](./plan-desarrollo.md), [`requisitos-v1.md`](./requisitos-v1.md), [`cambios-v4-a-v5.md`](./cambios-v4-a-v5.md), [`architecture.md`](./architecture.md) y [`src/styles/tokens.css`](../src/styles/tokens.css).

> [!IMPORTANT]
> **Autoridad del documento:** Las secciones **§0–§11** constituyen la única especificación normativa vigente para Ioun 1.0. El **[Apéndice A](#apéndice-a--historial-evolutivo-archivado-v12--v21)** conserva el historial evolutivo (`V1.2 → V2.1`) estrictamente como referencia archivada; ante cualquier discrepancia, prevalece siempre el cuerpo vigente (§0–§11).

---

## 0. Resumen ejecutivo del baseline V5 / Ioun 1.0

| Dimensión | Valor vigente |
|---|---|
| **Arquitectura de espacios** | **Workspace unificado con múltiples espacios configurables** (`spaces`) compartiendo el inventario único `documents` (sin duplicar archivos en disco), con ajustes **generales o por espacio** |
| **Modo sin distracciones** | **Modo `Enfoque` (`⇧⌘F`)** — oculta el cromo superior manteniendo acceso a vista dividida (`⌘\`) |
| **Cobertura Figma viva (`474:35216`)** | **60 secciones** (`30 Light` + `30 Dark`: `01–26` + `03B`, `17B`, `18B`, `19B`) · **147 pantallas canónicas / 294 frames** |
| **Contratos (`510:7556`)** | **10 tableros vinculantes** · **70 componentes maestros** (`Editorial-Metro v2`) |
| **Tokens** | **8 colecciones activas / 149 variables** (`+ 2` colecciones `_Archive` / `62` vars) · **22 estilos tipográficos** |
| **Barra flotante (`V5-142`)** | Cápsula única tonal de **`44 px`**, radio **`22 px`**, borde neutro `1 px`, **máx. 8–9 controles + `⋯`**, 1 acento de formato, divisores verticales discretos entre grupos |
| **Bordes y elevación (`D8` / RNF-05)** | Planos: `1 px --border` **sin sombra** (`showShadowBehindNode: false`); elevados: `1 px --border` + sombra (`showShadowBehindNode: true`); hojas: `--shadow-page`; `--border-strong` solo sobre fotos o `surface/paper-warm` |
| **Configuración inicial (`V5-31`)** | Pantalla interactiva con **simulador en vivo** de vistas, formas/apariencias, múltiples espacios, modo `Enfoque` y módulos opt-in no bloqueantes |
| **Persistencia SQLite** | `sqlx::migrate!` (`0014+`) + **WAL + FTS5** + copia automática pre-migración + guarda `DbSchemaTooNew` + `export_version` independiente |
| **Decisiones de arquitectura** | **`ADR-001` a `ADR-016`** (unificado con Board 07) |
| **Atajos macOS** | **0 conflictos** (`⌘,` Ajustes, `⇧⌘F` Enfoque, `⇧⌘R` Azar, `⇧⌘H` Subrayar, `⌥⌘C` Copiar cita, `⇧⌘L` Cita enlazada, `⌘1–9` Pestañas, `⌃⌘1–9` Espacios) |

---

## 1. Ideología de producto y los cuatro puentes

Ioun es un **entorno de escritorio local-first** para leer, escribir, compilar y estudiar **PDF, EPUB, Markdown, Typst y LaTeX** dentro de un mismo workspace calmado. Cada decisión de diseño sirve a cuatro principios:

1. **Calma y legibilidad primero:** el cromo retrocede tras bordes estructurales de `1 px` y planos tonales suaves para que el texto y la notación matemática lideren siempre.
2. **Orden personal y utilidad directa:** el usuario controla el orden manual de su biblioteca (`librarySort: "manual"`). Ioun nunca reordena archivos al abrirlos o editarlos.
3. **Personalidad sin caos:** la personalización se articula mediante *Ambientes*, material (esmerilado/opaco), densidad, «La Vela», múltiples espacios y precedencia determinista — nunca CSS libre que rompa el contraste WCAG AA.
4. **Honestidad local-first:** los originales nunca se sobrescriben en silencio; las capacidades no disponibles explican el motivo (`canPrint = false`, motor ausente) y los procesos largos muestran progreso real reanudable.

> [!IMPORTANT]
> **Invariantes no negociables:** cero cuentas obligatorias, cero telemetría automática, copias de respaldo ante conflictos (`app_data/conflicts/`), ventana de deshacer unificada **`UNDO_WINDOW_MS = 10000` (10 s)** y `ConsentGate` explícito + `egress_log` (solo metadatos, nunca texto) antes de cualquier salida de red.

### Qué rechaza explícitamente Ioun
- Sin nube obligatoria ni *lock-in*.
- Sin inflado de IDE (no Monaco, no barras de actividad apiladas).
- Sin IA teatral ni animaciones elásticas de juguete (sin láseres de OCR ni *popups* de traducción al pasar el puntero).

---

## 2. Arquitectura espacial: Workspace unificado con múltiples espacios

Ioun utiliza **un único shell Editorial-Metro** capaz de alojar **múltiples espacios configurables** (`spaces`) que comparten el inventario único `documents` sin duplicar archivos en disco.

```mermaid
flowchart LR
  App["L-Cradle (--bg-app)"] --> Rail["Rail lateral unificado (260 px, Cmd+B)"]
  App --> Tabs["Barra de pestañas unidas (44 px, Cmd+1-9)"]
  Rail --> Switcher["Selector Biblioteca / Espacios (Ctrl+Cmd+1-9)"]
  Rail --> Nav["Navegacion: Estanteria, Archivos, Etiquetas, Citas, Diario"]
  Rail --> Tree["Arbol de archivos CRUD + anillos de progreso"]
  Tabs --> Stage["Superficie de documento / Vista dividida (Cmd+\)"]
  Stage --> Dock["Inspector acoplado (324..480 px)"]
  Stage --> Bar["Barra flotante unica (44 px, radio 22 px)"]
```

### Reglas de composición y múltiples espacios
- **Selector `Biblioteca ● ⌄`:** permite crear, renombrar, ordenar y alternar espacios (`⌃⌘1–9`, `⌘K` o clic). Cada espacio conserva opcionalmente su propia organización de carpetas/documentos (`space_documents` / `folders.space_id`), *Ambiente*, módulos activos y valores por defecto; los ajustes pueden definirse a nivel **general** o **por espacio**.
- **Pestañas unidas:** las pestañas (`⌘1–9`) se acoplan directamente al plano de la hoja activa.
- **Modo `Enfoque` (`⇧⌘F`):** oculta el cromo superior y la barra lateral para concentrarse en un único documento (manteniendo `⌘\` vista dividida disponible bajo demanda) con transición calmada y **cero salto de coordenadas de scroll**.
- **Inspector acoplado (regla dura):** cuando se abre un inspector derecho (`324–480 px`), reduce el ancho del espacio de documento, vuelve a centrar la hoja y la barra flotante `44 px` dentro del ancho útil y mantiene el aviso de sincronización dentro de los límites visibles.
- **Superficies globales:** `⌘K` Búsqueda/comandos, `Etiquetas (#)`, `Archivo de citas`, `Papelera`, `Ajustes (⌘,)`, `Privacidad` y `Red local` comparten envoltorio limpio y consistente.

---

## 3. Contrato visual: bordes, elevación y barra flotante `44 px` (`V5-142`)

### 3.1 Contrato de planos, bordes y elevación (`D8` / RNF-05)
- **Separadores de planos** (`sidebar` / `titlebar` / `content`): línea estructural `1 px solid var(--border)` como pista primaria (apoyada por el escalón tonal `--bg-app → --bg-sidebar → --bg-content`), con **`showShadowBehindNode: false`** (sin sombra).
- **Superficies elevadas** (barras flotantes `44 px`, menús, tarjetas, popovers, modales, toasts): `1 px solid var(--border)` + `--shadow` o `--shadow-lg` con **`showShadowBehindNode: true`**.
- **Hojas y páginas de documento:** elevación dedicada `--shadow-page` (`elevation/3`).
- **Línea fuerte `--border-strong`** (`#8A94A6` claro / `#596375` oscuro): **exclusiva** sobre fotografía o `surface/paper-warm` cuando `--border` pierda legibilidad.
- **Anillos circulares compactos (`◔`):** sustituyen barras lineales ruidosas de progreso.

### 3.2 Contrato maestro de Barra Flotante Única (`V5-142`)
Sustituye por completo las antiguas barras apiladas de 2 niveles:
- **Geometría:** cápsula única tonal de **`44 px`** de altura, radio **`22 px`**, borde neutro `1 px` (`--border`), sin bordes exteriores de color. El nivel contextual (`Anotar`, `Vista`, `Edición`) reemplaza a `Base` en la misma posición.
- **Densidad y acento:** máximo **8–9 controles primarios** (`⋯` para desbordamiento). **Un solo acento activo por barra** según formato:
  - `PDF` coral (`#C84B31` claro / `#F07B63` oscuro)
  - `EPUB` verde salvia (`#2D7A56` claro / `#56C28E` oscuro)
  - `Markdown` azul cobalto (`#0A84FF` claro / `#64D2FF` oscuro)
  - `Typst` violeta (`#5B3FD1` claro / `#9A7BFF` oscuro)
  - `LaTeX` ámbar (`#9A5B00` claro / `#FFBE4F` oscuro)
- **Divisores internos:** se permiten separadores verticales discretos entre grupos funcionales dentro de la cápsula (navegación · posición centrada · acciones y antes de `🗑` en `PDF · Anotar`), tal como refleja el frame vivo `V5-142`.
- **Controles inequívocos:**
  - `×` cierra exclusivamente el nivel contextual; `←` regresa a la biblioteca.
  - Orden canónico en lectores: `[ ← · 🔍 · ≡ ] | [ ‹ posición centrada › ] | [ modo · ▯ · ⤢ · ⋯ ]`.
  - `Zoom ▾` siempre es desplegable; `[ ↶ ↷ ]` aparece tras `×` (contextual) o tras `[ ← · 🔍 · 📁 ]` (editores); `🗑` va aislado al final tras divisor.
- **Revelación progresiva y estado externo:**
  - EPUB `Auto · 1 · 2 · 3` solo aparece cuando `Columnada` está activa.
  - El estado de solo lectura (`● 0 err`, `⚠ 1 aviso · tikz-cd`, `● 1 error`) se muestra **fuera** de la cápsula de acción, a la derecha.
  - Compilación automática (Typst vivo): `● 42 ms` / `● 140 ms`; manual (LaTeX / Typst manual): `▶ Compilar`; motor ausente: `Sin motor` atenuado.
  - Reglas `#set` / `\geometry` viven en `Estilos (N)`; la selección de motor (`XeLaTeX`) vive en Ajustes (`V5-129`).

---

## 4. Tokens (8 colecciones / 149 variables), tipografía y Motion v2

### 4.1 Arquitectura de tokens (`8` colecciones activas + `2` archivadas)
Las colecciones heredadas `_Archive / Color Light (V1-V4)` y `_Archive / Color Dark (V1-V4)` (`62` vars) están congeladas solo para páginas protegidas V4 y deben retirarse de uso en código.

| Colección | Modos | Variables | Contenido principal |
|---|---|---:|---|
| **`Primitives`** | `Value` | `30` | Paleta base neutra y cromática sin semántica de UI |
| **`Semantic`** | `Light` · `Dark` | `53` | Superficies, tinta, estados, acentos por formato, `surface/paper-warm`, `border/strong`, `accent/text`, `highlight/user`, `highlight/machine` |
| **`Component`** | `Light` · `Dark` | `10` | Overrides acotados por componente (`button`, `sidebar`, `card`, `banner`, `toast`, `consent`) |
| **`Layout`** | `Value` | `24` | `page/paper` (`760`), `page/measure` (`640`), `size/status-bar` (`24 px`), `elevation/0..3`, `z/*` |
| **`Spacing`** | `Default` | `8` | Escala `space/1`–`space/8` |
| **`Motion`** | `Default` · `Reduced` | `9` | Duraciones (`instant=0`, `fast=140`, `base=200`, `slow=240`) y curvas |
| **`Workspace & Reading`** | `Workspace` · `ReadingMode` | `9` | Invariantes de cromo y medida de lectura |
| **`Meta`** | `Value` | `6` | `app/version` (`"1.0.0"`), `app/build`, `app/channel`, `undo/window` (`10000` ms) y etiqueta (`"10 s"`) |

### 4.2 Valores semánticos canónicos (sincronía con `src/styles/tokens.css`)

| Token | Claro | Oscuro | Regla |
|---|---|---|---|
| `--bg-app` / `bg/app` | `#e9ebef` | `#101216` | Lienzo exterior de ventana / L-Cradle |
| `--bg-content` / `bg/content` | `#dfe3e8` | `#0c0e12` | Lienzo del área de documento |
| `--bg-sidebar` / `bg/sidebar` | `rgba(255,255,255,0.80)` | `rgba(21,23,28,0.82)` | Barra lateral y paneles acoplados |
| `--border` / `border/default` | `rgba(20,24,29,0.09)` | `rgba(255,255,255,0.085)` | Separador estructural `1 px` por defecto |
| `--border-strong` / `border/strong` | **`#8A94A6`** | **`#596375`** | Exclusivo sobre fotos o `surface/paper-warm` |
| `--text-primary` / `text/primary` | `#181b20` | `#f3f5f8` | Tipografía principal |
| `--text-secondary` / `text/secondary` | `#555d68` | `#99a1ad` | Metadatos (`5,17:1` AA en claro) |
| `--accent` / `accent/default` | `#0a84ff` | `#64d2ff` | Foco, controles activos |
| `--accent-text` / `accent/text` | **`#005FC7`** | `#64d2ff` | Enlaces y texto de acento (**`≥ 5,9:1` AA** en claro) |
| `--surface-paper-warm` | `#F7F3E9` | **`#1D1B17`** | Superficie cálida EPUB / «La Vela» |
| `--surface-sheet` | `#FCFDFE` | `#1A1D23` | Hoja elevada y pestaña activa unida |
| `--surface-stage` | `#ECEFF3` | `#14171D` | Escenario PDF bajo la página |
| `--surface-editor` | `#F3F6FA` | `#14171D` | Superficie de edición (CodeMirror/Typst/LaTeX) |
| `--surface-soft` | `#F1F4F8` | `#22262F` | Píldoras y superficies tonales secundarias |
| `--surface-track` | `#DDE2E9` | `#2E333F` | Pista de anillos circulares de progreso |
| `--highlight-user` / `--highlight-machine` | Diferenciados | Diferenciados | Separa subrayados del usuario vs. traducción automática |

### 4.3 Tipografía (`22` estilos)
- **UI:** `--font-ui` (`Inter`, `-apple-system`, `SF Pro Text`, sans-serif) con `tabular-nums` en contadores, zoom y tamaños.
- **Lectura (8 estilos nuevos):** `Ioun/Reading/{body, heading-1, heading-2, heading-3, quote, footnote}` (`Lora`, fallback `Georgia`), `Ioun/Code` e `Ioun/Code/inline` (`JetBrains Mono`, fallback `Roboto Mono`). Transcripciones IPA siempre en `Inter Regular`.
- **Overline:** `Overline` (`11/700/8 %`) separado de `Overline small` (`10/600/6 %`).
- **Iconos:** Lucide trazo `16 px` (`14 px` en botones de cierre e indicadores).

### 4.4 Motion System v2
1. **Amortiguado crítico:** cero rebote elástico en paneles, modales o listas (`--ease-calm`). Solo micro-controles nativos admiten `--ease-detent` (`≤ 2 %`).
2. **Cero salto de coordenadas:** abrir inspector, ocultar/mostrar barra lateral o cambiar a `Enfoque` nunca desplaza abruptamente el scroll del documento.
3. **Sub-220 ms en controles:** `90–190 ms` para utilidad; `260 ms` máximo para transiciones de *Ambiente* / «La Vela».
4. **Solo propiedades compuestas por GPU:** `transform`, `opacity`, `clip-path`.
5. **Paridad de movimiento reducido:** bajo `@media (prefers-reduced-motion: reduce)` o el toggle de `Privacidad y Accesibilidad`, los desplazamientos colapsan a transiciones instantáneas de opacidad.

```css
:root {
  --dur-micro: 90ms;        /* hover, presión scale(0.96), estiramiento de switch */
  --dur-control: 140ms;     /* controles segmentados, switches, barras 44 px */
  --dur-surface: 190ms;     /* inspector acoplado, sidebar Cmd+B, FLIP, modales */
  --dur-atmosphere: 260ms;  /* cambio de Ambiente y «La Vela» */

  --ease-calm: cubic-bezier(0.22, 1, 0.36, 1);
  --ease-exit: cubic-bezier(0.4, 0, 1, 1);
  --ease-detent: cubic-bezier(0.2, 0.9, 0.3, 1.02);
}
```

- **Regla de estilo:** sin Tailwind CSS en runtime (variables semánticas centralizadas), **CodeMirror 6** en lugar de Monaco, y **WCAG AA `≥ 4,5:1`** obligatorio en todos los *Ambientes* y temas personalizados (validación OKLCH en vivo).

---

## 5. Personalidad, precedencia flexible y Configuración inicial simulada (`V5-31`)

### 5.1 Precedencia determinista de configuración (general o por espacio)
Los ajustes de apariencia, *Ambiente*, material, densidad, «La Vela», módulos activos y opciones de formato pueden organizarse tanto a nivel **general** como **por espacio**:

```mermaid
flowchart LR
  Global["1. Global (app)"] --> FmtGlobal["2. Formato (general)"]
  FmtGlobal --> Space["3. Espacio (override)"]
  Space --> FmtSpace["4. Formato (en espacio)"]
  FmtSpace --> Doc["5. Documento (excepcion)"]
  Doc --> Reset["Reset 1-clic a heredado"]
```

- **4 *Ambientes* base:** *Estudio sereno* (claro, `5,2:1`), *Papel de archivo* (claro cálido `#F7F3E9`, `6,1:1`), *Tinta nocturna* (oscuro `#101216`, `8,4:1`) y *Enfoque opaco* (sin `backdrop-filter`, `7,3:1`).
- **Material y densidad:** `Esmerilado` vs `Opaco sólido`; `Compacta | Equilibrada | Amplia`.
- **«La Vela» por horario (sin ubicación):** calienta la superficie de papel (`#F7F3E9` / `#1D1B17`) independientemente del cromo.

### 5.2 Pantalla de configuración inicial con simulador en vivo (`V5-31`)
Para todo componente **no bloqueante** o **añadido opcional** dentro de la planeación inicial, Ioun ofrece una pantalla de configuración inicial interactiva que **simula en tiempo real** cómo se verá y comportará la aplicación antes de confirmar:

- **Vistas simuladas:** alternar instantáneamente entre árbol/lista, galería/estantería y vista dividida.
- **Formas y apariencia:** probar *Ambientes*, material (esmerilado/opaco), densidad, barra flotante `44 px` y «La Vela».
- **Modos y módulos no bloqueantes:** simular múltiples espacios (configuración general vs. por espacio), modo **`Enfoque (⇧⌘F)`**, y activar/desactivar las suites opt-in:
  - **Ioun Core *(siempre activo)*:** biblioteca unificada, PDF/EPUB/Markdown, `⌘K`, papelera, conflictos seguros, impresión `canPrint`, *Ambientes* y «La Vela».
  - **Vida lectora *(opt-in no bloqueante)*:** Estantería, estados de lectura, azar (`⇧⌘R`), Ex-Libris, Diario/horarios, metadatos opt-in y conectores OPDS/StoryGraph.
  - **Taller académico *(opt-in)*:** Proyectos, compiladores Typst/LaTeX, `Estilos (N)` y gestor de paquetes.
  - **Inteligencia y Red local *(opt-in)*:** OCR, Liquify AST, traducción contextual/completa con `ConsentGate` y vinculación LAN.
- **Seguridad:** la simulación es 100 % en memoria; **no escribe ni altera `ioun.db`** hasta que el usuario confirma. Re-accesible en cualquier momento desde `Ajustes → Aplicación y módulos` y `Ayuda → Guía de inicio rápido`.

---

## 6. Menús nativos macOS y tabla maestra de atajos (`0` conflictos)

Alineada con los 8 menús nativos de `V5-140` / `V5-141` (`Ioun`, `Archivo`, `Edición`, `Ver`, `Anotar`, `Documento`, `Ventana`, `Ayuda`):

| Acción | Atajo | Alcance | Notas |
|---|---|---|---|
| **Ajustes** | `⌘,` | Global | Reservado exclusivamente a Ajustes (HIG macOS) |
| **Ocultar Ioun / Ocultar otros** | `⌘H` / `⌥⌘H` | Global | Reservado al SO |
| **Búsqueda global y comandos** | `⌘K` | Global | Incluye cambio rápido de espacio y «Reanudar sesión» |
| **Buscar en documento** | `⌘F` | Documento | Búsqueda local en el visor/editor activo |
| **Alternar barra lateral** | `⌘B` | Global | Mantiene anclaje de scroll |
| **Inspector / Propiedades** | `⌘I` | Global | Abre/cierra el panel derecho acoplado |
| **Modo `Enfoque`** | **`⇧⌘F`** | Global | Nombre oficial unificado (`D6`) |
| **Vista dividida** | `⌘\` | Global | Disponible incluso desde `Enfoque` |
| **Cambiar de pestaña abierta** | **`⌘1–9`** | Ventana | Preserva el comportamiento actual en `shortcuts.ts` |
| **Cambiar de espacio** | **`⌃⌘1–9`** | Global | Evita colisión con `⌃1–9` (Mission Control macOS); también vía `Biblioteca` y `⌘K` |
| **Una / dos páginas PDF** | `⌥⌘1` / `⌥⌘2` | PDF | Menú `Ver` |
| **Zoom + / − / 100 %** | `⌘+` / `⌘−` / `⌘0` | Documento | `Zoom ▾` desplegable en barra `44 px` |
| **Ir a página o capítulo** | `⌘L` | Documento | Salto directo |
| **Subrayar selección** | `⇧⌘H` | Anotar | Evita colisión con `⌘H` Ocultar |
| **Nota al margen** | `⇧⌘N` | Anotar | — |
| **Copiar cita con origen** | **`⌥⌘C`** | Edición | Reservado solo a esta acción |
| **Cita enlazada** | **`⇧⌘L`** | Anotar | Resuelve el duplicado `⌥⌘C` de `V5-141` |
| **Herramienta Texto / Trazos** | `T` / `P` | PDF · Anotar | Solo fuera de campos de texto |
| **Traducir selección / pág.** | `⌥⌘T` | Anotar | Respeta `ConsentGate` (`ADR-006`) |
| **Compilar vista previa / Recargar** | `⌘R` | Taller / Global | — |
| **¿Qué leer ahora? (Azar)** | **`⇧⌘R`** | Vida lectora | Sigue Figma `V5-141`; *Reanudar sesión* en `Archivo` y `⌘K` |
| **Guardar / Guardar como copia** | `⌘S` / `⇧⌘S` | Editor | `⌘S` bloqueado suavemente en conflicto (`ADR-005`) |
| **Exportar / Imprimir** | `⇧⌘E` / `⌘P` | Global | `⌘P` respeta `canPrint` |
| **Deshacer / Rehacer** | `⌘Z` / `⇧⌘Z` | Global | Ventana de respaldo `10 s` (`UNDO_WINDOW_MS = 10000`) |
| **Comentar línea** | `⌘/` | Editor | Markdown / Typst / LaTeX |
| **Nueva ventana / pestaña / cerrar** | `⌘N` / `⌘T` / `⌘W` | Ventana | `⇧⌘T` restaura última pestaña cerrada |

*(Nota de seguimiento Figma: en `V5-141` queda pendiente renombrar `Modo Lectura serena` → `Modo Enfoque`, desduplicar `⌥⌘C` moviendo `Cita enlazada` a `⇧⌘L`, añadir `⌃⌘1–9` y enlazar `Ayuda → Notas de la versión` a `Meta / app/version`.)*

---

## 7. Flujos especializados y módulos opt-in no bloqueantes

### 7.1 Máquina de estados de conflicto (`ADR-005`)
```mermaid
stateDiagram-v2
  [*] --> Clean
  Clean --> Dirty: Edición local
  Dirty --> Saving: Autoguardado / Cmd+S
  Saving --> Clean: Read-back verificado
  Dirty --> Conflict: Cambio externo en disco
  Saving --> Conflict: Mismatch en read-back
  Conflict --> Conflict: "Cmd+S bloqueado (muestra banner)"
  Conflict --> Clean: "Resolver -> respaldo en app_data/conflicts/"
  Dirty --> Missing: Borrado externo
```
En `Conflict`, `⌘S` nunca sobrescribe: aplica un *detent* horizontal `±3 px` y re-enfoca el banner con 3 salidas (`Conservar local`, `Usar disco`, `Guardar como copia`), copia en `app_data/conflicts/` y deshacer de **`10 s`**.

### 7.2 Impresión contractual (`ADR-004`, `V5-144`)
- **PDFium vector/raster acotado:** prioriza paso vectorial nativo; rasteriza solo cuando hace falta componer anotaciones complejas (`300 DPI` por defecto, tope `600 DPI` hasta A4/Letter y `300 DPI` en `≥ A3` para no superar `128 MB`/página).
- **Excepción deliberada Markdown:** `window.print()` con hoja `@media print`.
- **Honestidad `canPrint`:** EPUB muestra estado deshabilitado explicativo. `PrintOutcome` distingue completado, cancelación silenciosa y `PrinterUnavailable`.

### 7.3 Formatos, inteligencia local y Vida lectora (opt-in no bloqueante)
- **EPUB (`ADR-009`):** 4 vistas (`Enfoque`, `Paginada`, `Continua`, `Columnada Auto/1/2/3`), creador de temas con fuentes instaladas, marcador persistente ante reflujo y cuerpos (*Novela / Ensayo / Técnico / Poesía*).
- **Markdown:** CodeMirror 6 + KaTeX (`ADR-007`), `Fuente / Resultado / Dividida`, vista previa editable, `Hojas`, columnas, temas y `md_custom_functions`.
- **Typst y LaTeX (`El Taller`):** compilación local con allowlist, cancelación, conservación del último PDF válido, consola tonal (`Problemas / Compilación / Registro`), inspector vivo **`Estilos (N)`** y gestor de motores/paquetes (`V5-129`).
- **Inteligencia documental (`ADR-006`, `ADR-014`):** `Liquify AST` (PDF → EPUB 3 local), OCR seleccionable (`ocrs`), traducción contextual y completa reanudable (`translation_jobs`, `translation_units`) protegida por **`ConsentGate` + `egress_log`**.
- **Vida lectora *(opt-in no bloqueante)*:** Estantería virtualizada (escala objetivo `5.240` libros), estados de lectura, selector al azar (`⇧⌘R`), ritual *Ex-Libris* (`~360 ms --ease-calm`), horarios y diario local (`reading_sessions`, `reading_schedules`), metadatos opt-in (`Open Library`, `Google Books`, `CrossRef/DOI`) y conectores (`StoryGraph`, `Goodreads`, `Hardcover`, `OPDS`).
- **Red local opcional (`ADR-010`):** emparejamiento mDNS + mTLS con revocación, `sync_outbox` idempotente y `lan_devices`.

---

## 8. Contrato de base de datos SQLite (`sqlx::migrate!`, Opción D)

### 8.1 Estrategia de versionado y seguridad
- **`sqlx::migrate!("./migrations")` (`0014+`) es la única fuente de verdad** del esquema (sin doble contador `PRAGMA user_version`).
- Parámetros de conexión activos: `journal_mode = WAL`, `foreign_keys = ON`, `synchronous = NORMAL`, `busy_timeout = 5000`.
- **Copia automática pre-migración:** antes de aplicar cualquier migración pendiente, crear un respaldo local de `ioun.db` (conservando las últimas copias).
- **Guarda `DbSchemaTooNew`:** si la base abierta contiene migraciones superiores a las del binario, abortar con mensaje accionable sin tocar los datos.
- **`export_version` independiente:** los backups ZIP y exportaciones versionan su propio formato al margen del número de migración interna.
- **Regla `D4`:** el DDL inferior documenta el esquema completo objetivo, pero **ninguna tabla se añade a `migrations/` hasta que exista su primer consumidor real**:
  - **Fase 1 (`v0.2.0`):** `0014_path_normalized.sql` + base `spaces` / `space_documents`.
  - **Fase 2 (`v0.3.0`):** FTS5 + `conflicts` + `md_custom_functions`.
  - **Fase 3 (`v0.4.0`):** `annotations` (absorbiendo y migrando `bookmarks` y `comments` sin pérdida) + `custom_themes`.
  - **Fase 5 (`v0.6.0`):** `sessions`.
  - **Fase 7 (`v1.0.0`):** `egress_log`.
  - **Fase 8 / Opt-in (`v1.1+`):** `projects`, `book_metadata_cache`, `reading_sessions`, `reading_schedules`, `translation_jobs`, `translation_units`, `sync_outbox`, `lan_devices`.

### 8.2 DDL objetivo completo

```sql
-- 1. Múltiples espacios configurables sobre inventario único `documents` (ADR-003)
CREATE TABLE IF NOT EXISTS spaces (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  icon TEXT,
  color TEXT,
  position INTEGER NOT NULL,
  settings_json TEXT NOT NULL DEFAULT '{}', -- overrides de espacio (opcionales)
  modules_json TEXT NOT NULL DEFAULT '{}',  -- módulos opt-in activos en este espacio
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS space_documents (
  space_id TEXT NOT NULL REFERENCES spaces(id) ON DELETE CASCADE,
  document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  PRIMARY KEY (space_id, document_id)
);
CREATE INDEX IF NOT EXISTS idx_space_docs_pos ON space_documents(space_id, position);

-- 2. Anotaciones unificadas: absorbe y migra `bookmarks` y `comments` sin pérdida (ADR-008)
CREATE TABLE IF NOT EXISTS annotations (
  id TEXT PRIMARY KEY,
  document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
  anchor_json TEXT NOT NULL,        -- EPUB CFI | PDF {page, rects[]} | MD {offset, length, heading_path}
  anchor_kind TEXT NOT NULL,        -- cfi | pdf_rect | text_offset | bookmark
  kind TEXT NOT NULL DEFAULT 'highlight', -- bookmark | highlight | note | machine_translation_pin
  color_token TEXT NOT NULL DEFAULT 'highlight/user',
  quote_text TEXT,
  note_markdown TEXT,
  tags_json TEXT NOT NULL DEFAULT '[]',
  needs_reanchor INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  deleted_at INTEGER
);
CREATE INDEX IF NOT EXISTS idx_annotations_doc_active
  ON annotations(document_id, updated_at DESC) WHERE deleted_at IS NULL;

-- 3. Sesiones persistentes por espacio
CREATE TABLE IF NOT EXISTS sessions (
  id TEXT PRIMARY KEY,
  space_id TEXT REFERENCES spaces(id) ON DELETE SET NULL,
  state_json TEXT NOT NULL,         -- pestañas, activo, layout, paneles, vista dividida
  updated_at INTEGER NOT NULL
);

-- 4. Temas personalizados (App / EPUB / Markdown) y fuentes instaladas
CREATE TABLE IF NOT EXISTS custom_themes (
  id TEXT PRIMARY KEY,
  scope TEXT NOT NULL CHECK (scope IN ('app', 'epub', 'markdown')),
  name TEXT NOT NULL,
  tokens_json TEXT NOT NULL,
  font_family TEXT,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

-- 5. Funciones / macros propias de Markdown
CREATE TABLE IF NOT EXISTS md_custom_functions (
  id TEXT PRIMARY KEY,
  trigger TEXT NOT NULL UNIQUE,
  replacement TEXT NOT NULL,
  enabled INTEGER NOT NULL DEFAULT 1,
  created_at INTEGER NOT NULL
);

-- 6. Registro auditable de salidas autorizadas por ConsentGate (ADR-006)
CREATE TABLE IF NOT EXISTS egress_log (
  id TEXT PRIMARY KEY,
  document_id TEXT,
  scope TEXT NOT NULL,              -- metadata | translation | connector
  provider TEXT NOT NULL,
  bytes_sent INTEGER NOT NULL DEFAULT 0,
  duration_ms INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL       -- nunca almacena texto ni contenido privado
);
CREATE INDEX IF NOT EXISTS idx_egress_created ON egress_log(created_at DESC);

-- 7. Conflictos no destructivos y respaldos (ADR-005)
CREATE TABLE IF NOT EXISTS conflicts (
  id TEXT PRIMARY KEY,
  document_id TEXT NOT NULL,
  local_hash TEXT NOT NULL,
  external_hash TEXT NOT NULL,
  backup_path TEXT NOT NULL,        -- app_data/conflicts/<doc_id>_<ts>.*
  resolution TEXT NOT NULL DEFAULT 'unresolved', -- unresolved | keep_local | accept_external | save_copy
  detected_at INTEGER NOT NULL,
  resolved_at INTEGER
);
CREATE INDEX IF NOT EXISTS idx_conflicts_doc ON conflicts(document_id, resolution);

-- 8. Búsqueda global de texto completo (FTS5)
CREATE VIRTUAL TABLE IF NOT EXISTS documents_fts USING fts5(
  document_id UNINDEXED,
  title,
  path,
  tags,
  tokenize = 'unicode61'
);

-- 9. Módulos opt-in: Vida lectora (no bloqueante)
CREATE TABLE IF NOT EXISTS book_metadata_cache (
  document_id TEXT PRIMARY KEY,
  reading_status TEXT NOT NULL DEFAULT 'unread', -- unread | want_to_read | reading | completed | reference
  started_at INTEGER,
  finished_at INTEGER,
  isbn TEXT,
  doi TEXT,
  authors_json TEXT NOT NULL DEFAULT '[]',
  publisher TEXT,
  published_year INTEGER,
  synopsis TEXT,
  cover_motif_seed TEXT NOT NULL,
  cover_cache_path TEXT,
  metadata_source TEXT NOT NULL DEFAULT 'local',
  fetched_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_meta_status ON book_metadata_cache(reading_status, finished_at DESC);

CREATE TABLE IF NOT EXISTS reading_sessions (
  session_id TEXT PRIMARY KEY,
  document_id TEXT NOT NULL,
  space_id TEXT REFERENCES spaces(id) ON DELETE SET NULL,
  started_at INTEGER NOT NULL,
  ended_at INTEGER NOT NULL,
  active_seconds INTEGER NOT NULL CHECK (active_seconds >= 0),
  pages_delta INTEGER NOT NULL DEFAULT 0,
  progress_pct REAL NOT NULL DEFAULT 0.0
);
CREATE INDEX IF NOT EXISTS idx_sessions_doc_time ON reading_sessions(document_id, started_at DESC);

CREATE TABLE IF NOT EXISTS reading_schedules (
  slot_id TEXT PRIMARY KEY,
  document_id TEXT,
  space_id TEXT REFERENCES spaces(id) ON DELETE SET NULL,
  goal_type TEXT NOT NULL DEFAULT 'duration',
  target_value INTEGER NOT NULL,
  cadence TEXT NOT NULL DEFAULT 'weekly',
  active_days_mask INTEGER NOT NULL, -- bitmask Lun=1 .. Dom=64
  start_min INTEGER NOT NULL,
  duration_min INTEGER NOT NULL,
  label TEXT NOT NULL,
  ambiente_preset TEXT,
  notify_enabled INTEGER NOT NULL DEFAULT 0,
  updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_schedules_mask ON reading_schedules(active_days_mask);

-- 10. Traducción reanudable (ADR-006)
CREATE TABLE IF NOT EXISTS translation_jobs (
  job_id TEXT PRIMARY KEY,
  document_id TEXT NOT NULL,
  scope TEXT NOT NULL CHECK (scope IN ('selection', 'page', 'document')),
  mode TEXT NOT NULL CHECK (mode IN ('layout_preserving', 'reflowable')),
  source_lang TEXT,
  target_lang TEXT NOT NULL,
  provider TEXT NOT NULL,
  model TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'queued',
  total_units INTEGER NOT NULL DEFAULT 0,
  done_units INTEGER NOT NULL DEFAULT 0,
  output_path TEXT,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_trans_jobs_doc ON translation_jobs(document_id, status);

CREATE TABLE IF NOT EXISTS translation_units (
  job_id TEXT NOT NULL,
  unit_index INTEGER NOT NULL,
  unit_kind TEXT NOT NULL CHECK (unit_kind IN ('layout', 'semantic')),
  source_lang TEXT NOT NULL,
  target_lang TEXT NOT NULL,
  source_nfc TEXT NOT NULL,
  source_hash TEXT NOT NULL,
  provider TEXT NOT NULL,
  model TEXT NOT NULL,
  prompt_version TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'pending',
  translated TEXT,
  PRIMARY KEY (job_id, unit_index),
  FOREIGN KEY (job_id) REFERENCES translation_jobs(job_id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_trans_units_hash ON translation_units(source_hash, target_lang, prompt_version);

-- 11. Sincronización LAN opcional (ADR-010)
CREATE TABLE IF NOT EXISTS lan_devices (
  device_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  fingerprint TEXT NOT NULL UNIQUE,
  trusted INTEGER NOT NULL DEFAULT 0,
  last_seen_at INTEGER,
  revoked_at INTEGER
);

CREATE TABLE IF NOT EXISTS sync_outbox (
  id TEXT PRIMARY KEY,
  idempotency_key TEXT NOT NULL UNIQUE,
  entity_type TEXT NOT NULL,
  entity_id TEXT NOT NULL,
  op TEXT NOT NULL CHECK (op IN ('upsert', 'delete')),
  payload_json TEXT NOT NULL,
  device_id TEXT NOT NULL,
  retry_count INTEGER NOT NULL DEFAULT 0,
  status TEXT NOT NULL DEFAULT 'pending',
  created_at INTEGER NOT NULL,
  last_attempt_at INTEGER
);
CREATE INDEX IF NOT EXISTS idx_outbox_status ON sync_outbox(status, created_at ASC);
```

---

## 9. Registro unificado de decisiones (`ADR-001` – `ADR-016`)

Alineado con `Board 07` de Figma (los archivos individuales en `docs/adr/` se crearán en Fase 0):

| ADR | Decisión | Estado | Notas / Trigger de revisión |
|---|---|---|---|
| **ADR-001** | SQLite local-first (`WAL + FTS5`) + **`sqlx::migrate!` (`0014+`)** + copia automática pre-migración + guarda `DbSchemaTooNew` + `export_version` independiente | **Aceptado** | Sustituye el antiguo texto `PRAGMA user_version = 5` |
| **ADR-002** | Contrato `FormatModule` agnóstico en TypeScript/Rust (5 formatos: `pdf`, `epub`, `markdown`, `typst`, `latex`) | **Aceptado** | Cada formato declara capacidades explícitas (`canPrint`, `canCompile`, etc.) |
| **ADR-003** | **Workspace unificado con múltiples espacios configurables (`spaces`) + Modo `Enfoque` (`⇧⌘F`)** | **Aceptado** | Sustituye el antiguo doble espacio rígido; configuración general o por espacio |
| **ADR-004** | Impresión nativa vía PDFium (vector/raster acotado) | **Aceptado** | Excepción deliberada: Markdown usa `@media print` |
| **ADR-005** | Flujo de conflictos no destructivo (diff + respaldo + deshacer `10 s` + *Guardar como copia*) | **Aceptado** | Aplica a MD, Typst/LaTeX, sidecars y metadatos |
| **ADR-006** | Traducción y pronunciación local-first con `ConsentGate` y `egress_log` (solo metadatos) | **Aceptado** | Nunca envía texto sin acción y consentimiento explícitos |
| **ADR-007** | **CodeMirror 6** como editor de código fuente (rechaza Monaco) | **Aceptado** | Menor huella y gramáticas ligeras para MD/Typst/LaTeX |
| **ADR-008** | Modelo unificado `annotations` (CFI / rect PDF / offset MD / marcador) | **Aceptado** | **Absorbe y migra `bookmarks` y `comments` sin pérdida**; soporta `Requiere reanclar` |
| **ADR-009** | Selección de motor EPUB (motor propio OPF vs. foliate/empaquetado) | **Spike Fase 2** | Antes conocido como `ADR-2` (`D3`); decidir por offline, CFI, peso y licencia |
| **ADR-010** | Sincronización LAN por `sync_outbox` idempotente + LWW y respaldo | **Propuesto** | Evaluar CRDT solo si llega coedición concurrente |
| **ADR-011** | Watcher mediante `notify` con debounce `250 ms` y filtro de temporales | **Aceptado** | Ignora `.swp`, `~`, `.tmp` |
| **ADR-012** | Hilo dedicado PDFium con límite de DPI/memoria | **Aceptado** | Evita bloqueos y OOM a 600 DPI |
| **ADR-013** | Pronunciación TTS nativa del SO + `kokoro-micro` offline opcional | **Propuesto** | Revisar en hito de Traducción |
| **ADR-014** | Motor OCR local (`ocrs` / macOS Vision) | **Propuesto** | Revisar en Inteligencia documental |
| **ADR-015** | Conservar `documents + kind + view_state` (sin tabla genérica `files`) | **Aceptado** | Antes `ADR-1` (`D2`); reevaluar tras completar al menos 2 formatos |
| **ADR-016** | Política explícita de guardado de anotaciones PDF (incrustar / copia / solo Ioun) | **Aceptado** | Antes `ADR-3`; nunca escritura destructiva sin confirmación y respaldo |

---

## 10. Matrices de verificación (`T1–T18` y `P1–P10`)

### Conflictos, integridad y sincronización (`T1–T18`)
| ID | Escenario | Resultado esperado |
|---|---|---|
| **T1** | Guardado externo rápido estando inactivo | Recarga con debounce (`250 ms`), sin falso banner |
| **T2** | Edición local sucia + cambio externo | Fila en `conflicts`, `⌘S` bloqueado, banner 3 opciones |
| **T3** | Reemplazo atómico externo (`tmp` → `rename`) | Evento único verificado contra `external_hash` |
| **T4** | Elegir `Conservar mi versión` | Read-back verificado; copia externa en `app_data/conflicts/` |
| **T5** | Elegir `Usar versión del disco` | Toast deshacer `10 s`; borrador recuperable desde backup |
| **T6** | Elegir `Guardar como copia` | Crea archivo `_copia_<timestamp>` sin pérdida |
| **T7** | Borrado externo de archivo abierto | Estado de recuperación no destructivo (`V5-135`) |
| **T8** | Guardados consecutivos `< 100 ms` | Agrupados; hash final coincide con último buffer |
| **T9** | Subcarpeta symlink observada | Ruta canónica resuelta; guarda anti-ciclo |
| **T10** | Sin permisos (`EACCES`) | Error explícito (`V5-33`), conserva edición en memoria |
| **T11** | Diff línea a línea | Resaltado fiel antes de resolver |
| **T12** | Cambio en EPUB/PDF con anotaciones | Anclajes invalidados pasan a `Requiere reanclar` |
| **T13** | Cierre antes de resolver conflicto | Indicador persistente tras reiniciar |
| **T14** | Edición de párrafo con traducción previa | Solo unidades afectadas pasan a `stale` |
| **T15** | Emparejamiento LAN con código erróneo | Rechazo inmediato; cero envíos de `sync_outbox` |
| **T16** | Cola offline + reconexión | Envío idempotente único por `idempotency_key` |
| **T17** | Búsqueda FTS5 con `5.240` volúmenes | `< 50 ms` y virtualización fluida |
| **T18** | Fallo a mitad de transacción de metadatos | Rollback limpio; binario original intacto |

### Impresión y salida (`P1–P10`)
| ID | Escenario | Resultado esperado |
|---|---|---|
| **P1** | PDF página única vía PDFium | Salida nítida respetando proporción |
| **P2** | Rango multipágina mixto (`12–18, 24`) | Orientación por página preservada |
| **P3** | Cancelación en diálogo nativo | `PrintOutcome::Cancelled` sin falsa alerta |
| **P4** | Impresión Markdown (`ADR-004`) | `window.print()` con `@media print` |
| **P5** | Typst / LaTeX compilado | Imprime última salida válida; avisa si hay errores en fuente |
| **P6** | Tope de DPI raster | Baja de `600` a `300 DPI` en `≥ A3` |
| **P7** | Incluir anotaciones de usuario | Compone `highlight/user` limpiamente |
| **P8** | Incluir traducción automática | Renderiza `highlight/machine` + pie de atribución |
| **P9** | Impresora offline / no disponible | Estado accionable sin colgar UI |
| **P10** | Cancelar rasterizado de PDF largo | Cancela en `< 100 ms` y libera buffers |

---

## 11. Gobernanza de diseño y checklist QA (10 puntos)

- **Canvas activo:** `Ioun · V5 · Espacios y Vida Lectora` (`474:35216`) + `Ioun · Contratos · Sistema y Estados` (`510:7556`). No editar páginas protegidas (`87:1895`, `23:6`, `56:69`).
- **Gate QA previo a aprobación:**
  1. Un único elemento activo por columna de navegación de Ajustes.
  2. Inspectores acoplados ajustan el espacio útil, centran la barra `44 px` y no recortan toasts.
  3. Valores por defecto sincronizados con `settingsDefaults.ts` (`5` pestañas, `30` páginas, `UNDO_WINDOW_MS = 10000`).
  4. Cero textos o insignias recortadas en inspectores de `324–480 px`.
  5. Envolturas transparentes sin rellenos blancos residuales en oscuro.
  6. Selecciones de texto legibles sobre papel blanco (`mix-blend-mode: multiply`).
  7. Separadores de planos con `1 px --border` sin sombra; elevados con sombra detrás del nodo (`D8`).
  8. Contraste WCAG AA `≥ 4,5:1` en todos los pares (incluidos `#555d68` y `#005FC7` en claro).
  9. Paridad claro/oscuro en **60 secciones / 147 pantallas / 294 frames** y estados vacío/carga/error.
  10. Cambios de código preservan `prefers-reduced-motion` y pasan `npm run validate` + `cargo test` + `cargo clippy`.

---

## Apéndice A — Historial evolutivo archivado (`V1.2 → V2.1`)

> [!NOTE]
> **Registro histórico de solo lectura.** Las secciones siguientes documentan las iteraciones intermedias realizadas en Figma (`V1.2.0` a `V2.1.0`) y **no son normativas**. Pueden contener términos, atajos o conteos ya superados (como *Espacio Lector/Estudio*, *Lectura serena*, `137 pantallas / 274 frames`, `PRAGMA user_version = 5`, `strokes = []` o `zero pipe dividers`). Para implementación y diseño actual, **usa exclusivamente §0–§11**.

### 12 · V1.2.0 Migration & System Depth Record

Completed in Figma across **`Ioun · V5 · Espacios y Vida Lectora`** (`474:35216`) and **`Ioun · Contratos · Sistema y Estados`** (`510:7556`) to close the mid-migration regressions (`R1–R17`) and system-depth goals (`S1–S10`).

#### 12.1 Active 8-Collection Token Architecture (`0` Legacy V5/Contratos Bindings)

| Collection | Modes | Count | Role & Fixes Applied |
|---|---|---|---|
| **`Primitives`** (`520:7556`) | `Value` | `30` | Raw palette (`white`, `gray/50..950`, `blue/500..700`, `cyan/400`, `paper/cream`, `paper/nocturne`, `ink/*`). |
| **`Semantic`** (`506:6658`) | `Light` · `Dark` | `42` | Single semantic source for V5 & Contratos (`15,490+` V5 bindings + `359` Contratos bindings rebound). Retired `highlight/paper-warm` (`#221F1A` drift) → **`surface/paper-warm`** (`#F7F3E9` / `#1D1B17`); retired `highlight/translation` → **`highlight/machine`**; added **`text/over-highlight`**, **`accent/fill-primary`** (`#005FC7` Light for WCAG AA ≥ `5.9:1` with `#FFFFFF`), and darkened **`border/strong`** (`#8A94A6` Light). |
| **`Component`** (`520:7618`) | `Light` · `Dark` | `10` | Component-specific aliases (`button/bg/*`, `sidebar/bg`, `statusbar/bg`, `card/bg`, `banner/conflict/*`, `toast/bg`, `consent/bg`). |
| **`Layout`** (`1:55`) | `Value` | `24` | Adds `elevation/0..3` and `z/base(0)` → `z/toast(60)` (`Toast > Modal > Popover > Banner > Sticky > Content > Base`). |
| **`Spacing`** (`506:6670`) | `Default` | `8` | `space/1`–`space/8` + `size/status-bar` = `24`. |
| **`Motion`** (`506:6679`) | `Default` · `Reduced` | `9` | Adds **`Reduced`** mode (all durations = `0`, `linear`), `duration/instant = 0`, `ease/enter`, `ease/exit`, `ease/sharp`. Documents `ease/calm` (panels/spaces) vs `ease/reveal` (editorial entrance). |
| **`Space & Reading`** (`520:7644`) | `Lectura` · `Estudio` | `10` | Space invariants as tokens (`space/current`, `space/chrome/tabs`, `space/chrome/sidebar`, `space/chrome/space-switcher`) + Reading tokens (`reading/body-size` `18`, `line-height` `1.65`, `measure` `640`, `theme`, `paper`, `ink`). |
| **`Meta`** (`452:32536`) | `Value` | `6` | Bumped `app/version` → **`"1.0.0"`**, added `app/build` (`2611`), `app/channel` (`"stable"`), numeric **`undo/window`** (`10000` ms), and **`undo/window-label`** (`"10 s"`). |

> [!NOTE]
> **Frozen Legacy Archive Collections:** `Color Light` (`1:3`) and `Color Dark` (`1:29`) were preserved without deletion strictly because protected read-only pages (`87:1895`, `23:6`, `56:69`) still reference them. Both are renamed `_Archive / Color Light (V1-V4)` and `_Archive / Color Dark (V1-V4)` with `hiddenFromPublishing = true` on all `62` variables. **V5 (`474:35216`) and Contratos (`510:7556`) have `0` remaining bindings to them.**

#### 12.2 Reading & Code Text Styles (`22` Total)
Added 8 dedicated styles using **`Lora`** (fallback `Georgia`) and **`JetBrains Mono`** (fallback `Roboto Mono` / `Courier New`):
- `Ioun/Reading/body` (`18 px`, `165%`, Regular)
- `Ioun/Reading/heading-1` (`28 px`, `120%`, Bold)
- `Ioun/Reading/heading-2` (`22 px`, `130%`, Bold)
- `Ioun/Reading/heading-3` (`18 px`, `140%`, SemiBold)
- `Ioun/Reading/quote` (`17 px`, `160%`, Italic)
- `Ioun/Reading/footnote` (`14 px`, `150%`, Regular)
- `Ioun/Code` (`13 px`, `150%`, Regular)
- `Ioun/Code/inline` (`13 px`, `140%`, Regular)

#### 12.3 Full V5 Sweeps & Targeted Surface Fixes
- **24 px Status Bar (`R4`):** `64` status bar frames normalized to `Barra de estado` (`y=816`, `h=24` bound to `size/status-bar`). **`0` remaining `Estado fuera del árbol`**.
- **Global Sidebar Footer (`R5`):** `52` stale footer labels updated to `Global: Citas · Papelera · Ajustes ⌘,`.
- **Space Switcher Shortcut (`R6`):** All `4` `V5/SpaceSwitcher` masters + screen badges swept to **`⌘1 / ⌘2`** (`⇧⌘M` retained only in `V5-29` reference modal and menus).
- **`V5-03` Global `⌘K` (`R7`):** Scope chips updated to `Todo | Libros | Anotaciones | Documentos | Acciones`, promoting `La vida de las plantas.epub` with `[Estudio]` badges on study docs.
- **`V5-10` & `V5-11` → `GlobalSurface` (`R8`):** Removed `Pestañas`, expanded `Espacio de documento` to `y=10, h=814`, rebuilt Global sidebar, and added Tag Cloud bar (`#lecturas-2026 · 18`, `#derivadas · 14`, `#filosofía · 9`, `#examen · 6`, `+ Nueva etiqueta`) on `V5-10`.
- **`Portada` (`R9`):** Updated to `12 SECCIONES × 3 PANTALLAS`, `72 pantallas totales · + 10 tableros Contratos`, `motion/ease/calm`, sections `11–12`, and moved internal SQLite tables out to Contratos.
- **Persistent Conflict Indicator (`R17`) & Inline `ConsentGate` (`R16`):** Added `◆ Conflicto · Guía de estudio.md · Ver diff` pill on `V5-01` (Light/Dark) and inline `ConsentGate · ADR-006` card inside `V5-22` Inspector (Light/Dark).

#### 12.4 Contratos 10-Board Architecture (`510:7556`, `70` Reusable Components)
| Board | Node ID | Content |
|---|---|---|
| **01 · Tokens** | `524:7208` | 3-tier architecture, 8 active collections, `_Archive` notice, Z-index rule, Motion modes, 22 text styles |
| **02 · Componentes y Variantes** | `522:7735` | `70` reusable Figma components: `V5/Button` state grid (`#005FC7`), `IconButton`, `TagChip`, `Kbd`, **`StatusPill`** (renamed from `StatusDot`), `ProviderBadge` (5 providers), `Banner` (5 states), `Toast` (10 s countdown bar), `StatusBar/24px`, `ConsentGate`, `DiffRow` (3 states), `ProgressBar`, `Skeleton`, `Dialog` family (5), `GlobalSurface`, `Sidebar` (3), and core controls |
| **03 · Matriz de Estados** | `524:7286` | `15` surfaces × `6` states + canonical `S9` empty-state copy + `S8` CRUD patterns |
| **04 · Flujos Críticos** | `524:7535` | Visual diagrams & scope for Conflict (`ADR-005`), Print (`ADR-004` + MD exception), Translation (`ADR-006` + `ConsentGate`) |
| **05 · Tabla Maestra de Atajos** | `524:7613` | macOS conflict-checked shortcuts (`⌘1/2`, `⌘,`, `⇧⌘R`, `⌘\`, `⌥⌘S`, `⌥⌘T`) |
| **06 · Contrato de Espacios** | `524:7751` | 3-layer IA (`Capa A/B/C`) + `Lectura / Estudio / Global` table tied to `Space & Reading` tokens |
| **07 · Registro ADR** | `524:7824` | `ADR-001`–`ADR-014` with status badges and revisit triggers |
| **08 · Esquema SQLite** | `524:7914` | Full 8-table WAL/FTS5 contract (`PRAGMA user_version = 5`) with indices |
| **09 · Matriz de Errores** | `524:7952` | `10` `IounError` variants → Spanish user copy → recovery action → privacy-safe log payload |
| **10 · Glosario y Trazabilidad** | `524:8057` | Canonical UI glossary, evidence-mapped `V4 → Ioun 1.0` traceability, `T1–T18` / `P1–P10` |


---

### 13 · V1.3.0 Unified V4 Chrome + Calm Reading Mode Architecture

Following side-by-side visual comparison between **V4 (`87:1895`)** and **V5 (`474:35216`)**, the dual-space chrome swap was replaced by **Option 1: Unified V4 Chrome + Calm Reading Mode (`⌘R`)**.

#### 13.1 Architectural Rule (Replaces §11.1 Dual-Space Swap)
- **Single Unified Library (`Workspace` mode):** *«Lee, escribe y compila sin cambiar de espacio.»* Every workspace screen (`V5-01`..`V5-03`, `V5-07`..`V5-29`, `V5-32`..`V5-36`) shares pixel-identical V4 chrome cloned from the rebuilt `V5-01` benchmark:
  - **`Identidad y ruta` (`10, 10`, `302×54`):** App emblem, screen title/breadcrumb, and `⌘B` sidebar toggle.
  - **`Pestañas` (`326, 10`, `1104×54`):** Persistent open tabs plus right-end `Estantería | Archivos` segmented toggle.
  - **`Biblioteca lateral` (`10, 76`, `302×814`):** `EXPLORAR` (`Estantería`, `Archivos y proyectos`, `Etiquetas (#)`, `Archivo de citas`, `Diario y ritmo`), `EN CURSO` (with inline `◆ Conflicto en disco` on `Guía de estudio.md`), `PROYECTOS Y CARPETAS`, and quiet `48 libros · 24 docs · En este Mac` footer with settings icon.
  - **Zero Status-Bar Overlap:** All workspace main cards (`Espacio de documento`, split panels, inspectors) end strictly at **`y = 808`**, leaving `6 px` of clean clearance above **`Barra de estado` (`y = 814`, `h = 24`)**.
- **Calm Reading Mode (`ReadingMode`, `⌘R`):** Used by `V5-04`, `V5-05`, and `V5-06`:
  - Full-width warm paper (`#F7F3E9` Light / `#1D1B17` Dark, `1420×798`, ending at **`y = 808`**) with **zero floating top pills**.
  - Centered **`640 px` `Lora`** reading measure (`18 px / 165%`), quiet left margin TOC, inline highlight, and whisper-quiet margin note.
  - Single unified bottom reading dock (`Barra · EPUB · Lectura`, `820×49`, `y = 840`) housing `← Estantería`, `Search`, `TOC`, chapter pager, `− Aa 18 +`, `Vista`, `Marcador`, `Anotar`, `Vista dividida`, and `Salir ⌘R`.
- **Dedicated `V5-10 · Etiquetas (#)`:** Purpose-built Tag Manager inside the unified V4 chrome (color-coded tag cloud with counts, `Renombrar · Color · Fusionar`, two-column filtered documents + `Lora Italic` quotes, co-occurrence card, and summary strip).
- **Updated `Space & Reading` Token Modes (`520:7644`):** Modes renamed to **`ReadingMode`** (`space/current = "reading_mode"`, `space/chrome/tabs = false`, `space/chrome/sidebar = "hidden"`) and **`Workspace`** (`space/current = "workspace"`, `space/chrome/tabs = true`, `space/chrome/sidebar = "unified"`).
- **Aligned Shortcuts & Docs:** `Portada` (`483:46562`), `V5-25`, `V5-29` (`⌘R` Modo Lectura serena, `⌘B` Barra lateral, `⌘,` Ajustes, `⇧⌘R` Al azar, `⌘\` Vista dividida), `V5-31` Onboarding, and Contratos Boards `01`, `05`, and `06` all match Option 1.

---

### 14 · V1.4.0 Complete 100% V4 Functional Parity (`147` Canonical Screens / `294` Frames)

All `111` remaining V4 screens (`222` Light + Dark frames) from **`Ioun · Diseño`** (`87:1895`, strictly read-only) have been cloned into **`Ioun · V5 · Espacios y Vida Lectora`** (`474:35216`), harmonized to the **Option 1 Unified V4 Chrome + Calm Reading Mode (`⌘R`)** architecture, and rebound to **`Semantic`** (`506:6658`).

- **Final Verified Coverage:** `140` V4 screens + `7` V5-native screens = **`147` canonical screens × `2` themes = `294` frames** across **`56` sections (`28` Light + `28` Dark)**, plus **`10` Contratos boards** (`510:7556`), **`74` components** (`4` V5 + `70` Contratos), **`22` text styles**, **`6` effect styles**, **`8` active collections (`139` vars)**, and **`2` frozen `_Archive` collections (`62` vars)**.
- **Updated `Portada` (`483:46562`):** Displays `28 SECCIONES · 147 PANTALLAS × 2 TEMAS = 294 ESTADOS + 10 TABLEROS CONTRATOS` with the full Section `13–28` index.
- **Verified Export:** `ioun_v5_figma_export.json` *(exportación local histórica)* (`schemaVersion: "1.4.0"`, `904.8 KB`, `0` empty `copy` arrays, `0` remaining `Estado fuera del árbol` regions).

#### 14.1 Added Sections `13–28` (`V5-37`–`V5-147`, Each in Light + Dark)

| Sec | Title | Count | Canonical Screens (`V5` · `V4`) |
|---|---|---|---|
| **13** | Biblioteca · Archivos, diálogo, orden, categorías y panel derecho | `5` | `V5-37 · 01` Biblioteca · `V5-38 · 03` Diálogo Nuevo documento · `V5-39 · 04` Orden y organización · `V5-40 · 05` Selector de categorías · `V5-41 · 07` Abrir a la derecha |
| **14** | Proyectos · Crear, convertir y ajustes | `3` | `V5-42 · 10` Nuevo proyecto · `V5-43 · 12` Convertir en proyecto · `V5-44 · 13` Ajustes de proyecto |
| **15** | Pestañas, paneles divididos y sesión multiventana | `6` | `V5-45 · 15` Barra de archivos · `V5-46 · 16` Arrastrar para dividir · `V5-47 · 18` Dos docs (MD activo) · `V5-48 · 19` PDF dividido + MD único · `V5-49 · 20` Ambos divididos · `V5-50 · 113` Reanudar en otra ventana |
| **16** | PDF · Lectura, doble página, enfoque, búsqueda, propiedades e historial | `7` | `V5-51 · 21` Lectura · `V5-52 · 22` Lectura oscura (doble página) · `V5-53 · 23` Enfoque · `V5-54 · 24` Preferencias de ajuste · `V5-55 · 25` Buscar · `V5-56 · 27` Propiedades · `V5-57 · 117` Historial de lectura |
| **17** | PDF · Anotación completa | `9` | `V5-58 · 29` Botón Anotar · `V5-59 · 30` Texto · `V5-60 · 31` Resaltar · `V5-61 · 32` Dibujar · `V5-62 · 33` Formas · `V5-63 · 34` Sin herramienta · `V5-64 · 36` Sin guardar · `V5-65 · 37` Menú de guardado · `V5-66 · 38` Descartar (Deshacer `10 s`) |
| **18** | Anotaciones, conexiones y notas enlazadas | `8` | `V5-67 · 39` Anotaciones del doc · `V5-68 · 114` Conexiones de selección · `V5-69 · 120` Conectar · `V5-70 · 40` Dividida con notas · `V5-71 · 41` Enviar a nota · `V5-72 · 115` Cita añadida · `V5-73 · 42` Sin ancla · `V5-74 · 43` Exportar anotaciones |
| **19** | Markdown · Fuente, resultado, codificación, enfoque, índice y conexiones | `6` | `V5-75 · 49` Fuente (sin guardar) · `V5-76 · 50` Resultado · `V5-77 · 51` Codificación detectada · `V5-78 · 52` Enfoque · `V5-79 · 53` Inspector (Índice) · `V5-80 · 54` Conexiones |
| **20** | Typst y LaTeX · Compilación, errores, advertencias y paquetes | `9` | `V5-81 · 124` Typst manual · `V5-82 · 126` Primera compilación cancelable · `V5-83 · 125` Compilación + sync · `V5-84 · 130` Advertencia · `V5-85 · 60` Error · `V5-86 · 61` LaTeX no instalado · `V5-87 · 127` LaTeX fuente+PDF · `V5-88 · 128` LaTeX error · `V5-89 · 129` Paquete ausente sin conexión |
| **21** | EPUB · Índices, marcadores, modos de lectura, anotaciones y carga | `12` | `V5-90 · 122` Índice margen desplegado · `V5-91 · 123` Índice flotante · `V5-92 · 65` Marcador colocar · `V5-93 · 66` Colocado · `V5-94 · 67` Tras redimensionar · `V5-95 · 119` Lectura personalizada · `V5-96 · 69` Margen compacto · `V5-97 · 70` Continua · `V5-98 · 71` Enfoque · `V5-99 · 72` Anotaciones · `V5-100 · 73` Abriendo · `V5-101 · 74` No se pudo abrir |
| **22** | Exportar · Flujos por formato | `9` | `V5-102 · 14` Proyecto · `V5-103 · 28` PDF páginas · `V5-104 · 55` MD selección · `V5-105 · 56` MD qué mostrar · `V5-106 · 57` MD apariencia · `V5-107 · 58` MD página/salida · `V5-108 · 62` Typst selección · `V5-109 · 63` Typst alcance · `V5-110 · 103` Completado |
| **23** | Ajustes · Aplicación, memoria, registro, copias y actualizaciones | `7` | `V5-111 · 75` App y módulos · `V5-112 · 78` Memoria · `V5-113 · 116` Privacidad / registro · `V5-114 · 80` Copia de seguridad · `V5-115 · 81` Copia en curso · `V5-116 · 82` Actualizaciones · `V5-117 · 83` Actualización disponible |
| **24** | Apariencia y editor de temas | `7` | `V5-118 · 118` Por horario · `V5-119 · 92` Temas · `V5-120 · 93` Aplicación · `V5-121 · 94` EPUB · `V5-122 · 95` Markdown · `V5-123 · 96` Editor de tema · `V5-124 · 97` Selector de color |
| **25** | Ajustes por formato y gestores de paquetes | `7` | `V5-125 · 84` PDF · `V5-126 · 85` EPUB · `V5-127 · 90` Markdown · `V5-128 · 86` Typst · `V5-129 · 87` Typst paquetes · `V5-130 · 88` LaTeX · `V5-131 · 89` LaTeX paquetes |
| **26** | Seguridad, errores tipados, contraseña, dañado y comparación | `8` | `V5-132 · 44` Contraseña · `V5-133 · 45` Dañado · `V5-134 · 46` Solo lectura / firmado · `V5-135 · 47` Ausente · `V5-136 · 99` Ciclo de vida · `V5-137 · 101` Comparar versiones · `V5-138 · 106` Carpeta no disponible · `V5-139 · 108` Catálogo `IounError` |
| **27** | macOS · Barra de menús, menús de app, barras por formato y Acerca de | `4` | `V5-140 · 109` Barra de menús · `V5-141 · 110` Menús de app · `V5-142 · 111` Barras por tipo de archivo · `V5-143 · 107` Acerca de Ioun |
| **28** | Horizonte · Impresión, Liquify, Ambientes y Mesa | `4` | `V5-144 · 132` Impresión por formato · `V5-145 · 133` Liquify (PDF→EPUB 3) · `V5-146 · 137` Ambientes y precedencia · `V5-147 · 138` Mesa de trabajo e inspector |

#### 14.2 Visual QA & Targeted Polish Record

Audited **`10` representative new screens** across Light and Dark themes (`V5-37L`, `V5-46L`, `V5-58D`, `V5-85L`, `V5-90D`, `V5-102L`, `V5-123D`, `V5-139L`, `V5-140L`, `V5-145D`), fixed every defect found, and re-verified **`3` post-fix screenshots** (`V5-90D`, `V5-95D`, `V5-145D`):

1. **Section 27 Status Bars (`4` frames normalized):** Renamed `Estado fuera del árbol` (`536:102235`, `536:104048`, `536:104442`, `536:106225` in `V5-140` L/D and `V5-143` L/D) to `Barra de estado` at `y = 814, h = 24`. Verified `0` remaining `Estado fuera del árbol` regions across the entire export.
2. **Section 21 Dark EPUB Paper & Ink Contrast (`12` frames + `73` text nodes):** Unbound `#FFFFFF` paper frames (`Página fluida`, `Lectura · página única`, `Lectura continua`, `V5-98 · 71 · EPUB · Enfoque · Dark`) made `Semantic / text/primary` active TOC items nearly invisible in Dark mode. Bound all `12` frames to **`Semantic / surface/paper-warm`** (`#1D1B17` in Dark mode) and rebound `73` unbound dark text layers inside them to **`Semantic / text/primary`** or **`text/secondary`**, restoring high-contrast nocturne reading legibility (verified visually on `V5-90D` and `V5-95D`).
3. **`V5-145L/D` Liquify Badge Stacking & Toggle Label Wrap (`10` edits):** Nudged left-side AST badges (`H2 · 99 %`, `PÁRRAFO`, `MATHML`, `FIGURA 3.1`) to `x = 6` above the PDF sheet to prevent clipping, set `Píldora AST` to `y = 8`, and wrapped `Vincular EPUB 3 al proyecto «Tesis de cálculo»` cleanly at `w = 258` with breathing room before the toggle switch (verified visually on `V5-145D`).

> [!NOTE]
> **Protected V4 Instance Inheritance:** Cloned V4 icon instance sub-nodes (such as `I536:2035;86:1890;35:3064` — a `VECTOR` inside `Icon/search` inside `Tool · search` in `Barra flotante`) inherit `_Archive` stroke variables from master components housed on protected read-only page **`87:1895` (`Ioun · Diseño`)**. Neither `87:1895` nor archived pages `23:6` / `56:69` were modified, and cloned instances were kept intact rather than detached.

---

### 15 · V1.5.0 Way A + Way C Hybrid Consolidation (`137` Canonical Screens / `274` Frames)

Following a forensic conflict audit of V5 `1.4.0`, the product architecture was consolidated into **Way A (Single-Truth Library & Flow Deduplication) + Way C (Calm Core + Opt-In Capability Suites)** plus all **6 Zero-Regret Fixes**, eliminating every dual-space fossil, terminology split, shortcut collision, and redundant screen summary.

#### 15.1 Consolidated Final Architecture
- **Unified Object Model:** Replaced `48 libros · 24 docs` / `24 documentos` with **`72 elementos · En este Mac`**. Every file lives in one unified library; `Estantería` (covers) and `Archivos y proyectos` (list/tree) are view modes of the same inventory.
- **Calm Core + 3 Opt-In Capability Suites (Way C):**
  - **Ioun Core *(always on)*:** Unified library, PDF/EPUB/Markdown reading & annotations, `⌘K` search, Safe Trash, conflict backups, native print, *Ambientes* & *La Vela*.
  - **Vida lectora *(opt-in)*:** Reading statuses, *¿Qué leer ahora? (`⌥⌘L`)*, *Ex-Libris*, *Diario y ritmo*, opt-in Open Library/DOI metadata, and **`Conectores y catálogos (Opt-in)`** (`V5-09`, replacing *Descubrir*).
  - **Taller académico *(opt-in)*:** Projects (`Tesis`), Typst/LaTeX compilers, package managers, and linked citation graphs.
  - **Inteligencia y Red local *(opt-in)*:** `Liquify`, `OCR`, Contextual/Full-Doc Translation (`harumi`/Ollama) with `ConsentGate`, and LAN Sync.
  - Disabled modules leave zero trace in sidebars, toolbars, menus, or settings (surfaced in **`V5-31 · Onboarding`** and **`V5-111 · Ajustes · Aplicación y módulos`**).
- **Single Universal Distraction-Free Mode (`⇧⌘F`):** Merged `V5-04/05/06`, `V5-53` (*PDF*), and `V5-78` (*Markdown*, rebuilt without stray workspace chrome and centered cleanly inside `1420×798` above `y=814`) into **`Modo Lectura serena (⇧⌘F)`**. Retired duplicate `V5-98 · 71 · EPUB · Enfoque`. `V5-05` `Menú · Vista` now labels the focus option **`Serena (⇧⌘F)`**.

#### 15.2 Retired Duplicates, Deleted Fossils & Updated Tokens
- **10 Redundant Canonical Screens Removed (`20` frames + `4` emptied sections):** `V5-14`, `V5-16`, `V5-17`, `V5-18`, `V5-19`, `V5-25`, `V5-26`, `V5-27`, `V5-30`, and `V5-98` (superseded by full canonical flows in renumbered Sections **`11–26`**). Sections cleanly renumbered **`01–26`** Light/Dark (**`52` sections**, **`137` canonical screens / `274` frames**).
- **Dual-Space Fossils Purged:** Removed all `4` `V5/SpaceSwitcher` masters from `Componentes · V5` (`483:46506`, now a pointer card to Contratos `510:7556`), plus `V5/GlobalSurface`, `V5/Sidebar / Estudio`, and `V5/Sidebar / Global` from Contratos (`70 → 67` canonical components; renamed `V5/Sidebar / Lectura` → **`V5/Sidebar / Unified`**).
- **Token Collection Cleaned:** Renamed `Space & Reading` → **`Workspace & Reading`** (`VariableCollectionId:520:7644`), deleted dead `space/chrome/space-switcher` (`139 → 138` active vars), and aliased `reading/paper` in `Workspace` mode to `Semantic / opaque/panel` (keeping `ReadingMode` on `surface/paper-warm`).
- **Quiet Conflict Signal:** Removed permanent `◆ Conflicto en disco` alarm from `126` unrelated screens (subtitle reset to `35 líneas · Editado hoy` bound to `Semantic / text/secondary` with neutral dot); conflict badges now appear strictly on **`V5-23`**, **`V5-33`**, and **`V5-137`**.
- **Geometry & Sidebar Fixes:** `V5-143 · Acerca de Ioun` (`Espacio de documento` bottom trimmed to `y = 808`, clearing `Barra de estado` at `y = 814`), and `V5-140`/`V5-143` sidebars updated to unified `EXPLORAR` / `PROYECTOS Y CARPETAS` / `72 elementos · En este Mac`.

#### 15.3 Verified Final Zero-Conflict Audit (`ioun_v5_figma_export.json`, `schemaVersion: "1.5.0"`)
- **Export:** `ioun_v5_figma_export.json` *(exportación local histórica)* (`840.4 KB`, `schemaVersion: "1.5.0"`).
- **Verified Counts:** `52` sections (`26` L + `26` D) · `137` canonical screens (`274` frames) · `10` Contratos boards · `67` Contratos components (`0` orphan V5 components) · `22` text styles · `6` effect styles · `8` active collections (`138` vars) + `2` `_Archive` collections (`62` vars).
- **Zero-Conflict Assertions Passed (`137` Light screens + `3` top frames + `10` Contratos boards):**
  - `Configuración`: **`0`** (standardized to `Ajustes`)
  - `Espacio Lectura/Lector/Estudio`: **`0`**
  - `⇧⌘M` / `⌘1` / `⌘2` *(excluding PDF page-view `⌥⌘1` / `⌥⌘2`)*: **`0`**
  - `Apariencia y espacios`: **`0`** (standardized to `Apariencia y temas`)
  - `48 libros · 24 doc` / `24 documentos · En este Mac`: **`0`** (standardized to `72 elementos · En este Mac`)
  - `⇧⇧⌘F`: **`0`** (random book picker standardized to `⌥⌘L`)
  - `empty_copy`: **`0`** · `old_bar_regions`: **`0`** · `status_bar_overlaps`: **`0`**
  - `Conflicto en disco`: **`3`** screens only (`V5-23`, `V5-33`, `V5-137`).
- **Visual QA:** Verified `10` screens/boards + `5` post-fix screenshots (`Portada`, `V5-01L`, `V5-78L`, `Contratos Board 05`, `Contratos Board 06`) plus final `Portada` cell verification (`15` cells fixed).

---

### 16 · V2.0.0 Editorial-Metro Complete Rollout (`137` Canonical Screens / `274` Frames)

Following user approval of the **Editorial-Metro v2** pilot (`Ioun · Exploración · Editorial-Metro`, page `545:10118`, `16` frames: `P1`–`P8` Light & Dark — kept intact as reference), the full design language was rolled out across **100% of Ioun V5** (`474:35216`: `52` sections / `137` canonical screens / `274` frames), **`Ioun · Contratos · Sistema y Estados`** (`510:7556`), and **`Portada`** (`483:46562`).

#### 16.1 New Editorial-Metro v2 Semantic Tokens (`138 → 149` Active Variables)
Added `11` Light/Dark `COLOR` variables into **`Semantic`** (`VariableCollectionId:506:6658`, `42 → 53` Semantic vars):

| Token | Light | Dark | Variable ID | Purpose |
|---|---|---|---|---|
| `surface/sheet` | `#FCFDFE` | `#1A1D23` | `VariableID:561:10118` | Elevated active workspace sheet & joined active tab |
| `surface/stage` | `#ECEFF3` | `#14171D` | `VariableID:561:10119` | Recessed PDF stage surface contrasting with paper page |
| `surface/editor` | `#F3F6FA` | `#14171D` | `VariableID:561:10120` | CodeMirror / Typst / LaTeX editor surface |
| `surface/thumb` | `#E3E7ED` | `#111419` | `VariableID:561:10121` | PDF thumbnail strip well |
| `surface/soft` | `#F1F4F8` | `#22262F` | `VariableID:561:10122` | Vault switcher pill & subtle tonal chips |
| `surface/track` | `#DDE2E9` | `#2E333F` | `VariableID:561:10123` | SVG progress-ring track & inactive pill fill |
| `format/pdf` | `#C84B31` | `#F07B63` | `VariableID:561:10124` | PDF format icon & ring accent |
| `format/epub` | `#2D7A56` | `#56C28E` | `VariableID:561:10125` | EPUB format icon & ring accent |
| `format/markdown` | `#0A84FF` | `#64D2FF` | `VariableID:561:10126` | Markdown format icon & ring accent |
| `format/typst` | `#5B3FD1` | `#9A7BFF` | `VariableID:561:10127` | Typst format icon & ring accent |
| `format/latex` | `#9A5B00` | `#FFBE4F` | `VariableID:561:10128` | LaTeX format icon & ring accent |

#### 16.2 Architectural Contract — 3-Plane Tonal L-Cradle & Joined Chrome
- **Plane 1 — Recessed L-Cradle (`Semantic / bg/app` `#E9EBEF` L / `#101216` D):** Houses the unified Left Rail (`260×900`) and top tab well (`1170×44`) with **zero `1 px` chrome divider lines**.
- **Plane 2 — Elevated Sheet (`surface/sheet` / `surface/stage` / `surface/paper-warm`):** Sits at `(260, 44, 1170×846, cornerRadius=12, strokes=[])`. The active top tab (`h=40, y=8, topLeftRadius=10, topRightRadius=10, bottomLeftRadius=0, bottomRightRadius=0`) shares the exact fill of the sheet beneath, creating a **physically joined zero-seam tab**.
- **Plane 3 — Floating Pill Dock / Overlays:** Document toolbars use sleek rounded pills (`h=44, cornerRadius=22, y=836..838`). Redundant `Barra flotante` (`136×47`) and generic `Barra de estado` strips were retired on workspace screens; modals, menus, popovers, banners, and `Telón modal` always lift to top z-order above the rail and tabs.
- **macOS Left Rail (`260×900`):**
  - Row 1 (`y=0..44`): Traffic lights + `‹ ›` history + `PanelLeft (⌘B)`.
  - Row 2 (`y=48..80`): `Biblioteca ● ⌄` vault switcher pill + `Search (⌘K)` + `Plus (+)`.
  - Primary Nav (`5` compact items: `Estantería`, `Archivos`, `Etiquetas`, `Citas`, `Diario`) with context-matched highlight & neutral inactive counters.
  - **Live Expandable File Tree:** `Tesis de cálculo`, `Universidad`, `Lecturas`, `Borradores`, `Archivo 2025` with format-colored icons, inline `13×13` SVG progress rings, and drag/delete row actions.
  - Footer (`y=858`): `72 elementos` + `Trash` (`Papelera`) + `Settings` (`Ajustes`).
- **Typography & Micro-Controls:** SVG circular progress rings (`13–16 px`) paired with single-baseline tabular readouts; Metro typographic Pivot filters (`2 px` underline, zero pill borders); expanded PDF Studio (`V5-51`, `V5-21`). *Note: IPA transcriptions always use `Inter Regular` (never `JetBrains Mono`).*

#### 16.3 Complete 137-Screen (`274`-Frame) Migration Summary
- **Bucket A — `8` Flagship Direct Swaps (`16` frames L/D):** `V5-01` (`P1`), `V5-04` (`P3`), `V5-07` (`P4`), `V5-21` (`P8`), `V5-37` (`P2`), `V5-51` (`P5`), `V5-76` (`P6`), `V5-83` (`P7`) cloned cleanly from `545:10118` (pilot page preserved untouched at `8 L + 8 D = 16 frames`).
- **Bucket B — `114` Standard Workspace Screens (`228` frames L/D):** Migrated in 5 waves (`W1=40`, `W2=28`, `W3=42`, `W4=52`, `W5=66`, `0` errors) + Wave 1 inactive `Estantería` counter tint polish (`38` frames).
- **Bucket C — `15` Special / Fullscreen / System Screens (`30` frames L/D):** Upgraded collapsed-rail workspaces (`V5-44`, `V5-48`, `V5-49`, `V5-95`, `V5-97`), calm fullscreen reading (`V5-05`, `V5-06`, `V5-53`, `V5-78`), system/showcase screens (`V5-31`, `V5-45` joined-tab showcase, `V5-139`, `V5-140` embedded PDF window deduplicated, `V5-141`, `V5-142`).
- **`Portada` (`483:46562`) & `Componentes · V5` Pointer (`483:46506`):** Updated to **`Ioun 2.0 · Editorial-Metro Complete`** (`26 secciones · 137 pantallas × 2 = 274 estados · 149 variables · 70 componentes`).

#### 16.4 Contratos Updates (`510:7556`: `67 → 70` Master Components)
- Added `3` new master components in Board `02` (`522:7735`):
  - **`V5/Tab / Joined`** (`563:45393`)
  - **`V5/ProgressRing / 16px`** (`563:45402`)
  - **`V5/PivotHeader / Metro`** (`563:45407`)
- Updated stale row copy (`522:7862`: `Estantería | Archivos | Etiquetas | Citas | Diario`) and updated **Board `01`** (`149` active vars), **Board `06`** (3-plane tonal L-cradle contract), and **Board `10`** (V2.0.0 glossary terms).

#### 16.5 Visual QA & Verified `2.0.0` Audit
- **Visual QA (`11` screenshots inspected via `read_file`):** `V5-01 L`, `V5-02 L`, `V5-10 L`, `V5-21 L`, `V5-23 L` (pre & post-fix), `V5-58 D`, `V5-90 D`, `V5-45 L`, `V5-123 D`, `Portada`, and Contratos `Board 06`.
- **Single Defect Caught & Fixed:** On `V5-23` L/D (`Conflicto seguro`), the floating pill dock overlapped the green bottom backup banner; resolved by setting `Espacio de documento.paddingBottom = 76` and `bar.y = 838` (`24 px` vertical clearance verified in `qa_v523_l_fixed.png`).
- **Export & Assertions Passed (`ioun_v5_figma_export.json`, `schemaVersion: "2.0.0"`):**
  - `52` sections (`26` L + `26` D) · `274` screens (`137` canonical) · `149` active vars (`53` in `Semantic`, all `11` new tokens verified) · `62` archive vars · `70` Contratos components · `10` Contratos boards.
  - Full **274-frame** Figma audit: **`0`** `Barra flotante`, **`0`** `Identidad y ruta`, **`0`** `Biblioteca lateral`, **`0`** `Configuración`, **`0`** `Espacio Lectura/Estudio`, **`0`** `Apariencia y espacios`, **`0`** dual-space shortcuts, **`0`** split counters.
  - Protected pages (`87:1895`, `23:6`, `56:69`) untouched and pilot page (`545:10118`) intact (`16` frames).

---

### 17 · V2.1.0 Editorial-Metro Deep Interior Union & Completion

After rolling out the Editorial-Metro v2 outer chrome in V2.0.0, a forensic audit across all `137` canonical screens revealed where the new chrome still clashed with legacy V4/V1.5 interiors (`1,543` interior strokes, `164` neutral `1–2 px` dividers, `72` piped toolbars, `114` `● Local` badges in tab strips, `12` close icons on `Estantería`, `19` top-glued PDF pages, `9` overflowing panels/toasts, `49` loud uppercase eyebrows, and context-mismatched active tabs on `V5-32` & `V5-145`). **V2.1.0** eliminates those clashes end-to-end so **every screen matches the `P1`–`P8` pilot as one unified design language**.

#### 17.1 Chrome & Navigation Parity Fixes (`228` Bucket B + `12` Collapsed Strips)
- **Tab Strip Purity:** Removed `● Local` status badge from every tab strip (`114 → 0`), removed close `×` from `Estantería` (`12 → 0`), and replaced generic folded-page tab icons with authentic `P1`–`P8` format SVGs (4-square bookshelf, terracotta PDF doc, blue `</>` Markdown, purple `Σ` Typst, amber LaTeX, emerald open-book EPUB).
- **Context & Stage Alignment:**
  - `V5-145` (*Liquify* L/D): active tab fixed to **`Cálculo diferencial.pdf`** on **`surface/stage`** (`#ECEFF3` / `#14171D`), PDF page shifted to `y = 52` cleanly clearing `AST · PÁG. 12`.
  - `V5-32` (*Ficha completa* L/D): active tab fixed to **`La vida de las plantas.epub`**.
  - All document screens (`PDF`, `EPUB`, `MD`, `Typst`, `LaTeX`) deselect `Estantería 48` and highlight the active document row inside `Árbol de archivos (organizable)`.

#### 17.2 Interior De-Bordering, Tonal Elevation & Metro Typography (`258` Non-Flagship Frames)
- **Wireframe Elimination:** Removed **`1,360`** neutral `1 px` interior strokes while strictly preserving semantic selection blue, conflict amber, error red, success green, dashed crop boxes, and PDF vector curves. Promoted neutral cards/panels/buttons to **`Semantic / surface/soft`** (`#F1F4F8` L / `#22262F` D) with crisp nested `surface/sheet` steps.
- **Divider Removal:** Eliminated **`184`** neutral `1–2 px` divider lines inside `Espacio de documento` and `Inspector*`.
- **Dock-Seam-Free Inspectors (`30` Panes):** Removed leftward drop-shadow bleed & strokes, enforced tonal contrast with stage/sheet, and converted Inspector header tabs to **Metro Pivot tabs** (`Inter Semi Bold 12` + `2 px` blue underline on `V5-13`, `V5-15`, `V5-145`, and peers).
- **Display Hierarchy & Settings Flush Column:** Upgraded **`84`** primary page titles to **`Inter Light 30 px`**, muted loud uppercase `·` eyebrows (`opacity = 0.52`), converted filter pills on `V5-02/03/11/13` to borderless Metro Pivots, and stretched all **`42`** Settings frames' inner sub-navigation columns flush to `h = 846` on tonal `surface/soft` (renamed `Configuración modular` → `Ajustes modulares`, wrapped `V5-111` subtitle cleanly).

#### 17.3 Unified Pill Docks, Overflows, Margins & Progress Rings
- **Floating Pill Docks (`152` Bars):** Solid tonal fill (`#FCFDFE` L / `#1E222B` D), `cornerRadius = 22`, zero strokes, **`673` pipe dividers removed**, **`195` inline numeric readouts de-boxed** (`12 / 48`, `80 %`, `Aa 16`), **`58` `"PDF · Lectura"` / `"PDF · Edición"` stage badges** quieted.
- **Geometry & Overflow Fixes:** Shifted **`38`** top-glued PDF frames (`19` canonical screens L/D) down to `y = 24` (`y = 52` on `V5-145`), resized `V5-79`/`V5-80` `Espacio Markdown` from `1104×724` → `846×846` (`0 px` overflow), and clamped **`54`** `"Sincronización flotante"` toasts cleanly inside `ds.width - 18`.
- **`V5-32` Progress Ring:** Replaced the legacy horizontal blue bar with an unclipped **`20×20` emerald SVG circular progress ring** paired on a single baseline with **`32 % · En lectura · Cap. 3 de 9`**.

#### 17.4 Visual QA & Verified `2.1.0` Results
- **Visual QA (`12` Screenshots Inspected via `read_file`):** `V5-02 L`, `V5-11 L`, `V5-13 L` (pre & post-fix), `V5-15 L`, `V5-32 L` (pre & post-fix), `V5-58 D`, `V5-79 L`, `V5-111 L`, `V5-123 D`, `V5-145 L`.
- **Polish Fixes Caught & Re-Verified:** Unclipped `V5-32` emerald SVG ring (`20×20` + crisp white `Vista dividida` button), wrapped `V5-111` subtitle line inside right margin, and added `2 px` blue Metro Pivot underlines inside `V5-13`, `V5-15`, and `V5-145` Inspector headers.
- **Export:** `ioun_v5_figma_export.json` *(exportación local histórica)* (`schemaVersion: "2.1.0"`).
