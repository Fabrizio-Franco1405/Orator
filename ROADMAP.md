# Roadmap de Desarrollo — Glossa

## Fase 0: Cimientos y Automatización (Actual)
- [ ] Inicializar Cargo Workspace con la estructura de 8 crates.
- [ ] Configurar `justfile` multiplataforma (`linux.just`, `windows.just`, `models.just`).
- [ ] Configurar `.zed/tasks.json` y `.vscode/tasks.json`.
- [ ] Script de descarga de modelos iniciales desde Hugging Face (`whisper-large-v3-turbo-q5_0`, `Silero VAD v5`, `Kokoro-82M`, modelo LLM GGUF de prueba).
- [ ] Verificar ejecución de `llama-server` (Vulkan) en RX 5700 XT midiendo `tokens/s` y `TTFT`.

## Fase 1: Pipeline de Voz Ultra-Rápido (CLI / Headless)
*Objetivo: Lograr una conversación fluida por terminal con latencia < 1s antes de tocar UI.*
- [ ] `glossa-audio`: Captura de micrófono + Silero VAD v5 (detección de inicio/fin de habla).
- [ ] `glossa-stt`: Integración de `whisper.cpp` (Vulkan) con métricas de tiempo en ms.
- [ ] `glossa-llm`: Cliente SSE streaming compatible con `llama.cpp`, Ollama, LM Studio y vLLM.
- [ ] `glossa-tts`: Integración de Kokoro-82M (ONNX) con segmentación por cláusulas (streaming).
- [ ] Benchmark end-to-end: medir y optimizar hasta bajar de 800 ms consistentes.

## Fase 2: Memoria Persistente y Pedagogía Real
*Objetivo: Convertir el chat de voz en un tutor de idiomas con memoria y análisis.*
- [ ] `glossa-memory`: Esquema SQLite + `sqlite-vec` para historial, perfil y memoria episódica.
- [ ] Sistema de *System Prompts* dinámicos (adaptados a nivel A0 absoluto hasta C2, con conciencia temporal entre días).
- [ ] Analizador Post-Sesión: reporte automático de errores, correcciones y ejercicios sugeridos.
- [ ] Implementación del algoritmo **FSRS-5** para vocabulario, listening y puntos débiles.
- [ ] Soporte para selección de acentos (Kokoro US/UK + integración de Piper TTS para acentos adicionales).

## Fase 3: Interfaz Nativa de Escritorio (`glossa-ui`)
*Objetivo: App nativa fluida en Windows 11 y CachyOS.*
- [ ] Diseño en Slint: vista de sesión de *Speaking* (visualizador de onda en tiempo real, transcripción opcional/oculta).
- [ ] Vista de *Feedback Post-Sesión* y progreso real (gráficas de retención FSRS, vocabulario dominado, sin rachas).
- [ ] Módulos de **Listening diario** y **Lectura diaria** (material generado por IA + importación de material del usuario).
- [ ] Panel de configuración: selector de proveedor LLM (local GGUF / URL externa), selector de voz/acento y dispositivo de audio.

## Fase 4: Modo Host PC -> Cliente Móvil
*Objetivo: Usar el teléfono para practicar en cualquier lugar de la casa usando la potencia del PC.*
- [ ] `glossa-server`: Servidor `axum` con WebSockets bidireccionales de audio y emparejamiento por código QR.
- [ ] `mobile-web`: Interfaz PWA optimizada para móvil (botón *hands-free*, modo conversación continua, vista de repaso).
- [ ] Pruebas de latencia en red local Wi-Fi (objetivo: añadir < 30 ms al pipeline local).

## Fase 5: Pulido, Empaquetado y Futuro
- [ ] Empaquetado nativo: instalador para Windows (`.msi`/`.exe`) y paquete para Linux (`AppImage` / `PKGBUILD`).
- [ ] Soporte multi-idioma completo (más allá de inglés).
- [ ] (Futuro) Sincronización opcional con cuentas de Google / Microsoft.
