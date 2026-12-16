use crate::error::LlmError;
use crate::types::{CompletionRequest, StreamEvent};
use async_trait::async_trait;
use tokio::sync::mpsc;

#[async_trait]
pub trait LlmProvider: Send + Sync {
    async fn stream_completion(
        &self,
        request: CompletionRequest,
    ) -> Result<mpsc::Receiver<Result<StreamEvent, LlmError>>, LlmError>;
}
