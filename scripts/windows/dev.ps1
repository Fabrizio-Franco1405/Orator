param(
    [string]$Mode = "debug"
)

$ErrorActionPreference = "Stop"

if ($Mode -eq "release") {
    Write-Host "==> [Windows] Compilando Orator (Release Native)..." -ForegroundColor Cyan
    $env:RUSTFLAGS = "-C target-cpu=native"
    cargo build --workspace --release
    Write-Host "==> [Windows] Ejecutando orator-cli..." -ForegroundColor Green
    .\target\release\orator-cli.exe
} else {
    Write-Host "==> [Windows] Compilando Orator (Debug)..." -ForegroundColor Cyan
    cargo build --workspace
    Write-Host "==> [Windows] Ejecutando orator-cli..." -ForegroundColor Green
    .\target\debug\orator-cli.exe
}
