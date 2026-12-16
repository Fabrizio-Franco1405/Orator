#!/usr/bin/env bash
set -euo pipefail

mkdir -p bin models

if [ ! -x "bin/whisper-server" ]; then
    echo "==> Clonando y compilando whisper.cpp con Vulkan..."
    rm -rf /tmp/whisper.cpp
    git clone --depth 1 https://github.com/ggml-org/whisper.cpp.git /tmp/whisper.cpp
    cmake -S /tmp/whisper.cpp -B /tmp/whisper.cpp/build -DGGML_VULKAN=ON -DCMAKE_BUILD_TYPE=Release
    cmake --build /tmp/whisper.cpp/build --target whisper-server -j "$(nproc)"
    cp /tmp/whisper.cpp/build/bin/whisper-server bin/whisper-server
    chmod +x bin/whisper-server
    rm -rf /tmp/whisper.cpp
fi

if [ ! -f "models/ggml-base.bin" ]; then
    echo "==> Descargando modelo Whisper multilingüe (ggml-base.bin)..."
    curl -L -C - -o models/ggml-base.bin "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin"
fi

echo "==> Whisper (Vulkan) listo en bin/whisper-server"
