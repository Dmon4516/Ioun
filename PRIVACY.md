# Política de privacidad (borrador factual `v0.1.0`)

Resumen verificable del tratamiento de datos en Ioun `v0.1.0` y de los principios que regirán las futuras capacidades opcionales.

---

## 1. Principios en `v0.1.0`

- **0 telemetría:** Ioun no incluye analítica, rastreadores, métricas de uso ni envío automático de informes de fallos.
- **0 cuentas:** no existe registro, inicio de sesión ni servidores propios de Ioun.
- **0 descargas remotas ocultas:** la CSP restringe fuentes y scripts al propio paquete (`font-src 'self' data:`, `script-src 'self' 'wasm-unsafe-eval'`).
- **Archivos originales locales:** añadir un PDF a la biblioteca no lo sube a ningún sitio ni lo copia; solo guarda su ruta y metadatos en la base local.

## 2. Qué datos guarda Ioun y dónde

Todo se almacena **exclusivamente en tu equipo**:

| Ubicación | Qué contiene | Finalidad |
|---|---|---|
| `app_data_dir/ioun.db` (SQLite, modo WAL) | Rutas locales de tus PDFs, título, tamaño, páginas, huella SHA-256, carpetas vinculadas/sincronizadas, rutas ignoradas, categorías, marcadores, comentarios, última página/zoom/vista, orden y papelera (snapshots JSON para restauración). | Funcionamiento de la biblioteca, sincronización local con disco y anotaciones. |
| `app_data_dir/settings.json` (`tauri-plugin-store`) | Preferencias de interfaz, tema, colores y ajustes de comportamiento (`settingsVersion: 23`). | Persistir tus ajustes entre sesiones. |
| Estado de ventana (`tauri-plugin-window-state`) | Tamaño y posición de la ventana de escritorio. | Restaurar la ventana al reabrir. |
| `localStorage["ioun-theme"]` (webview) | Solo el valor `"light"` o `"dark"`. | Evitar destello de tema incorrecto antes del primer pintado (`index.html`). |

**Exportación manual:** los comandos de exportación/importación generan o leen un archivo JSON local (`EXPORT_VERSION = 4` en `v0.1.0`) únicamente cuando tú lo invocas.

## 3. Logs y diagnósticos

- Ioun **no registra el contenido de tus documentos**, texto seleccionado, comentarios ni marcadores en logs.
- En caso de error de lectura, escritura o vigilancia de carpetas, el backend (`eprintln!`) y el frontend (`console.error`) emiten mensajes técnicos en consola local. Algunos mensajes de error de E/S en `v0.1.0` (p. ej. al fallar la apertura de un PDF en `pdf_protocol.rs`) pueden incluir la **ruta local del archivo**; si decides compartir un log manualmente para reportar un fallo, revisa y oculta antes cualquier ruta privada.
- El comando de medición de memoria `get_process_rss` solo existe en builds de desarrollo (`debug_assertions`).

## 4. Cómo borrar tus datos locales

Si quieres eliminar todos los datos que Ioun guarda sobre tu biblioteca (sin borrar tus archivos PDF originales del disco):

1. Cierra Ioun.
2. Elimina la carpeta de datos de la aplicación (`app_data_dir` del identificador `com.ioun.viewer`).
3. Desinstala la aplicación si ya no la necesitas.

*(La futura desinstalación en `v1.0.0` conservará los datos por defecto para evitar pérdidas accidentales.)*

## 5. Política futura para funciones opcionales de red (`ConsentGate` + `egress_log`)

Ioun `v0.1.0` no realiza conexiones externas de producto. Cuando se añadan módulos **opt-in** que requieran red (por ejemplo, completar metadatos/OPDS, traducción en la nube, descarga opcional de paquetes/motores o sincronización LAN):

- Estarán **desactivados por defecto** y no bloquearán el núcleo local-first.
- Cualquier envío de texto o metadatos fuera del equipo deberá pasar por **`ConsentGate`**: una confirmación explícita del usuario indicando qué datos saldrán y hacia qué destino.
- El registro local **`egress_log`** guardará únicamente metadatos auditables (documento, alcance, proveedor y marcas de tiempo), **nunca el contenido extraído** del documento ni de la traducción.
- Las funciones de red local (LAN) exigirán emparejamiento explícito y permitirán revocar dispositivos en cualquier momento.
- En la configuración inicial con simulador en vivo (`V5-31`), probar estas opciones en memoria no escribirá en `ioun.db` ni activará tráfico de red.
