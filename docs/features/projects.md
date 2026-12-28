# Diseño funcional: Proyectos

Especificación extraída del diseño de producto, pantallas 36–43 del PDF
`PDFShock_PDF_4.pdf`. El flujo está planificado para v1.1.0 según el
[plan maestro](../plan-desarrollo.md); esta guía describe el objetivo de producto
y no afirma que ya esté implementado.

## Propósito

Un proyecto agrupa archivos relacionados bajo una carpeta raíz y añade una
estructura de trabajo encima: documento principal, orden y rol de archivos,
recursos, perfil de exportación y salidas generadas. Debe convivir con la
biblioteca y las carpetas sincronizadas.

Un proyecto no debe mover ni modificar sus archivos al crearse o al convertir
una carpeta sincronizada. La carpeta del disco sigue siendo la fuente de verdad
para los archivos; Ioun guarda la configuración del proyecto.

## Recorrido principal

### Crear un proyecto

Desde **Añadir carpeta a la biblioteca**, la persona puede elegir **Proyecto**
en vez de una carpeta normal o sincronizada.

El diálogo de creación incluye:

- Nombre y ubicación en disco.
- Plantilla: vacío, Typst · Tesis, Markdown · Apuntes o LaTeX · Artículo.
- Documento principal: nombre editable, con `main.typ` sugerido cuando se
  detecta un archivo principal.
- Opciones para crear `recursos/` y `salidas/`.
- Opción para sincronizar cambios externos.
- Opción para ignorar temporales, por defecto `.aux`, `.log`, `.DS_Store` y
  copias de seguridad.

Las exportaciones van a `salidas/` y no vuelven a incorporarse como documentos
fuente sincronizados. El proyecto se puede convertir de nuevo en una carpeta
normal.

### Convertir una carpeta sincronizada

La acción **Convertir en proyecto** conserva la ruta, los archivos y la
sincronización existente; no mueve ni copia el contenido. El diálogo permite
elegir un documento principal entre los archivos detectados. En el ejemplo se
detectan tres archivos `.typ` y un `.bib`; la selección y el orden se pueden
cambiar después.

Opciones del diálogo:

- Compilar al guardar.
- Incluir los PDF existentes de la carpeta como salidas.

La conversión es reversible. Debe conservar la configuración de vigilancia de la
carpeta y evitar que archivos de salida o temporales entren en el conjunto de
fuentes.

### Trabajar desde el proyecto

La vista principal del proyecto tiene:

- **Árbol del proyecto** en la navegación lateral: documento principal,
  capítulos, recursos, salidas y bibliografía.
- **Resumen** con cantidad de documentos, documento principal, estado/fecha de
  la última compilación y última salida válida.
- **Acciones** para compilar, abrir el documento principal y exportar el
  proyecto.
- **Estructura y orden de compilación** con posición, ruta, rol e inclusión de
  cada entrada.
- **Salidas recientes**, con nombre, tamaño o número de páginas, fecha y acción
  para abrirlas.

Los estados visibles de referencia incluyen compilación correcta, última salida
válida y biblioteca actualizada. Los detalles de progreso, error y diagnóstico
se completan junto al flujo general de compilación, no se inventan en la vista
del proyecto.

### Ajustar documentos y orden

La sección **Documentos y orden** permite:

- Elegir el documento principal.
- Ordenar archivos e indicar su rol: principal, incluido, excluido o
  bibliografía.
- Activar o excluir entradas de la compilación/exportación.
- Resolver `#include`, `#import` y `![[enlaces]]` dentro del límite del proyecto.
- Definir patrones excluidos, con ejemplos `*.aux`, `*.log`, `.DS_Store` y
  `salidas/`.
- Elegir un perfil de exportación: **Borrador**, **Entrega final** o **Solo
  texto**.

El diseño también muestra apartados de ajustes para **General**, **Vista
previa**, **Exportación**, **Sincronización** y **Avanzado**; sus controles
concretos quedan pendientes de la definición de esos flujos.

## Modelo de producto recomendado

Mantener por separado:

1. **Carpeta raíz:** ruta física, fuente de sincronización y permisos.
2. **Proyecto:** identidad, nombre, documento principal, plantilla y opciones de
   compilación/exportación.
3. **Entradas del proyecto:** referencias a archivos, orden, rol e inclusión.
4. **Salidas:** artefactos generados, asociados a su proyecto y distinguibles
   de los documentos fuente.

No usar categorías para expresar pertenencia a un proyecto ni reutilizar
`folders.kind` como sustituto del proyecto. Antes de la migración de base de
datos, decidir si cada entrada del proyecto referencia un `DocumentRecord` de
la biblioteca o puede ser solo un archivo del árbol del proyecto. En ambos
casos, la ruta relativa debe resolverse bajo la raíz del proyecto y las salidas
excluidas deben permanecer separadas de las fuentes.

## Límites con otros flujos

- **Espacios:** un proyecto puede asociarse a uno o más espacios configurables sin duplicar archivos ni sustituir `spaces`, `folders` ni las categorías. El espacio aporta la vista y configuración por defecto (o heredada de los ajustes generales), mientras que el proyecto mantiene su documento principal, orden, exclusiones y perfiles de exportación.
- **Biblioteca:** sigue gestionando documentos, carpetas sincronizadas,
  categorías y papelera. Crear un proyecto no duplica esas responsabilidades.
- **Formato:** el módulo Typst/LaTeX interpreta compilación y diagnósticos; el
  proyecto aporta entradas, orden, principal y perfil.
- **Sistema de archivos:** vigila cambios externos cuando está activado y filtra
  temporales/salidas según la configuración del proyecto.
- **Sesión:** abrir el proyecto o su documento principal usa las pestañas
  existentes; el proyecto no crea un ciclo de vida de pestañas paralelo.
- **Privacidad:** los archivos permanecen locales. Descargar herramientas o
  dependencias requiere permiso explícito en el flujo de compilación.

## Criterios de aceptación para el primer corte

- Crear un proyecto local persiste y restaura su nombre, raíz y documento
  principal tras reiniciar la aplicación.
- Convertir una carpeta sincronizada conserva su ruta y vigilancia, sin mover ni
  duplicar archivos; la acción inversa la devuelve a carpeta normal.
- El documento principal y el orden/inclusión se pueden cambiar y persisten.
- Los patrones de exclusión impiden tratar temporales y salidas generadas como
  fuentes del proyecto.
- La vista del proyecto distingue la última salida correcta de una compilación
  fallida y permite abrir dicha salida.
- El flujo mantiene paridad de tema claro/oscuro y presenta estados vacíos,
  cargando, sincronizando y error de forma accionable.

## Estado actual del código

El código actual implementa carpetas temporales/sincronizadas y la biblioteca
PDF, pero todavía no tiene entidad, migración, comandos ni vista de proyecto. El
modelo `FolderRecord` no debe ampliarse para representar simultáneamente una
carpeta física y la configuración de compilación. Conviene empezar por el
modelo/migración y casos de uso de creación/conversión, y luego conectar la
vista; no se debe habilitar Typst/LaTeX como formatos funcionales hasta que su
flujo de apertura y compilación esté conectado de extremo a extremo.
