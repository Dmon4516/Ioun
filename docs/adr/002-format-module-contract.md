# ADR-002: Contrato `FormatModule` agnóstico para 5 formatos

## Metadatos

| Campo | Valor |
|---|---|
| **ID** | ADR-002 |
| **Estado** | Aceptado |
| **Fecha** | 2026-12-28 |
| **Alcance** | Arquitectura de frontend/Rust, extensibilidad de formatos |
| **Referencias** | [`src/lib/modules/types.ts`](../../src/lib/modules/types.ts), [`src/lib/modules/registry.ts`](../../src/lib/modules/registry.ts), [`architecture.md`](../architecture.md), [`plan-desarrollo.md`](../plan-desarrollo.md) |

## Contexto

En `v0.1.0`, el registro `src/lib/modules/registry.ts` solo implementa `pdf` y `DocumentKind` no incluye todavía `latex`. La validación en Rust (`validate_imported_pdf_path`) también admite únicamente PDF. Para incorporar EPUB, Markdown, Typst y LaTeX sin acoplar la biblioteca, las sesiones ni los paneles a los internos de cada visor, hace falta un contrato mínimo compartido y explícito.

## Decisión

Adoptar un contrato estático y explícito `FormatModule` (evolución del actual `DocumentModule`) con registro en TypeScript y contraparte de admisión/capacidades en Rust para los **5 formatos objetivo**: `pdf`, `epub`, `markdown`, `typst` y `latex` (añadiendo `latex` a `DocumentKind`).

Cada módulo declara:
- Identificador estable y extensiones admitidas (la autoridad de validación sigue siendo Rust).
- **Capacidades explícitas:** `canRead`, `canEdit`, `canAnnotate`, `canSearch`, `canCompile`, `canPrint`, `canSplit`. Ninguna capacidad se simula: un formato no imprimible o sin motor externo expone el motivo real en la UI.
- **Estado serializable versionado (`view_state`):** página PDF, CFI EPUB o cursor/modo del editor, validado al cargar para poder migrarlo sin invalidar documentos previos.
- Componente de vista y adaptadores opcionales para sesiones, hibernación e índice.

## Alternativas consideradas

- **Sistema de plugins dinámicos en tiempo de ejecución:** descartado por complejidad innecesaria, superficie de seguridad y sobrecarga de mantenimiento para un proyecto de escritorio en solitario.
- **Interfaz gigante con métodos vacíos para todos los formatos:** descartada porque oculta capacidades ausentes y genera acoplamiento entre formatos de lectura y editores compilables.

## Consecuencias

- **Positivas:** biblioteca, sesiones y barra flotante `44 px` operan de forma uniforme; añadir o retirar un formato queda acotado a su módulo; honestidad de capacidades (`canPrint = false`, motor ausente).
- **Negativas / costes:** requiere mantener sincronizados el registro TS y la admisión en Rust, además de versionar `view_state` cuando cambie un formato.
- **Riesgos y mitigación:** declarar soportado un formato a medio hacer se evita con pruebas de contrato por formato y el gate de flujo vertical completo (admisión → apertura → error).

## Trigger de revisión

Reevaluar si se añade un sexto formato con requisitos incompatibles (ej. lienzo libre o multimedia) o si aparece una necesidad real de extensiones de terceros fuera del repositorio.
