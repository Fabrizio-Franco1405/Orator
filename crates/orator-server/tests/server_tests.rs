use orator_core::{EngineCommand, EngineEvent};
use orator_server::{build_router, AppState};
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc};

#[test]
fn router_builds_without_panicking() {
    let (cmd_tx, _cmd_rx) = mpsc::channel::<EngineCommand>(8);
    let (_event_tx, event_rx) = broadcast::channel::<EngineEvent>(8);

    let state = AppState {
        cmd_tx,
        event_rx: Arc::new(event_rx),
    };

    let _router = build_router(state);
}
