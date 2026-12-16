use crate::error::TtsError;
use crate::types::{AudioChunk, VoiceProfile};
use async_trait::async_trait;

#[async_trait]
pub trait TtsProvider: Send + Sync {
    async fn synthesize(
        &self,
        text: &str,
        voice: &VoiceProfile,
    ) -> Result<AudioChunk, TtsError>;
}
