# Decisiones abiertas

Registro de propuestas pendientes trasladadas desde [`plan-desarrollo.md §3.1`](./plan-desarrollo.md). Mientras una entrada permanezca **Abierta**, no altera versiones, esquema SQLite, formato de exportación ni estimaciones consolidadas.

**Criterio:** cada decisión tiene una **fase bloqueante** (sin fechas calendario, conforme a `D7`). Al cerrarse, se actualiza el estado aquí y, si impacta arquitectura, más de una fase o revierte una decisión previa, se documenta un ADR en [`adr/`](./adr/README.md).

---

## Tabla de decisiones pendientes

| ID | Propuesta | Tratamiento provisional | Criterios para decidir | Fase bloqueante | Estado |
|---|---|---|---|---|---|
| `DA-01` | Dividir la Fase 2 en una entrega EPUB y otra Markdown/biblioteca (`v0.3.0a/b`) | Mantener el orden EPUB → Markdown dentro de una sola Fase 2 (`v0.3.0`) y conservar la línea base de `85` días-persona sin subversiones. | Desglose de dependencias compartidas, valor real de publicar EPUB antes que Markdown y nueva estimación basada en capacidad efectiva. | Inicio de **Fase 2** (`v0.3.0`) | Abierta |
| `DA-02` | Añadir días de gobernanza en cada fase además de los 10 días incluidos en Fase 0 | No incluidos en el total base V4 (`301,5` días-persona). | Revisar qué tareas de gobernanza son realmente incrementales y evitar doble conteo con trabajo ya presupuestado en cierre de fase. | Cierre de **Fase 0** (al recalibrar [`estimacion.md`](./estimacion.md)) | Abierta |
| `DA-03` | Implementar i18n ES/EN en `v0.6.0` | Mantener interfaz solo en español (ver `sectionTitle` en [`../TECH_DEBT.md`](../TECH_DEBT.md)); no comprometer idiomas ni fechas. | Evidencia de demanda real de usuarios, alcance de idiomas, librería/estrategia y coste de extraer cadenas existentes. | Inicio de **Fase 1** (`v0.2.0`, antes de ampliar superficies de UI) | Abierta |
| `DA-04` | Crear infraestructura de feature flags durante Markdown | No construir infraestructura de flags sin un consumidor real; usar configuración de producto o ramas de desarrollo. | Caso concreto de rollout que no pueda resolverse con ajustes locales/opt-in, ciclo de retirada y coste de mantenimiento. | Inicio de **Fase 2** (`v0.3.0`, si surge consumidor) | Abierta |
| `DA-05` | Añadir colaboración/sincronización en `v1.2.0` y preparar ganchos anticipados (`document_uuid`, timestamps, versión de `view_state`, origen de exportación, ajustes por dispositivo) | No añadir tablas, columnas, red, migraciones ni requisitos al export para una colaboración hipotética (`D4`). | Evidencia de demanda después de `v1.1.0`, threat model, modelo de privacidad local-first y ADR de producto/arquitectura. | Post **Fase 8** (`v1.1.0`) | Abierta |
| `DA-06` | Adoptar umbrales numéricos fijos de cobertura, rendimiento, NPS, tamaño de beta o cero defectos por severidad | Registrar mediciones como línea base en [`../PROGRESS.md`](../PROGRESS.md); no convertir objetivos en gates rígidos sin datos reales. | Línea base reproducible, definición del método de medición y criterio de aceptación proporcional a un proyecto en solitario. | Cierre de **Fase 0** / revisión antes de **Fase 7** (`v1.0.0`) | Abierta |
| `DA-07` | Reorganizar ahora todo el código hacia `src/features`, `src/formats` y nuevos dominios Rust | Evolucionar incrementalmente desde los seams actuales, creando módulos nuevos solo junto a implementación real (según [`architecture.md`](./architecture.md)). | Verificación de consumidores reales, coste/riesgo de refactor frente a valor y plan incremental sin congelar desarrollo. | Antes de **Fase 2** (`v0.3.0`, al introducir el segundo formato) | Abierta |
| `DA-08` | Fijar presupuesto y distribución pública en `v0.7.0` | Sin compromiso de presupuesto ni calendario; no asumir «staging» de servidor (la beta es el canal de pre-release). | Plataformas objetivo confirmadas, precios vigentes de certificados/firma/notarización/dominio/CI y gates de backup/actualización aprobados. | Inicio de **Fase 6** (`v0.7.0`) / antes de **Fase 7** (`v1.0.0`) | Abierta |

## Decisiones ya ratificadas (no duplicar aquí)

Las decisiones `D1`–`D10` ya están cerradas en [`plan-desarrollo.md §3`](./plan-desarrollo.md) y trazadas en `ADR-001` a `ADR-016` (`docs/adr/`). Entre ellas: alcance A (`v1.0` núcleo / `v1.1` proyectos, temas avanzados y vista dividida), conservación de `documents` + `kind` + `view_state` (`D2`), análisis comparativo del motor EPUB al inicio de Fase 2 (`D3`), migraciones aditivas `sqlx::migrate!` bajo demanda (`D4`), `UNDO_WINDOW_MS = 10000` (`D5`), nombre **`Enfoque`** (`⇧⌘F`, `D6`), estimación en días-persona sin fechas (`D7`), contrato de planos y elevación (`D8`), múltiples espacios configurables (`D9`) y configuración inicial con simulador en vivo `V5-31` (`D10`).

## Regla de revisión

- Revisar esta tabla al **inicio y cierre de cada fase**.
- No bloquear el trabajo de una fase actual por una decisión cuya fase bloqueante sea posterior.
- Cuando una decisión se resuelve, mover su conclusión a [`plan-desarrollo.md`](./plan-desarrollo.md) o a un ADR y dejar su fila marcada como **Resuelta** con referencia.
