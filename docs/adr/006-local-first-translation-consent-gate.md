# ADR-006: Traducción y pronunciación local-first con `ConsentGate` y `egress_log`

## Metadatos

| Campo | Valor |
|---|---|
| **ID** | ADR-006 |
| **Estado** | Aceptado |
| **Fecha** | 2026-12-28 |
| **Alcance** | Privacidad, salidas de red, traducción y pronunciación |
| **Referencias** | [`Ioun_Design_System_and_Rules.md` §1, §7.3 y §8](../Ioun_Design_System_and_Rules.md), [`plan-desarrollo.md`](../plan-desarrollo.md), `V5-22`, `V5-36` |

## Contexto

Ioun promete cero cuentas obligatorias y cero telemetría automática. Sin embargo, las funciones opcionales de traducción contextual/completa, búsqueda de metadatos bibliográficos y conectores externos (OPDS/StoryGraph) pueden necesitar acceso a la red. Enviar fragmentos de libros o documentos privados sin autorización explícita rompería la confianza del usuario.

## Decisión

1. **Local por defecto:** la traducción y la pronunciación operan en local cuando hay motores disponibles; ningún servicio remoto se activa ni se consulta en segundo plano al abrir o editar documentos.
2. **`ConsentGate` explícito antes de cada salida remota:** cualquier envío de texto o consulta externa exige acción directa del usuario y autorización explícita por proveedor/alcance (`metadata`, `translation`, `connector`). Sin popups de traducción al pasar el puntero.
3. **`egress_log` solo de metadatos:** registrar en SQLite (`egress_log`, Fase 7 / al activar el primer consumidor de red) identificador de documento opcional, alcance, proveedor, bytes enviados, duración y marca temporal. **Nunca almacenar el texto enviado ni contenido privado.**
4. **Atribución y reanudación:** distinguir visualmente los subrayados del usuario (`highlight/user`) de la traducción automática (`highlight/machine`) y soportar trabajos reanudables por unidad (`translation_jobs`, `translation_units`) con invalidación granular (`stale`) si cambia el párrafo fuente.

## Alternativas consideradas

- **Permitir traducción en la nube implícita con aviso global en el primer arranque:** descartada porque un consentimiento genérico oculta qué documento y qué volumen de datos salen del equipo.
- **Guardar copia completa de las peticiones para depuración:** descartada por riesgo de privacidad y fuga de texto protegido en la base de datos o backups.

## Consecuencias

- **Positivas:** garantía verificable de `0 KB enviados` en uso local; auditoría transparente desde `Privacidad` (`V5-36`, `V5-113`); menor riesgo legal y de seguridad.
- **Negativas / costes:** un paso adicional de confirmación la primera vez que se usa un proveedor externo y mayor estado por gestionar en trabajos largos.
- **Riesgos y mitigación:** cualquier nuevo conector o proveedor debe pasar por la misma capa `ConsentGate`; no se permiten llamadas HTTP dispersas fuera de ese punto de control.

## Trigger de revisión

Reevaluar cuando se integre el primer proveedor remoto real de traducción o metadatos, o si cambia algún requisito legal/de privacidad respecto al registro auditable.
