use crate::{AppWindow, I18n};
use serde::Deserialize;
use slint::{ComponentHandle, SharedString};
use std::fs;

#[derive(Debug, Deserialize)]
pub struct LocalePack {
    pub nav_overview: String,
    pub nav_speaking: String,
    pub nav_listening: String,
    pub nav_reading: String,
    pub nav_library: String,
    pub nav_progress: String,
    pub nav_hub: String,
    pub nav_settings: String,
    pub engine_on: String,
    pub engine_start: String,
    pub engine_loading: String,
    pub call_active: String,
    pub call_ready: String,
    pub btn_start_call: String,
    pub btn_end_call: String,
    pub btn_mute: String,
    pub btn_unmute: String,
    pub btn_evaluate: String,
    pub lbl_you_said: String,
    pub lbl_tutor: String,
    pub lbl_voice: String,
    pub set_title: String,
    pub set_refresh: String,
    pub set_sec_theme: String,
    pub set_sec_lang: String,
    pub set_app_lang: String,
    pub set_app_lang_desc: String,
    pub set_sec_audio: String,
    pub set_mic: String,
    pub set_mic_desc: String,
    pub set_test_mic: String,
    pub set_stop_test: String,
    pub set_rnnoise: String,
    pub set_rnnoise_desc: String,
    pub set_bargein: String,
    pub set_bargein_desc: String,
    pub set_speakers: String,
    pub set_speakers_desc: String,
    pub set_test_sound: String,
    pub set_sec_ai: String,
    pub set_provider: String,
    pub set_provider_desc: String,
    pub set_voices: String,
    pub set_voices_desc: String,
    pub set_test_voice: String,
}

fn resolve_locale_file(label: &str) -> String {
    match label {
        "Español" => "locales/es.json".to_string(),
        "English (UK)" | "English (US)" => "locales/en.json".to_string(),
        _ => {
            if std::env::var("LANG").unwrap_or_default().starts_with("es") {
                "locales/es.json".to_string()
            } else {
                "locales/en.json".to_string()
            }
        }
    }
}

pub fn apply_locale(ui: &AppWindow, label: &str) {
    let path = resolve_locale_file(label);
    let raw = fs::read_to_string(&path)
        .or_else(|_| fs::read_to_string("locales/en.json"))
        .unwrap_or_default();

    let Ok(p) = serde_json::from_str::<LocalePack>(&raw) else {
        return;
    };

    let g = ui.global::<I18n>();
    g.set_nav_overview(SharedString::from(p.nav_overview));
    g.set_nav_speaking(SharedString::from(p.nav_speaking));
    g.set_nav_listening(SharedString::from(p.nav_listening));
    g.set_nav_reading(SharedString::from(p.nav_reading));
    g.set_nav_library(SharedString::from(p.nav_library));
    g.set_nav_progress(SharedString::from(p.nav_progress));
    g.set_nav_hub(SharedString::from(p.nav_hub));
    g.set_nav_settings(SharedString::from(p.nav_settings));
    g.set_engine_on(SharedString::from(p.engine_on));
    g.set_engine_start(SharedString::from(p.engine_start));
    g.set_engine_loading(SharedString::from(p.engine_loading));
    g.set_call_active(SharedString::from(p.call_active));
    g.set_call_ready(SharedString::from(p.call_ready));
    g.set_btn_start_call(SharedString::from(p.btn_start_call));
    g.set_btn_end_call(SharedString::from(p.btn_end_call));
    g.set_btn_mute(SharedString::from(p.btn_mute));
    g.set_btn_unmute(SharedString::from(p.btn_unmute));
    g.set_btn_evaluate(SharedString::from(p.btn_evaluate));
    g.set_lbl_you_said(SharedString::from(p.lbl_you_said));
    g.set_lbl_tutor(SharedString::from(p.lbl_tutor));
    g.set_lbl_voice(SharedString::from(p.lbl_voice));
    g.set_set_title(SharedString::from(p.set_title));
    g.set_set_refresh(SharedString::from(p.set_refresh));
    g.set_set_sec_theme(SharedString::from(p.set_sec_theme));
    g.set_set_sec_lang(SharedString::from(p.set_sec_lang));
    g.set_set_app_lang(SharedString::from(p.set_app_lang));
    g.set_set_app_lang_desc(SharedString::from(p.set_app_lang_desc));
    g.set_set_sec_audio(SharedString::from(p.set_sec_audio));
    g.set_set_mic(SharedString::from(p.set_mic));
    g.set_set_mic_desc(SharedString::from(p.set_mic_desc));
    g.set_set_test_mic(SharedString::from(p.set_test_mic));
    g.set_set_stop_test(SharedString::from(p.set_stop_test));
    g.set_set_rnnoise(SharedString::from(p.set_rnnoise));
    g.set_set_rnnoise_desc(SharedString::from(p.set_rnnoise_desc));
    g.set_set_bargein(SharedString::from(p.set_bargein));
    g.set_set_bargein_desc(SharedString::from(p.set_bargein_desc));
    g.set_set_speakers(SharedString::from(p.set_speakers));
    g.set_set_speakers_desc(SharedString::from(p.set_speakers_desc));
    g.set_set_test_sound(SharedString::from(p.set_test_sound));
    g.set_set_sec_ai(SharedString::from(p.set_sec_ai));
    g.set_set_provider(SharedString::from(p.set_provider));
    g.set_set_provider_desc(SharedString::from(p.set_provider_desc));
    g.set_set_voices(SharedString::from(p.set_voices));
    g.set_set_voices_desc(SharedString::from(p.set_voices_desc));
    g.set_set_test_voice(SharedString::from(p.set_test_voice));
}
