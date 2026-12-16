mod process;
mod settings;
mod stt_bridge;
mod tts_player;
mod voice;

use anyhow::Result;
use orator_audio::{
    list_input_devices, list_output_devices, play_test_tone, set_active_input_device,
    set_active_output_device, AudioCapture, NeuralDenoiser, RNNOISE_SAMPLE_RATE,
};
use orator_core::{spawn_engine, AppConfig, EngineCommand, EngineEvent};
use process::LocalLlmManager;
use settings::UiSettings;
use slint::{ModelRc, SharedString, VecModel};
use std::env;
use std::fs;
use std::net::TcpStream;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::error::TryRecvError;
use tracing::info;
use tracing_subscriber::EnvFilter;
use tts_player::TtsPlayer;
use voice::{NeuralVoiceDetector, VadUpdate};

slint::include_modules!();

fn resolve_i18n_code(label: &str) -> SharedString {
    let code = match label {
        "Español" => "es",
        "English (UK)" => "en-GB",
        "English (US)" => "en-US",
        _ => {
            if std::env::var("LANG").unwrap_or_default().starts_with("es") {
                "es"
            } else {
                "en-US"
            }
        }
    };
    SharedString::from(code)
}

fn scan_installed_voices() -> Vec<String> {
    let dir = Path::new("models/voices");
    let mut voices = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("onnx")
                && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
            {
                voices.push(stem.to_string());
            }
        }
    }
    voices.sort();
    if voices.is_empty() {
        voices.push("No voice packs in models/voices/".to_string());
    }
    voices
}

fn to_slint_model(items: Vec<String>) -> ModelRc<SharedString> {
    let shared: Vec<SharedString> = items.into_iter().map(SharedString::from).collect();
    ModelRc::from(Rc::new(VecModel::from(shared)))
}

fn populate_hardware_and_voices(ui: &AppWindow, saved: &mut UiSettings) {
    let inputs = list_input_devices();
    let outputs = list_output_devices();
    let voices = scan_installed_voices();

    let chosen_in = if inputs.contains(&saved.input_device) {
        saved.input_device.clone()
    } else {
        inputs.first().cloned().unwrap_or_default()
    };
    let chosen_out = if outputs.contains(&saved.output_device) {
        saved.output_device.clone()
    } else {
        outputs.first().cloned().unwrap_or_default()
    };
    let chosen_voice = if voices.contains(&saved.voice) {
        saved.voice.clone()
    } else {
        voices.first().cloned().unwrap_or_default()
    };

    ui.set_input_devices(to_slint_model(inputs));
    ui.set_output_devices(to_slint_model(outputs));
    ui.set_available_voices(to_slint_model(voices));

    ui.set_selected_input(SharedString::from(chosen_in.as_str()));
    ui.set_selected_output(SharedString::from(chosen_out.as_str()));
    ui.set_selected_voice(SharedString::from(chosen_voice.as_str()));
    ui.set_language_label(SharedString::from(saved.practice_accent.as_str()));
    ui.set_selected_ui_language(SharedString::from(saved.ui_language.as_str()));
    ui.set_noise_suppression(saved.noise_suppression);
    ui.set_barge_in(saved.barge_in);

    if saved.voice != chosen_voice {
        saved.voice = chosen_voice;
        saved.save();
    }
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("orator=info".parse()?))
        .init();

    let config_path = env::args()
        .nth(1)
        .or_else(|| env::var("ORATOR_CONFIG").ok())
        .unwrap_or_else(|| "config/orator.toml".to_string());

    let config = AppConfig::from_file(&config_path)?;
    let health_url = format!("{}/models", config.llm.base_url.trim_end_matches("/"));
    let default_model_path = "models/gemma-4-E4B-it-Q4_K_M.gguf".to_string();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;

    let handle = rt.block_on(async { spawn_engine(config) })?;
    let cmd_tx = handle.cmd_tx.clone();
    let mut event_rx = handle.event_rx;
    let llm_manager = Arc::new(LocalLlmManager::new());
    let tts_player = TtsPlayer::new();

    let call_running = Arc::new(AtomicBool::new(false));
    let mic_test_running = Arc::new(AtomicBool::new(false));
    let mic_muted_flag = Arc::new(AtomicBool::new(false));
    let ignore_llm_reply = Arc::new(AtomicBool::new(false));
    let ui_settings = Arc::new(Mutex::new(UiSettings::load()));

    let (init_ns, init_barge) = {
        let s = ui_settings.lock().unwrap();
        (s.noise_suppression, s.barge_in)
    };
    let noise_suppression_flag = Arc::new(AtomicBool::new(init_ns));
    let barge_in_flag = Arc::new(AtomicBool::new(init_barge));

    let ui = AppWindow::new()?;
    {
        let mut saved = ui_settings.lock().unwrap();
        ui.global::<Theme>().set_active_theme(saved.theme_index);
        ui.global::<I18n>()
            .set_lang(resolve_i18n_code(&saved.ui_language));
        populate_hardware_and_voices(&ui, &mut saved);
    }

    {
        let mute_flag = mic_muted_flag.clone();
        ui.on_mute_changed(move |muted| {
            mute_flag.store(muted, Ordering::SeqCst);
        });
    }

    {
        let ns_flag = noise_suppression_flag.clone();
        let st = ui_settings.clone();
        ui.on_noise_suppression_changed(move |enabled| {
            ns_flag.store(enabled, Ordering::SeqCst);
            if let Ok(mut s) = st.lock() {
                s.noise_suppression = enabled;
                s.save();
            }
        });
    }

    {
        let bi_flag = barge_in_flag.clone();
        let st = ui_settings.clone();
        ui.on_barge_in_changed(move |enabled| {
            bi_flag.store(enabled, Ordering::SeqCst);
            if let Ok(mut s) = st.lock() {
                s.barge_in = enabled;
                s.save();
            }
        });
    }

    // Prueba de micrófono en vivo a 48 kHz pasando por RNNoise (permite comparar ON vs OFF con el ventilador)
    {
        let ui_weak = ui.as_weak();
        let test_flag = mic_test_running.clone();
        let ns_flag = noise_suppression_flag.clone();
        ui.on_toggle_mic_test(move || {
            let Some(ui) = ui_weak.upgrade() else { return; };
            let next = !ui.get_testing_mic();
            ui.set_testing_mic(next);
            test_flag.store(next, Ordering::SeqCst);

            if !next {
                ui.set_mic_level(0.0);
                return;
            }

            let selected_mic = ui.get_selected_input().to_string();
            set_active_input_device(&selected_mic);

            let flag_bg = test_flag.clone();
            let ns_bg = ns_flag.clone();
            let ui_bg = ui_weak.clone();

            std::thread::spawn(move || {
                let capture_res = if cfg!(target_os = "linux") {
                    AudioCapture::start_with_device(Some("pipewire"), RNNOISE_SAMPLE_RATE)
                        .or_else(|_| AudioCapture::start(RNNOISE_SAMPLE_RATE))
                } else {
                    AudioCapture::start_with_device(Some(&selected_mic), RNNOISE_SAMPLE_RATE)
                };

                let mut capture = match capture_res {
                    Ok(c) => c,
                    Err(e) => {
                        let msg = format!("Mic test error: {e}");
                        flag_bg.store(false, Ordering::SeqCst);
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(ui) = ui_bg.upgrade() {
                                ui.set_testing_mic(false);
                                ui.set_mic_level(0.0);
                                ui.set_error_banner(SharedString::from(msg));
                            }
                        });
                        return;
                    }
                };

                let mut denoiser = NeuralDenoiser::new(ns_bg.load(Ordering::SeqCst));
                let mut last_push = Instant::now();

                while flag_bg.load(Ordering::SeqCst) {
                    denoiser.set_enabled(ns_bg.load(Ordering::SeqCst));
                    match capture.rx.try_recv() {
                        Ok(frame) => {
                            let processed = denoiser.process_48k(&frame);
                            if let Some(last) = processed.last()
                                && last_push.elapsed() >= Duration::from_millis(40)
                            {
                                last_push = Instant::now();
                                let level = (last.rms * 14.0).clamp(0.0, 1.0);
                                let ui_lvl = ui_bg.clone();
                                let _ = slint::invoke_from_event_loop(move || {
                                    if let Some(ui) = ui_lvl.upgrade() {
                                        ui.set_mic_level(level);
                                    }
                                });
                            }
                        }
                        Err(TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(15)),
                        Err(TryRecvError::Disconnected) => break,
                    }
                }
            });
        });
    }

    // Prueba de audífonos / parlantes
    {
        let ui_weak = ui.as_weak();
        ui.on_test_output_audio(move || {
            let Some(ui) = ui_weak.upgrade() else { return; };
            let selected_out = ui.get_selected_output().to_string();
            set_active_output_device(&selected_out);
            let ui_err = ui_weak.clone();
            std::thread::spawn(move || {
                let res = if cfg!(target_os = "linux") {
                    play_test_tone(Some("pipewire")).or_else(|_| play_test_tone(None))
                } else {
                    play_test_tone(Some(&selected_out))
                };
                if let Err(e) = res {
                    let msg = format!("Audio output test error: {e}");
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = ui_err.upgrade() {
                            ui.set_error_banner(SharedString::from(msg));
                        }
                    });
                }
            });
        });
    }

    // Prueba de voz con Piper (interrumpible si pulsas dos veces)
    {
        let ui_weak = ui.as_weak();
        let player = tts_player.clone();
        ui.on_test_voice_sample(move || {
            let Some(ui) = ui_weak.upgrade() else { return; };
            let voice = ui.get_selected_voice().to_string();
            let out = ui.get_selected_output().to_string();
            set_active_output_device(&out);
            player.speak_async(
                "Hello! I am Orator, your local language tutor. How are you today?".to_string(),
                voice,
                None,
            );
        });
    }

    // Persistencia de tema, idiomas, audio y voces
    {
        let st = ui_settings.clone();
        ui.on_theme_changed(move |idx| {
            if let Ok(mut s) = st.lock() {
                s.theme_index = idx;
                s.save();
            }
        });
    }

    {
        let st = ui_settings.clone();
        let ui_weak = ui.as_weak();
        ui.on_ui_language_changed(move |lang| {
            let label = lang.to_string();
            if let Some(ui) = ui_weak.upgrade() {
                ui.global::<I18n>().set_lang(resolve_i18n_code(&label));
            }
            if let Ok(mut s) = st.lock() {
                s.ui_language = label;
                s.save();
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let st = ui_settings.clone();
        ui.on_refresh_hardware(move || {
            if let Some(ui) = ui_weak.upgrade()
                && let Ok(mut saved) = st.lock()
            {
                populate_hardware_and_voices(&ui, &mut saved);
            }
        });
    }

    {
        let st = ui_settings.clone();
        ui.on_input_device_changed(move |dev| {
            let name = dev.to_string();
            set_active_input_device(&name);
            if let Ok(mut s) = st.lock() {
                s.input_device = name;
                s.save();
            }
        });
    }

    {
        let st = ui_settings.clone();
        ui.on_output_device_changed(move |dev| {
            let name = dev.to_string();
            set_active_output_device(&name);
            if let Ok(mut s) = st.lock() {
                s.output_device = name;
                s.save();
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let st = ui_settings.clone();
        ui.on_accent_changed(move |accent| {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_language_label(accent.clone());
            }
            if let Ok(mut s) = st.lock() {
                s.practice_accent = accent.to_string();
                s.save();
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let st = ui_settings.clone();
        ui.on_provider_changed(move |provider| {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_status_label(SharedString::from(format!("Provider: {provider}")));
            }
            if let Ok(mut s) = st.lock() {
                s.provider = provider.to_string();
                s.save();
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let st = ui_settings.clone();
        ui.on_voice_changed(move |voice| {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_live_caption(SharedString::from(format!("Selected voice: {voice}")));
            }
            if let Ok(mut s) = st.lock() {
                s.voice = voice.to_string();
                s.save();
            }
        });
    }

    // Encender / Apagar motores locales (llama-server + whisper-server)
    {
        let manager = llm_manager.clone();
        let player = tts_player.clone();
        let ui_weak = ui.as_weak();
        let rt_handle = rt.handle().clone();
        let health_endpoint = health_url.clone();
        let model_path = default_model_path.clone();
        let tx = cmd_tx.clone();
        let call_flag = call_running.clone();

        ui.on_toggle_engine(move || {
            let Some(ui) = ui_weak.upgrade() else { return; };

            if ui.get_engine_ready() {
                call_flag.store(false, Ordering::SeqCst);
                player.stop_now();
                manager.stop();
                ui.set_engine_ready(false);
                ui.set_call_active(false);
                ui.set_call_mic_level(0.0);
                ui.set_call_phase(SharedString::from("IDLE"));
                ui.set_status_label(SharedString::from("Engine Offline"));
                return;
            }

            ui.set_engine_loading(true);
            ui.set_error_banner(SharedString::from(""));
            ui.set_status_label(SharedString::from("Loading Models..."));

            if let Err(err_msg) = manager.start(&model_path) {
                ui.set_engine_loading(false);
                ui.set_status_label(SharedString::from("Engine Offline"));
                ui.set_error_banner(SharedString::from(err_msg));
                return;
            }

            let ui_poll = ui_weak.clone();
            let url = health_endpoint.clone();
            let mgr_poll = manager.clone();
            let cmd_tx_poll = tx.clone();

            rt_handle.spawn(async move {
                let client = reqwest::Client::new();
                for _ in 0..40 {
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    if let Some(err_detail) = mgr_poll.check_early_exit() {
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(ui) = ui_poll.upgrade() {
                                ui.set_engine_loading(false);
                                ui.set_engine_ready(false);
                                ui.set_status_label(SharedString::from("Engine Offline"));
                                ui.set_error_banner(SharedString::from(err_detail));
                            }
                        });
                        return;
                    }
                    if let Ok(resp) = client.get(&url).send().await
                        && resp.status().is_success()
                    {
                        let stt_warning = if let Some(stt_err) = mgr_poll.check_stt_early_exit() {
                            Some(stt_err)
                        } else if TcpStream::connect("127.0.0.1:8081").is_err() {
                            Some("Whisper STT is not listening on port 8081. Check bin/whisper-server.".to_string())
                        } else {
                            None
                        };

                        let _ = cmd_tx_poll.send(EngineCommand::StartSession).await;
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(ui) = ui_poll.upgrade() {
                                ui.set_engine_loading(false);
                                ui.set_engine_ready(true);
                                ui.set_status_label(SharedString::from("Engine Ready (Vulkan)"));
                                if let Some(warn_msg) = stt_warning {
                                    ui.set_error_banner(SharedString::from(warn_msg));
                                }
                            }
                        });
                        return;
                    }
                }

                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_poll.upgrade() {
                        ui.set_engine_loading(false);
                        ui.set_engine_ready(false);
                        ui.set_status_label(SharedString::from("Engine Offline"));
                        ui.set_error_banner(SharedString::from(
                            "The local AI engine took too long to respond. Verify your model file in models/.",
                        ));
                    }
                });
            });
        });
    }

    // Llamada real bidireccional: Mic 48 kHz -> RNNoise + VAD + Barge-in -> Whisper -> Gemma 4 -> Piper TTS
    {
        let ui_weak = ui.as_weak();
        let call_flag = call_running.clone();
        let test_flag = mic_test_running.clone();
        let mute_flag = mic_muted_flag.clone();
        let ns_flag = noise_suppression_flag.clone();
        let bi_flag = barge_in_flag.clone();
        let ignore_flag = ignore_llm_reply.clone();
        let player = tts_player.clone();
        let tx_call = cmd_tx.clone();
        let rt_call = rt.handle().clone();

        ui.on_toggle_call(move || {
            let Some(ui) = ui_weak.upgrade() else { return; };
            let next = !ui.get_call_active();
            ui.set_call_active(next);
            call_flag.store(next, Ordering::SeqCst);

            if !next {
                player.stop_now();
                ui.set_call_mic_level(0.0);
                ui.set_call_phase(SharedString::from("IDLE"));
                ui.set_live_caption(SharedString::from(
                    "Call paused. Press Start Call to resume or Evaluate Session for feedback.",
                ));
                return;
            }

            if ui.get_testing_mic() {
                test_flag.store(false, Ordering::SeqCst);
                ui.set_testing_mic(false);
                ui.set_mic_level(0.0);
            }

            let selected_mic = ui.get_selected_input().to_string();
            let selected_out = ui.get_selected_output().to_string();
            set_active_input_device(&selected_mic);
            set_active_output_device(&selected_out);

            ignore_flag.store(false, Ordering::SeqCst);
            ui.set_call_phase(SharedString::from("TUTOR"));
            ui.set_live_caption(SharedString::from(format!(
                "Connected on {selected_mic} (RNNoise 48 kHz). Starting tutor greeting..."
            )));

            let _ = tx_call.try_send(EngineCommand::SendMessage {
                text: "Start the voice call with a short friendly greeting.".to_string(),
            });

            let flag_bg = call_flag.clone();
            let mute_bg = mute_flag.clone();
            let ns_bg = ns_flag.clone();
            let bi_bg = bi_flag.clone();
            let ignore_bg = ignore_flag.clone();
            let player_bg = player.clone();
            let ui_bg = ui_weak.clone();
            let tx_stt = tx_call.clone();
            let rt_stt = rt_call.clone();

            std::thread::spawn(move || {
                let capture_res = if cfg!(target_os = "linux") {
                    AudioCapture::start_with_device(Some("pipewire"), RNNOISE_SAMPLE_RATE)
                        .or_else(|_| AudioCapture::start(RNNOISE_SAMPLE_RATE))
                } else {
                    AudioCapture::start_with_device(Some(&selected_mic), RNNOISE_SAMPLE_RATE)
                };

                let mut capture = match capture_res {
                    Ok(c) => c,
                    Err(e) => {
                        let msg = format!("Microphone error: {e}");
                        flag_bg.store(false, Ordering::SeqCst);
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(ui) = ui_bg.upgrade() {
                                ui.set_call_active(false);
                                ui.set_error_banner(SharedString::from(msg));
                            }
                        });
                        return;
                    }
                };

                let mut detector = NeuralVoiceDetector::new(
                    ns_bg.load(Ordering::SeqCst),
                    bi_bg.load(Ordering::SeqCst),
                );
                let mut last_meter_push = Instant::now();
                let mut in_hearing_ui = false;

                while flag_bg.load(Ordering::SeqCst) {
                    detector.set_options(
                        ns_bg.load(Ordering::SeqCst),
                        bi_bg.load(Ordering::SeqCst),
                    );

                    match capture.rx.try_recv() {
                        Ok(frame) => {
                            if mute_bg.load(Ordering::SeqCst) {
                                detector.reset();
                                in_hearing_ui = false;
                                continue;
                            }

                            let tutor_speaking = player_bg.is_speaking();
                            let updates = detector.push_48k(&frame, tutor_speaking);

                            for upd in updates {
                                match upd {
                                    VadUpdate::Listening(lvl) => {
                                        if in_hearing_ui && !tutor_speaking {
                                            in_hearing_ui = false;
                                            let ui_p = ui_bg.clone();
                                            let _ = slint::invoke_from_event_loop(move || {
                                                if let Some(ui) = ui_p.upgrade() {
                                                    ui.set_call_phase(SharedString::from("LISTENING"));
                                                }
                                            });
                                        }
                                        if last_meter_push.elapsed() >= Duration::from_millis(45) {
                                            last_meter_push = Instant::now();
                                            let ui_m = ui_bg.clone();
                                            let _ = slint::invoke_from_event_loop(move || {
                                                if let Some(ui) = ui_m.upgrade() {
                                                    ui.set_call_mic_level(lvl);
                                                }
                                            });
                                        }
                                    }
                                    VadUpdate::BargeIn(lvl) => {
                                        info!("Barge-in triggered: interrupting tutor playback immediately");
                                        player_bg.stop_now();
                                        ignore_bg.store(true, Ordering::SeqCst);
                                        in_hearing_ui = true;
                                        let ui_b = ui_bg.clone();
                                        let _ = slint::invoke_from_event_loop(move || {
                                            if let Some(ui) = ui_b.upgrade() {
                                                ui.set_call_phase(SharedString::from("HEARING"));
                                                ui.set_call_mic_level(lvl);
                                                ui.set_live_caption(SharedString::from(
                                                    "Listening to you...",
                                                ));
                                            }
                                        });
                                    }
                                    VadUpdate::Speaking(lvl) => {
                                        if !in_hearing_ui {
                                            in_hearing_ui = true;
                                            let ui_p = ui_bg.clone();
                                            let _ = slint::invoke_from_event_loop(move || {
                                                if let Some(ui) = ui_p.upgrade() {
                                                    ui.set_call_phase(SharedString::from("HEARING"));
                                                }
                                            });
                                        }
                                        if last_meter_push.elapsed() >= Duration::from_millis(45) {
                                            last_meter_push = Instant::now();
                                            let ui_m = ui_bg.clone();
                                            let _ = slint::invoke_from_event_loop(move || {
                                                if let Some(ui) = ui_m.upgrade() {
                                                    ui.set_call_mic_level(lvl);
                                                }
                                            });
                                        }
                                    }
                                    VadUpdate::UtteranceReady(utterance) => {
                                        in_hearing_ui = false;
                                        info!(
                                            samples = utterance.len(),
                                            "Captured denoised utterance, sending to Whisper"
                                        );
                                        let ui_cap = ui_bg.clone();
                                        let tx_send = tx_stt.clone();
                                        let ign_res = ignore_bg.clone();
                                        let ply_res = player_bg.clone();
                                        let _ = slint::invoke_from_event_loop(move || {
                                            if let Some(ui) = ui_cap.upgrade() {
                                                ui.set_call_phase(SharedString::from("STT"));
                                                ui.set_call_mic_level(0.0);
                                                ui.set_live_caption(SharedString::from(
                                                    "Transcribing your voice...",
                                                ));
                                            }
                                        });

                                        let ui_res = ui_bg.clone();
                                        rt_stt.spawn(async move {
                                            match stt_bridge::transcribe_pcm_16k(&utterance).await {
                                                Ok(text) if !text.is_empty() => {
                                                    info!(transcript = %text, "Whisper transcription ready");
                                                    ply_res.stop_now();
                                                    ign_res.store(false, Ordering::SeqCst);
                                                    let shown = format!("You: {text}");
                                                    let _ = slint::invoke_from_event_loop(move || {
                                                        if let Some(ui) = ui_res.upgrade() {
                                                            ui.set_call_phase(SharedString::from("THINKING"));
                                                            ui.set_live_caption(SharedString::from(shown));
                                                        }
                                                    });
                                                    let _ = tx_send
                                                        .send(EngineCommand::SendMessage { text })
                                                        .await;
                                                }
                                                Ok(_) => {
                                                    let _ = slint::invoke_from_event_loop(move || {
                                                        if let Some(ui) = ui_res.upgrade() {
                                                            ui.set_call_phase(SharedString::from("LISTENING"));
                                                        }
                                                    });
                                                }
                                                Err(err) => {
                                                    let _ = slint::invoke_from_event_loop(move || {
                                                        if let Some(ui) = ui_res.upgrade() {
                                                            ui.set_call_phase(SharedString::from("LISTENING"));
                                                            ui.set_error_banner(SharedString::from(err));
                                                        }
                                                    });
                                                }
                                            }
                                        });
                                    }
                                }
                            }
                        }
                        Err(TryRecvError::Empty) => {
                            std::thread::sleep(Duration::from_millis(10));
                        }
                        Err(TryRecvError::Disconnected) => break,
                    }
                }
            });
        });
    }

    {
        let tx = cmd_tx.clone();
        let ui_weak = ui.as_weak();
        let call_flag = call_running.clone();
        let player = tts_player.clone();
        ui.on_finish_session(move || {
            call_flag.store(false, Ordering::SeqCst);
            player.stop_now();
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_call_active(false);
                ui.set_call_mic_level(0.0);
                ui.set_call_phase(SharedString::from("IDLE"));
                ui.set_is_busy(true);
                ui.set_status_label(SharedString::from("Evaluating session..."));
            }
            let _ = tx.try_send(EngineCommand::EndSessionWithAnalysis);
        });
    }

    {
        let tx = cmd_tx.clone();
        let ui_weak = ui.as_weak();
        ui.on_new_session(move || {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_show_report(false);
                ui.set_is_busy(false);
                ui.set_live_caption(SharedString::from(
                    "Press Start Call to begin your speaking session.",
                ));
            }
            let _ = tx.try_send(EngineCommand::StartSession);
        });
    }

    // Eventos desde orator-core -> subtítulos en vivo + Piper TTS interrumpible
    let ui_weak = ui.as_weak();
    let st_events = ui_settings.clone();
    let player_events = tts_player.clone();
    let ignore_events = ignore_llm_reply.clone();
    rt.spawn(async move {
        let mut current_reply = String::new();
        while let Ok(event) = event_rx.recv().await {
            let ui_handle = ui_weak.clone();
            match event {
                EngineEvent::AssistantFirstToken { text, .. } => {
                    if ignore_events.load(Ordering::SeqCst) {
                        continue;
                    }
                    current_reply.clear();
                    current_reply.push_str(&text);
                    let cap = current_reply.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = ui_handle.upgrade() {
                            ui.set_live_caption(SharedString::from(cap));
                        }
                    });
                }
                EngineEvent::AssistantToken(token) => {
                    if ignore_events.load(Ordering::SeqCst) {
                        continue;
                    }
                    current_reply.push_str(&token);
                    let cap = current_reply.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = ui_handle.upgrade() {
                            ui.set_live_caption(SharedString::from(cap));
                        }
                    });
                }
                EngineEvent::AssistantTurnComplete { .. } => {
                    if ignore_events.load(Ordering::SeqCst) {
                        continue;
                    }
                    let text_to_speak = current_reply.clone();
                    let voice = st_events
                        .lock()
                        .map(|s| s.voice.clone())
                        .unwrap_or_default();
                    if !text_to_speak.trim().is_empty() {
                        player_events.speak_async(text_to_speak, voice, Some(ui_handle));
                    }
                }
                EngineEvent::SessionReportReady(report) => {
                    let _ = slint::invoke_from_event_loop(move || {
                        let Some(ui) = ui_handle.upgrade() else { return; };
                        ui.set_report_summary(SharedString::from(report.summary));
                        let mut details = String::new();
                        for m in report.mistakes {
                            details.push_str(&format!(
                                "- {} -> {} ({})\n",
                                m.spoken, m.corrected, m.explanation
                            ));
                        }
                        if details.is_empty() {
                            details.push_str("No errors detected in this session.\n");
                        }
                        ui.set_report_details(SharedString::from(details));
                        ui.set_show_report(true);
                        ui.set_is_busy(false);
                        ui.set_status_label(SharedString::from("Engine Ready (Vulkan)"));
                    });
                }
                EngineEvent::Error(_) => {
                    let _ = slint::invoke_from_event_loop(move || {
                        let Some(ui) = ui_handle.upgrade() else { return; };
                        ui.set_is_busy(false);
                        ui.set_error_banner(SharedString::from(
                            "Unable to reach the local AI engine. Make sure it is running before evaluating.",
                        ));
                    });
                }
                _ => {}
            }
        }
    });

    ui.run()?;

    call_running.store(false, Ordering::SeqCst);
    mic_test_running.store(false, Ordering::SeqCst);
    tts_player.stop_now();
    let _ = cmd_tx.try_send(EngineCommand::Shutdown);
    llm_manager.stop();
    Ok(())
}
