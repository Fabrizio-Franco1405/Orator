use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

const SETTINGS_PATH: &str = "data/ui_settings.json";

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiSettings {
    pub theme_index: i32,
    pub ui_language: String,
    pub practice_accent: String,
    pub input_device: String,
    pub output_device: String,
    pub provider: String,
    pub voice: String,
    #[serde(default = "default_true")]
    pub noise_suppression: bool,
    #[serde(default = "default_true")]
    pub barge_in: bool,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            theme_index: 0,
            ui_language: "System Default (OS)".to_string(),
            practice_accent: "English (US)".to_string(),
            input_device: String::new(),
            output_device: String::new(),
            provider: "llama.cpp (Vulkan)".to_string(),
            voice: String::new(),
            noise_suppression: true,
            barge_in: true,
        }
    }
}

impl UiSettings {
    pub fn load() -> Self {
        fs::read_to_string(SETTINGS_PATH)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Some(parent) = Path::new(SETTINGS_PATH).parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(SETTINGS_PATH, json);
        }
    }
}
