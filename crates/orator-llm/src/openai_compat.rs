use crate::error::LlmError;
use crate::provider::LlmProvider;
use crate::types::{ChatMessage, CompletionRequest, StreamEvent};
use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const STREAM_CHANNEL_CAPACITY: usize = 128;

#[derive(Debug, Clone)]
pub struct OpenAiCompatClient {
    client: Client,
    base_url: String,
    api_key: Option<String>,
}

#[derive(Serialize)]
struct OpenAiRequest {
    model: String,
    messages: Vec<ChatMessage>,
    temperature: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    stream: bool,
}

#[derive(Deserialize)]
struct SseChunk {
    choices: Vec<SseChoice>,
}

#[derive(Deserialize)]
struct SseChoice {
    delta: SseDelta,
}

#[derive(Deserialize)]
struct SseDelta {
    content: Option<String>,
}

impl OpenAiCompatClient {
    pub fn new(base_url: String, timeout_ms: u64, api_key: Option<String>) -> Result<Self, LlmError> {
        if base_url.trim().is_empty() {
            return Err(LlmError::InvalidConfig("base_url no puede estar vacía".into()));
        }

        let client = Client::builder()
            .timeout(Duration::from_millis(timeout_ms))
            .build()?;

        Ok(Self {
            client,
            base_url: base_url.trim_end_matches("/").to_string(),
            api_key,
        })
    }
}

#[async_trait]
impl LlmProvider for OpenAiCompatClient {
    async fn stream_completion(
        &self,
        request: CompletionRequest,
    ) -> Result<mpsc::Receiver<Result<StreamEvent, LlmError>>, LlmError> {
        let url = format!("{}/chat/completions", self.base_url);
        let payload = OpenAiRequest {
            model: request.model,
            messages: request.messages,
            temperature: request.temperature,
            max_tokens: request.max_tokens,
            stream: true,
        };

        let mut req_builder = self.client.post(&url).json(&payload);
        if let Some(ref key) = self.api_key {
            req_builder = req_builder.bearer_auth(key);
        }

        let start = Instant::now();
        let response = req_builder.send().await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            return Err(LlmError::HttpStatus { status, body });
        }

        let (tx, rx) = mpsc::channel(STREAM_CHANNEL_CAPACITY);
        let mut byte_stream = response.bytes_stream();

        tokio::spawn(async move {
            let mut buffer = String::new();
            let mut first_token_sent = false;

            while let Some(chunk_res) = byte_stream.next().await {
                let bytes = match chunk_res {
                    Ok(b) => b,
                    Err(e) => {
                        let _ = tx.send(Err(LlmError::Network(e))).await;
                        return;
                    }
                };

                buffer.push_str(&String::from_utf8_lossy(&bytes));

                while let Some(newline_idx) = buffer.find("\n") {
                    let line = buffer[..newline_idx].trim().to_string();
                    buffer.drain(..=newline_idx);

                    if line.is_empty() || !line.starts_with("data:") {
                        continue;
                    }

                    let data = line.trim_start_matches("data:").trim();
                    if data == "[DONE]" {
                        let _ = tx
                            .send(Ok(StreamEvent::Done {
                                total_ms: start.elapsed().as_millis(),
                            }))
                            .await;
                        return;
                    }

                    match serde_json::from_str::<SseChunk>(data) {
                        Ok(parsed) => {
                            if let Some(text) = parsed
                                .choices
                                .first()
                                .and_then(|c| c.delta.content.clone())
                                .filter(|t| !t.is_empty())
                            {
                                let event = if !first_token_sent {
                                    first_token_sent = true;
                                    StreamEvent::FirstToken {
                                        text,
                                        ttft_ms: start.elapsed().as_millis(),
                                    }
                                } else {
                                    StreamEvent::Token(text)
                                };

                                if tx.send(Ok(event)).await.is_err() {
                                    return;
                                }
                            }
                        }
                        Err(e) => {
                            let _ = tx.send(Err(LlmError::Parse(e))).await;
                            return;
                        }
                    }
                }
            }

            let _ = tx
                .send(Ok(StreamEvent::Done {
                    total_ms: start.elapsed().as_millis(),
                }))
                .await;
        });

        Ok(rx)
    }
}
