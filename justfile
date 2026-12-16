set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]
set shell := ["bash", "-cu"]

import "scripts/just/models.just"
import? "scripts/just/linux.just"
import? "scripts/just/windows.just"

default:
    @just --list

dev mode="debug":
    @just _dev-{{os()}} "{{mode}}"

build:
    cargo build --workspace

release:
    RUSTFLAGS="-C target-cpu=native" cargo build --workspace --release

run-cli:
    cargo run -p orator-cli

check:
    cargo clippy --workspace --all-targets
    cargo test --workspace

llm model_path="models/gemma-4-E4B-it-Q4_K_M.gguf":
    @just _run-llm-{{os()}} "{{model_path}}"

server:
    cargo run -p orator-server

ui:
    cargo run -p orator-ui

app:
    cargo run -p orator-ui
