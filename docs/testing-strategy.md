# Estrategia de pruebas y primer threat model

Define qué pruebas existen en `v0.1.0`, cuáles se incorporan en cada fase, la **matriz visual del contrato de planos y elevación (`D8` / `RNF-05`)** y el **primer threat model** de Ioun.

**Referencias:** [`plan-desarrollo.md`](./plan-desarrollo.md), [`requisitos-v1.md`](./requisitos-v1.md), [`migraciones.md`](./migraciones.md), [`protocolo-capa-texto.md`](./protocolo-capa-texto.md) y [`../TECH_DEBT.md`](../TECH_DEBT.md).

---

## 1. Mapa de pruebas

| Capa | Herramienta / ubicación | Qué cubre hoy (`v0.1.0`) y qué se añade | Ejecución |
|---|---|---|---|
| **Unit frontend** | Vitest (`src/lib/**/*.test.ts`) | Utilidades puras (`colors`, `format`, `pageWindow`, `thumbGrid`, `dnd.utils`, `documentView`, `id`), stores (`documents`, `library`, `sync`, `tabs`, `viewer`, `settingsValidation`), `rangeTransport` con PDF real parseado, `loader`, `documentState`, `copySelection`, `closeHandler`, `marqueeObserver`. | `npm test` / `npm run validate` |
| **Componentes Svelte** | Vitest + Testing Library (`src/components/**/*.test.ts`) | Hoy: `PageSlot`, `ThumbPanel`, `OutlinePanel`, `TrashPanel`, más `focusTrap`. **Pendiente (`TECH_DEBT.md`):** `FileRow`, `FolderNode`, `FileTree` y `Viewer`. | `npm test` |
| **Auditoría WCAG AA de tokens** | Vitest (`src/styles/tokens.test.ts`, incorporación Fase 0) | Verifica contraste `>= 4,5:1` en pares de texto normal claro/oscuro sobre `--bg-content`, `--bg-app`, `--bg-card`, etc. (p. ej. `--text-secondary: #555d68` claro y `--accent-text: #005fc7` claro). | `npx vitest run src/styles/tokens.test.ts` |
| **Unit Rust** | `cargo test --all` en `src-tauri/` | Protocolo `ioun-pdf://` (`403` no registrado, `in_library = 0`, traversal `..`, rangos `206`, `HEAD`, tope `64 MB` → `413`), rangos IPC (`16 MB`), sync con árbol temporal, papelera y restauración de subárboles, renombros, export/import v1–v4, validación de extensiones PDF. | `cd src-tauri && cargo test --all` |
| **Integración SQLite N-1 / N-2** | `cargo test --test migrations_smoke` (`src-tauri/tests/migrations_smoke.rs`, objetivo Fase 0/1) | Migración desde vacío (`0 → N`), `N-1 → N`, `N-2 → N`, idempotencia, `PRAGMA foreign_key_check` y, desde `0014+`, copia pre-migración + guarda `DbSchemaTooNew`. | `cd src-tauri && cargo test --test migrations_smoke` |
| **E2E web (smoke)** | Playwright Chromium (`e2e/smoke.spec.ts`) | Arranque del shell sin errores inesperados de consola, aplicación de `data-theme` antes del primer pintado y chunk de `pdf.js` servido con HTTP `200`. **Límite actual:** no levanta backend Tauri ni verifica aún el worker real con un PDF abierto. | `npm run test:e2e` |
| **Fixtures anonimizados** | `tests/fixtures/` (incorporación Fase 0) | PDFs/EPUBs/MD/Typst/LaTeX sintéticos o anonimizados (sin contenido de terceros con derechos) y bases SQLite de versiones previas para watcher, formatos y migraciones. | Usados por Vitest / Rust |
| **Mediciones manuales** | `npm run tauri:dev` ([`protocolo-capa-texto.md`](./protocolo-capa-texto.md)) | Serie **A2–A5** de capa de texto (coste, apertura en frío, RSS del árbol con `get_process_rss` y estabilidad tras scroll/hibernación), actividad por teclado frente a `inactiveTimeoutSec`, sync pausado y paridad visual claro/oscuro. | Manual por fase |

> **Criterio de métricas (`DA-06`):** no se imponen cuotas fijas de cobertura ni SLAs arbitrarios sin línea base. Las tendencias se anotan en [`../PROGRESS.md`](../PROGRESS.md).

## 2. Criterios manuales de salida por fase

Antes de cerrar cualquier fase con UI o flujos nuevos:
- Recorrer el flujo completo en **tema claro y oscuro** (estados vacío, carga, error, ausencia/conflicto).
- Verificar navegación por teclado, foco visible y ausencia de trampas de foco rotas.
- Confirmar reducción de movimiento (`prefers-reduced-motion: reduce`).
- Comprobar que los atajos coinciden con la tabla maestra (`⌘,`, `⇧⌘F`, `⇧⌘R`, `⇧⌘H`, `⌥⌘C`, `⇧⌘L`, `⌘1–9`, `⌃⌘1–9`) sin conflictos en macOS.
- Verificar la matriz visual de planos y elevación de §3.

## 3. Matriz visual del contrato de planos y elevación (`D8` / `RNF-05`)

Valores actuales de referencia en [`../src/styles/tokens.css`](../src/styles/tokens.css): `--border` (`rgba(20,24,29,0.09)` claro / `rgba(255,255,255,0.085)` oscuro), `--border-strong` (`#8a94a6` claro / `#596375` oscuro), `--surface-paper-warm` (`#f7f3e9` claro / `#1d1b17` oscuro), `--shadow`, `--shadow-lg` y `--shadow-page`.

| Tipo de superficie | Ejemplos | Borde (1 px) | Sombra / elevación | `showShadowBehindNode` (Figma) | Qué evitar |
|---|---|---|---|---|---|
| **Separador / plano acoplado** | Barra lateral, panel inspector acoplado, consola tonal de Typst/LaTeX, divisores internos | `1px solid var(--border)` (o contraste tonal entre planos) | **Ninguna** | `false` | Sombra detrás del nodo o bordes de color laterales/superiores |
| **Barra flotante única (`44 px`)** | Cápsula adaptativa `V5-142` (radio `22 px`, divisores verticales discretos) | `1px solid var(--border)` neutro tenue | Elevación suave `--shadow` | `true` | Barras apiladas de 2 niveles, bordes de color de formato o > 8–9 controles |
| **Superficie elevada** | Menús, popovers, tarjetas flotantes, `SearchPopup`, toasts, modales | `1px solid var(--border)` | `--shadow` (menús/tarjetas/popovers) o `--shadow-lg` (modales) | `true` | Usar `--shadow-page` o prescindir de borde en superficies translúcidas |
| **Documento / página** | Hoja PDF, página EPUB paginada/hojas Markdown | Sin borde duro salvo necesidad de contraste | `--shadow-page` | `true` | Sombra pesada de modal (`--shadow-lg`) o línea fuerte innecesaria |
| **Superficie difícil (foto o papel cálido)** | Controles, indicadores o bordes sobre fotografía o `--surface-paper-warm` (`#1d1b17` oscuro) | `1px solid var(--border-strong)` **solo** si `--border` desaparece | Según el tipo de elemento (plano: no; elevado: sí) | `false` si plano / `true` si elevado | Usar `--border-strong` de forma indiscriminada en paneles estándar |

## 4. Primer threat model

Análisis inicial proporcional al producto local-first. Se revisará especialmente al entrar en Fase 2 (EPUB), Fase 4 (compiladores) y Fase 6 (actualizaciones).

| Activo / superficie | Amenazas principales | Controles actuales (`v0.1.0`) o previstos | Brecha / acción pendiente |
|---|---|---|---|
| **Documentos locales (PDF ahora; EPUB/MD después)** | Archivos malformados o maliciosos (bomba ZIP en EPUB, XSS/scripts en HTML/SVG embebido, PDFs gigantes que agotan RAM). | Validación de extensión + firma `%PDF-` (`validate_imported_pdf_path`); `lopdf` limitado a `512 MB`; CSP estricta (`object-src 'none'`); rangos `read_pdf_range` limitados a `16 MB`. | En Fase 2: sanitizar HTML/CSS/SVG de EPUB, límites de descompresión ZIP y bloqueo de `zip-slip`. |
| **Base de datos SQLite (`ioun.db`)** | Corrupción por migración o downgrade, pérdida de datos en restauración, inyección SQL. | Consultas parametrizadas con `sqlx`; `foreign_keys = ON`; transacciones por raíz/papelera/import; migraciones inmutables. | En Fase 1 (`0014+`): copia automática pre-migración y guarda `DbSchemaTooNew`. En Fase 6: pruebas de restauración interrumpida. |
| **Protocolo `ioun-pdf://` e IPC de rangos** | Lectura arbitraria de archivos del disco, path traversal (`..`), agotamiento de memoria por petición completa. | Coincidencia exacta contra `documents WHERE in_library = 1` (403 si no está registrado o si lleva `..`); tope `64 MB` (`413`) en `GET` sin `Range`; `HEAD` sin cuerpo; `get_process_rss` solo en `debug_assertions`. | Revisar `Access-Control-Allow-Origin: *` en `pdf_protocol.rs` antes de `v1.0`; añadir columna `path_normalized` indexada para Windows (`0014`). |
| **Futuros compiladores Typst/LaTeX (Fase 4)** | Ejecución arbitraria de comandos, escape de directorio vía `#include`/`\input`/shell-escape, DoS por bucle infinito o memoria, descarga de paquetes no verificada. | *(Aún no implementado en `v0.1.0`.)* | Allowlist de ejecutables y argumentos, cero interpolación en shell, desactivar `--shell-escape`, resolución estricta dentro de la raíz autorizada, límites de tiempo/memoria y consentimiento explícito de descarga. Bloquear release si falla aislamiento. |
| **Dependencias y cadena de suministro** | Vulnerabilidades en crates Rust o paquetes npm, cambios de comportamiento al actualizar `pdfjs-dist`. | `pdfjs-dist` fijado en `4.10.38`; plugins Tauri huérfanos eliminados; capacidades mínimas en `default.json`; CI ejecuta lint/tests/clippy. | Fase 7: añadir auditoría automatizada de dependencias y licencias (`cargo audit`/`deny`, `npm audit`) y `docs/licencias.md`. |
| **Actualizaciones y distribución (Fases 6–7)** | Binario alterado en tránsito, actualización a versión incompatible o downgrade destructivo. | *(Aún no hay updater en `v0.1.0`.)* | Canal estable con firma verificada, consentimiento de descarga, copia pre-migración y guarda `DbSchemaTooNew`. |
| **Futuras salidas de red opt-in** | Exfiltración accidental de texto de usuario hacia proveedores de traducción, metadatos o LAN. | *(Sin red en `v0.1.0`.)* | `ConsentGate` obligatorio antes de cualquier envío y `egress_log` sin contenido extraído; emparejamiento explícito y revocación en LAN. |
