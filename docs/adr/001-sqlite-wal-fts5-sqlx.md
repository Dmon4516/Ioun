# ADR-001: SQLite local-first (`WAL + FTS5`) y migraciones `sqlx::migrate!` (`0014+`)

## Metadatos

| Campo | Valor |
|---|---|
| **ID** | ADR-001 |
| **Estado** | Aceptado |
| **Fecha** | 2026-12-28 |
| **Alcance** | Persistencia local, migraciones, integridad y respaldos |
| **Referencias** | [`src-tauri/src/db/mod.rs`](../../src-tauri/src/db/mod.rs), [`src-tauri/migrations/`](../../src-tauri/migrations/), [`Ioun_Design_System_and_Rules.md` §8](../Ioun_Design_System_and_Rules.md), [`plan-desarrollo.md`](../plan-desarrollo.md) |

## Contexto

Ioun es una aplicación de escritorio local-first cuya biblioteca, organización, anotaciones y sesiones viven en `ioun.db`. El código actual (`v0.1.0`) ya usa `sqlx::migrate!("./migrations")` (`0001`–`0013`) con `journal_mode = WAL`, `foreign_keys = ON`, `synchronous = NORMAL` y `busy_timeout = 5 s`. Se necesita una única fuente de verdad para evolucionar el esquema sin contadores paralelos, proteger los datos antes de migrar y evitar que un binario antiguo abra una base más reciente.

## Decisión

1. **Motor único local-first:** mantener SQLite en modo `WAL` con claves foráneas activas y añadir `FTS5` (`unicode61`) para búsqueda global cuando entre su consumidor en Fase 2.
2. **Única fuente de verdad (`sqlx::migrate!` `0014+`):** las migraciones embebidas en `src-tauri/migrations/` son el único mecanismo de versionado del esquema (sin contadores duales). Cada migración ya aplicada es inmutable.
3. **Copia automática pre-migración:** en Fase 1 (`0014_path_normalized.sql`), antes de ejecutar migraciones pendientes, respaldar `ioun.db` en el directorio de datos conservando las últimas copias.
4. **Guarda `DbSchemaTooNew`:** si la base abierta contiene migraciones superiores a las compiladas en el binario, abortar con un error tipado y accionable sin modificar los datos.
5. **`export_version` independiente:** los paquetes de exportación/backup ZIP versionan su propio formato al margen del número de migración interna.
6. **Migraciones aditivas bajo demanda (`D4`):** ninguna tabla objetivo (`spaces`, `annotations`, `conflicts`, etc.) se añade hasta contar con su primer consumidor real.

## Alternativas consideradas

- **Doble contador manual (`PRAGMA user_version` + `sqlx`):** descartado porque introduce riesgo de desincronización entre dos mecanismos que representan la misma versión.
- **Base remota o embebida NoSQL:** descartada por ir contra el principio local-first, carecer de transacciones relacionales y dificultar los backups atómicos de un solo archivo.

## Consecuencias

- **Positivas:** evolución reproducible y verificable con pruebas N-1/N-2; recuperación segura ante fallos de migración; búsqueda global rápida sin índices externos.
- **Negativas / costes:** no es posible editar migraciones históricas (como las limitaciones conocidas en `0007` y `0009` documentadas en [`TECH_DEBT.md`](../../TECH_DEBT.md)); requiere gestión de rotación de copias locales.
- **Riesgos y mitigación:** un fallo a mitad de migración o un downgrade accidental se mitigan con copia pre-migración, transacciones de migración y la guarda `DbSchemaTooNew`.

## Trigger de revisión

Reevaluar si se produce corrupción recurrente en WAL bajo almacenamiento de red/nube, si una plataforma destino no soporta FTS5 en SQLite embebido o si el tamaño de biblioteca degrada consultas pese a paginación e índices.
