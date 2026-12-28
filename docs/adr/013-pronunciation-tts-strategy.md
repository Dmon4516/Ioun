# ADR-013: Estrategia de pronunciación TTS nativa y `kokoro-micro` opcional

## Metadatos

| Campo | Valor |
|---|---|
| **ID** | ADR-013 |
| **Estado** | Propuesto |
| **Fecha** | 2026-12-28 |
| **Alcance** | Traducción y pronunciación, accesibilidad, dependencias offline |
| **Referencias** | [`ADR-006`](./006-local-first-translation-consent-gate.md), [`Ioun_Design_System_and_Rules.md` §4.3 y §9](../Ioun_Design_System_and_Rules.md), `V5-22` |

## Contexto

Los flujos de lectura en idiomas extranjeros y traducción contextual contemplan pronunciación bajo demanda de palabras o fragmentos (acompañada de transcripción IPA en `Inter Regular`). Ioun no debe depender de servicios TTS en la nube por defecto ni inflar el instalador base con modelos neuronales pesados para usuarios que no utilicen esta función.

## Decisión

Proponer una estrategia escalonada, 100 % local por defecto y opt-in para descargas:

1. **Predeterminado (peso cero):** usar las APIs de síntesis de voz **nativas del sistema operativo** (`AVSpeechSynthesizer` en macOS, equivalente nativo en Windows/Linux), disponibles sin descargas ni conexión.
2. **Mejora opcional offline (`kokoro-micro`):** ofrecer la descarga explícita y consentida de un modelo neuronal compacto local (`kokoro-micro`) únicamente para usuarios que activen el módulo y autoricen el tamaño en disco (`ConsentGate`, [`ADR-006`](./006-local-first-translation-consent-gate.md)).
3. **Sin envío silencioso:** cualquier proveedor TTS remoto queda fuera del comportamiento por defecto y sujeto a autorización explícita y `egress_log`.

## Alternativas consideradas

- **Incluir un modelo neural TTS en el instalador base:** descartado porque penaliza a todos los usuarios con decenas o cientos de MB adicionales en un módulo opt-in.
- **Usar únicamente un servicio cloud de pronunciación:** descartado por romper el funcionamiento offline y la privacidad local-first.

## Consecuencias

- **Positivas:** instalador ligero, pronunciación inmediata sin red y ruta clara hacia mayor naturalidad vocal para quien la necesite.
- **Negativas / costes:** la calidad y las voces disponibles del TTS nativo varían mucho entre macOS, Windows y Linux; empaquetar un runtime de inferencia para `kokoro-micro` añade complejidad de build.
- **Riesgos y mitigación:** verificar licencia, peso real y rendimiento en CPU antes de aceptar `kokoro-micro`; mostrar claramente cuando no haya voces instaladas para el idioma solicitado.

## Trigger de revisión

Revisar al abrir el hito de Traducción y pronunciación, validando calidad en las 3 plataformas, peso del modelo opcional y licencia efectiva.
