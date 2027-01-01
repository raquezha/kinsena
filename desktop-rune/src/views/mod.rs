pub(crate) mod admin;
pub(crate) mod calendar;
pub(crate) mod defaults;
pub(crate) mod history;
pub(crate) mod login;
pub(crate) mod payday;
pub(crate) mod settings;
pub(crate) mod spending;

pub(crate) use admin::view_admin;
pub(crate) use calendar::view_calendar;
pub(crate) use defaults::view_defaults;
pub(crate) use history::view_history;
pub(crate) use login::view_login;
pub(crate) use payday::view_payday;
pub(crate) use settings::view_settings;
pub(crate) use spending::view_spending;

use crate::{
    icons, theme, Mode, State, TOBY_QUIPS, Tab, toby_pixels, KinsenaTheme,
};
use crate::format::{currency_symbol, group_digits};
use rune::{El, col, el, row, text};

pub(crate) fn brand_logo(size: f32, t: &KinsenaTheme) -> El {
    let radius = size * 0.24;
    let pill_w = size * 0.344;
    let pill_h = size * 0.234;
    let pill_r = size * 0.055;
    let main_font = rune::tok::TextStyle::new(size * 0.56, 800.0).family(theme::DISPLAY);
    let badge_font = rune::tok::TextStyle::new(size * 0.18, 700.0).family(theme::DISPLAY);

    col()
        .size(size, size)
        .radius(radius)
        .fill(t.hero_bg)
        .border((size / 64.0).max(1.0), t.hero_line)
        .pl(size * 0.16)
        .pr(size * 0.13)
        .pt(size * 0.06)
        .pb(size * 0.13)
        .child(
            row()
                .w_full()
                .h(size * 0.55)
                .items_center()
                .child(text("15").font(main_font).color(t.hero_ink))
                .child(el().grow(1.0)),
        )
        .child(
            row()
                .w_full()
                .child(el().grow(1.0))
                .child(
                    row()
                        .size(pill_w, pill_h)
                        .center()
                        .radius(pill_r)
                        .fill(t.brand_mint)
                        .child(text("30").font(badge_font).color(t.brand_accent_ink)),
                ),
        )
}

pub(crate) fn summary_amount(cents: i64, currency: &str, masked: bool, t: &KinsenaTheme) -> El {
    if masked {
        return row()
            .items_baseline()
            .gap(2.0)
            .child(text("••••••").font(theme::SUMMARY_WHOLE).color(t.ink));
    }
    let sym = currency_symbol(currency);
    let abs = cents.unsigned_abs();
    let whole = group_digits(abs / 100);
    let frac = format!(".{:02}", abs % 100);
    row()
        .items_baseline()
        .gap(2.0)
        .child(text(sym).font(theme::SUMMARY_SYMBOL).color(t.ink_muted))
        .child(text(whole).font(theme::SUMMARY_WHOLE).color(t.ink))
        .child(text(frac).font(theme::SUMMARY_CENTS).color(t.ink_muted))
}

pub(crate) fn error_banner(msg: String, t: &KinsenaTheme) -> El {
    row()
        .w_full()
        .px(14.0)
        .py(10.0)
        .radius(12.0)
        .fill(t.danger_soft)
        .child(text(msg).font(theme::ENTRY_META).color(t.danger))
}

pub(crate) fn empty_state(
    icon: &'static rune::Icon,
    title: impl Into<String>,
    subtitle: impl Into<String>,
    t: &KinsenaTheme,
) -> El {
    col()
        .w_full()
        .px(24.0)
        .py(32.0)
        .gap(8.0)
        .items_center()
        .child(
            row()
                .size(44.0, 44.0)
                .center()
                .radius(22.0)
                .fill(t.subtle)
                .border(1.0, t.line)
                .child(icons::render(icon, 20.0, t.ink_muted)),
        )
        .child(text(title.into()).font(theme::ENTRY_NAME).color(t.ink))
        .child(text(subtitle.into()).font(theme::ENTRY_META).color(t.ink_muted))
}

pub(crate) fn pill_action(key: impl Into<String>, label: &'static str, primary: bool, t: &KinsenaTheme, on_click: impl Fn(&mut State) + 'static) -> El {
    let bg = if primary { t.accent } else { t.subtle };
    let fg = if primary { t.accent_ink } else { t.ink_secondary };
    row()
        .key(key.into())
        .h(34.0)
        .px(13.0)
        .items_center()
        .radius(17.0)
        .fill(bg)
        .focusable(true)
        .on_press(on_click)
        .child(text(label).font(theme::CHIP_LABEL).color(fg))
}

pub(crate) fn open_url(url: &str) {
    if (!url.starts_with("https://") && !url.starts_with("http://"))
        || url.chars().any(|c| {
            c.is_whitespace() || matches!(c, '&' | '|' | '^' | '<' | '>' | '"' | '\n' | '\r')
        })
    {
        return;
    }
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    let _ = url;
}

pub(crate) fn nav_button_dot(icon: &'static rune::Icon, label: &'static str, target: Tab, active: bool, has_dot: bool, collapsed: bool, t: &KinsenaTheme) -> El {
    let bg = if active { t.accent } else { theme::transparent() };
    let fg = if active { t.accent_ink } else { t.ink_muted };
    let font = if active {
        theme::NAV_LABEL_ACTIVE
    } else {
        theme::NAV_LABEL
    };
    let mut icon_el = row().size(18.0, 18.0).center().child(icons::render(icon, 17.0, fg));
    if has_dot {
        let dot_border = if active { t.accent } else { t.surface };
        icon_el = row()
            .size(18.0, 18.0)
            .items_start()
            .child(icon_el)
            .child(
                row()
                    .w(0.0)
                    .h(8.0)
                    .items_start()
                    .child(
                        el().size(8.0, 8.0)
                            .radius(4.0)
                            .fill(if active { t.accent_ink } else { t.accent })
                            .border(1.5, dot_border)
                            .ml(-5.0),
                    ),
            );
    }
    let mut btn = row()
        .key(format!("nav-{label}"))
        .w_full()
        .h(38.0)
        .px(if collapsed { 0.0 } else { 12.0 })
        .gap(if collapsed { 0.0 } else { 10.0 })
        .items_center()
        .radius(13.0)
        .fill(bg)
        .focusable(true)
        .label(label)
        .on_press(move |s: &mut State| {
            s.error = None;
            s.tab = target;
        });
    if collapsed {
        btn = btn.center().child(icon_el);
    } else {
        btn = btn.child(icon_el).child(text(label).font(font).color(fg));
    }
    btn
}

pub(crate) fn view_sidebar(s: &State, t: &KinsenaTheme) -> El {
    let collapsed = s.user_sidebar_collapsed;
    let header = if collapsed {
        row()
            .w_full()
            .pb(18.0)
            .center()
            .child(brand_logo(32.0, t))
    } else {
        row()
            .w_full()
            .items_center()
            .gap(10.0)
            .px(8.0)
            .pb(18.0)
            .child(brand_logo(32.0, t))
            .child(text("kinsena").font(theme::BRAND_WORDMARK).color(t.ink).grow(1.0))
            .child(
                row()
                    .key("user-sidebar-collapse")
                    .size(28.0, 28.0)
                    .center()
                    .radius(8.0)
                    .focusable(true)
                    .label("Collapse sidebar")
                    .on_press(|s: &mut State| s.user_sidebar_collapsed = true)
                    .child(icons::render(&icons::PANEL_LEFT_CLOSE, 16.0, t.ink_muted)),
            )
    };

    let mut side = col()
        .w(if collapsed { 74.0 } else { 238.0 })
        .h_full()
        .px(if collapsed { 12.0 } else { 14.0 })
        .py(20.0)
        .gap(4.0)
        .fill(t.surface)
        .child(header)
        .child(nav_button_dot(&icons::CHECK_SQUARE, "Payday", Tab::Payday, s.tab == Tab::Payday, false, collapsed, t));

    if s.spending_enabled {
        side = side.child(nav_button_dot(&icons::WALLET, "Spending", Tab::Spending, s.tab == Tab::Spending, false, collapsed, t));
    }

    side = side
        .child(nav_button_dot(&icons::CLOCK, "History", Tab::History, s.tab == Tab::History, false, collapsed, t))
        .child(nav_button_dot(&icons::BOOKMARK, "Defaults", Tab::Defaults, s.tab == Tab::Defaults, false, collapsed, t))
        .child(nav_button_dot(&icons::CALENDAR, "Calendar", Tab::Calendar, s.tab == Tab::Calendar, false, collapsed, t))
        .child(nav_button_dot(&icons::SETTINGS, "Settings", Tab::Settings, s.tab == Tab::Settings, s.updater.available_tag.is_some(), collapsed, t))
        .child(el().key("sidebar-spacer").grow(1.0));

    if s.toby_enabled {
        let mut toby_dock = col().w_full().items_center().gap(6.0).pb(8.0);
        if let Some(msg) = s.toby_bubble {
            toby_dock = toby_dock.child(
                row()
                    .px(10.0)
                    .py(5.0)
                    .radius(999.0)
                    .fill(t.subtle)
                    .border(1.0, t.line)
                    .child(text(msg).font(theme::CHIP_LABEL).color(t.ink)),
            );
        }
        toby_dock = toby_dock.child(
            row()
                .key("toby-companion")
                .size(70.0, 76.0)
                .center()
                .focusable(true)
                .label("Toby companion")
                .on_press(|s: &mut State| {
                    let msg = TOBY_QUIPS[s.toby_quip_idx % TOBY_QUIPS.len()];
                    s.toby_quip_idx = s.toby_quip_idx.wrapping_add(1);
                    s.toby_bubble = Some(msg);
                })
                .child(el().size(70.0, 76.0).pixels(&toby_pixels())),
        );
        side = side.child(toby_dock);
    }

    if collapsed {
        side = side.child(
            row().w_full().pt(4.0).pb(4.0).center().child(
                row()
                    .key("user-sidebar-expand")
                    .size(34.0, 34.0)
                    .center()
                    .radius(9.0)
                    .focusable(true)
                    .label("Expand sidebar")
                    .on_press(|s: &mut State| s.user_sidebar_collapsed = false)
                    .child(icons::render(&icons::PANEL_LEFT_OPEN, 16.0, t.ink_muted)),
            ),
        );
    }

    let display = if s.mode == Mode::Demo {
        "Mika".to_string()
    } else if !s.profile_display_name.text.trim().is_empty() {
        s.profile_display_name.text.trim().to_string()
    } else if !s.profile_username.text.trim().is_empty() {
        s.profile_username.text.trim().to_string()
    } else {
        "Account".to_string()
    };
    let initial = display.chars().next().unwrap_or('U').to_uppercase().to_string();
    let meta = if s.mode == Mode::Demo {
        format!("@demo · v{}", env!("CARGO_PKG_VERSION"))
    } else if s.profile_username.text.trim().is_empty() {
        format!("v{}", env!("CARGO_PKG_VERSION"))
    } else {
        format!("@{} · v{}", s.profile_username.text.trim(), env!("CARGO_PKG_VERSION"))
    };
    let mut account_row = row()
        .w_full()
        .px(if collapsed { 0.0 } else { 6.0 })
        .py(4.0)
        .gap(if collapsed { 0.0 } else { 8.0 })
        .items_center()
        .radius(9.0)
        .focusable(true)
        .label("Open Account settings")
        .on_press(|s: &mut State| {
            s.tab = Tab::Settings;
            s.settings_tab = crate::SettingsTab::Account;
        });
    let avatar = row()
        .size(28.0, 28.0)
        .center()
        .radius(14.0)
        .fill(t.subtle)
        .child(text(initial).font(theme::ENTRY_META).color(t.ink_secondary));
    if collapsed {
        account_row = account_row.center().child(avatar);
    } else {
        account_row = account_row.child(avatar).child(
            col()
                .grow(1.0)
                .child(text(display).font(theme::SMALL_LABEL).color(t.ink))
                .child(text(meta).font(theme::ENTRY_META).color(t.ink_muted)),
        );
    }

    let mut logout_row = row()
        .key("logout-btn")
        .w_full()
        .h(34.0)
        .px(if collapsed { 0.0 } else { 10.0 })
        .gap(if collapsed { 0.0 } else { 8.0 })
        .items_center()
        .radius(10.0)
        .focusable(true)
        .label("Log out")
        .on_press(|s: &mut State| s.logout());
    if collapsed {
        logout_row = logout_row
            .center()
            .child(icons::render(&icons::LOG_OUT, 15.0, t.ink_secondary));
    } else {
        logout_row = logout_row
            .child(icons::render(&icons::LOG_OUT, 15.0, t.ink_secondary))
            .child(text("Log out").font(theme::SMALL_LABEL).color(t.ink_secondary));
    }

    let footer = col()
        .key("sidebar-footer")
        .w_full()
        .pt(10.0)
        .gap(6.0)
        .child(el().w_full().h(1.0).fill(t.line))
        .child(account_row)
        .child(logout_row);
    side = side.child(footer);

    row()
        .h_full()
        .child(side)
        .child(el().w(1.0).h_full().fill(t.line))
}


pub(crate) fn toggle_switch(key: &'static str, label: &'static str, on: bool, t: &KinsenaTheme, on_toggle: impl Fn(&mut State) + 'static) -> El {
    let track = if on { t.ink } else { t.hover };
    let thumb = t.surface;
    let mut inner = row()
        .size(40.0, 24.0)
        .px(2.0)
        .items_center()
        .radius(12.0)
        .fill(track)
        .focusable(true)
        .label(label)
        .on_press(on_toggle);
    if on {
        inner = inner.child(el().grow(1.0));
    }
    inner.key(key).child(el().size(20.0, 20.0).radius(10.0).fill(thumb))
}

