//! Cohesive feature state structures composed inside the root `State`.

use crate::api;
use rune::TextEdit;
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

/// Spending Review tab state, filters, error banner, and stale-response guard.
pub(crate) struct ReviewState {
    pub(crate) data: Option<api::SpendingReview>,
    pub(crate) category: String,
    pub(crate) start: TextEdit,
    pub(crate) end: TextEdit,
    pub(crate) currency: String,
    pub(crate) error: Option<String>,
    pub(crate) loading: bool,
    pub(crate) req_id: u64,
}

impl Default for ReviewState {
    fn default() -> Self {
        Self {
            data: None,
            category: String::new(),
            start: TextEdit::new(""),
            end: TextEdit::new(""),
            currency: String::new(),
            error: None,
            loading: false,
            req_id: 0,
        }
    }
}

impl ReviewState {
    /// Invalidates any in-flight review request and clears cached data and filters.
    pub(crate) fn clear(&mut self) {
        self.req_id = self.req_id.wrapping_add(1);
        self.data = None;
        self.category.clear();
        self.start = TextEdit::new("");
        self.end = TextEdit::new("");
        self.currency.clear();
        self.error = None;
        self.loading = false;
    }
}
