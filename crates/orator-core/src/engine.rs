use crate::analysis::{build_analysis_prompt, parse_session_report, persist_session_report};
use crate::config::AppConfig;
use crate::error::OratorError;
use crate::prompt::build_tutor_system_prompt;
use crate::protocol::{EngineCommand, EngineEvent};
use chrono::Local;
use orator_llm::{ChatMessage, CompletionRequest, LlmProvider, OpenAiCompatClient, Role, StreamEvent};
use orator_memory::MemoryStore;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc};
use tracing::{error, info, warn};

const CMD_CHANNEL_CAPACITY: usize = 64;
const EVENT_CHANNEL_CAPACITY: usize = 256;

pub struct EngineHandle {
    pub cmd_tx: mpsc::Sender<EngineCommand>,
    pub event_rx: broadcast::Receiver<EngineEvent>,
}

pub fn spawn_engine(config: AppConfig) -> Result<EngineHandle, OratorError> {
    let llm_client: Arc<dyn LlmProvider> = Arc::new(OpenAiCompatClient::new(
        config.llm.base_url.clone(),
        config.llm.timeout_ms,
        config.llm.api_key.clone(),
    )?);

    let db_path = Path::new(&config.memory.db_path);
    if let Some(parent) = db_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let memory = MemoryStore::open(db_path)?;
    memory.upsert_profile(
        &config.session.target_language,
        &config.session.accent,
        &config.session.user_level,
    )?;

    let (cmd_tx, mut cmd_rx) = mpsc::channel::<EngineCommand>(CMD_CHANNEL_CAPACITY);
    let (event_tx, event_rx) = broadcast::channel::<EngineEvent>(EVENT_CHANNEL_CAPACITY);

    tokio::spawn(async move {
        let mut history: Vec<ChatMessage> = Vec::new();
        let mut current_session_id: Option<i64> = None;

        info!(
            provider = %config.llm.provider,
            db = %config.memory.db_path,
            "Motor Orator inicializado con memoria persistente"
        );

        while let Some(cmd) = cmd_rx.recv().await {
            match cmd {
                EngineCommand::StartSession => {
                    match memory.create_session() {
                        Ok(session_id) => current_session_id = Some(session_id),
                        Err(e) => {
                            error!(error = %e, "No se pudo crear sesión en SQLite");
                            let _ = event_tx.send(EngineEvent::Error(e.to_string()));
                            continue;
                        }
                    }

                    let today = Local::now().format("%Y-%m-%d").to_string();
                    history.clear();
                    history.push(ChatMessage {
                        role: Role::System,
                        content: build_tutor_system_prompt(&config.session, &today),
                    });

                    if let Ok(past_messages) = memory.recent_messages(config.memory.context_messages_limit) {
                        for msg in past_messages {
                            let role = match msg.role.as_str() {
                                "assistant" => Role::Assistant,
                                _ => Role::User,
                            };
                            history.push(ChatMessage {
                                role,
                                content: msg.content,
                            });
                        }
                    }

                    let event = EngineEvent::SessionStarted {
                        session: config.session.clone(),
                        llm_provider: config.llm.provider.clone(),
                    };
                    if event_tx.send(event).is_err() {
                        warn!("Sin clientes suscritos a SessionStarted");
                    }
                }
                EngineCommand::SendMessage { text } => {
                    if let Some(session_id) = current_session_id
                        && let Err(e) = memory.append_message(session_id, "user", &text)
                    {
                        error!(error = %e, "Error al guardar mensaje del usuario");
                    }

                    history.push(ChatMessage {
                        role: Role::User,
                        content: text,
                    });

                    let request = CompletionRequest {
                        model: config.llm.model.clone(),
                        messages: history.clone(),
                        temperature: config.llm.temperature,
                        max_tokens: config.llm.max_tokens,
                    };

                    match llm_client.stream_completion(request).await {
                        Ok(mut stream) => {
                            let mut assistant_reply = String::new();
                            while let Some(item) = stream.recv().await {
                                match item {
                                    Ok(StreamEvent::FirstToken { text, ttft_ms }) => {
                                        assistant_reply.push_str(&text);
                                        let _ = event_tx.send(EngineEvent::AssistantFirstToken { text, ttft_ms });
                                    }
                                    Ok(StreamEvent::Token(text)) => {
                                        assistant_reply.push_str(&text);
                                        let _ = event_tx.send(EngineEvent::AssistantToken(text));
                                    }
                                    Ok(StreamEvent::Done { total_ms }) => {
                                        if let Some(session_id) = current_session_id
                                            && let Err(e) = memory.append_message(session_id, "assistant", &assistant_reply)
                                        {
                                            error!(error = %e, "Error al guardar respuesta del tutor");
                                        }
                                        history.push(ChatMessage {
                                            role: Role::Assistant,
                                            content: assistant_reply.clone(),
                                        });
                                        let _ = event_tx.send(EngineEvent::AssistantTurnComplete { total_ms });
                                    }
                                    Err(e) => {
                                        error!(error = %e, "Error en stream LLM");
                                        let _ = event_tx.send(EngineEvent::Error(e.to_string()));
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            error!(error = %e, "Error al solicitar inferencia LLM");
                            let _ = event_tx.send(EngineEvent::Error(e.to_string()));
                        }
                    }
                }
                EngineCommand::EndSessionWithAnalysis => {
                    let request = CompletionRequest {
                        model: config.llm.model.clone(),
                        messages: build_analysis_prompt(&config.session, &history),
                        temperature: 0.2,
                        max_tokens: Some(512),
                    };

                    match llm_client.stream_completion(request).await {
                        Ok(mut stream) => {
                            let mut raw_json = String::new();
                            while let Some(item) = stream.recv().await {
                                match item {
                                    Ok(StreamEvent::FirstToken { text, .. })
                                    | Ok(StreamEvent::Token(text)) => raw_json.push_str(&text),
                                    Ok(StreamEvent::Done { .. }) => break,
                                    Err(e) => {
                                        let _ = event_tx.send(EngineEvent::Error(e.to_string()));
                                        break;
                                    }
                                }
                            }

                            match parse_session_report(&raw_json) {
                                Ok(report) => {
                                    if let Some(session_id) = current_session_id
                                        && let Err(e) = persist_session_report(&memory, session_id, &report)
                                    {
                                        error!(error = %e, "Error al persistir reporte de sesión");
                                    }
                                    let _ = event_tx.send(EngineEvent::SessionReportReady(report));
                                }
                                Err(e) => {
                                    let _ = event_tx.send(EngineEvent::Error(e.to_string()));
                                }
                            }
                        }
                        Err(e) => {
                            let _ = event_tx.send(EngineEvent::Error(e.to_string()));
                        }
                    }

                    current_session_id = None;
                    history.clear();
                    let _ = event_tx.send(EngineEvent::SessionStopped);
                }
                EngineCommand::StopSession => {
                    current_session_id = None;
                    history.clear();
                    let _ = event_tx.send(EngineEvent::SessionStopped);
                }
                EngineCommand::Shutdown => {
                    info!("Apagando Motor Orator");
                    break;
                }
            }
        }
    });

    Ok(EngineHandle { cmd_tx, event_rx })
}
