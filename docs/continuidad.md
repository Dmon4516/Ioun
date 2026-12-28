# Guía de continuidad

Instrucciones prácticas para retomar el desarrollo de Ioun tras una pausa o desde otro equipo. **No incluir nunca secretos, tokens, certificados ni contraseñas en este documento ni en el repositorio.**

**Estado de referencia:** `v0.1.0` · **Referencias:** [`plan-desarrollo.md`](./plan-desarrollo.md), [`architecture.md`](./architecture.md), [`../PROGRESS.md`](../PROGRESS.md) y [`../TECH_DEBT.md`](../TECH_DEBT.md).

---

## 1. Entorno exacto requerido

| Herramienta | Requisito | Verificación rápida |
|---|---|---|
| **Node.js** | `>= 20` (vía `nvm`; desarrollo verificado con Node `23.9.0`; CI fija Node `20`) | `node -v && npm -v` |
| **Rust toolchain** | `stable` en `~/.cargo/bin`, `rust-version = 1.90`, `edition = 2024`, componentes `rustfmt` y `clippy` | `~/.cargo/bin/rustc -V && ~/.cargo/bin/cargo -V` |
| **Playwright Chromium** | Navegador para `npm run test:e2e` (CI ejecuta `--with-deps chromium`) | `npx playwright install chromium` |
| **Dependencias Linux** (solo Ubuntu/Linux) | `libwebkit2gtk-4.1-dev libsoup-3.0-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev` | Ver [`.github/workflows/ci.yml`](../.github/workflows/ci.yml) |

Instalación inicial en un equipo limpio:

```bash
cd /Volumes/DM/Code/Projects/Ioun/Ioun   # o la ruta del clon local
npm ci
npx playwright install chromium
```

> Si en macOS/zsh `cargo` no aparece en `PATH`, exportar `~/.cargo/bin`: `export PATH="$HOME/.cargo/bin:$PATH"`.

## 2. Mapa rápido del código (`v0.1.0`)

```text
src/
  components/        UI Svelte 5 (App, Sidebar, Viewer, Inspector, Toolbar, Settings, Trash, Search, Prototype)
  lib/
    actions/         Acciones DOM (focusTrap, clickOutside, scrollbar, portal)
    modules/         Registro inicial de módulos (solo PDF en v0.1.0)
    pdf/             Carga pdf.js 4.10.38, rangeTransport (16 MB), render, textLayer, caché LRU
    stores/          Estado reactivo (documents, library, tabs, viewer, viewerCommands, settings, sync, trash, ui)
    tauri/           Envolturas de invoke, diálogos y eventos IPC
    utils/           Utilidades puras y pruebas unitarias
  styles/            tokens.css, base.css y styles/components/
e2e/                 smoke.spec.ts (Playwright)
src-tauri/
  migrations/        0001..0013 (+ README.md) — sqlx::migrate!
  src/
    commands/        IPC: documents, library, annotations, categories, settings, trash, diagnostics (solo dev)
    db/              mod.rs (pool SQLite WAL + migrate!), models.rs
    fs_watcher.rs    Vigilancia de carpetas sincronizadas
    pdf_protocol.rs  Protocolo ioun-pdf:// con guardia 403 y tope 64 MB
    lib.rs           Arranque Tauri, ExternalFiles, registro de comandos
  tauri.conf.json    Configuración de ventana, CSP estricta y bundle
  capabilities/      default.json (permisos mínimos de la ventana main)
docs/                Plan maestro, requisitos V5, design system, arquitectura, migraciones, ADRs y gestión
```

## 3. Comandos de trabajo y validación

```bash
# Desarrollo
npm run dev                  # Frontend Vite (http://localhost:1420)
npm run tauri:dev            # App completa Tauri (necesario para probar ioun-pdf:// y A2–A5)

# Validación completa frontend (tsc + svelte-check + eslint + vitest + vite build)
npm run validate

# Validación backend Rust
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --all

# E2E Playwright (solo shell + tema + chunk pdf.js con 200)
npm run test:e2e

# Build de producción (sin firma automática configurada en v0.1.0)
npm run tauri build
```

## 4. Fuentes vivas de diseño (Figma)

Dos tableros activos prevalecen sobre el lienzo V4 protegido (`87:1895`):

| Tablero | Node ID | Contenido |
|---|---|---|
| **`Ioun · V5 · Espacios y Vida Lectora`** | `474:35216` | Canvas activo: 60 secciones (30 claras + 30 oscuras), 147 pantallas canónicas / 294 frames. |
| **`Ioun · Contratos · Sistema y Estados`** | `510:7556` | 10 tableros de contratos: tokens (149 vars), 70 maestros, estados 15×6, flujos, atajos, Editorial-Metro, `ADR-001`–`016`, DDL `sqlx`, `IounError` y glosario. |

Enlaces rápidos de contexto documental:
- Qué está hecho y qué sigue pendiente: [`../PROGRESS.md`](../PROGRESS.md) y [`../TECH_DEBT.md`](../TECH_DEBT.md).
- Decisiones de arquitectura: [`adr/README.md`](./adr/README.md) y [`decisiones-abiertas.md`](./decisiones-abiertas.md).
- Cambios entre V4 y V5: [`cambios-v4-a-v5.md`](./cambios-v4-a-v5.md).

## 5. Cómo retomar el trabajo en 5 pasos

1. Leer [`../PROGRESS.md`](../PROGRESS.md) para ver la fase activa y el último estado verificado.
2. Revisar [`decisiones-abiertas.md`](./decisiones-abiertas.md) y [`riesgos.md`](./riesgos.md) por si hay bloqueos o triggers activos.
3. Confirmar entorno limpio ejecutando `npm run validate` y `cargo test --all` antes de abrir cambios nuevos.
4. Verificar que la tarea cumple la Definition of Ready de [`control-de-cambios.md`](./control-de-cambios.md).
5. Al cerrar una fase, actualizar `PROGRESS.md`, `TECH_DEBT.md` y cualquier ADR o migración afectada.

## 6. Proceso de release (actual y objetivo pre-`v1.0`)

- **Estado en `v0.1.0`:** aún no hay releases públicas firmadas ni actualizador automático. El workflow [`.github/workflows/ci.yml`](../.github/workflows/ci.yml) verifica frontend, backend, E2E y compilación `npm run tauri build` en `ubuntu-latest`, `macos-latest` y `windows-latest`.
- **Antes de distribuir externamente (Fases 6–7, `DA-08`):**
  1. Cerrar respaldo/restauración transaccional y actualizaciones firmadas (Fase 6).
  2. Crear `docs/release-management.md`, `docs/compatibilidad.md`, `docs/licencias.md` y `ACCESSIBILITY.md`.
  3. Configurar firma de código y notarización (macOS) / firma (Windows) mediante secretos de CI fuera del repositorio; verificar costes vigentes antes de comprometer la distribución.
  4. Etiquetar `vX.Y.Z` solo con CI verde en 3 SO, migraciones N-1/N-2 verificadas y pruebas manuales claro/oscuro pasadas.
  5. Mantener siempre una copia de respaldo del entorno de firma y las claves de recuperación **fuera** de Git.
