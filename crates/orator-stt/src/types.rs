#[derive(Debug, Clone)]
pub struct TranscriptionResult {
    pub text: String,
    pub latency_ms: u128,
}
