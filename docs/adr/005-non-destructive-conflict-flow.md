# ADR-005: Flujo de conflictos no destructivo y ventana de deshacer de `10 s`

## Metadatos

| Campo | Valor |
|---|---|
| **ID** | ADR-005 |
| **Estado** | Aceptado |
| **Fecha** | 2026-12-28 |
| **Alcance** | Integridad de archivos, edición fuente, recuperación ante errores |
| **Referencias** | [`Ioun_Design_System_and_Rules.md` §7.1 y §10](../Ioun_Design_System_and_Rules.md), [`plan-desarrollo.md`](../plan-desarrollo.md) (`D5`), `V5-23` |

## Contexto

Cuando Ioun incorpore edición local (Markdown, Typst, LaTeX, metadatos y sidecars), un archivo abierto puede cambiar o borrarse fuera de la app (otra herramienta, Git, sincronización en nube). Sobrescribir en silencio destruye el trabajo del usuario o el cambio externo. Además, las distintas versiones del diseño arrastraban tiempos de deshacer inconsistentes.

## Decisión

Adoptar una **máquina de estados de conflicto no destructiva** (`Clean`, `Dirty`, `Saving`, `Conflict`, `Missing`) respaldada por la tabla `conflicts` (añadida en Fase 2 con su primer consumidor):

1. **Bloqueo suave de `⌘S` en `Conflict`:** mientras haya un conflicto sin resolver, `⌘S` nunca sobrescribe el archivo; re-enfoca el banner (detent horizontal sutil `±3 px`) y muestra el indicador persistente incluso tras reiniciar.
2. **Inspección y 3 salidas explícitas:** vista `diff` (`Lado a lado / Unificado / Solo cambios`) y tres acciones claras: *Conservar mi versión*, *Usar versión del disco* y *Guardar como copia* (`_copia_<timestamp>`).
3. **Respaldo obligatorio:** antes de sobrescribir o descartar, guardar una copia verificada en `app_data/conflicts/<doc_id>_<ts>.*` y comprobar el guardado mediante *read-back* de hash.
4. **Constante única de deshacer:** `UNDO_WINDOW_MS = 10000` (`10 s`) unificada en código y diseño (`D5`).

## Alternativas consideradas

- **Último en escribir gana (LWW silencioso):** descartado por incumplir el principio de que Ioun nunca sobrescribe datos del usuario sin aviso.
- **Fusión automática de 3 vías para texto:** descartada para v1.0 porque puede corromper código LaTeX/Typst o sintaxis Markdown; un `diff` manual con respaldo es más seguro y predecible.

## Consecuencias

- **Positivas:** cero pérdida silenciosa tanto de cambios locales como externos; recuperación auditable desde `app_data/conflicts/`; experiencia coherente entre editor, watcher y papelera.
- **Negativas / costes:** requiere almacenamiento adicional para copias de respaldo (con política de limpieza eventual) y pruebas rigurosas de reemplazo atómico y symlinks (`T1–T18`).
- **Riesgos y mitigación:** errores `EACCES` o borrado externo conservan el buffer en memoria y abren el flujo de recuperación (`V5-33`, `V5-135`).

## Trigger de revisión

Reevaluar si se reportan falsos conflictos frecuentes con editores concretos o servicios de sincronización, o si una fase futura incorpora fusión asistida/coedición concurrente.
