use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceProfile {
    pub model: String,
    pub voice_id: String,
    pub accent: String,
    pub speed: f32,
    pub sample_rate: u32,
}

#[derive(Debug, Clone)]
pub struct AudioChunk {
    pub pcm_f32: Vec<f32>,
    pub sample_rate: u32,
    pub latency_ms: u128,
}
