# Validación con usuarios y plan de beta

Guía ligera para contrastar hipótesis de producto con lectores reales antes de comprometer el alcance final de `v1.0.0`. **Principio innegociable:** cero telemetría automática, cero rastreo de actividad y cero envío de documentos o métricas sin consentimiento explícito (ver [`../PRIVACY.md`](../PRIVACY.md)).

**Referencias:** [`plan-desarrollo.md`](./plan-desarrollo.md), [`requisitos-v1.md`](./requisitos-v1.md) y [`riesgos.md`](./riesgos.md) (`R-06`).

---

## 1. Hipótesis principales a validar

| ID | Hipótesis | Qué la refutaría | Momento de contraste |
|---|---|---|---|
| `H-01` | Un único workspace para PDF, EPUB, Markdown, Typst y LaTeX reduce fricción frente a alternar 3–4 apps distintas. | Los usuarios prefieren visores separados o solo abren 1 formato en la práctica. | Dogfooding desde **Fase 2** / entrevistas |
| `H-02` | Múltiples espacios configurables (`spaces`) compartiendo el mismo inventario `documents` simplifican separar contextos (estudio, lectura personal, investigación) sin duplicar archivos. | Resulta confuso respecto a carpetas/categorías o nadie crea más de 1 espacio. | Beta previa a **Fase 7** (`v1.0.0`) |
| `H-03` | La barra flotante única `44 px` y el modo `Enfoque (⇧⌘F)` ofrecen lectura cómoda sin sensación de carecer de controles. | Los participantes buscan repetidamente acciones ocultas en `⋯` o se pierden entre `←` y `×`. | Prototipo / **Fase 2–5** |
| `H-04` | La pantalla de configuración inicial con simulador en vivo (`V5-31`) ayuda a entender los modos opcionales sin abrumar en el primer arranque. | La gente salta el simulador sin usarlo o no entiende qué se activa al confirmar. | Beta con **Fase 5** (`V5-31`) |
| `H-05` | Las suites opt-in (*Vida lectora*, *Inteligencia*, *LAN*) aportan valor opcional sin molestar a quienes solo quieren un lector/editor rápido local-first. | Los usuarios perciben el producto recargado incluso con módulos desactivados. | Beta previa a **v1.0.0** |
| `H-06` | Las garantías local-first (sin cuenta, originales intactos, deshacer 10 s, sin telemetría) son un diferenciador real que genera confianza para mover bibliotecas grandes. | A los usuarios les da igual frente a sincronización en nube automática desde el día 1 (`DA-05`). | Entrevistas iniciales / post-`v1.1` |

## 2. Guion breve de entrevistas (20–30 minutos)

1. **Contexto actual (5 min):** ¿Qué formatos lees/escribes hoy? ¿Qué aplicaciones usas juntas y qué te frustra al cambiar entre ellas o buscar una cita antigua?
2. **Organización y privacidad (5 min):** ¿Cómo organizas carpetas/libros hoy? ¿Dónde guardas tus archivos (local, iCloud, Syncthing, otro)? ¿Qué te daría miedo al probar una app nueva con tu biblioteca real?
3. **Observación de tareas (10–15 min, sin guiar):**
   - Importar una carpeta de prueba y encontrar un documento por título/ruta.
   - Cambiar de vista o entrar y salir de `Enfoque (⇧⌘F)`.
   - Probar el simulador inicial (`V5-31`) cuando esté disponible: observar qué opciones prueban y cuáles desactivan.
   - Leer, anotar/marcar y cerrar/reabrir la app comprobando que todo sigue en su sitio.
   - *(En Fase 2+)* Abrir un segundo formato (EPUB o Markdown) y resolver un conflicto simulado.
4. **Cierre (5 min):** ¿Qué te faltaría para usarla una semana entera? ¿Qué quitarías porque estorba?

**Registro:** tomar notas cualitativas anónimas (solo hallazgos y patrones repetidos); no grabar pantalla ni audio sin permiso verbal explícito y previo.

## 3. Plan de beta pequeña (`3–5` personas)

- **Cuándo:** cuando existan flujos completos utilizables (dogfooding propio en Fase 2; beta externa antes de cerrar **Fase 7 / `v1.0.0`**).
- **Perfil:** mezcla equilibrada de uso (lector PDF/EPUB intensivo, usuario Markdown/notas, perfil académico Typst/LaTeX).
- **Distribución:** instalador de pre-release por canal beta con aviso explícito de copia de seguridad previa (especialmente mientras se endurecen migraciones y restauración).
- **Canal de feedback:** formulario opcional, correo privado o issues; **sin telemetría en la app, sin crash-reporting automático ni analytics**. Si un participante comparte un log voluntariamente, recordarle revisar rutas locales antes de enviarlo.
- **Duración y salida:** sin fechas rígidas ni cuotas NPS arbitrarias (`DA-06`). El objetivo es detectar barreras reales de usabilidad, bugs de datos/accesibilidad y confirmar qué módulos deben priorizarse o ajustarse.

## 4. Cómo se convierten los hallazgos en cambios

1. Agrupar observaciones repetidas (≥ 2 participantes o un riesgo claro de pérdida de datos/accesibilidad).
2. Evaluar con [`control-de-cambios.md`](./control-de-cambios.md) si requieren ajuste en `v1.0`, revisión de diseño en Figma o pasar a `backlog.md` / `v1.1`.
3. Documentar el resumen y la decisión (continuar, ajustar o aplazar alcance) en [`../PROGRESS.md`](../PROGRESS.md) al cerrar la Fase 7.
