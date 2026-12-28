# Método de estimación y deltas V5

**Regla `D7` (ratificada):** todas las estimaciones se expresan en **días-persona** sin convertirlas a semanas ni fechas calendario hasta conocer la capacidad efectiva real (horas por jornada, días disponibles y ausencias). No se añaden buffers porcentuales arbitrarios ni story points.

**Referencias:** [`plan-desarrollo.md`](./plan-desarrollo.md) (§1.3, §1.4, §5), [`cambios-v4-a-v5.md`](./cambios-v4-a-v5.md) y [`../PROGRESS.md`](../PROGRESS.md).

---

## 1. Método por rangos

Para cada bloque o fase futura se registran tres valores en días-persona:

- **Optimista (O):** flujo directo, sin incidencias de plataforma ni cambios de diseño.
- **Probable (P):** estimación realista basada en la complejidad conocida y la deuda existente.
- **Pesimista (Pes):** incluye fricciones probables (incompatibilidad entre WKWebView/WebKitGTK/WebView2, migraciones, ajustes de accesibilidad o rediseños acotados).

Al cerrar cada fase se anota el **esfuerzo real** en [`../PROGRESS.md`](../PROGRESS.md) para recalibrar las estimaciones de las fases siguientes. No se publican compromisos externos usando solo el valor optimista.

## 2. Línea base histórica V4 (no incluye deltas V5)

Las cifras siguientes provienen del plan V4 y se conservan únicamente como referencia de partida antes de recalibrar V5:

| Fase | Versión | Línea base V4 (días-persona) | Estado de estimación |
|---|---|---:|---|
| 0 | Línea base, calidad y dirección | 16 | En curso (incluye ~10 días de dirección) |
| 1 | `v0.2.0` Estabilización y cimientos | 16 | Pendiente de rangos + delta `spaces` |
| 2 | `v0.3.0` Multiformato I (EPUB + MD + Biblioteca) | 85 | Pendiente de rangos + deltas V5 |
| 3 | `v0.4.0` Anotaciones, guardado y exportación | 38 | Pendiente de rangos + deltas V5 |
| 4 | `v0.5.0` Compilación local (Typst y LaTeX) | 42 | Pendiente de rangos + deltas V5 |
| 5 | `v0.6.0` Sesiones, macOS, impresión y `V5-31` | 24 | Pendiente de rangos + deltas V5 |
| 6 | `v0.7.0` Datos, backup y actualizaciones | 18 | Pendiente de rangos + deltas V5 |
| 7 | `v1.0.0` Validación y salida | 16,5 | Pendiente de rangos + deltas V5 |
| | **Subtotal `v1.0.0` (V4)** | **255,5** | **Recalibrar antes de comprometer** |
| 8 | `v1.1.0` Proyectos, temas, vista dividida, feed/hilos | 46 | Pendiente de rangos |
| | **Total (V4)** | **301,5** | **No incluye deltas V5** |

## 3. Deltas V5 pendientes de recalibrar sobre la línea base V4

Los siguientes bloques se añadieron en V5 (`Editorial-Metro v2`) y **no están presupuestados** todavía en los `301,5` días-persona de V4. Sus rangos se completarán al cierre de Fase 0 o al preparar la DoR de cada fase:

| Delta V5 | Fase prevista | Alcance adicional respecto a V4 | Optimista | Probable | Pesimista |
|---|---|---|---:|---:|---:|
| **Múltiples espacios (`spaces`)** | Fases 1–2 (`D4`, `D9`) | Tablas `spaces` / `space_documents`, selector `Biblioteca ● ⌄`, atajo `⌃⌘1–9`, precedencia `Documento > Formato (espacio) > Espacio > Formato (general) > Global` y migración de sesiones por espacio. | — | — | — |
| **Simulador inicial (`V5-31`)** | Fase 5 (`D10`) | Simulación pura en memoria (sin escribir en `ioun.db`) de vistas, formas/apariencias, múltiples espacios, `Enfoque` y módulos opt-in no bloqueantes, accesible también desde Ajustes/Ayuda. | — | — | — |
| **Impresión (`canPrint`)** | Fase 5 (`V5-144`) | Hoja de impresión, matriz contractual `canPrint` por formato y `@media print` dedicado para Markdown. | — | — | — |
| **`ConsentGate` / `egress_log`** | Suite opt-in (previa a cualquier red) | Puerta de consentimiento explícito antes de envíos externos y registro auditable sin contenido privado. | — | — | — |
| **Inspector vivo `Estilos (N)`** | Fase 4 (`Sec. 18`) | Detección de `#set page`, `#set text`, `#let`, `\geometry`, `\usepackage`, edición en vivo y consola tonal acoplada + gestor de motores/paquetes (`V5-129`). | — | — | — |
| **Funciones propias Markdown** | Fase 2 / 4 (`V5-104`, `V5-127`) | Tabla `md_custom_functions`, reglas/macros de usuario y validación de vista previa editable. | — | — | — |
| **Estudio de Exportación** | Fases 3 / 6 (`Sec. 20`, `V5-102..110`) | Flujos unificados por formato (PDF, EPUB + Citas/Ex-Libris, Markdown en 3 pasos, Typst, LaTeX y progreso) y **Export v5** independiente. | — | — | — |
| **Suite Vida lectora (opt-in)** | Opt-in / post-núcleo | Estantería virtualizada (`5.240` libros), azar (`⇧⌘R`), ficha completa (`V5-32`), diario/ritmo (`reading_sessions`, `reading_schedules`) y conectores OPDS/StoryGraph. | — | — | — |

> **Nota sobre propuestas abiertas (`DA-02`):** la segunda ronda sugería añadir días de gobernanza por fase (+24 días hasta `v1.1.0`, que llevarían V4 a `325,5`). Ese incremento **no está aprobado** ni incluido hasta validar qué trabajo es realmente incremental y evitar doble conteo (ver [`decisiones-abiertas.md`](./decisiones-abiertas.md)).

## 4. Cómo pasar de días-persona a calendario (solo cuando toque)

No hacer la conversión hasta completar:

1. Horas efectivas de desarrollo por jornada (excluyendo soporte, diseño no técnico y tareas administrativas).
2. Días reales por semana disponibles para Ioun.
3. Ausencias previstas conocidas.
4. Al menos una fase cerrada con esfuerzo real registrado en [`../PROGRESS.md`](../PROGRESS.md) para comprobar el desvío frente al rango probable.
