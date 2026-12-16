use crate::AppWindow;
use slint::SharedString;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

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
        if !Path::new(&model_path).exists() || text.trim().is_empty() {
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
                    if let Some(ui) = w.upgrade() {
                        ui.set_call_phase(SharedString::from("TUTOR"));
                    }
                });
            }

            if let Ok(mut piper) = Command::new("./bin/piper/piper")
                .args(["--model", &model_path, "--output_raw"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
            {
                if let Some(mut stdin) = piper.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }

                if let Some(piper_out) = piper.stdout.take()
                    && let Ok(mut player) = Command::new("pw-play")
                        .args(["--raw", "--rate", "22050", "--channels", "1", "--format", "s16", "-"])
                        .stdin(Stdio::from(piper_out))
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                {
                    loop {
                        if generation.load(Ordering::SeqCst) != my_gen {
                            let _ = player.kill();
                            let _ = player.wait();
                            let _ = piper.kill();
                            let _ = piper.wait();
                            return;
                        }
                        match player.try_wait() {
                            Ok(Some(_)) | Err(_) => break,
                            Ok(None) => std::thread::sleep(Duration::from_millis(15)),
                        }
                    }
                }

                let _ = piper.wait();
            }

            // Margen breve anti-eco que sigue respetando interrupciones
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
