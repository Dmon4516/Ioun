# Arquitectura de Ioun

**Baseline V5/1.0:** el workspace de producto y los contratos visuales vigentes
son los de [`Ioun_Design_System_and_Rules.md`](./Ioun_Design_System_and_Rules.md).
Los requisitos ejecutables están en [`requisitos-v1.md`](./requisitos-v1.md).

Esta guía convierte el diseño de producto V5 (**60 secciones: 30 claras + 30
oscuras**, **147 pantallas canónicas / 294 frames**) en límites técnicos que se
puedan implementar por partes.
Es una arquitectura objetivo: no implica que esas pantallas o formatos ya estén
implementados.

El orden y la versión de cada entrega los define el [plan maestro](plan-desarrollo.md);
esta guía define límites técnicos y no debe usarse como roadmap paralelo.

## Decisión base

Ioun seguirá siendo un **monolito modular de escritorio**: Svelte y Rust se
comunican por IPC de Tauri; SQLite y el sistema de archivos son locales. No se
introducen servicios remotos ni un sistema de plugins dinámicos para añadir
formatos.

Las funcionalidades se organizan por flujo de producto. Cada formato implementa
un contrato pequeño para conectarse a la biblioteca, las sesiones y las
herramientas comunes, pero conserva su propio estado y comportamiento. La
estructura se migra gradualmente: mover código existente sin cambiar su
comportamiento no es un objetivo por sí mismo.

## Límites del producto

- **Espacios:** workspace unificado con **múltiples espacios configurables**
  (`spaces`) que comparten el inventario único `documents` sin duplicar archivos
  en disco. Cada espacio define opcionalmente su propia organización, módulos
  activos, *Ambiente* y preferencias de formato; los ajustes pueden configurarse
  de forma general o por espacio con precedencia determinista
  `Documento > Formato (override de espacio) > Espacio > Formato (general) > Global`.
- **Configuración inicial simulada (`V5-31`):** vista previa interactiva pura,
  desacoplada de `ioun.db`, que permite simular en vivo vistas, formas/apariencias,
  múltiples espacios, modo `Enfoque` y módulos opt-in no bloqueantes antes de
  persistir la elección del usuario.
- **Biblioteca:** identidad e inclusión de documentos, carpetas sincronizadas,
  categorías, papelera e importación.
- **Proyectos:** agrupación de trabajo y sus vínculos con documentos. Un proyecto
  no es una carpeta del sistema ni reemplaza los espacios, carpetas, categorías o
  referencias sincronizadas existentes. El flujo de producto extraído está en
  [features/projects.md](features/projects.md).
- **Sesiones:** pestañas, documento activo, modo **`Enfoque` (`⇧⌘F`)**, paneles
  y disposición en pantalla dividida, con contexto opcional por espacio. Las
  sesiones no interpretan el estado interno de cada formato.
- **Formatos:** apertura, edición o lectura, progreso y capacidades específicas.
  PDF, EPUB, Markdown, Typst y LaTeX usan el mismo espacio de biblioteca, no una
  colección de visores independientes.
- **Anotaciones, búsqueda, exportación y ajustes:** flujos compartidos con
  adaptadores por formato cuando el comportamiento o almacenamiento difieran.
  El modelo unificado `annotations` absorbe y migra `bookmarks` y `comments`
  sin pérdida (`ADR-008`).

## Estructura objetivo

Crear o mover cada directorio cuando se trabaje en su primer flujo; no hacer una
reescritura masiva para alcanzar este árbol.

```text
src/
  app/                         Arranque, ventana, onboarding simulado y composición
  features/
    spaces/                    Espacios múltiples, selector Biblioteca y config por espacio
    library/                   Biblioteca, carpetas y papelera
    projects/                  Proyectos y vínculos con documentos
    sessions/                  Pestañas, modo Enfoque y pantalla dividida
    annotations/                Herramientas y organización de anotaciones
    search/                    Búsqueda en biblioteca y documentos
    editor/                    Fuente, resultado, guardado y conflictos
    export/                    Exportación e importación de datos
    settings/                  Preferencias de aplicación
  formats/
    contract.ts                Contrato de integración en frontend
    registry.ts                Registro explícito de formatos disponibles
    pdf/                       Visor, renderizado y estado PDF
    epub/                      Navegación y posición EPUB
    markdown/                  Edición, vista previa e índice
    typst/                     Edición, compilación y diagnósticos
    latex/                     Edición, motor opcional y diagnósticos
  shared/
    components/                Componentes sin reglas de negocio
    design-system/             Tokens, temas e iconos
    platform/tauri/            IPC, eventos y APIs de plataforma
    state/                     Estado transversal, solo si tiene varios dueños

src-tauri/src/
  commands/                    Adaptadores IPC: validar entrada y delegar
  application/                 Casos de uso y coordinación de transacciones
  domain/                      Reglas y tipos de biblioteca, proyecto y sesión
  infrastructure/
    persistence/               SQLite, repositorios y migraciones
    filesystem/                Archivos, permisos y vigilancia
    compiler/                  Detección y ejecución de motores locales
  formats/
    pdf/                       Operaciones y límites específicos de PDF
    epub/
    markdown/
    typst/
    latex/
```

### Cómo se mapea al código actual

La estructura actual ya contiene límites útiles: `src/lib/pdf` y
`src/components/Viewer` concentran el lector PDF; `src/lib/modules` es el primer
registro de vistas; `src/lib/tauri` agrupa llamadas IPC; y
`src-tauri/src/commands`, `src-tauri/src/db` y `src-tauri/migrations` separan
comandos, datos y evolución del esquema.

Se conservan esos límites mientras funcionen. Al ampliar una capacidad, se
mueve solo el código implicado a su módulo de destino, se dejan fachadas o
adaptadores temporales para los consumidores y se elimina compatibilidad antigua
en un cambio posterior, con pruebas.

## Contratos e invariantes

### Formatos

El registro debe ser explícito y seguro por defecto: reconocer una extensión no
significa que el formato ya pueda abrirse, editarse o compilarse. La admisión de
archivos en Rust sigue siendo la autoridad para las operaciones de archivos; la
validación del frontend solo mejora la experiencia de usuario. El contrato cubre
los 5 formatos objetivo: `pdf`, `epub`, `markdown`, `typst` y `latex` (este
último debe añadirse a `DocumentKind`).

Cada módulo declara un identificador estable, extensiones admitidas, capacidades
(leer, editar, anotar, buscar, compilar y dividir vista) y la vista o editor que
implementa. Las capacidades opcionales no se simulan: un motor ausente, un
formato solo de lectura o una acción no disponible deben mostrarse como tales.
El contrato no debe convertirse en una interfaz genérica para operaciones que
solo usa un formato.

Los campos comunes de un documento incluyen identidad, ruta, título, formato y
metadatos de biblioteca. La posición específica —página PDF, CFI EPUB o cursor
del editor— pertenece al módulo. Su serialización debe tener versión para poder
migrarla sin invalidar los documentos existentes.

### Proyectos, espacios, biblioteca y sesiones

Los proyectos y los espacios se modelan como entidades propias (`projects` y
`spaces`) compartiendo el inventario único `documents` sin duplicar archivos en
disco. No se reutiliza `folders` ni se sobrecarga `category_id` para
representarlos. El versionado SQLite se gobierna exclusivamente mediante
**`sqlx::migrate!` (`0014+`)**, con copia de seguridad automática de `ioun.db`
antes de aplicar migraciones pendientes, guarda `DbSchemaTooNew` ante downgrade y
`export_version` independiente en exportaciones/ZIP (`ADR-001`). Cada migración
es aditiva, conserva las bases existentes y se añade únicamente junto a su
primer consumidor (`D4`).

La sesión común gestiona ciclo de vida, pestañas, modo `Enfoque`, contexto de
espacio y distribución. Cada módulo aporta y restaura solo su estado
serializable; así el ciclo de hibernación no depende de PDF ni de otro formato
concreto.

### Edición, compilación y datos locales

El guardado distingue cambios propios de cambios externos, conserva errores
visibles y permite resolver conflictos sin descartar silenciosamente el trabajo
local. Para Typst y LaTeX, la compilación es un adaptador local: se comprueba la
disponibilidad del motor, se devuelven diagnósticos tipados y se conserva la
última salida válida si una compilación falla. Descargar dependencias requiere
permiso explícito; no se añade tráfico de red implícito.

El formato decide dónde se guardan las anotaciones. Las opciones del diseño
(incrustarlas en el PDF, guardar una copia o conservarlas solo en Ioun) deben
pasar por una política de almacenamiento explícita y exportable, no por una
escritura incidental desde un componente visual.

## Reglas de dependencias

1. Los componentes presentan estado y emiten acciones; no ejecutan SQL ni llaman
   directamente a comandos Rust.
2. Los casos de uso de frontend coordinan stores y APIs tipadas; las funciones
   de dominio no dependen de Svelte, Tauri ni del DOM.
3. Los comandos Tauri validan la entrada y delegan en casos de uso. Las consultas
   SQLite y las operaciones de archivos viven en infraestructura.
4. Los módulos de formato dependen de contratos compartidos; biblioteca,
   proyectos y sesión no importan internals de otro formato.
5. El estado específico del formato se versiona y se valida al cargar. Los
   errores se conservan como errores tipados/accionables, no como valores vacíos
   que aparenten éxito.
6. La apariencia (tema claro/oscuro) usa tokens semánticos compartidos (8
   colecciones activas, 149 variables, Motion v2). El tema de la aplicación, la
   configuración general o por espacio y el aspecto propio del contenido (como
   el papel del PDF) son ajustes distintos.

## Contrato de superficies

- Los límites entre planos de chrome son separadores estructurales:
  `1px solid var(--border)`, sin `box-shadow` (`showShadowBehindNode: false`).
- Las superficies elevadas (barras flotantes `44 px`, menús, popovers, modales,
  toasts) usan `--shadow` o `--shadow-lg`, mantienen `1px solid var(--border)` y
  proyectan la elevación detrás del nodo (`showShadowBehindNode: true`).
- Las páginas/documentos usan `--shadow-page` como elevación/3; no reutilizan
  sombras de menú/modal.
- `--border-strong` (`#8A94A6` claro / `#596375` oscuro) es exclusivo de fondos
  donde `--border` pierde contraste, como fotos o `--surface-paper-warm`
  (`#F7F3E9` claro / `#1D1B17` oscuro); no es una línea decorativa ni reemplaza
  el hairline por defecto.
- La barra flotante única (`44 px`, radio `22 px`) admite divisores verticales
  discretos entre grupos funcionales (como en `V5-142`) y un único acento
  activo de formato.
- El QA debe comprobar el mismo contrato en claro y oscuro. El inventario visual
  se mantiene centralizado en el sistema de diseño y no como overrides locales
  ad hoc en componentes.

## Orden de implementación ratificado

1. Estabilizar la base, errores (`IounError`), migraciones `sqlx` (`0014+` con
   copia pre-migración y `DbSchemaTooNew`) y base del modelo `spaces`; definir
   el contrato de formatos (incluyendo `latex`) y conservar PDF como referencia.
2. Completar EPUB y Markdown, en ese orden según el plan maestro, como flujos
   verticales de biblioteca, lectura/edición, selector de espacios, modo
   `Enfoque (⇧⌘F)` y restauración de estado.
3. Añadir anotaciones compartidas (`annotations` absorbiendo `bookmarks` y
   `comments`), política de guardado/exportación por formato (`ADR-016`) y
   precedencia flexible general o por espacio.
4. Añadir compilación local Typst/LaTeX para documentos individuales bajo una
   raíz autorizada; todavía sin configuración de proyecto.
5. Completar sesiones por espacio, configuración inicial con simulador en vivo
   (`V5-31`), datos, accesibilidad, robustez y distribución para v1.0.
6. En v1.1, añadir proyectos, temas, vista dividida y su integración con
   compilación/exportación, manteniendo proyecto separado de espacio, carpeta y
   categoría. Los módulos opt-in no bloqueantes (Vida lectora, inteligencia
   local, LAN) se activan tras sus propios gates de seguridad y producto.

Cada paso se entrega como flujo completo, no como una pantalla aislada: modelo,
migración cuando aplique, caso de uso, interfaz, estados de error y pruebas.
Las 147 pantallas canónicas de V5 sirven como cobertura de flujos y
transiciones; no requieren una implementación independiente por cada frame.

## Pruebas que protegen la estructura

- Unitarias para reglas de dominio, estado de sesión y serialización versionada.
- Pruebas de contrato por formato: registro, capacidades, apertura/cierre y
  restauración de estado.
- Pruebas Rust de migración desde la base de datos actual y de integridad de
  relaciones de proyecto.
- Pruebas de componentes para transiciones de guardado, conflicto y motor no
  disponible.
- E2E para recorridos principales de biblioteca, proyecto, edición y lectura;
  verificar temas claro y oscuro en estados representativos, no duplicar toda la
  suite por cada pantalla.
