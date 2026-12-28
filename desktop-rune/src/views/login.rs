use crate::{State, Tab, ThemePref, icons, palettes, theme, KinsenaTheme};
use crate::views::{brand_logo, error_banner};
use rune::{Align, Color, El, ImageCache, Pixels, SurfaceFit, Tx, col, el, row, text, text_input};
use std::sync::{Arc, OnceLock};

const LANDSCAPE_WEBP: &[u8] =
    include_bytes!("../../../web/public/backgrounds/dusk-slate-honey/landscape.webp");

fn login_landscape() -> Option<&'static Pixels> {
    static BG: OnceLock<Option<Pixels>> = OnceLock::new();
    BG.get_or_init(|| {
        let waker: rune::Waker = Arc::new(|| {});
        let cache = ImageCache::new(waker);
        let img = cache.load(LANDSCAPE_WEBP);
        img.wait().ok().map(|_| img.pixels().clone())
    })
    .as_ref()
}

pub(crate) fn view_login(s: &State, t: &KinsenaTheme, window_w: f32) -> El {
    let wide = window_w >= 960.0;
    let active_pal = palettes::palette_by_id(&s.palette_id);
    let version_str = format!("v{}", env!("CARGO_PKG_VERSION"));

    let on_art_ink = Color::srgba_u8(255, 255, 255, 222);
    let on_art_muted = Color::srgba_u8(255, 255, 255, 185);
    let on_art_active = Color::srgba_u8(255, 255, 255, 48);

    let corner_theme_btn = |key_id: &'static str,
                            pref: ThemePref,
                            ic: &'static rune::Icon,
                            label: &'static str,
                            on_art: bool| {
        let active = s.theme_pref == pref;
        let bg = if active {
            if on_art { on_art_active } else { t.subtle }
        } else {
            Color::srgba_u8(0, 0, 0, 0)
        };
        let fg = if active {
            if on_art { on_art_ink } else { t.ink }
        } else if on_art {
            on_art_muted
        } else {
            t.ink_muted
        };
        row()
            .key(key_id)
            .size(30.0, 30.0)
            .center()
            .radius(8.0)
            .fill(bg)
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
            .child(icons::render(ic, 14.0, fg))
    };

    let github_badge = |on_art: bool| {
        row()
            .h(30.0)
            .px(8.0)
            .gap(7.0)
            .items_center()
            .radius(8.0)
            .fill(if on_art {
                Color::srgba_u8(11, 17, 24, 90)
            } else {
                Color::srgba_u8(0, 0, 0, 0)
            })
            .child(
                text("GitHub")
                    .font(rune::tok::TextStyle::new(12.0, 500.0))
                    .color(if on_art { on_art_ink } else { t.ink_secondary }),
            )
            .child(
                text("·")
                    .font(rune::tok::TextStyle::new(12.0, 500.0))
                    .color(if on_art { on_art_muted } else { t.ink_muted }),
            )
            .child(
                text(version_str.clone())
                    .font(rune::tok::TextStyle::new(12.0, 500.0))
                    .color(if on_art { on_art_muted } else { t.ink_muted }),
            )
    };

    let on_art_controls = false;
    let controls_group = row()
        .gap(4.0)
        .items_center()
        .px(if on_art_controls { 4.0 } else { 0.0 })
        .py(if on_art_controls { 2.0 } else { 0.0 })
        .radius(10.0)
        .fill(if on_art_controls {
            Color::srgba_u8(11, 17, 24, 90)
        } else {
            Color::srgba_u8(0, 0, 0, 0)
        })
        .child(corner_theme_btn(
            "login-theme-light",
            ThemePref::Light,
            &icons::SUN,
            "Light mode",
            on_art_controls,
        ))
        .child(corner_theme_btn(
            "login-theme-dark",
            ThemePref::Dark,
            &icons::MOON,
            "Dark mode",
            on_art_controls,
        ))
        .child(corner_theme_btn(
            "login-theme-system",
            ThemePref::System,
            &icons::MONITOR,
            "System theme",
            on_art_controls,
        ))
        .child(el().w(1.0).h(14.0).fill(if on_art_controls {
            Color::srgba_u8(255, 255, 255, 70)
        } else {
            t.line
        }))
        .child(
            row()
                .key("login-palette-next")
                .h(30.0)
                .px(8.0)
                .gap(6.0)
                .items_center()
                .radius(8.0)
                .focusable(true)
                .label("Cycle palette")
                .on_press(|s: &mut State| {
                    let list = palettes::PALETTES;
                    let idx = list.iter().position(|p| p.id == s.palette_id).unwrap_or(0);
                    let next = &list[(idx + 1) % list.len()];
                    s.palette_id = next.id.to_string();
                })
                .child(el().size(10.0, 10.0).radius(5.0).fill(t.accent))
                .child(
                    text(active_pal.name)
                        .font(rune::tok::TextStyle::new(11.5, 500.0))
                        .color(if on_art_controls {
                            on_art_ink
                        } else {
                            t.ink_muted
                        }),
                ),
        );

    let mut form = col()
        .w(360.0)
        .gap(14.0)
        .child(
            col()
                .gap(10.0)
                .pb(10.0)
                .child(
                    row()
                        .items_center()
                        .gap(14.0)
                        .child(brand_logo(52.0, t))
                        .child(
                            text("Kinsena")
                                .font(rune::tok::TextStyle::new(26.0, 700.0))
                                .color(t.ink),
                        ),
                )
                .child(
                    text("Your payday, organized.")
                        .font(rune::tok::TextStyle::new(30.0, 700.0))
                        .color(t.ink),
                )
                .child(
                    text("Sign in to plan where every paycheck goes before it disappears.")
                        .font(theme::ENTRY_META)
                        .color(t.ink_muted),
                ),
        )
        .child(
            col()
                .gap(6.0)
                .child(text("Username").font(theme::FORM_LABEL).color(t.ink_secondary))
                .child(
                    text_input(&s.user_input, theme::INPUT_TEXT)
                        .key("user-input")
                        .label("Username")
                        .placeholder("Enter your username", t.ink_muted)
                        .color(t.ink)
                        .w_full()
                        .h(44.0)
                        .px(14.0)
                        .py(12.0)
                        .radius(8.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.user_input),
                ),
        )
        .child(
            col()
                .gap(6.0)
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
                        .radius(8.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.pass_input)
                        .on_submit(|s: &mut State, _: &mut Tx| s.start_login()),
                ),
        );

    if let Some(err) = &s.error {
        form = form.child(error_banner(err.clone(), t));
    } else if !s.status.is_empty() {
        form = form.child(text(s.status.clone()).font(theme::ENTRY_META).color(t.ink_muted));
    }

    let sign_in_btn = row()
        .key("signin-btn")
        .w_full()
        .h(44.0)
        .center()
        .gap(8.0)
        .radius(8.0)
        .fill(t.accent)
        .focusable(true)
        .on_press(|s: &mut State| s.start_login())
        .child(
            text(if s.busy { "Signing in..." } else { "Sign in" })
                .font(theme::BUTTON_LABEL)
                .color(t.accent_ink),
        )
        .child(icons::render(&icons::ARROW_RIGHT, 15.0, t.accent_ink));

    form = form.child(sign_in_btn).child(
        row()
            .w_full()
            .pt(2.0)
            .items_center()
            .gap(16.0)
            .child(
                row()
                    .key("demo-btn")
                    .focusable(true)
                    .label("Try offline demo")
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
                    .child(
                        text("Try offline demo")
                            .font(rune::tok::TextStyle::new(12.5, 500.0))
                            .color(t.ink_secondary),
                    ),
            )
            .child(el().grow(1.0))
            .child(
                row()
                    .key("server-toggle")
                    .focusable(true)
                    .label("Connection settings")
                    .on_press(|s: &mut State| s.server_settings_open = !s.server_settings_open)
                    .child(
                        text(if s.server_settings_open {
                            "Hide server"
                        } else {
                            "Connection settings"
                        })
                        .font(rune::tok::TextStyle::new(12.5, 500.0))
                        .color(t.ink_muted),
                    ),
            ),
    );

    if s.server_settings_open {
        form = form.child(
            col()
                .gap(6.0)
                .pt(4.0)
                .child(text("Server address").font(theme::FORM_LABEL).color(t.ink_muted))
                .child(
                    text_input(&s.server_input, theme::INPUT_TEXT)
                        .key("server-input")
                        .label("Server address")
                        .placeholder("https://kinsena.example.com", t.ink_muted)
                        .color(t.ink)
                        .w_full()
                        .h(40.0)
                        .px(12.0)
                        .py(10.0)
                        .radius(8.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.server_input),
                ),
        );
    }

    let bg_pixels = login_landscape();

    if wide {
        // Desktop split layout: full-height landscape on the left, clean utility bar + form on the right.
        let mut art = el().w_full().h_full();
        if let Some(px) = bg_pixels {
            art = art
                .pixels_fit(px, SurfaceFit::Fill)
                .surface_anchor(Align::Start, Align::Center);
        } else {
            art = art.fill(Color::srgba_u8(18, 26, 36, 255));
        }

        let left_panel = el()
            .w((window_w * 0.56).round().max(460.0))
            .h_full()
            .child(art.mask_fade_x(0.0, 0.36));

        let right_panel = col()
            .grow(1.0)
            .h_full()
            .child(
                row()
                    .w_full()
                    .px(24.0)
                    .pt(18.0)
                    .items_center()
                    .child(github_badge(false))
                    .child(el().grow(1.0))
                    .child(controls_group),
            )
            .child(col().grow(1.0).w_full().center().px(28.0).pb(36.0).child(form));

        row()
            .w_full()
            .h_full()
            .fill(t.canvas)
            .child(left_panel)
            .child(right_panel)
    } else {
        // Narrow/compact layout: top utility bar, scenic header, then open-canvas form.
        let mut art = el().w_full().h_full();
        if let Some(px) = bg_pixels {
            art = art
                .pixels_fit(px, SurfaceFit::Fill)
                .surface_anchor(Align::Start, Align::Center);
        } else {
            art = art.fill(Color::srgba_u8(18, 26, 36, 255));
        }

        col()
            .w_full()
            .h_full()
            .fill(t.canvas)
            .child(
                row()
                    .w_full()
                    .px(18.0)
                    .pt(14.0)
                    .pb(10.0)
                    .items_center()
                    .child(github_badge(false))
                    .child(el().grow(1.0))
                    .child(controls_group),
            )
            .child(el().w_full().h(200.0).child(art.mask_fade_y(0.0, 0.42)))
            .child(col().grow(1.0).w_full().center().px(24.0).pb(28.0).child(form))
    }
}
