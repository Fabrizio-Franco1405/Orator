use anyhow::Result;
use orator_core::{spawn_engine, AppConfig};
use orator_server::{build_router, AppState};
use std::env;
use std::sync::Arc;
use tokio::net::TcpListener;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("orator=info".parse()?))
        .init();

    let config_path = env::args()
        .nth(1)
        .or_else(|| env::var("ORATOR_CONFIG").ok())
        .unwrap_or_else(|| "config/orator.toml".to_string());

    let config = AppConfig::from_file(&config_path)?;
    let addr = format!("{}:{}", config.server.host, config.server.port);
    let handle = spawn_engine(config)?;

    let state = AppState {
        cmd_tx: handle.cmd_tx,
        event_rx: Arc::new(handle.event_rx),
    };

    let app = build_router(state);
    let listener = TcpListener::bind(&addr).await?;
    info!(address = %addr, "Orator Host Server escuchando");

    axum::serve(listener, app).await?;
    Ok(())
}
