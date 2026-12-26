use crate::{KinsenaTheme, State, icons, theme};
use crate::views::{error_banner, pill_action};
use rune::{El, Tx, col, el, row, text, text_input};

fn toggle_row(
    key: &'static str,
    title: &'static str,
    subtitle: &'static str,
    checked: bool,
    t: &KinsenaTheme,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .key(key)
        .w_full()
        .py(8.0)
        .items_center()
        .gap(12.0)
        .focusable(true)
        .on_press(on_press)
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text(title).font(theme::ENTRY_NAME).color(t.ink))
                .child(text(subtitle).font(theme::ENTRY_META).color(t.ink_muted)),
        )
        .child(
            row()
                .w(44.0)
                .h(24.0)
                .px(3.0)
                .items_center()
                .radius(12.0)
                .fill(if checked { t.accent } else { t.subtle })
                .child(if checked { el().grow(1.0) } else { el() })
                .child(el().size(18.0, 18.0).radius(9.0).fill(t.surface))
                .child(if checked { el() } else { el().grow(1.0) }),
        )
}

pub(crate) fn view_admin(s: &State, t: &KinsenaTheme) -> El {
    let pw_card = col()
        .w_full()
        .px(20.0)
        .py(18.0)
        .gap(12.0)
        .radius(22.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(
            col()
                .gap(2.0)
                .child(text("Change password").font(theme::ENTRY_NAME).color(t.ink))
                .child(
                    text("Updating the admin password signs out other admin sessions.")
                        .font(theme::ENTRY_META)
                        .color(t.ink_muted),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .child(
                    text_input(&s.admin_current_pw, theme::INPUT_TEXT)
                        .key("admin-cur-pw")
                        .label("Current password")
                        .placeholder("Current password", t.ink_muted)
                        .color(t.ink)
                        .grow(1.0)
                        .h(40.0)
                        .px(12.0)
                        .py(10.0)
                        .radius(12.0)
                        .fill(t.subtle)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.admin_current_pw),
                )
                .child(
                    text_input(&s.admin_new_pw, theme::INPUT_TEXT)
                        .key("admin-new-pw")
                        .label("New password")
                        .placeholder("New password (8+ chars)", t.ink_muted)
                        .color(t.ink)
                        .grow(1.0)
                        .h(40.0)
                        .px(12.0)
                        .py(10.0)
                        .radius(12.0)
                        .fill(t.subtle)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.admin_new_pw)
                        .on_submit(|s: &mut State, _: &mut Tx| s.change_admin_password()),
                ),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .child(pill_action("admin-pw-btn", "Update password", true, t, |s| {
                    s.change_admin_password();
                }))
                .child(el().grow(1.0))
                .child(text(s.admin_pw_status.clone()).font(theme::ENTRY_META).color(t.ink_muted)),
        );

    let users_card = col()
        .w_full()
        .px(20.0)
        .py(18.0)
        .gap(12.0)
        .radius(22.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(
            col()
                .gap(2.0)
                .child(text("Users").font(theme::ENTRY_NAME).color(t.ink))
                .child(
                    text("Create private user accounts. Only admin can manage users.")
                        .font(theme::ENTRY_META)
                        .color(t.ink_muted),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .child(
                    text_input(&s.admin_new_user, theme::INPUT_TEXT)
                        .key("admin-new-user")
                        .label("Username")
                        .placeholder("Username", t.ink_muted)
                        .color(t.ink)
                        .grow(1.0)
                        .h(40.0)
                        .px(12.0)
                        .py(10.0)
                        .radius(12.0)
                        .fill(t.subtle)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.admin_new_user),
                )
                .child(
                    text_input(&s.admin_new_user_pw, theme::INPUT_TEXT)
                        .key("admin-new-user-pw")
                        .label("Password")
                        .placeholder("Password (16+ chars)", t.ink_muted)
                        .color(t.ink)
                        .grow(1.0)
                        .h(40.0)
                        .px(12.0)
                        .py(10.0)
                        .radius(12.0)
                        .fill(t.subtle)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.admin_new_user_pw)
                        .on_submit(|s: &mut State, _: &mut Tx| s.create_admin_user()),
                ),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .child(pill_action("admin-create-user-btn", "Create user", true, t, |s| {
                    s.create_admin_user();
                }))
                .child(el().grow(1.0))
                .child(text(s.admin_user_status.clone()).font(theme::ENTRY_META).color(t.ink_muted)),
        );

    let settings_card = col()
        .w_full()
        .px(20.0)
        .py(18.0)
        .gap(12.0)
        .radius(22.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(
            col()
                .gap(2.0)
                .child(text("Server settings").font(theme::ENTRY_NAME).color(t.ink))
                .child(
                    text("Changes apply to this Kinsena server immediately.")
                        .font(theme::ENTRY_META)
                        .color(t.ink_muted),
                ),
        )
        .child(
            text_input(&s.admin_server_name, theme::INPUT_TEXT)
                .key("admin-server-name")
                .label("Server name")
                .placeholder("Kinsena", t.ink_muted)
                .color(t.ink)
                .w_full()
                .h(40.0)
                .px(12.0)
                .py(10.0)
                .radius(12.0)
                .fill(t.subtle)
                .border(1.0, t.line)
                .focus_border(t.accent)
                .on_edit(|s: &mut State| &mut s.admin_server_name)
                .on_submit(|s: &mut State, _: &mut Tx| s.save_server_settings()),
        )
        .child(toggle_row(
            "admin-demo-toggle",
            "Demo access",
            "Allow demo logins with isolated temporary data.",
            s.admin_demo_enabled,
            t,
            |s| s.admin_demo_enabled = !s.admin_demo_enabled,
        ))
        .child(toggle_row(
            "admin-reg-toggle",
            "Open registration",
            "Keep off for private self-hosted servers.",
            s.admin_registration_open,
            t,
            |s| s.admin_registration_open = !s.admin_registration_open,
        ))
        .child(
            row()
                .w_full()
                .items_center()
                .child(pill_action("admin-save-btn", "Save server settings", true, t, |s| {
                    s.save_server_settings();
                }))
                .child(el().grow(1.0))
                .child(text(s.admin_status.clone()).font(theme::ENTRY_META).color(t.ink_muted)),
        );

    let mut page = col()
        .w_full()
        .max_w(760.0)
        .gap(14.0)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(10.0)
                .child(icons::render(&icons::SHIELD, 24.0, t.ink))
                .child(text("Admin").font(theme::PAGE_TITLE).color(t.ink))
                .child(el().grow(1.0))
                .child(
                    row()
                        .key("admin-logout-btn")
                        .h(36.0)
                        .px(14.0)
                        .items_center()
                        .gap(6.0)
                        .radius(18.0)
                        .fill(t.danger_soft)
                        .focusable(true)
                        .on_press(|s: &mut State| s.logout())
                        .child(icons::render(&icons::LOG_OUT, 15.0, t.danger))
                        .child(text("Log out").font(theme::SMALL_LABEL).color(t.danger)),
                ),
        )
        .child(text("Standalone admin console. Manage password, users, and server settings.").font(theme::ENTRY_META).color(t.ink_muted));

    if let Some(err) = &s.error {
        page = page.child(error_banner(err.clone(), t));
    }

    page = page.child(pw_card).child(users_card).child(settings_card);

    col()
        .w_full()
        .h_full()
        .fill(t.canvas)
        .px(28.0)
        .py(24.0)
        .items_center()
        .child(page)
}
