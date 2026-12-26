use crate::views::error_banner;
use crate::{AdminTab, KinsenaTheme, State, UserPanel, icons, theme};
use rune::{El, Tx, col, el, row, text, text_input};

fn admin_action(
    key: &'static str,
    label: &'static str,
    primary: bool,
    t: &KinsenaTheme,
    on_click: impl Fn(&mut State) + 'static,
) -> El {
    let fg = if primary { t.accent_ink } else { t.ink_secondary };
    let mut button = row()
        .key(key)
        .h(44.0)
        .px(20.0)
        .gap(8.0)
        .items_center()
        .radius(22.0)
        .fill(if primary { t.accent } else { t.subtle })
        .focusable(true)
        .on_press(on_click);
    if key == "add-user" {
        button = button.child(icons::render(&icons::PLUS, 18.0, fg));
    }
    button.child(text(label).font(theme::BUTTON_LABEL).color(fg))
}

fn admin_tab(label: &'static str, target: AdminTab, active: bool, t: &KinsenaTheme) -> El {
    col()
        .key(format!("admin-tab-{label}"))
        .h(36.0)
        .w(82.0)
        .items_center()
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
                .font(theme::BUTTON_LABEL)
                .color(if active { t.ink } else { t.ink_secondary }),
        )
        .child(el().grow(1.0))
        .child(
            el().w_full()
                .h(2.0)
                .fill(if active { t.ink } else { theme::transparent() }),
        )
}

fn account_type(label: &'static str, demo: bool, selected: bool, t: &KinsenaTheme) -> El {
    let active = demo == selected;
    row()
        .key(label)
        .grow(1.0)
        .w(0.0)
        .h(44.0)
        .center()
        .radius(12.0)
        .fill(if active { t.surface } else { theme::transparent() })
        .focusable(true)
        .on_press(move |s: &mut State| s.new_demo = demo)
        .child(
            text(label)
                .font(theme::BUTTON_LABEL)
                .color(if active { t.ink } else { t.ink_secondary }),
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
                .gap(6.0)
                .child(text(title).font(theme::ENTRY_NAME).color(t.ink))
                .child(text(subtitle).font(theme::FORM_LABEL).color(t.ink_muted)),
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
        .gap(18.0)
        .child(admin_tab("Users", AdminTab::Users, s.admin_tab == AdminTab::Users, t))
        .child(admin_tab(
            "Security",
            AdminTab::Security,
            s.admin_tab == AdminTab::Security,
            t,
        ))
        .child(admin_tab(
            "Server",
            AdminTab::Server,
            s.admin_tab == AdminTab::Server,
            t,
        ))
        .child(admin_tab(
            "Backups",
            AdminTab::Backups,
            s.admin_tab == AdminTab::Backups,
            t,
        ));

    let mut page = col()
        .w_full()
        .max_w(720.0)
        .gap(28.0)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(10.0)
                .child(icons::render(&icons::SHIELD, 24.0, t.ink))
                .child(text("Admin").font(theme::PAGE_TITLE).color(t.ink))
                .child(el().grow(1.0))
                .child(admin_action("admin-payday", "Payday", false, t, |s| {
                    if s.mode == crate::Mode::Demo {
                        s.tab = crate::Tab::Payday;
                    } else {
                        s.open_owner_workspace();
                    }
                }))
                .child(
                    row()
                        .key("admin-logout-btn")
                        .h(44.0)
                        .px(14.0)
                        .items_center()
                        .gap(6.0)
                        .radius(22.0)
                        .fill(t.surface)
                        .focusable(true)
                        .on_press(|s: &mut State| s.logout())
                        .child(icons::render(&icons::LOG_OUT, 16.0, t.ink_secondary))
                        .child(text("Log out").font(theme::BUTTON_LABEL).color(t.ink_secondary)),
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
                .px(26.0)
                .py(24.0)
                .gap(14.0)
                .radius(22.0)
                .fill(t.surface)
                .border(1.0, t.line);
            if s.admin_pending {
                card = card.child(text("Loading…").font(theme::FORM_LABEL).color(t.ink_secondary));
            } else if let Some((name, pw)) = &s.admin_rotated_pw {
                card = card
                    .child(
                        text(format!("New password for {name}"))
                            .font(theme::ENTRY_NAME)
                            .color(t.ink),
                    )
                    .child(
                        text("Copy before closing.")
                            .font(theme::FORM_LABEL)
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
                    .child(admin_action("dismiss", "Done", false, t, State::close_admin_panel));
            } else {
                match s.user_panel {
                    UserPanel::List => {
                        page = page.child(
                            row()
                                .w_full()
                                .items_center()
                                .child(text("Users").font(theme::ADMIN_HEADING).color(t.ink))
                                .child(el().grow(1.0))
                                .child(admin_action("add-user", "Add user", true, t, |s| {
                                    s.close_admin_panel();
                                    s.user_panel = UserPanel::Create;
                                })),
                        );
                        if s.admin_users.is_empty() {
                            card = card.child(text("No users yet").font(theme::FORM_LABEL).color(t.ink_secondary));
                        }
                        for (index, user) in s.admin_users.iter().enumerate() {
                            let uid = user.id;
                            let role = if user.role == "demo" { "Demo" } else { "Private user" };
                            let status = if user.enabled { "" } else { " · Disabled" };
                            if index > 0 {
                                card = card.child(el().w_full().h(1.0).fill(t.line));
                            }
                            let initial = user.username.chars().next().unwrap_or('?').to_uppercase().to_string();
                            card = card.child(
                                row()
                                    .w_full()
                                    .key(format!("user-{uid}"))
                                    .py(5.0)
                                    .items_center()
                                    .gap(14.0)
                                    .focusable(true)
                                    .on_press(move |s: &mut State| {
                                        s.close_admin_panel();
                                        s.user_panel = UserPanel::Details(uid);
                                    })
                                    .child(
                                        row()
                                            .w(44.0)
                                            .h(44.0)
                                            .center()
                                            .radius(22.0)
                                            .fill(t.subtle)
                                            .child(text(initial).font(theme::ENTRY_NAME).color(t.ink_secondary)),
                                    )
                                    .child(
                                        col()
                                            .grow(1.0)
                                            .gap(5.0)
                                            .child(text(user.username.clone()).font(theme::ENTRY_NAME).color(t.ink))
                                            .child(
                                                text(format!("{role}{status}"))
                                                    .font(theme::FORM_LABEL)
                                                    .color(t.ink_secondary),
                                            ),
                                    )
                                    .child(icons::render(&icons::CHEVRON_RIGHT, 18.0, t.ink_secondary)),
                            );
                        }
                        if !s.admin_user_status.is_empty() {
                            card = card.child(
                                text(s.admin_user_status.clone())
                                    .font(theme::FORM_LABEL)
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
                                            .font(theme::FORM_LABEL)
                                            .color(t.ink_secondary),
                                        )
                                        .child(admin_action(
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
                                                .font(theme::FORM_LABEL)
                                                .color(t.ink_secondary),
                                        )
                                        .child(admin_action(
                                            "set-password-btn",
                                            "Save password",
                                            true,
                                            t,
                                            move |s| s.set_user_password(id),
                                        ));
                                }
                                _ => {
                                    let enabled = user.enabled;
                                    card = card
                                        .child(admin_action("set", "Set password", false, t, move |s| {
                                            s.user_panel = UserPanel::Password(id)
                                        }))
                                        .child(admin_action("generate", "Generate password", false, t, move |s| {
                                            s.user_panel = UserPanel::Confirm(id, "Generate password")
                                        }))
                                        .child(admin_action(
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
                        card = card.child(admin_action(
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
                            .px(26.0)
                            .py(24.0)
                            .gap(22.0)
                            .radius(22.0)
                            .fill(t.surface)
                            .border(1.0, t.line)
                            .child(
                                col()
                                    .gap(6.0)
                                    .child(text("Add user").font(theme::ADMIN_HEADING).color(t.ink)),
                            )
                            .child(
                                col()
                                    .w_full()
                                    .gap(8.0)
                                    .child(text("Username").font(theme::FORM_LABEL).color(t.ink_secondary))
                                    .child(
                                        text_input(&s.admin_new_user, theme::INPUT_TEXT)
                                            .key("admin-new-user")
                                            .label("Username")
                                            .w_full()
                                            .h(48.0)
                                            .px(14.0)
                                            .py(12.0)
                                            .radius(14.0)
                                            .fill(t.subtle)
                                            .color(t.ink)
                                            .focus_border(t.accent)
                                            .on_edit(|s: &mut State| &mut s.admin_new_user),
                                    ),
                            )
                            .child(
                                col()
                                    .w_full()
                                    .gap(8.0)
                                    .child(text("Password").font(theme::FORM_LABEL).color(t.ink_secondary))
                                    .child(
                                        text_input(&s.admin_new_user_pw, theme::INPUT_TEXT)
                                            .key("admin-new-user-pw")
                                            .label("Password")
                                            .placeholder("At least 16 characters", t.ink_muted)
                                            .w_full()
                                            .h(48.0)
                                            .px(14.0)
                                            .py(12.0)
                                            .radius(14.0)
                                            .fill(t.subtle)
                                            .color(t.ink)
                                            .focus_border(t.accent)
                                            .on_edit(|s: &mut State| &mut s.admin_new_user_pw)
                                            .on_submit(|s: &mut State, _: &mut Tx| s.create_admin_user()),
                                    ),
                            )
                            .child(
                                col()
                                    .w_full()
                                    .gap(8.0)
                                    .child(text("Account type").font(theme::FORM_LABEL).color(t.ink_secondary))
                                    .child(
                                        row()
                                            .w_full()
                                            .px(4.0)
                                            .py(4.0)
                                            .radius(16.0)
                                            .fill(t.subtle)
                                            .child(account_type("Private user", false, s.new_demo, t))
                                            .child(account_type("Demo", true, s.new_demo, t)),
                                    ),
                            )
                            .child(
                                row()
                                    .w_full()
                                    .items_center()
                                    .gap(12.0)
                                    .child(admin_action(
                                        "admin-create-user-btn",
                                        "Create user",
                                        true,
                                        t,
                                        State::create_admin_user,
                                    ))
                                    .child(admin_action(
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
                .px(26.0)
                .py(24.0)
                .gap(22.0)
                .radius(22.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(
                    col()
                        .gap(6.0)
                        .child(text("Change password").font(theme::ADMIN_HEADING).color(t.ink))
                        .child(
                            text("Updating the admin password signs out other admin sessions.")
                                .font(theme::FORM_LABEL)
                                .color(t.ink_muted),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .child(
                            col()
                                .grow(1.0)
                                .w(0.0)
                                .gap(8.0)
                                .child(text("Current password").font(theme::FORM_LABEL).color(t.ink_secondary))
                                .child(
                                    text_input(&s.admin_current_pw, theme::INPUT_TEXT)
                                        .key("admin-cur-pw")
                                        .label("Current password")
                                        .color(t.ink)
                                        .w_full()
                                        .h(48.0)
                                        .px(12.0)
                                        .py(10.0)
                                        .radius(12.0)
                                        .fill(t.subtle)
                                        .border(1.0, t.line)
                                        .focus_border(t.accent)
                                        .on_edit(|s: &mut State| &mut s.admin_current_pw),
                                ),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .w(0.0)
                                .gap(8.0)
                                .child(text("New password").font(theme::FORM_LABEL).color(t.ink_secondary))
                                .child(
                                    text_input(&s.admin_new_pw, theme::INPUT_TEXT)
                                        .key("admin-new-pw")
                                        .label("New password")
                                        .placeholder("At least 8 characters", t.ink_muted)
                                        .color(t.ink)
                                        .w_full()
                                        .h(48.0)
                                        .px(12.0)
                                        .py(10.0)
                                        .radius(12.0)
                                        .fill(t.subtle)
                                        .border(1.0, t.line)
                                        .focus_border(t.accent)
                                        .on_edit(|s: &mut State| &mut s.admin_new_pw)
                                        .on_submit(|s: &mut State, _: &mut Tx| s.change_admin_password()),
                                ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(10.0)
                        .child(admin_action("admin-pw-btn", "Update password", true, t, |s| {
                            s.change_admin_password();
                        }))
                        .child(admin_action(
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
                                .font(theme::FORM_LABEL)
                                .color(t.ink_muted),
                        ),
                );
            page = page.child(pw_card);
        }
        AdminTab::Server => {
            let settings_card = col()
                .w_full()
                .px(26.0)
                .py(24.0)
                .gap(22.0)
                .radius(22.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(
                    col()
                        .gap(6.0)
                        .child(text("Server settings").font(theme::ADMIN_HEADING).color(t.ink))
                        .child(
                            text("Changes apply to this Kinsena server immediately.")
                                .font(theme::FORM_LABEL)
                                .color(t.ink_muted),
                        ),
                )
                .child(
                    col()
                        .w_full()
                        .gap(8.0)
                        .child(text("Server name").font(theme::FORM_LABEL).color(t.ink_secondary))
                        .child(
                            text_input(&s.admin_server_name, theme::INPUT_TEXT)
                                .key("admin-server-name")
                                .label("Server name")
                                .placeholder("Kinsena", t.ink_muted)
                                .color(t.ink)
                                .w_full()
                                .h(48.0)
                                .px(12.0)
                                .py(10.0)
                                .radius(12.0)
                                .fill(t.subtle)
                                .border(1.0, t.line)
                                .focus_border(t.accent)
                                .on_edit(|s: &mut State| &mut s.admin_server_name)
                                .on_submit(|s: &mut State, _: &mut Tx| s.save_server_settings()),
                        ),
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
                        .child(admin_action("admin-save-btn", "Save server settings", true, t, |s| {
                            s.save_server_settings();
                        }))
                        .child(el().grow(1.0))
                        .child(text(s.admin_status.clone()).font(theme::FORM_LABEL).color(t.ink_muted)),
                );
            if s.mode == crate::Mode::Demo || s.settings_loaded {
                page = page.child(settings_card);
            } else {
                page = page.child(
                    text("Server settings unavailable")
                        .font(theme::FORM_LABEL)
                        .color(t.ink_secondary),
                );
            }
        }
        AdminTab::Backups => {
            let mut backup_card = col()
                .w_full()
                .px(26.0)
                .py(24.0)
                .gap(22.0)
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
                                .gap(6.0)
                                .child(text("Database backups").font(theme::ADMIN_HEADING).color(t.ink))
                                .child(
                                    text("Pre-migration snapshots are created automatically. Restore with the server CLI flag.")
                                        .font(theme::FORM_LABEL)
                                        .color(t.ink_muted),
                                ),
                        )
                        .child(admin_action("admin-backup-btn", "Create backup", true, t, |s| {
                            s.create_admin_backup();
                        })),
                )
                .child(text(s.admin_backup_status.clone()).font(theme::FORM_LABEL).color(t.ink_muted));
            for backup in s.admin_backups.iter().take(12) {
                backup_card = backup_card.child(el().w_full().h(1.0).fill(t.line)).child(
                    text(format!("{} · {} KB", backup.filename, backup.size_bytes.div_ceil(1024)))
                        .font(theme::FORM_LABEL)
                        .color(t.ink_secondary),
                );
            }
            page = page.child(backup_card);
        }
    }

    col()
        .w_full()
        .h_full()
        .key("admin-scroll")
        .scroll(rune::ScrollSpec { stick_bottom: false })
        .fill(t.canvas)
        .px(28.0)
        .py(24.0)
        .items_center()
        .child(page)
}
