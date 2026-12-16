pub mod error;
pub mod http_tts;
pub mod provider;
pub mod segmenter;
pub mod types;

pub use error::TtsError;
pub use http_tts::OpenAiCompatTtsClient;
pub use provider::TtsProvider;
pub use segmenter::ClauseSegmenter;
pub use types::{AudioChunk, VoiceProfile};
