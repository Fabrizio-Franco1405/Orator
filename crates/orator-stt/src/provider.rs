use crate::error::SttError;
use crate::types::TranscriptionResult;
use async_trait::async_trait;

#[async_trait]
pub trait SttProvider: Send + Sync {
    async fn transcribe(
        &self,
        samples: &[f32],
        sample_rate: u32,
        language: Option<&str>,
    ) -> Result<TranscriptionResult, SttError>;
}
