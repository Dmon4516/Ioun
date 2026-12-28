# Política de seguridad (borrador factual `v0.1.0`)

Este documento refleja **únicamente** las medidas de seguridad verificadas en el código actual (`v0.1.0`), además de los límites conocidos que deben cerrarse antes de `v1.0.0`. No constituye una auditoría externa ni una garantía para uso con archivos hostiles no confiables.

---

## 1. Alcance y modelo local-first

- Ioun `v0.1.0` es una aplicación de escritorio **local-first**: no tiene cuentas, servidores propios, telemetría ni funciones de red activas para documentos del usuario.
- Solo admite archivos PDF locales registrados explícitamente por el usuario en su biblioteca (`documents`).
- La compilación local Typst/LaTeX, la lectura EPUB/Markdown, la traducción y la sincronización LAN **no están implementadas** en `v0.1.0`.

## 2. Controles verificados en `v0.1.0`

### 2.1 Política de seguridad de contenido (CSP)

Configurada en [`src-tauri/tauri.conf.json`](./src-tauri/tauri.conf.json):

```json
{
  "default-src": "'self'",
  "script-src": "'self' 'wasm-unsafe-eval'",
  "style-src": "'self' 'unsafe-inline'",
  "img-src": "'self' data: blob: asset: http://asset.localhost ioun-pdf: http://ioun-pdf.localhost",
  "font-src": "'self' data:",
  "connect-src": "'self' ipc: http://ipc.localhost ioun-pdf: http://ioun-pdf.localhost",
  "worker-src": "'self' blob:",
  "object-src": "'none'",
  "base-uri": "'self'",
  "form-action": "'self'",
  "frame-ancestors": "'none'"
}
```

### 2.2 Capacidades mínimas de Tauri

La ventana `"main"` declara únicamente los permisos necesarios en [`src-tauri/capabilities/default.json`](./src-tauri/capabilities/default.json):

- `core:default`
- `core:window:allow-start-dragging`
- `os:default`
- `dialog:default`
- `dialog:allow-confirm`

Las dependencias sin uso (`plugin-fs`, `plugin-opener`, `plugin-sql` y `plugin-updater`) fueron retiradas de `package.json` y `Cargo.toml`. El comando de diagnóstico `get_process_rss` está compilado exclusivamente bajo `#[cfg(debug_assertions)]` y **no existe** en builds de producción.

### 2.3 Guardia `403` del protocolo `ioun-pdf://` e IPC por rangos

- En [`src-tauri/src/pdf_protocol.rs`](./src-tauri/src/pdf_protocol.rs):
  - Solo acepta `OPTIONS`, `GET` y `HEAD` (otros métodos devuelven `405 Method Not Allowed`).
  - Comprueba coincidencia exacta contra `documents WHERE in_library = 1` (en Windows unifica `\` y `/`).
  - Archivos no registrados, documentos retirados (`in_library = 0`) y rutas con `..` (traversal) reciben **`403 Forbidden`** sin exponer contenido. Cubierto por pruebas unitarias en el propio módulo.
  - Limita el cuerpo de una respuesta `GET` sin `Range` a **`64 MB`** (`MAX_RESPONSE_BODY_BYTES`, devolviendo `413 Payload Too Large` con `Accept-Ranges: bytes`).
  - Verifica que la ruta apunte a un archivo regular antes de leer bytes.
- En [`src-tauri/src/commands/documents.rs`](./src-tauri/src/commands/documents.rs):
  - `pdf_file_length` y `read_pdf_range` repiten la verificación `is_registered_document` (`in_library = 1`).
  - `read_pdf_range` rechaza rangos vacíos, invertidos o mayores a **`16 MB`** (`MAX_PDF_RANGE_BYTES`).
  - El conteo de páginas con `lopdf` tiene un tope de **`512 MB`** (`MAX_PDF_BYTES_FOR_COUNT`).
- En [`src-tauri/src/commands/library.rs`](./src-tauri/src/commands/library.rs):
  - `validate_imported_pdf_path` exige extensión `.pdf`, archivo regular y firma binaria `%PDF-` (primeros 5 bytes).

## 3. Límites conocidos antes de `v1.0.0`

- **Cabecera CORS en `ioun-pdf://`:** actualmente `add_cors_headers` responde `Access-Control-Allow-Origin: *` para que el XHR del webview pueda leer rangos; revisar si es posible restringir al origen del webview en Fase 7.
- **Migraciones y downgrade:** la copia automática pre-migración de `ioun.db` y la guarda `DbSchemaTooNew` aún no están implementadas (entran con `0014_path_normalized.sql`, Fase 1). Ver [`docs/migraciones.md`](./docs/migraciones.md).
- **Normalización de rutas en Windows:** `is_registered_document` usa `REPLACE(path, char(92), '/')` sin índice (impacto de rendimiento, no de acceso; se resuelve con `0014`).
- **Compiladores y nuevos formatos:** antes de introducir EPUB (Fase 2) o Typst/LaTeX (Fase 4), se aplicarán las mitigaciones del [threat model](./docs/testing-strategy.md#4-primer-threat-model).
- **Distribución y actualizaciones:** en `v0.1.0` no hay binarios firmados/notarizados ni actualizador automático (Fases 6–7).
- **Auditoría de dependencias y licencias:** automatizar en CI antes de `v1.0.0`.

## 4. Reporte privado de vulnerabilidades

Si encuentras un problema de seguridad, **no abras un issue público** con detalles explotables.

- **Canal actual (pre-`v1.0.0`):** mientras no se publique un correo dedicado en la primera distribución externa, utiliza el mecanismo privado de *Security Advisories* del repositorio (si está habilitado) o contacta directamente por canal privado con el mantenedor antes de divulgar públicamente.
- **Qué incluir:** versión (`0.1.0`), sistema operativo, pasos mínimos de reproducción y el impacto observado (sin adjuntar documentos privados reales).
- **Expectativa realista:** Ioun es un proyecto en solitario; no hay SLA contractual de respuesta en `v0.1.0`, pero los reportes que afecten a acceso a disco, pérdida de datos o ejecución de código se priorizan sobre cualquier nueva funcionalidad.
