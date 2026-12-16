use orator_core::config::{AppConfig, AudioConfig, LlmConfig, MemoryConfig, ServerConfig, SessionConfig};
use orator_core::prompt::build_tutor_system_prompt;

#[test]
fn rejects_empty_target_language() {
    let cfg = AppConfig {
        session: SessionConfig {
            target_language: "   ".into(),
            accent: "en-US".into(),
            user_level: "A0".into(),
        },
        llm: LlmConfig {
            provider: "llama_cpp".into(),
            base_url: "http://127.0.0.1:8080/v1".into(),
            model: "local".into(),
            temperature: 0.6,
            max_tokens: Some(256),
            timeout_ms: 10000,
            api_key: None,
        },
        audio: AudioConfig {
            input_sample_rate: 16000,
            output_sample_rate: 24000,
            vad_silence_ms: 350,
        },
        memory: MemoryConfig {
            db_path: "data/orator.db".into(),
            context_messages_limit: 20,
        },
        server: ServerConfig::default(),
    };

    assert!(cfg.validate().is_err());
}

#[test]
fn prompt_reflects_session_parameters_and_date() {
    let session = SessionConfig {
        target_language: "en".into(),
        accent: "en-GB".into(),
        user_level: "B1".into(),
    };

    let prompt = build_tutor_system_prompt(&session, "2026-12-15");
    assert!(prompt.contains("en-GB"));
    assert!(prompt.contains("B1"));
    assert!(prompt.contains("2026-12-15"));
}
