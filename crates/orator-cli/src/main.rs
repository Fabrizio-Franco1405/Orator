use anyhow::Result;
use orator_core::{spawn_engine, AppConfig, EngineCommand, EngineEvent};
use std::env;
use std::io::{self, Write};
use tokio::io::{AsyncBufReadExt, BufReader};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("orator=warn".parse()?))
        .init();

    let config_path = env::args()
        .nth(1)
        .or_else(|| env::var("ORATOR_CONFIG").ok())
        .unwrap_or_else(|| "config/orator.toml".to_string());

    let config = AppConfig::from_file(&config_path)?;
    let mut handle = spawn_engine(config)?;

    handle.cmd_tx.send(EngineCommand::StartSession).await?;

    let cmd_tx = handle.cmd_tx.clone();
    tokio::spawn(async move {
        let stdin = BufReader::new(tokio::io::stdin());
        let mut lines = stdin.lines();

        while let Ok(Some(line)) = lines.next_line().await {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if trimmed == "/exit" {
                let _ = cmd_tx.send(EngineCommand::Shutdown).await;
                break;
            }
            if trimmed == "/finish" {
                let _ = cmd_tx.send(EngineCommand::EndSessionWithAnalysis).await;
                break;
            }
            let _ = cmd_tx
                .send(EngineCommand::SendMessage {
                    text: trimmed.to_string(),
                })
                .await;
        }
    });

    while let Ok(event) = handle.event_rx.recv().await {
        match event {
            EngineEvent::SessionStarted { session, llm_provider } => {
                println!(
                    "Orator [{} / {} / Nivel {}] conectado a {}. Comandos: /finish (reporte) | /exit",
                    session.target_language, session.accent, session.user_level, llm_provider
                );
                print!("> ");
                io::stdout().flush()?;
            }
            EngineEvent::AssistantFirstToken { text, ttft_ms } => {
                print!("\n[TTFT: {} ms] Tutor: {}", ttft_ms, text);
                io::stdout().flush()?;
            }
            EngineEvent::AssistantToken(text) => {
                print!("{}", text);
                io::stdout().flush()?;
            }
            EngineEvent::AssistantTurnComplete { total_ms } => {
                println!("\n[Total: {} ms]\n", total_ms);
                print!("> ");
                io::stdout().flush()?;
            }
            EngineEvent::SessionReportReady(report) => {
                println!("\n=== Reporte Post-Sesión ===");
                println!("Resumen: {}", report.summary);
                for m in report.mistakes {
                    println!("  - Error: \"{}\" -> \"{}\" ({})", m.spoken, m.corrected, m.explanation);
                }
                println!("Recomendaciones: {:?}", report.recommendations);
                println!("Próximas actividades: {:?}", report.next_activities);
            }
            EngineEvent::Error(msg) => {
                eprintln!("\n[Error]: {}\n", msg);
                print!("> ");
                io::stdout().flush()?;
            }
            EngineEvent::SessionStopped => break,
        }
    }

    Ok(())
}
