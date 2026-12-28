# ADR-011: Vigilancia de archivos con `notify`, debounce `250 ms` y filtros

## Metadatos

| Campo | Valor |
|---|---|
| **ID** | ADR-011 |
| **Estado** | Aceptado |
| **Fecha** | 2026-12-28 |
| **Alcance** | Sistema de archivos, sincronización de carpetas, detección externa |
| **Referencias** | [`src-tauri/src/fs_watcher.rs`](../../src-tauri/src/fs_watcher.rs), [`src-tauri/Cargo.toml`](../../src-tauri/Cargo.toml), [`plan-desarrollo.md`](../plan-desarrollo.md) (Fase 1) |

## Contexto

Ioun observa recursivamente las raíces de carpetas vinculadas (`kind = 'synced'`) y de forma no recursiva los directorios de documentos sueltos. En `v0.1.0`, `fs_watcher.rs` ya emplea `notify = "8.2.0"` con filtrado de `Metadata`/`Access`, emparejamiento de renombrados y resincronización acotada (`sync_roots_containing`), pero usa un debounce fijo de `200 ms` y no filtra sistemáticamente archivos temporales de editores externos. Con Markdown, Typst y LaTeX, los guardados atómicos y temporales generan ráfagas intensas.

## Decisión

1. **Mantener `notify` (backend nativo multiplataforma):** observar mediante `RecommendedWatcher` desacoplado del runtime de Tokio con un canal `mpsc`.
2. **Estandarizar debounce en `250 ms` (configurable):** subir el agrupado de ráfagas desde los `200 ms` actuales a `250 ms` en Fase 1 para absorber mejor los reemplazos atómicos (`tmp` → `rename`) y guardados consecutivos rápidos (`T1`, `T3`, `T8`).
3. **Filtro explícito de temporales:** ignorar archivos efímeros típicos de editores y compiladores (`.swp`, `~`, `.tmp` y auxiliares transitorios equivalentes), además de eventos de solo acceso/metadatos.
4. **Robustez de rutas (Fase 1):** añadir rutas canónicas (guarda anti-ciclo para symlinks, `T9`), normalización Unicode, correlación de renombrados y deduplicación por hash de contenido cuando corresponda.

## Alternativas consideradas

- **Polling periódico exclusivo:** descartado por consumo de CPU/batería y latencia alta en bibliotecas grandes, aunque puede mantenerse como respaldo puntual de conciliación.
- **Debouncers de terceros sobre `notify`:** descartado de momento porque el bucle propio en Tokio permite correlacionar renombrados y respetar la pausa persistente de sincronización.

## Consecuencias

- **Positivas:** menor ruido de CPU e I/O durante compilaciones y sincronizaciones (ej. iCloud Drive); detección fiable de conflictos reales sin falsos avisos.
- **Negativas / costes:** requiere mantener pruebas específicas por SO (especialmente `rename` en Windows y eventos repetidos en macOS/Linux).
- **Riesgos y mitigación:** si `fs_watcher` falla al iniciar, emite `watcher-init-failed` sin bloquear la apertura de `ioun.db`; los reintentos y la lista de documentos ausentes cubren desconexiones temporales de unidades.

## Trigger de revisión

Reevaluar si se observan tormentas de eventos persistentes en servicios de nube o pérdida de eventos (*missed events*) en Windows/Linux con bibliotecas de miles de archivos.
