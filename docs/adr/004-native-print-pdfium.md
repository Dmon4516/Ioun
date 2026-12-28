# ADR-004: Impresión nativa con PDFium y excepción deliberada Markdown `@media print`

## Metadatos

| Campo | Valor |
|---|---|
| **ID** | ADR-004 |
| **Estado** | Aceptado |
| **Fecha** | 2026-12-28 |
| **Alcance** | Impresión nativa, salida paginada, gestión de memoria |
| **Referencias** | [`Ioun_Design_System_and_Rules.md` §7.2 y §10](../Ioun_Design_System_and_Rules.md), [`ADR-012`](./012-pdfium-dedicated-worker.md), `V5-144` |

## Contexto

La impresión desde un WebView no garantiza fidelidad vectorial ni control estricto de memoria y orientación en PDFs técnicos o largos. Tampoco todos los formatos pueden imprimirse con la misma calidad en v1.0. Ioun necesita una política honesta de capacidades (`canPrint`) y una ruta de impresión predecible y acotada en recursos.

## Decisión

1. **Impresión nativa vía PDFium (PDF y salida compilada de Typst/LaTeX):** priorizar paso vectorial nativo; rasterizar únicamente cuando haya que componer anotaciones complejas u objetos que lo requieran.
2. **Techo estricto de DPI y memoria:** `300 DPI` por defecto; tope `600 DPI` hasta A4/Letter y degradación automática a `300 DPI` en formatos `≥ A3` para no superar **`128 MB` por página**. La cancelación de trabajos largos debe responder rápido y liberar buffers.
3. **Excepción deliberada para Markdown:** delegar la impresión de Markdown a `window.print()` con una hoja dedicada `@media print`, evitando mantener un pipeline de maquetación paralelo en v1.0.
4. **Honestidad `canPrint` y `PrintOutcome`:** EPUB declara `canPrint = false` y muestra estado deshabilitado explicativo. El resultado distingue completado, cancelación silenciosa (`PrintOutcome::Cancelled`) y `PrinterUnavailable`.

## Alternativas consideradas

- **Imprimir PDFs con `window.print()` del WebView:** descartado porque depende del motor de render del SO, degrada gráficos vectoriales y dificulta controlar rangos mixtos, anotaciones y memoria.
- **Integrar un conversor HTML→PDF completo para Markdown en v1.0:** descartado por peso y coste de mantenimiento frente al buen soporte actual de `@media print` (y porque Typst/LaTeX ya cubren salida tipográfica).

## Consecuencias

- **Positivas:** fidelidad profesional para PDF/Typst/LaTeX; protección frente a OOM en páginas grandes; UX honesta cuando un formato o impresora no está disponible.
- **Negativas / costes:** requiere empaquetar/mantener PDFium y cubrir su ciclo de vida (ver [`ADR-012`](./012-pdfium-dedicated-worker.md)); la impresión de Markdown puede variar ligeramente entre WebKitGTK y WKWebView.
- **Riesgos y mitigación:** fallos de spooler o cancelación a mitad de rasterizado se cubren con la matriz de verificación `P1–P10` de [`Ioun_Design_System_and_Rules.md`](../Ioun_Design_System_and_Rules.md).

## Trigger de revisión

Reevaluar si se habilita impresión directa de EPUB, si PDFium cambia licencia o soporte en alguna plataforma destino, o si se superan `128 MB`/página con anotaciones reales.
