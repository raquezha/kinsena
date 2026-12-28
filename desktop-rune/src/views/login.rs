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
    let field_label_style = rune::tok::TextStyle::new(14.0, 500.0);
    let body_style = rune::tok::TextStyle::new(15.0, 400.0);
    let is_dark = t.canvas.r < 0.5;

    let corner_theme_btn = |key_id: &'static str,
                            pref: ThemePref,
                            ic: &'static rune::Icon,
                            label: &'static str| {
        let active = s.theme_pref == pref;
        row()
            .key(key_id)
            .size(30.0, 30.0)
            .center()
            .radius(8.0)
            .fill(if active {
                t.subtle
            } else {
                Color::srgba_u8(0, 0, 0, 0)
            })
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
            .child(icons::render(ic, 14.0, if active { t.ink } else { t.ink_muted }))
    };

    let github_badge = row()
        .h(30.0)
        .px(6.0)
        .gap(7.0)
        .items_center()
        .radius(8.0)
        .child(icons::render(&icons::GITHUB, 15.0, t.ink_secondary))
        .child(
            text(version_str)
                .font(rune::tok::TextStyle::new(12.0, 500.0))
                .color(t.ink_muted),
        );

    let controls_group = row()
        .gap(4.0)
        .items_center()
        .child(corner_theme_btn("login-theme-light", ThemePref::Light, &icons::SUN, "Light mode"))
        .child(corner_theme_btn("login-theme-dark", ThemePref::Dark, &icons::MOON, "Dark mode"))
        .child(corner_theme_btn("login-theme-system", ThemePref::System, &icons::MONITOR, "System theme"))
        .child(el().w(1.0).h(14.0).fill(t.line))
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
                        .color(t.ink_muted),
                ),
        );

    let form_w = if wide {
        ((window_w * 0.5) - 96.0).clamp(320.0, 420.0)
    } else {
        (window_w - 48.0).clamp(280.0, 420.0)
    };

    let pass_input = text_input(&s.pass_input, theme::INPUT_TEXT);

    let password_field = row()
        .w_full()
        .h(52.0)
        .items_center()
        .radius(8.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(
            pass_input
                .key("pass-input")
                .label("Password")
                .placeholder("Enter your password", t.ink_muted)
                .color(t.ink)
                .grow(1.0)
                .h(50.0)
                .px(16.0)
                .py(14.0)
                .on_edit(|s: &mut State| &mut s.pass_input)
                .on_submit(|s: &mut State, _: &mut Tx| s.start_login()),
        )
        .child(
            row()
                .key("toggle-password-btn")
                .size(40.0, 40.0)
                .center()
                .radius(6.0)
                .focusable(true)
                .label(if s.show_password {
                    "Hide password"
                } else {
                    "Show password"
                })
                .on_press(|s: &mut State| {
                    s.show_password = !s.show_password;
                    let current = s.pass_input.text.clone();
                    s.pass_input = if s.show_password {
                        rune::TextEdit::new(&current)
                    } else {
                        rune::TextEdit::new(&current).secure()
                    };
                })
                .child(icons::render(
                    if s.show_password {
                        &icons::EYE_OFF
                    } else {
                        &icons::EYE
                    },
                    16.0,
                    t.ink_muted,
                )),
        )
        .pr(6.0);

    let mut form = col()
        .w(form_w)
        .gap(24.0)
        .child(
            col()
                .gap(8.0)
                .pb(16.0)
                .child(
                    row()
                        .pb(24.0)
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
                        .font(rune::tok::TextStyle::new(if wide { 32.0 } else { 28.0 }, 700.0))
                        .color(t.ink),
                )
                .child(
                    text("Give every paycheck a plan.")
                        .font(body_style)
                        .color(t.ink_secondary),
                ),
        )
        .child(
            col()
                .gap(8.0)
                .child(text("Username").font(field_label_style).color(t.ink_secondary))
                .child(
                    text_input(&s.user_input, theme::INPUT_TEXT)
                        .key("user-input")
                        .label("Username")
                        .placeholder("Enter your username", t.ink_muted)
                        .color(t.ink)
                        .w_full()
                        .h(52.0)
                        .px(16.0)
                        .py(14.0)
                        .radius(8.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.user_input),
                ),
        )
        .child(
            col()
                .gap(8.0)
                .child(text("Password").font(field_label_style).color(t.ink_secondary))
                .child(password_field),
        );

    if let Some(err) = &s.error {
        form = form.child(error_banner(err.clone(), t));
    } else if !s.status.is_empty() {
        form = form.child(text(s.status.clone()).font(theme::ENTRY_META).color(t.ink_muted));
    }

    let sign_in_btn = row()
        .key("signin-btn")
        .w_full()
        .h(52.0)
        .center()
        .gap(8.0)
        .radius(8.0)
        .fill(t.accent)
        .focusable(true)
        .on_press(|s: &mut State| s.start_login())
        .child(
            text(if s.busy { "Signing in..." } else { "Sign in" })
                .font(rune::tok::TextStyle::new(15.0, 600.0))
                .color(t.accent_ink),
        )
        .child(icons::render(&icons::ARROW_RIGHT, 15.0, t.accent_ink));

    form = form.child(el().pt(8.0).w_full().child(sign_in_btn)).child(
        row()
            .w_full()
            .items_center()
            .gap(24.0)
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
                            .font(rune::tok::TextStyle::new(13.0, 500.0))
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
                        .font(rune::tok::TextStyle::new(13.0, 500.0))
                        .color(t.ink_muted),
                    ),
            ),
    );

    if s.server_settings_open {
        form = form.child(
            col()
                .gap(8.0)
                .child(text("Server address").font(field_label_style).color(t.ink_muted))
                .child(
                    text_input(&s.server_input, theme::INPUT_TEXT)
                        .key("server-input")
                        .label("Server address")
                        .placeholder("https://kinsena.example.com", t.ink_muted)
                        .color(t.ink)
                        .w_full()
                        .h(44.0)
                        .px(14.0)
                        .py(11.0)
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
        let mut art = el().w_full().h_full();
        if let Some(px) = bg_pixels {
            art = art
                .pixels_fit(px, SurfaceFit::Fill)
                .surface_anchor(Align::Start, Align::Center);
        } else {
            art = art.fill(Color::srgba_u8(18, 26, 36, 255));
        }
        let art_layer = if is_dark {
            art.mask_fade_x(0.0, 0.34)
        } else {
            art
        };

        let left_panel = el()
            .w((window_w * 0.5).round())
            .h_full()
            .child(art_layer);

        let right_panel = col()
            .grow(1.0)
            .h_full()
            .child(
                row()
                    .w_full()
                    .px(32.0)
                    .pt(20.0)
                    .items_center()
                    .child(github_badge)
                    .child(el().grow(1.0))
                    .child(controls_group),
            )
            .child(col().grow(1.0).w_full().center().px(48.0).pb(36.0).child(form));

        row()
            .w_full()
            .h_full()
            .fill(t.canvas)
            .child(left_panel)
            .child(right_panel)
    } else {
        let mut art = el().w_full().h_full();
        if let Some(px) = bg_pixels {
            art = art
                .pixels_fit(px, SurfaceFit::Fill)
                .surface_anchor(Align::Start, Align::Center);
        } else {
            art = art.fill(Color::srgba_u8(18, 26, 36, 255));
        }
        let art_layer = if is_dark {
            art.mask_fade_y(0.0, 0.42)
        } else {
            art
        };

        col()
            .w_full()
            .h_full()
            .fill(t.canvas)
            .child(
                row()
                    .w_full()
                    .px(24.0)
                    .pt(14.0)
                    .pb(10.0)
                    .items_center()
                    .child(github_badge)
                    .child(el().grow(1.0))
                    .child(controls_group),
            )
            .child(el().w_full().h(160.0).child(art_layer))
            .child(col().grow(1.0).w_full().center().px(24.0).pb(32.0).child(form))
    }
}
