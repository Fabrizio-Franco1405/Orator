use thiserror::Error;

#[derive(Debug, Error)]
pub enum OratorError {
    #[error("No se pudo leer el archivo de configuración en {path}: {source}")]
    ConfigRead {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("Error de formato en la configuración TOML: {0}")]
    ConfigParse(#[from] toml::de::Error),

    #[error("Configuración inválida: {0}")]
    InvalidConfig(String),

    #[error("Error de I/O al preparar almacenamiento local: {0}")]
    Io(#[from] std::io::Error),

    #[error("Error en el proveedor de IA: {0}")]
    Llm(#[from] orator_llm::LlmError),

    #[error("Error en el almacenamiento de memoria: {0}")]
    Memory(#[from] orator_memory::MemoryError),
}
