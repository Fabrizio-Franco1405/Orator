use thiserror::Error;

#[derive(Debug, Error)]
pub enum SttError {
    #[error("Error de red al conectar con el servidor STT: {0}")]
    Network(#[from] reqwest::Error),

    #[error("El servidor STT respondió con estado HTTP {status}: {body}")]
    HttpStatus { status: u16, body: String },

    #[error("Error al parsear respuesta JSON del servidor STT: {0}")]
    Parse(#[from] serde_json::Error),

    #[error("Configuración STT inválida: {0}")]
    InvalidConfig(String),

    #[error("Buffer de audio vacío")]
    EmptyAudio,
}
