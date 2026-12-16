#!/usr/bin/env bash
set -euo pipefail
exec ./bin/whisper-server \
    -m models/ggml-base.bin \
    --host 127.0.0.1 \
    --port 8081 \
    -l auto
