use thiserror::Error;

#[derive(Debug, Error)]
pub enum LlmError {
    #[error("Error de red o conexión con el servidor LLM: {0}")]
    Network(#[from] reqwest::Error),

    #[error("El servidor LLM respondió con estado HTTP {status}: {body}")]
    HttpStatus { status: u16, body: String },

    #[error("Error al parsear respuesta JSON/SSE: {0}")]
    Parse(#[from] serde_json::Error),

    #[error("Configuración de cliente LLM inválida: {0}")]
    InvalidConfig(String),
}
