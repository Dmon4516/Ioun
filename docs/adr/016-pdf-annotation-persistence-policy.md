# ADR-016: Política explícita de persistencia de anotaciones PDF

## Metadatos

| Campo | Valor |
|---|---|
| **ID** | ADR-016 |
| **Estado** | Aceptado |
| **Fecha** | 2026-12-28 |
| **Alcance** | Anotaciones PDF, integridad de originales, guardado seguro |
| **Referencias** | [`plan-desarrollo.md`](../plan-desarrollo.md) (Fase 3), [`ADR-005`](./005-non-destructive-conflict-flow.md), [`ADR-008`](./008-unified-annotations-model.md), `V5-35..37`, `V5-44..46`, `V5-58..66` |

## Contexto

Modificar directamente un archivo PDF original en disco para incrustar subrayados o notas puede romper firmas digitales, fallar en archivos protegidos/de solo lectura/en uso o corromper documentos complejos si ocurre un error a mitad de escritura. Sin embargo, muchos usuarios desean llevar sus anotaciones dentro del propio PDF para abrirlas en otros visores. Esta decisión era conocida previamente como `ADR-3`.

## Decisión

Implementar en Fase 3 (`v0.4.0`) una **política explícita y seleccionable por el usuario** con tres modos de persistencia para anotaciones PDF:

1. **Solo Ioun *(seguro por defecto)*:** almacenar todas las anotaciones en `annotations` dentro de `ioun.db` ([`ADR-008`](./008-unified-annotations-model.md)), sin tocar jamás el binario PDF original.
2. **Guardar una copia anotada:** exportar un nuevo archivo PDF con las anotaciones incrustadas, preservando intacto el original.
3. **Incrustar en el PDF original:** permitido **únicamente bajo acción explícita del usuario**, con confirmación previa, respaldo automático verificable y *read-back* antes de dar por concluida la operación.

**Regla dura:** nunca ejecutar una sobrescritura destructiva silenciosa. Ante PDFs firmados digitalmente, cifrados/protegidos, dañados, en solo lectura o bloqueados por otro proceso (`V5-44..46`), bloquear la escritura directa y ofrecer *Solo Ioun* o *Guardar una copia* con mensaje accionable. Descartar cambios no guardados respeta **`UNDO_WINDOW_MS = 10000`** (`10 s`).

## Alternativas consideradas

- **Incrustar automáticamente cada subrayado al crearlo:** descartado por el riesgo de invalidar firmas digitales, generar conflictos continuos con servicios de nube y corromper originales.
- **Impedir permanentemente incrustar anotaciones en PDF:** descartado porque limita la interoperabilidad con otros lectores y flujos de entrega académica.

## Consecuencias

- **Positivas:** el archivo original permanece seguro por defecto; interoperabilidad completa cuando el usuario la solicita; manejo honesto de PDFs protegidos, firmados o dañados.
- **Negativas / costes:** exige UI clara para distinguir cambios pendientes de incrustación (`Guardar · N`), comprobaciones previas del estado del archivo y pruebas exhaustivas de escritura/respaldo.
- **Riesgos y mitigación:** si el PDF cambia externamente tras guardar anotaciones solo en Ioun, se activa el flujo de conflicto ([`ADR-005`](./005-non-destructive-conflict-flow.md)) y las anclas afectadas pasan a `Requiere reanclar`.

## Trigger de revisión

Reevaluar si se detectan incompatibilidades al leer anotaciones incrustadas en visores externos de referencia (Preview, Acrobat, PDF.js), cambios en PDFium o nuevos requisitos de firma digital.
