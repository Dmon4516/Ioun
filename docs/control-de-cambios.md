# Control de cambios y Definition of Ready

Proceso ligero para un proyecto de escritorio en solitario. Su objetivo es evitar deriva de alcance (como la brecha de `73,5` días detectada entre V4 y el plan) sin introducir burocracia innecesaria.

**Referencias:** [`plan-desarrollo.md`](./plan-desarrollo.md), [`backlog.md`](./backlog.md), [`decisiones-abiertas.md`](./decisiones-abiertas.md) y [`estimacion.md`](./estimacion.md).

---

## 1. Definition of Ready (DoR)

Una tarea o cambio entra a una fase activa **solo** si cumple estos 5 puntos:

1. **Problema claro:** qué fricción de usuario, defecto o riesgo resuelve, en 1–3 frases.
2. **Criterio de aceptación verificable:** cómo se comprueba que funciona (test automatizado, condición observable en UI claro/oscuro o medición reproducible).
3. **Estimación por rangos:** optimista / probable / pesimista en días-persona (regla `D7`, sin fechas calendario).
4. **Dependencias identificadas:** migraciones (`D4`), contratos (`FormatModule`, `IounError`, tokens), pantallas Figma (`474:35216` / `510:7556`) o decisiones abiertas (`DA-xx`) necesarias antes de empezar.
5. **ADR si aplica:** referencia al ADR existente (`ADR-001`–`ADR-016`) o creación de uno nuevo cuando el cambio afecte arquitectura, más de una fase o revierta una decisión ratificada.

## 2. Cuándo aplicar control de cambios

No hace falta registrar un cambio formal para correcciones de bugs menores o ajustes internos que no alteren alcance ni contratos. **Sí** debe registrarse antes de modificar el plan cuando una propuesta:

- Añade, elimina o mueve una capacidad entre `v1.0`, suites opt-in, `v1.1` o post-`v1.1`.
- Introduce una migración SQLite, un cambio en `export_version` o un nuevo contrato IPC.
- Aumenta la superficie de seguridad o privacidad (procesos externos, acceso a disco, red).
- Desvía una fase fuera de su rango probable de esfuerzo (ver [`riesgos.md`](./riesgos.md)).
- Modifica una decisión ratificada (`D1`–`D10`) o un contrato de diseño (`Editorial-Metro v2`, barra `44 px`, atajos maestros).

## 3. Flujo en 4 pasos

1. **Anotar la propuesta** en [`backlog.md`](./backlog.md) (o en [`decisiones-abiertas.md`](./decisiones-abiertas.md) si no tiene fase bloqueante inmediata) con su ficha DoR.
2. **Evaluar impacto** en 4 líneas:
   - *Alcance:* qué entra y qué sale o se posterga para compensar.
   - *Datos y compatibilidad:* si requiere migración `sqlx::migrate!` (`0014+`), `export_version` o respaldo.
   - *Calidad y riesgo:* impacto en accesibilidad (WCAG AA), seguridad local, pruebas N-1/N-2 y paridad claro/oscuro.
   - *Esfuerzo:* rango en días-persona y efecto sobre la fase afectada.
3. **Decidir** una de tres salidas:
   - **Aprobar:** actualizar [`plan-desarrollo.md`](./plan-desarrollo.md), [`backlog.md`](./backlog.md) y [`estimacion.md`](./estimacion.md) antes de implementar.
   - **Aplazar:** dejar en `backlog.md` con la fase o condición de reactivación.
   - **Descartar:** anotar el motivo en una línea para no reabrir la discusión sin nueva evidencia.
4. **Trazar:** si hubo impacto arquitectónico o reversión de decisión, crear o actualizar el ADR correspondiente en `docs/adr/` y anotar el cambio en el cierre de fase de [`../PROGRESS.md`](../PROGRESS.md).

## 4. Plantilla breve de solicitud de cambio

```markdown
### CC-NNN — Título breve
- **Fecha / Fase:** YYYY-MM-DD · Fase X
- **Problema:** ...
- **Criterio verificable:** ...
- **Rango (días-persona):** O / P / Pes
- **Dependencias / ADR:** ...
- **Impacto (alcance, datos, riesgo):** ...
- **Decisión:** Aprobado | Aplazado | Descartado — motivo breve
```

## 5. Registro inicial de cambios estructurales

| ID | Cambio | Decisión | Referencia |
|---|---|---|---|
| `CC-001` | Consolidar baseline V5 (`Editorial-Metro v2`, barra única `44 px`, 147 pantallas / 294 frames, 149 variables, 22 estilos) sobre V4 | Aprobado | [`cambios-v4-a-v5.md`](./cambios-v4-a-v5.md) |
| `CC-002` | Workspace unificado con múltiples espacios (`spaces` compartiendo `documents`) + modo `Enfoque (⇧⌘F)` | Aprobado | `D6`, `D9`, `ADR-003` |
| `CC-003` | `sqlx::migrate!` (`0014+`) + copia pre-migración + guarda `DbSchemaTooNew` + `export_version` independiente | Aprobado | `D4`, `ADR-001` |
| `CC-004` | Pantalla de configuración inicial con simulador interactivo en vivo (`V5-31`) sin escribir en `ioun.db` hasta confirmar | Aprobado | `D10`, [`requisitos-v1.md`](./requisitos-v1.md) (`RF-10`) |
| `CC-005` | Suites *Vida lectora*, *Inteligencia documental* y *LAN* como módulos opt-in no bloqueantes para `v1.0` | Aprobado | [`plan-desarrollo.md`](./plan-desarrollo.md) |
