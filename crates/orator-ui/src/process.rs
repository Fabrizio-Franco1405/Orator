use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use tracing::{info, warn};

pub struct LocalLlmManager {
    llm_child: Mutex<Option<Child>>,
    stt_child: Mutex<Option<Child>>,
}

impl LocalLlmManager {
    pub fn new() -> Self {
        Self {
            llm_child: Mutex::new(None),
            stt_child: Mutex::new(None),
        }
    }

    pub fn start(&self, model_path: &str) -> Result<(), String> {
        let mut llm_guard = self.llm_child.lock().map_err(|_| "Internal lock error".to_string())?;
        if llm_guard.is_none() {
            let child = if cfg!(target_os = "windows") {
                Command::new("./bin/llama-server.exe")
                    .args([
                        "-m", model_path, "--port", "8080", "--host", "127.0.0.1",
                        "-ngl", "99", "-np", "1", "-c", "8192", "-ctk", "q8_0", "-ctv", "q8_0",
                        "--reasoning-budget", "0", "--flash-attn", "on",
                    ])
                    .stdout(Stdio::null())
                    .stderr(Stdio::piped())
                    .spawn()
                    .map_err(|e| format!("Could not launch local LLM engine: {e}"))?
            } else {
                Command::new("./scripts/linux/llm.sh")
                    .arg(model_path)
                    .stdout(Stdio::null())
                    .stderr(Stdio::piped())
                    .spawn()
                    .map_err(|e| format!("Could not launch local LLM engine: {e}"))?
            };
            info!(pid = child.id(), "Local llama-server started");
            *llm_guard = Some(child);
        }

        let mut stt_guard = self.stt_child.lock().map_err(|_| "Internal lock error".to_string())?;
        if stt_guard.is_none() && std::path::Path::new("./bin/whisper-server").exists() {
            let stt = Command::new("./scripts/linux/stt.sh")
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| format!("Could not launch whisper-server: {e}"))?;
            info!(pid = stt.id(), "Local whisper-server (Vulkan) started");
            *stt_guard = Some(stt);
        }

        Ok(())
    }

    pub fn check_early_exit(&self) -> Option<String> {
        let mut guard = self.llm_child.lock().ok()?;
        let child = guard.as_mut()?;
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut err_buf = String::new();
                if let Some(mut stderr) = child.stderr.take() {
                    let _ = stderr.read_to_string(&mut err_buf);
                }
                *guard = None;
                let detail = err_buf
                    .lines()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("Process exited unexpectedly");
                Some(format!("LLM engine stopped ({status}): {detail}"))
            }
            _ => None,
        }
    }

    pub fn check_stt_early_exit(&self) -> Option<String> {
        let mut guard = self.stt_child.lock().ok()?;
        let child = guard.as_mut()?;
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut err_buf = String::new();
                if let Some(mut stderr) = child.stderr.take() {
                    let _ = stderr.read_to_string(&mut err_buf);
                }
                *guard = None;
                let detail = err_buf
                    .lines()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("Whisper exited unexpectedly");
                Some(format!("Whisper STT stopped ({status}): {detail}"))
            }
            _ => None,
        }
    }

    pub fn stop(&self) {
        if let Ok(mut guard) = self.llm_child.lock()
            && let Some(mut child) = guard.take()
        {
            info!(pid = child.id(), "Stopping llama-server and releasing GPU VRAM");
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Ok(mut guard) = self.stt_child.lock()
            && let Some(mut child) = guard.take()
        {
            info!(pid = child.id(), "Stopping whisper-server and releasing GPU VRAM");
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for LocalLlmManager {
    fn drop(&mut self) {
        self.stop();
        warn!("LocalLlmManager dropped: VRAM cleanup completed");
    }
}
