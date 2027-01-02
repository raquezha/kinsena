//! Cohesive feature state structures composed inside the root `State`.

use crate::api;
use crate::{HistoryRow, HistoryTab, InsightGroup};
use rune::TextEdit;
use std::collections::HashMap;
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

/// Inclusive local calendar preset for Spending review. Weeks start Monday (ISO 8601).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum ReviewDatePreset {
    #[default]
    Today,
    ThisWeek,
    ThisMonth,
    Custom,
}

/// Spending Review tab state, filters, error banner, and stale-response guard.
pub(crate) struct ReviewState {
    pub(crate) data: Option<api::SpendingReview>,
    pub(crate) category: String,
    pub(crate) category_search: TextEdit,
    pub(crate) payment_method: String,
    pub(crate) preset: ReviewDatePreset,
    pub(crate) start: TextEdit,
    pub(crate) end: TextEdit,
    pub(crate) currency: String,
    pub(crate) error: Option<String>,
    pub(crate) loading: bool,
    pub(crate) req_id: u64,
}

impl Default for ReviewState {
    fn default() -> Self {
        let today = api::today_iso();
        Self {
            data: None,
            category: String::new(),
            category_search: TextEdit::new(""),
            payment_method: String::new(),
            preset: ReviewDatePreset::Today,
            start: TextEdit::new(&today),
            end: TextEdit::new(&today),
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
        let today = api::today_iso();
        self.req_id = self.req_id.wrapping_add(1);
        self.data = None;
        self.category.clear();
        self.category_search = TextEdit::new("");
        self.payment_method.clear();
        self.preset = ReviewDatePreset::Today;
        self.start = TextEdit::new(&today);
        self.end = TextEdit::new(&today);
        self.currency.clear();
        self.error = None;
        self.loading = false;
    }
}

/// History and Insights state, year summary cache, and stale-response guard.
pub(crate) struct HistoryState {
    pub(crate) rows: Vec<HistoryRow>,
    pub(crate) summary: Option<api::HistorySummary>,
    pub(crate) summary_by_year: HashMap<u16, api::HistorySummary>,
    pub(crate) loading_year: Option<u16>,
    pub(crate) year_req_id: u64,
    pub(crate) error: Option<String>,
    pub(crate) tab: HistoryTab,
    pub(crate) insight_group: InsightGroup,
    pub(crate) year: Option<u16>,
    pub(crate) selected_idx: Option<usize>,
}

impl HistoryState {
    pub(crate) fn new(rows: Vec<HistoryRow>) -> Self {
        Self {
            rows,
            summary: None,
            summary_by_year: HashMap::new(),
            loading_year: None,
            year_req_id: 0,
            error: None,
            tab: HistoryTab::Overview,
            insight_group: InsightGroup::Trends,
            year: None,
            selected_idx: None,
        }
    }

    /// Invalidates any in-flight year summary request and replaces cached history rows.
    pub(crate) fn reset_with_rows(&mut self, rows: Vec<HistoryRow>) {
        self.rows = rows;
        self.summary = None;
        self.summary_by_year.clear();
        self.loading_year = None;
        self.year_req_id = self.year_req_id.wrapping_add(1);
        self.error = None;
        self.selected_idx = None;
    }
}
