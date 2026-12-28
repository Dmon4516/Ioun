# ADR-007: CodeMirror 6 como editor de código fuente

## Metadatos

| Campo | Valor |
|---|---|
| **ID** | ADR-007 |
| **Estado** | Aceptado |
| **Fecha** | 2026-12-28 |
| **Alcance** | Edición fuente (Markdown, Typst, LaTeX), rendimiento y bundle |
| **Referencias** | [`Ioun_Design_System_and_Rules.md` §1 y §7.3](../Ioun_Design_System_and_Rules.md), [`plan-desarrollo.md`](../plan-desarrollo.md) (Fase 2 y Fase 4) |

## Contexto

Ioun necesita editar documentos Markdown (Fase 2) y fuentes Typst/LaTeX (Fase 4) dentro del mismo shell calmado que los visores PDF y EPUB. El editor debe arrancar en milisegundos, consumir poca memoria en pestañas múltiples (coexistiendo con pdf.js), integrarse con los tokens CSS semánticos claro/oscuro, respetar accesibilidad por teclado y no inflar el binario de escritorio.

## Decisión

Adoptar **CodeMirror 6** como motor único de edición de código fuente para Markdown, Typst y LaTeX (con KaTeX para matemáticas en la vista previa de Markdown).

- Modularizar el editor mediante extensiones ligeras: resaltado de sintaxis por lenguaje, plegado, búsqueda local, undo/redo, atajos (`⌘/`, `⌘S`) y macros propias de Markdown (`md_custom_functions`).
- Tematizar exclusivamente con las variables semánticas de Ioun (`--surface-editor`, `--text-primary`, `--accent`, `JetBrains Mono` / `Lora`) sin estilos opacos heredados.
- En Typst/LaTeX, conectar diagnósticos tipados en línea y saltos «error a línea» mediante extensiones CM6.

## Alternativas consideradas

- **Monaco Editor:** descartado explícitamente por su huella de bundle, mayor latencia de arranque, consumo de memoria elevado al coexistir con múltiples visores y filosofía de IDE pesado ajena a Ioun.
- **Textarea / `contenteditable` propio:** descartado por el coste de reimplementar selección, historial, accesibilidad, resaltado incremental y virtualización de documentos largos.

## Consecuencias

- **Positivas:** arranque rápido, bajo consumo por pestaña, excelente arquitectura modular, buen soporte táctil/accesibilidad y fácil integración con Svelte 5.
- **Negativas / costes:** las gramáticas de Typst y LaTeX requieren integración o mantenimiento de paquetes comunitarios (Lezer / adaptadores); no trae LSP ni autocompletado tipo IDE por defecto.
- **Riesgos y mitigación:** para documentos muy grandes, probar rendimiento y scrolling incremental dentro de la suite de Fase 2 antes de cerrar Markdown.

## Trigger de revisión

Reevaluar si aparece degradación severa en archivos de decenas de miles de líneas o si la comunidad/usuarios demandan funciones de IDE avanzadas que CM6 no pueda cubrir con coste razonable.
