use thiserror::Error;

#[derive(Debug, Error)]
pub enum MemoryError {
    #[error("Error de base de datos SQLite: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("No se encontró el perfil del estudiante")]
    ProfileNotFound,

    #[error("Parámetro de memoria inválido: {0}")]
    InvalidInput(String),
}
