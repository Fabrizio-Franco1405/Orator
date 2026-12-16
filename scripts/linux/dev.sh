#!/usr/bin/env bash
set -euo pipefail

MODE="${1:-debug}"

if [ "$MODE" = "release" ]; then
    echo "==> [Linux] Compilando Orator (Release Native)..."
    RUSTFLAGS="-C target-cpu=native" cargo build --workspace --release
    echo "==> [Linux] Ejecutando orator-cli..."
    ./target/release/orator-cli
else
    echo "==> [Linux] Compilando Orator (Debug)..."
    cargo build --workspace
    echo "==> [Linux] Ejecutando orator-cli..."
    ./target/debug/orator-cli
fi
