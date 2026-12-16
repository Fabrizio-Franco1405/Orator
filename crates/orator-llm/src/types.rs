use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: Role,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct CompletionRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    pub temperature: f32,
    pub max_tokens: Option<u32>,
}

#[derive(Debug, Clone)]
pub enum StreamEvent {
    /// Primer token recibido, con la latencia TTFT medida en ms.
    FirstToken { text: String, ttft_ms: u128 },
    /// Tokens subsiguientes en streaming.
    Token(String),
    /// Fin de la generación con latencia total en ms.
    Done { total_ms: u128 },
}
