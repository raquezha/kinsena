//! Payday checklist, payment, undo, linking, and finish actions.

use crate::{FinishStep, MEASUREMENT_UNITS, Mode, State, WorkerEvent, api};
use rune::TextEdit;
use std::thread;

impl State {
    pub(crate) fn toggle_bill(&mut self, id: i64) {
        if !self.payday_can_toggle_bill(id) { return; }
        let Some(bill) = self.bills.iter().find(|b| b.id == id) else { return; };
        if bill.skipped { return; }
        // Linked-expense uncheck confirmation applies whether Spending is enabled or disabled.
        if bill.paid && bill.linked_transaction_id.is_some() {
            if !self.payday_can_write() { return; }
            if self.selected_bill_id != Some(id) {
                self.open_bill_sheet(id);
            }
            self.undo_linked_bill_id = Some(id);
            return;
        }
        self.set_bill_checked(id);
    }

    pub(crate) fn confirm_undo_linked_bill(&mut self, id: i64, remove_transaction: bool) {
        if !self.payday_can_toggle_bill(id) { return; }
        let Some(bill) = self.bills.iter().find(|b| b.id == id) else { return; };
        if !bill.paid || bill.linked_transaction_id.is_none() {
            self.undo_linked_bill_id = None;
            return;
        }
        let revision = bill.revision;
        self.undo_linked_bill_id = None;
        self.selected_bill_id = None;
        if self.mode == Mode::Demo {
            if let Some(b) = self.bills.iter_mut().find(|b| b.id == id) {
                b.paid = false;
                b.linked_transaction_id = None;
                b.actual_paid_amount = None;
            }
            return;
        }
        let (Some(origin), Some(token)) = (self.session.origin.clone(), self.session.token.clone()) else {
            return;
        };
        self.pending_bill_ids.insert(id);
        self.workspace_pending = true;
        self.error = None;
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let result = api::undo_pay_item(&origin, &token, id, revision, remove_transaction);
            let _ = tx.send(WorkerEvent::BillToggled {
                token,
                id,
                error: result.err(),
            });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub(crate) fn set_bill_checked(&mut self, id: i64) {
        if !self.payday_can_toggle_bill(id) { return; }
        let Some(bill) = self.bills.iter_mut().find(|b| b.id == id) else { return; };
        if bill.skipped { return; }
        let next_done = !bill.paid;
        if self.mode == Mode::Demo {
            bill.paid = next_done;
            return;
        }
        let revision = bill.revision;
        let (Some(origin), Some(token)) = (self.session.origin.clone(), self.session.token.clone()) else {
            return;
        };
        self.pending_bill_ids.insert(id);
        self.workspace_pending = true;
        self.error = None;
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            // Never unconditionally delete linked expenses here; linked unchecks go through
            // confirm_undo_linked_bill via the confirmation side panel.
            let result = api::set_item_done(&origin, &token, id, next_done, revision);
            let _ = tx.send(WorkerEvent::BillToggled {
                token,
                id,
                error: result.err(),
            });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub(crate) fn confirm_bill_payment(&mut self, id: i64) {
        if !self.payday_can_write() { return; }
        let Some(bill) = self.bills.iter_mut().find(|b| b.id == id) else { return; };
        if bill.skipped || self.selected_bill_id != Some(id)
            || self.selected_bill_revision != Some(bill.revision) {
            self.error = Some("Item changed. Reopen its details before confirming.".into());
            return;
        }
        if bill.paid && (!self.record_bill_tx || !self.spending_enabled || bill.linked_transaction_id.is_some()) {
            self.selected_bill_id = None;
            return;
        }
        if !self.record_bill_tx || !self.spending_enabled {
            self.set_bill_checked(id);
            self.selected_bill_id = None;
            return;
        }
        let Some(cents) = api::parse_cents(&self.actual_bill_amount.text) else {
            self.error = Some("Enter a valid positive actual amount.".into());
            return;
        };
        let expected_revision = bill.revision;
        let dest_id = bill.destination_id;
        let pm = self.bill_payment_method.text.trim().to_string();
        let b_qty = self.bill_quantity.text.trim().to_string();
        let selected_b_unit = MEASUREMENT_UNITS[self.bill_unit_idx % MEASUREMENT_UNITS.len()];
        let b_unit = if selected_b_unit == "Custom" {
            match crate::format::validate_unit_label(&self.bill_unit_custom.text) {
                Ok(u) => u,
                Err(msg) => {
                    self.error = Some(msg.into());
                    return;
                }
            }
        } else {
            selected_b_unit.to_string()
        };
        let b_p_start = self.bill_period_start.text.trim().to_string();
        let b_p_end = self.bill_period_end.text.trim().to_string();
        self.selected_bill_id = None;
        self.bill_payment_method = TextEdit::new("");
        self.bill_show_details = false;
        self.bill_quantity = TextEdit::new("");
        self.bill_unit_idx = 0;
        self.bill_unit_custom = TextEdit::new("");
        self.bill_period_start = TextEdit::new("");
        self.bill_period_end = TextEdit::new("");
        self.error = None;
        if self.mode == Mode::Demo {
            // Actual payments never alter the plan.
            bill.paid = true;
            bill.actual_paid_amount = Some(cents);
            return;
        }
        let date = api::today_iso();
        self.spawn_live(move |origin, token| {
            let pm_opt = if pm.is_empty() { None } else { Some(pm.as_str()) };
            let qty_opt = if b_qty.is_empty() { None } else { Some(b_qty.as_str()) };
            let unit_opt = if b_unit.is_empty() { None } else { Some(b_unit.as_str()) };
            let ps_opt = if b_p_start.is_empty() { None } else { Some(b_p_start.as_str()) };
            let pe_opt = if b_p_end.is_empty() { None } else { Some(b_p_end.as_str()) };
            api::pay_item(
                origin,
                token,
                api::PayItemRequest {
                    item_id: id,
                    actual_amount: cents,
                    expected_revision,
                    record_transaction: true,
                    destination_id: dest_id,
                    payment_method: pm_opt,
                    quantity: qty_opt,
                    unit: unit_opt,
                    billing_period_start: ps_opt,
                    billing_period_end: pe_opt,
                    occurred_on: &date,
                },
            )
        });
    }

    pub(crate) fn link_expense_to_bill(&mut self, item_id: i64, tx_id: i64) {
        if !self.payday_can_write() { return; }
        let Some(expected_revision) = self.bills.iter().find(|b| b.id == item_id).map(|b| b.revision) else { return; };
        let Some(expected_tx_revision) = self.expenses.iter().find(|e| e.id == tx_id).map(|e| e.revision) else { return; };
        if self.selected_bill_id != Some(item_id) || self.selected_bill_revision != Some(expected_revision) {
            self.error = Some("Item changed. Reopen its details before linking.".into());
            return;
        }
        let exclude = self.link_exclude_budget;
        self.selected_bill_id = None;
        self.selected_bill_revision = None;
        self.link_exclude_budget = false;
        self.error = None;
        if self.mode == Mode::Demo {
            let amt = self.expenses.iter().find(|e| e.id == tx_id).map(|e| e.amount_cents.abs());
            if let Some(exp) = self.expenses.iter_mut().find(|e| e.id == tx_id) {
                exp.route_item_id = Some(item_id);
                exp.detached_from_route_item_id = None;
                if exclude {
                    exp.budget_id = None;
                    exp.in_budget = false;
                }
            }
            if let Some(bill) = self.bills.iter_mut().find(|b| b.id == item_id) {
                bill.linked_transaction_id = Some(tx_id);
                bill.actual_paid_amount = amt;
                bill.has_kept_expense = false;
                bill.kept_expense_amount = None;
            }
            return;
        }
        self.spawn_live(move |origin, token| {
            api::link_transaction(
                origin,
                token,
                api::LinkTransactionRequest {
                    item_id,
                    transaction_id: tx_id,
                    exclude_from_budget: exclude,
                    expected_revision,
                    expected_tx_revision,
                },
            )
        });
    }

    pub(crate) fn toggle_skip_bill(&mut self, id: i64) {
        if !self.payday_can_write() { return; }
        let Some(bill) = self.bills.iter_mut().find(|b| b.id == id) else {
            return;
        };
        if bill.paid && !bill.skipped {
            self.error = Some("Undo the check before skipping this item.".into());
            return;
        }
        let next_skipped = !bill.skipped;
        if self.mode == Mode::Demo {
            bill.skipped = next_skipped;
            if next_skipped {
                bill.paid = false;
            } else {
                bill.amount_cents = bill.full_amount_cents;
            }
            return;
        }
        let decision = if next_skipped { "SKIPPED" } else { "FULL" };
        self.spawn_live(move |origin, token| api::decide_item(origin, token, id, decision));
    }

    pub(crate) fn open_bill_sheet(&mut self, id: i64) {
        if !self.payday_can_write() { return; }
        if self.selected_bill_id == Some(id) {
            self.selected_bill_id = None;
            return;
        }
        if let Some(b) = self.bills.iter().find(|b| b.id == id) {
            let is_account = b.destination_id.is_some_and(|did| {
                self.destinations.iter().any(|d| d.id == did && d.kind == "ACCOUNT")
            });
            self.edit_bill_amount = TextEdit::new(if b.amount_unknown { String::new() } else { api::format_cents_plain(b.full_amount_cents) });
            self.actual_bill_amount = TextEdit::new(api::format_cents_plain(b.amount_cents));
            self.bill_payment_method = TextEdit::new(b.payment_method.clone().unwrap_or_default());
            self.record_bill_tx = if b.paid { b.linked_transaction_id.is_none() && !b.has_kept_expense } else { !b.has_kept_expense && !is_account };
            self.link_exclude_budget = false;
            self.selected_bill_id = Some(id);
            self.finish_open = false;
            self.selected_bill_revision = Some(b.revision);
            self.error = None;
        }
    }

    pub(crate) fn open_finish_payday(&mut self) {
        if self.finish_open {
            self.finish_open = false;
            self.finish_step = FinishStep::Confirm;
            return;
        }
        self.selected_bill_id = None;
        self.finish_step = FinishStep::Confirm;
        self.finish_open = true;
        self.error = None;
    }

}
