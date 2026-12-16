use crate::error::TtsError;
use crate::provider::TtsProvider;
use crate::types::{AudioChunk, VoiceProfile};
use async_trait::async_trait;
use reqwest::Client;
use serde::Serialize;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct OpenAiCompatTtsClient {
    client: Client,
    endpoint_url: String,
    api_key: Option<String>,
}

#[derive(Serialize)]
struct SpeechRequest {
    model: String,
    input: String,
    voice: String,
    speed: f32,
    response_format: String,
}

impl OpenAiCompatTtsClient {
    pub fn new(base_url: String, timeout_ms: u64, api_key: Option<String>) -> Result<Self, TtsError> {
        if base_url.trim().is_empty() {
            return Err(TtsError::InvalidConfig("base_url de TTS no puede estar vacía".into()));
        }

        let client = Client::builder()
            .timeout(Duration::from_millis(timeout_ms))
            .build()?;

        let endpoint_url = format!("{}/audio/speech", base_url.trim_end_matches("/"));
        Ok(Self {
            client,
            endpoint_url,
            api_key,
        })
    }
}

#[async_trait]
impl TtsProvider for OpenAiCompatTtsClient {
    async fn synthesize(
        &self,
        text: &str,
        voice: &VoiceProfile,
    ) -> Result<AudioChunk, TtsError> {
        let cleaned = text.trim();
        if cleaned.is_empty() {
            return Err(TtsError::EmptyText);
        }

        let start = Instant::now();
        let payload = SpeechRequest {
            model: voice.model.clone(),
            input: cleaned.to_string(),
            voice: voice.voice_id.clone(),
            speed: voice.speed,
            response_format: "pcm".to_string(),
        };

        let mut req = self.client.post(&self.endpoint_url).json(&payload);
        if let Some(ref key) = self.api_key {
            req = req.bearer_auth(key);
        }

        let response = req.send().await?;
        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            return Err(TtsError::HttpStatus { status, body });
        }

        let raw_bytes = response.bytes().await?;
        let pcm_f32: Vec<f32> = raw_bytes
            .as_chunks::<2>().0.iter()
            .map(|c| {
                let sample = i16::from_le_bytes([c[0], c[1]]);
                f32::from(sample) / f32::from(i16::MAX)
            })
            .collect();

        Ok(AudioChunk {
            pcm_f32,
            sample_rate: voice.sample_rate,
            latency_ms: start.elapsed().as_millis(),
        })
    }
}
