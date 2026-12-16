pub mod error;
pub mod openai_compat;
pub mod provider;
pub mod types;

pub use error::LlmError;
pub use openai_compat::OpenAiCompatClient;
pub use provider::LlmProvider;
pub use types::{ChatMessage, CompletionRequest, Role, StreamEvent};
