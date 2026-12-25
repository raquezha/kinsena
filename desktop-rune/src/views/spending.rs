use crate::{
    EXPENSE_CATEGORIES, State, format_money, icons, theme, KinsenaTheme,
};
use crate::views::{error_banner, pill_action, summary_amount};
use rune::tok::motion;
use rune::{El, Tx, col, el, row, text, text_input};
use std::collections::BTreeMap;

pub(crate) fn view_spending(s: &State, t: &KinsenaTheme) -> El {
    let spent = s.spent_cents();
    let left = s.spending_left_cents();
    let daily = s.daily_allowance_cents();
    let ratio = if s.budget_cents > 0 {
        (spent as f32 / s.budget_cents as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cat_label = EXPENSE_CATEGORIES[s.exp_category_idx % EXPENSE_CATEGORIES.len()];

    let masked = s.hide_money;
    let money_str = |v: i64| {
        if masked {
            "••••".to_string()
        } else {
            format_money(v, &s.currency)
        }
    };

    let hero = col()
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
                .child(pill_action("edit-budget-btn", "Edit budget", false, t, |s| {
                    s.show_budget_form = !s.show_budget_form;
                    s.error = None;
                })),
        )
        .child(summary_amount(left.abs(), &s.currency, masked, t))
        .child(text(format!("{} spent of {}", money_str(spent), money_str(s.budget_cents))).font(theme::ENTRY_META).color(t.ink_muted))
        .child(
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
        );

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
                .child(pill_action("toggle-spending-mode", if s.spending_by_category { "Entries" } else { "Categories" }, false, t, |s| {
                    s.spending_by_category = !s.spending_by_category;
                })),
        )
        .child(hero);

    if s.show_budget_form {
        page = page.child(
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .child(
                    text_input(&s.budget_amount_input, theme::INPUT_TEXT)
                        .key("budget-amount-input")
                        .label("Budget amount")
                        .placeholder("New budget amount (e.g. 15000.00)", t.ink_muted)
                        .color(t.ink)
                        .grow(1.0)
                        .h(40.0)
                        .px(14.0)
                        .py(10.0)
                        .radius(12.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.budget_amount_input)
                        .on_submit(|s: &mut State, _: &mut Tx| s.save_budget()),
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
        .child(pill_action("cycle-category", cat_label, false, t, |s| {
            s.exp_category_idx = (s.exp_category_idx + 1) % EXPENSE_CATEGORIES.len();
        }))
        .child(
            text_input(&s.exp_amount_input, theme::INPUT_TEXT)
                .key("exp-amount")
                .label("Amount")
                .placeholder("180.00", t.ink_muted)
                .color(t.ink)
                .w(108.0)
                .h(40.0)
                .px(14.0)
                .py(10.0)
                .radius(14.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .focus_border(t.accent)
                .on_edit(|s: &mut State| &mut s.exp_amount_input)
                .on_submit(|s: &mut State, _: &mut Tx| s.add_expense()),
        )
        .child(pill_action("add-expense-btn", "Add expense", true, t, |s| s.add_expense()));

    page = page.child(add_bar);

    if let Some(err) = &s.error {
        page = page.child(error_banner(err.clone(), t));
    }

    let mut list = col().w_full().radius(22.0).fill(t.surface).border(1.0, t.line);
    if s.spending_by_category {
        let mut totals: BTreeMap<String, i64> = BTreeMap::new();
        for e in &s.expenses {
            *totals.entry(e.category.clone()).or_insert(0) += e.amount_cents;
        }
        let mut sorted: Vec<(String, i64)> = totals.into_iter().collect();
        sorted.sort_by(|a, b| b.1.cmp(&a.1));
        if sorted.is_empty() {
            list = list.child(
                row()
                    .w_full()
                    .px(20.0)
                    .py(22.0)
                    .center()
                    .child(text("No expenses recorded yet").font(theme::ENTRY_META).color(t.ink_muted)),
            );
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
                    .child(icons::category_badge(&exp.category, t))
                    .child(
                        col()
                            .grow(1.0)
                            .gap(2.0)
                            .child(text(exp.name.clone()).font(theme::ENTRY_NAME).color(t.ink))
                            .child(text(exp.meta.clone()).font(theme::ENTRY_META).color(t.ink_muted)),
                    )
                    .child(text(if masked { "••••".to_string() } else { format!("{sign}{}", format_money(exp.amount_cents.abs(), &s.currency)) }).font(theme::ENTRY_AMOUNT).color(t.ink))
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

    let section = if s.spending_by_category { "By category" } else { "Entries" };
    page.child(text(section).font(theme::FORM_LABEL).color(t.ink_muted)).child(list)
}

