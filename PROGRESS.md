# PROGRESS — Bitácora viva de progreso

Registro conciso por fase de estado real, verificaciones ejecutadas, esfuerzo real y pendientes abiertos. Sustituye a dashboards ficticios: solo contiene datos verificados y marcadores explícitos cuando algo aún no se ha medido.

**Referencias:** [`docs/plan-desarrollo.md`](./docs/plan-desarrollo.md), [`docs/estimacion.md`](./docs/estimacion.md), [`docs/riesgos.md`](./docs/riesgos.md) y [`TECH_DEBT.md`](./TECH_DEBT.md).

---

## Resumen de fases

| Fase | Versión | Estado | Línea base V4 (días-persona) | Esfuerzo real | Notas |
|---|---|---|---:|---:|---|
| 0 | Línea base, calidad y dirección | **En curso** | 16 | — | Documentación V5 y dirección creándose; A2–A5 manuales pendientes |
| 1 | `v0.2.0` Estabilización y cimientos | Pendiente | 16 | — | Siguiente migración: `0014_path_normalized.sql` + backup + `DbSchemaTooNew` |
| 2 | `v0.3.0` Multiformato I (EPUB + MD + Biblioteca) | Pendiente | 85 | — | Requiere spike EPUB (`ADR-009`) antes de implementar |
| 3 | `v0.4.0` Anotaciones, guardado y exportación | Pendiente | 38 | — | `annotations` absorbe `bookmarks`/`comments` (`ADR-008`) |
| 4 | `v0.5.0` Compilación local (Typst y LaTeX) | Pendiente | 42 | — | Allowlist, límites, sin interpolación en shell |
| 5 | `v0.6.0` Sesiones, macOS, impresión y `V5-31` | Pendiente | 24 | — | Incluye simulador en vivo (`D10`) y `canPrint` |
| 6 | `v0.7.0` Datos, backup y actualizaciones | Pendiente | 18 | — | `Export v5` independiente de `sqlx::migrate!` |
| 7 | `v1.0.0` Validación y salida | Pendiente | 16,5 | — | Beta 3–5 personas, seguridad, accesibilidad, firma |
| 8 | `v1.1.0` Proyectos, temas, vista dividida y feed | Pendiente | 46 | — | `Export v6`, `docs/features/projects.md` |

---

## Fase 0 — Línea base, calidad y dirección

**Fecha de corte documental:** 2026-12-28 · **Versión del código:** `v0.1.0`

### Completado / en curso en Fase 0
- Baseline V5 consolidado en `docs/plan-desarrollo.md`, `docs/requisitos-v1.md`, `docs/Ioun_Design_System_and_Rules.md`, `docs/cambios-v4-a-v5.md` y `docs/architecture.md`.
- `src/styles/tokens.css` actualizado con base V5 (`--bar-height: 44px`, `--bar-radius: 22px`, `--border-strong`, `--paper-warm: #1d1b17` en oscuro, `--accent-text: #005fc7` en claro, Motion v2 y `--text-secondary: #555d68` en claro).
- Documentos de dirección, calidad, seguridad y operación creados (`migraciones.md`, `decisiones-abiertas.md`, `control-de-cambios.md`, `backlog.md`, `riesgos.md`, `estimacion.md`, `PROGRESS.md`, `continuidad.md`, `validacion-usuarios.md`, `testing-strategy.md`, `SECURITY.md`, `PRIVACY.md`).

### Verificación automatizada (Fase 0)

> **[ACTUALIZAR AL CERRAR VALIDACIÓN DE FASE 0]** — Sustituir los marcadores siguientes por las cifras exactas de la ejecución real antes de cerrar el Hito 0:

| Comprobación | Comando | Resultado exacto | Fecha / commit |
|---|---|---|---|
| Frontend completo (`tsc`, `svelte-check`, `eslint`, `vitest`, `vite build`) | `npm run validate` | `[PENDIENTE: pegar resumen real — p. ej. X archivos / Y tests OK]` | `[PENDIENTE]` |
| Auditoría WCAG AA de tokens | `npx vitest run src/styles/tokens.test.ts` | `[PENDIENTE: pares verificados / ratio mínimo real]` | `[PENDIENTE]` |
| Backend Rust (formato, clippy, tests unitarios) | `cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test --all` | `[PENDIENTE: X tests passed / 0 failed]` | `[PENDIENTE]` |
| Migraciones N-1 / N-2 (`sqlx`) | `cd src-tauri && cargo test --test migrations_smoke` | `[PENDIENTE: escenarios verificados / OK]` | `[PENDIENTE]` |
| Smoke E2E Playwright (Chromium) | `npm run test:e2e` | `[PENDIENTE: X/Y tests passed — anotar si Chromium local quedó instalado]` | `[PENDIENTE]` |

### Pendientes manuales explícitos de Fase 0
- **Capa de texto — Serie A2–A5 ([`docs/protocolo-capa-texto.md`](./docs/protocolo-capa-texto.md)):** **pendiente de medición manual dentro de `npm run tauri:dev`** (WKWebView en macOS / WebKitGTK en Linux). A1 (alineación ≤ 1 px) ya está en verde; faltan:
  - `A2`: coste por página (`TextLayer build`).
  - `A3`: apertura en frío.
  - `A4`: RSS del árbol de procesos (`get_process_rss`) en ≥ 200 páginas.
  - `A5`: estabilidad en 10 ciclos de scroll con hibernación.
  - *Nota:* si `A2` o `A5` resultan en rojo, se revertirá el valor por defecto `textLayerEnabled`.
- **Verificaciones manuales heredadas ([`TECH_DEBT.md`](./TECH_DEBT.md)):** actividad por teclado frente a `inactiveTimeoutSec` y alta de carpeta sincronizada con sync pausado.
- **Workstream Figma pendiente (`474:35216`, `510:7556`):** renombrar *Lectura serena* → `Enfoque`, desduplicar `⌥⌘C` → `⇧⌘L`, añadir `⌃⌘1–9`, vincular `app/version`, ampliar `V5-31` con el simulador en vivo, alinear Board 07 (`ADR-001`–`ADR-016`) y Board 08 (`sqlx::migrate!`).
- **Fixtures anonimizados** en `tests/fixtures/` para formatos, watcher y migraciones.
- **Recalibración V5** de rangos en [`docs/estimacion.md`](./docs/estimacion.md) y decisión `DA-02` / `DA-06`.

### Tendencia de defectos y regresiones
*(Sin releases externas aún. Registrar aquí por release/fase los defectos escapados, regresiones detectadas y post-mortems breves cuando haya datos reales.)*

---

## Plantilla para cierre de fase

```markdown
## Fase X — vY.Z.W Nombre
- **Esfuerzo real (días-persona):** ... (vs rango O / P / Pes)
- **Verificación:** validate / cargo test / migrations_smoke / e2e / claro-oscuro
- **ADRs creados o revisados:** ADR-NNN
- **Riesgos actualizados:** R-NN
- **Hilos abiertos para la siguiente fase:** ...
```
