# ADR-010: Sincronización LAN opcional con `sync_outbox` idempotente

## Metadatos

| Campo | Valor |
|---|---|
| **ID** | ADR-010 |
| **Estado** | Propuesto |
| **Fecha** | 2026-12-28 |
| **Alcance** | Red local opcional, emparejamiento, sincronización sin nube |
| **Referencias** | [`Ioun_Design_System_and_Rules.md` §7.3 y §8.2](../Ioun_Design_System_and_Rules.md), [`plan-desarrollo.md`](../plan-desarrollo.md) (§3.1 y horizonte `v1.1+`), `V5-28`, `V5-35` |

## Contexto

Ioun rechaza la nube obligatoria y las cuentas de usuario. Para usuarios con más de un equipo en la misma red doméstica o académica, el diseño V5 prevé una capacidad **opcional y desactivada por defecto** para sincronizar metadatos, anotaciones o estado sin intermediarios externos. Sin embargo, no forma parte del alcance bloqueante de `v1.0.0` ni debe añadir red implícita ni tablas prematuras (`D4`).

## Decisión

Mantener esta arquitectura como **`Propuesto`** hasta validar demanda real y completar su *threat model*:

1. **Descubrimiento y transporte cifrado:** emparejamiento explícito vía **mDNS** con código de verificación y transporte **mTLS** autenticado por huella de certificado (`lan_devices`), con revocación inmediata en cualquier momento.
2. **Cola de salida idempotente:** usar `sync_outbox` con `idempotency_key` única para reintentar envíos tras desconexiones sin duplicar cambios (`T16`).
3. **Resolución inicial de conflictos:** *last-write-wins* (LWW) para metadatos simples y respaldo obligatorio en `app_data/conflicts/` ante colisiones de contenido o anotaciones ([`ADR-005`](./005-non-destructive-conflict-flow.md)).
4. **Aislamiento de v1.0:** no crear las tablas `lan_devices` ni `sync_outbox`, ni abrir puertos/mDNS, hasta que exista el consumidor real aprobado tras `v1.1.0`.

## Alternativas consideradas

- **Sincronización mediante servidor propio o cuenta en la nube:** descartada por contradecir la filosofía local-first y añadir costes/riesgos de infraestructura.
- **CRDT completo desde el inicio:** aplazado por su complejidad de implementación y almacenamiento; LWW + respaldo basta si no hay coedición concurrente en tiempo real.

## Consecuencias

- **Positivas:** camino diseñado para sincronización sin nube ni terceros; cero envíos con código de emparejamiento inválido (`T15`).
- **Negativas / costes:** mDNS/mTLS introduce diferencias entre macOS, Windows y Linux (firewalls locales) y nueva superficie de seguridad.
- **Riesgos y mitigación:** exige un *threat model* dedicado, límite de tasa en emparejamiento y `ConsentGate` explícito antes de pasar a `Aceptado`.

## Trigger de revisión

Revisar solo tras validar `v1.1.0` con evidencia de demanda de usuarios o si surge el requisito explícito de coedición concurrente (momento en que se evaluaría CRDT frente a `sync_outbox` + LWW).
