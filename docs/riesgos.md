# Registro de riesgos

Registro vivo de riesgos del proyecto Ioun. Se revisa **mensualmente y al cierre de cada fase** (actualizando estado, trigger y evidencia en [`../PROGRESS.md`](../PROGRESS.md)).

> **Nota:** Las puntuaciones de **Probabilidad (P)** e **Impacto (I)** en escala `1–5` son **estimaciones iniciales cualitativas** de Fase 0, no mediciones estadísticas ni históricas. `Exposición = P × I` (1–25).

**Responsable único:** mantenedor de Ioun (proyecto en solitario).

---

## Matriz inicial de riesgos

| ID | Riesgo | P (1–5) | I (1–5) | Exp. | Trigger observable | Respuesta prevista | Estado |
|---|---|---:|---:|---:|---|---|---|
| `R-01` | **Alcance y capacidad en solitario** — El volumen V5 (147 pantallas, 5 formatos, simulador `V5-31`, múltiples espacios) supera lo sostenible para una sola persona. | 4 | 5 | 20 | Dos hitos consecutivos se desvían por encima de su rango probable en [`estimacion.md`](./estimacion.md). | Recortar o diferir módulos no bloqueantes (suites opt-in / post-`v1.1`) mediante [`control-de-cambios.md`](./control-de-cambios.md); nunca comprometer fechas supuestas ni sacrificar calidad de datos. | Activo |
| `R-02` | **Motor EPUB inadecuado** — Ninguna opción cumple a la vez soporte offline total, anclajes CFI fiables, peso contenido y licencia compatible. | 3 | 4 | 12 | El spike al inicio de Fase 2 (`D3`, `ADR-009`) falla en alguno de los cuatro criterios con EPUB reales (sin índice, Unicode, recursos inseguros). | Comparar motor propio sobre contenedor OPF frente a `epub.js` empaquetado mediante ADR antes de construir la UI; si es necesario, acotar v1.0 a un subconjunto estable bien documentado. | Vigilar |
| `R-03` | **Superficie de ataque de compiladores Typst/LaTeX** — Procesos externos, paquetes descargados o directivas `#include`/`\input` permiten acceso fuera de la raíz autorizada o bloqueo de recursos. | 3 | 5 | 15 | Cualquier prueba de escape de ruta, argumento inyectado o proceso descontrolado logra leer/escribir fuera del directorio autorizado o agotar memoria/CPU. | Allowlist de ejecutables y argumentos, cero interpolación en shell, límites de tiempo/memoria, cancelación limpia, descargas solo con permiso explícito y pruebas en macOS/Windows/Linux. Bloquear release si falla el aislamiento. | Vigilar |
| `R-04` | **Migraciones o restauración dañan datos locales** — Una migración `sqlx::migrate!` (`0014+`), un downgrade o una restauración interrumpida corrompe `ioun.db` o pierde organización (antecedente: `0007`/`0009`). | 2 | 5 | 10 | Falla un test N-1/N-2, `PRAGMA foreign_key_check`, una restauración interrumpida o el downgrade no devuelve `DbSchemaTooNew`. | Inmutabilidad de migraciones, copia automática pre-migración de `ioun.db`, guarda `DbSchemaTooNew`, `export_version` independiente, transacciones atómicas y restauración merge/replace probada ([`migraciones.md`](./migraciones.md)). | Mitigando |
| `R-05` | **Dependencia crítica comprometida o incompatible** — Cambios en `pdfjs-dist` (`4.10.38` fijada), `sqlx`, `tauri`, `lopdf`, `notify` o futuro editor CodeMirror 6 rompen APIs o introducen vulnerabilidades. | 3 | 4 | 12 | Aviso de seguridad, abandono del mantenedor o regresión en `npm run validate` / `cargo test` / protocolo de capa de texto al actualizar. | Fijar versiones sensibles, auditar dependencias y licencias en CI (Fase 7), repetir mediciones A1–A5 al cambiar `pdfjs-dist` y aislar librerías externas detrás de adaptadores (`FormatModule`). | Vigilar |
| `R-06` | **Validación de demanda insuficiente** — Se invierten meses en flujos complejos (p. ej. múltiples espacios o vida lectora) que no resuelven el problema prioritario de lectores reales. | 3 | 4 | 12 | Las entrevistas o la beta de 3–5 personas ([`validacion-usuarios.md`](./validacion-usuarios.md)) contradicen las hipótesis principales o no muestran uso sostenido. | Ejecutar dogfooding desde Fase 2 y beta cualitativa antes de `v1.0`; ajustar o diferir alcance en lugar de añadir funciones sin evidencia. | Vigilar |
| `R-07` | **Continuidad de una sola persona** — Pausa larga o cambio de equipo dificulta retomar el desarrollo o publicar una corrección de seguridad. | 3 | 3 | 9 | No se puede levantar el entorno, validar ni preparar una release siguiendo únicamente [`continuidad.md`](./continuidad.md) y `docs/adr/`. | Mantener `continuidad.md`, ADRs, `PROGRESS.md` y `TECH_DEBT.md` al día al cierre de cada fase, sin secretos en el repositorio y con CI reproducible en 3 SO. | Mitigando |
| `R-08` | **Degradación de calidad o accesibilidad** — Regresiones silenciosas en contraste WCAG AA, foco/teclado, lector de pantalla (hoy la capa de texto lleva `aria-hidden="true"`), paridad claro/oscuro o worker de pdf.js. | 3 | 3 | 9 | Fallo escapado tras release, contraste `< 4,5:1` en texto normal, barrera de teclado/lector reportada o worker sin cargar en app real. | CI obligatorio (`validate`, `cargo test`, `e2e`), auditoría de tokens AA (`tokens.test.ts`), mediciones A2–A5 pendientes antes de cerrar Fase 0, pruebas manuales claro/oscuro y `ACCESSIBILITY.md` factual antes de `v1.0`. | Activo |

## Riesgos técnicos menores ya trazados (en `TECH_DEBT.md`)

- `lopdf::Document::load` carga PDFs enteros en memoria al contar páginas (mitigación actual: tope `512 MB`; archivos mayores entran con `pages = 0`).
- Escaneo completo en Windows en `read_pdf_range` / `is_registered_document` por `REPLACE(path, char(92), '/')` (se cierra con `0014_path_normalized.sql`).
- `list_documents` sin paginación ni refresco incremental (aceptable en bibliotecas pequeñas; revisar cuando supere varios miles de entradas).

## Cadencia de revisión

- **Mensual:** comprobar si algún trigger se ha activado y recalificar P/I solo si hay nueva evidencia.
- **Al cierre de fase:** revisar riesgos vinculados a la fase siguiente (por ejemplo, `R-02` antes de Fase 2, `R-03` antes de Fase 4, `R-04` antes de Fase 6).
- **Si un incidente ocurre:** redactar un post-mortem breve (qué pasó, causa raíz, corrección y prueba añadida) en [`../PROGRESS.md`](../PROGRESS.md).
