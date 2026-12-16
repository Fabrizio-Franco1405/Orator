use crate::analysis::SessionReport;
use crate::config::SessionConfig;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EngineCommand {
    StartSession,
    SendMessage { text: String },
    EndSessionWithAnalysis,
    StopSession,
    Shutdown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EngineEvent {
    SessionStarted {
        session: SessionConfig,
        llm_provider: String,
    },
    AssistantFirstToken {
        text: String,
        ttft_ms: u128,
    },
    AssistantToken(String),
    AssistantTurnComplete {
        total_ms: u128,
    },
    SessionReportReady(SessionReport),
    SessionStopped,
    Error(String),
}
