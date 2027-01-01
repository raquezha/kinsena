//! Shared typed state enums replacing magic numeric modes.

/// Active sub-view inside the Spending tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SpendingMode {
    Entries,
    Categories,
    Review,
}

/// Three-state budget participation mode when creating or editing an expense/refund.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BudgetParticipation {
    /// Omit `budgetId` on create (EXPENSE) or send `autoBudget: true` on edit.
    Auto,
    /// Explicitly exclude from any budget (`budgetId: null`).
    Excluded,
    /// Explicitly attach to the currently active budget (`budgetId: <id>`).
    CurrentBudget,
}

impl BudgetParticipation {
    pub(crate) fn cycle(self, has_active_budget: bool) -> Self {
        match (self, has_active_budget) {
            (Self::Auto, _) => Self::Excluded,
            (Self::Excluded, true) => Self::CurrentBudget,
            (Self::Excluded, false) | (Self::CurrentBudget, _) => Self::Auto,
        }
    }
}
