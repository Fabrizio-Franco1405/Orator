use crate::error::OratorError;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    pub session: SessionConfig,
    pub llm: LlmConfig,
    pub audio: AudioConfig,
    pub memory: MemoryConfig,
    #[serde(default)]
    pub server: ServerConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionConfig {
    pub target_language: String,
    pub accent: String,
    pub user_level: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LlmConfig {
    pub provider: String,
    pub base_url: String,
    pub model: String,
    pub temperature: f32,
    pub max_tokens: Option<u32>,
    pub timeout_ms: u64,
    pub api_key: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AudioConfig {
    pub input_sample_rate: u32,
    pub output_sample_rate: u32,
    pub vad_silence_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MemoryConfig {
    pub db_path: String,
    pub context_messages_limit: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 3000,
        }
    }
}

impl AppConfig {
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, OratorError> {
        let path_ref = path.as_ref();
        let raw = std::fs::read_to_string(path_ref).map_err(|source| OratorError::ConfigRead {
            path: path_ref.display().to_string(),
            source,
        })?;

        let config: Self = toml::from_str(&raw)?;
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), OratorError> {
        if self.session.target_language.trim().is_empty() {
            return Err(OratorError::InvalidConfig("session.target_language no puede estar vacío".into()));
        }
        if self.llm.base_url.trim().is_empty() {
            return Err(OratorError::InvalidConfig("llm.base_url no puede estar vacío".into()));
        }
        if self.audio.input_sample_rate == 0 || self.audio.output_sample_rate == 0 {
            return Err(OratorError::InvalidConfig("Las frecuencias de muestreo deben ser mayores a 0".into()));
        }
        if self.memory.db_path.trim().is_empty() {
            return Err(OratorError::InvalidConfig("memory.db_path no puede estar vacío".into()));
        }
        if self.server.port == 0 {
            return Err(OratorError::InvalidConfig("server.port debe ser mayor a 0".into()));
        }
        Ok(())
    }
}
