use crate::error::SttError;
use crate::provider::SttProvider;
use crate::types::TranscriptionResult;
use crate::wav::encode_pcm16_wav;
use async_trait::async_trait;
use reqwest::multipart::{Form, Part};
use reqwest::Client;
use serde::Deserialize;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct WhisperServerClient {
    client: Client,
    endpoint_url: String,
}

#[derive(Deserialize)]
struct WhisperResponse {
    text: String,
}

impl WhisperServerClient {
    pub fn new(base_url: String, timeout_ms: u64) -> Result<Self, SttError> {
        if base_url.trim().is_empty() {
            return Err(SttError::InvalidConfig("base_url de STT no puede estar vacía".into()));
        }

        let client = Client::builder()
            .timeout(Duration::from_millis(timeout_ms))
            .build()?;

        let endpoint_url = format!("{}/inference", base_url.trim_end_matches("/"));
        Ok(Self { client, endpoint_url })
    }
}

#[async_trait]
impl SttProvider for WhisperServerClient {
    async fn transcribe(
        &self,
        samples: &[f32],
        sample_rate: u32,
        language: Option<&str>,
    ) -> Result<TranscriptionResult, SttError> {
        let start = Instant::now();
        let wav_bytes = encode_pcm16_wav(samples, sample_rate)?;

        let file_part = Part::bytes(wav_bytes)
            .file_name("audio.wav")
            .mime_str("audio/wav")?;

        let mut form = Form::new()
            .part("file", file_part)
            .text("response_format", "json")
            .text("temperature", "0.0");

        if let Some(lang) = language {
            form = form.text("language", lang.to_string());
        }

        let response = self.client.post(&self.endpoint_url).multipart(form).send().await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            return Err(SttError::HttpStatus { status, body });
        }

        let parsed: WhisperResponse = response.json().await?;
        Ok(TranscriptionResult {
            text: parsed.text.trim().to_string(),
            latency_ms: start.elapsed().as_millis(),
        })
    }
}
