# ADR-003: Workspace unificado con múltiples espacios (`spaces`) y Modo `Enfoque`

## Metadatos

| Campo | Valor |
|---|---|
| **ID** | ADR-003 |
| **Estado** | Aceptado |
| **Fecha** | 2026-12-28 |
| **Alcance** | Arquitectura de información, shell Editorial-Metro, configuración |
| **Referencias** | [`Ioun_Design_System_and_Rules.md` §2 y §5](../Ioun_Design_System_and_Rules.md), [`cambios-v4-a-v5.md`](../cambios-v4-a-v5.md), [`plan-desarrollo.md`](../plan-desarrollo.md) (`D6`, `D9`, `D10`) |

## Contexto

La propuesta inicial de dos espacios rígidos (*Lector* y *Estudio*) forzaba a separar lectura y trabajo académico aunque muchos usuarios mezclan PDF, EPUB, notas Markdown y artículos en el mismo flujo. Además, los ajustes actuales (`settings.json` v23) son planos y no permiten combinar valores generales con preferencias distintas por contexto ni probar modos opcionales antes de persistirlos.

## Decisión

1. **Workspace unificado con múltiples espacios (`spaces`):** un único shell Editorial-Metro aloja uno o varios espacios configurables (creables, renombrables y ordenables vía selector `Biblioteca ● ⌄`, `⌃⌘1–9` o `⌘K`). Todos comparten el inventario único `documents` mediante `space_documents`, **sin duplicar archivos en disco**.
2. **Precedencia flexible de ajustes:** los ajustes (Ambiente, material, densidad, «La Vela», módulos activos y opciones de formato) se resuelven con el orden determinista:
   `Documento > Formato (override de espacio) > Espacio > Formato (general) > Global`.
   Cada nivel ofrece restablecimiento en 1 clic al valor heredado.
3. **Modo `Enfoque` (`⇧⌘F`):** nombre oficial unificado (`D6`). Oculta el cromo superior y la barra lateral para concentrarse en un documento, manteniendo disponible vista dividida (`⌘\`) y cero salto de coordenadas de scroll.
4. **Migración gradual y simulador inicial:** las tablas `spaces` y `space_documents` se añaden solo junto a su primer consumidor (`D4`). La configuración inicial (`V5-31`) simula múltiples espacios, `Enfoque` y módulos opt-in en memoria sin escribir en `ioun.db`.

## Alternativas consideradas

- **Dos modos/espacios rígidos separados (*Lector* vs *Estudio*):** descartado porque fragmenta la organización del usuario y obliga a alternar contexto para combinar un libro con un apunte Markdown.
- **Bibliotecas/archivos físicos separados por espacio:** descartado por duplicar datos en disco, complicar el watcher y romper referencias de citas y búsqueda global.

## Consecuencias

- **Positivas:** un solo árbol de archivos siempre accesible; personalización real sin caos; convivencia natural de lectura recreativa (opt-in) y taller académico.
- **Negativas / costes:** el resolvedor de preferencias tiene 5 niveles y debe explicar claramente de dónde hereda cada ajuste; las sesiones deben asociarse a `space_id`.
- **Riesgos y mitigación:** la confusión sobre herencia se mitiga con indicadores de origen y reset rápido; el salto de scroll al alternar `Enfoque` se protege con pruebas E2E/componentes.

## Trigger de revisión

Reevaluar tras la validación con usuarios (beta) si la precedencia de 5 niveles resulta difícil de entender o si se solicita aislar físicamente colecciones por perfil de sistema.
