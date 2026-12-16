pub mod analysis;
pub mod config;
pub mod engine;
pub mod error;
pub mod prompt;
pub mod protocol;

pub use analysis::{DetectedMistake, SessionReport};
pub use config::AppConfig;
pub use engine::{spawn_engine, EngineHandle};
pub use error::OratorError;
pub use protocol::{EngineCommand, EngineEvent};
