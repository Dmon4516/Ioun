# Ioun — Cambios de V4 a V5 (Ioun 1.0 · Editorial-Metro v2)

**Documento de actualización para planificación.** Resume todos los cambios verificados entre el tablero base **V4** (`Ioun · Diseño`, `87:1895`) y el estado vivo de **V5 / Ioun 1.0** (`Ioun · V5 · Espacios y Vida Lectora`, `474:35216` + `Ioun · Contratos · Sistema y Estados`, `510:7556`).
Fecha de corte: `2026-12-28` · Complementa [`plan-desarrollo.md`](./plan-desarrollo.md) e [`Ioun_Design_System_and_Rules.md`](./Ioun_Design_System_and_Rules.md).

---

## 1. Resumen ejecutivo y métricas comparativas (V4 → V5)

| Dimensión | V4 (`87:1895`) | V5 vivo (`474:35216` + `510:7556`) | Impacto en planificación |
|---|---|---|---|
| **Versión objetivo** | `0.9.0` | **`1.0.0`** | Actualizar metas de release y `Acerca de` (`V5-143`) |
| **Secciones (Claro / Oscuro)** | 21 / 21 (42 totales) | **30 / 30 (60 totales)** (`01–26` + `03B`, `17B`, `18B`, `19B`) | Verificado en Figma vivo (`474:35216`) |
| **Pantallas canónicas** | 141 × 2 = 282 frames | **147 × 2 = 294 frames** | Toda capacidad de V4 conservada + módulos nuevos de V5 |
| **Tableros de sistema / contratos** | 3 tableros de cobertura | **10 tableros de Contratos** (página dedicada `510:7556`) | Añadir tokens, estados, flujos, atajos, ADRs, DDL y errores |
| **Colecciones de variables** | 4 (`76` vars; Claro/Oscuro duplicados) | **8 activas (`149` vars)** + 2 archivadas (`62` vars) | Migrar a 3 capas (`Primitives → Semantic → Component`) |
| **Estilos de texto** | 14 (sin estilos de lectura ni código) | **22** (+8 lectura/código; duplicado `Overline` resuelto) | Incorporar rampa tipográfica de lectura y mono para editores |
| **Estilos de efecto** | 6 (`showShadowBehindNode: true`) | **6** (planes `false`, superficies elevadas `true`) | Eliminar fugas de sombra en capas translúcidas y conservar elevación en superficies flotantes |
| **Componentes maestros** | 70 (estilo V4) | **70 reconstruidos** (`Editorial-Metro v2` en Contratos) | Reconstruir librería UI según contratos vigentes |
| **ADRs** | `ADR-001` a `ADR-006` | **`ADR-001` a `ADR-016`** | Unificación de Board 07 (`001–014`) + `ADR-015` y `ADR-016` del plan |
| **Esquema SQLite** | Base + `translation_*` | **`sqlx::migrate!` (`0014+`) + backup pre-migración** | WAL + FTS5 + `DbSchemaTooNew` + `spaces` (`export_version` aparte) |
| **Auditoría de atajos macOS** | Conflictos (`⌘,` azar, `⌘H` subrayar) | **0 conflictos** (resuelto `⌥⌘C` duplicado en `V5-141`) | `⌘1–9` pestañas, `⌃⌘1–9` espacios, `⇧⌘F` Enfoque, `⇧⌘L` Cita enlazada |

> [!IMPORTANT]
> **Cambio de paradigma en barras flotantes:** V5 sustituye las barras apiladas de 2 niveles de V4 (`49 px + Mini barra + Pico`) por un **contrato de barra flotante única (`44 px`, radio `22 px`, sin bordes de color)** ya propagado a **150 frames** (`75` pantallas × Claro/Oscuro), además de las referencias maestras en `V5-142` y la integración en `V5-140` y `V5-145`.

---

## 2. Cambios de arquitectura de producto e IA

1. **Workspace unificado con múltiples espacios configurables + modo `Enfoque (⇧⌘F)`:**
   - Evolución hacia **un único shell Editorial-Metro** que soporta **múltiples espacios** (`spaces`) compartiendo el inventario único `documents` (sin duplicar archivos en disco), con configuración flexible **general o por espacio**:
     - **Gestión completa de archivos siempre accesible** en la barra lateral izquierda (árbol real con crear, mover, organizar y eliminar) junto con navegación global superior: `Estantería`, `Archivos`, `Etiquetas (#)`, `Citas`, `Diario`.
     - **Selector superior izquierdo `Biblioteca ● ⌄`** para cambiar entre espacios (`⌃⌘1–9`, `⌘K` o clic) en sustitución de la marca estática «Ioun».
     - **Modo `Enfoque (⇧⌘F)`** que oculta el cromo superior para concentrarse en un único documento abierto (la vista dividida sigue disponible bajo demanda).
     - Precedencia determinista: `Documento > Formato (override de espacio) > Espacio > Formato (general) > Global`.
2. **Arquitectura modular opt-in + Configuración inicial con simulador en vivo (`V5-31`):**
   - Las funciones no bloqueantes o añadidas sobre el núcleo (**Vida lectora**, conectores OPDS/StoryGraph, motores Typst/LaTeX, traducción en la nube, LAN) son **módulos activables** desde `Ajustes` (`V5-111`, `V5-125`–`V5-130`) y desde una **pantalla de configuración inicial con simulador en vivo (`V5-31`)** que permite previsualizar vistas, formas/apariencias, múltiples espacios, modo `Enfoque` y módulos opt-in sin escribir en `ioun.db` hasta confirmar.
3. **Superficies globales sin fugas de pestañas:**
   - `Búsqueda ⌘K` (`V5-03`), `Etiquetas #` (`V5-10`), `Archivo global de citas` (`V5-11`), `Papelera segura` (`V5-12`), `Ajustes` (`V5-111..130`), `Privacidad` (`V5-36`, `V5-113`) y `Sync LAN` (`V5-28`, `V5-35`) comparten envoltorio global.

---

## 3. Nuevas capacidades y bloques de backlog (con asignación sugerida por fase)

### A. Estantería y Módulo Vida lectora *(Secciones 01, 03, 09)*
- **Estantería visual (`V5-01`):** galería por portadas con estados (`En curso`, `Por leer`, `Leídos`, `Referencia`), motivos editoriales deterministas y soporte de escala (**5.240 libros** virtualizados en `V5-33`).
- **Selección al azar sin algoritmo (`V5-02`):** *«¿Qué leer ahora?»* (`⇧⌘R`) sobre *Por leer*.
- **Ficha completa del libro (`V5-32`) + Completar ficha (`V5-08`):** vista canónica (progreso, sesiones, citas, historial) y acción contextual opt-in para buscar metadatos.
- **Diario y ritmo (`V5-07`) + Ex-Libris (`V5-06`, `V5-105`):** recuento anual/mensual, tiempo dedicado, línea de tiempo, horarios y cierre ceremonial del libro.
- **Conectores y catálogos opt-in (`V5-09`):** integraciones OPDS / recomendaciones (StoryGraph) aisladas del núcleo local-first.
- *Fase sugerida:* **suite opt-in no bloqueante** completa (Fases 7–8 / `v1.1` según validación; no bloquea el núcleo `v1.0.0`).

### B. Onboarding, Escala, Privacidad, LAN y Errores tipados *(Secciones 08, 09, 10, 21, 24)*
- **Onboarding modular con simulador en vivo (`V5-31`):** selección de carpeta, activación opt-in de módulos no bloqueantes, postura de privacidad local-first y **simulación en tiempo real** de vistas, formas/apariencias, múltiples espacios y modo `Enfoque` sin persistir cambios hasta confirmar.
- **Matriz de estados (`V5-33` + Board 03):** `15 superficies × 6 estados` (por defecto, vacío, sin resultados, error, offline, conflicto) + escala `5.240 libros`.
- **Privacidad y salidas de red (`V5-36`, `V5-113`):** control del registro de lectura, **ConsentGate** explícito antes de cualquier envío en la nube, registro auditable (`0 KB enviados`), y preferencias de accesibilidad / movimiento reducido.
- **Vinculación LAN y confianza (`V5-35`, `V5-28`):** descubrimiento en red local, código de emparejamiento, política de conflictos y revocación de dispositivos.
- **Catálogo `IounError` y ciclo de vida (`V5-132`–`V5-139` + Board 09):** PDF protegido con contraseña, archivo dañado con reparación segura, solo lectura/en uso/firmado, documento/carpeta ausente, cola de apertura y mapeo `IounError → copy → acción → log`.
- *Fase sugerida:* `IounError`/ciclo de vida en **Fase 1**; Onboarding/Privacidad/Estados en **Fase 5**; LAN pairing en **Horizonte v1.1+**.

### C. Evolución por formato *(Secciones 02, 14–20, 22–23, 26)*
- **EPUB unificado (Sec. 19 — 12 pantallas):**
  - 4 modos de vista: `Serena`, `Paginada` (doble página), `Continua` y **`Columnada` (`Auto / 1 / 2 / 3`)**.
  - **Creador de temas personalizados (`V5-95`, `V5-123`)** con **fuentes instaladas en macOS** y selector de color.
  - **Marcador persistente ante reflujo (`V5-92`–`V5-94`):** conserva la posición exacta al cambiar cuerpo (`18 → 24 pt`).
  - Índice compacto de margen (`V5-96`), índice flotante (`V5-91`), anotaciones/citas/conexiones (`V5-99`).
- **Markdown ampliado (`V5-05e`, Sec. 17, Sec. 20, `V5-127`):**
  - **Temas por categoría** (misma filosofía que EPUB), representación **`Hojas` vs. división simbólica** y **vista columnada**.
  - **Vista previa editable** en vivo (`V5-76`, `V5-77`).
  - **Funciones propias (`V5-104`, `V5-127`):** reglas/macros de usuario (ej. `xx → y`).
- **Typst y LaTeX (Sec. 18, Sec. 20, `V5-129`):**
  - **Inspector vivo de estilos (`Estilos (N)`):** detecta `#set page`, `#set text`, `#let`, `\geometry`, `\usepackage`, permite **editar en tiempo real** y **añadir reglas nuevas**.
  - **Consola acoplada tonal (`Problemas / Compilación / Registro`):** diferenciada del editor por contraste de fondo (sin barra de color lateral).
  - Estados completos: compilación manual pendiente (`V5-81`), primera compilación cancelable (`V5-82`), advertencia (`V5-84`), error conservando último PDF válido (`V5-85`, `V5-88`), sin motor (`V5-86`) y paquete ausente offline (`V5-89`).
  - **Gestor unificado de Motores y Paquetes (`V5-129`):** selección de motor (`XeLaTeX`, `Tectonic`, `Typst`) y paquetes locales fuera de las barras flotantes.
- **Estudio unificado de Exportación (Sec. 20 — 9 pantallas):** flujos propios para Proyecto (`V5-102`), PDF (`V5-103`), EPUB + Citas/Ex-Libris (`V5-105`), Markdown en 3 pasos (`V5-104`, `V5-106`, `V5-107`), Typst (`V5-108`), LaTeX (`V5-109`) y progreso/completado (`V5-110`).
- **Conflicto seguro (`V5-23`):** navegación entre diferencias (`Lado a lado / Unificado / Solo cambios`), acceso a respaldos, ventana de deshacer **`10000 ms`** y tercera opción explícita (*Guardar como copia*).
- **Horizonte e Inteligencia (Sec. 26):**
  - **Impresión (`V5-144`):** hoja de impresión con vista previa y matriz contractual `canPrint` por formato.
  - **Liquify AST (`V5-145`):** conversión 100 % local (`0 KB enviados`) de PDF fijo a EPUB 3 fluido conservando encabezados, MathML y figuras SVG.
  - **Ambientes y precedencia (`V5-146`):** contraste WCAG, superficie y orden de precedencia.
  - **Mesa de trabajo (`V5-147`):** proyecto con pasos ordenados, anillo circular de progreso y acciones por módulo.

---

## 4. Contrato visual y de interacción (`Editorial-Metro v2`)

### A. Principios de cromo y superficie
- **Separación por 3 planos tonales:** contraste de luminancia entre barra lateral, espacio de documento y paneles acoplados en lugar de líneas divisoras duras.
- **Pestañas unidas al documento activo** y **elevación/sombra suave** para distinguir el panel con foco en vista dividida (sin líneas de color lateral/superior).
- **Indicadores circulares de progreso (`◔`)** en lugar de barras lineales ruidosas con texto lateral.
- **Separadores de planos:** `showShadowBehindNode: false`; usa 1 px
  `border/default` (`--border`) como línea primaria.
- **Superficies elevadas:** `showShadowBehindNode: true`; usa el sombreado
  correspondiente (`--shadow` / `--shadow-lg`) y 1 px `border/default`.
- **Línea fuerte:** usa 1 px `border/strong` (`--border-strong`) solo sobre
  fotos o `surface/paper-warm`.

### B. Contrato maestro de Barras Flotantes Adaptativas (`V5-142` + 150 frames migrados)
Sustituye por completo las barras multi-nivel de V4:
- **Una sola cápsula tonal:** altura **`44 px`**, radio **`22 px`**, borde neutro tenue (`1 px`), **sin bordes de color**, con divisores verticales discretos entre grupos funcionales (como en `V5-142`) y **sin barras apiladas de 2 niveles** (se eliminaron **24 barras apiladas** `Opciones · *` / `Mini barra · Anotar` y **20 punteros `Pico` huérfanos**).
- **Límite de densidad:** máximo **8–9 controles** por barra; el resto pasa a `⋯`.
- **Un solo acento activo por barra:** solo el modo o acción principal activa lleva color de formato (`PDF` coral, `EPUB` verde salvia, `Markdown` azul cobalto, `Typst` violeta, `LaTeX` ámbar). Búsqueda e info permanecen neutros (`ⓘ` sale de la barra Base).
- **`×` reservado exclusivamente para cerrar el nivel contextual;** **`←`** vuelve a la biblioteca (eliminando la ambigüedad en Typst/LaTeX).
- **Orden canónico y posición centrada en lectores:** `[ ← · 🔍 · ≡ ] | [ ‹ posición centrada › ] | [ entrada de modo · ▯ · ⤢ · ⋯ ]`.
- **Memoria muscular unificada:**
  - `Zoom ▾` es siempre menú desplegable (`80 % ▾`, `100 % ▾`), nunca etiqueta muerta.
  - `[ ↶ ↷ ]` va fijo tras `×` (contextual) o tras `[ ← · 🔍 · 📁 ]` (editores).
  - **`🗑`** queda aislado al final tras divisor en `PDF · Anotar`.
  - Glifos unificados: `Aa` → Vista, `✎` → Anotar/Editar, `[ <> · 👁/✎ · ▯ ]` → conmutador de vista en editores.
  - Icono vectorial dedicado para **`Traducir`** (sin glifos ausentes `文`, `▾`, `⋯`).
- **Revelación progresiva y separación de estado:**
  - EPUB `Auto · 1 · 2 · 3` solo aparece cuando **`Columnada`** está activa (contenedor discontinuo sutil).
  - El estado de solo lectura (`● 0 err`, `⚠ 1 aviso`, `● 1 error`, `⚠ tikz-cd`) se sitúa **fuera** de la cápsula de acción, a la derecha.
  - Compilación automática (Typst vivo) usa **`● 42 ms`** / **`● 140 ms`** discreto; compilación manual (LaTeX y Typst en modo manual) usa **`▶ Compilar`** compacto; sin motor muestra **`Sin motor`** atenuado.
  - Sugerencias (`#set`, `\geometry`) viven en el menú **`Estilos (N)`** y la selección de motor (`XeLaTeX`) en Ajustes.

### C. Menús nativos macOS y auditoría de atajos (`V5-140`, `V5-141`, Board 05)
- 8 menús completos (`Ioun`, `Archivo`, `Edición`, `Ver`, `Anotar`, `Documento`, `Ventana`, `Ayuda`), verificados con **0 conflictos**:
  - `⌘,` reservado exclusivamente a **Ajustes**; *«¿Qué leer ahora?»* (Azar) en **`⇧⌘R`** (como en `V5-141`); *Reanudar sesión* en `Archivo` y `⌘K`.
  - *Subrayar selección* en **`⇧⌘H`** (evita choque con `⌘H` Ocultar).
  - *Copiar cita con origen* en **`⌥⌘C`**; *Cita enlazada* pasa a **`⇧⌘L`** (corrige el duplicado `⌥⌘C` detectado en `V5-141`).
  - *Modo Enfoque* unificado en **`⇧⌘F`** (pendiente renombrar *Lectura serena* en Figma `V5-141`/`V5-05`).
  - **`⌘1–9`** para pestañas abiertas; **`⌃⌘1–9`** para cambiar de espacio (evita choque con Mission Control `⌃1–9`); `⌥⌘1`/`⌥⌘2` para 1/2 páginas PDF. Se retiran el antiguo `⌘1/⌘2` y `⇧⌘M`.
  - *Pendiente Figma:* corregir `Ayuda → Notas de la versión 1.0.2` en `V5-141` para vincularla a `Meta / app/version` (`1.0.0`).

---

## 5. Tokens, Tipografía, Motion, SQLite v5 y ADRs

### A. Arquitectura de tokens (`4` → `8` colecciones activas, `149` variables)
- **Archivadas (retirar en código):** `_Archive / Color Light (V1-V4)` (31), `_Archive / Color Dark (V1-V4)` (31).
- **Activas:**
  1. `Primitives` (`30` · `Value`) — rampa base sin semántica de UI.
  2. `Semantic` (`53` · `Light / Dark`) — incluye `accent/text` (`#005FC7` AA), `accent/on-fill`, `focus/ring`, `border/focus`, `border/strong`, `disabled/*`, `selection/bg`, `surface/paper-warm` (`#1D1B17` en oscuro), `highlight/user` vs. `highlight/machine` (se retiran `highlight/translation` y el duplicado `highlight/paper-warm`).
  3. `Component` (`10` · `Light / Dark`) — overrides acotados por componente.
  4. `Layout` (`24` · `Value`) — `page/paper` (`760`), `page/measure` (`640`), `size/status-bar` (`24 px`), `elevation/*`, `z/*`.
  5. `Spacing` (`8` · `Default`) — `space/1`–`space/8`.
  6. `Motion` (`9` · `Default / Reduced`) — `duration/instant` (`0`), `fast` (`140`), `base` (`200`), `slow` (`240`), `ease/calm`, `ease/reveal`, `ease/enter`, `ease/exit`, `ease/sharp`.
  7. `Workspace & Reading` (`9` · `ReadingMode / Workspace`) — invariantes de cromo y lectura como tokens.
  8. `Meta` (`6` · `Value`) — `app/version` (`1.0.0`), `undo/window` numérico (`10000` ms) + etiqueta.
- **Tipografía (`22` estilos):** añade `Ioun/Reading/{body, heading-1, heading-2, heading-3, quote, footnote}`, `Ioun/Code` e `Ioun/Code/inline`; separa `Overline` (11/700/8 %) de `Overline small` (10/600/6 %).

### B. Esquema SQLite (`sqlx::migrate!` `0014+`, `WAL + FTS5`, Board 08)
Gobernado exclusivamente por **`sqlx::migrate!`** (sin `PRAGMA user_version`), con copia automática pre-migración de `ioun.db`, guarda **`DbSchemaTooNew`** ante downgrade y **`export_version`** independiente. Cada tabla se crea solo junto a su primer consumidor (`D4`):
- `spaces`, `space_documents` (múltiples espacios compartiendo `documents` sin duplicar archivos)
- `sessions` (pestañas, layout y contexto por espacio)
- `reading_sessions` (con `space_id`), `reading_schedules` (diario, recuento mensual/anual, horarios)
- `book_metadata_cache` (metadatos locales, caché opt-in, estado Ex-Libris)
- `annotations` (anclas por formato: CFI/rango EPUB resistente a reflujo, página+rect/trazos PDF, offsets MD; absorbe y migra `bookmarks` y `comments` sin pérdida)
- `custom_themes` (temas de App/EPUB/Markdown + fuentes instaladas)
- `md_custom_functions` (funciones propias de Markdown)
- `conflicts` (detección externa, respaldos, recuperación de 10 s)
- `sync_outbox`, `lan_devices` (confianza/emparejamiento LAN y sincronización local-first)
- `egress_log` (registro auditable de cualquier salida autorizada por `ConsentGate`)
- `translation_jobs`, `translation_units` (traducción reanudable)

### C. Contratos y decisiones (`Ioun · Contratos`, `510:7556`)
- `01 · Tokens` · `02 · 70 Maestros` · `03 · Matriz de Estados (15×6) + Copy/CRUD` · `04 · Flujos Críticos` · `05 · Tabla Maestra de Atajos` · `06 · Contrato Editorial-Metro` · `07 · ADR-001 a ADR-016` (actualizar Board 07 con `001`, `003`, `008`, `015` y `016`) · `08 · Esquema SQLite (sqlx)` · `09 · Matriz IounError` · `10 · Glosario, Trazabilidad y Pruebas`.

---

## 6. Trazabilidad sección a sección: V4 (`21`) → V5 (`26`)

| Sección V4 | Destino en V5 | Cambio principal |
|---|---|---|
| `01 · Biblioteca y organización` | **Sec. 01** (`V5-01..03`), **Sec. 04** (`V5-10..12`), **Sec. 11** (`V5-37..41`) | Estantería visual, azar (`⇧⌘R`), escala `5.240`, árbol lateral CRUD |
| `02 · Búsqueda y comandos` | **Sec. 01** (`V5-03`) | `⌘K` global con chips de alcance |
| `03 · Proyectos` | **Sec. 05** (`V5-13`), **Sec. 12** (`V5-42..44`) | Integrado con Mesa de trabajo (`V5-147`) |
| `04 · Pestañas, paneles y sesión` | **Sec. 13** (`V5-45..50`) | Pestañas unidas, sombra de foco, barras compactas |
| `05 · PDF · Leer y consultar` | **Sec. 02** (`V5-05d`), **Sec. 05** (`V5-15`), **Sec. 14** (`V5-51..57`) | Barras `44 px` Base/Doble página/Serena, `Zoom ▾`, icono `Traducir` |
| `06 · PDF · Anotar y guardar` | **Sec. 15** (`V5-58..66`) | Un solo nivel contextual (`44 px`); `🗑` aislado; `Guardar · 3` |
| `07 · Anotaciones, conexiones y notas` | **Sec. 04** (`V5-11`), **Sec. 10** (`V5-34`), **Sec. 16** (`V5-67..74`) | Compositor de cita (`V5-34`) + archivo global |
| `08 · Markdown · Escribir y consultar` | **Sec. 02** (`V5-05e`), **Sec. 17** (`V5-75..80`) | Temas, `Hojas`, columnas, vista editable, funciones propias, `+ Insertar ▾` |
| `09 · Typst y LaTeX · Compilar` | **Sec. 18** (`V5-81..89`) | `Estilos (N)` vivo, consola tonal, estado externo fuera de barra |
| `10 · EPUB · Leer y anotar` | **Sec. 19** (`V5-04..06`, `V5-91..99`) | Sistema unificado de 12 pantallas, `Columnada`, creador de temas, marcador persistente |
| `11 · Exportar · Flujo común` | **Sec. 20** (`V5-102..110`) | Estudio unificado de 9 pantallas por formato |
| `12 · Aplicación, datos y mantenimiento` | **Sec. 21** (`V5-111..116`) | Shell unificado de Ajustes, módulos y privacidad de registro |
| `13 · Apariencia y temas` | **Sec. 22** (`V5-118..123`) | Horario, galería, defaults por formato y editor de color/tema |
| `14 · Valores por formato y motores` | **Sec. 23** (`V5-125..130`) | Módulos por formato + gestor unificado de Motores y Paquetes |
| `15 · Seguridad, recuperación y errores` | **Sec. 07** (`V5-23..24`), **Sec. 24** (`V5-132..139`) | Diff de conflicto, undo `10 s`, catálogo `IounError` y cola de apertura |
| `16 · Menús, atajos y referencia` | **Sec. 08** (`V5-29`), **Sec. 25** (`V5-140..143`) | 8 menús nativos macOS (`0` conflictos), `V5-142` maestro, Acerca de 1.0 |
| `17 · Impresión nativa` | **Sec. 06** (`V5-20`), **Sec. 26** (`V5-144`) | Hoja de impresión + contrato `canPrint` |
| `18 · Inteligencia documental / OCR` | **Sec. 06** (`V5-21`), **Sec. 26** (`V5-145`) | Añade **Liquify AST** (PDF → EPUB 3 local) |
| `19 · Traducción y pronunciación` | **Sec. 06** (`V5-21`), **Sec. 07** (`V5-22`) | `highlight/machine`, job reanudable, `ConsentGate` |
| `20 · Personalidad y orden` | **Sec. 26** (`V5-146..147`) | Ambientes, precedencia y Mesa de trabajo |
| `21 · Colaboración local y barras` | **Sec. 08** (`V5-28`), **Sec. 10** (`V5-35`), **Sec. 25** (`V5-142`) | Vinculación LAN (`V5-35`) + especificación de las 10 barras |
| *(Nuevo en V5)* | **Sec. 03** (`V5-07..09`), **Sec. 09** (`V5-31..33`), **Sec. 10** (`V5-36`), **Contratos (10)** | Vida lectora, Onboarding, Ficha completa, Escala/Vacío/Error, Privacidad, Contratos |

---

## 7. Checklist de sincronización con `docs/plan-desarrollo.md` y Figma

- [x] Actualizar la cabecera de referencia de diseño: **60 secciones (30 claras + 30 oscuras) · 147 pantallas canónicas (294 frames) · 10 tableros de Contratos**.
- [x] Incorporar las **8 colecciones activas (149 variables)**, valores canónicos (`#1D1B17`, `#005FC7`) y **22 estilos de texto** en la especificación (pendiente migrar `src/styles/tokens.css`).
- [x] Unificar el registro de decisiones en **`ADR-001` a `ADR-016`** en la documentación (pendiente crear archivos en `docs/adr/` en Fase 0 y reflejar en Board 07).
- [x] Reemplazar barras apiladas (`111`) por el contrato único `44 px` de `V5-142` con divisores discretos.
- [x] Dejar *Vida lectora* como **suite opt-in no bloqueante** y añadir **Onboarding interactivo con simulador en vivo (`V5-31`)**.
- [x] Actualizar tabla de atajos sin conflictos (`⌘,` Ajustes, `⇧⌘R` Azar, `⇧⌘H` Subrayar, `⇧⌘F` Enfoque, `⌥⌘C` Copiar cita, `⇧⌘L` Cita enlazada, `⌘1–9` Pestañas, `⌃⌘1–9` Espacios).
- [x] Alinear el plan de migraciones a **`sqlx::migrate!` (`0014+`)** con copia pre-migración, guarda `DbSchemaTooNew`, `spaces`, `annotations` absorbiendo `bookmarks`/`comments` y el DDL completo faltante.
- [ ] Aplicar en Figma (`V5-141`, `V5-05`, `V5-31`, Board 07/08) el renombrado *Lectura serena* → `Enfoque`, desduplicado `⌥⌘C` → `⇧⌘L`, versión `1.0.2` → `app/version` y simulador interactivo en `V5-31`.
