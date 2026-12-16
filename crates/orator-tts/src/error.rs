use thiserror::Error;

#[derive(Debug, Error)]
pub enum TtsError {
    #[error("Error de red al conectar con el servidor TTS: {0}")]
    Network(#[from] reqwest::Error),

    #[error("El servidor TTS respondió con estado HTTP {status}: {body}")]
    HttpStatus { status: u16, body: String },

    #[error("Configuración TTS inválida: {0}")]
    InvalidConfig(String),

    #[error("El texto a sintetizar está vacío")]
    EmptyText,
}
