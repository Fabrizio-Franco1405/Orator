use crate::AppWindow;
use slint::SharedString;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tracing::warn;

#[derive(Clone)]
pub struct TtsPlayer {
    speaking: Arc<AtomicBool>,
    generation: Arc<AtomicU64>,
}

impl TtsPlayer {
    pub fn new() -> Self {
        Self {
            speaking: Arc::new(AtomicBool::new(false)),
            generation: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn is_speaking(&self) -> bool {
        self.speaking.load(Ordering::SeqCst)
    }

    /// Interrumpe inmediatamente cualquier reproducción en curso (< 20 ms).
    pub fn stop_now(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.speaking.store(false, Ordering::SeqCst);
    }

    pub fn speak_async(
        &self,
        text: String,
        voice_stem: String,
        ui_weak: Option<slint::Weak<AppWindow>>,
    ) {
        let model_path = format!("models/voices/{voice_stem}.onnx");
        if text.trim().is_empty() {
            return;
        }
        if !Path::new(&model_path).exists() {
            if let Some(weak) = ui_weak {
                let msg = format!("Voice model not found: {model_path}");
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak.upgrade() {
                        ui.set_error_banner(SharedString::from(msg));
                    }
                });
            }
            return;
        }

        let my_gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let speaking = self.speaking.clone();
        let generation = self.generation.clone();

        std::thread::spawn(move || {
            speaking.store(true, Ordering::SeqCst);
            if let Some(ref weak) = ui_weak {
                let w = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = w.upgrade()
                        && ui.get_call_active()
                    {
                        ui.set_call_phase(SharedString::from("TUTOR"));
                    }
                });
            }

            let wav_path = format!("/tmp/orator_tts_{my_gen}.wav");

            let synth_res = Command::new("./bin/piper/piper")
                .args(["--model", &model_path, "--output_file", &wav_path])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn();

            match synth_res {
                Ok(mut piper) => {
                    if let Some(mut stdin) = piper.stdin.take() {
                        let _ = stdin.write_all(text.as_bytes());
                    }
                    match piper.wait_with_output() {
                        Ok(out) if out.status.success() && Path::new(&wav_path).exists() => {
                            if generation.load(Ordering::SeqCst) == my_gen
                                && let Ok(mut player) = Command::new("pw-play")
                                    .arg(&wav_path)
                                    .stdout(Stdio::null())
                                    .stderr(Stdio::null())
                                    .spawn()
                            {
                                loop {
                                    if generation.load(Ordering::SeqCst) != my_gen {
                                        let _ = player.kill();
                                        let _ = player.wait();
                                        break;
                                    }
                                    match player.try_wait() {
                                        Ok(Some(_)) | Err(_) => break,
                                        Ok(None) => std::thread::sleep(Duration::from_millis(15)),
                                    }
                                }
                            }
                        }
                        Ok(out) => {
                            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                            warn!(voice = %voice_stem, error = %err, "Piper synthesis failed");
                            if let Some(ref weak) = ui_weak {
                                let w = weak.clone();
                                let msg = format!("This voice ({voice_stem}) is not compatible with the current Piper runtime. Please choose another voice.");
                                let _ = slint::invoke_from_event_loop(move || {
                                    if let Some(ui) = w.upgrade() {
                                        ui.set_error_banner(SharedString::from(msg));
                                    }
                                });
                            }
                        }
                        Err(e) => warn!(error = %e, "Failed waiting for Piper"),
                    }
                }
                Err(e) => {
                    warn!(error = %e, "Could not launch Piper");
                    if let Some(ref weak) = ui_weak {
                        let w = weak.clone();
                        let msg = format!("Could not launch Piper TTS: {e}");
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(ui) = w.upgrade() {
                                ui.set_error_banner(SharedString::from(msg));
                            }
                        });
                    }
                }
            }

            let _ = std::fs::remove_file(&wav_path);

            for _ in 0..6 {
                if generation.load(Ordering::SeqCst) != my_gen {
                    return;
                }
                std::thread::sleep(Duration::from_millis(25));
            }

            if generation.load(Ordering::SeqCst) == my_gen {
                speaking.store(false, Ordering::SeqCst);
                if let Some(weak) = ui_weak {
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = weak.upgrade()
                            && ui.get_call_active()
                        {
                            ui.set_call_phase(SharedString::from("LISTENING"));
                        }
                    });
                }
            }
        });
    }
}
