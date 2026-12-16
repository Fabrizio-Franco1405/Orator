use thiserror::Error;

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("No se encontró un dispositivo de entrada de audio predeterminado")]
    NoInputDevice,

    #[error("No se pudo obtener la configuración del dispositivo: {0}")]
    DefaultConfig(#[from] cpal::DefaultStreamConfigError),

    #[error("Error al construir el stream de entrada: {0}")]
    BuildStream(#[from] cpal::BuildStreamError),

    #[error("Error al iniciar el stream de audio: {0}")]
    PlayStream(#[from] cpal::PlayStreamError),

    #[error("Formato de muestra no soportado por el dispositivo de entrada")]
    UnsupportedSampleFormat,
}
