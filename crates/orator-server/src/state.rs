use orator_core::{EngineCommand, EngineEvent};
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc};

#[derive(Clone)]
pub struct AppState {
    pub cmd_tx: mpsc::Sender<EngineCommand>,
    pub event_rx: Arc<broadcast::Receiver<EngineEvent>>,
}

impl AppState {
    pub fn subscribe_events(&self) -> broadcast::Receiver<EngineEvent> {
        self.event_rx.resubscribe()
    }
}
