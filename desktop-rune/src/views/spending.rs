use crate::{
    MEASUREMENT_UNITS, State, format_money, icons, theme, KinsenaTheme,
};
use crate::types::{BudgetParticipation, SpendingMode};
use crate::views::{empty_state, error_banner, pill_action, summary_amount};
use rune::tok::motion;
use rune::{El, col, el, row, text, text_input};
use std::collections::BTreeMap;

pub(crate) fn view_spending(s: &State, t: &KinsenaTheme) -> El {
    let budget_cur_known = s.budget_currency.is_some() && s.budget_net_spent.is_some() && s.budget_remaining.is_some();
    let budget_cur = s.budget_currency.as_deref().unwrap_or(&s.currency);
    let spent = s.budget_net_spent.unwrap_or_else(|| if s.mode == crate::Mode::Demo { s.spent_cents() } else { 0 });
    let left = s.budget_remaining.unwrap_or_else(|| if s.mode == crate::Mode::Demo { s.spending_left_cents() } else { 0 });
    let daily = if s.days_left > 0 { left.max(0) / s.days_left } else { s.daily_allowance_cents() };
    let ratio = if budget_cur_known && s.budget_cents > 0 {
        (spent as f32 / s.budget_cents as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let used_cats = s.used_categories();

    let masked = s.hide_money;
    let money_str = |v: i64| {
        if masked {
            "••••".to_string()
        } else {
            format_money(v, budget_cur)
        }
    };

    let hero = if s.budget_id.is_some() && !budget_cur_known {
        let pick_code = crate::BUDGET_CURRENCIES[s.confirm_currency_idx % crate::BUDGET_CURRENCIES.len()];
        let mut h = col()
            .w_full()
            .px(24.0)
            .py(20.0)
            .gap(10.0)
            .radius(22.0)
            .fill(t.surface)
            .border(1.0, t.line)
            .child(text("BUDGET LEFT").font(theme::SUMMARY_LABEL).color(t.ink_muted))
            .child(text("Unavailable").font(theme::PAGE_TITLE).color(t.ink))
            .child(
                text(format!("Confirm your existing budget's currency to continue. Your current setting is {}.", s.currency))
                    .font(theme::ENTRY_META)
                    .color(t.ink_muted),
            );
        if !s.budget_recorded_by_currency.is_empty() {
            let parts: Vec<String> = s
                .budget_recorded_by_currency
                .iter()
                .map(|c| if masked { "••••".into() } else { format_money(c.net_spent, &c.currency) })
                .collect();
            h = h.child(text(format!("Recorded separately: {}", parts.join(" · "))).font(theme::ENTRY_META).color(t.ink_muted));
        }
        let confirm_lbl = format!("Confirm {pick_code}");
        let change_lbl = format!(
            "Change ({}/{})",
            (s.confirm_currency_idx % crate::BUDGET_CURRENCIES.len()) + 1,
            crate::BUDGET_CURRENCIES.len()
        );
        h.child(
            row()
                .gap(8.0)
                .items_center()
                .child(
                    row()
                        .key("confirm-budget-currency-btn")
                        .px(14.0)
                        .h(34.0)
                        .center()
                        .radius(999.0)
                        .fill(t.accent)
                        .focusable(true)
                        .on_press(|s: &mut State| s.confirm_budget_currency())
                        .child(text(confirm_lbl).font(theme::CHIP_LABEL).color(t.accent_ink)),
                )
                .child(
                    row()
                        .key("cycle-confirm-currency")
                        .px(14.0)
                        .h(34.0)
                        .center()
                        .radius(999.0)
                        .fill(t.subtle)
                        .border(1.0, t.line)
                        .focusable(true)
                        .on_press(|s: &mut State| {
                            s.confirm_currency_idx = (s.confirm_currency_idx + 1) % crate::BUDGET_CURRENCIES.len();
                        })
                        .child(text(change_lbl).font(theme::CHIP_LABEL).color(t.ink_secondary)),
                ),
        )
    } else {
        let mut h = col()
        .w_full()
        .px(24.0)
        .py(20.0)
        .gap(10.0)
        .radius(22.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(
            row()
                .w_full()
                .items_center()
                .child(text(if left < 0 { "OVER BUDGET" } else { "BUDGET LEFT" }).font(theme::SUMMARY_LABEL).color(t.ink_muted))
                .child(el().grow(1.0))
                .child(
                    row()
                        .gap(8.0)
                        .child(pill_action("recap-budget-btn", if s.show_recap { "Hide recap" } else { "Recap" }, false, t, |s| {
                            s.toggle_recap();
                        }))
                        .child(pill_action("edit-budget-btn", "Edit budget", false, t, |s| {
                            s.show_budget_form = !s.show_budget_form;
                            s.error = None;
                        })),
                ),
        )
        .child(summary_amount(left.abs(), budget_cur, masked, t))
        .child(text(format!("{} spent of {}", money_str(spent), money_str(s.budget_cents))).font(theme::ENTRY_META).color(t.ink_muted));
        if s.budget_mismatched_count > 0 {
            h = h.child(
                text(format!("{} entries in another currency excluded from this budget total.", s.budget_mismatched_count))
                    .font(theme::ENTRY_META)
                    .color(t.ink_muted),
            );
        }
        h.child(
            row()
                .w_full()
                .h(8.0)
                .radius(4.0)
                .fill(t.subtle)
                .child(
                    el().key("spending-progress")
                        .h(8.0)
                        .grow(ratio.max(0.001))
                        .radius(4.0)
                        .fill(if left < 0 { t.danger } else { t.accent })
                        .motion(motion::SNAPPY),
                )
                .child(el().h(8.0).grow((1.0 - ratio).max(0.0))),
        )
        .child(
            row()
                .w_full()
                .child(text(format!("{} / day", money_str(daily))).font(theme::LEGEND_VALUE).color(t.ink))
                .child(el().grow(1.0))
                .child(text(if s.days_left == 1 { "1 day left".to_string() } else { format!("{} days left", s.days_left) }).font(theme::ENTRY_META).color(t.ink_muted)),
        )
    };

    let mut page = col()
        .grow(1.0)
        .h_full()
        .px(28.0)
        .py(20.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .items_center()
                .child(text("Spending").font(theme::PAGE_TITLE).color(t.ink))
                .child(el().grow(1.0))
                .child(
                    row()
                        .gap(6.0)
                        .child(pill_action("spending-group-btn", "Group purchase", false, t, |s| {
                            s.open_grouped_purchase();
                        }))
                        .child(pill_action("spending-cat-manage-btn", "Manage categories", false, t, |s| {
                            s.open_category_manager();
                        }))
                        .child(pill_action("spending-mode-entries", "Entries", s.spending_mode == SpendingMode::Entries, t, |s| {
                            s.spending_mode = SpendingMode::Entries;
                            s.spending_by_category = false;
                        }))
                        .child(pill_action("spending-mode-categories", "Categories", s.spending_mode == SpendingMode::Categories, t, |s| {
                            s.spending_mode = SpendingMode::Categories;
                            s.spending_by_category = true;
                        }))
                        .child(pill_action("spending-mode-review", "Review", s.spending_mode == SpendingMode::Review, t, |s| {
                            s.spending_mode = SpendingMode::Review;
                            s.fetch_spending_review();
                        })),
                ),
        )
        .child(hero);

    if s.show_recap
        && let Some(recap) = &s.recap
    {
        let recap_cur = recap.currency.as_deref().unwrap_or(budget_cur);
        let recap_money = |v: i64| {
            if masked { "••••".to_string() } else { format_money(v, recap_cur) }
        };
        let mut recap_card = col()
                .w_full()
                .px(20.0)
                .py(18.0)
                .gap(10.0)
                .radius(20.0)
                .fill(t.surface)
                .border(1.0, t.line);
        if let (Some(_rem), Some(_net), Some(pct), Some(overspent)) = (recap.remaining, recap.net_spent, recap.percent_used, recap.is_overspent) {
            recap_card = recap_card
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .child(text("Spending recap").font(theme::ENTRY_NAME).color(t.ink))
                        .child(el().grow(1.0))
                        .child(
                            text(if overspent {
                                format!("{pct}% used · Over budget")
                            } else {
                                format!("{pct}% used")
                            })
                            .font(theme::ENTRY_META)
                            .color(if overspent { t.danger } else { t.ink_muted }),
                        ),
                );
        } else {
            recap_card = recap_card
                .child(text("Spending recap").font(theme::ENTRY_NAME).color(t.ink))
                .child(text("Confirm this budget's currency before viewing remaining balance.").font(theme::ENTRY_META).color(t.ink_muted));
        }
            if !recap.top_categories.is_empty() {
                recap_card = recap_card
                    .child(el().w_full().h(1.0).fill(t.line))
                    .child(text("Top categories").font(theme::FORM_LABEL).color(t.ink_muted));
                for cat in &recap.top_categories {
                    recap_card = recap_card.child(
                        row()
                            .w_full()
                            .items_center()
                            .child(text(cat.category.clone()).font(theme::ENTRY_NAME).color(t.ink))
                            .child(el().grow(1.0))
                            .child(text(money_str(cat.amount)).font(theme::ENTRY_AMOUNT).color(t.ink)),
                    );
                }
            }
            if let Some(pv) = &recap.payday_variance
                && !pv.bills.is_empty()
            {
                let (var_label, var_color) = match pv.variance {
                    Some(0) => ("On plan".to_string(), t.ink_muted),
                    Some(v) if v < 0 => (format!("{} saved", recap_money(-v)), t.ink_muted),
                    Some(v) => (format!("{} over", recap_money(v)), t.danger),
                    None if pv.mismatched_currency_count > 0 => (
                        "Currency mismatch".to_string(),
                        t.ink_muted,
                    ),
                    None => ("Variance unavailable".to_string(), t.ink_muted),
                };
                recap_card = recap_card
                    .child(el().w_full().h(1.0).fill(t.line))
                    .child(
                        row()
                            .w_full()
                            .child(text(format!("Bills ({})", pv.payday_title)).font(theme::FORM_LABEL).color(t.ink_muted))
                            .child(el().grow(1.0))
                            .child(text(var_label).font(theme::ENTRY_META).color(var_color)),
                    );
                for bill in &pv.bills {
                    let bill_actual_cur = if bill.actual_currency.trim().is_empty() {
                        recap_cur
                    } else {
                        bill.actual_currency.as_str()
                    };
                    let actual_str = if masked {
                        "••••".to_string()
                    } else {
                        format_money(bill.actual_amount, bill_actual_cur)
                    };
                    let plan_str = if bill.is_currency_mismatch {
                        if let Some(pc) = pv.payday_currency.as_deref() {
                            if masked {
                                "different currency".to_string()
                            } else {
                                format!("plan {} (different currency)", format_money(bill.planned_amount, pc))
                            }
                        } else {
                            "different currency".to_string()
                        }
                    } else if let Some(pc) = pv.payday_currency.as_deref() {
                        if masked {
                            "plan ••••".to_string()
                        } else {
                            format!("plan {}", format_money(bill.planned_amount, pc))
                        }
                    } else {
                        "plan unavailable".to_string()
                    };
                    recap_card = recap_card.child(
                        row()
                            .w_full()
                            .items_center()
                            .gap(8.0)
                            .child(text(bill.name.clone()).font(theme::ENTRY_NAME).color(t.ink))
                            .child(el().grow(1.0))
                            .child(text(plan_str).font(theme::ENTRY_META).color(t.ink_muted))
                            .child(text(actual_str).font(theme::ENTRY_AMOUNT).color(t.ink)),
                    );
                }
            }
            page = page.child(recap_card);
    }

    if s.show_budget_form {
        page = page.child(
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .child(
                    el().grow(1.0).child(crate::amount_editor::amount_button(
                        "budget-amount-input",
                        &s.budget_amount_input.text,
                        &s.currency,
                        "New budget amount (e.g. 15000.00)",
                        t,
                        |s: &mut State| {
                            let initial = s.budget_amount_input.text.clone();
                            s.amount_editor.open_for(
                                crate::amount_editor::AmountEditorTarget::BudgetAmount,
                                "Budget amount",
                                "Spending budget",
                                &initial,
                                true,
                                false,
                            );
                        },
                    )),
                )
                .child(pill_action("save-budget-btn", "Save budget", true, t, |s| s.save_budget())),
        );
    }

    let add_bar = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            text_input(&s.exp_name_input, theme::INPUT_TEXT)
                .key("exp-name")
                .label("Merchant")
                .placeholder("Lunch or coffee", t.ink_muted)
                .color(t.ink)
                .grow(1.0)
                .h(40.0)
                .px(14.0)
                .py(10.0)
                .radius(14.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .focus_border(t.accent)
                .on_edit(|s: &mut State| &mut s.exp_name_input),
        )
        .child(
            text_input(&s.exp_category_input, theme::INPUT_TEXT)
                .key("exp-category")
                .label("Category")
                .placeholder("Category", t.ink_muted)
                .color(t.ink)
                .w(128.0)
                .h(40.0)
                .px(12.0)
                .py(10.0)
                .radius(14.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .focus_border(t.accent)
                .on_edit(|s: &mut State| &mut s.exp_category_input),
        )
        .child(if !used_cats.is_empty() {
            row()
                .key("cycle-category")
                .px(10.0)
                .h(34.0)
                .center()
                .radius(999.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .focusable(true)
                .on_press(|s: &mut State| {
                    let used = s.used_categories();
                    if !used.is_empty() {
                        let cur = s.exp_category_input.text.trim();
                        let next_idx = used
                            .iter()
                            .position(|c| c.eq_ignore_ascii_case(cur))
                            .map(|i| (i + 1) % used.len())
                            .unwrap_or(0);
                        s.exp_category_input = rune::TextEdit::new(used[next_idx].clone());
                    }
                })
                .child(text("Used").font(theme::SMALL_LABEL).color(t.ink_secondary))
        } else {
            el()
        })
        .child(
            el().w(140.0).child(crate::amount_editor::amount_button(
                "exp-amount",
                &s.exp_amount_input.text,
                &s.currency,
                "0.00",
                t,
                |s: &mut State| {
                    let initial = s.exp_amount_input.text.clone();
                    let sub = if s.exp_is_refund {
                        "Refund"
                    } else {
                        "Recorded expense"
                    };
                    s.amount_editor.open_for(
                        crate::amount_editor::AmountEditorTarget::ExpenseAmount,
                        "Enter amount",
                        sub,
                        &initial,
                        false,
                        false,
                    );
                },
            )),
        )
        .child(pill_action("add-expense-btn", if s.editing_expense_id.is_some() { "Save changes" } else if s.exp_is_refund { "Add refund" } else { "Add expense" }, true, t, |s| s.add_expense()));

    let budget_mode_label = match s.exp_budget_mode {
        BudgetParticipation::Excluded => "Excluded",
        BudgetParticipation::CurrentBudget => "This budget",
        BudgetParticipation::Auto => "Auto budget",
    };
    let mut options_bar = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            row()
                .key("exp-pm-picker-btn")
                .px(12.0)
                .h(34.0)
                .items_center()
                .radius(999.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .focusable(true)
                .on_press(|s: &mut State| {
                    s.open_payment_method_picker(crate::spending_sheets::PmPickerTarget::SingleExpense);
                })
                .child(
                    text(if s.exp_payment_method.text.trim().is_empty() {
                        "Payment method".to_string()
                    } else {
                        s.exp_payment_method.text.trim().to_string()
                    })
                    .font(theme::SMALL_LABEL)
                    .color(if s.exp_payment_method.text.trim().is_empty() { t.ink_muted } else { t.ink }),
                ),
        )
        .child(pill_action("toggle-exp-kind", if s.exp_is_refund { "Refund" } else { "Expense" }, s.exp_is_refund, t, |s| {
            s.exp_is_refund = !s.exp_is_refund;
        }))
        .child(pill_action("cycle-budget-mode", budget_mode_label, s.exp_budget_mode == BudgetParticipation::Excluded, t, |s| {
            s.exp_budget_mode = s.exp_budget_mode.cycle(s.budget_id.is_some());
        }))
        .child(pill_action("toggle-exp-details", if s.exp_show_details { "Hide details" } else { "Additional details" }, s.exp_show_details, t, |s| {
            s.exp_show_details = !s.exp_show_details;
        }));
    if s.editing_expense_id.is_some() {
        options_bar = options_bar.child(pill_action("cancel-edit-exp", "Cancel", false, t, |s| {
            s.cancel_edit_expense();
        }));
    }

    let budget_mode_helper = match s.exp_budget_mode {
        BudgetParticipation::Excluded => "Tracked separately in Review; does not affect any budget.",
        BudgetParticipation::CurrentBudget => "Counts toward the currently selected budget.",
        BudgetParticipation::Auto => "Automatically matches the budget covering the entry date.",
    };
    page = page
        .child(add_bar)
        .child(options_bar)
        .child(text(budget_mode_helper).font(theme::SMALL_LABEL).color(t.ink_muted));
    if s.exp_show_details {
        let selected_unit = MEASUREMENT_UNITS[s.exp_unit_idx % MEASUREMENT_UNITS.len()];
        let unit_label = match selected_unit {
            "" => "No unit",
            u => u,
        };
        let mut details_row = row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(
                text_input(&s.exp_quantity, theme::INPUT_TEXT)
                    .key("exp-quantity")
                    .label("Quantity")
                    .placeholder("Qty (e.g. 185.5)", t.ink_muted)
                    .color(t.ink)
                    .w(128.0)
                    .h(34.0)
                    .px(12.0)
                    .py(7.0)
                    .radius(12.0)
                    .fill(t.surface)
                    .border(1.0, t.line)
                    .focus_border(t.accent)
                    .on_edit(|s: &mut State| &mut s.exp_quantity),
            )
            .child(pill_action("cycle-exp-unit", unit_label, s.exp_unit_idx != 0, t, |s| {
                s.exp_unit_idx = (s.exp_unit_idx + 1) % MEASUREMENT_UNITS.len();
            }));
        if selected_unit == "Custom" {
            details_row = details_row.child(
                text_input(&s.exp_unit_custom, theme::INPUT_TEXT)
                    .key("exp-unit-custom")
                    .label("Custom unit")
                    .placeholder("Unit (e.g. pack)", t.ink_muted)
                    .color(t.ink)
                    .w(128.0)
                    .h(34.0)
                    .px(12.0)
                    .py(7.0)
                    .radius(12.0)
                    .fill(t.surface)
                    .border(1.0, t.line)
                    .focus_border(t.accent)
                    .on_edit(|s: &mut State| &mut s.exp_unit_custom),
            );
        }
        page = page.child(
            details_row
                .child(
                    text_input(&s.exp_period_start, theme::INPUT_TEXT)
                        .key("exp-period-start")
                        .label("Billing period start")
                        .placeholder("Start YYYY-MM-DD", t.ink_muted)
                        .color(t.ink)
                        .grow(1.0)
                        .h(34.0)
                        .px(12.0)
                        .py(7.0)
                        .radius(12.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.exp_period_start),
                )
                .child(
                    text_input(&s.exp_period_end, theme::INPUT_TEXT)
                        .key("exp-period-end")
                        .label("Billing period end")
                        .placeholder("End YYYY-MM-DD", t.ink_muted)
                        .color(t.ink)
                        .grow(1.0)
                        .h(34.0)
                        .px(12.0)
                        .py(7.0)
                        .radius(12.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.exp_period_end),
                ),
        );
    }

    if let Some(err) = &s.error {
        page = page.child(error_banner(err.clone(), t));
    }

    let mut list = col().w_full().radius(22.0).fill(t.surface).border(1.0, t.line);
    if s.spending_by_category {
        let mut totals: BTreeMap<String, i64> = BTreeMap::new();
        for e in &s.expenses {
            if e.in_budget {
                *totals.entry(e.category.clone()).or_insert(0) += e.amount_cents;
            }
        }
        let mut sorted: Vec<(String, i64)> = totals.into_iter().collect();
        sorted.sort_by_key(|a| std::cmp::Reverse(a.1));
        if sorted.is_empty() {
            list = list.child(empty_state(
                &icons::WALLET,
                "No expenses yet",
                "Add an expense above to track your spending.",
                t,
            ));
        }
        for (idx, (cat, total)) in sorted.iter().enumerate() {
            if idx > 0 {
                list = list.child(el().w_full().h(1.0).fill(t.line));
            }
            list = list.child(
                row()
                    .w_full()
                    .px(18.0)
                    .py(11.0)
                    .gap(12.0)
                    .items_center()
                    .child(icons::category_badge(cat, t))
                    .child(text(cat.clone()).font(theme::ENTRY_NAME).color(t.ink))
                    .child(el().grow(1.0))
                    .child(text(money_str(*total)).font(theme::ENTRY_AMOUNT).color(t.ink)),
            );
        }
    } else {
        for (idx, exp) in s.expenses.iter().rev().enumerate() {
            if idx > 0 {
                list = list.child(el().w_full().h(1.0).fill(t.line));
            }
            let id = exp.id;
            let sign = if exp.amount_cents < 0 { "+" } else { "-" };
            list = list.child(
                row()
                    .key(format!("exp-{id}"))
                    .w_full()
                    .px(18.0)
                    .py(10.0)
                    .items_center()
                    .gap(12.0)
                    .focusable(true)
                    .label("Edit expense")
                    .on_press(move |s: &mut State| s.start_edit_expense(id))
                    .child(icons::category_badge(&exp.category, t))
                    .child(
                        col()
                            .grow(1.0)
                            .gap(2.0)
                            .child(text(exp.name.clone()).font(theme::ENTRY_NAME).color(t.ink))
                            .child(text(exp.meta.clone()).font(theme::ENTRY_META).color(t.ink_muted)),
                    )
                    .child(text(if masked { "••••".to_string() } else { format!("{sign}{}", format_money(exp.amount_cents.abs(), &exp.currency)) }).font(theme::ENTRY_AMOUNT).color(t.ink))
                    .child(
                        row()
                            .key(format!("del-exp-{id}"))
                            .px(8.0)
                            .py(4.0)
                            .radius(8.0)
                            .focusable(true)
                            .label("Delete expense")
                            .on_press(move |s: &mut State| s.delete_expense(id))
                            .child(icons::render(&icons::X, 15.0, t.ink_muted)),
                    ),
            );
        }
    }

    if s.spending_mode == SpendingMode::Review {
        let preset_bar = row()
            .w_full()
            .gap(6.0)
            .items_center()
            .child(pill_action("rev-preset-today", "Today", s.review.preset == crate::state::ReviewDatePreset::Today, t, |s| {
                let today = crate::api::today_iso();
                s.review.preset = crate::state::ReviewDatePreset::Today;
                s.review.start = rune::TextEdit::new(&today);
                s.review.end = rune::TextEdit::new(&today);
                s.fetch_spending_review();
            }))
            .child(pill_action("rev-preset-week", "This week", s.review.preset == crate::state::ReviewDatePreset::ThisWeek, t, |s| {
                let (start, end) = crate::format::week_range_monday(&crate::api::today_iso());
                s.review.preset = crate::state::ReviewDatePreset::ThisWeek;
                s.review.start = rune::TextEdit::new(&start);
                s.review.end = rune::TextEdit::new(&end);
                s.fetch_spending_review();
            }))
            .child(pill_action("rev-preset-month", "This month", s.review.preset == crate::state::ReviewDatePreset::ThisMonth, t, |s| {
                let (start, end) = crate::format::month_range(&crate::api::today_iso());
                s.review.preset = crate::state::ReviewDatePreset::ThisMonth;
                s.review.start = rune::TextEdit::new(&start);
                s.review.end = rune::TextEdit::new(&end);
                s.fetch_spending_review();
            }))
            .child(pill_action("rev-preset-custom", "Custom", s.review.preset == crate::state::ReviewDatePreset::Custom, t, |s| {
                s.review.preset = crate::state::ReviewDatePreset::Custom;
            }));

        let cat_needle = s.review.category_search.text.trim().to_ascii_lowercase();
        let pm_label = if s.review.payment_method.is_empty() {
            "All methods".to_string()
        } else {
            s.review.payment_method.clone()
        };
        let mut cat_matches = row().w_full().gap(6.0).items_center().child(
            pill_action("rev-cat-all", "All", s.review.category.is_empty(), t, |s| {
                s.review.category.clear();
                s.review.category_search = rune::TextEdit::new("");
                s.fetch_spending_review();
            }),
        );
        if let Some(ref rev) = s.review.data {
            for cat in rev
                .available_categories
                .iter()
                .filter(|c| cat_needle.is_empty() || c.to_ascii_lowercase().contains(&cat_needle))
                .take(8)
            {
                let c_key = format!("rev-cat-{}", cat.to_lowercase().replace(' ', "-"));
                let c_val = cat.clone();
                let c_lbl = cat.clone();
                let active = s.review.category == *cat;
                cat_matches = cat_matches.child(
                    row()
                        .key(c_key)
                        .px(12.0)
                        .h(28.0)
                        .items_center()
                        .radius(14.0)
                        .fill(if active { t.accent } else { t.surface })
                        .border(if active { 0.0 } else { 1.0 }, t.line)
                        .focusable(true)
                        .on_press(move |s: &mut State| {
                            s.review.category = c_val.clone();
                            s.fetch_spending_review();
                        })
                        .child(text(c_lbl).font(theme::CHIP_LABEL).color(if active { t.accent_ink } else { t.ink_secondary })),
                );
            }
        }
        let cat_bar = col()
            .w_full()
            .gap(8.0)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .items_center()
                    .child(
                        text_input(&s.review.category_search, theme::INPUT_TEXT)
                            .key("rev-cat-search")
                            .label("Search categories")
                            .placeholder("Search categories", t.ink_muted)
                            .color(t.ink)
                            .grow(1.0)
                            .h(34.0)
                            .px(12.0)
                            .py(7.0)
                            .radius(12.0)
                            .fill(t.surface)
                            .border(1.0, t.line)
                            .on_edit(|s: &mut State| &mut s.review.category_search),
                    )
                    .child(
                        row()
                            .key("rev-pm-cycle")
                            .px(12.0)
                            .h(34.0)
                            .items_center()
                            .radius(12.0)
                            .fill(t.surface)
                            .border(1.0, t.line)
                            .focusable(true)
                            .on_press(|s: &mut State| {
                                let methods = s
                                    .review
                                    .data
                                    .as_ref()
                                    .map(|r| r.available_payment_methods.clone())
                                    .unwrap_or_default();
                                if methods.is_empty() {
                                    s.review.payment_method.clear();
                                    return;
                                }
                                if s.review.payment_method.is_empty() {
                                    s.review.payment_method = methods[0].clone();
                                } else if let Some(pos) = methods.iter().position(|m| *m == s.review.payment_method) {
                                    if pos + 1 < methods.len() {
                                        s.review.payment_method = methods[pos + 1].clone();
                                    } else {
                                        s.review.payment_method.clear();
                                    }
                                } else {
                                    s.review.payment_method.clear();
                                }
                                s.fetch_spending_review();
                            })
                            .child(text(pm_label).font(theme::CHIP_LABEL).color(t.ink)),
                    ),
            )
            .child(cat_matches);

        let filter_bar = row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(
                text_input(&s.review.start, theme::INPUT_TEXT)
                    .key("rev-start")
                    .label("Start date")
                    .placeholder("From YYYY-MM-DD", t.ink_muted)
                    .color(t.ink)
                    .grow(1.0)
                    .h(34.0)
                    .px(12.0)
                    .py(7.0)
                    .radius(12.0)
                    .fill(t.surface)
                    .border(1.0, t.line)
                    .on_edit(|s: &mut State| &mut s.review.start),
            )
            .child(
                text_input(&s.review.end, theme::INPUT_TEXT)
                    .key("rev-end")
                    .label("End date")
                    .placeholder("To YYYY-MM-DD", t.ink_muted)
                    .color(t.ink)
                    .grow(1.0)
                    .h(34.0)
                    .px(12.0)
                    .py(7.0)
                    .radius(12.0)
                    .fill(t.surface)
                    .border(1.0, t.line)
                    .on_edit(|s: &mut State| &mut s.review.end),
            )
            .child(pill_action("rev-apply", "Apply", true, t, |s| {
                s.fetch_spending_review();
            }));

        let rev_range_label = crate::format::format_date_range(
            Some(s.review.start.text.trim()),
            Some(s.review.end.text.trim()),
            false,
        );
        let mut rev_card = col()
            .w_full()
            .px(20.0)
            .py(18.0)
            .gap(12.0)
            .radius(22.0)
            .fill(t.surface)
            .border(1.0, t.line)
            .child(
                row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(text("Spending review").font(theme::ENTRY_NAME).color(t.ink))
                    .child(text(rev_range_label).font(theme::ENTRY_META).color(t.ink_muted)),
            )
            .child(
                col()
                    .w_full()
                    .gap(2.0)
                    .child(
                        text("Includes excluded and Payday-linked expenses.")
                            .font(theme::ENTRY_META)
                            .color(t.ink_muted),
                    )
                    .child(
                        text("Date filter uses entry date (weeks start Monday).")
                            .font(theme::ENTRY_META)
                            .color(t.ink_muted),
                    )
                    .child(
                        text("Monthly grouping uses single-month billing period when set.")
                            .font(theme::ENTRY_META)
                            .color(t.ink_muted),
                    ),
            )
            .child(preset_bar)
            .child(cat_bar);
        if s.review.preset == crate::state::ReviewDatePreset::Custom {
            rev_card = rev_card.child(filter_bar);
        }

        if let Some(err) = &s.review.error {
            rev_card = rev_card.child(
                row()
                    .w_full()
                    .gap(8.0)
                    .items_center()
                    .child(error_banner(err.clone(), t))
                    .child(pill_action("rev-retry", "Retry", false, t, |s| {
                        s.fetch_spending_review();
                    })),
            );
        }

        if let Some(rev) = &s.review.data {
            if rev.has_mixed_currencies {
                let mut cur_bar = row()
                    .w_full()
                    .gap(6.0)
                    .items_center()
                    .child(text("Currencies kept separate:").font(theme::ENTRY_META).color(t.ink_muted));
                for cur in &rev.available_currencies {
                    let c_key = format!("rev-cur-{}", cur.to_lowercase());
                    let c_val = cur.clone();
                    let c_lbl = cur.clone();
                    let active = rev.currency == *cur;
                    cur_bar = cur_bar.child(
                        row()
                            .key(c_key)
                            .px(10.0)
                            .h(26.0)
                            .items_center()
                            .radius(13.0)
                            .fill(if active { t.accent } else { t.surface })
                            .border(if active { 0.0 } else { 1.0 }, t.line)
                            .focusable(true)
                            .on_press(move |s: &mut State| {
                                s.review.currency = c_val.clone();
                                s.fetch_spending_review();
                            })
                            .child(text(c_lbl).font(theme::CHIP_LABEL).color(if active { t.accent_ink } else { t.ink_secondary })),
                    );
                }
                rev_card = rev_card.child(cur_bar);
            }
            if s.budget_id.is_some() {
                let rev_scope = crate::format::format_date_range(
                    Some(s.review.start.text.trim()),
                    Some(s.review.end.text.trim()),
                    true,
                );
                let budget_scope = crate::format::format_date_range(
                    Some(s.budget_start.as_str()),
                    Some(s.budget_end.as_str()),
                    true,
                );
                rev_card = rev_card.child(
                    row()
                        .w_full()
                        .gap(12.0)
                        .px(14.0)
                        .py(10.0)
                        .radius(12.0)
                        .fill(t.subtle)
                        .child(
                            col()
                                .grow(1.0)
                                .gap(2.0)
                                .child(text("Budget spending").font(theme::SUMMARY_LABEL).color(t.ink_muted))
                                .child(text(money_str(spent)).font(theme::ENTRY_AMOUNT).color(t.ink))
                                .child(text(budget_scope).font(theme::ENTRY_META).color(t.ink_muted)),
                        )
                        .child(el().w(1.0).h(44.0).fill(t.line))
                        .child(
                            col()
                                .grow(1.0)
                                .gap(2.0)
                                .child(text("Recorded expenses").font(theme::SUMMARY_LABEL).color(t.ink_muted))
                                .child(text(if masked { "••••".to_string() } else { format_money(rev.net_recorded, &rev.currency) }).font(theme::ENTRY_AMOUNT).color(t.ink))
                                .child(text(rev_scope).font(theme::ENTRY_META).color(t.ink_muted)),
                        ),
                );
            }
            let qty_heading = match rev.measurement_kind.as_str() {
                "USAGE" => "Recorded usage",
                "PURCHASED" => "Recorded purchases",
                _ => "Recorded quantities",
            };
            let coverage_lbl = if rev.cost_only_count > 0 {
                format!("{} of {} measured · {} cost-only", rev.measured_count, rev.record_count, rev.cost_only_count)
            } else {
                format!("{} of {} measured", rev.measured_count, rev.record_count)
            };
            let rec_meta = if rev.total_refunds > 0 {
                format!("{} records · {} refunded", rev.record_count, if masked { "••••".to_string() } else { format_money(rev.total_refunds, &rev.currency) })
            } else {
                format!("{} records", rev.record_count)
            };
            let mut qty_col = col()
                .grow(1.0)
                .gap(2.0)
                .child(text(qty_heading).font(theme::SUMMARY_LABEL).color(t.ink_muted));
            if rev.unit_totals.len() == 1 {
                qty_col = qty_col.child(
                    text(format!("{} {}", rev.unit_totals[0].net_quantity, rev.unit_totals[0].unit))
                        .font(theme::ENTRY_AMOUNT)
                        .color(t.ink),
                );
            } else if rev.unit_totals.len() > 1 {
                for u in &rev.unit_totals {
                    qty_col = qty_col.child(
                        text(format!("{} {}", u.net_quantity, u.unit))
                            .font(theme::ENTRY_NAME)
                            .color(t.ink),
                    );
                }
            } else {
                qty_col = qty_col.child(text("Not recorded").font(theme::ENTRY_NAME).color(t.ink_muted));
            }
            qty_col = qty_col.child(text(coverage_lbl).font(theme::ENTRY_META).color(t.ink_muted));
            let kpis = col()
                .w_full()
                .gap(10.0)
                .px(16.0)
                .py(12.0)
                .radius(14.0)
                .fill(t.subtle)
                .child(
                    col()
                        .w_full()
                        .gap(2.0)
                        .child(text("Recorded cost").font(theme::SUMMARY_LABEL).color(t.ink_muted))
                        .child(text(if masked { "••••".to_string() } else { format_money(rev.net_recorded, &rev.currency) }).font(theme::BRAND_WORDMARK).color(t.ink))
                        .child(text(rec_meta).font(theme::ENTRY_META).color(t.ink_muted)),
                )
                .child(el().w_full().h(1.0).fill(t.line))
                .child(qty_col);
            rev_card = rev_card.child(kpis);

            if rev.multi_month_excluded_count > 0 {
                rev_card = rev_card.child(
                    text(format!(
                        "{} multi-month period(s) included in totals and records, not assigned to one month.",
                        rev.multi_month_excluded_count
                    ))
                    .font(theme::ENTRY_META)
                    .color(t.ink_muted),
                );
            }

            if rev.trend_eligible
                && let Some(ref unit) = rev.trend_unit
            {
                let max_abs = rev
                        .monthly_series
                        .iter()
                        .filter_map(|m| m.net_quantity.as_deref().and_then(|q| q.parse::<f32>().ok()))
                        .map(f32::abs)
                        .fold(0.001_f32, f32::max);
                    let trend_title = if rev.measurement_kind == "USAGE" {
                        "Recorded usage by month"
                    } else {
                        "Recorded purchases by month"
                    };
                    let mut series_col = col()
                        .w_full()
                        .gap(6.0)
                        .child(text(trend_title).font(theme::FORM_LABEL).color(t.ink_muted));
                    for m in &rev.monthly_series {
                        let q_num = m.net_quantity.as_deref().and_then(|q| q.parse::<f32>().ok());
                        let is_partial = m.measured_count > 0 && m.cost_only_count > 0;
                        let val_lbl = match &m.net_quantity {
                            Some(q) => format!("{q} {unit}"),
                            None => "Unknown".to_string(),
                        };
                        let label_col = if is_partial {
                            col()
                                .w(52.0)
                                .child(text(m.label.clone()).font(theme::SMALL_LABEL).color(t.ink_secondary))
                                .child(text(format!("{}/{} meas.", m.measured_count, m.record_count)).font(rune::tok::TextStyle::new(8.5, 500.0)).color(t.ink_muted))
                        } else {
                            col()
                                .w(52.0)
                                .child(text(m.label.clone()).font(theme::SMALL_LABEL).color(t.ink_secondary))
                        };
                        let bar_track = if let Some(q) = q_num {
                            let frac = (q.abs() / max_abs).clamp(0.0, 1.0);
                            let left_side = if q < 0.0 {
                                let w = frac.max(0.04);
                                row()
                                    .grow(1.0)
                                    .h(18.0)
                                    .child(el().h(18.0).grow((1.0 - w).max(0.0)))
                                    .child(el().h(18.0).grow(w).radius(4.0).fill(t.danger))
                            } else {
                                row().grow(1.0).h(18.0)
                            };
                            let right_side = if q > 0.0 {
                                let w = frac.max(0.04);
                                row()
                                    .grow(1.0)
                                    .h(18.0)
                                    .child(el().h(18.0).grow(w).radius(4.0).fill(t.accent))
                                    .child(el().h(18.0).grow((1.0 - w).max(0.0)))
                            } else {
                                row().grow(1.0).h(18.0)
                            };
                            let center = if q == 0.0 {
                                row().w(8.0).h(18.0).center().child(el().size(7.0, 7.0).radius(4.0).fill(t.ink))
                            } else {
                                row().w(8.0).h(18.0).center().child(el().w(1.0).h(18.0).fill(t.line))
                            };
                            row().grow(1.0).h(18.0).items_center().child(left_side).child(center).child(right_side)
                        } else {
                            row()
                                .grow(1.0)
                                .h(18.0)
                                .center()
                                .radius(5.0)
                                .fill(t.surface)
                                .border(1.0, t.line)
                                .child(text("Not recorded").font(theme::ENTRY_META).color(t.ink_muted))
                        };
                        series_col = series_col.child(
                            row()
                                .w_full()
                                .items_center()
                                .gap(10.0)
                                .child(label_col)
                                .child(bar_track)
                                .child(text(val_lbl).font(theme::LEGEND_VALUE).color(t.ink).w(88.0)),
                        );
                    }
                    let footer = if rev.series_truncated {
                        "Zero stays on the center line. Returns extend left. Missing months are gaps, not zero. Showing the latest 36 months."
                    } else {
                        "Zero stays on the center line. Returns extend left. Missing months are gaps, not zero."
                    };
                    series_col = series_col.child(
                        text(footer)
                            .font(theme::ENTRY_META)
                            .color(t.ink_muted),
                    );
                    rev_card = rev_card.child(series_col);
            }

            if s.review.category.is_empty() && !rev.categories.is_empty() {
                rev_card = rev_card
                    .child(el().w_full().h(1.0).fill(t.line))
                    .child(text("By category").font(theme::FORM_LABEL).color(t.ink_muted));
                for cat in &rev.categories {
                    let qty_part = if cat.unit_totals.len() == 1 {
                        format!(" · {} {}", cat.unit_totals[0].net_quantity, cat.unit_totals[0].unit)
                    } else {
                        String::new()
                    };
                    let meta = format!("{} record(s) · {} measured{}", cat.record_count, cat.measured_count, qty_part);
                    let cat_val = cat.category.clone();
                    let cat_key = format!("rev-row-{}", cat.category.to_lowercase().replace(' ', "-"));
                    rev_card = rev_card.child(
                        row()
                            .key(cat_key)
                            .w_full()
                            .items_center()
                            .gap(10.0)
                            .focusable(true)
                            .on_press(move |s: &mut State| {
                                s.review.category = cat_val.clone();
                                s.fetch_spending_review();
                            })
                            .child(icons::category_badge(&cat.category, t))
                            .child(
                                col()
                                    .grow(1.0)
                                    .gap(2.0)
                                    .child(text(cat.category.clone()).font(theme::ENTRY_NAME).color(t.ink))
                                    .child(text(meta).font(theme::ENTRY_META).color(t.ink_muted)),
                            )
                            .child(text(if masked { "••••".to_string() } else { format_money(cat.net_recorded, &rev.currency) }).font(theme::ENTRY_AMOUNT).color(t.ink)),
                    );
                }
            }

            rev_card = rev_card
                .child(el().w_full().h(1.0).fill(t.line))
                .child(text("Records").font(theme::FORM_LABEL).color(t.ink_muted));
            if rev.entries.is_empty() {
                rev_card = rev_card.child(
                    text("No recorded expenses match these filters.")
                        .font(theme::ENTRY_META)
                        .color(t.ink_muted),
                );
            } else {
                for re in &rev.entries {
                    let mut parts = vec![crate::format::format_readable_date(&re.occurred_on, true)];
                    if let (Some(q), Some(u)) = (&re.quantity, &re.unit) {
                        parts.push(format!("{q} {u}"));
                    } else {
                        parts.push("Quantity not recorded".to_string());
                    }
                    if let (Some(ps), Some(pe)) = (&re.billing_period_start, &re.billing_period_end) {
                        parts.push(crate::format::format_billing_period(ps, pe));
                    }
                    if let Some(pm) = &re.payment_method {
                        parts.push(pm.clone());
                    }
                    parts.push(if re.budget_id.is_some() { "In budget" } else { "Not in budget" }.to_string());
                    if re.tx_type == "REFUND" {
                        parts.push("Refund".to_string());
                    }
                    let sign = if re.tx_type == "REFUND" { "+" } else { "-" };
                    let title = if re.merchant.trim().is_empty() {
                        re.category.clone()
                    } else {
                        re.merchant.clone()
                    };
                    let re_id = re.id;
                    rev_card = rev_card.child(
                        row()
                            .key(format!("rev-entry-{re_id}"))
                            .w_full()
                            .items_center()
                            .gap(10.0)
                            .focusable(true)
                            .label("Edit reviewed expense")
                            .on_press(move |s: &mut State| {
                                s.start_edit_expense(re_id);
                            })
                            .child(icons::category_badge(&re.category, t))
                            .child(
                                col()
                                    .grow(1.0)
                                    .gap(2.0)
                                    .child(text(title).font(theme::ENTRY_NAME).color(t.ink))
                                    .child(text(parts.join(" · ")).font(theme::ENTRY_META).color(t.ink_muted)),
                            )
                            .child(text(if masked { "••••".to_string() } else { format!("{sign}{}", format_money(re.amount, &re.currency)) }).font(theme::ENTRY_AMOUNT).color(t.ink)),
                    );
                }
            }
        } else if s.review.loading {
            rev_card = rev_card.child(text("Loading review...").font(theme::ENTRY_META).color(t.ink_muted));
        } else {
            rev_card = rev_card.child(
                text("Sign in to a live workspace to load recorded-expense review.")
                    .font(theme::ENTRY_META)
                    .color(t.ink_muted),
            );
        }
        return page.child(rev_card);
    }

    let section = if s.spending_by_category { "By category (budget-included only)" } else { "Entries" };
    page.child(text(section).font(theme::FORM_LABEL).color(t.ink_muted)).child(list)
}

