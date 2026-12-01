# Arquitectura de Ioun

Esta guía convierte el diseño de producto actualizado (130 estados, 16 flujos y
paridad entre temas) en límites técnicos que se puedan implementar por partes.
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

- **Biblioteca:** identidad e inclusión de documentos, carpetas sincronizadas,
  categorías, papelera e importación.
- **Proyectos:** agrupación de trabajo y sus vínculos con documentos. Un proyecto
  no es una carpeta del sistema ni reemplaza las carpetas, categorías o
  referencias sincronizadas existentes. El flujo de producto extraído está en
  [features/projects.md](features/projects.md).
- **Sesiones:** pestañas, documento activo, enfoque, paneles y disposición en
  pantalla dividida. Las sesiones no interpretan el estado interno de cada
  formato.
- **Formatos:** apertura, edición o lectura, progreso y capacidades específicas.
  PDF, EPUB, Markdown, Typst y LaTeX usan el mismo espacio de biblioteca, no una
  colección de visores independientes.
- **Anotaciones, búsqueda, exportación y ajustes:** flujos compartidos con
  adaptadores por formato cuando el comportamiento o almacenamiento difieran.

## Estructura objetivo

Crear o mover cada directorio cuando se trabaje en su primer flujo; no hacer una
reescritura masiva para alcanzar este árbol.

```text
src/
  app/                         Arranque, ventana y composición de la aplicación
  features/
    library/                   Biblioteca, carpetas y papelera
    projects/                  Proyectos y vínculos con documentos
    sessions/                  Pestañas, foco y pantalla dividida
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
validación del frontend solo mejora la experiencia de usuario.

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

### Proyectos, biblioteca y sesiones

Los proyectos se modelan como entidades propias con una relación explícita con
documentos. No se reutiliza `folders` ni se sobrecarga `category_id` para
representarlos. Las migraciones nuevas son aditivas, conservan las bases de datos
existentes y tienen pruebas de actualización desde el esquema actual.

La sesión común gestiona ciclo de vida, pestañas, foco y distribución. Cada
módulo aporta y restaura solo su estado serializable; así el ciclo de hibernación
no depende de PDF ni de otro formato concreto.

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
6. La apariencia (tema claro/oscuro) usa tokens semánticos compartidos. El tema
   de la aplicación y el aspecto propio del contenido, como el papel del PDF,
   son ajustes distintos.

## Orden de implementación ratificado

1. Estabilizar la base, errores y migraciones; definir el contrato de formatos
   y conservar PDF como implementación de referencia.
2. Completar EPUB y Markdown, en ese orden según el plan maestro, como flujos
   verticales de biblioteca, lectura/edición y restauración de estado.
3. Añadir anotaciones compartidas y política de guardado/exportación por formato.
4. Añadir compilación local Typst/LaTeX para documentos individuales bajo una
   raíz autorizada; todavía sin configuración de proyecto.
5. Completar sesiones, datos, accesibilidad, robustez y distribución para v1.0.
6. En v1.1, añadir proyectos, temas, vista dividida y su integración con
   compilación/exportación, manteniendo proyecto separado de carpeta y categoría.

Cada paso se entrega como flujo completo, no como una pantalla aislada: modelo,
migración cuando aplique, caso de uso, interfaz, estados de error y pruebas.
Los 130 estados del diseño sirven como cobertura de flujos y transiciones; no
requieren 130 implementaciones independientes.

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
