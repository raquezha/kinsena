use crate::{
    BillRow, FinishStep, State, api, format_money, icons, theme, KinsenaTheme,
};
use crate::views::{empty_state, error_banner, pill_action, summary_amount};
use rune::tok::motion;
use rune::{El, Tx, col, el, row, text, text_input};

pub(crate) fn view_payday(s: &State, t: &KinsenaTheme) -> El {
    let planned = s.planned_cents();
    let routed = s.routed_cents();
    let unpaid = s.unpaid_cents();
    let free = s.unallocated_cents();
    let masked = s.hide_money;
    let checked_count = s.bills.iter().filter(|b| b.paid && !b.skipped).count();
    let open_count = s.bills.iter().filter(|b| !b.paid && !b.skipped).count();
    let total_count = checked_count + open_count;
    let unknown_count = s.bills.iter().filter(|b| !b.skipped && b.amount_unknown).count();
    let complete = total_count > 0 && open_count == 0;
    let all_skipped = total_count == 0 && !s.bills.is_empty();
    let money_str = |v: i64| {
        if masked { "••••".to_string() } else { format_money(v, &s.currency) }
    };

    let sheet_open = s.selected_bill_id.is_some() || s.finish_open;
    let mut seg_bar = row().w_full().h(8.0).radius(4.0).fill(t.subtle);
    if checked_count > 0 {
        seg_bar = seg_bar.child(el().key("payday-seg-checked").h(8.0).grow(checked_count as f32).radius(4.0).fill(t.accent).motion(motion::SNAPPY));
    }
    if open_count > 0 {
        seg_bar = seg_bar.child(el().key("payday-seg-open").h(8.0).grow(open_count as f32).radius(4.0).fill(t.subtle).motion(motion::SNAPPY));
    }

    let label = if complete { "CHECKLIST COMPLETE" }
        else if all_skipped { "ALL ITEMS SKIPPED" }
        else if unknown_count > 0 { "KNOWN PLANNED ALLOCATIONS" }
        else if !s.has_money_in || free < 0 { "PLANNED ALLOCATIONS" }
        else { "LEFT AFTER ALLOCATIONS" };
    let comparison = if !s.has_money_in {
        if complete { format!("{} planned · No money in recorded yet.", money_str(planned)) }
        else { "No money in recorded yet.".to_string() }
    } else if free < 0 {
        let difference = format!("{} above the {} recorded for this payday.", money_str(-free), money_str(s.received_cents));
        if complete { format!("{} planned · {difference}", money_str(planned)) } else { difference }
    } else if complete || all_skipped || unknown_count > 0 {
        format!("{} in · {} planned · {} left after known bills", money_str(s.received_cents), money_str(planned), money_str(free))
    } else {
        format!("{} in · {} planned", money_str(s.received_cents), money_str(planned))
    };
    let payday_cur = s.payday_currency.as_deref().unwrap_or(&s.currency);
    let headline = if complete {
        text(format!("{checked_count} of {total_count} checked off")).font(theme::PAGE_TITLE).color(t.ink)
    } else if all_skipped {
        text("No open items").font(theme::PAGE_TITLE).color(t.ink)
    } else {
        summary_amount(if !s.has_money_in || free < 0 || unknown_count > 0 { planned } else { free }, payday_cur, masked, t)
    };
    let mut hero = col()
        .w_full()
        .px(24.0)
        .py(20.0)
        .gap(10.0)
        .radius(22.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(6.0)
                        .child(text(label).font(theme::SUMMARY_LABEL).color(t.ink_muted))
                        .child(
                            row()
                                .key("toggle-hide-money")
                                .size(22.0, 22.0)
                                .center()
                                .radius(11.0)
                                .focusable(true)
                                .label(if masked { "Show amounts" } else { "Hide amounts" })
                                .on_press(|s: &mut State| s.hide_money = !s.hide_money)
                                .child(icons::render(if masked { &icons::EYE } else { &icons::EYE_OFF }, 14.0, t.ink_muted)),
                        ),
                )
                .child(headline)
                .child(text(comparison).font(theme::ENTRY_META).color(t.ink_muted)),
        );
    if s.mode == crate::Mode::Live && s.payday_id.is_some() && s.payday_currency.is_none() {
        let pick_label = match s.confirm_payday_currency_idx {
            Some(idx) => {
                let code = crate::BUDGET_CURRENCIES[idx % crate::BUDGET_CURRENCIES.len()];
                format!("Confirm {code}")
            }
            None => "Select currency first".to_string(),
        };
        let cycle_label = match s.confirm_payday_currency_idx {
            Some(idx) => format!(
                "Change ({}/{})",
                (idx % crate::BUDGET_CURRENCIES.len()) + 1,
                crate::BUDGET_CURRENCIES.len()
            ),
            None => "Choose currency".to_string(),
        };
        let mut actions = row().gap(8.0).items_center().child(
            row()
                .key("cycle-payday-currency")
                .px(14.0)
                .h(34.0)
                .center()
                .radius(999.0)
                .fill(t.subtle)
                .border(1.0, t.line)
                .focusable(true)
                .on_press(|s: &mut State| {
                    let next = match s.confirm_payday_currency_idx {
                        Some(idx) => (idx + 1) % crate::BUDGET_CURRENCIES.len(),
                        None => 0,
                    };
                    s.confirm_payday_currency_idx = Some(next);
                })
                .child(text(cycle_label).font(theme::CHIP_LABEL).color(t.ink_secondary)),
        );
        if s.confirm_payday_currency_idx.is_some() {
            actions = actions
                .child(
                    row()
                        .key("confirm-payday-currency-btn")
                        .px(14.0)
                        .h(34.0)
                        .center()
                        .radius(999.0)
                        .fill(t.accent)
                        .focusable(true)
                        .on_press(|s: &mut State| s.confirm_payday_currency())
                        .child(text(pick_label).font(theme::CHIP_LABEL).color(t.accent_ink)),
                )
                .child(
                    row()
                        .key("cancel-payday-currency-btn")
                        .px(12.0)
                        .h(34.0)
                        .center()
                        .radius(999.0)
                        .focusable(true)
                        .on_press(|s: &mut State| {
                            s.confirm_payday_currency_idx = None;
                            s.error = None;
                        })
                        .child(text("Cancel").font(theme::CHIP_LABEL).color(t.ink_muted)),
                );
        }
        hero = hero.child(
            col()
                .w_full()
                .px(14.0)
                .py(12.0)
                .gap(8.0)
                .radius(14.0)
                .fill(t.subtle)
                .border(1.0, t.line)
                .child(text("Confirm currency for this legacy payday").font(theme::ENTRY_NAME).color(t.ink))
                .child(
                    text("Currency was not saved when this payday was created. This confirmation is permanent.")
                        .font(theme::ENTRY_META)
                        .color(t.ink_muted),
                )
                .child(actions),
        );
    }
    if !s.has_salary && let Some(expected) = s.expected_cents {
        hero = hero.child(text(format!("Expected salary {}", money_str(expected))).font(theme::ENTRY_META).color(t.ink_muted));
    }
    if unknown_count > 0 {
        hero = hero.child(text(format!("Known amounts only · {unknown_count} awaiting an amount")).font(theme::ENTRY_META).color(t.ink_muted));
    }
    if total_count > 0 && !complete {
        hero = hero.child(
            row().w_full().items_center().gap(8.0)
                .child(text(format!("{checked_count} of {total_count} checked off")).font(theme::FORM_LABEL).color(t.ink))
                .child(el().grow(1.0))
                .child(text(format!("{open_count} open · {}", money_str(unpaid))).font(theme::ENTRY_META).color(t.ink_muted)),
        ).child(seg_bar);
    }
    if s.spending_enabled {
        let can_set_budget = s.budget_id.is_none() && free > 0 && s.has_money_in && unknown_count == 0 && !masked;
        let spending_label = if can_set_budget { "Set budget" } else { "Spending" };
        hero = hero.child(
            row()
                .key("hero-set-budget")
                .w_full()
                .h(40.0)
                .gap(6.0)
                .center()
                .radius(999.0)
                .fill(if can_set_budget { t.chip_bg } else { t.subtle })
                .focusable(true)
                .on_press(|s: &mut State| s.tab = crate::Tab::Spending)
                .child(text(spending_label).font(theme::BUTTON_LABEL).color(if can_set_budget { t.chip_ink } else { t.ink }))
                .child(icons::render(&icons::ARROW_RIGHT, 14.0, if can_set_budget { t.chip_ink } else { t.ink_secondary })),
        );
    }
    let mut payday_tabs = row().items_center().gap(4.0);
    if s.open_paydays.is_empty() {
        payday_tabs = payday_tabs.child(text(s.payday_title.clone()).font(theme::ENTRY_NAME).color(t.ink));
    } else {
        for payday in &s.open_paydays {
            let id = payday.id;
            let selected = s.payday_id == Some(id);
            payday_tabs = payday_tabs.child(
                row().key(format!("payday-slot-{id}")).px(12.0).h(30.0).items_center().radius(15.0)
                    .fill(if selected { t.surface } else { t.subtle })
                    .border(1.0, t.line)
                    .focusable(true)
                    .on_press(move |s: &mut State| s.select_payday(id))
                    .child(text({
                        let raw = payday.title.replace(" Payday", "");
                        if raw.len() == 10 && raw.as_bytes().get(4) == Some(&b'-') && raw.as_bytes().get(7) == Some(&b'-') {
                            let month = match &raw[5..7] {
                                "01" => "Jan", "02" => "Feb", "03" => "Mar", "04" => "Apr",
                                "05" => "May", "06" => "Jun", "07" => "Jul", "08" => "Aug",
                                "09" => "Sep", "10" => "Oct", "11" => "Nov", "12" => "Dec",
                                _ => &raw[5..7],
                            };
                            let day = raw[8..10].trim_start_matches('0');
                            format!("{month} {day}")
                        } else {
                            raw
                        }
                    }).font(theme::CHIP_LABEL).color(if selected { t.ink } else { t.ink_muted })),
            );
        }
    }
    let mut page = col()
        .grow(1.0)
        .h_full()
        .px(if sheet_open { 18.0 } else { 28.0 })
        .py(16.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(payday_tabs)
                .child(el().grow(1.0))
                .child(pill_action("open-money-in", "+ Money in", false, t, |s| s.open_income_form()))
                .child(
                    row()
                        .key("open-add-item")
                        .h(34.0)
                        .px(14.0)
                        .items_center()
                        .radius(17.0)
                        .fill(t.brand_mint)
                        .focusable(true)
                        .on_press(|s: &mut State| {
                            if !s.payday_can_write() { return; }
                            s.show_add_item = !s.show_add_item;
                            s.show_money_in = false;
                            s.error = None;
                        })
                        .child(text("+ Item").font(theme::CHIP_LABEL).color(t.brand_accent_ink)),
                )
                .child(
                    row()
                        .key("open-finish-payday")
                        .px(12.0)
                        .h(34.0)
                        .gap(5.0)
                        .center()
                        .radius(17.0)
                        .fill(if s.finish_open { t.subtle } else { t.surface })
                        .border(1.0, if s.finish_open { t.line_strong } else { t.line })
                        .focusable(true)
                        .label("Finish payday")
                        .on_press(|s: &mut State| s.open_finish_payday())
                        .child(icons::render(&icons::CHECK, 14.0, t.ink_secondary))
                        .child(text("Finish").font(theme::CHIP_LABEL).color(t.ink_secondary)),
                )
                .child(
                    row()
                        .key("payday-refresh")
                        .size(34.0, 34.0)
                        .center()
                        .radius(17.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focusable(true)
                        .label("Refresh payday")
                        .on_press(|s: &mut State| s.refresh_workspace())
                        .child(icons::render(&icons::REFRESH, 15.0, t.ink_secondary)),
                ),
        );
    if !s.payday_date.is_empty() && s.payday_date != s.payday_scheduled_date {
        page = page.child(text(format!("Pay date {}", s.payday_date)).font(theme::ENTRY_META).color(t.ink_muted));
    }
    page = page.child(hero);

    if s.workspace_pending {
        page = page.child(text("Updating payday…").font(theme::ENTRY_META).color(t.ink_muted));
    }
    if let Some(notice) = &s.payday_notice {
        page = page.child(text(notice.clone()).font(theme::ENTRY_META).color(t.ink));
    }

    if s.show_money_in {
        let mut form = col().w_full().gap(8.0)
            .child(row().gap(6.0)
                .child(pill_action("income-source-salary", "Salary", !s.income_other, t, |s| s.set_income_source(false)))
                .child(pill_action("income-source-other", "Other", s.income_other, t, |s| s.set_income_source(true))));
        form = form.child(
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .child(
                    el().grow(1.0).child(crate::amount_editor::amount_button(
                        "income-amount",
                        &s.income_amount_input.text,
                        &s.currency,
                        "Income amount",
                        t,
                        |s: &mut State| {
                            let initial = s.income_amount_input.text.clone();
                            let sub = if s.income_other { "Other income" } else { "Salary" };
                            s.amount_editor.open_for(
                                crate::amount_editor::AmountEditorTarget::IncomeAmount,
                                "Money in",
                                sub,
                                &initial,
                                false,
                                false,
                            );
                        },
                    )),
                )
                .child(pill_action("save-income-btn", "Add income", true, t, |s| s.add_income())),
        );
        if s.income_other {
            form = form.child(
                text_input(&s.income_note_input, theme::INPUT_TEXT)
                    .key("income-note")
                    .label("Note (required)")
                    .placeholder("Note (required)", t.ink_muted)
                    .color(t.ink)
                    .w_full()
                    .h(40.0).px(14.0).py(10.0).radius(12.0)
                    .fill(t.surface).border(1.0, t.line).focus_border(t.accent)
                    .on_edit(|s: &mut State| &mut s.income_note_input)
                    .on_submit(|s: &mut State, _: &mut Tx| s.add_income()),
            );
        }
        page = page.child(form);
    }

    if s.show_add_item {
        page = page.child(
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .child(
                    text_input(&s.item_name_input, theme::INPUT_TEXT)
                        .key("new-item-name")
                        .label("Item name")
                        .placeholder("Bill or savings name", t.ink_muted)
                        .color(t.ink)
                        .grow(1.0)
                        .h(40.0)
                        .px(14.0)
                        .py(10.0)
                        .radius(12.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.item_name_input),
                )
                .child(
                    el().w(140.0).child(crate::amount_editor::amount_button(
                        "new-item-amount",
                        &s.item_amount_input.text,
                        &s.currency,
                        "Amount (optional)",
                        t,
                        |s: &mut State| {
                            let initial = s.item_amount_input.text.clone();
                            let sub = if s.item_name_input.text.trim().is_empty() {
                                "New payday item".to_string()
                            } else {
                                s.item_name_input.text.trim().to_string()
                            };
                            s.amount_editor.open_for(
                                crate::amount_editor::AmountEditorTarget::NewItemAmount,
                                "Full amount",
                                sub,
                                &initial,
                                true,
                                true,
                            );
                        },
                    )),
                )
                .child(pill_action("save-item-btn", "Add item", true, t, |s| s.add_item())),
        );
    }

    if let Some(err) = &s.error {
        page = page.child(error_banner(err.clone(), t));
    }

    // Product invariant (AGENTS.md): skipped last, open before done, then sort order/id.
    let q = s.payday_search.text.trim().to_lowercase();
    let ordered = s.ordered_bills(&q);
    let today = api::today_iso();

    let mut list = col().w_full().radius(22.0).fill(t.surface).border(1.0, t.line);
    if ordered.is_empty() {
        if !q.is_empty() {
            list = list.child(empty_state(
                &icons::SEARCH,
                "No matching items",
                "Try another name or clear your search.",
                t,
            ));
        } else {
            list = list.child(empty_state(
                &icons::CHECK_SQUARE,
                "Nothing to allocate yet",
                "Add a bill or sync your defaults.",
                t,
            ));
        }
    }
    let open_rows: Vec<_> = ordered.iter().copied().filter(|b| !b.paid && !b.skipped).collect();
    let done_rows: Vec<_> = ordered.iter().copied().filter(|b| b.paid && !b.skipped).collect();
    let skipped_rows: Vec<_> = ordered.iter().copied().filter(|b| b.skipped).collect();

    let render_group_card = |rows: &[&BillRow]| -> El {
        let mut card = col().w_full().radius(22.0).fill(t.surface).border(1.0, t.line);
        for (idx, bill) in rows.iter().enumerate() {
            if idx > 0 {
                card = card.child(el().w_full().h(1.0).fill(t.line));
            }
            let id = bill.id;
            let check = if bill.skipped {
                el().size(32.0, 32.0)
            } else {
                row()
                    .key(format!("bill-{id}"))
                    .size(32.0, 32.0)
                    .center()
                    .focusable(true)
                    .label(if bill.paid { "Undo check" } else { "Check off item" })
                    .on_press(move |s: &mut State| s.toggle_bill(id))
                    .child(
                        row()
                            .size(22.0, 22.0)
                            .center()
                            .radius(11.0)
                            .fill(if bill.paid { t.accent } else { theme::transparent() })
                            .border(1.5, if bill.paid { t.accent } else { t.line_strong })
                            .child(if bill.paid {
                                icons::render(&icons::CHECK, 13.0, t.accent_ink)
                            } else {
                                el()
                            }),
                    )
            };
            let due_warning = !bill.paid && !bill.skipped && bill.due_date.as_deref().is_some_and(|d| api::is_due_or_overdue(d, &today));
            let row_ink = if bill.paid || bill.skipped { t.ink_muted } else { t.ink };
            let subtitle = if due_warning {
                format!("Due {}", crate::format::format_readable_date(bill.due_date.as_deref().unwrap_or(""), true))
            } else {
                bill.subtitle.clone()
            };
            let selected = s.selected_bill_id == Some(id);
            card = card.child(
                row()
                    .key(format!("bill-row-{id}"))
                    .w_full()
                    .px(16.0)
                    .py(11.0)
                    .items_center()
                    .gap(12.0)
                    .fill(if selected { t.subtle } else { theme::transparent() })
                    .child(if bill.paid || bill.skipped { el().w(14.0) } else { icons::render(&icons::GRIP_VERTICAL, 14.0, t.ink_muted) })
                    .child(
                        row()
                            .key(format!("bill-edit-{id}"))
                            .grow(1.0)
                            .items_center()
                            .gap(12.0)
                            .focusable(true)
                            .on_press(move |s: &mut State| s.open_bill_sheet(id))
                            .child(icons::item_badge(&bill.name, &bill.subtitle, bill.icon.as_deref(), t))
                            .child(
                                col()
                                    .grow(1.0)
                                    .gap(2.0)
                                    .child(text(bill.name.clone()).font(theme::ENTRY_NAME).color(row_ink))
                                    .child(text(subtitle).font(theme::ENTRY_META).color(if due_warning { t.warning } else { t.ink_muted })),
                            )
                            .child(text(if bill.amount_unknown && !bill.skipped { "Awaiting amount".into() } else { money_str(bill.amount_cents) }).font(theme::ENTRY_AMOUNT).color(row_ink)),
                    )
                    .child(check),
            );
        }
        card
    };

    let list_header = row()
        .w_full()
        .pt(8.0)
        .items_center()
        .gap(10.0)
        .child(
            row()
                .items_center()
                .gap(6.0)
                .child(text("Open").font(theme::ENTRY_NAME).color(t.ink))
                .child(text(format!("{open_count}")).font(theme::FORM_LABEL).color(t.ink_muted)),
        )
        .child(el().grow(1.0))
        .child(
            row()
                .w(if sheet_open { 136.0 } else { 188.0 })
                .h(32.0)
                .px(10.0)
                .gap(6.0)
                .items_center()
                .radius(16.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(icons::render(&icons::SEARCH, 13.0, t.ink_muted))
                .child(
                    text_input(&s.payday_search, theme::SMALL_LABEL)
                        .key("payday-search")
                        .label("Search items")
                        .placeholder("Search", t.ink_muted)
                        .color(t.ink)
                        .grow(1.0)
                        .h(28.0)
                        .py(6.0)
                        .on_edit(|s: &mut State| &mut s.payday_search),
                ),
        );

    let col_header = row()
        .w_full()
        .px(44.0)
        .pt(2.0)
        .pb(2.0)
        .items_center()
        .child(text("ITEM").font(theme::SUMMARY_LABEL).color(t.ink_muted))
        .child(el().grow(1.0))
        .child(text("AMOUNT").font(theme::SUMMARY_LABEL).color(t.ink_muted))
        .child(el().w(16.0));

    let mut content = page.child(list_header);
    if ordered.is_empty() {
        content = content.child(list);
    } else {
        if !open_rows.is_empty() {
            content = content.child(col_header).child(render_group_card(&open_rows));
        }
        if !done_rows.is_empty() {
            content = content
                .child(
                    row()
                        .w_full()
                        .pt(8.0)
                        .items_center()
                        .gap(6.0)
                        .child(text("Checked off").font(theme::ENTRY_NAME).color(t.ink))
                        .child(text(format!("{}", done_rows.len())).font(theme::FORM_LABEL).color(t.ink_muted)),
                )
                .child(render_group_card(&done_rows));
        }
        if !skipped_rows.is_empty() {
            content = content
                .child(
                    row()
                        .w_full()
                        .pt(8.0)
                        .items_center()
                        .gap(6.0)
                        .child(text("Skipped").font(theme::ENTRY_NAME).color(t.ink))
                        .child(text(format!("{}", skipped_rows.len())).font(theme::FORM_LABEL).color(t.ink_muted)),
                )
                .child(render_group_card(&skipped_rows));
        }
    }
    if s.payday_id.is_some() && (complete || all_skipped) {
        if s.confirm_finish_payday {
            content = content.child(row().w_full().items_center().gap(8.0)
                .child(text("Finish this payday?").font(theme::FORM_LABEL).color(t.ink))
                .child(el().grow(1.0))
                .child(pill_action("cancel-finish-payday", "Cancel", false, t, |s| s.confirm_finish_payday = false))
                .child(pill_action("confirm-finish-payday", "Finish", true, t, |s| s.finish_payday(false))));
        } else {
            content = content.child(pill_action("finish-payday", "Finish payday", true, t, |s| {
                if s.payday_can_write() { s.confirm_finish_payday = true; }
            }));
        }
    }

    if s.finish_open {
        let open_items: Vec<&BillRow> = s.bills.iter().filter(|b| !b.paid && !b.skipped).collect();
        let done_count = s.bills.iter().filter(|b| b.paid).count();
        let skipped_count = s.bills.iter().filter(|b| b.skipped).count();
        let open_n = open_items.len();

        let title = if open_n > 0 {
            match s.finish_step {
                FinishStep::Confirm => format!("{open_n} left to allocate"),
                FinishStep::Resolve => "Remaining items".to_string(),
            }
        } else {
            "Finish this payday?".to_string()
        };

        let header = row()
            .w_full()
            .items_center()
            .gap(10.0)
            .child(
                col()
                    .grow(1.0)
                    .gap(2.0)
                    .child(text(title).font(theme::ENTRY_NAME).color(t.ink))
                    .child(text(s.payday_title.clone()).font(theme::ENTRY_META).color(t.ink_muted)),
            )
            .child(
                row()
                    .key("close-finish-sheet")
                    .size(28.0, 28.0)
                    .center()
                    .radius(14.0)
                    .fill(t.subtle)
                    .focusable(true)
                    .label("Close")
                    .on_press(|s: &mut State| {
                        s.finish_open = false;
                        s.finish_step = FinishStep::Confirm;
                    })
                    .child(icons::render(&icons::X, 14.0, t.ink_muted)),
            );

        let summary_cards = col()
            .w_full()
            .gap(8.0)
            .child(
                row()
                    .w_full()
                    .px(12.0)
                    .py(10.0)
                    .items_center()
                    .radius(12.0)
                    .fill(t.subtle)
                    .border(1.0, t.line)
                    .child(text("MONEY IN").font(theme::SUMMARY_LABEL).color(t.ink_muted))
                    .child(el().grow(1.0))
                    .child(text(money_str(s.received_cents)).font(theme::ENTRY_AMOUNT).color(t.ink)),
            )
            .child(
                row()
                    .w_full()
                    .px(12.0)
                    .py(10.0)
                    .items_center()
                    .radius(12.0)
                    .fill(t.subtle)
                    .border(1.0, t.line)
                    .child(text("ALLOCATED").font(theme::SUMMARY_LABEL).color(t.ink_muted))
                    .child(el().grow(1.0))
                    .child(text(money_str(routed)).font(theme::ENTRY_AMOUNT).color(t.ink)),
            );

        let mut sheet = col()
            .w(260.0)
            .h_full()
            .px(20.0)
            .py(20.0)
            .gap(14.0)
            .radius(22.0)
            .fill(t.surface)
            .border(1.0, t.line)
            .child(header)
            .child(el().w_full().h(1.0).fill(t.line));

        if open_n > 0 && s.finish_step == FinishStep::Confirm {
            let noun = if open_n == 1 { "item is" } else { "items are" };
            sheet = sheet
                .child(summary_cards)
                .child(
                    text(format!(
                        "{open_n} {noun} still open ({done_count} routed,\n{skipped_count} skipped). Finish anyway?"
                    ))
                    .font(theme::ENTRY_META)
                    .color(t.ink_muted),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            row()
                                .key("finish-cancel-btn")
                                .grow(1.0)
                                .h(40.0)
                                .center()
                                .radius(999.0)
                                .fill(t.subtle)
                                .border(1.0, t.line)
                                .focusable(true)
                                .on_press(|s: &mut State| {
                                    s.finish_open = false;
                                    s.finish_step = FinishStep::Confirm;
                                })
                                .child(text("Cancel").font(theme::BUTTON_LABEL).color(t.ink_secondary)),
                        )
                        .child(
                            row()
                                .key("finish-continue-btn")
                                .grow(1.0)
                                .h(40.0)
                                .gap(6.0)
                                .center()
                                .radius(999.0)
                                .fill(t.accent)
                                .focusable(true)
                                .motion(motion::SNAPPY)
                                .on_press(|s: &mut State| s.finish_step = FinishStep::Resolve)
                                .child(text("Continue").font(theme::BUTTON_LABEL).color(t.accent_ink))
                                .child(icons::render(&icons::ARROW_RIGHT, 14.0, t.accent_ink)),
                        ),
                );
        } else if open_n > 0 && s.finish_step == FinishStep::Resolve {
            let mut items_box = col()
                .w_full()
                .px(12.0)
                .radius(14.0)
                .fill(t.subtle)
                .border(1.0, t.line);
            for (idx, item) in open_items.iter().enumerate() {
                if idx > 0 {
                    items_box = items_box.child(el().w_full().h(1.0).fill(t.line));
                }
                items_box = items_box.child(
                    row()
                        .w_full()
                        .py(9.0)
                        .gap(8.0)
                        .items_center()
                        .child(text(item.name.clone()).font(theme::ENTRY_NAME).color(t.ink))
                        .child(el().grow(1.0))
                        .child(text(money_str(item.amount_cents)).font(theme::ENTRY_META).color(t.ink_secondary)),
                );
            }
            sheet = sheet
                .child(
                    text("Skip these open items before\nclosing, or leave them as is.")
                        .font(theme::ENTRY_META)
                        .color(t.ink_muted),
                )
                .child(items_box)
                .child(
                    col()
                        .w_full()
                        .gap(8.0)
                        .child(
                            row()
                                .key("finish-skip-btn")
                                .w_full()
                                .h(42.0)
                                .gap(6.0)
                                .center()
                                .radius(999.0)
                                .fill(t.accent)
                                .focusable(true)
                                .motion(motion::SNAPPY)
                                .on_press(|s: &mut State| s.finish_payday(true))
                                .child(text("Skip remaining & finish").font(theme::BUTTON_LABEL).color(t.accent_ink))
                                .child(icons::render(&icons::CHECK, 14.0, t.accent_ink)),
                        )
                        .child(
                            row()
                                .key("finish-without-skip-btn")
                                .w_full()
                                .h(40.0)
                                .center()
                                .radius(999.0)
                                .fill(t.subtle)
                                .border(1.0, t.line)
                                .focusable(true)
                                .on_press(|s: &mut State| s.finish_payday(false))
                                .child(text("Finish without skipping").font(theme::BUTTON_LABEL).color(t.ink)),
                        ),
                );
        } else {
            sheet = sheet
                .child(summary_cards)
                .child(
                    text(format!(
                        "{done_count} routed, {skipped_count} skipped. Closing moves this payday to History."
                    ))
                    .font(theme::ENTRY_META)
                    .color(t.ink_muted),
                )
                .child(
                    row()
                        .key("finish-confirm-btn")
                        .w_full()
                        .h(42.0)
                        .gap(6.0)
                        .center()
                        .radius(999.0)
                        .fill(t.accent)
                        .focusable(true)
                        .motion(motion::SNAPPY)
                        .on_press(|s: &mut State| s.finish_payday(false))
                        .child(text("Confirm and finish").font(theme::BUTTON_LABEL).color(t.accent_ink))
                        .child(icons::render(&icons::CHECK, 14.0, t.accent_ink)),
                );
        }

        return row()
            .grow(1.0)
            .h_full()
            .gap(8.0)
            .child(content)
            .child(col().w(272.0).h_full().py(12.0).pr(12.0).child(sheet));
    }

    if let Some(sel_id) = s.selected_bill_id
        && let Some(sel) = s.bills.iter().find(|b| b.id == sel_id)
    {
        let sheet = col()
                .w(260.0)
                .h_full()
                .px(20.0)
                .py(20.0)
                .gap(14.0)
                .radius(22.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(10.0)
                        .child(icons::item_badge(&sel.name, &sel.subtitle, sel.icon.as_deref(), t))
                        .child(
                            col()
                                .grow(1.0)
                                .gap(1.0)
                                .child(text(sel.name.clone()).font(theme::ENTRY_NAME).color(t.ink))
                                .child(text(sel.subtitle.clone()).font(theme::ENTRY_META).color(t.ink_muted)),
                        )
                        .child(
                            row()
                                .key("close-bill-sheet")
                                .size(28.0, 28.0)
                                .center()
                                .radius(14.0)
                                .fill(t.subtle)
                                .focusable(true)
                                .label("Close")
                                .on_press(|s: &mut State| s.selected_bill_id = None)
                                .child(icons::render(&icons::X, 14.0, t.ink_muted)),
                        ),
                )
                .child(el().w_full().h(1.0).fill(t.line))
                .child(text("Full planned amount").font(theme::FORM_LABEL).color(t.ink_muted))
                .child(crate::amount_editor::amount_button(
                    "edit-bill-amount",
                    &s.edit_bill_amount.text,
                    &s.currency,
                    "0.00",
                    t,
                    |s: &mut State| {
                        let initial = s.edit_bill_amount.text.clone();
                        s.amount_editor.open_for(
                            crate::amount_editor::AmountEditorTarget::EditBillAmount,
                            "Full planned amount",
                            "Payday item",
                            &initial,
                            true,
                            true,
                        );
                    },
                ))
                .child(
                    row()
                        .key("save-bill-amount")
                        .w_full()
                        .h(42.0)
                        .center()
                        .radius(999.0)
                        .fill(t.accent)
                        .focusable(true)
                        .motion(motion::SNAPPY)
                        .on_press(move |s: &mut State| s.save_bill_amount(sel_id))
                        .child(text("Save amount").font(theme::BUTTON_LABEL).color(t.accent_ink)),
                );
        let sheet = if sel.paid && sel.linked_transaction_id.is_some() && s.undo_linked_bill_id == Some(sel_id) {
            let linked_amt = sel.actual_paid_amount.unwrap_or(sel.amount_cents);
            let mut undo_panel = sheet
                .child(el().w_full().h(1.0).fill(t.line))
                .child(text(format!("Uncheck {}?", sel.name)).font(theme::ENTRY_NAME).color(t.ink))
                .child(text(format!("Linked expense: {}", format_money(linked_amt, &s.currency))).font(theme::ENTRY_META).color(t.ink_muted))
                .child(text("Keep detaches the expense so rechecking does not duplicate it.").font(theme::SMALL_LABEL).color(t.ink_muted))
                .child(
                    row()
                        .key("sheet-undo-keep-expense")
                        .w_full()
                        .h(40.0)
                        .center()
                        .radius(999.0)
                        .fill(t.accent)
                        .focusable(true)
                        .on_press(move |s: &mut State| s.confirm_undo_linked_bill(sel_id, false))
                        .child(text("Uncheck only (keep expense)").font(theme::BUTTON_LABEL).color(t.accent_ink)),
                )
                .child(
                    row()
                        .key("sheet-undo-remove-expense")
                        .w_full()
                        .h(40.0)
                        .center()
                        .radius(999.0)
                        .fill(t.subtle)
                        .border(1.0, t.danger)
                        .focusable(true)
                        .on_press(move |s: &mut State| s.confirm_undo_linked_bill(sel_id, true))
                        .child(text("Uncheck and remove expense").font(theme::BUTTON_LABEL).color(t.danger)),
                )
                .child(
                    row()
                        .key("sheet-undo-cancel")
                        .w_full()
                        .h(38.0)
                        .center()
                        .radius(999.0)
                        .fill(t.subtle)
                        .border(1.0, t.line)
                        .focusable(true)
                        .on_press(|s: &mut State| {
                            s.undo_linked_bill_id = None;
                            s.selected_bill_id = None;
                        })
                        .child(text("Cancel").font(theme::BUTTON_LABEL).color(t.ink_secondary)),
                );
            if let Some(ref date) = sel.paid_on {
                let meta = match sel.payment_method.as_deref() {
                    Some(pm) if !pm.is_empty() => format!("Paid on {date} · {pm}"),
                    _ => format!("Paid on {date}"),
                };
                undo_panel = undo_panel.child(text(meta).font(theme::SMALL_LABEL).color(t.ink_muted));
            }
            undo_panel
        } else if s.spending_enabled && !sel.skipped && sel.paid && sel.linked_transaction_id.is_some() {
            let linked_id = sel.linked_transaction_id.unwrap();
            let linked_amt = sel.actual_paid_amount.unwrap_or(sel.amount_cents);
            let meta = match sel.paid_on.as_deref() {
                Some(d) => format!("Tracked expense: {} · {d}", format_money(linked_amt, &s.currency)),
                None => format!("Tracked expense: {}", format_money(linked_amt, &s.currency)),
            };
            sheet
                .child(el().w_full().h(1.0).fill(t.line))
                .child(text(meta).font(theme::ENTRY_META).color(t.ink_muted))
                .child(
                    row()
                        .key("sheet-edit-linked-expense")
                        .w_full()
                        .h(40.0)
                        .center()
                        .radius(999.0)
                        .fill(t.subtle)
                        .border(1.0, t.line)
                        .focusable(true)
                        .on_press(move |s: &mut State| {
                            s.selected_bill_id = None;
                            s.tab = crate::Tab::Spending;
                            s.start_edit_expense(linked_id);
                        })
                        .child(text("Edit expense").font(theme::BUTTON_LABEL).color(t.ink)),
                )
        } else if s.spending_enabled && !sel.skipped && (!sel.paid || sel.linked_transaction_id.is_none()) {
            let checked = s.record_bill_tx;
            let planned_cents = if sel.amount_unknown { 0 } else { sel.amount_cents };
            let actual_parsed = crate::api::parse_cents(&s.actual_bill_amount.text);
            let mut payment_sheet = sheet
                .child(el().w_full().h(1.0).fill(t.line))
                .child(
                    row()
                        .key("sheet-record-bill-tx")
                        .w_full()
                        .items_center()
                        .gap(10.0)
                        .px(12.0)
                        .py(10.0)
                        .radius(12.0)
                        .fill(t.subtle)
                        .border(1.0, t.line)
                        .focusable(true)
                        .on_press(|s: &mut State| s.record_bill_tx = !s.record_bill_tx)
                        .child(
                            row()
                                .size(18.0, 18.0)
                                .center()
                                .radius(5.0)
                                .fill(if checked { t.accent } else { t.surface })
                                .border(1.0, if checked { t.accent } else { t.line_strong })
                                .child(if checked {
                                    icons::render(&icons::CHECK, 12.0, t.accent_ink)
                                } else {
                                    el().size(0.0, 0.0)
                                }),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .gap(1.0)
                                .child(text(if sel.paid { "Track an expense" } else { "Record in transactions" }).font(theme::ENTRY_NAME).color(t.ink))
                                .child(text(if checked { "Outside daily budget" } else { "Only the checklist status is saved" }).font(theme::ENTRY_META).color(t.ink_muted)),
                        ),
                );
            if let Some(kept_amt) = sel.kept_expense_amount {
                payment_sheet = payment_sheet.child(
                    text(format!("Kept expense exists: {}", format_money(kept_amt, &s.currency)))
                        .font(theme::SMALL_LABEL)
                        .color(t.ink_muted),
                );
            }
            if checked {
                payment_sheet = payment_sheet.child(text("Actual amount").font(theme::FORM_LABEL).color(t.ink_muted))
                    .child(crate::amount_editor::amount_button(
                        "actual-bill-amount",
                        &s.actual_bill_amount.text,
                        &s.currency,
                        "0.00",
                        t,
                        |s: &mut State| {
                            let initial = s.actual_bill_amount.text.clone();
                            s.amount_editor.open_for(
                                crate::amount_editor::AmountEditorTarget::ActualBillAmount,
                                "Actual payment",
                                "Payday bill payment",
                                &initial,
                                false,
                                false,
                            );
                        },
                    ));
                if let Some(actual) = actual_parsed
                    && planned_cents > 0
                    && actual != planned_cents
                {
                    let diff = actual - planned_cents;
                    let variance_label = if diff < 0 {
                        format!("{} less than planned", format_money(-diff, &s.currency))
                    } else {
                        format!("{} more than planned", format_money(diff, &s.currency))
                    };
                    payment_sheet = payment_sheet.child(
                        text(variance_label).font(theme::SMALL_LABEL).color(t.ink_muted),
                    );
                }
                payment_sheet = payment_sheet
                    .child(text("Payment method (optional)").font(theme::FORM_LABEL).color(t.ink_muted))
                    .child(text_input(&s.bill_payment_method, theme::INPUT_TEXT)
                        .key("bill-payment-method")
                        .label("Payment method")
                        .placeholder("Card, Cash, or transfer", t.ink_muted)
                        .color(t.ink).w_full().h(40.0).px(12.0).py(10.0)
                        .radius(12.0).fill(t.subtle).border(1.0, t.line).focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.bill_payment_method))
                    .child(
                        row()
                            .key("sheet-bill-details-toggle")
                            .w_full()
                            .px(10.0)
                            .py(8.0)
                            .radius(10.0)
                            .fill(t.subtle)
                            .border(1.0, t.line)
                            .items_center()
                            .gap(8.0)
                            .focusable(true)
                            .on_press(|s: &mut State| s.bill_show_details = !s.bill_show_details)
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .gap(1.0)
                                    .child(text("Additional details").font(theme::ENTRY_META).color(t.ink))
                                    .child(text("Quantity and billing period").font(theme::SMALL_LABEL).color(t.ink_muted)),
                            )
                            .child(icons::render(if s.bill_show_details { &icons::X } else { &icons::PLUS }, 14.0, t.ink_muted)),
                    );
                if s.bill_show_details {
                    let selected_b_unit = crate::MEASUREMENT_UNITS[s.bill_unit_idx % crate::MEASUREMENT_UNITS.len()];
                    let b_unit_label = match selected_b_unit {
                        "" => "No unit",
                        u => u,
                    };
                    payment_sheet = payment_sheet
                        .child(
                            row()
                                .w_full()
                                .gap(6.0)
                                .items_center()
                                .child(
                                    text_input(&s.bill_quantity, theme::INPUT_TEXT)
                                        .key("bill-quantity")
                                        .label("Quantity")
                                        .placeholder("Qty (185.5)", t.ink_muted)
                                        .color(t.ink).grow(1.0).h(36.0).px(10.0).py(8.0)
                                        .radius(10.0).fill(t.subtle).border(1.0, t.line).focus_border(t.accent)
                                        .on_edit(|s: &mut State| &mut s.bill_quantity),
                                )
                                .child(
                                    row()
                                        .key("bill-unit-cycle")
                                        .px(10.0)
                                        .h(36.0)
                                        .center()
                                        .radius(10.0)
                                        .fill(if s.bill_unit_idx != 0 { t.accent } else { t.subtle })
                                        .border(1.0, if s.bill_unit_idx != 0 { t.accent } else { t.line })
                                        .focusable(true)
                                        .on_press(|s: &mut State| {
                                            s.bill_unit_idx = (s.bill_unit_idx + 1) % crate::MEASUREMENT_UNITS.len();
                                        })
                                        .child(text(b_unit_label).font(theme::SMALL_LABEL).color(if s.bill_unit_idx != 0 { t.accent_ink } else { t.ink_muted })),
                                ),
                        );
                    if selected_b_unit == "Custom" {
                        payment_sheet = payment_sheet.child(
                            text_input(&s.bill_unit_custom, theme::INPUT_TEXT)
                                .key("bill-unit-custom")
                                .label("Custom unit")
                                .placeholder("Custom unit (e.g. pack)", t.ink_muted)
                                .color(t.ink).w_full().h(34.0).px(10.0).py(7.0)
                                .radius(10.0).fill(t.subtle).border(1.0, t.line).focus_border(t.accent)
                                .on_edit(|s: &mut State| &mut s.bill_unit_custom),
                        );
                    }
                    payment_sheet = payment_sheet
                        .child(
                            row()
                                .w_full()
                                .gap(6.0)
                                .child(
                                    text_input(&s.bill_period_start, theme::INPUT_TEXT)
                                        .key("bill-period-start")
                                        .label("Period start")
                                        .placeholder("Start YYYY-MM-DD", t.ink_muted)
                                        .color(t.ink).grow(1.0).h(34.0).px(10.0).py(7.0)
                                        .radius(10.0).fill(t.subtle).border(1.0, t.line).focus_border(t.accent)
                                        .on_edit(|s: &mut State| &mut s.bill_period_start),
                                )
                                .child(
                                    text_input(&s.bill_period_end, theme::INPUT_TEXT)
                                        .key("bill-period-end")
                                        .label("Period end")
                                        .placeholder("End YYYY-MM-DD", t.ink_muted)
                                        .color(t.ink).grow(1.0).h(34.0).px(10.0).py(7.0)
                                        .radius(10.0).fill(t.subtle).border(1.0, t.line).focus_border(t.accent)
                                        .on_edit(|s: &mut State| &mut s.bill_period_end),
                                ),
                        );
                }
            }
            let mut action_sheet = payment_sheet.child(
                    row()
                        .key("sheet-confirm-pay-bill")
                        .w_full()
                        .h(40.0)
                        .gap(6.0)
                        .center()
                        .radius(999.0)
                        .fill(t.ink)
                        .focusable(true)
                        .motion(motion::SNAPPY)
                        .on_press(move |s: &mut State| s.confirm_bill_payment(sel_id))
                        .child(icons::render(&icons::CHECK, 14.0, t.canvas))
                        .child(text(if checked { if sel.paid { "Save expense" } else { "Confirm payment" } } else { "Check off item" }).font(theme::BUTTON_LABEL).color(t.canvas)),
                );
            let mut candidates: Vec<_> = s
                .expenses
                .iter()
                .filter(|e| e.kind == "EXPENSE" && e.route_item_id.is_none())
                .collect();
            candidates.sort_by_key(|e| if e.detached_from_route_item_id == Some(sel_id) { 0 } else { 1 });
            if !candidates.is_empty() {
                action_sheet = action_sheet
                    .child(el().w_full().h(1.0).fill(t.line))
                    .child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .items_center()
                            .child(text("Link existing").font(theme::FORM_LABEL).color(t.ink_muted))
                            .child(el().grow(1.0))
                            .child(
                                row()
                                    .key("sheet-link-exclude-budget")
                                    .px(8.0)
                                    .py(4.0)
                                    .radius(999.0)
                                    .fill(if s.link_exclude_budget { t.accent } else { t.subtle })
                                    .border(1.0, if s.link_exclude_budget { t.accent } else { t.line })
                                    .focusable(true)
                                    .on_press(|s: &mut State| s.link_exclude_budget = !s.link_exclude_budget)
                                    .child(text(if s.link_exclude_budget { "Exclude budget" } else { "Keep budget" }).font(theme::SMALL_LABEL).color(if s.link_exclude_budget { t.accent_ink } else { t.ink_muted })),
                            ),
                    );
                for cand in candidates.into_iter().take(4) {
                    let cid = cand.id;
                    let sub = if cand.detached_from_route_item_id == Some(sel_id) {
                        "Kept item".to_string()
                    } else if cand.budget_id.is_some() {
                        if s.link_exclude_budget {
                            "Will exclude".to_string()
                        } else {
                            "Keeps budget".to_string()
                        }
                    } else {
                        "Not in budget".to_string()
                    };
                    action_sheet = action_sheet.child(
                        row()
                            .key(format!("sheet-link-cand-{cid}"))
                            .w_full()
                            .px(10.0)
                            .py(8.0)
                            .radius(10.0)
                            .fill(t.subtle)
                            .border(1.0, t.line)
                            .items_center()
                            .gap(6.0)
                            .focusable(true)
                            .on_press(move |s: &mut State| s.link_expense_to_bill(sel_id, cid))
                            .child(
                                col()
                                    .grow(1.0)
                                    .shrink()
                                    .gap(1.0)
                                    .child(text(cand.name.clone()).font(theme::ENTRY_META).color(t.ink))
                                    .child(text(sub).font(theme::SMALL_LABEL).color(t.ink_muted)),
                            )
                            .child(text(format_money(cand.amount_cents.abs(), &s.currency)).font(theme::ENTRY_META).color(t.ink)),
                    );
                }
            }
            action_sheet
        } else {
            sheet
        };
        let sheet = sheet
                .child(el().w_full().h(1.0).fill(t.line))
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            if sel.paid && !sel.skipped { el() } else { row()
                                .key("sheet-skip-bill")
                                .grow(1.0)
                                .h(40.0)
                                .center()
                                .radius(999.0)
                                .fill(t.subtle)
                                .border(1.0, t.line)
                                .focusable(true)
                                .on_press(move |s: &mut State| s.toggle_skip_bill(sel_id))
                                .child(text(if sel.skipped { "Restore" } else { "Skip" }).font(theme::BUTTON_LABEL).color(t.ink)) },
                        )
                        .child(
                            row()
                                .key("sheet-delete-bill")
                                .grow(1.0)
                                .h(40.0)
                                .gap(6.0)
                                .center()
                                .radius(999.0)
                                .fill(t.danger_soft)
                                .focusable(true)
                                .on_press(move |s: &mut State| s.delete_bill(sel_id))
                                .child(icons::render(&icons::TRASH, 14.0, t.danger))
                                .child(text("Delete").font(theme::BUTTON_LABEL).color(t.danger)),
                        ),
                );
            return row()
                .grow(1.0)
                .h_full()
                .gap(8.0)
                .child(content)
                .child(col().w(272.0).h_full().py(12.0).pr(12.0).child(sheet));
    }

    content
}

