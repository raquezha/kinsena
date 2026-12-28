use crate::{State, Tab, ThemePref, icons, palettes, theme, KinsenaTheme};
use crate::views::{brand_logo, error_banner};
use rune::{El, Tx, col, el, row, text, text_input};

pub(crate) fn view_login(s: &State, t: &KinsenaTheme) -> El {
    let mut card = col()
        .w(384.0)
        .px(28.0)
        .py(28.0)
        .gap(12.0)
        .radius(22.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(
            row()
                .items_center()
                .gap(12.0)
                .pb(6.0)
                .child(brand_logo(40.0, t))
                .child(
                    col()
                        .gap(1.0)
                        .child(text("Kinsena").font(theme::BRAND_WORDMARK).color(t.ink))
                        .child(text("Payday routing checklist").font(theme::ENTRY_META).color(t.ink_muted)),
                ),
        )
        .child(text("Server address").font(theme::FORM_LABEL).color(t.ink_secondary))
        .child(
            text_input(&s.server_input, theme::INPUT_TEXT)
                .key("server-input")
                .label("Server address")
                .placeholder("https://kinsena.example.com", t.ink_muted)
                .color(t.ink)
                .w_full()
                .h(44.0)
                .px(14.0)
                .py(12.0)
                .radius(12.0)
                .fill(t.subtle)
                .border(1.0, t.line)
                .focus_border(t.ink)
                .on_edit(|s: &mut State| &mut s.server_input),
        )
        .child(text("Username").font(theme::FORM_LABEL).color(t.ink_secondary))
        .child(
            text_input(&s.user_input, theme::INPUT_TEXT)
                .key("user-input")
                .label("Username")
                .placeholder("admin", t.ink_muted)
                .color(t.ink)
                .w_full()
                .h(44.0)
                .px(14.0)
                .py(12.0)
                .radius(12.0)
                .fill(t.subtle)
                .border(1.0, t.line)
                .focus_border(t.ink)
                .on_edit(|s: &mut State| &mut s.user_input),
        )
        .child(text("Passphrase").font(theme::FORM_LABEL).color(t.ink_secondary))
        .child(
            text_input(&s.pass_input, theme::INPUT_TEXT)
                .key("pass-input")
                .label("Passphrase")
                .placeholder("Enter your passphrase", t.ink_muted)
                .color(t.ink)
                .w_full()
                .h(44.0)
                .px(14.0)
                .py(12.0)
                .radius(12.0)
                .fill(t.subtle)
                .border(1.0, t.line)
                .focus_border(t.ink)
                .on_edit(|s: &mut State| &mut s.pass_input)
                .on_submit(|s: &mut State, _: &mut Tx| s.start_login()),
        );

    if let Some(err) = &s.error {
        card = card.child(error_banner(err.clone(), t));
    } else if !s.status.is_empty() {
        card = card.child(text(s.status.clone()).font(theme::ENTRY_META).color(t.ink_muted));
    }

    let sign_in_btn = row()
        .key("signin-btn")
        .w_full()
        .h(48.0)
        .center()
        .gap(8.0)
        .radius(24.0)
        .fill(t.cta_bg)
        .focusable(true)
        .on_press(|s: &mut State| s.start_login())
        .child(
            text(if s.busy { "Signing in..." } else { "Sign in" })
                .font(theme::BUTTON_LABEL)
                .color(t.cta_ink),
        )
        .child(icons::render(&icons::ARROW_RIGHT, 16.0, t.cta_ink));

    card = card.child(el().h(4.0)).child(sign_in_btn).child(
        row()
            .key("demo-btn")
            .w_full()
            .h(40.0)
            .center()
            .radius(20.0)
            .fill(t.subtle)
            .focusable(true)
            .on_press(|s: &mut State| {
                let dark = s.dark;
                let pal = s.palette_id.clone();
                let tx = s.tx.clone();
                let waker = s.waker.clone();
                *s = State::default();
                s.dark = dark;
                s.palette_id = pal;
                s.tx = tx;
                s.waker = waker;
                s.tab = Tab::Payday;
            })
            .child(text("Open offline demo (Mika)").font(theme::SMALL_LABEL).color(t.ink_secondary)),
    )
    .child(
        row()
            .w_full()
            .center()
            .child(
                text("Demo data resets when you close the app.")
                    .font(theme::ENTRY_META)
                    .color(t.ink_muted),
            ),
    );

    let active_pal = palettes::palette_by_id(&s.palette_id);
    let version_str = format!("v{}", env!("CARGO_PKG_VERSION"));

    let theme_btn = |key_id: &'static str, pref: ThemePref, ic: &'static rune::Icon, label: &'static str| {
        let active = s.theme_pref == pref;
        row()
            .key(key_id)
            .size(28.0, 28.0)
            .center()
            .radius(14.0)
            .fill(if active { t.cta_bg } else { rune::Color::srgba_u8(0, 0, 0, 0) })
            .focusable(true)
            .label(label)
            .on_press(move |s: &mut State| {
                s.theme_pref = pref;
                if pref == ThemePref::Light {
                    s.dark = false;
                } else if pref == ThemePref::Dark {
                    s.dark = true;
                }
            })
            .child(icons::render(ic, 14.0, if active { t.cta_ink } else { t.ink_muted }))
    };

    let controls = row()
        .gap(4.0)
        .px(5.0)
        .py(4.0)
        .items_center()
        .radius(999.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(theme_btn("login-theme-light", ThemePref::Light, &icons::SUN, "Light mode"))
        .child(theme_btn("login-theme-dark", ThemePref::Dark, &icons::MOON, "Dark mode"))
        .child(theme_btn("login-theme-system", ThemePref::System, &icons::MONITOR, "System theme"))
        .child(el().w(1.0).h(16.0).fill(t.line))
        .child(
            row()
                .key("login-palette-next")
                .h(28.0)
                .px(10.0)
                .gap(6.0)
                .items_center()
                .radius(14.0)
                .focusable(true)
                .label("Cycle palette")
                .on_press(|s: &mut State| {
                    let list = palettes::PALETTES;
                    let idx = list.iter().position(|p| p.id == s.palette_id).unwrap_or(0);
                    let next = &list[(idx + 1) % list.len()];
                    s.palette_id = next.id.to_string();
                })
                .child(el().size(12.0, 12.0).radius(6.0).fill(t.accent).border(1.0, t.line_strong))
                .child(text(active_pal.name).font(rune::tok::TextStyle::new(11.5, 500.0)).color(t.ink_secondary)),
        );

    let footer = col()
        .items_center()
        .gap(8.0)
        .child(controls)
        .child(
            row()
                .gap(8.0)
                .items_center()
                .child(text(version_str).font(theme::ENTRY_META).color(t.ink_muted))
                .child(text("·").font(theme::ENTRY_META).color(t.ink_muted))
                .child(text("Open source").font(theme::ENTRY_META).color(t.ink_muted))
                .child(text("·").font(theme::ENTRY_META).color(t.ink_muted))
                .child(text("github.com/raquezha/kinsena").font(theme::ENTRY_META).color(t.ink_secondary)),
        )
        .child(
            text("Self-hosted. Your data stays on your server.")
                .font(rune::tok::TextStyle::new(10.5, 400.0))
                .color(t.ink_muted),
        );

    col()
        .w_full()
        .h_full()
        .center()
        .gap(16.0)
        .fill(t.canvas)
        .px(28.0)
        .py(28.0)
        .child(card)
        .child(footer)
}

