use crate::{
    FUND_OPTIONS, State, format_money, format_short_money, funding_label, icons, theme,
    KinsenaTheme,
};
use crate::views::{empty_state, error_banner, pill_action};
use rune::{El, col, el, row, text, text_input};

pub(crate) fn view_defaults(s: &State, t: &KinsenaTheme) -> El {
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
                .child(text("Defaults").font(theme::PAGE_TITLE).color(t.ink))
                .child(el().grow(1.0))
                .child(pill_action("open-add-default", "+ Default", true, t, |s| {
                    s.show_add_default = !s.show_add_default;
                    s.error = None;
                })),
        );

    if s.show_add_default {
        let cur_fund = FUND_OPTIONS[s.def_fund_idx % FUND_OPTIONS.len()];
        page = page.child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    text_input(&s.def_name_input, theme::INPUT_TEXT)
                        .key("def-name")
                        .label("Default name")
                        .placeholder("Template name", t.ink_muted)
                        .color(t.ink)
                        .grow(1.0)
                        .h(40.0)
                        .px(14.0)
                        .py(10.0)
                        .radius(12.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.def_name_input),
                )
                .child(pill_action("toggle-def-fund", funding_label(cur_fund), false, t, |s| {
                    s.def_fund_idx = (s.def_fund_idx + 1) % FUND_OPTIONS.len();
                }))
                .child(
                    el().w(140.0).child(crate::amount_editor::amount_button(
                        "def-amount",
                        &s.def_amount_input.text,
                        &s.currency,
                        "Blank if varies",
                        t,
                        |s: &mut State| {
                            let initial = s.def_amount_input.text.clone();
                            let sub = if s.def_name_input.text.trim().is_empty() {
                                "Default template".to_string()
                            } else {
                                s.def_name_input.text.trim().to_string()
                            };
                            s.amount_editor.open_for(
                                crate::amount_editor::AmountEditorTarget::DefaultTemplateAmount,
                                "Default amount",
                                sub,
                                &initial,
                                true,
                                true,
                            );
                        },
                    )),
                )
                .child(pill_action("save-default-btn", "Save default", true, t, |s| s.add_default())),
        );
    }

    if let Some(err) = &s.error {
        page = page.child(error_banner(err.clone(), t));
    }

    let mut list = col().w_full().radius(22.0).fill(t.surface).border(1.0, t.line);
    for (idx, d) in s.defaults.iter().enumerate() {
        let id = d.id;
        if idx > 0 {
            list = list.child(el().w_full().h(1.0).fill(t.line));
        }
        let ink = if d.active { t.ink } else { t.ink_muted };
        let mut meta_parts = vec![d.destination.clone(), funding_label(d.fund_from).to_string()];
        if let Some(day) = d.due_day {
            meta_parts.push(format!("Due {day}"));
        }
        if let Some((done, total)) = d.installments {
            meta_parts.push(format!("{done}/{total} paid"));
        }
        if let Some(bal) = d.balance_cents {
            meta_parts.push(format!("Bal {}", format_short_money(bal, &s.currency)));
        }

        list = list.child(
            row()
                .key(format!("default-{id}"))
                .w_full()
                .px(18.0)
                .py(11.0)
                .items_center()
                .gap(12.0)
                .focusable(true)
                .on_press(move |s: &mut State| s.toggle_default(id))
                .child(icons::item_badge(&d.name, &d.destination, d.icon.as_deref(), t))
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(text(d.name.clone()).font(theme::ENTRY_NAME).color(ink))
                        .child(text(meta_parts.join(" · ")).font(theme::ENTRY_META).color(t.ink_muted)),
                )
                .child(if d.active {
                    el()
                } else {
                    row()
                        .px(9.0)
                        .py(4.0)
                        .radius(999.0)
                        .fill(t.subtle)
                        .child(text("Paused").font(theme::LEGEND_LABEL).color(t.ink_muted))
                })
                .child(text(format_money(d.amount_cents, &s.currency)).font(theme::ENTRY_AMOUNT).color(ink)),
        );
    }

    if s.defaults.is_empty() {
        return page.child(empty_state(
            &icons::BOOKMARK,
            "No defaults yet",
            "Add recurring bills, savings, or installments to copy into upcoming paydays.",
            t,
        ));
    }

    page.child(text("Recurring templates").font(theme::FORM_LABEL).color(t.ink_muted)).child(list)
}

