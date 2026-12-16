_dev-windows mode:
    powershell -ExecutionPolicy Bypass -File .\scripts\windows\dev.ps1 -Mode "{{mode}}"

_run-llm-windows model_path:
    .\bin\llama-server.exe -m "{{model_path}}" --port 8080 --host 127.0.0.1 -ngl 99 -c 8192 --cache-reuse 256 --flash-attn on
