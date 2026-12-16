#!/usr/bin/env bash
set -euo pipefail

MODEL_PATH="${1:?Uso: llm.sh <ruta_al_modelo.gguf>}"

if [ -n "${LLAMA_SERVER_BIN:-}" ] && [ -x "$LLAMA_SERVER_BIN" ]; then
    BIN="$LLAMA_SERVER_BIN"
elif [ -x "$HOME/Documents/llama.cpp/build/bin/llama-server" ]; then
    BIN="$HOME/Documents/llama.cpp/build/bin/llama-server"
elif [ -x "$HOME/Documents/llama-b12977/llama-server" ]; then
    BIN="$HOME/Documents/llama-b12977/llama-server"
else
    echo "llama-server binary not found." >&2
    exit 1
fi

exec "$BIN" \
    -m "$MODEL_PATH" \
    --port 8080 \
    --host 127.0.0.1 \
    -ngl 99 \
    -np 1 \
    -c 8192 \
    -ctk q8_0 \
    -ctv q8_0 \
    --reasoning-budget 0 \
    --chat-template-kwargs '{"enable_thinking":false}' \
    --flash-attn on
