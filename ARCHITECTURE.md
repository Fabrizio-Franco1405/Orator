# Arquitectura del Sistema — Glossa

## 1. Filosofía y Objetivo de Latencia
El objetivo técnico principal es mantener una **latencia percibida inferior a 1000 ms** (meta ideal: **< 500 ms** hasta el primer fonema de audio) en hardware de gama media sin depender de CUDA ni ROCm.

### Presupuesto de Latencia (Pipeline Streaming)
En lugar de esperar a que cada etapa termine por completo, el sistema opera como un **pipeline concurrente por streaming** usando canales `tokio::sync::mpsc`:

1. **Detección de fin de voz (VAD):** Silero VAD v5 (ONNX en CPU) -> `< 5 ms` por frame (trigger de silencio configurable a `350 ms`).
2. **Transcripción (STT):** `whisper.cpp` compilado con **Vulkan** usando `whisper-large-v3-turbo-q5_0` -> `120 - 200 ms` para frases de 3-6 segundos en RX 5700 XT.
3. **Generación (LLM - TTFT):** `llama-server` (Vulkan) con *Prompt Caching* (KV Cache reutilizado en memoria para el System Prompt + Memoria del usuario) -> `80 - 150 ms` para el primer token.
4. **Síntesis de Voz (TTS - Streaming por cláusulas):** Apenas el LLM emite un signo de puntuación (`,`, `.`, `?`, `!`) o una cláusula corta, se envía inmediatamente a **Kokoro-82M (ONNX en CPU)** -> `< 45 ms` para generar el primer chunk de audio PCM.
5. **Reproducción:** Buffer circular lock-free hacia `cpal` (local) o WebSocket binario Opus (móvil) -> `< 10 ms`.

**Total estimado (Fin de voz del usuario -> Primer audio de la IA): ~350 ms - 600 ms.**

---

## 2. Presupuesto de Hardware (RX 5700 XT 8GB + Ryzen 7 5700G + 32GB RAM)
Para evitar cuellos de botella de VRAM y *swapping* hacia RAM (lo que destruye la latencia en RDNA 1), la carga se divide estratégicamente entre GPU (Vulkan) y CPU (Zen 3 AVX2):

| Componente | Motor | Aceleración | Uso VRAM | Uso RAM |
| :--- | :--- | :--- | :--- | :--- |
| **VAD** | Silero VAD v5 | CPU (`ort` ONNX) | 0 MB | ~15 MB |
| **STT** | `whisper-large-v3-turbo` (Q5_0) | GPU (Vulkan) | ~650 MB | ~200 MB |
| **LLM** | Modelos 4B–8B (Q4_K_M) | GPU (Vulkan) | ~4.5 - 5.5 GB | ~500 MB |
| **TTS** | Kokoro-82M / Piper | CPU (`ort` ONNX) | 0 MB | ~350 MB |
| **Embeddings** | `all-MiniLM-L6-v2` (Q8) | CPU (`ort` ONNX) | 0 MB | ~90 MB |
| **UI + Core** | Slint + Rust | GPU (Winit/Vulkan) | ~150 MB | ~80 MB |
| **TOTAL** | | | **~5.3 - 6.8 GB / 8 GB** | **~1.3 GB / 32 GB** |

---

## 3. Stack Tecnológico por Capa

### 3.1. Core y Concurrencia (`glossa-core`)
* **Lenguaje:** Rust (Edition 2024).
* **Runtime:** `tokio` (multi-thread) para I/O y red; hilos dedicados de alta prioridad para audio en tiempo real.
* **Algoritmo de Estudio:** **FSRS-5** (Free Spaced Repetition Scheduler) implementado en Rust puro para calcular intervalos óptimos de repaso de vocabulario, estructuras gramaticales y errores recurrentes de pronunciación/gramática.

### 3.2. Interfaz Nativa (`glossa-ui`)
* **Framework:** **Slint** (renderizado nativo GPU, binario ligero, sin navegador embebido, tiempos de compilación rápidos frente a GPUI).
* **Desacoplamiento:** La UI no contiene lógica de IA ni de base de datos; se comunica con `glossa-core` mediante eventos asíncronos.

### 3.3. Motor de Audio, STT y TTS (`glossa-audio`, `glossa-stt`, `glossa-tts`)
* **Audio:** `cpal` para captura/reproducción nativa (WASAPI en Windows, PipeWire/ALSA en Linux) + `rubato` para resampling exacto a 16 kHz (STT) y 24 kHz (TTS).
* **STT:** `whisper.cpp` (backend Vulkan). Se descarta ejecución pesada en CPU para liberar los 16 hilos del Ryzen 5700G para TTS y embeddings.
* **TTS y Acentos:**
  * **Primario:** **Kokoro-82M (ONNX)** — calidad natural, ultra-rápido en CPU, soporta múltiples acentos de inglés (US, UK) y expansión a otros idiomas.
  * **Secundario / Extensible:** **Piper TTS (ONNX)** — catálogo masivo de voces regionales (inglés australiano, escocés, indio, español neutro/España, francés, etc.).

### 3.4. Abstracción de LLM (`glossa-llm`)
* **Protocolo:** Cliente HTTP/SSE compatible con la API de OpenAI (`/v1/chat/completions`), permitiendo conectar sin cambios:
  * `llama-server` (`llama.cpp` Vulkan — gestionado opcionalmente como subproceso por la app).
  * LM Studio, Ollama y vLLM.
* **Modelos Recomendados (8GB VRAM):**
  * *Velocidad extrema:* `Gemma-3-4B-IT` (Q4_K_M / Q6_K).
  * *Equilibrio óptimo enseñanza/velocidad:* `Qwen3-8B-Instruct` o `Qwen2.5-7B-Instruct` (Q4_K_M).

### 3.5. Memoria Persistente (`glossa-memory`)
La IA nunca olvida al estudiante aunque se apague el equipo. Se utiliza una base de datos local **SQLite** con tres capas:
1. **Perfil Estructural (Relacional):** Nivel actual (CEFR A0–C2), idioma objetivo, acento preferido, lista de errores frecuentes (ej. confusión *in/on/at*) y tarjetas FSRS-5.
2. **Resumen de Sesiones:** Al finalizar cada sesión de *speaking*, un prompt asíncrono en segundo plano genera:
   * Reporte de errores cometidos (transcripción vs. forma natural).
   * Recomendaciones de mejora.
   * Plan de estudio para la siguiente sesión.
3. **Memoria Episódica (Vectorial con `sqlite-vec`):** Cada sesión y dato relevante del usuario se guarda como embedding. Al iniciar un nuevo día, el sistema inyecta automáticamente los recuerdos relevantes y el estado del último día en el *System Prompt* (consciente del paso del tiempo).

### 3.6. Arquitectura PC-Host / Cliente Móvil (`glossa-server` + `mobile-web`)
* **Servidor:** `axum` integrado en el ejecutable de escritorio, exponiendo API REST + WebSocket en la red local (LAN / Tailscale).
* **Cliente Móvil:** Aplicación web progresiva (PWA) ligera servida directamente por el PC. El teléfono captura el micrófono, envía audio comprimido (Opus/PCM) por WebSocket al PC, el PC ejecuta todo el pipeline local y devuelve el audio TTS en streaming al teléfono.
