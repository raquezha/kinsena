use crate::{
    BillRow, FinishStep, State, format_money, format_short_money, icons, theme, KinsenaTheme,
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

    let money_str = |v: i64| {
        if masked {
            "••••".to_string()
        } else {
            format_money(v, &s.currency)
        }
    };
    let short_str = |v: i64| {
        if masked {
            "••••".to_string()
        } else {
            format_short_money(v, &s.currency)
        }
    };

    let sheet_open = s.selected_bill_id.is_some() || s.finish_open;
    let paid_f = routed.max(0) as f32;
    let unpaid_f = unpaid.max(0) as f32;
    let free_f = free.max(0) as f32;

    let mut seg_bar = row().w_full().h(12.0).px(2.0).py(2.0).gap(4.0).radius(6.0).fill(t.subtle);
    if paid_f > 0.0 {
        seg_bar = seg_bar.child(el().key("payday-seg-paid").h(8.0).grow(paid_f).radius(4.0).fill(t.accent).motion(motion::SNAPPY));
    }
    if unpaid_f > 0.0 {
        seg_bar = seg_bar.child(el().key("payday-seg-unpaid").h(8.0).grow(unpaid_f).radius(4.0).fill(t.positive_bar_soft).motion(motion::SNAPPY));
    }
    if free_f > 0.0 {
        seg_bar = seg_bar.child(el().key("payday-seg-free").h(8.0).grow(free_f).radius(4.0).fill(t.hover).motion(motion::SNAPPY));
    }

    let legend_item = |dot_color: rune::Color, dot_border: Option<rune::Color>, label: &'static str, value: String| {
        let mut dot = el().size(8.0, 8.0).radius(4.0).fill(dot_color);
        if let Some(b) = dot_border {
            dot = dot.border(1.0, b);
        }
        col()
            .grow(1.0)
            .gap(3.0)
            .child(row().items_center().gap(6.0).child(dot).child(text(label).font(theme::LEGEND_LABEL).color(t.ink_muted)))
            .child(text(value).font(theme::LEGEND_VALUE).color(t.ink))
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
            col()
                .w_full()
                .gap(4.0)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(6.0)
                        .child(text(if free >= 0 { "LEFT AFTER BILLS" } else { "SHORT OF BILLS" }).font(theme::SUMMARY_LABEL).color(t.ink_muted))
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
                .child(summary_amount(free.abs(), &s.currency, masked, t))
                .child(text(format!("{} in · {} bills", money_str(s.received_cents), money_str(planned))).font(theme::ENTRY_META).color(t.ink_muted)),
        )
        .child(seg_bar)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(legend_item(t.accent, None, "Paid", short_str(routed)))
                .child(legend_item(t.positive_bar_soft, None, "Unpaid", short_str(unpaid)))
                .child(legend_item(
                    t.hover,
                    Some(t.line_strong),
                    "Free",
                    if free >= 0 { short_str(free) } else { format!("-{}", short_str(free.abs())) },
                )),
        );
    let hero = if s.spending_enabled && free > 0 {
        hero.child(
            row()
                .key("hero-set-budget")
                .w_full()
                .h(42.0)
                .gap(6.0)
                .center()
                .radius(999.0)
                .fill(t.chip_bg)
                .focusable(true)
                .on_press(|s: &mut State| s.tab = crate::Tab::Spending)
                .child(text("Set budget").font(theme::BUTTON_LABEL).color(t.chip_ink))
                .child(icons::render(&icons::ARROW_RIGHT, 14.0, t.chip_ink)),
        )
    } else {
        hero
    };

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
                .child(
                    row()
                        .px(3.0)
                        .py(3.0)
                        .gap(2.0)
                        .radius(999.0)
                        .fill(t.subtle)
                        .border(1.0, t.line)
                        .child(
                            row()
                                .key("payday-slot-0")
                                .px(if sheet_open { 10.0 } else { 14.0 })
                                .h(28.0)
                                .items_center()
                                .radius(14.0)
                                .fill(if s.payday_slot == 0 { t.surface } else { theme::transparent() })
                                .focusable(true)
                                .on_press(|s: &mut State| s.payday_slot = 0)
                                .child(text(s.payday_title.replace(" Payday", "")).font(theme::CHIP_LABEL).color(if s.payday_slot == 0 { t.ink } else { t.ink_muted })),
                        )
                        .child(
                            row()
                                .key("payday-slot-1")
                                .px(if sheet_open { 10.0 } else { 14.0 })
                                .h(28.0)
                                .items_center()
                                .radius(14.0)
                                .fill(if s.payday_slot == 1 { t.surface } else { theme::transparent() })
                                .focusable(true)
                                .on_press(|s: &mut State| s.payday_slot = 1)
                                .child(text("July 30").font(theme::CHIP_LABEL).color(if s.payday_slot == 1 { t.ink } else { t.ink_muted })),
                        ),
                )
                .child(el().grow(1.0))
                .child(pill_action("open-money-in", "+ Money in", false, t, |s| {
                    s.show_money_in = !s.show_money_in;
                    s.show_add_item = false;
                    s.error = None;
                }))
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
                            s.show_add_item = !s.show_add_item;
                            s.show_money_in = false;
                            s.error = None;
                        })
                        .child(text("+ Item").font(theme::CHIP_LABEL).color(t.brand_accent_ink)),
                )
                .child(
                    row()
                        .key("open-finish-payday")
                        .size(34.0, 34.0)
                        .center()
                        .radius(17.0)
                        .fill(if s.finish_open { t.subtle } else { t.surface })
                        .border(1.0, if s.finish_open { t.line_strong } else { t.line })
                        .focusable(true)
                        .label("Finish payday")
                        .on_press(|s: &mut State| s.open_finish_payday())
                        .child(icons::render(&icons::CHECK, 15.0, t.ink_secondary)),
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
        )
        .child(hero);

    if s.show_money_in {
        page = page.child(
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .child(
                    text_input(&s.income_amount_input, theme::INPUT_TEXT)
                        .key("income-amount")
                        .label("Income amount")
                        .placeholder("Add income amount (e.g. 5000.00)", t.ink_muted)
                        .color(t.ink)
                        .grow(1.0)
                        .h(40.0)
                        .px(14.0)
                        .py(10.0)
                        .radius(12.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.income_amount_input)
                        .on_submit(|s: &mut State, _: &mut Tx| s.add_income()),
                )
                .child(pill_action("save-income-btn", "Add income", true, t, |s| s.add_income())),
        );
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
                    text_input(&s.item_amount_input, theme::INPUT_TEXT)
                        .key("new-item-amount")
                        .label("Item amount")
                        .placeholder("1000.00", t.ink_muted)
                        .color(t.ink)
                        .w(120.0)
                        .h(40.0)
                        .px(14.0)
                        .py(10.0)
                        .radius(12.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.item_amount_input)
                        .on_submit(|s: &mut State, _: &mut Tx| s.add_item()),
                )
                .child(pill_action("save-item-btn", "Add item", true, t, |s| s.add_item())),
        );
    }

    if let Some(err) = &s.error {
        page = page.child(error_banner(err.clone(), t));
    }

    // Product invariant (AGENTS.md): skipped last, open before done, then sort order/id.
    let q = s.payday_search.text.trim().to_lowercase();
    let mut ordered: Vec<&BillRow> = s
        .bills
        .iter()
        .filter(|b| {
            q.is_empty()
                || b.name.to_lowercase().contains(&q)
                || b.subtitle.to_lowercase().contains(&q)
        })
        .collect();
    ordered.sort_by_key(|b| (if b.skipped { 2 } else if b.paid { 1 } else { 0 }, b.id));
    let open_count = s.bills.iter().filter(|b| !b.paid && !b.skipped).count();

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
    for (idx, bill) in ordered.iter().enumerate() {
        let id = bill.id;
        if idx > 0 {
            list = list.child(el().w_full().h(1.0).fill(t.line));
        }
        let check = row()
            .key(format!("bill-{id}"))
            .size(32.0, 32.0)
            .center()
            .focusable(true)
            .label(if bill.paid { "Mark unpaid" } else { "Mark paid" })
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
            );

        let row_ink = if bill.paid || bill.skipped { t.ink_muted } else { t.ink };
        let subtitle = if bill.skipped { "Skipped".to_string() } else { bill.subtitle.clone() };
        let selected = s.selected_bill_id == Some(id);
        list = list.child(
            row()
                .key(format!("bill-row-{id}"))
                .w_full()
                .px(16.0)
                .py(11.0)
                .items_center()
                .gap(12.0)
                .fill(if selected { t.subtle } else { theme::transparent() })
                .child(icons::render(&icons::GRIP_VERTICAL, 14.0, t.ink_muted))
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
                                .child(text(subtitle).font(theme::ENTRY_META).color(t.ink_muted)),
                        )
                        .child(text(money_str(bill.amount_cents)).font(theme::ENTRY_AMOUNT).color(row_ink)),
                )
                .child(check),
        );
    }

    let list_header = row()
        .w_full()
        .pt(8.0)
        .items_center()
        .gap(10.0)
        .child(text(format!("To allocate {open_count}")).font(theme::FORM_LABEL).color(t.ink_muted))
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

    let content = page.child(list_header).child(col_header).child(list);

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
                        )
                        .child(
                            row()
                                .key("finish-back-btn")
                                .w_full()
                                .h(34.0)
                                .center()
                                .radius(999.0)
                                .focusable(true)
                                .on_press(|s: &mut State| s.finish_step = FinishStep::Confirm)
                                .child(text("Back").font(theme::SMALL_LABEL).color(t.ink_muted)),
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

    if let Some(sel_id) = s.selected_bill_id {
        if let Some(sel) = s.bills.iter().find(|b| b.id == sel_id) {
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
                .child(text("Amount").font(theme::FORM_LABEL).color(t.ink_muted))
                .child(
                    text_input(&s.edit_bill_amount, theme::INPUT_TEXT)
                        .key("edit-bill-amount")
                        .label("Amount")
                        .placeholder("0.00", t.ink_muted)
                        .color(t.ink)
                        .w_full()
                        .h(40.0)
                        .px(12.0)
                        .py(10.0)
                        .radius(12.0)
                        .fill(t.subtle)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.edit_bill_amount)
                        .on_submit(move |s: &mut State, _: &mut Tx| s.save_bill_amount(sel_id)),
                )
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
        let sheet = if s.spending_enabled && !sel.skipped && !sel.paid {
            let checked = s.record_bill_tx;
            sheet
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
                                .child(text("Record in transactions").font(theme::ENTRY_NAME).color(t.ink))
                                .child(text("Outside daily budget").font(theme::ENTRY_META).color(t.ink_muted)),
                        ),
                )
                .child(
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
                        .child(text("Confirm payment").font(theme::BUTTON_LABEL).color(t.canvas)),
                )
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
                            row()
                                .key("sheet-skip-bill")
                                .grow(1.0)
                                .h(40.0)
                                .center()
                                .radius(999.0)
                                .fill(t.subtle)
                                .border(1.0, t.line)
                                .focusable(true)
                                .on_press(move |s: &mut State| s.toggle_skip_bill(sel_id))
                                .child(text(if sel.skipped { "Restore" } else { "Skip" }).font(theme::BUTTON_LABEL).color(t.ink)),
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
    }

    content
}

