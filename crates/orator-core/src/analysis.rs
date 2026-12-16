use crate::config::SessionConfig;
use crate::error::OratorError;
use chrono::Utc;
use orator_llm::{ChatMessage, Role};
use orator_memory::{MemoryStore, MistakeRecord, ReviewCard};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedMistake {
    pub spoken: String,
    pub corrected: String,
    pub category: String,
    pub explanation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionReport {
    pub summary: String,
    pub mistakes: Vec<DetectedMistake>,
    pub recommendations: Vec<String>,
    pub next_activities: Vec<String>,
}

pub fn build_analysis_prompt(session: &SessionConfig, transcript: &[ChatMessage]) -> Vec<ChatMessage> {
    let mut dialogue = String::new();
    for msg in transcript {
        match msg.role {
            Role::User => dialogue.push_str(&format!("Student: {}\n", msg.content)),
            Role::Assistant => dialogue.push_str(&format!("Tutor: {}\n", msg.content)),
            Role::System => {}
        }
    }

    let system = format!(
        "You are an expert language evaluator for {lang} ({accent}), student level {level}. \
        Analyze the student turns in the conversation and return ONLY valid JSON with no markdown fences using this exact schema: \
        {{\"summary\":\"string\",\"mistakes\":[{{\"spoken\":\"string\",\"corrected\":\"string\",\"category\":\"string\",\"explanation\":\"string\"}}],\"recommendations\":[\"string\"],\"next_activities\":[\"string\"]}}.",
        lang = session.target_language,
        accent = session.accent,
        level = session.user_level
    );

    vec![
        ChatMessage {
            role: Role::System,
            content: system,
        },
        ChatMessage {
            role: Role::User,
            content: dialogue,
        },
    ]
}

pub fn parse_session_report(raw: &str) -> Result<SessionReport, OratorError> {
    let cleaned = raw
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    serde_json::from_str::<SessionReport>(cleaned)
        .map_err(|e| OratorError::InvalidConfig(format!("Reporte JSON inválido del analizador: {e}")))
}

pub fn persist_session_report(
    memory: &MemoryStore,
    session_id: i64,
    report: &SessionReport,
) -> Result<(), OratorError> {
    let now = Utc::now().to_rfc3339();

    for m in &report.mistakes {
        memory.record_mistake(&MistakeRecord {
            session_id,
            spoken_text: m.spoken.clone(),
            corrected_text: m.corrected.clone(),
            category: m.category.clone(),
            explanation: m.explanation.clone(),
            created_at: now.clone(),
        })?;

        memory.upsert_card(&ReviewCard {
            id: 0,
            concept: format!("{}: {}", m.category, m.corrected),
            prompt: format!("Correct this phrase: \"{}\"", m.spoken),
            stability: 0.4,
            difficulty: 5.0,
            reps: 0,
            lapses: 0,
            due_at: now.clone(),
        })?;
    }

    Ok(())
}
