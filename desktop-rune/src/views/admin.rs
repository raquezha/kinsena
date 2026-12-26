use crate::views::{error_banner, pill_action};
use crate::{AdminTab, KinsenaTheme, State, UserPanel, icons, theme};
use rune::{El, Tx, col, el, row, text, text_input};

fn admin_tab_pill(label: &'static str, target: AdminTab, active: bool, t: &KinsenaTheme) -> El {
    row()
        .key(format!("admin-tab-{label}"))
        .h(34.0)
        .px(16.0)
        .items_center()
        .radius(17.0)
        .fill(if active { t.accent } else { theme::transparent() })
        .focusable(true)
        .on_press(move |s: &mut State| {
            if s.admin_pending {
                return;
            }
            s.close_admin_panel();
            s.admin_current_pw = rune::TextEdit::new("").secure();
            s.admin_new_pw = rune::TextEdit::new("").secure();
            s.admin_tab = target;
        })
        .child(
            text(label)
                .font(theme::CHIP_LABEL)
                .color(if active { t.accent_ink } else { t.ink_secondary }),
        )
}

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
    let tab_bar = row()
        .gap(4.0)
        .px(4.0)
        .py(4.0)
        .radius(22.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(admin_tab_pill(
            "Users",
            AdminTab::Users,
            s.admin_tab == AdminTab::Users,
            t,
        ))
        .child(admin_tab_pill(
            "Security",
            AdminTab::Security,
            s.admin_tab == AdminTab::Security,
            t,
        ))
        .child(admin_tab_pill(
            "Server",
            AdminTab::Server,
            s.admin_tab == AdminTab::Server,
            t,
        ))
        .child(admin_tab_pill(
            "Backups",
            AdminTab::Backups,
            s.admin_tab == AdminTab::Backups,
            t,
        ));

    let mut page = col()
        .w_full()
        .max_w(780.0)
        .gap(16.0)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(10.0)
                .child(icons::render(&icons::SHIELD, 24.0, t.ink))
                .child(text("Admin").font(theme::PAGE_TITLE).color(t.ink))
                .child(el().grow(1.0))
                .child(pill_action("admin-payday", "Payday", false, t, |s| {
                    if s.mode == crate::Mode::Demo {
                        s.tab = crate::Tab::Payday;
                    } else {
                        s.open_owner_workspace();
                    }
                }))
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
        .child(tab_bar);

    if let Some(err) = &s.error {
        page = page.child(error_banner(err.clone(), t));
    }

    match s.admin_tab {
        AdminTab::Users => {
            let mut card = col()
                .w_full()
                .px(20.0)
                .py(18.0)
                .gap(14.0)
                .radius(22.0)
                .fill(t.surface)
                .border(1.0, t.line);
            if s.admin_pending {
                card = card.child(text("Loading…").font(theme::ENTRY_META).color(t.ink_secondary));
            } else if let Some((name, pw)) = &s.admin_rotated_pw {
                card = card
                    .child(
                        text(format!("New password for {name}"))
                            .font(theme::ENTRY_NAME)
                            .color(t.ink),
                    )
                    .child(
                        text("Copy before closing.")
                            .font(theme::ENTRY_META)
                            .color(t.ink_secondary),
                    )
                    .child(text(pw.clone()).font(theme::ENTRY_NAME).color(t.ink).selectable(true))
                    .child(
                        row()
                            .key("copy-password")
                            .h(44.0)
                            .items_center()
                            .focusable(true)
                            .on_press(|s: &mut State, tx: &mut Tx| {
                                if let Some((_, password)) = &s.admin_rotated_pw {
                                    tx.copy(password.clone());
                                }
                            })
                            .child(text("Copy password").font(theme::ENTRY_NAME).color(t.ink)),
                    )
                    .child(pill_action("dismiss", "Done", false, t, State::close_admin_panel));
            } else {
                match s.user_panel {
                    UserPanel::List => {
                        card = card.child(
                            row()
                                .w_full()
                                .items_center()
                                .child(text("Users").font(theme::ENTRY_NAME).color(t.ink))
                                .child(el().grow(1.0))
                                .child(pill_action("add-user", "Add user", true, t, |s| {
                                    s.close_admin_panel();
                                    s.user_panel = UserPanel::Create;
                                })),
                        );
                        if s.admin_users.is_empty() {
                            card = card.child(text("No users yet").font(theme::ENTRY_META).color(t.ink_secondary));
                        }
                        for user in &s.admin_users {
                            let uid = user.id;
                            let role = if user.role == "demo" { "Demo" } else { "Private user" };
                            let status = if user.enabled { "" } else { " · Disabled" };
                            card = card.child(el().w_full().h(1.0).fill(t.line)).child(
                                row()
                                    .w_full()
                                    .key(format!("user-{uid}"))
                                    .py(8.0)
                                    .items_center()
                                    .gap(14.0)
                                    .focusable(true)
                                    .on_press(move |s: &mut State| {
                                        s.close_admin_panel();
                                        s.user_panel = UserPanel::Details(uid);
                                    })
                                    .child(
                                        col()
                                            .grow(1.0)
                                            .gap(4.0)
                                            .child(text(user.username.clone()).font(theme::ENTRY_NAME).color(t.ink))
                                            .child(
                                                text(format!("{role}{status}"))
                                                    .font(theme::ENTRY_META)
                                                    .color(t.ink_secondary),
                                            ),
                                    )
                                    .child(icons::render(&icons::CHEVRON_RIGHT, 18.0, t.ink_secondary)),
                            );
                        }
                        if !s.admin_user_status.is_empty() {
                            card = card.child(
                                text(s.admin_user_status.clone())
                                    .font(theme::ENTRY_META)
                                    .color(t.ink_secondary),
                            );
                        }
                    }
                    UserPanel::Details(id) | UserPanel::Password(id) | UserPanel::Confirm(id, _) => {
                        if let Some(user) = s.admin_users.iter().find(|u| u.id == id) {
                            card = card.child(text(user.username.clone()).font(theme::ENTRY_NAME).color(t.ink));
                            match s.user_panel {
                                UserPanel::Confirm(_, action) => {
                                    card = card
                                        .child(
                                            text(format!("{action} for {}?", user.username))
                                                .font(theme::ENTRY_NAME)
                                                .color(t.ink),
                                        )
                                        .child(
                                            text(if action == "Delete account" {
                                                "Permanent removal signs out all sessions."
                                            } else {
                                                "Current sessions will end."
                                            })
                                            .font(theme::ENTRY_META)
                                            .color(t.ink_secondary),
                                        )
                                        .child(pill_action(
                                            "confirm-user",
                                            "Confirm",
                                            true,
                                            t,
                                            move |s| match action {
                                                "Delete account" => s.delete_admin_user(id),
                                                "Generate password" => s.rotate_admin_user_password(id),
                                                "Disable account" => s.toggle_admin_user_enabled(id),
                                                _ => (),
                                            },
                                        ));
                                }
                                UserPanel::Password(_) => {
                                    card = card
                                        .child(
                                            text_input(&s.admin_new_user_pw, theme::INPUT_TEXT)
                                                .key("set-password")
                                                .label("New password")
                                                .placeholder("At least 16 characters", t.ink_muted)
                                                .w_full()
                                                .h(44.0)
                                                .px(12.0)
                                                .radius(12.0)
                                                .fill(t.subtle)
                                                .color(t.ink)
                                                .on_edit(|s: &mut State| &mut s.admin_new_user_pw),
                                        )
                                        .child(
                                            text("Current sessions will end.")
                                                .font(theme::ENTRY_META)
                                                .color(t.ink_secondary),
                                        )
                                        .child(pill_action("set-password-btn", "Save password", true, t, move |s| {
                                            s.set_user_password(id)
                                        }));
                                }
                                _ => {
                                    let enabled = user.enabled;
                                    card = card
                                        .child(pill_action("set", "Set password", false, t, move |s| {
                                            s.user_panel = UserPanel::Password(id)
                                        }))
                                        .child(pill_action("generate", "Generate password", false, t, move |s| {
                                            s.user_panel = UserPanel::Confirm(id, "Generate password")
                                        }))
                                        .child(pill_action(
                                            "toggle",
                                            if enabled { "Disable account" } else { "Enable account" },
                                            false,
                                            t,
                                            move |s| {
                                                if enabled {
                                                    s.user_panel = UserPanel::Confirm(id, "Disable account");
                                                } else {
                                                    s.toggle_admin_user_enabled(id);
                                                }
                                            },
                                        ))
                                        .child(el().w_full().h(1.0).fill(t.line))
                                        .child(
                                            row()
                                                .key("delete")
                                                .h(44.0)
                                                .items_center()
                                                .focusable(true)
                                                .on_press(move |s: &mut State| {
                                                    s.user_panel = UserPanel::Confirm(id, "Delete account")
                                                })
                                                .child(
                                                    text("Delete account").font(theme::ENTRY_NAME).color(t.danger),
                                                ),
                                        );
                                }
                            }
                        }
                        card = card.child(pill_action(
                            "cancel-user",
                            "Back to users",
                            false,
                            t,
                            State::close_admin_panel,
                        ));
                    }
                    UserPanel::Create => {
                        card = col()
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
                                    .child(text("Add user").font(theme::ENTRY_NAME).color(t.ink))
                                    .child(
                                        text("Use at least 16 characters for the password.")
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
                            .child(toggle_row(
                                "demo-user",
                                "Demo",
                                "Demo data resets at sign-out.",
                                s.new_demo,
                                t,
                                |s| s.new_demo = !s.new_demo,
                            ))
                            .child(
                                row()
                                    .w_full()
                                    .items_center()
                                    .gap(12.0)
                                    .child(pill_action(
                                        "admin-create-user-btn",
                                        "Create user",
                                        true,
                                        t,
                                        State::create_admin_user,
                                    ))
                                    .child(pill_action(
                                        "cancel-create",
                                        "Cancel",
                                        false,
                                        t,
                                        State::close_admin_panel,
                                    )),
                            );
                    }
                }
            }
            page = page.child(card);
        }
        AdminTab::Security => {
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
                        .gap(10.0)
                        .child(pill_action("admin-pw-btn", "Update password", true, t, |s| {
                            s.change_admin_password();
                        }))
                        .child(pill_action(
                            "admin-revoke-btn",
                            if s.confirm_revoke {
                                "Confirm sign out all users"
                            } else {
                                "Sign out all users"
                            },
                            false,
                            t,
                            |s| {
                                if s.confirm_revoke {
                                    s.revoke_all_user_sessions();
                                }
                                s.confirm_revoke = !s.confirm_revoke;
                            },
                        ))
                        .child(el().grow(1.0))
                        .child(
                            text(s.admin_pw_status.clone())
                                .font(theme::ENTRY_META)
                                .color(t.ink_muted),
                        ),
                );
            page = page.child(pw_card);
        }
        AdminTab::Server => {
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
                    "admin-maint-toggle",
                    "Maintenance mode",
                    "Pause changes for regular users while Admin stays available.",
                    s.admin_maintenance_mode,
                    t,
                    |s| s.admin_maintenance_mode = !s.admin_maintenance_mode,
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
            if s.mode == crate::Mode::Demo || s.settings_loaded {
                page = page.child(settings_card);
            } else {
                page = page.child(
                    text("Server settings unavailable")
                        .font(theme::ENTRY_META)
                        .color(t.ink_secondary),
                );
            }
        }
        AdminTab::Backups => {
            let mut backup_card = col()
                .w_full()
                .px(20.0)
                .py(18.0)
                .gap(12.0)
                .radius(22.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .child(
                            col()
                                .grow(1.0)
                                .gap(2.0)
                                .child(text("Database backups").font(theme::ENTRY_NAME).color(t.ink))
                                .child(
                                    text("Pre-migration snapshots are created automatically. Restore with the server CLI flag.")
                                        .font(theme::ENTRY_META)
                                        .color(t.ink_muted),
                                ),
                        )
                        .child(pill_action("admin-backup-btn", "Create backup", true, t, |s| {
                            s.create_admin_backup();
                        })),
                )
                .child(text(s.admin_backup_status.clone()).font(theme::ENTRY_META).color(t.ink_muted));
            for backup in s.admin_backups.iter().take(12) {
                backup_card = backup_card.child(el().w_full().h(1.0).fill(t.line)).child(
                    text(format!("{} · {} KB", backup.filename, backup.size_bytes.div_ceil(1024)))
                        .font(theme::ENTRY_META)
                        .color(t.ink_secondary),
                );
            }
            page = page.child(backup_card);
        }
    }

    col()
        .w_full()
        .h_full()
        .fill(t.canvas)
        .px(28.0)
        .py(24.0)
        .items_center()
        .child(page)
}
