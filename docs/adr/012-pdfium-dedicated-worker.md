# ADR-012: Hilo dedicado PDFium con techo de DPI y memoria

## Metadatos

| Campo | Valor |
|---|---|
| **ID** | ADR-012 |
| **Estado** | Aceptado |
| **Fecha** | 2026-12-28 |
| **Alcance** | Impresión y procesamiento PDF nativo, estabilidad y concurrencia |
| **Referencias** | [`ADR-004`](./004-native-print-pdfium.md), [`Ioun_Design_System_and_Rules.md` §7.2 y §10](../Ioun_Design_System_and_Rules.md) |

## Contexto

PDFium no garantiza seguridad completa frente a llamadas concurrentes arbitrarias desde múltiples hilos ni protege por sí solo contra asignaciones desmedidas al rasterizar páginas de gran formato (pósters, planos o A3 a `600 DPI`). Si se ejecuta en el hilo principal o en el runtime asíncrono de Tokio junto a la IPC de Tauri, puede bloquear la interfaz o provocar un *out-of-memory* (OOM).

## Decisión

Cuando se integre PDFium (impresión nativa y operaciones de composición/rasterizado PDF):

1. **Hilo dedicado aislado:** ejecutar todas las llamadas a PDFium en un único hilo de trabajo dedicado, comunicado mediante cola de comandos y canal de cancelación. Nunca invocar PDFium directamente desde tareas async de Tokio ni desde el hilo de UI.
2. **Techo estricto de DPI y memoria:** aplicar **`300 DPI` por defecto**, tope de **`600 DPI` hasta A4/Letter** y reducción automática a **`300 DPI` en formatos `≥ A3`**, acotando cada buffer de página a **`≤ 128 MB`**.
3. **Cancelación cooperativa:** comprobar el token de cancelación entre páginas/bandas para responder en `< 100 ms` y liberar los buffers de forma inmediata (`P10`).
4. **Convivencia con `pdf.js`:** la visualización interactiva actual en `v0.1.0` sigue usando `pdf.js` con transporte por rangos; este worker dedicado aísla el trabajo nativo de PDFium.

## Alternativas consideradas

- **Ejecutar PDFium dentro de `tokio::spawn_blocking` con concurrencia libre:** descartado porque PDFium no está pensado para acceso paralelo sin serialización estricta y multiplica el pico de RAM al rasterizar varias páginas a la vez.
- **Permitir `600 DPI` sin límite de tamaño de página:** descartado porque un A1/A0 rasterizado en RGBA puede superar fácilmente varios cientos de MB por hoja y tumbar el proceso.

## Consecuencias

- **Positivas:** UI siempre fluida durante trabajos pesados; consumo de memoria predecible; serialización limpia de la librería nativa sin mutex globales dispersos.
- **Negativas / costes:** requiere diseñar un protocolo ligero de mensajes y cancelación entre los comandos Tauri y el hilo de PDFium, además de gestionar la distribución binaria de la librería por plataforma.
- **Riesgos y mitigación:** un PDF malformado que cuelgue PDFium podría detener la cola; si se detectan fallos graves con archivos no confiables en el *threat model*, evaluar aislamiento en subproceso.

## Trigger de revisión

Reevaluar si se reportan bloqueos de UI, picos OOM, cuelgues con PDFs corruptos (caso para evaluar subproceso dedicado) o si se decide migrar también el renderizado en pantalla desde `pdf.js`.
