# Guion de desarrollo de Ioun (versión archivada)

> **Histórico:** sustituido el 2026-12-01 por [docs/plan-desarrollo.md](plan-desarrollo.md).
> No usar como roadmap vigente.

Plan maestro para evolucionar desde el código actual hasta el producto descrito
en el nuevo diseño. Se apoya en el roadmap existente, la deuda técnica conocida,
la [arquitectura objetivo](architecture.md), la [especificación de Proyectos](features/projects.md)
y los 16 flujos del tablero de diseño.

Este plan define orden, dependencias y condiciones de finalización; no asigna
fechas ni convierte cada pantalla del diseño en una tarea aislada. El diseño
describe 130 estados con paridad entre temas. La meta es completar los recorridos
de extremo a extremo y sus estados, no construir 130 prototipos desconectados.

## 1. Punto de partida

### Ya existe

- Aplicación de escritorio con Svelte 5, TypeScript, Tauri 2, Rust, SQLite y CI
  para frontend, backend, builds multiplataforma y E2E del shell.
- Biblioteca local con documentos PDF, carpetas normales y sincronizadas,
  categorías múltiples, recientes, papelera, importación/exportación de
  biblioteca y watcher.
- Visor PDF con páginas, miniaturas, outline, búsqueda, marcadores, comentarios,
  posiciones persistentes, pestañas con hibernación y lectura por rangos.
- Ajustes visuales, tema claro/oscuro y preferencias del visor.
- Migraciones SQL versionadas hasta la `0013`; pruebas unitarias de frontend y
  backend.
- Límites iniciales aprovechables en `src/lib/pdf`, `src/lib/modules`,
  `src/lib/tauri`, `src-tauri/src/commands`, `src-tauri/src/db` y
  `src-tauri/migrations`.

### Todavía no existe como flujo funcional completo

- La admisión real de archivos sigue limitada a PDF, aunque algunos tipos ya
  contemplan formatos futuros.
- No hay entidad, migración, operaciones ni pantalla de Proyectos.
- EPUB, Markdown, Typst y LaTeX no están conectados de extremo a extremo.
- No hay editor Markdown completo, compilador local, anotaciones unificadas,
  búsqueda global ni gestión de sesiones divididas según el nuevo diseño.
- Faltan pruebas E2E de biblioteca con backend, pruebas de actualización N-1 /
  N-2, revisión de accesibilidad y varios casos de robustez del watcher.

Los detalles del visor y la sincronización que ya están implementados no deben
reescribirse para ajustarse al árbol arquitectónico propuesto. Los hitos se
integran incrementalmente, preservando la compatibilidad con las bases de datos
de usuario.

## 2. Reglas de ejecución

1. **Flujo vertical antes que pantallas:** cada entrega incluye datos, caso de
   uso, interfaz, estados de error y pruebas.
2. **Una migración por cambio de datos:** las migraciones ya aplicadas son
   inmutables; las nuevas son aditivas y prueban actualización y conservación
   de datos.
3. **No prometer soporte por extensión:** un formato solo se declara compatible
   cuando puede abrirse y cumplir su recorrido diseñado. Mantener el rechazo
   seguro del backend hasta entonces.
4. **No mezclar conceptos:** proyecto, carpeta sincronizada, categoría,
   documento, sesión y salida compilada tienen identidades y responsabilidades
   separadas.
5. **Local-first por defecto:** ninguna función sube documentos. El acceso a
   motores o dependencias externos requiere una decisión visible y permiso
   explícito.
6. **Paridad y estados completos:** cada recorrido cubre claro/oscuro, vacío,
   carga, éxito, error, conflicto y recuperación, según aplique.
7. **Evitar reestructuración masiva:** extraer/mover un módulo al implementar
   una capacidad real; conservar adaptadores temporales y eliminar duplicación
   solo con pruebas.
8. **Cerrar cada hito en CI:** tipos, Svelte check, lint, unitarias, Rust,
   build y los E2E pertinentes deben pasar antes de abrir el siguiente flujo
   dependiente.

## 3. Secuencia de hitos

### Hito 0 — Línea base y criterios de calidad

**Objetivo:** hacer repetible la validación del estado actual antes de ampliar
el producto.

- Ejecutar la validación completa del frontend y `cargo fmt`, Clippy y tests
  Rust en el toolchain fijado por el proyecto.
- Ejecutar E2E con Node 20; documentar qué escenarios son shell-only y cuáles
  requieren un backend Tauri real.
- Resolver o registrar explícitamente las verificaciones manuales de
  sincronización pausada, actividad por teclado, worker PDF y mediciones de
  memoria/rendimiento de la capa de texto.
- Fijar la política de esquema: compatibilidad, copia de seguridad previa a
  cambios críticos, recuperación ante fallo y pruebas de actualización desde
  las versiones soportadas.
- Definir estructura común de errores de dominio y traducción IPC → mensaje
  accionable, comenzando por nuevas funciones en vez de migrar todos los
  comandos en bloque.
- Registrar fixtures pequeñas y anonimizadas para tests de formatos, watcher,
  migraciones y E2E.

**Cierre:** se puede comprobar en CI el estado base; las excepciones están
documentadas y ninguna migración se modifica retroactivamente.

### Hito 1 — Contratos compartidos de documento y formato

**Objetivo:** permitir sumar formatos sin filtrar detalles del PDF a biblioteca,
sesión o componentes comunes.

- Definir registro explícito de formatos: extensiones, capacidades, apertura,
  cierre, estado serializable versionado y vista/editor.
- Adaptar PDF como implementación de referencia sin cambiar su UX.
- Separar metadatos comunes de biblioteca del estado propio del formato. No
  migrar a una tabla genérica `files` hasta que el mapeo de identidad,
  sincronización, relaciones y compatibilidad esté probado.
- Centralizar extensión/validación del lado UI; mantener validación autorizada
  de rutas y tipos en Rust.
- Definir una versión y política de lectura/migración para `view_state`.
- Añadir tests de contrato del registro y de restauración/hibernación del
  estado PDF.

**Cierre:** el PDF mantiene sus flujos existentes; un formato sin módulo no se
presenta como compatible y un `view_state` inválido no provoca pérdida
silenciosa de datos.

### Hito 2 — Proyectos: entidad, creación y conversión

**Objetivo:** implementar el primer flujo nuevo de negocio del diseño
(pantallas 36–43).

1. Resolver el modelo de pertenencia: proyecto y raíz física separados; entradas
   del proyecto pueden referir documentos de biblioteca o archivos relativos
   todavía no indexados; salidas compiladas separadas de fuentes.
2. Diseñar migración aditiva para proyecto, configuración, entradas/orden y
   salidas; añadir pruebas de base vacía, base actual, rollback transaccional y
   datos preexistentes.
3. Añadir casos de uso Rust y comandos IPC para crear, leer, actualizar,
   convertir y desconvertir proyectos. Verificar que la conversión conserva ruta,
   watcher y archivos.
4. Validar todas las rutas relativas bajo la raíz del proyecto; rechazar
   traversal, symlinks que escapen del límite, colisiones y salidas fuente
   accidentales.
5. Implementar los diálogos de proyecto nuevo y conversión: nombre, ubicación,
   plantilla, documento principal, recursos/salidas, sincronización y exclusión
   de temporales.
6. Implementar árbol y panel resumen, documento principal, roles, orden,
   inclusión, patrones de exclusión y salidas recientes.
7. Añadir ajustes de proyecto General, Documentos y orden, Vista previa,
   Exportación, Sincronización y Avanzado según sus reglas estén definidas.

**Cierre:** crear, reiniciar y restaurar un proyecto; convertir ida y vuelta una
carpeta sincronizada sin mover ni duplicar archivos; persistir principal/orden;
excluir temporales y salidas; demostrarlo en tema claro y oscuro.

### Hito 3 — Modelo de sesión y flujos compartidos de biblioteca

**Objetivo:** completar la navegación de biblioteca y preparar lectura/edición
multiformato.

- Refinar la sesión para modo enfoque, restauración de pestañas, estado de
edición/sin guardar y grupo dividido; definir ciclo de vida común que respete
hibernación.
- Añadir vista/proyecto en la navegación sin reemplazar carpetas ni categorías.
- Completar búsqueda de biblioteca: filtros por formato/categoría/proyecto,
  orden y estado sin resultados; mantener búsqueda dentro del PDF como flujo
  distinto.
- Completar menú contextual, acciones de archivo, teclado y drag-and-drop
  diseñados, con acciones no destructivas y confirmaciones.
- Reforzar watcher: rutas normalizadas, debounce, eventos propios, correlación
  de rename, reintentos, cancelación/progreso y documentos ausentes.
- Definir comportamiento si un documento cambia o desaparece mientras está
  abierto.

**Cierre:** los recorridos de biblioteca, proyecto, papelera, búsqueda y sesión
no crean duplicados ni pierden estado; conflictos externos son visibles y
recuperables.

### Hito 4 — Markdown: primer formato editable

**Objetivo:** completar un flujo de edición que valide guardado, conflictos y
contratos antes de replicarlos en Typst/LaTeX.

- Admitir `.md` de forma segura en frontend, Rust, diálogo, apertura externa y
  watcher; respetar límites de tamaño y permisos.
- Implementar editor con CodeMirror 6, vista previa Markdown/KaTeX e índice por
  encabezados.
- Persistir cursor/scroll y modo Fuente / Resultado / Dividida por documento.
- Implementar guardado automático con debounce, estado limpio/modificado/error,
  cierres pendientes y protección frente a escrituras propias del watcher.
- Detectar cambios externos por identidad/versión de archivo; mostrar conflicto
  con acciones conservar local, usar externa o revisar diferencia.
- Añadir undo/redo por documento, barra de estado, enlaces relativos e
  inserción/validación/visualización de enlaces.
- Integrar notas generales y enlaces del documento con el modelo compartido sin
  obligar a Markdown a usar estructuras PDF.

**Cierre:** abrir, editar, guardar, cerrar/reabrir y resolver conflicto sin perder
contenido; pruebas de archivo grande, Unicode, enlaces rotos y error de escritura.

### Hito 5 — Compilación local: Typst y LaTeX

**Objetivo:** compilar proyectos de forma segura y predecible, sin que la UI
ejecute procesos arbitrarios.

- Crear adaptadores backend separados para detectar motores, versiones,
  invocar compilación y cancelar/proporcionar progreso.
- Definir una allowlist de ejecutables/argumentos y límites de tiempo, memoria,
  concurrencia, rutas de trabajo y archivos de salida. No interpolar contenido
  de usuario en comandos shell.
- Resolver `#include`, `#import`, `![[enlaces]]` y recursos únicamente dentro
  de la raíz permitida.
- Emitir diagnósticos estructurados enlazados a archivo/línea y distinguir
  motor no instalado, advertencias, error de compilación y cancelación.
- Conservar la última salida válida si una compilación falla.
- Conectar perfiles Borrador / Entrega final / Solo texto y `salidas/` excluida
  de fuentes.
- Añadir compilación manual primero; habilitar compilar al guardar solo tras
  establecer debounce, cancelación y evitar ejecuciones simultáneas.
- Solicitar consentimiento antes de instalar motores o resolver dependencias
  por red; mantener compilación local/offline cuando sea posible.

**Cierre:** pruebas de éxito/error/cancelación/motor ausente, rutas maliciosas,
compilación concurrente y última salida preservada; ejecutar Typst y LaTeX en
los SO objetivo con motores realmente instalados.

### Hito 6 — EPUB y lectura multiformato

**Objetivo:** incorporar lectura EPUB sin modelarla como páginas PDF.

- Implementar apertura, validación de contenedor/recursos y extracción segura.
- Navegar por capítulos e índice discreto en el margen, sin panel fijo ni vista
  dividida según el diseño.
- Guardar posición CFI, tamaño de texto, tema de lectura y progreso por libro.
- Integrar pestañas, búsqueda disponible, marcas/notas y selección según
  capacidades explícitas del módulo.
- Probar EPUBs con índice faltante, enlaces internos, contenido extenso, fuentes
  locales, caracteres Unicode, archivo dañado y recursos potencialmente
  inseguros.

**Cierre:** abrir/leer/restaurar EPUB con biblioteca y sesión compartidas; el
ajuste de apariencia del libro se distingue del tema general de la aplicación.

### Hito 7 — Anotaciones, notas y conexiones

**Objetivo:** completar el flujo de anotación/guardado entre formatos.

- Definir modelo común de anotaciones: bookmark, resaltado/subrayado, rango,
  color, nota, destino y ancla específica de formato.
- Añadir resolución/estado de ancla perdida, navegación a ubicación y búsqueda
  por anotación.
- Implementar política explícita de persistencia: PDF incrustado, copia o solo
  datos Ioun según la decisión del usuario y las capacidades del formato.
- Exportar anotaciones en Markdown y JSON; no introducir escrituras destructivas
  sobre archivos originales sin confirmación y copia segura.
- Añadir enlaces bidireccionales/backlinks y conexiones entre notas como
  capacidad aparte del árbol de proyecto; decidir indexación y deduplicación.
- Revalidar anotaciones al mover, renombrar o reemplazar un archivo.

**Cierre:** crear, editar, exportar, restaurar y navegar anotaciones en cada
formato compatible; las anclas obsoletas se indican y nunca desaparecen
silenciosamente.

### Hito 8 — Exportación, importación y ciclo de vida de datos

**Objetivo:** que biblioteca, proyectos y metadatos sean portables y recuperables.

- Extender el formato de backup/exportación con versión, manifiesto, proyectos,
  relaciones, preferencias seleccionadas y anotaciones.
- Ofrecer modos merge/replace con vista previa, colisiones, remapeo de
  identificadores y conteo veraz; conservar la implementación y salvaguardas que
  ya existen para la biblioteca.
- Definir backup/restauración de SQLite y archivos generados, incluyendo
  recuperación tras interrupción y validación de integridad.
- Permitir exportar un proyecto con inclusión/exclusión explícitas, perfiles y
  salidas, sin incluir secretos ni rutas privadas accidentalmente.
- Documentar qué se copia y qué queda referenciado en el disco.

**Cierre:** restaurar un backup en una base limpia y fusionar una exportación con
colisiones sin duplicar ni perder relaciones; pruebas de archivos incompletos y
versiones incompatibles.

### Hito 9 — Apariencia, preferencias por formato y accesibilidad

**Objetivo:** cubrir los flujos de apariencia y valores por formato con
consistencia entre pantallas.

- Centralizar tokens semánticos de color, tipografía, espaciado, estados y
  componentes; comprobar el diseño claro/oscuro completo.
- Separar tema de aplicación, tema de lectura EPUB, papel/fondo PDF y tema del
  editor.
- Añadir valores por formato con precedencia documentada: predeterminado global,
  tipo de documento y excepción por documento.
- Completar controles de densidad, layout, paneles, indicadores, barras y atajos
  diseñados, evitando ajustes duplicados.
- Revisar teclado, foco, contraste, nombres accesibles, lectores de pantalla y
  escalado de texto; acordar qué contenido PDF puede exponerse semánticamente.
- Incorporar localización mediante mensajes y formatos de fecha/número, no
  cadenas construidas manualmente.

**Cierre:** paridad visual para estados representativos de los 16 flujos, pruebas
de accesibilidad automatizadas más revisión manual con teclado/lector y
verificación de persistencia/prioridad de ajustes.

### Hito 10 — Seguridad, rendimiento y robustez

**Objetivo:** cerrar las condiciones para distribuir documentos y proyectos
locales de forma fiable.

- Revisar capacidades/permisos de Tauri y el registro de archivos permitidos;
  mantener acceso mínimo y autorización en cada operación sensible.
- Aplicar límites y sanitización a rutas, ZIP/EPUB, importaciones, logs,
  diagnósticos y compiladores.
- No registrar texto de documentos ni rutas completas en diagnóstico por
  defecto; ofrecer exportación de diagnóstico con revisión/consentimiento.
- Completar política de errores `IounError`, logs estructurados y recuperación
  transaccional.
- Medir PDFs grandes, capa de texto, hibernación, aperturas repetidas,
  bibliotecas con miles de entradas, proyectos grandes y compilaciones.
- Revisar puntos pendientes de TECH_DEBT.md según métricas: paginación IPC,
  rutas normalizadas en Windows, `count_pages` con carga completa, importaciones
  grandes y coste de rangos.
- Añadir análisis de dependencias, licencias y vulnerabilidades a CI.

**Cierre:** no hay rutas de escape de proyecto ni ejecución no autorizada; los
presupuestos de memoria/tiempo están medidos y las pruebas de regresión cubren
fallos/cancelación/cierre inesperado.

### Hito 11 — Referencia, soporte y distribución 1.0

**Objetivo:** entregar una aplicación instalable y mantenible, no solo el árbol
de pantallas.

- Completar guía de usuario para biblioteca, proyectos, edición, anotaciones,
  compilación, exportación, privacidad y recuperación.
- Completar guía de desarrollo, contribución, arquitectura y política de
  migraciones.
- Crear instaladores reproducibles para macOS, Windows y Linux; asociar formatos
  compatibles y apertura por doble clic.
- Configurar firma/notarización y releases; separar secretos de CI y documentar
  requisitos por plataforma.
- Probar instalación limpia, actualización desde versiones previas, apertura de
  archivos por asociación y desinstalación sin borrar datos del usuario.
- Definir compatibilidad de datos, canales de actualización, soporte y notas de
  versión.

**Cierre 1.0:** flujos críticos completos y documentados; migraciones compatibles;
validación automatizada verde en plataformas soportadas; accesibilidad y
rendimiento aceptados; instaladores firmados y política de soporte publicada.

## 4. Los 16 flujos del diseño y sus hitos

| Flujo | Situación actual | Hitos principales |
| --- | --- | --- |
| Biblioteca | Funcional: carpetas, categorías, papelera y sincronización; faltan filtros y robustez | 0, 3, 8, 10 |
| Búsqueda | Búsqueda en PDF existente; búsqueda global pendiente | 3, 6, 7 |
| Proyectos | Sin modelo ni UI; especificado en detalle | 2, 5, 8 |
| Sesión | Pestañas y hibernación existentes; enfoque/split/restauración incompletos | 1, 3, 4, 6 |
| Lectura PDF | Visor operativo; validación y accesibilidad pendientes | 0, 1, 7, 9, 10 |
| Anotación y guardado | Marcadores/comentarios PDF; política y modelo común pendientes | 4, 7, 8 |
| Conexiones y notas | Notas/comentarios básicos; enlaces/backlinks pendientes | 4, 7 |
| Markdown | No funcional de extremo a extremo | 1, 4, 7 |
| Compilación | Sin adaptadores Typst/LaTeX | 2, 5, 10 |
| EPUB | No funcional de extremo a extremo | 1, 6, 7 |
| Exportación | Import/export de biblioteca existente; proyecto y formatos pendientes | 2, 7, 8 |
| Datos | SQLite local y migraciones; backup/política N-1/N-2 pendientes | 0, 2, 8, 10 |
| Apariencia | Tema claro/oscuro y ajustes actuales; paridad completa pendiente | 9 |
| Valores por formato | Ajustes actuales sobre todo globales/PDF | 1, 6, 9 |
| Seguridad | Tauri y guardas locales; revisión completa y compiladores por hacer | 0, 5, 8, 10 |
| Referencia | README/deuda/arquitectura presentes; documentación de usuario incompleta | todos, cierre en 11 |

El estado de cada flujo se debe actualizar cuando una entrega queda aceptada; no
marcarlo completo solo porque exista un componente o una extensión reconocida.

## 5. Política de calidad por cambio

Seleccionar la validación pertinente de esta lista, escalando a la suite completa
cuando el cambio cruce límites de arquitectura:

- **Frontend:** `npm run typecheck`, `npm run check`, `npm run lint`, `npm test`,
  `npm run build`.
- **Rust:** `cargo fmt --check --manifest-path src-tauri/Cargo.toml`,
  `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`,
  `cargo test --manifest-path src-tauri/Cargo.toml --lib`.
- **E2E:** `npm run test:e2e` para recorridos visibles; añadir pruebas con backend
  Tauri real para biblioteca, migraciones y diálogos.
- **Multiplataforma:** build Tauri en macOS, Windows y Linux; validación manual
  en hardware para permisos, asociación, fuentes, watcher y motores externos.
- **Diseño:** verificar paridad claro/oscuro, foco/teclado, estados vacíos,
  carga, error y resolución, sin replicar todas las combinaciones en E2E si se
  cubren por componentes y tokens.

Cada bug corregido debe tener una prueba que falle antes de la corrección cuando
sea viable. No añadir pruebas que solo repitan constantes o detalles internos.

## 6. Fuera del camino crítico

No bloquear la primera versión completa en: sincronización en nube, colaboración,
grafo visual, automatizaciones complejas, tags inline, Pandoc universal o
servicios remotos. Son decisiones posteriores a la validación del núcleo local,
su privacidad, exportación y modelo de soporte. Si se incorporan, requieren
alcance y criterios propios.
