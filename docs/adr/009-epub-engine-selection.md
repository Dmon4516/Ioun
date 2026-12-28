# ADR-009: Selección de motor EPUB (Spike Fase 2)

## Metadatos

| Campo | Valor |
|---|---|
| **ID** | ADR-009 |
| **Estado** | Spike Fase 2 |
| **Fecha** | 2026-12-28 |
| **Alcance** | Formato EPUB, renderizado con reflujo, anclaje CFI |
| **Referencias** | [`plan-desarrollo.md`](../plan-desarrollo.md) (`D3`, Fase 2), [`Ioun_Design_System_and_Rules.md` §7.3](../Ioun_Design_System_and_Rules.md), [`ADR-002`](./002-format-module-contract.md) |

## Contexto

EPUB es el primer formato nuevo que valida el contrato `FormatModule` en Fase 2 (`v0.3.0`). A diferencia de PDF (páginas fijas), EPUB exige descomprimir contenedores ZIP/OPF de forma segura, paginar o fluir HTML/CSS arbitrario con estilos de usuario (temas, fuentes instaladas, *Cuerpos*, `Columnada Auto/1/2/3`, «La Vela») y mantener marcadores y anotaciones estables ante reflujo mediante CFI. Esta decisión era conocida previamente como `ADR-2` (`D3`).

## Decisión

**Pendiente de spike al inicio de la Fase 2.** No se compromete todavía una biblioteca concreta en código de producción. Antes de implementar las vistas EPUB, ejecutar un análisis comparativo acotado entre:

1. **Motor propio ligero sobre contenedor OPF + iframe/sandbox controlado.**
2. **Librería empaquetada (ej. `foliate-js` o `epub.js` sin CDN).**

Criterios obligatorios de evaluación:
- **Offline total:** cero recursos, scripts o fuentes descargados en tiempo de ejecución.
- **CFI estable y preciso:** persistencia de posición y subrayados ante cambios de fuente/tamaño (`18 → 24 pt`).
- **Peso y mantenimiento:** impacto en bundle, estado activo del proyecto y compatibilidad con WKWebView (macOS) y WebKitGTK (Linux).
- **Licencia y seguridad:** licencia compatible con Ioun, sanitización de scripts/recursos inseguros y protección frente a zip-slip/zip-bomb.

Al cerrar el spike, actualizar este ADR a `Aceptado` con la elección y los resultados medidos.

## Alternativas consideradas

- **Elegir `epub.js` sin spike:** descartado por el riesgo de dependencias obsoletas, peculiaridades de CFI y conflictos de estilo con *Ambientes* y vistas columnadas.
- **Construir un motor completo desde cero sin comparar:** descartado para evitar reinventar paginación CSS/CFI si existe una base ligera, offline y bien licenciada.

## Consecuencias

- **Positivas:** evita apostar 85 días de Fase 2 sobre un motor inadecuado o con bloqueos en WebKitGTK/WKWebView.
- **Negativas / costes:** exige reservar tiempo de investigación al inicio de Fase 2 antes de comenzar el flujo vertical EPUB.
- **Riesgos y mitigación:** si ninguna opción cumple todos los criterios de seguridad/offline, la mitigación es un motor propio acotado para lectura básica primero y paginación avanzada después.

## Trigger de revisión

Obligatorio al iniciar la Fase 2 (`v0.3.0`) o antes si cambia el orden de implementación de formatos.
