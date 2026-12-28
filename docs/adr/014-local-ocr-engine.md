# ADR-014: Motor OCR local (`ocrs` / macOS Vision) con salida posicionada

## Metadatos

| Campo | Valor |
|---|---|
| **ID** | ADR-014 |
| **Estado** | Propuesto |
| **Fecha** | 2026-12-28 |
| **Alcance** | Inteligencia documental, OCR local, `Liquify AST` |
| **Referencias** | [`Ioun_Design_System_and_Rules.md` §7.3 y §9](../Ioun_Design_System_and_Rules.md), [`plan-desarrollo.md`](../plan-desarrollo.md) (módulos opt-in), `V5-21`, `V5-145` |

## Contexto

Muchos documentos académicos y libros escaneados en PDF carecen de capa de texto seleccionable o buscable. Dentro del módulo opt-in de *Inteligencia documental* (que incluye conversión local `Liquify AST` de PDF a EPUB 3), se necesita un OCR local con **coordenadas/cajas posicionadas** por línea o palabra, sin subir páginas privadas a servidores externos ni depender de un láser teatral en la UI.

## Decisión

Proponer una arquitectura de motor OCR local abstraída en Rust detrás de un trait común:

1. **Opciones candidatas:**
   - **`ocrs` (Rust puro / modelos descargables con consentimiento):** portabilidad entre macOS, Windows y Linux y cero dependencias del sistema.
   - **macOS `Vision` (nativo):** alta precisión y aceleración por hardware en macOS sin descargar modelos extra, como backend específico de plataforma cuando esté disponible.
2. **Salida posicionada obligatoria:** el motor debe devolver texto junto con cajas delimitadoras normalizadas por página para alimentar búsqueda, selección y `Liquify AST`, preservando siempre el PDF original sin sobrescritura silenciosa.
3. **Ejecución local y progresiva:** procesar en segundo plano con progreso real reanudable y cancelación limpia; **`0 KB enviados`** a la red durante el reconocimiento.

## Alternativas consideradas

- **OCR en la nube:** descartado por privacidad, coste por página y violación del contrato offline.
- **Depender de una instalación externa de Tesseract en el `PATH`:** aplazado como alternativa menos integrada por la fricción de instalación multiplataforma y paquetes de idiomas para usuarios no técnicos.

## Consecuencias

- **Positivas:** PDFs escaneados pasan a ser buscables y seleccionables localmente; independencia de la red; modularidad para elegir el mejor backend por SO.
- **Negativas / costes:** mantener dos backends (`Vision` en macOS y `ocrs` multiplataforma) incrementa pruebas y diferencias de precisión entre plataformas.
- **Riesgos y mitigación:** medir precisión en español/inglés, ecuaciones y columnas dobles, además del consumo de RAM/CPU y tamaño de modelos, antes de mover este ADR a `Aceptado`.

## Trigger de revisión

Revisar al iniciar el hito de *Inteligencia documental* (`OCR` / `Liquify AST`) mediante un benchmark comparativo real sobre documentos escaneados de muestra.
