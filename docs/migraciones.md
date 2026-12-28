# Política de migraciones SQLite (`sqlx::migrate!`)

**Ámbito:** esquema local `ioun.db` y su convivencia con las exportaciones versionadas.  
**Estado en v0.1.0:** migraciones `0001`–`0013` aplicadas mediante `sqlx::migrate!("./migrations")` en [`src-tauri/src/db/mod.rs`](../src-tauri/src/db/mod.rs). La copia automática pre-migración y la guarda `DbSchemaTooNew` se incorporan junto a `0014_path_normalized.sql` (Fase 1, `ADR-001`).  
**Referencias:** [`plan-desarrollo.md`](./plan-desarrollo.md) (`D4`, `ADR-001`, `ADR-008`), [`requisitos-v1.md`](./requisitos-v1.md), [`../src-tauri/migrations/README.md`](../src-tauri/migrations/README.md) y [`../TECH_DEBT.md`](../TECH_DEBT.md).

---

## 1. Fuente de verdad única

- **`sqlx::migrate!` (`0014+`) es la única fuente de verdad** del versionado de esquema en SQLite. No se usa un contador paralelo manual (como `PRAGMA user_version`) para decidir qué migraciones se ejecutan ni qué compatibilidad tiene la base.
- Las migraciones viven en `src-tauri/migrations/` con formato `NNNN_descripcion.sql` en orden lexicográfico estricto.
- La configuración de conexión en arranque aplica `foreign_keys = ON`, `journal_mode = WAL`, `synchronous = NORMAL` y `busy_timeout = 5000 ms`.
- **`export_version` es independiente** del número de migración SQLite:
  - En v0.1.0, [`src-tauri/src/commands/library.rs`](../src-tauri/src/commands/library.rs) declara `EXPORT_VERSION = 4` y rechaza archivos con `payload.version > EXPORT_VERSION`.
  - Los cambios futuros de exportación avanzarán `export_version` (`v5` en Fase 6 con anotaciones, sesiones y ajustes por formato; `v6` en v1.1 con proyectos) sin acoplar el formato de intercambio al DDL interno.

## 2. Reglas obligatorias para `0014+`

1. **Inmutabilidad:** nunca editar, renombrar ni reordenar una migración ya aplicada. `sqlx` valida la suma de comprobación de `_sqlx_migrations`; cualquier modificación rompe el arranque en bases existentes.
2. **Regla `D4` (aditivas bajo demanda):** no se crea ninguna tabla, índice ni columna hasta que exista su primer consumidor real en la misma fase o PR.
   - `0014_path_normalized.sql`: columna normalizada e índice para evitar escaneos completos en Windows en `read_pdf_range` / `is_registered_document`.
   - Tablas previstas conforme lleguen sus consumidores: `spaces` y `space_documents` (múltiples espacios compartiendo `documents` sin duplicar archivos), `annotations` (absorbiendo y migrando `bookmarks` y `comments` sin pérdida, `ADR-008`), `sessions`, `custom_themes`, `md_custom_functions`, `conflicts`, `egress_log`, `reading_sessions`, `reading_schedules`, `book_metadata_cache`, `translation_jobs`, `translation_units`, `sync_outbox` y `lan_devices`.
3. **Sin borrados destructivos silenciosos:** una migración no decide por el usuario qué datos conservar cuando existen duplicados o conflictos de organización.
   - Si una restricción nueva choca con datos existentes, se conserva lo más seguro/reciente o se detiene la migración pidiendo confirmación explícita; nunca se descarta en silencio.
4. **Migraciones de datos sin pérdida:** al introducir `annotations` (`ADR-008`), `bookmarks` y `comments` se migran de forma íntegra y verificable por conteo de filas y valores.

## 3. Salvaguardas en el arranque (`0014+`)

### 3.1 Copia automática pre-migración de `ioun.db`

Antes de invocar `sqlx::migrate!("./migrations").run(&pool)`:

1. Si `ioun.db` ya existe y tiene migraciones pendientes respecto al binario actual, crear una copia segura en `app_data_dir` (por ejemplo `backups/ioun-pre-<version_destino>.db` usando backup/copia consistente con WAL cerrado o `VACUUM INTO`).
2. Comprobar que el archivo de respaldo existe y tiene tamaño > 0 antes de alterar la base activa.
3. Si falla la copia, abortar la migración sin tocar `ioun.db` y emitir `db-init-failed` con un mensaje accionable.
4. Retener un número acotado de copias pre-migración recientes para evitar crecimiento indefinido en disco.

### 3.2 Guarda `DbSchemaTooNew` (protección ante downgrade)

Si un usuario abre una base creada por una versión más nueva de Ioun:

1. Comparar la versión máxima registrada en `_sqlx_migrations` contra la versión máxima embebida en el binario actual antes de ejecutar `run(&pool)`.
2. Si la base contiene versiones desconocidas o superiores a las del binario, devolver **`DbSchemaTooNew`** (sin intentar migrar ni modificar `ioun.db`).
3. La interfaz debe mostrar un estado claro indicando que la base pertenece a una versión más reciente y que no se ha modificado ningún dato.

## 4. Pruebas N-1 / N-2 y fixtures

Toda migración nueva debe verificarse antes de cerrar la fase:

- **Desde base vacía (`0 → N`):** aplica todas las migraciones en orden y valida claves foráneas (`PRAGMA foreign_key_check`).
- **Desde N-1 (`N-1 → N`):** parte de una base sembrada con el esquema inmediatamente anterior y datos representativos; verifica conservación exacta de filas, relaciones e índices.
- **Desde N-2 (`N-2 → N`):** verifica saltos de versión como los que experimentan usuarios que no actualizan en cada release.
- **Idempotencia:** ejecutar `run(&pool)` dos veces sobre la misma base no produce errores ni cambios adicionales.
- **Downgrade (`DbSchemaTooNew`):** una base con una versión simulada superior a la embebida falla de forma controlada sin alterar datos.

La suite objetivo vive en `src-tauri/tests/migrations_smoke.rs` (ver [`testing-strategy.md`](./testing-strategy.md)).

## 5. Lecciones aprendidas (`0007` y `0009`)

Dos migraciones históricas previas a esta política eliminan organización del usuario y se mantienen **intactas por inmutabilidad** (registradas en [`../TECH_DEBT.md`](../TECH_DEBT.md)):

| Migración | Qué hizo | Por qué no se edita | Qué regla dejó |
|---|---|---|---|
| `0007_indexes.sql` | Borró carpetas sincronizadas duplicadas por `path` (conservando `created_at ASC, id ASC`) y sus filas en `folder_docs` antes de crear `idx_folders_path_unique`. | Ya aplicada; editarla rompe el checksum de `sqlx` en bases existentes. | Nunca imponer una unicidad borrando filas equivalentes en silencio. Resolver conflictos preservando vínculos o pidiendo confirmación. |
| `0009_folder_docs_unique_doc.sql` | Conservó una única membresía por `doc_id` (`MIN(rowid)`) y eliminó el resto antes de crear `idx_folder_docs_doc_unique`. | Igual motivo: historia inmutable y los vínculos ya borrados no pueden reconstruirse desde el esquema. | Si cambia la cardinalidad de una relación, preservar el estado más relevante para el usuario (uso reciente/última apertura) y documentar la pérdida potencial antes de ejecutar. |

## 6. Checklist al añadir una migración

- [ ] Existe su primer consumidor real en la fase/PR (`D4`).
- [ ] Número correlativo `NNNN_descripcion.sql` y sin tocar archivos anteriores.
- [ ] Probada `0 → N`, `N-1 → N` y `N-2 → N` con datos reales/anonimizados.
- [ ] Verifica `PRAGMA foreign_key_check` tras migrar.
- [ ] No elimina datos ni organización del usuario sin política explícita.
- [ ] Si afecta exportación, actualiza `EXPORT_VERSION` de forma independiente.
- [ ] Si cambia invariantes de esquema, refleja el cambio en un ADR (`docs/adr/`).
