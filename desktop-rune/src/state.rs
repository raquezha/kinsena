//! Cohesive feature state structures composed inside the root `State`.

use std::path::PathBuf;

/// Current desktop self-update lifecycle state.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum UpdateStage {
    Idle,
    Downloading(Option<f32>),
    Verifying,
    ReadyToRestart(PathBuf),
    Failed(String),
}

/// Active authenticated session details (token lives in memory only).
#[derive(Clone, Debug, Default)]
pub(crate) struct SessionState {
    pub(crate) origin: Option<String>,
    pub(crate) token: Option<String>,
    pub(crate) role: String,
}

impl SessionState {
    pub(crate) fn clear(&mut self) {
        self.origin = None;
        self.token = None;
        self.role.clear();
    }
}

/// Self-updater status and progress state.
#[derive(Clone, Debug)]
pub(crate) struct UpdaterState {
    pub(crate) status: String,
    pub(crate) available_tag: Option<String>,
    pub(crate) stage: UpdateStage,
    pub(crate) checking: bool,
}

impl Default for UpdaterState {
    fn default() -> Self {
        Self {
            status: format!("v{}", env!("CARGO_PKG_VERSION")),
            available_tag: None,
            stage: UpdateStage::Idle,
            checking: false,
        }
    }
}
