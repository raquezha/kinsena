//! Spending recap, budget, expense, refund, and measurement actions.

use crate::{
    BUDGET_CURRENCIES, EXPENSE_CATEGORIES, EditExpenseMeta, ExpenseRow,
    MEASUREMENT_UNITS, Mode, State, WorkerEvent, api,
    types::BudgetParticipation,
};
use rune::TextEdit;
use std::thread;

impl State {
    pub(crate) fn apply_spending_review_loaded(
        &mut self,
        token: &str,
        req_id: u64,
        result: Result<api::SpendingReview, String>,
    ) {
        if self.session.token.as_deref() != Some(token) || req_id != self.review.req_id {
            return;
        }
        self.review.loading = false;
        match result {
            Ok(review) => {
                self.review.data = Some(review);
                self.review.error = None;
            }
            Err(err) => {
                self.review.error = Some(err);
            }
        }
    }

    pub(crate) fn toggle_recap(&mut self) {
        self.show_recap = !self.show_recap;
        if !self.show_recap {
            return;
        }
        if self.mode == Mode::Demo {
            let mut totals: std::collections::BTreeMap<String, i64> = std::collections::BTreeMap::new();
            for e in &self.expenses {
                *totals.entry(e.category.clone()).or_insert(0) += e.amount_cents;
            }
            let mut top_categories: Vec<api::CategorySpend> = totals
                .into_iter()
                .map(|(category, amount)| api::CategorySpend { category, amount })
                .collect();
            top_categories.sort_by_key(|a| std::cmp::Reverse(a.amount));
            top_categories.truncate(5);
            let net_spent = self.spent_cents();
            let remaining = self.budget_cents - net_spent;
            let percent_used = if self.budget_cents > 0 {
                (net_spent.max(0) * 100) / self.budget_cents
            } else {
                0
            };
            self.recap = Some(api::BudgetRecap {
                currency: self.budget_currency.clone(),
                net_spent: Some(net_spent),
                remaining: Some(remaining),
                budget_amount: self.budget_cents,
                percent_used: Some(percent_used),
                is_overspent: Some(net_spent > self.budget_cents),
                top_categories,
                payday_variance: None,
            });
            return;
        }
        let (Some(origin), Some(token), Some(bid)) = (
            self.session.origin.clone(),
            self.session.token.clone(),
            self.budget_id,
        ) else {
            return;
        };
        self.busy = true;
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let event = match api::fetch_budget_recap(&origin, &token, bid) {
                Ok(recap) => WorkerEvent::RecapLoaded(recap),
                Err(msg) => WorkerEvent::Error(msg),
            };
            let _ = tx.send(event);
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub(crate) fn confirm_budget_currency(&mut self) {
        let Some(bid) = self.budget_id else { return; };
        let code = BUDGET_CURRENCIES[self.confirm_currency_idx % BUDGET_CURRENCIES.len()].to_string();
        if self.mode == Mode::Demo {
            self.budget_currency = Some(code);
            return;
        }
        self.spawn_live(move |origin, token| api::confirm_budget_currency(origin, token, bid, &code));
    }

    pub(crate) fn save_budget(&mut self) {
        let Some(cents) = api::parse_cents(&self.budget_amount_input.text) else {
            self.error = Some("Enter a valid positive budget.".into());
            return;
        };
        self.budget_amount_input = TextEdit::new("");
        self.show_budget_form = false;
        self.error = None;
        if self.mode == Mode::Demo {
            self.budget_cents = cents;
            return;
        }
        let bid = self.budget_id;
        let name = self.budget_name.clone();
        let start = self.budget_start.clone();
        let end = self.budget_end.clone();
        self.spawn_live(move |origin, token| api::save_budget(origin, token, bid, &name, cents, &start, &end));
    }

    pub(crate) fn start_edit_expense(&mut self, id: i64) {
        let from_expenses = self.expenses.iter().find(|x| x.id == id).map(|e| {
            (
                e.name.clone(),
                e.amount_cents.abs(),
                e.payment_method.clone(),
                e.kind.clone(),
                e.category.clone(),
                e.quantity.clone(),
                e.unit.clone(),
                e.billing_period_start.clone(),
                e.billing_period_end.clone(),
                EditExpenseMeta {
                    occurred_on: e.occurred_on.clone(),
                    route_item_id: e.route_item_id,
                    revision: e.revision,
                    original_budget_id: e.budget_id,
                    note: e.note.clone(),
                    destination_id: e.destination_id,
                    to_destination_id: e.to_destination_id,
                },
            )
        });
        let found = from_expenses.or_else(|| {
            self.review.data
                .as_ref()
                .and_then(|r| r.entries.iter().find(|x| x.id == id))
                .map(|re| {
                    let title = if re.merchant.trim().is_empty() {
                        re.category.clone()
                    } else {
                        re.merchant.clone()
                    };
                    (
                        title,
                        re.amount,
                        re.payment_method.clone().unwrap_or_default(),
                        re.tx_type.clone(),
                        re.category.clone(),
                        re.quantity.clone(),
                        re.unit.clone(),
                        re.billing_period_start.clone(),
                        re.billing_period_end.clone(),
                        EditExpenseMeta {
                            occurred_on: re.occurred_on.clone(),
                            route_item_id: re.route_item_id,
                            revision: re.revision,
                            original_budget_id: re.budget_id,
                            note: re.note.clone(),
                            destination_id: re.destination_id,
                            to_destination_id: re.to_destination_id,
                        },
                    )
                })
        });
        let Some((name, abs_cents, pm, kind, category, qty, unit, p_start, p_end, meta)) = found else {
            return;
        };
        self.editing_expense_id = Some(id);
        self.exp_name_input = TextEdit::new(name);
        self.exp_amount_input = TextEdit::new(api::format_cents_plain(abs_cents));
        self.exp_payment_method = TextEdit::new(pm);
        self.exp_is_refund = kind == "REFUND";
        if let Some(pos) = EXPENSE_CATEGORIES.iter().position(|c| *c == category) {
            self.exp_category_idx = pos;
            self.exp_custom_category = None;
        } else {
            self.exp_category_idx = 0;
            self.exp_custom_category = Some(category);
        }
        self.exp_quantity = TextEdit::new(qty.clone().unwrap_or_default());
        match unit.as_deref() {
            Some(u) if !u.is_empty() => {
                if let Some(pos) = MEASUREMENT_UNITS.iter().position(|p| *p == u) {
                    self.exp_unit_idx = pos;
                    self.exp_unit_custom = TextEdit::new("");
                } else {
                    // Non-preset custom unit
                    self.exp_unit_idx = MEASUREMENT_UNITS.len() - 1;
                    self.exp_unit_custom = TextEdit::new(u);
                }
            }
            _ => {
                self.exp_unit_idx = 0;
                self.exp_unit_custom = TextEdit::new("");
            }
        }
        self.exp_period_start = TextEdit::new(p_start.clone().unwrap_or_default());
        self.exp_period_end = TextEdit::new(p_end.clone().unwrap_or_default());
        self.exp_show_details = qty.is_some()
            || unit.is_some()
            || p_start.is_some()
            || p_end.is_some();
        self.exp_budget_mode = if meta.original_budget_id.is_some() {
            BudgetParticipation::CurrentBudget
        } else {
            BudgetParticipation::Excluded
        };
        self.editing_expense_meta = Some(meta);
        self.error = None;
    }

    pub(crate) fn cancel_edit_expense(&mut self) {
        self.editing_expense_id = None;
        self.editing_expense_meta = None;
        self.exp_name_input = TextEdit::new("");
        self.exp_amount_input = TextEdit::new("");
        self.exp_payment_method = TextEdit::new("");
        self.exp_custom_category = None;
        self.exp_show_details = false;
        self.exp_quantity = TextEdit::new("");
        self.exp_unit_idx = 0;
        self.exp_unit_custom = TextEdit::new("");
        self.exp_period_start = TextEdit::new("");
        self.exp_period_end = TextEdit::new("");
        self.exp_is_refund = false;
        self.exp_budget_mode = BudgetParticipation::Auto;
        self.error = None;
    }

    pub(crate) fn add_expense(&mut self) {
        let cents = match api::parse_cents(&self.exp_amount_input.text) {
            Some(c) => c,
            None => {
                self.error = Some("Enter a valid positive amount.".into());
                return;
            }
        };
        let label = self.exp_name_input.text.trim().to_string();
        let display_name = if label.is_empty() {
            if self.exp_is_refund { "Refund".to_string() } else { "Expense".to_string() }
        } else {
            label
        };
        let category = self
            .exp_custom_category
            .clone()
            .unwrap_or_else(|| EXPENSE_CATEGORIES[self.exp_category_idx % EXPENSE_CATEGORIES.len()].to_string());
        let kind = if self.exp_is_refund { "REFUND" } else { "EXPENSE" };
        let signed_cents = if self.exp_is_refund { -cents } else { cents };
        let qty_str = self.exp_quantity.text.trim().to_string();
        let selected_unit = MEASUREMENT_UNITS[self.exp_unit_idx % MEASUREMENT_UNITS.len()];
        let unit_str = if selected_unit == "Custom" {
            match crate::format::validate_unit_label(&self.exp_unit_custom.text) {
                Ok(u) => u,
                Err(msg) => {
                    self.error = Some(msg.into());
                    return;
                }
            }
        } else {
            selected_unit.to_string()
        };
        let p_start = self.exp_period_start.text.trim().to_string();
        let p_end = self.exp_period_end.text.trim().to_string();

        if self.mode == Mode::Demo {
            let pm = self.exp_payment_method.text.trim().to_string();
            let mut meta = format!("{category} · Jul 19");
            if !pm.is_empty() {
                meta.push_str(" · ");
                meta.push_str(&pm);
            }
            if !qty_str.is_empty() && !unit_str.is_empty() {
                meta.push_str(" · ");
                meta.push_str(&qty_str);
                meta.push(' ');
                meta.push_str(&unit_str);
            }
            if self.exp_is_refund {
                meta.push_str(" · Refund");
            }
            let qty_opt = if qty_str.is_empty() { None } else { Some(qty_str) };
            let unit_opt = if unit_str.is_empty() { None } else { Some(unit_str) };
            let ps_opt = if p_start.is_empty() { None } else { Some(p_start) };
            let pe_opt = if p_end.is_empty() { None } else { Some(p_end) };
            if let Some(edit_id) = self.editing_expense_id {
                let budget_id = match self.exp_budget_mode {
                    BudgetParticipation::Excluded => None,
                    BudgetParticipation::CurrentBudget => self.budget_id,
                    BudgetParticipation::Auto => if self.exp_is_refund { None } else { self.budget_id },
                };
                if let Some(e) = self.expenses.iter_mut().find(|x| x.id == edit_id) {
                    e.name = display_name;
                    e.category = category;
                    e.meta = meta;
                    e.amount_cents = signed_cents;
                    e.kind = kind.into();
                    e.payment_method = pm;
                    e.quantity = qty_opt;
                    e.unit = unit_opt;
                    e.billing_period_start = ps_opt;
                    e.billing_period_end = pe_opt;
                    e.budget_id = budget_id;
                    e.in_budget = self.budget_id.is_none() || budget_id == self.budget_id;
                }
            } else {
                let id = self.alloc_id();
                let budget_id = match self.exp_budget_mode {
                    BudgetParticipation::Excluded => None,
                    BudgetParticipation::CurrentBudget => self.budget_id,
                    BudgetParticipation::Auto => if self.exp_is_refund { None } else { self.budget_id },
                };
                self.expenses.push(ExpenseRow {
                    id,
                    revision: 0,
                    name: display_name,
                    category,
                    meta,
                    amount_cents: signed_cents,
                    currency: self.currency.clone(),
                    kind: kind.into(),
                    occurred_on: "2026-07-19".into(),
                    payment_method: pm,
                    note: String::new(),
                    destination_id: None,
                    to_destination_id: None,
                    quantity: qty_opt,
                    unit: unit_opt,
                    billing_period_start: ps_opt,
                    billing_period_end: pe_opt,
                    budget_id,
                    route_item_id: None,
                    detached_from_route_item_id: None,
                    in_budget: self.budget_id.is_none() || budget_id == self.budget_id,
                });
            }
            self.cancel_edit_expense();
            return;
        }

        if self.workspace_pending || self.workspace_needs_refresh { return; }
        let pm = self.exp_payment_method.text.trim().to_string();
        let edit_id = self.editing_expense_id;
        let saved_meta = self.editing_expense_meta.clone();
        let existing_meta = saved_meta.or_else(|| {
            edit_id.and_then(|eid| {
                self.expenses.iter().find(|x| x.id == eid).map(|x| EditExpenseMeta {
                    occurred_on: x.occurred_on.clone(),
                    route_item_id: x.route_item_id,
                    revision: x.revision,
                    original_budget_id: x.budget_id,
                    note: x.note.clone(),
                    destination_id: x.destination_id,
                    to_destination_id: x.to_destination_id,
                })
            })
        });
        let (budget_id, auto_budget) = match self.exp_budget_mode {
            BudgetParticipation::Excluded => (Some(None), Some(false)),
            // Preserve the edited expense's original budget ID so editing a historical-budget
            // entry from Review never silently reassigns it to the active budget.
            BudgetParticipation::CurrentBudget => {
                let target_bid = existing_meta
                    .as_ref()
                    .and_then(|m| m.original_budget_id)
                    .or(self.budget_id);
                (target_bid.map(Some), Some(false))
            }
            BudgetParticipation::Auto if self.exp_is_refund => (Some(None), Some(false)),
            BudgetParticipation::Auto => (None, edit_id.is_some().then_some(true)),
        };
        let cat = category;
        self.cancel_edit_expense();
        let date = existing_meta
            .as_ref()
            .map(|m| m.occurred_on.clone())
            .unwrap_or_else(api::today_iso);
        let route_item_id = existing_meta.as_ref().and_then(|m| m.route_item_id);
        let expected_rev = existing_meta.as_ref().map(|m| m.revision);
        let note = existing_meta.as_ref().map(|m| m.note.clone()).unwrap_or_default();
        let dest_id = existing_meta.as_ref().and_then(|m| m.destination_id);
        let to_dest_id = existing_meta.as_ref().and_then(|m| m.to_destination_id);
        self.spawn_live(move |origin, token| {
            let pm_opt = if pm.is_empty() { None } else { Some(pm.as_str()) };
            let qty_opt = if qty_str.is_empty() { None } else { Some(qty_str.as_str()) };
            let unit_opt = if unit_str.is_empty() { None } else { Some(unit_str.as_str()) };
            let ps_opt = if p_start.is_empty() { None } else { Some(p_start.as_str()) };
            let pe_opt = if p_end.is_empty() { None } else { Some(p_end.as_str()) };
            if let Some(eid) = edit_id {
                api::update_expense(
                    origin,
                    token,
                    api::UpdateExpenseRequest {
                        entry_id: eid,
                        kind,
                        amount_cents: cents,
                        category: &cat,
                        merchant: &display_name,
                        note: &note,
                        destination_id: dest_id,
                        to_destination_id: to_dest_id,
                        occurred_on: &date,
                        payment_method: pm_opt,
                        quantity: qty_opt,
                        unit: unit_opt,
                        billing_period_start: ps_opt,
                        billing_period_end: pe_opt,
                        budget_id,
                        auto_budget,
                        route_item_id,
                        expected_revision: expected_rev,
                    },
                )
            } else {
                api::create_expense(
                    origin,
                    token,
                    api::CreateExpenseRequest {
                        kind,
                        amount_cents: cents,
                        category: &cat,
                        merchant: &display_name,
                        occurred_on: &date,
                        payment_method: pm_opt,
                        quantity: qty_opt,
                        unit: unit_opt,
                        billing_period_start: ps_opt,
                        billing_period_end: pe_opt,
                        budget_id,
                    },
                )
            }
        });
    }

    pub(crate) fn delete_expense(&mut self, id: i64) {
        if self.mode == Mode::Demo {
            self.expenses.retain(|e| e.id != id);
            return;
        }
        self.spawn_live(move |origin, token| api::delete_expense(origin, token, id));
    }

}
