use crate::{
    DestinationRow, Mode, SettingsTab, State, Tab, ThemePref, icons, palettes, theme,
    KinsenaTheme,
};
use crate::views::{error_banner, pill_action, toggle_switch};
use rune::tok::motion;
use rune::{El, TextEdit, Tx, col, el, row, text, text_input};

pub(crate) fn theme_card(s: &State, t: &KinsenaTheme) -> El {
    let active_pal = palettes::palette_by_id(&s.palette_id);
    let pal_hero = rune::Color::srgba_u8(active_pal.hero[0], active_pal.hero[1], active_pal.hero[2], active_pal.hero[3]);
    let pal_accent = rune::Color::srgba_u8(active_pal.accent[0], active_pal.accent[1], active_pal.accent[2], active_pal.accent[3]);
    let theme_subtitle = match s.theme_pref {
        ThemePref::System => "System",
        ThemePref::Light => "Light",
        ThemePref::Dark => "Dark",
    };

    let theme_mode_btn = |key: &'static str, icon: &'static rune::Icon, label: &'static str, pref: ThemePref| {
        let is_active = s.theme_pref == pref;
        let fg = if is_active { t.accent } else { t.ink_muted };
        row()
            .key(key)
            .size(32.0, 32.0)
            .center()
            .radius(16.0)
            .fill(if is_active { t.surface } else { theme::transparent() })
            .focusable(true)
            .label(label)
            .on_press(move |s: &mut State| {
                s.set_theme_pref(pref);
            })
            .child(icons::render(icon, 16.0, fg))
    };

    let theme_row = row()
        .w_full()
        .h(72.0)
        .px(20.0)
        .gap(12.0)
        .items_center()
        .child(
            row()
                .size(40.0, 40.0)
                .center()
                .radius(10.0)
                .fill(pal_hero)
                .child(icons::render(&icons::CONTRAST, 20.0, pal_accent)),
        )
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text("Theme").font(rune::tok::TextStyle::new(14.0, 600.0)).color(t.ink))
                .child(text(theme_subtitle).font(rune::tok::TextStyle::new(12.5, 400.0)).color(t.ink_muted)),
        )
        .child(
            row()
                .px(4.0)
                .py(4.0)
                .gap(2.0)
                .radius(999.0)
                .fill(t.subtle)
                .child(theme_mode_btn("theme-system", &icons::MONITOR, "System", ThemePref::System))
                .child(theme_mode_btn("theme-light", &icons::SUN, "Light", ThemePref::Light))
                .child(theme_mode_btn("theme-dark", &icons::MOON, "Dark", ThemePref::Dark)),
        );

    let pal_row = row()
        .key("palette-trigger")
        .w_full()
        .h(72.0)
        .px(20.0)
        .gap(12.0)
        .items_center()
        .focusable(true)
        .on_press(|s: &mut State| s.palette_picker_open = !s.palette_picker_open)
        .child(
            row()
                .size(40.0, 40.0)
                .center()
                .radius(10.0)
                .fill(pal_hero)
                .child(icons::render(crate::palette_icons::for_name(active_pal.icon), 20.0, pal_accent)),
        )
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text("Color palette").font(rune::tok::TextStyle::new(14.0, 600.0)).color(t.ink))
                .child(text(active_pal.personality).font(rune::tok::TextStyle::new(12.5, 400.0)).color(t.ink_muted)),
        )
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(el().size(14.0, 14.0).radius(7.0).fill(pal_hero).border(1.0, t.line_strong))
                .child(el().size(14.0, 14.0).radius(7.0).fill(pal_accent))
                .child(el().w(4.0))
                .child(icons::render(&icons::CHEVRON_RIGHT, 16.0, t.ink_muted)),
        );

    col()
        .w_full()
        .radius(14.0)
        .clip_rounded(14.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(theme_row)
        .child(el().w_full().h(1.0).fill(t.line))
        .child(pal_row)
}

pub(crate) fn palette_section(s: &State, t: &KinsenaTheme) -> Vec<El> {
    let mut els = Vec::new();
    if s.palette_picker_open {
        let per_page = 8usize;
        let total_pages = palettes::PALETTES.len().div_ceil(per_page);
        let page_idx = s.palette_page.min(total_pages.saturating_sub(1));
        let start = page_idx * per_page;
        let slice = &palettes::PALETTES[start..(start + per_page).min(palettes::PALETTES.len())];
        let mut grid = col().w_full().gap(8.0);
        for chunk in slice.chunks(2) {
            let mut r = row().w_full().gap(8.0);
            for p in chunk {
                let pid = p.id;
                let active = s.palette_id == p.id;
                let sw = if s.dark { p.dark_accent } else { p.hero };
                let sw_c = rune::Color::srgba_u8(sw[0], sw[1], sw[2], sw[3]);
                r = r.child(
                    row()
                        .key(format!("pal-{pid}"))
                        .grow(1.0)
                        .h(40.0)
                        .px(12.0)
                        .gap(10.0)
                        .items_center()
                        .radius(14.0)
                        .fill(t.surface)
                        .border(if active { 2.0 } else { 1.0 }, if active { t.accent } else { t.line })
                        .focusable(true)
                        .on_press(move |s: &mut State| s.set_palette_id(pid))
                        .child(el().size(16.0, 16.0).radius(8.0).fill(sw_c))
                        .child(text(p.name).font(theme::CHIP_LABEL).color(t.ink)),
                );
            }
            grid = grid.child(r);
        }
        els.push(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(text(format!("Page {} of {}", page_idx + 1, total_pages)).font(theme::ENTRY_META).color(t.ink_muted))
                .child(el().grow(1.0))
                .child(pill_action("pal-prev", "Prev", false, t, move |s| {
                    s.palette_page = if s.palette_page == 0 { total_pages - 1 } else { s.palette_page - 1 };
                }))
                .child(pill_action("pal-next", "Next", false, t, move |s| {
                    s.palette_page = (s.palette_page + 1) % total_pages;
                })),
        );
        els.push(grid);
    }
    els
}

pub(crate) fn updates_card(s: &State, t: &KinsenaTheme) -> El {
    let has_key = crate::updater::configured_public_key().is_some();
    let status_text = match &s.updater.stage {
        crate::UpdateStage::Downloading(Some(p)) => {
            format!("Downloading update ({}%)...", (p * 100.0).round() as u32)
        }
        crate::UpdateStage::Downloading(None) => "Downloading update...".into(),
        crate::UpdateStage::Verifying => "Verifying Ed25519 signature...".into(),
        crate::UpdateStage::ReadyToRestart(_) => "Update verified. Restart to apply.".into(),
        crate::UpdateStage::Failed(err) => err.clone(),
        crate::UpdateStage::Idle => s.updater.status.clone(),
    };

    let action = match &s.updater.stage {
        crate::UpdateStage::ReadyToRestart(_) => {
            pill_action("restart-update-btn", "Restart to update", true, t, |s| {
                s.restart_updated_app();
            })
        }
        crate::UpdateStage::Downloading(_) | crate::UpdateStage::Verifying => {
            pill_action("updating-btn", "Updating...", false, t, |_| {})
        }
        _ if s.updater.available_tag.is_some() && has_key => {
            pill_action("install-update-btn", "Download & install", true, t, |s| {
                s.start_self_update();
            })
        }
        _ if s.updater.available_tag.is_some() => {
            let tag = s.updater.available_tag.clone().unwrap_or_default();
            let url = format!("https://github.com/raquezha/kinsena/releases/tag/{tag}");
            pill_action("view-release-btn", "View release", true, t, move |_| {
                crate::views::open_url(&url);
            })
        }
        _ => pill_action("check-updates-btn", "Check updates", false, t, |s| {
            s.check_for_updates();
        }),
    };

    row()
        .w_full()
        .px(20.0)
        .py(14.0)
        .gap(12.0)
        .items_center()
        .radius(14.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(
            row()
                .size(40.0, 40.0)
                .center()
                .radius(10.0)
                .fill(t.subtle)
                .child(icons::render(&icons::REFRESH, 18.0, t.ink_secondary)),
        )
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text("Desktop updates").font(theme::ENTRY_NAME).color(t.ink))
                .child(text(status_text).font(theme::ENTRY_META).color(t.ink_muted)),
        )
        .child(action)
}

pub(crate) fn view_settings(s: &State, t: &KinsenaTheme) -> El {
    let tab_btn = |key: &'static str, label: &'static str, target: SettingsTab| {
        let active = s.settings_tab == target;
        row()
            .key(key)
            .px(16.0)
            .h(32.0)
            .items_center()
            .radius(16.0)
            .fill(if active { t.accent } else { theme::transparent() })
            .focusable(true)
            .motion(motion::SNAPPY)
            .on_press(move |s: &mut State| {
                s.settings_tab = target;
                s.error = None;
            })
            .child(
                text(label)
                    .font(theme::CHIP_LABEL)
                    .color(if active { t.accent_ink } else { t.ink_secondary }),
            )
    };

    let tab_bar = row()
        .px(4.0)
        .py(4.0)
        .gap(2.0)
        .radius(20.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(tab_btn("settings-tab-appearance", "Appearance", SettingsTab::Appearance))
        .child(tab_btn("settings-tab-pay-rule", "Pay schedule", SettingsTab::PayRule))
        .child(tab_btn("settings-tab-destinations", "Destinations", SettingsTab::Destinations))
        .child(tab_btn("settings-tab-account", "Account", SettingsTab::Account));

    let mut page = col()
        .grow(1.0)
        .h_full()
        .px(28.0)
        .py(20.0)
        .gap(20.0)
        .child(text("Settings").font(theme::PAGE_TITLE).color(t.ink))
        .child(row().w_full().child(tab_bar).child(el().grow(1.0)));

    match s.settings_tab {
        SettingsTab::Appearance => {
            let switches_card = col()
                .w_full()
                .radius(14.0)
                .clip_rounded(14.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(
                    row()
                        .w_full()
                        .px(20.0)
                        .h(68.0)
                        .gap(12.0)
                        .items_center()
                        .child(
                            row()
                                .size(40.0, 40.0)
                                .center()
                                .radius(10.0)
                                .fill(t.subtle)
                                .child(icons::render(&icons::WALLET, 20.0, t.ink_secondary)),
                        )
                        .child(text("Spending").font(rune::tok::TextStyle::new(14.0, 600.0)).color(t.ink))
                        .child(el().grow(1.0))
                        .child(toggle_switch("switch-spending", "Spending", s.spending_enabled, t, |s| {
                            s.toggle_spending_enabled();
                        })),
                )
                .child(el().w_full().h(1.0).fill(t.line))
                .child(
                    row()
                        .w_full()
                        .px(20.0)
                        .h(68.0)
                        .gap(12.0)
                        .items_center()
                        .child(
                            row()
                                .size(40.0, 40.0)
                                .center()
                                .radius(10.0)
                                .fill(t.subtle)
                                .child(icons::render(crate::palette_icons::for_name("cat"), 20.0, t.ink_secondary)),
                        )
                        .child(text("Toby companion").font(rune::tok::TextStyle::new(14.0, 600.0)).color(t.ink))
                        .child(el().grow(1.0))
                        .child(toggle_switch("switch-toby", "Toby companion", s.toby_enabled, t, |s| {
                            s.toby_enabled = !s.toby_enabled;
                        })),
                );

            page = page
                .child(theme_card(s, t))
                .child(switches_card);
            for part in palette_section(s, t) {
                page = page.child(part);
            }
        }
        SettingsTab::PayRule => {
            let cur_card = row()
                .w_full()
                .px(20.0)
                .py(14.0)
                .items_center()
                .radius(14.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .gap(12.0)
                .child(
                    row()
                        .size(40.0, 40.0)
                        .center()
                        .radius(10.0)
                        .fill(t.subtle)
                        .child(icons::render(crate::palette_icons::for_name("globe"), 20.0, t.ink_secondary)),
                )
                .child(
                    col()
                        .gap(2.0)
                        .child(text("Currency").font(theme::ENTRY_NAME).color(t.ink))
                        .child(text("Display symbol for amounts").font(theme::ENTRY_META).color(t.ink_muted)),
                )
                .child(el().grow(1.0))
                .child(
                    row()
                        .key("currency-cycle")
                        .px(14.0)
                        .h(36.0)
                        .items_center()
                        .radius(12.0)
                        .fill(t.subtle)
                        .focusable(true)
                        .on_press(|s: &mut State| s.cycle_currency())
                        .child(text(s.currency.clone()).font(theme::CHIP_LABEL).color(t.ink)),
                );

            let rule_card = col()
                .w_full()
                .px(20.0)
                .py(18.0)
                .gap(12.0)
                .radius(14.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(
                    row()
                        .w_full()
                        .gap(12.0)
                        .child(
                            col()
                                .grow(1.0)
                                .gap(6.0)
                                .child(text("First payday").font(theme::ENTRY_META).color(t.ink_muted))
                                .child(
                                    row()
                                        .w_full()
                                        .h(42.0)
                                        .px(8.0)
                                        .gap(6.0)
                                        .items_center()
                                        .radius(12.0)
                                        .fill(t.subtle)
                                        .child(pill_action("p1-dec", "-", false, t, |s| s.first_payday_day = s.first_payday_day.saturating_sub(1).max(1)))
                                        .child(el().grow(1.0))
                                        .child(text(format!("Day {}", s.first_payday_day)).font(theme::ENTRY_NAME).color(t.ink))
                                        .child(el().grow(1.0))
                                        .child(pill_action("p1-inc", "+", false, t, |s| s.first_payday_day = (s.first_payday_day + 1).min(31))),
                                ),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .gap(6.0)
                                .child(text("Second payday").font(theme::ENTRY_META).color(t.ink_muted))
                                .child(
                                    row()
                                        .w_full()
                                        .h(42.0)
                                        .px(8.0)
                                        .gap(6.0)
                                        .items_center()
                                        .radius(12.0)
                                        .fill(t.subtle)
                                        .child(pill_action("p2-dec", "-", false, t, |s| s.second_payday_day = s.second_payday_day.saturating_sub(1).max(1)))
                                        .child(el().grow(1.0))
                                        .child(text(format!("Day {}", s.second_payday_day)).font(theme::ENTRY_NAME).color(t.ink))
                                        .child(el().grow(1.0))
                                        .child(pill_action("p2-inc", "+", false, t, |s| s.second_payday_day = (s.second_payday_day + 1).min(31))),
                                ),
                        ),
                )
                .child(el().w_full().h(1.0).fill(t.line))
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .child(
                            col()
                                .gap(2.0)
                                .child(text("Shift on non-working days").font(theme::ENTRY_NAME).color(t.ink))
                                .child(text("Move payday off weekends and holidays").font(theme::ENTRY_META).color(t.ink_muted)),
                        )
                        .child(el().grow(1.0))
                        .child(toggle_switch("switch-shift-nonwork", "Shift on non-working days", s.shift_on_non_working, t, |s| {
                            s.shift_on_non_working = !s.shift_on_non_working;
                        })),
                )
                .child(
                    row()
                        .key("save-pay-rule")
                        .w_full()
                        .h(40.0)
                        .center()
                        .radius(999.0)
                        .fill(t.accent)
                        .focusable(true)
                        .on_press(|s: &mut State| s.save_pay_rule())
                        .child(text("Save schedule").font(theme::BUTTON_LABEL).color(t.accent_ink)),
                );

            page = page
                .child(cur_card)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .child(text("Pay schedule").font(theme::FORM_LABEL).color(t.ink_muted))
                        .child(el().grow(1.0))
                        .child(pill_action("goto-calendar", "View full-year pay calendar", false, t, |s| {
                            s.tab = Tab::Calendar;
                        })),
                )
                .child(rule_card);
        }
        SettingsTab::Destinations => {
            let acc_count = s.destinations.iter().filter(|d| d.kind == "ACCOUNT").count();
            let bil_count = s.destinations.len() - acc_count;
            let filtered: Vec<&DestinationRow> = s
                .destinations
                .iter()
                .filter(|d| s.dest_filter == "ALL" || d.kind == s.dest_filter)
                .collect();

            let filter_btn = |key: &'static str, label: String, id: &'static str| {
                let active = s.dest_filter == id;
                row()
                    .key(key)
                    .px(12.0)
                    .h(30.0)
                    .items_center()
                    .radius(15.0)
                    .fill(if active { t.accent } else { t.subtle })
                    .focusable(true)
                    .on_press(move |s: &mut State| s.dest_filter = id)
                    .child(text(label).font(theme::CHIP_LABEL).color(if active { t.accent_ink } else { t.ink_secondary }))
            };

            let mut list = col().w_full();
            for (idx, d) in filtered.iter().enumerate() {
                if idx > 0 {
                    list = list.child(el().w_full().h(1.0).fill(t.line));
                }
                let id = d.id;
                let cur_name = d.name.clone();
                if s.editing_dest_id == Some(id) {
                    list = list.child(
                        row()
                            .key(format!("dest-editing-{id}"))
                            .w_full()
                            .py(8.0)
                            .items_center()
                            .gap(8.0)
                            .child(
                                text_input(&s.edit_dest_name, theme::INPUT_TEXT)
                                    .key("edit-dest-name")
                                    .label("Destination name")
                                    .placeholder("New name", t.ink_muted)
                                    .color(t.ink)
                                    .grow(1.0)
                                    .h(36.0)
                                    .px(12.0)
                                    .py(8.0)
                                    .radius(10.0)
                                    .fill(t.subtle)
                                    .border(1.0, t.accent)
                                    .on_edit(|s: &mut State| &mut s.edit_dest_name)
                                    .on_submit(move |s: &mut State, _: &mut Tx| s.save_destination_rename(id)),
                            )
                            .child(pill_action("save-dest-rename", "Save", true, t, move |s| s.save_destination_rename(id)))
                            .child(pill_action("cancel-dest-rename", "Cancel", false, t, |s| s.editing_dest_id = None)),
                    );
                } else {
                    list = list.child(
                        row()
                            .key(format!("dest-{id}"))
                            .w_full()
                            .py(12.0)
                            .items_center()
                            .gap(12.0)
                            .child(
                                row()
                                    .size(40.0, 40.0)
                                    .center()
                                    .radius(10.0)
                                    .fill(t.subtle)
                                    .child(icons::render(
                                        if d.kind == "ACCOUNT" {
                                            &icons::WALLET
                                        } else {
                                            &icons::RECEIPT
                                        },
                                        18.0,
                                        t.ink_secondary,
                                    )),
                            )
                            .child(
                                col()
                                    .grow(1.0)
                                    .gap(1.0)
                                    .child(text(d.name.clone()).font(theme::ENTRY_NAME).color(t.ink))
                                    .child(text(if d.kind == "ACCOUNT" { "Account" } else { "Biller" }).font(theme::ENTRY_META).color(t.ink_muted)),
                            )
                            .child(if d.kind == "ACCOUNT" {
                                match d.current_balance {
                                    Some(bal) => {
                                        let cur = d.current_balance_currency.as_deref().unwrap_or(&s.currency);
                                        col().items_end().child(
                                            text(crate::format_money(bal, cur))
                                                .font(theme::ENTRY_AMOUNT)
                                                .color(t.ink),
                                        )
                                    }
                                    None => {
                                        let mut bal_col = col().items_end().gap(1.0);
                                        for b in &d.balances_by_currency {
                                            bal_col = bal_col.child(
                                                text(format!("{} {}", b.currency, crate::format_money(b.balance, &b.currency)))
                                                    .font(theme::ENTRY_META)
                                                    .color(t.ink),
                                            );
                                        }
                                        if d.opening_balance != 0 {
                                            bal_col = bal_col.child(
                                                text(format!("Opening {:.2} · unconfirmed", d.opening_balance as f64 / 100.0))
                                                    .font(theme::ENTRY_META)
                                                    .color(t.ink_muted),
                                            );
                                        } else if d.balances_by_currency.is_empty() {
                                            bal_col = bal_col.child(
                                                text("0.00").font(theme::ENTRY_AMOUNT).color(t.ink_muted),
                                            );
                                        }
                                        bal_col
                                    }
                                }
                            } else {
                                text("").font(theme::ENTRY_META).color(t.ink_muted)
                            })
                            .child(pill_action(format!("edit-dest-{id}"), "Rename", false, t, move |s| {
                                s.editing_dest_id = Some(id);
                                s.edit_dest_name = TextEdit::new(&cur_name);
                                s.error = None;
                            }))
                            .child(
                                row()
                                    .key(format!("del-dest-{id}"))
                                    .px(8.0)
                                    .py(4.0)
                                    .radius(8.0)
                                    .focusable(true)
                                    .label("Delete destination")
                                    .on_press(move |s: &mut State| s.delete_destination(id))
                                    .child(icons::render(&icons::X, 15.0, t.ink_muted)),
                            ),
                    );
                }
            }

            let card = col()
                .w_full()
                .px(20.0)
                .py(18.0)
                .gap(14.0)
                .radius(14.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(
                            text_input(&s.dest_name_input, theme::INPUT_TEXT)
                                .key("dest-name-input")
                                .label("Destination name")
                                .placeholder("e.g. BDO Savings or Meralco", t.ink_muted)
                                .color(t.ink)
                                .grow(1.0)
                                .h(40.0)
                                .px(14.0)
                                .py(10.0)
                                .radius(12.0)
                                .fill(t.subtle)
                                .border(1.0, t.line)
                                .focus_border(t.ink)
                                .on_edit(|s: &mut State| &mut s.dest_name_input)
                                .on_submit(|s: &mut State, _: &mut Tx| s.add_destination()),
                        )
                        .child(pill_action("dest-kind-toggle", if s.dest_new_kind == "ACCOUNT" { "Account" } else { "Biller" }, false, t, |s| {
                            s.dest_new_kind = if s.dest_new_kind == "ACCOUNT" { "BILLER" } else { "ACCOUNT" };
                        }))
                        .child(pill_action("add-dest-btn", "+ Add", true, t, |s| s.add_destination())),
                )
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .child(filter_btn("dest-filter-all", format!("All ({})", s.destinations.len()), "ALL"))
                        .child(filter_btn("dest-filter-acc", format!("Accounts ({acc_count})"), "ACCOUNT"))
                        .child(filter_btn("dest-filter-bil", format!("Billers ({bil_count})"), "BILLER")),
                );
            let accounts: Vec<&DestinationRow> = s
                .destinations
                .iter()
                .filter(|d| d.kind == "ACCOUNT")
                .collect();
            let card = if accounts.len() >= 2 {
                let from_name = accounts[s.transfer_from_idx % accounts.len()].name.clone();
                let to_name = accounts[s.transfer_to_idx % accounts.len()].name.clone();
                let acc_len = accounts.len();
                card.child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .px(12.0)
                        .py(10.0)
                        .radius(14.0)
                        .fill(t.subtle)
                        .border(1.0, t.line)
                        .items_center()
                        .child(
                            row()
                                .key("transfer-from-btn")
                                .h(34.0)
                                .px(12.0)
                                .items_center()
                                .radius(17.0)
                                .fill(t.surface)
                                .border(1.0, t.line)
                                .focusable(true)
                                .on_press(move |s: &mut State| {
                                    s.transfer_from_idx = (s.transfer_from_idx + 1) % acc_len;
                                })
                                .child(text(from_name).font(theme::CHIP_LABEL).color(t.ink)),
                        )
                        .child(text("to").font(theme::ENTRY_META).color(t.ink_muted))
                        .child(
                            row()
                                .key("transfer-to-btn")
                                .h(34.0)
                                .px(12.0)
                                .items_center()
                                .radius(17.0)
                                .fill(t.surface)
                                .border(1.0, t.line)
                                .focusable(true)
                                .on_press(move |s: &mut State| {
                                    s.transfer_to_idx = (s.transfer_to_idx + 1) % acc_len;
                                })
                                .child(text(to_name).font(theme::CHIP_LABEL).color(t.ink)),
                        )
                        .child(
                            el().grow(1.0).child(crate::amount_editor::amount_button(
                                "transfer-amount-input",
                                &s.transfer_amount_input.text,
                                &s.currency,
                                "0.00",
                                t,
                                |s: &mut State| {
                                    let initial = s.transfer_amount_input.text.clone();
                                    s.amount_editor.open_for(
                                        crate::amount_editor::AmountEditorTarget::TransferAmount,
                                        "Transfer amount",
                                        "Account transfer",
                                        &initial,
                                        false,
                                        false,
                                    );
                                },
                            )),
                        )
                        .child(pill_action("transfer-submit-btn", "Transfer", true, t, |s| s.record_transfer())),
                )
            } else {
                card
            };
            let card = card.child(list);

            if let Some(err) = &s.error {
                page = page.child(error_banner(err.clone(), t));
            }
            page = page.child(card);
        }
        SettingsTab::Account => {
            let is_demo = s.mode == Mode::Demo || s.session.role == "demo";
            let mut profile_card = col()
                .w_full()
                .px(20.0)
                .py(16.0)
                .gap(12.0)
                .radius(14.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(12.0)
                        .child(
                            row()
                                .size(40.0, 40.0)
                                .center()
                                .radius(10.0)
                                .fill(t.subtle)
                                .child(icons::render(&icons::USER, 18.0, t.ink_secondary)),
                        )
                        .child(
                            col()
                                .gap(2.0)
                                .child(text("Profile").font(theme::ENTRY_NAME).color(t.ink))
                                .child(
                                    text(if is_demo {
                                        "Demo profile cannot be changed."
                                    } else {
                                        "Change your sign-in username. Your data stays attached."
                                    })
                                    .font(theme::ENTRY_META)
                                    .color(t.ink_muted),
                                ),
                        ),
                );
            if !is_demo {
                profile_card = profile_card.child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .child(
                            text_input(&s.profile_username, theme::INPUT_TEXT)
                                .key("profile-username-input")
                                .label("Username")
                                .placeholder("username", t.ink_muted)
                                .color(t.ink)
                                .grow(1.0)
                                .h(38.0)
                                .px(12.0)
                                .py(8.0)
                                .radius(10.0)
                                .fill(t.subtle)
                                .border(1.0, t.line)
                                .focus_border(t.accent)
                                .on_edit(|s: &mut State| &mut s.profile_username),
                        )
                        .child(
                            text_input(&s.profile_display_name, theme::INPUT_TEXT)
                                .key("profile-display-input")
                                .label("Display name")
                                .placeholder("Display name", t.ink_muted)
                                .color(t.ink)
                                .grow(1.0)
                                .h(38.0)
                                .px(12.0)
                                .py(8.0)
                                .radius(10.0)
                                .fill(t.subtle)
                                .border(1.0, t.line)
                                .focus_border(t.accent)
                                .on_edit(|s: &mut State| &mut s.profile_display_name)
                                .on_submit(|s: &mut State, _: &mut Tx| s.save_profile()),
                        )
                        .child(pill_action("save-profile-btn", "Save profile", true, t, |s| {
                            s.save_profile();
                        })),
                );
            }

            let mut password_card = col()
                .w_full()
                .px(20.0)
                .py(16.0)
                .gap(12.0)
                .radius(14.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(12.0)
                        .child(
                            row()
                                .size(40.0, 40.0)
                                .center()
                                .radius(10.0)
                                .fill(t.subtle)
                                .child(icons::render(&icons::KEY_ROUND, 18.0, t.ink_secondary)),
                        )
                        .child(
                            col()
                                .gap(2.0)
                                .child(text("Change password").font(theme::ENTRY_NAME).color(t.ink))
                                .child(
                                    text("Minimum 8 characters. Updating your password signs out your other sessions.")
                                        .font(theme::ENTRY_META)
                                        .color(t.ink_muted),
                                ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .child(
                            text_input(&s.user_current_pw, theme::INPUT_TEXT)
                                .key("user-current-pw-input")
                                .label("Current password")
                                .placeholder("Current password", t.ink_muted)
                                .color(t.ink)
                                .grow(1.0)
                                .h(38.0)
                                .px(12.0)
                                .py(8.0)
                                .radius(10.0)
                                .fill(t.subtle)
                                .border(1.0, t.line)
                                .focus_border(t.accent)
                                .on_edit(|s: &mut State| &mut s.user_current_pw),
                        )
                        .child(
                            text_input(&s.user_new_pw, theme::INPUT_TEXT)
                                .key("user-new-pw-input")
                                .label("New password")
                                .placeholder("At least 8 characters", t.ink_muted)
                                .color(t.ink)
                                .grow(1.0)
                                .h(38.0)
                                .px(12.0)
                                .py(8.0)
                                .radius(10.0)
                                .fill(t.subtle)
                                .border(1.0, t.line)
                                .focus_border(t.accent)
                                .on_edit(|s: &mut State| &mut s.user_new_pw)
                                .on_submit(|s: &mut State, _: &mut Tx| s.change_user_password()),
                        )
                        .child(pill_action(
                            "update-password-btn",
                            if s.user_pw_busy { "Updating..." } else { "Update password" },
                            true,
                            t,
                            |s| s.change_user_password(),
                        )),
                );
            if !s.user_pw_error.is_empty() {
                password_card = password_card.child(
                    text(s.user_pw_error.clone())
                        .font(theme::ENTRY_META)
                        .color(t.danger),
                );
            }
            if !s.user_pw_status.is_empty() {
                password_card = password_card.child(
                    text(s.user_pw_status.clone())
                        .font(theme::ENTRY_META)
                        .color(t.positive),
                );
            }

            let updates_card = updates_card(s, t);

            if s.session.role == "admin" {
                page = page.child(pill_action("admin-console", "Admin", false, t, |s| {
                    s.tab = Tab::Admin;
                    s.admin_tab = crate::AdminTab::Users;
                    s.reload_backups();
                    s.run_admin("", true, None, |_, _| Ok(()));
                }));
            }
            page = page.child(profile_card);
            if !is_demo {
                page = page.child(password_card);
            }
            page = page.child(updates_card);
        }
    }

    page
}

