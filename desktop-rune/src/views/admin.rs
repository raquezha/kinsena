use crate::views::{brand_logo, error_banner, settings};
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
        .h(40.0)
        .px(16.0)
        .gap(6.0)
        .items_center()
        .radius(8.0)
        .fill(if primary { t.accent } else { t.surface })
        .border(1.0, if primary { t.accent } else { t.line })
        .focusable(true)
        .on_press(on_click);
    if key == "add-user" {
        button = button.child(icons::render(&icons::PLUS, 15.0, fg));
    }
    button.child(text(label).font(rune::tok::TextStyle::new(13.5, 600.0)).color(fg))
}

fn admin_nav_item(
    icon: &'static rune::Icon,
    label: &'static str,
    target: AdminTab,
    active: bool,
    has_dot: bool,
    collapsed: bool,
    t: &KinsenaTheme,
) -> El {
    let bg = if active { t.subtle } else { theme::transparent() };
    let fg = if active { t.accent } else { t.ink_secondary };
    let font = rune::tok::TextStyle::new(14.0, 500.0);
    let mut icon_el = row().size(20.0, 20.0).center().child(icons::render(icon, 20.0, fg));
    if has_dot {
        let dot_bg = if active { t.subtle } else { t.surface };
        icon_el = row()
            .size(20.0, 20.0)
            .items_start()
            .child(icon_el)
            .child(
                row()
                    .w(0.0)
                    .h(9.0)
                    .items_start()
                    .child(
                        el().size(9.0, 9.0)
                            .radius(4.5)
                            .fill(t.accent)
                            .border(2.0, dot_bg)
                            .ml(-6.0),
                    ),
            );
    }
    let mut item = row()
        .key(format!("admin-tab-{label}"))
        .w_full()
        .h(40.0)
        .px(if collapsed { 0.0 } else { 12.0 })
        .gap(if collapsed { 0.0 } else { 12.0 })
        .items_center()
        .radius(9.0)
        .fill(bg)
        .focusable(true)
        .label(label)
        .on_press(move |s: &mut State| {
            if s.admin_pending {
                return;
            }
            s.close_admin_panel();
            s.admin_current_pw = rune::TextEdit::new("").secure();
            s.admin_new_pw = rune::TextEdit::new("").secure();
            s.admin_tab = target;
        });
    if collapsed {
        item = item.center().child(icon_el);
    } else {
        item = item
            .child(icon_el)
            .child(text(label).font(font).color(fg).grow(1.0));
    }
    item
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
    let raw_user = s.profile_username.text.trim();
    let admin_name = if raw_user.is_empty() { "admin" } else { raw_user };
    let admin_handle = format!("@{admin_name}");
    let admin_initial = admin_name
        .chars()
        .next()
        .unwrap_or('A')
        .to_uppercase()
        .to_string();

    let active_label = match s.admin_tab {
        AdminTab::Users => "Users",
        AdminTab::Security => "Security",
        AdminTab::Server => "Server",
        AdminTab::Backups => "Backups",
        AdminTab::Settings => "Settings",
    };

    let has_update = s.updater.available_tag.is_some();
    let update_ver_label = s
        .updater.available_tag
        .as_deref()
        .map(|tag| tag.to_string())
        .unwrap_or_default();

    let collapsed = s.admin_sidebar_collapsed;
    let sidebar_w = if collapsed { 74.0 } else { 232.0 };
    let header_row = if collapsed {
        row()
            .w_full()
            .h(56.0)
            .center()
            .child(brand_logo(26.0, t))
    } else {
        row()
            .w_full()
            .h(56.0)
            .px(16.0)
            .items_center()
            .gap(10.0)
            .child(brand_logo(26.0, t))
            .child(
                text("Kinsena")
                    .font(rune::tok::TextStyle::new(16.0, 700.0))
                    .color(t.ink)
                    .grow(1.0),
            )
            .child(
                row()
                    .key("admin-sidebar-collapse")
                    .size(28.0, 28.0)
                    .center()
                    .radius(8.0)
                    .focusable(true)
                    .label("Collapse sidebar")
                    .on_press(|s: &mut State| s.admin_sidebar_collapsed = true)
                    .child(icons::render(&icons::PANEL_LEFT_CLOSE, 16.0, t.ink_muted)),
            )
    };

    let mut sidebar_col = col()
        .w(sidebar_w)
        .h_full()
        .fill(t.surface)
        .child(header_row)
        .child(el().w_full().h(1.0).fill(t.line))
        .child(
            col()
                .w_full()
                .px(12.0)
                .py(12.0)
                .gap(4.0)
                .child(admin_nav_item(&icons::USERS, "Users", AdminTab::Users, s.admin_tab == AdminTab::Users, false, collapsed, t))
                .child(admin_nav_item(&icons::SHIELD, "Security", AdminTab::Security, s.admin_tab == AdminTab::Security, false, collapsed, t))
                .child(admin_nav_item(&icons::SERVER, "Server", AdminTab::Server, s.admin_tab == AdminTab::Server, false, collapsed, t))
                .child(admin_nav_item(&icons::DATABASE, "Backups", AdminTab::Backups, s.admin_tab == AdminTab::Backups, false, collapsed, t))
                .child(admin_nav_item(&icons::SETTINGS, "Settings", AdminTab::Settings, s.admin_tab == AdminTab::Settings, has_update, collapsed, t)),
        )
        .child(el().grow(1.0));

    if collapsed {
        sidebar_col = sidebar_col.child(
            row().w_full().pb(8.0).center().child(
                row()
                    .key("admin-sidebar-expand")
                    .size(34.0, 34.0)
                    .center()
                    .radius(9.0)
                    .focusable(true)
                    .label("Expand sidebar")
                    .on_press(|s: &mut State| s.admin_sidebar_collapsed = false)
                    .child(icons::render(&icons::PANEL_LEFT_OPEN, 16.0, t.ink_muted)),
            ),
        );
    }

    let mut avatar_widget = row()
        .size(32.0, 32.0)
        .center()
        .radius(16.0)
        .fill(t.subtle)
        .child(text(admin_initial).font(rune::tok::TextStyle::new(12.0, 600.0)).color(t.ink_secondary));

    if has_update {
        avatar_widget = row()
            .size(32.0, 32.0)
            .items_end()
            .child(avatar_widget)
            .child(
                row()
                    .w(0.0)
                    .h(10.0)
                    .items_end()
                    .child(
                        el().size(10.0, 10.0)
                            .radius(5.0)
                            .fill(t.accent)
                            .border(2.0, t.surface)
                            .ml(-9.0),
                    ),
            );
    }

    let mut account_btn = row()
        .key("admin-account-settings-btn")
        .w_full()
        .px(if collapsed { 0.0 } else { 10.0 })
        .py(8.0)
        .gap(if collapsed { 0.0 } else { 10.0 })
        .items_center()
        .radius(10.0)
        .focusable(true)
        .label(if has_update { "Open Settings, update available" } else { "Open Settings" })
        .on_press(|s: &mut State| {
            if s.admin_pending {
                return;
            }
            s.close_admin_panel();
            s.admin_tab = AdminTab::Settings;
        });
    if collapsed {
        account_btn = account_btn.center().child(avatar_widget);
    } else {
        account_btn = account_btn.child(avatar_widget).child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text("Admin").font(rune::tok::TextStyle::new(13.5, 500.0)).color(t.ink))
                .child(text(admin_handle).font(rune::tok::TextStyle::new(12.0, 400.0)).color(t.ink_muted)),
        );
    }

    sidebar_col = sidebar_col
        .child(el().w_full().h(1.0).fill(t.line))
        .child(
            col()
                .w_full()
                .px(12.0)
                .py(12.0)
                .child(account_btn),
        );

    let sidebar = row()
        .h_full()
        .child(sidebar_col)
        .child(el().w(1.0).h_full().fill(t.line));

    let top_bar_inner = row()
        .w_full()
        .max_w(720.0)
        .items_center()
        .gap(6.0)
        .child(text("Admin").font(theme::SMALL_LABEL).color(t.ink_muted))
        .child(text("/").font(theme::SMALL_LABEL).color(t.ink_muted))
        .child(text(active_label).font(theme::SMALL_LABEL).color(t.ink))
        .child(el().grow(1.0));

    let top_bar = col()
        .w_full()
        .child(row().w_full().h(56.0).px(32.0).center().child(top_bar_inner))
        .child(el().w_full().h(1.0).fill(t.line));

    let mut page = col().w_full().max_w(720.0).gap(24.0);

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
                    UserPanel::List | UserPanel::Create => {
                        let visible: Vec<_> = s
                            .admin_users
                            .iter()
                            .filter(|u| u.role != "demo")
                            .collect();
                        let total = visible.len();
                        let q = s.admin_user_search.text.trim().to_lowercase();
                        let has_search = !q.is_empty();
                        let filtered: Vec<_> = visible
                            .into_iter()
                            .filter(|u| {
                                if s.admin_role_filter != "all" && u.role != s.admin_role_filter {
                                    return false;
                                }
                                if has_search && !u.username.to_lowercase().contains(&q) {
                                    return false;
                                }
                                true
                            })
                            .collect();
                        let subtitle = "Manage accounts on this server.";
                        page = page.child(
                            row()
                                .w_full()
                                .items_center()
                                .gap(16.0)
                                .child(
                                    col()
                                        .grow(1.0)
                                        .gap(6.0)
                                        .child(
                                            row()
                                                .items_center()
                                                .gap(10.0)
                                                .child(text("Users").font(rune::tok::TextStyle::new(32.0, 700.0)).color(t.ink))
                                                .child(
                                                    row()
                                                        .h(24.0)
                                                        .px(8.0)
                                                        .center()
                                                        .radius(12.0)
                                                        .fill(t.subtle)
                                                        .child(
                                                            text(total.to_string())
                                                                .font(rune::tok::TextStyle::new(12.0, 600.0))
                                                                .color(t.ink_secondary),
                                                        ),
                                                ),
                                        )
                                        .child(text(subtitle).font(rune::tok::TextStyle::new(14.0, 400.0)).color(t.ink_muted)),
                                )
                                .child(
                                    row()
                                        .items_center()
                                        .gap(12.0)
                                        .child(
                                            row()
                                                .w(248.0)
                                                .h(40.0)
                                                .px(12.0)
                                                .gap(8.0)
                                                .items_center()
                                                .radius(8.0)
                                                .fill(t.surface)
                                                .border(1.0, t.line)
                                                .child(icons::render(&icons::SEARCH, 15.0, t.ink_muted))
                                                .child(
                                                    text_input(&s.admin_user_search, theme::INPUT_TEXT)
                                                        .key("admin-user-search")
                                                        .label("Search users")
                                                        .placeholder("Search users...", t.ink_muted)
                                                        .color(t.ink)
                                                        .grow(1.0)
                                                        .on_edit(|s: &mut State| &mut s.admin_user_search),
                                                ),
                                        )
                                        .child(admin_action("add-user", "Add user", true, t, |s| {
                                            s.close_admin_panel();
                                            s.user_panel = UserPanel::Create;
                                        })),
                                ),
                        );
                        card = col()
                            .w_full()
                            .radius(12.0)
                            .clip_rounded(12.0)
                            .fill(t.surface)
                            .border(1.0, t.line);
                        if filtered.is_empty() {
                            card = card.child(
                                row()
                                    .w_full()
                                    .px(20.0)
                                    .py(24.0)
                                    .child(
                                        text(if total == 0 {
                                            "No user accounts yet."
                                        } else {
                                            "No matching accounts."
                                        })
                                        .font(rune::tok::TextStyle::new(14.0, 400.0))
                                        .color(t.ink_muted),
                                    ),
                            );
                        } else {
                            card = card.child(
                                row()
                                    .w_full()
                                    .h(44.0)
                                    .px(20.0)
                                    .items_center()
                                    .fill(t.subtle)
                                    .child(text("Username").font(rune::tok::TextStyle::new(13.0, 500.0)).color(t.ink_secondary).grow(1.0))
                                    .child(text("Status").font(rune::tok::TextStyle::new(13.0, 500.0)).color(t.ink_secondary).w(140.0))
                                    .child(row().w(72.0).child(el().grow(1.0)).child(text("Actions").font(rune::tok::TextStyle::new(13.0, 500.0)).color(t.ink_secondary))),
                            );
                            for user in &filtered {
                                let uid = user.id;
                                let status_text = if user.banned {
                                    "Banned"
                                } else if user.enabled {
                                    "Active"
                                } else {
                                    "Disabled"
                                };
                                let dot_color = if user.banned {
                                    t.danger
                                } else if user.enabled {
                                    t.positive
                                } else {
                                    t.ink_muted
                                };
                                let initial = user.username.chars().next().unwrap_or('?').to_uppercase().to_string();
                                card = card.child(el().w_full().h(1.0).fill(t.line)).child(
                                    row()
                                        .w_full()
                                        .h(64.0)
                                        .key(format!("user-{uid}"))
                                        .px(20.0)
                                        .items_center()
                                        .focusable(true)
                                        .on_press(move |s: &mut State| {
                                            s.close_admin_panel();
                                            s.user_panel = UserPanel::Details(uid);
                                        })
                                        .child(
                                            row()
                                                .grow(1.0)
                                                .gap(12.0)
                                                .items_center()
                                                .child(
                                                    row()
                                                        .size(32.0, 32.0)
                                                        .center()
                                                        .radius(16.0)
                                                        .fill(t.subtle)
                                                        .child(text(initial).font(rune::tok::TextStyle::new(12.0, 600.0)).color(t.ink_secondary)),
                                                )
                                                .child(
                                                    text(user.username.clone())
                                                        .font(rune::tok::TextStyle::new(14.5, 500.0))
                                                        .color(t.ink),
                                                ),
                                        )
                                        .child(
                                            row()
                                                .w(140.0)
                                                .gap(8.0)
                                                .items_center()
                                                .child(el().size(8.0, 8.0).radius(4.0).fill(dot_color))
                                                .child(text(status_text).font(rune::tok::TextStyle::new(13.5, 400.0)).color(t.ink_secondary)),
                                        )
                                        .child(
                                            row()
                                                .w(72.0)
                                                .items_center()
                                                .child(el().grow(1.0))
                                                .child(icons::render(&icons::MORE_HORIZONTAL, 17.0, t.ink_muted)),
                                        ),
                                );
                            }
                            if has_search {
                                card = card.child(el().w_full().h(1.0).fill(t.line)).child(
                                    row()
                                        .w_full()
                                        .px(20.0)
                                        .py(10.0)
                                        .child(
                                            text(format!("Showing {} of {} users", filtered.len(), total))
                                                .font(rune::tok::TextStyle::new(12.5, 400.0))
                                                .color(t.ink_muted),
                                        ),
                                );
                            }
                        }
                        if !s.admin_user_status.is_empty() {
                            card = card.child(
                                row()
                                    .px(20.0)
                                    .py(10.0)
                                    .child(
                                        text(s.admin_user_status.clone())
                                            .font(theme::FORM_LABEL)
                                            .color(t.ink_secondary),
                                    ),
                            );
                        }
                    }
                    UserPanel::Details(id) | UserPanel::Confirm(id, _) => {
                        if let Some(user) = s.admin_users.iter().find(|u| u.id == id) {
                            card = card.child(text(user.username.clone()).font(theme::ENTRY_NAME).color(t.ink));
                            if user.banned && !user.ban_reason.is_empty() {
                                card = card.child(
                                    text(format!("Ban reason: {}", user.ban_reason))
                                        .font(theme::ENTRY_META)
                                        .color(t.danger),
                                );
                            }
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
                                                "Ban account" => s.toggle_admin_user_banned(id),
                                                _ => (),
                                            },
                                        ));
                                }
                                _ => {
                                    let enabled = user.enabled;
                                    let banned = user.banned;
                                    card = card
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
                                        .child(admin_action(
                                            "ban",
                                            if banned { "Unban account" } else { "Ban account" },
                                            false,
                                            t,
                                            move |s| {
                                                if banned {
                                                    s.toggle_admin_user_banned(id);
                                                } else {
                                                    s.user_panel = UserPanel::Confirm(id, "Ban account");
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
                }
            }
            page = page.child(card);
        }
        AdminTab::Security => {
            let section_label = |label: &'static str| {
                text(label)
                    .font(rune::tok::TextStyle::new(11.0, 600.0))
                    .color(t.ink_muted)
            };

            let auth_card = col()
                .w_full()
                .gap(10.0)
                .child(section_label("AUTHENTICATION"))
                .child(
                    col()
                        .w_full()
                        .radius(14.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .child(
                            row()
                                .w_full()
                                .px(20.0)
                                .py(16.0)
                                .items_center()
                                .gap(16.0)
                                .child(
                                    col()
                                        .grow(1.0)
                                        .gap(3.0)
                                        .child(
                                            text("Admin password")
                                                .font(rune::tok::TextStyle::new(14.5, 500.0))
                                                .color(t.ink),
                                        )
                                        .child(
                                            text("Manage your administrator credentials.")
                                                .font(theme::ENTRY_META)
                                                .color(t.ink_muted),
                                        ),
                                )
                                .child(admin_action("sec-change-pw", "Change", false, t, |s| {
                                    s.admin_current_pw = rune::TextEdit::new("").secure();
                                    s.admin_new_pw = rune::TextEdit::new("").secure();
                                    s.security_sheet = Some(crate::SecuritySheet::Password);
                                })),
                        ),
                );

            let mgmt_card = col()
                .w_full()
                .gap(10.0)
                .child(section_label("SESSION MANAGEMENT"))
                .child(
                    col()
                        .w_full()
                        .radius(14.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .child(
                            row()
                                .w_full()
                                .px(20.0)
                                .py(16.0)
                                .items_center()
                                .gap(16.0)
                                .child(
                                    col()
                                        .grow(1.0)
                                        .gap(3.0)
                                        .child(
                                            text("Revoke all user sessions")
                                                .font(rune::tok::TextStyle::new(14.5, 500.0))
                                                .color(t.ink),
                                        )
                                        .child(
                                            text("Sign out all regular and demo users. Your admin session stays active.")
                                                .font(theme::ENTRY_META)
                                                .color(t.ink_muted),
                                        ),
                                )
                                .child(
                                    row()
                                        .key("sec-revoke-open")
                                        .h(36.0)
                                        .px(14.0)
                                        .center()
                                        .radius(8.0)
                                        .fill(t.danger_soft)
                                        .focusable(true)
                                        .on_press(|s: &mut State| {
                                            s.security_sheet = Some(crate::SecuritySheet::RevokeConfirm);
                                        })
                                        .child(
                                            text("Sign out all")
                                                .font(rune::tok::TextStyle::new(13.0, 600.0))
                                                .color(t.danger),
                                        ),
                                ),
                        ),
                );

            page = page
                .child(
                    col()
                        .gap(4.0)
                        .child(text("Security").font(theme::PAGE_TITLE).color(t.ink))
                        .child(
                            text("Manage authentication and session policies.")
                                .font(theme::ENTRY_META)
                                .color(t.ink_muted),
                        ),
                )
                .child(auth_card)
                .child(mgmt_card);

            if !s.admin_pw_status.is_empty() {
                page = page.child(
                    text(s.admin_pw_status.clone())
                        .font(theme::FORM_LABEL)
                        .color(t.ink_secondary),
                );
            }

            if s.security_sheet == Some(crate::SecuritySheet::Password) {
                let sheet = col()
                    .w_full()
                    .px(22.0)
                    .py(20.0)
                    .gap(16.0)
                    .radius(14.0)
                    .fill(t.surface)
                    .border(1.0, t.accent)
                    .child(
                        col()
                            .gap(4.0)
                            .child(text("Admin password").font(theme::ADMIN_HEADING).color(t.ink))
                            .child(
                                text("Updating the admin password signs out other admin sessions.")
                                    .font(theme::ENTRY_META)
                                    .color(t.ink_muted),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(12.0)
                            .child(
                                col()
                                    .grow(1.0)
                                    .w(0.0)
                                    .gap(6.0)
                                    .child(text("Current password").font(theme::FORM_LABEL).color(t.ink_secondary))
                                    .child(
                                        text_input(&s.admin_current_pw, theme::INPUT_TEXT)
                                            .key("admin-cur-pw")
                                            .label("Current password")
                                            .color(t.ink)
                                            .w_full()
                                            .h(44.0)
                                            .px(12.0)
                                            .py(10.0)
                                            .radius(8.0)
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
                                    .gap(6.0)
                                    .child(text("New password").font(theme::FORM_LABEL).color(t.ink_secondary))
                                    .child(
                                        text_input(&s.admin_new_pw, theme::INPUT_TEXT)
                                            .key("admin-new-pw")
                                            .label("New password")
                                            .placeholder("At least 8 characters", t.ink_muted)
                                            .color(t.ink)
                                            .w_full()
                                            .h(44.0)
                                            .px(12.0)
                                            .py(10.0)
                                            .radius(8.0)
                                            .fill(t.subtle)
                                            .border(1.0, t.line)
                                            .focus_border(t.accent)
                                            .on_edit(|s: &mut State| &mut s.admin_new_pw)
                                            .on_submit(|s: &mut State, _: &mut Tx| {
                                                s.change_admin_password();
                                                s.security_sheet = None;
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(10.0)
                            .child(el().grow(1.0))
                            .child(admin_action("sec-pw-cancel", "Cancel", false, t, |s| {
                                s.security_sheet = None;
                            }))
                            .child(admin_action("admin-pw-btn", "Save changes", true, t, |s| {
                                s.change_admin_password();
                                s.security_sheet = None;
                            })),
                    );
                page = page.child(sheet);
            } else if s.security_sheet == Some(crate::SecuritySheet::RevokeConfirm) {
                let confirm = col()
                    .w_full()
                    .px(22.0)
                    .py(20.0)
                    .gap(14.0)
                    .radius(14.0)
                    .fill(t.surface)
                    .border(1.0, t.danger)
                    .child(
                        col()
                            .gap(4.0)
                            .child(text("Sign out all users?").font(theme::ADMIN_HEADING).color(t.ink))
                            .child(
                                text("All regular and demo users will be signed out of their active sessions and will need to sign in again. Your current admin session stays active. This action cannot be undone.")
                                    .font(theme::ENTRY_META)
                                    .color(t.ink_muted),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(10.0)
                            .child(el().grow(1.0))
                            .child(admin_action("sec-revoke-cancel", "Cancel", false, t, |s| {
                                s.security_sheet = None;
                            }))
                            .child(
                                row()
                                    .key("admin-revoke-btn")
                                    .h(38.0)
                                    .px(16.0)
                                    .center()
                                    .radius(8.0)
                                    .fill(t.danger)
                                    .focusable(true)
                                    .on_press(|s: &mut State| {
                                        s.revoke_all_user_sessions();
                                        s.security_sheet = None;
                                    })
                                    .child(
                                        text("Sign out all users")
                                            .font(rune::tok::TextStyle::new(13.0, 600.0))
                                            .color(t.canvas),
                                    ),
                            ),
                    );
                page = page.child(confirm);
            }
        }
        AdminTab::Server => {
            page = page.child(
                col()
                    .gap(4.0)
                    .child(text("Server").font(theme::PAGE_TITLE).color(t.ink))
                    .child(
                        text("Manage this Kinsena server.")
                            .font(theme::ENTRY_META)
                            .color(t.ink_muted),
                    ),
            );
            if s.mode == crate::Mode::Demo || s.settings_loaded {
                if s.admin_maintenance_mode {
                    page = page.child(
                        row()
                            .w_full()
                            .px(18.0)
                            .py(12.0)
                            .radius(10.0)
                            .fill(t.warning_soft)
                            .border(1.0, t.line)
                            .child(
                                text("Maintenance mode is active. Regular accounts are read-only while Admin stays available.")
                                    .font(theme::FORM_LABEL)
                                    .color(t.ink),
                            ),
                    );
                }

                let section_label = |label: &'static str| {
                    text(label)
                        .font(rune::tok::TextStyle::new(11.0, 600.0))
                        .color(t.ink_muted)
                };

                let general_card = col()
                    .w_full()
                    .gap(10.0)
                    .child(section_label("GENERAL"))
                    .child(
                        col()
                            .w_full()
                            .radius(14.0)
                            .fill(t.surface)
                            .border(1.0, t.line)
                            .child(
                                row()
                                    .key("server-name-row")
                                    .w_full()
                                    .px(20.0)
                                    .py(16.0)
                                    .items_center()
                                    .gap(16.0)
                                    .focusable(true)
                                    .on_press(|s: &mut State| {
                                        s.server_name_sheet = !s.server_name_sheet;
                                    })
                                    .child(
                                        col()
                                            .grow(1.0)
                                            .gap(3.0)
                                            .child(
                                                text("Server name")
                                                    .font(rune::tok::TextStyle::new(14.5, 500.0))
                                                    .color(t.ink),
                                            )
                                            .child(
                                                text("Display name of this server.")
                                                    .font(theme::ENTRY_META)
                                                    .color(t.ink_muted),
                                            ),
                                    )
                                    .child(
                                        text(s.admin_server_name.text.clone())
                                            .font(rune::tok::TextStyle::new(13.5, 500.0))
                                            .color(t.ink_secondary),
                                    )
                                    .child(icons::render(&icons::CHEVRON_RIGHT, 15.0, t.ink_muted)),
                            ),
                    );

                let access_card = col()
                    .w_full()
                    .gap(10.0)
                    .child(section_label("ACCESS"))
                    .child(
                        col()
                            .w_full()
                            .radius(14.0)
                            .fill(t.surface)
                            .border(1.0, t.line)
                            .child(el().w_full().px(20.0).py(12.0).child(toggle_row(
                                "admin-demo-toggle",
                                "Demo access",
                                "Allow demo logins with isolated temporary data.",
                                s.admin_demo_enabled,
                                t,
                                |s| {
                                    s.admin_demo_enabled = !s.admin_demo_enabled;
                                    s.save_server_settings();
                                },
                            )))
                            .child(el().w_full().h(1.0).fill(t.line))
                            .child(el().w_full().px(20.0).py(12.0).child(toggle_row(
                                "admin-maint-toggle",
                                "Maintenance mode",
                                "Pause changes for regular users.",
                                s.admin_maintenance_mode,
                                t,
                                |s| {
                                    s.admin_maintenance_mode = !s.admin_maintenance_mode;
                                    s.save_server_settings();
                                },
                            ))),
                    );

                page = page.child(general_card).child(access_card);

                if !s.admin_status.is_empty() {
                    page = page.child(
                        text(s.admin_status.clone())
                            .font(theme::FORM_LABEL)
                            .color(t.ink_secondary),
                    );
                }

                if s.server_name_sheet {
                    let sheet = col()
                        .w_full()
                        .px(22.0)
                        .py(20.0)
                        .gap(16.0)
                        .radius(14.0)
                        .fill(t.surface)
                        .border(1.0, t.accent)
                        .child(
                            col()
                                .gap(4.0)
                                .child(text("Server name").font(theme::ADMIN_HEADING).color(t.ink))
                                .child(
                                    text("Shown on the sign-in screen and header.")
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
                                .h(44.0)
                                .px(14.0)
                                .py(10.0)
                                .radius(8.0)
                                .fill(t.subtle)
                                .border(1.0, t.line)
                                .focus_border(t.accent)
                                .on_edit(|s: &mut State| &mut s.admin_server_name)
                                .on_submit(|s: &mut State, _: &mut Tx| {
                                    s.save_server_settings();
                                    s.server_name_sheet = false;
                                }),
                        )
                        .child(
                            row()
                                .w_full()
                                .gap(10.0)
                                .child(el().grow(1.0))
                                .child(admin_action("server-name-cancel", "Cancel", false, t, |s| {
                                    s.server_name_sheet = false;
                                }))
                                .child(admin_action("admin-save-btn", "Save changes", true, t, |s| {
                                    s.save_server_settings();
                                    s.server_name_sheet = false;
                                })),
                        );
                    page = page.child(sheet);
                }
            } else {
                page = page.child(
                    text("Server settings unavailable")
                        .font(theme::FORM_LABEL)
                        .color(t.ink_secondary),
                );
            }
        }
        AdminTab::Backups => {
            let classify = |name: &str| -> (String, &'static str) {
                if name.contains(".manual-") {
                    ("Manual backup".to_string(), "Manual")
                } else if name.contains("-pre-move-") {
                    ("Pre-move snapshot".to_string(), "Pre-move")
                } else if let Some(rest) = name.split(".pre-v").nth(1) {
                    if let Some((from, after)) = rest.split_once("-to-v") {
                        let to = after.split('-').next().unwrap_or("");
                        if !from.is_empty() && !to.is_empty() {
                            return (format!("Schema v{from} to v{to}"), "Migration");
                        }
                    }
                    ("Schema migration".to_string(), "Migration")
                } else {
                    ("Database snapshot".to_string(), "Snapshot")
                }
            };

            page = page
                .child(
                    row()
                        .w_full()
                        .items_end()
                        .gap(12.0)
                        .child(
                            col()
                                .gap(4.0)
                                .child(text("Backups").font(theme::PAGE_TITLE).color(t.ink))
                                .child(
                                    text("Manage database snapshots.")
                                        .font(theme::ENTRY_META)
                                        .color(t.ink_muted),
                                ),
                        )
                        .child(el().grow(1.0))
                        .child(admin_action("admin-backup-btn", "Create backup", true, t, |s| {
                            s.create_admin_backup();
                        })),
                )
                .child(
                    row()
                        .w_full()
                        .px(16.0)
                        .py(14.0)
                        .gap(12.0)
                        .items_center()
                        .radius(12.0)
                        .fill(t.warning_soft)
                        .border(1.0, t.line)
                        .child(
                            col()
                                .gap(2.0)
                                .child(
                                    text("Backup coverage")
                                        .font(rune::tok::TextStyle::new(13.5, 600.0))
                                        .color(t.ink),
                                )
                                .child(
                                    text("Snapshots cover the main database only. Private user workspaces are not included.")
                                        .font(theme::ENTRY_META)
                                        .color(t.ink_secondary),
                                ),
                        ),
                );

            if !s.admin_backup_status.is_empty() {
                page = page.child(
                    text(s.admin_backup_status.clone())
                        .font(theme::FORM_LABEL)
                        .color(t.ink_secondary),
                );
            }

            let count = s.admin_backups.len();
            let count_label = if count == 1 {
                "1 backup".to_string()
            } else {
                format!("{count} backups")
            };

            let mut table = col()
                .w_full()
                .radius(12.0)
                .clip_rounded(12.0)
                .fill(t.surface)
                .border(1.0, t.line);

            if s.admin_backups.is_empty() {
                table = table.child(
                    row().w_full().px(20.0).py(24.0).child(
                        text("No backups saved yet.")
                            .font(theme::FORM_LABEL)
                            .color(t.ink_muted),
                    ),
                );
            } else {
                table = table.child(
                    row()
                        .w_full()
                        .px(20.0)
                        .py(12.0)
                        .fill(t.subtle)
                        .child(
                            text("Backup")
                                .font(rune::tok::TextStyle::new(13.0, 500.0))
                                .color(t.ink_secondary)
                                .grow(2.0),
                        )
                        .child(
                            text("Type")
                                .font(rune::tok::TextStyle::new(13.0, 500.0))
                                .color(t.ink_secondary)
                                .w(110.0),
                        )
                        .child(
                            row().w(90.0).child(el().grow(1.0)).child(
                                text("Size")
                                    .font(rune::tok::TextStyle::new(13.0, 500.0))
                                    .color(t.ink_secondary),
                            ),
                        ),
                );
                for backup in s.admin_backups.iter().take(12) {
                    let (label, kind) = classify(&backup.filename);
                    let kb = backup.size_bytes.div_ceil(1024);
                    table = table.child(el().w_full().h(1.0).fill(t.line)).child(
                        row()
                            .w_full()
                            .px(20.0)
                            .py(14.0)
                            .items_center()
                            .gap(12.0)
                            .child(
                                col()
                                    .grow(2.0)
                                    .gap(2.0)
                                    .child(
                                        text(label)
                                            .font(rune::tok::TextStyle::new(14.0, 600.0))
                                            .color(t.ink),
                                    )
                                    .child(
                                        text(backup.filename.clone())
                                            .font(rune::tok::TextStyle::new(12.0, 400.0))
                                            .color(t.ink_muted),
                                    ),
                            )
                            .child(
                                row().w(110.0).child(
                                    row()
                                        .px(10.0)
                                        .py(3.0)
                                        .radius(6.0)
                                        .fill(t.subtle)
                                        .border(1.0, t.line)
                                        .child(
                                            text(kind)
                                                .font(rune::tok::TextStyle::new(12.0, 500.0))
                                                .color(t.ink_secondary),
                                        ),
                                ),
                            )
                            .child(
                                row().w(90.0).child(el().grow(1.0)).child(
                                    text(format!("{kb} KB"))
                                        .font(rune::tok::TextStyle::new(13.0, 500.0))
                                        .color(t.ink),
                                ),
                            ),
                    );
                }
            }

            page = page.child(
                col()
                    .w_full()
                    .gap(10.0)
                    .child(
                        row()
                            .items_center()
                            .gap(10.0)
                            .child(
                                text("Snapshots")
                                    .font(rune::tok::TextStyle::new(18.0, 600.0))
                                    .color(t.ink),
                            )
                            .child(
                                text(count_label)
                                    .font(theme::ENTRY_META)
                                    .color(t.ink_muted),
                            ),
                    )
                    .child(table),
            );
        }
        AdminTab::Settings => {
            let mut settings_col = col()
                .w_full()
                .max_w(720.0)
                .gap(24.0)
                .child(
                    col()
                        .gap(4.0)
                        .child(text("Settings").font(theme::PAGE_TITLE).color(t.ink))
                        .child(
                            text("Appearance, updates, and support.")
                                .font(theme::FORM_LABEL)
                                .color(t.ink_muted),
                        ),
                );

            if let Some(tag) = &s.updater.available_tag {
                let release_url =
                    format!("https://github.com/raquezha/kinsena/releases/tag/{tag}");
                let has_key = crate::updater::configured_public_key().is_some();
                let (subtitle, action_label) = match &s.updater.stage {
                    crate::UpdateStage::Downloading(Some(p)) => (
                        format!("{update_ver_label} · Downloading {}%", (p * 100.0).round() as u32),
                        "Downloading...",
                    ),
                    crate::UpdateStage::Downloading(None) => (
                        format!("{update_ver_label} · Downloading..."),
                        "Downloading...",
                    ),
                    crate::UpdateStage::Verifying => (
                        format!("{update_ver_label} · Verifying Ed25519 signature..."),
                        "Verifying...",
                    ),
                    crate::UpdateStage::ReadyToRestart(_) => (
                        format!("{update_ver_label} · Verified and ready"),
                        "Restart to update",
                    ),
                    crate::UpdateStage::Failed(err) => (
                        err.clone(),
                        if has_key { "Retry install" } else { "View release" },
                    ),
                    crate::UpdateStage::Idle => (
                        update_ver_label,
                        if has_key { "Download & install" } else { "View release" },
                    ),
                };
                let ready = matches!(s.updater.stage, crate::UpdateStage::ReadyToRestart(_));
                let mut update_row = row()
                    .key("settings-update-row")
                    .w_full()
                    .px(20.0)
                    .py(16.0)
                    .gap(14.0)
                    .items_center()
                    .radius(14.0)
                    .fill(t.surface)
                    .border(1.0, t.line)
                    .focusable(true)
                    .on_press(move |s: &mut State| {
                        if ready {
                            s.restart_updated_app();
                        } else if has_key {
                            s.start_self_update();
                        } else {
                            crate::views::open_url(&release_url);
                        }
                    })
                    .child(el().size(10.0, 10.0).radius(5.0).fill(t.accent))
                    .child(
                        col()
                            .grow(1.0)
                            .gap(2.0)
                            .child(
                                text("Update available")
                                    .font(rune::tok::TextStyle::new(14.5, 600.0))
                                    .color(t.ink),
                            )
                            .child(
                                text(subtitle)
                                    .font(rune::tok::TextStyle::new(13.0, 400.0))
                                    .color(t.ink_muted),
                            ),
                    )
                    .child(
                        text(action_label)
                            .font(rune::tok::TextStyle::new(13.5, 500.0))
                            .color(t.accent),
                    );
                if matches!(s.updater.stage, crate::UpdateStage::Failed(_)) && has_key {
                    let fallback_url = format!("https://github.com/raquezha/kinsena/releases/tag/{tag}");
                    update_row = update_row.child(
                        row()
                            .key("settings-update-fallback")
                            .px(10.0)
                            .py(6.0)
                            .radius(8.0)
                            .focusable(true)
                            .on_press(move |_s: &mut State| {
                                crate::views::open_url(&fallback_url);
                            })
                            .child(
                                text("Release page")
                                    .font(rune::tok::TextStyle::new(12.5, 500.0))
                                    .color(t.ink_secondary),
                            ),
                    );
                }
                settings_col = settings_col.child(update_row);
            }

            let active_pal = crate::palettes::palette_by_id(&s.palette_id);
            let pal_hero = rune::Color::srgba_u8(
                active_pal.hero[0],
                active_pal.hero[1],
                active_pal.hero[2],
                active_pal.hero[3],
            );
            let pal_accent = rune::Color::srgba_u8(
                active_pal.accent[0],
                active_pal.accent[1],
                active_pal.accent[2],
                active_pal.accent[3],
            );
            let theme_subtitle = match s.theme_pref {
                crate::ThemePref::System => "System",
                crate::ThemePref::Light => "Light",
                crate::ThemePref::Dark => "Dark",
            };
            let theme_row = row()
                .w_full()
                .h(72.0)
                .px(20.0)
                .items_center()
                .gap(12.0)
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
                        .child(
                            text("Theme")
                                .font(rune::tok::TextStyle::new(14.0, 600.0))
                                .color(t.ink),
                        )
                        .child(
                            text(theme_subtitle)
                                .font(rune::tok::TextStyle::new(12.5, 400.0))
                                .color(t.ink_muted),
                        ),
                )
                .child(
                    row()
                        .px(4.0)
                        .py(4.0)
                        .gap(2.0)
                        .radius(999.0)
                        .fill(t.subtle)
                        .child(
                            row()
                                .key("admin-theme-system")
                                .size(32.0, 32.0)
                                .center()
                                .radius(16.0)
                                .fill(if s.theme_pref == crate::ThemePref::System {
                                    t.surface
                                } else {
                                    theme::transparent()
                                })
                                .focusable(true)
                                .label("System")
                                .on_press(|s: &mut State| {
                                    s.set_theme_pref(crate::ThemePref::System);
                                })
                                .child(icons::render(
                                    &icons::MONITOR,
                                    16.0,
                                    if s.theme_pref == crate::ThemePref::System {
                                        t.accent
                                    } else {
                                        t.ink_muted
                                    },
                                )),
                        )
                        .child(
                            row()
                                .key("admin-theme-light")
                                .size(32.0, 32.0)
                                .center()
                                .radius(16.0)
                                .fill(if s.theme_pref == crate::ThemePref::Light {
                                    t.surface
                                } else {
                                    theme::transparent()
                                })
                                .focusable(true)
                                .label("Light")
                                .on_press(|s: &mut State| {
                                    s.set_theme_pref(crate::ThemePref::Light);
                                })
                                .child(icons::render(
                                    &icons::SUN,
                                    16.0,
                                    if s.theme_pref == crate::ThemePref::Light {
                                        t.accent
                                    } else {
                                        t.ink_muted
                                    },
                                )),
                        )
                        .child(
                            row()
                                .key("admin-theme-dark")
                                .size(32.0, 32.0)
                                .center()
                                .radius(16.0)
                                .fill(if s.theme_pref == crate::ThemePref::Dark {
                                    t.surface
                                } else {
                                    theme::transparent()
                                })
                                .focusable(true)
                                .label("Dark")
                                .on_press(|s: &mut State| {
                                    s.set_theme_pref(crate::ThemePref::Dark);
                                })
                                .child(icons::render(
                                    &icons::MOON,
                                    16.0,
                                    if s.theme_pref == crate::ThemePref::Dark {
                                        t.accent
                                    } else {
                                        t.ink_muted
                                    },
                                )),
                        ),
                );

            let pal_row = row()
                .key("admin-palette-row")
                .w_full()
                .h(72.0)
                .px(20.0)
                .gap(12.0)
                .items_center()
                .focusable(true)
                .on_press(|s: &mut State| {
                    s.palette_picker_open = !s.palette_picker_open;
                })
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
                        .child(
                            text("Color palette")
                                .font(rune::tok::TextStyle::new(14.0, 600.0))
                                .color(t.ink),
                        )
                        .child(
                            text(active_pal.personality)
                                .font(rune::tok::TextStyle::new(12.5, 400.0))
                                .color(t.ink_muted),
                        ),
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

            let appearance_card = col()
                .w_full()
                .radius(14.0)
                .clip_rounded(14.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(theme_row)
                .child(el().w_full().h(1.0).fill(t.line))
                .child(pal_row);

            let mut appearance_section = col()
                .w_full()
                .gap(10.0)
                .child(
                    row().px(4.0).child(
                        text("Appearance")
                            .font(rune::tok::TextStyle::new(13.0, 500.0))
                            .color(t.ink_muted),
                    ),
                )
                .child(appearance_card);

            if s.palette_picker_open {
                for part in settings::palette_section(s, t) {
                    appearance_section = appearance_section.child(part);
                }
            }

            settings_col = settings_col.child(appearance_section);

            let support_row = |key: &'static str, label: &'static str, url: &'static str| {
                row()
                    .key(key)
                    .w_full()
                    .h(52.0)
                    .px(20.0)
                    .items_center()
                    .focusable(true)
                    .on_press(move |_s: &mut State| {
                        crate::views::open_url(url);
                    })
                    .child(
                        text(label)
                            .font(rune::tok::TextStyle::new(14.0, 500.0))
                            .color(t.ink)
                            .grow(1.0),
                    )
                    .child(icons::render(&icons::ARROW_UP_RIGHT, 16.0, t.ink_muted))
            };

            let support_card = col()
                .w_full()
                .radius(14.0)
                .clip_rounded(14.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(support_row(
                    "support-whats-new",
                    "What's new",
                    "https://github.com/raquezha/kinsena/releases",
                ))
                .child(el().w_full().h(1.0).fill(t.line))
                .child(support_row(
                    "support-github",
                    "GitHub repository",
                    "https://github.com/raquezha/kinsena",
                ))
                .child(el().w_full().h(1.0).fill(t.line))
                .child(support_row(
                    "support-issue",
                    "Report an issue",
                    "https://github.com/raquezha/kinsena/issues",
                ))
                .child(el().w_full().h(1.0).fill(t.line))
                .child(support_row(
                    "support-license",
                    "License",
                    "https://github.com/raquezha/kinsena/blob/main/LICENSE",
                ));

            let support_section = col()
                .w_full()
                .gap(10.0)
                .child(
                    row().w_full().px(4.0).child(
                        text("Support")
                            .font(rune::tok::TextStyle::new(13.0, 500.0))
                            .color(t.ink_muted),
                    ),
                )
                .child(support_card);

            let mut identity_footer = col()
                .w_full()
                .pt(20.0)
                .pb(28.0)
                .items_center()
                .child(brand_logo(52.0, t))
                .child(el().h(12.0))
                .child(
                    text("Kinsena")
                        .font(rune::tok::TextStyle::new(17.0, 700.0))
                        .color(t.ink),
                )
                .child(el().h(6.0))
                .child(
                    text(format!("Desktop v{}", env!("CARGO_PKG_VERSION")))
                        .font(rune::tok::TextStyle::new(13.0, 400.0))
                        .color(t.ink_muted),
                )
                .child(el().h(4.0))
                .child(
                    text("Self-hosted · Open source")
                        .font(rune::tok::TextStyle::new(12.0, 400.0))
                        .color(t.ink_muted),
                )
                .child(el().h(12.0))
                .child(
                    row()
                        .key("check-updates-settings")
                        .focusable(true)
                        .on_press(|s: &mut State| s.check_for_updates())
                        .child(
                            text(if s.updater.status == "Checking..." {
                                "Checking..."
                            } else {
                                "Check for updates"
                            })
                            .font(rune::tok::TextStyle::new(13.0, 500.0))
                            .color(t.accent),
                        ),
                );
            if s.updater.status.starts_with("Current (")
                || s.updater.status.contains("rate limit")
                || s.updater.status.contains("timed out")
                || s.updater.status.contains("Could not reach")
                || s.updater.status.contains("failed")
                || s.updater.status.contains("Unexpected")
                || s.updater.status.contains("unavailable")
            {
                identity_footer = identity_footer.child(el().h(6.0)).child(
                    text(s.updater.status.clone())
                        .font(rune::tok::TextStyle::new(12.0, 400.0))
                        .color(t.ink_muted),
                );
            }

            let account_section = col()
                .w_full()
                .gap(10.0)
                .child(
                    row().w_full().px(4.0).child(
                        text("Account")
                            .font(rune::tok::TextStyle::new(13.0, 500.0))
                            .color(t.ink_muted),
                    ),
                )
                .child(
                    row()
                        .key("admin-settings-logout-btn")
                        .w_full()
                        .h(52.0)
                        .px(20.0)
                        .gap(12.0)
                        .items_center()
                        .radius(14.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focusable(true)
                        .on_press(|s: &mut State| s.logout())
                        .child(icons::render(&icons::LOG_OUT, 16.0, t.danger))
                        .child(
                            text("Log out")
                                .font(rune::tok::TextStyle::new(14.0, 500.0))
                                .color(t.danger),
                        ),
                );

            settings_col = settings_col
                .child(support_section)
                .child(account_section)
                .child(identity_footer);
            page = page.child(row().w_full().center().child(settings_col));
        }
    }

    let main_area = col()
        .grow(1.0)
        .w(0.0)
        .h_full()
        .fill(t.canvas)
        .key("admin-scroll")
        .scroll(rune::ScrollSpec { stick_bottom: false })
        .child(top_bar)
        .child(
            col()
                .w_full()
                .items_center()
                .px(32.0)
                .py(28.0)
                .child(page),
        );

    let drawer_open = s.admin_tab == AdminTab::Users && s.user_panel == UserPanel::Create;
    let mut root = row().w_full().h_full().fill(t.canvas).child(sidebar).child(main_area);
    if drawer_open {
        let drawer = col()
            .w(392.0)
            .h_full()
            .py(12.0)
            .pr(12.0)
            .child(
                col()
                    .grow(1.0)
                    .w_full()
                    .radius(16.0)
                    .clip_rounded(16.0)
                    .fill(t.surface)
                    .border(1.0, t.line)
                    // Fixed header
                    .child(
                        row()
                            .w_full()
                            .px(24.0)
                            .py(20.0)
                            .items_center()
                            .gap(12.0)
                            .child(
                                col()
                                    .grow(1.0)
                                    .gap(3.0)
                                    .child(
                                        text("Add user")
                                            .font(rune::tok::TextStyle::new(18.0, 600.0))
                                            .color(t.ink),
                                    )
                                    .child(
                                        text("Create an account on this server.")
                                            .font(theme::ENTRY_META)
                                            .color(t.ink_muted),
                                    ),
                            )
                            .child(
                                row()
                                    .key("close-create-drawer")
                                    .size(32.0, 32.0)
                                    .center()
                                    .radius(16.0)
                                    .fill(t.subtle)
                                    .focusable(true)
                                    .label("Close")
                                    .on_press(State::close_admin_panel)
                                    .child(icons::render(&icons::X, 15.0, t.ink_secondary)),
                            ),
                    )
                    .child(el().w_full().h(1.0).fill(t.line))
                    // Scrollable form body
                    .child(
                        col()
                            .grow(1.0)
                            .w_full()
                            .px(24.0)
                            .py(22.0)
                            .gap(24.0)
                            .key("create-user-scroll")
                            .scroll(rune::ScrollSpec { stick_bottom: false })
                            .child(
                                col()
                                    .w_full()
                                    .gap(8.0)
                                    .child(
                                        text("Username")
                                            .font(rune::tok::TextStyle::new(14.0, 500.0))
                                            .color(t.ink_secondary),
                                    )
                                    .child(
                                        text_input(&s.admin_new_user, theme::INPUT_TEXT)
                                            .key("admin-new-user")
                                            .label("Username")
                                            .placeholder("Enter username", t.ink_muted)
                                            .w_full()
                                            .h(48.0)
                                            .px(14.0)
                                            .py(12.0)
                                            .radius(8.0)
                                            .fill(t.canvas)
                                            .border(1.0, t.line)
                                            .color(t.ink)
                                            .focus_border(t.accent)
                                            .on_edit(|s: &mut State| &mut s.admin_new_user),
                                    ),
                            )
                            .child(
                                col()
                                    .w_full()
                                    .gap(8.0)
                                    .child(
                                        text("Password")
                                            .font(rune::tok::TextStyle::new(14.0, 500.0))
                                            .color(t.ink_secondary),
                                    )
                                    .child(
                                        text_input(&s.admin_new_user_pw, theme::INPUT_TEXT)
                                            .key("admin-new-user-pw")
                                            .label("Password")
                                            .placeholder("Enter password", t.ink_muted)
                                            .w_full()
                                            .h(48.0)
                                            .px(14.0)
                                            .py(12.0)
                                            .radius(8.0)
                                            .fill(t.canvas)
                                            .border(1.0, t.line)
                                            .color(t.ink)
                                            .focus_border(t.accent)
                                            .on_edit(|s: &mut State| &mut s.admin_new_user_pw)
                                            .on_submit(|s: &mut State, _: &mut Tx| s.create_admin_user()),
                                    )
                                    .child(
                                        text("At least 8 characters.")
                                            .font(rune::tok::TextStyle::new(12.5, 400.0))
                                            .color(t.ink_muted),
                                    ),
                            ),
                    )
                    // Fixed footer
                    .child(el().w_full().h(1.0).fill(t.line))
                    .child(
                        row()
                            .w_full()
                            .px(24.0)
                            .py(16.0)
                            .gap(12.0)
                            .items_center()
                            .child(
                                row()
                                    .key("cancel-create")
                                    .grow(1.0)
                                    .w(0.0)
                                    .h(44.0)
                                    .center()
                                    .radius(8.0)
                                    .fill(t.surface)
                                    .border(1.0, t.line)
                                    .focusable(true)
                                    .on_press(State::close_admin_panel)
                                    .child(
                                        text("Cancel")
                                            .font(rune::tok::TextStyle::new(14.0, 500.0))
                                            .color(t.ink_secondary),
                                    ),
                            )
                            .child(
                                row()
                                    .key("admin-create-user-btn")
                                    .grow(1.35)
                                    .w(0.0)
                                    .h(44.0)
                                    .center()
                                    .radius(8.0)
                                    .fill(t.accent)
                                    .focusable(true)
                                    .on_press(State::create_admin_user)
                                    .child(
                                        text("Create user")
                                            .font(rune::tok::TextStyle::new(14.0, 600.0))
                                            .color(t.accent_ink),
                                    ),
                            ),
                    ),
            );
        let overlay = row()
            .w_full()
            .h_full()
            .backdrop_blur(3.0)
            .fill(rune::Color::srgba_u8(0, 0, 0, 115))
            .child(
                el().grow(1.0)
                    .h_full()
                    .focusable(false)
                    .on_press(State::close_admin_panel),
            )
            .child(drawer.modal(true, State::close_admin_panel));
        root = root.portal("admin-overlay", overlay);
    }
    root
}
