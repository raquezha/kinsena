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
        .h(36.0)
        .px(14.0)
        .gap(6.0)
        .items_center()
        .radius(9.0)
        .fill(if primary { t.accent } else { t.surface })
        .border(1.0, if primary { t.accent } else { t.line })
        .focusable(true)
        .on_press(on_click);
    if key == "add-user" {
        button = button.child(icons::render(&icons::PLUS, 15.0, fg));
    }
    button.child(text(label).font(theme::BUTTON_LABEL).color(fg))
}

fn admin_nav_item(
    icon: &'static rune::Icon,
    label: &'static str,
    badge: Option<usize>,
    target: AdminTab,
    active: bool,
    t: &KinsenaTheme,
) -> El {
    let bg = if active { t.subtle } else { theme::transparent() };
    let border_col = if active { t.line } else { theme::transparent() };
    let fg = if active { t.ink } else { t.ink_secondary };
    let font = if active { theme::NAV_LABEL_ACTIVE } else { theme::NAV_LABEL };
    let mut item = row()
        .key(format!("admin-tab-{label}"))
        .w_full()
        .h(36.0)
        .px(12.0)
        .gap(10.0)
        .items_center()
        .radius(9.0)
        .fill(bg)
        .border(1.0, border_col)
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
        .child(icons::render(icon, 16.0, fg))
        .child(text(label).font(font).color(fg).grow(1.0));
    if let Some(count) = badge {
        item = item.child(
            row()
                .h(20.0)
                .px(7.0)
                .center()
                .radius(10.0)
                .fill(t.canvas)
                .child(text(count.to_string()).font(theme::ENTRY_META).color(t.ink_secondary)),
        );
    }
    item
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

    let sidebar = row()
        .h_full()
        .child(
            col()
                .w(232.0)
                .h_full()
                .fill(t.surface)
                .child(
                    row()
                        .w_full()
                        .h(56.0)
                        .px(16.0)
                        .items_center()
                        .gap(10.0)
                        .child(brand_logo(24.0, t))
                        .child(text("kinsena").font(theme::BRAND_WORDMARK).color(t.ink).grow(1.0))
                        .child(
                            row()
                                .px(8.0)
                                .py(3.0)
                                .radius(999.0)
                                .fill(t.subtle)
                                .border(1.0, t.line)
                                .child(text("Admin").font(theme::ENTRY_META).color(t.ink_secondary)),
                        ),
                )
                .child(el().w_full().h(1.0).fill(t.line))
                .child(
                    col()
                        .w_full()
                        .px(12.0)
                        .py(12.0)
                        .gap(4.0)
                        .child(admin_nav_item(&icons::USERS, "Users", Some(s.admin_users.len()), AdminTab::Users, s.admin_tab == AdminTab::Users, t))
                        .child(admin_nav_item(&icons::SHIELD, "Security", None, AdminTab::Security, s.admin_tab == AdminTab::Security, t))
                        .child(admin_nav_item(&icons::SERVER, "Server", None, AdminTab::Server, s.admin_tab == AdminTab::Server, t))
                        .child(admin_nav_item(&icons::DATABASE, "Backups", None, AdminTab::Backups, s.admin_tab == AdminTab::Backups, t))
                        .child(admin_nav_item(&icons::SETTINGS, "Settings", None, AdminTab::Settings, s.admin_tab == AdminTab::Settings, t)),
                )
                .child(el().grow(1.0))
                .child(el().w_full().h(1.0).fill(t.line))
                .child(
                    col()
                        .w_full()
                        .px(12.0)
                        .py(10.0)
                        .gap(2.0)
                        .child(
                            row()
                                .w_full()
                                .px(8.0)
                                .py(6.0)
                                .gap(10.0)
                                .items_center()
                                .child(
                                    row()
                                        .size(28.0, 28.0)
                                        .center()
                                        .radius(14.0)
                                        .fill(t.subtle)
                                        .child(text(admin_initial).font(theme::CHIP_LABEL).color(t.ink_secondary)),
                                )
                                .child(text(admin_handle).font(theme::SMALL_LABEL).color(t.ink)),
                        )
                        .child(
                            row()
                                .key("admin-logout-btn")
                                .w_full()
                                .h(36.0)
                                .px(10.0)
                                .gap(10.0)
                                .items_center()
                                .radius(9.0)
                                .focusable(true)
                                .on_press(|s: &mut State| s.logout())
                                .child(icons::render(&icons::LOG_OUT, 16.0, t.ink_secondary))
                                .child(text("Log out").font(theme::SMALL_LABEL).color(t.ink_secondary)),
                        ),
                ),
        )
        .child(el().w(1.0).h_full().fill(t.line));

    let top_bar = col()
        .w_full()
        .child(
            row()
                .w_full()
                .h(56.0)
                .px(32.0)
                .items_center()
                .gap(6.0)
                .child(text("Admin").font(theme::SMALL_LABEL).color(t.ink_muted))
                .child(text("/").font(theme::SMALL_LABEL).color(t.ink_muted))
                .child(text(active_label).font(theme::SMALL_LABEL).color(t.ink)),
        )
        .child(el().w_full().h(1.0).fill(t.line));

    let mut page = col().w_full().max_w(1200.0).gap(20.0);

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
                        let total = s.admin_users.len();
                        let q = s.admin_user_search.text.trim().to_lowercase();
                        let filtered: Vec<_> = s
                            .admin_users
                            .iter()
                            .filter(|u| {
                                if s.admin_role_filter != "all" && u.role != s.admin_role_filter {
                                    return false;
                                }
                                if !q.is_empty() && !u.username.to_lowercase().contains(&q) {
                                    return false;
                                }
                                true
                            })
                            .collect();
                        let subtitle = "Manage accounts on this server.";
                        let compact = s.user_panel == UserPanel::Create;
                        let mut toolbar = row().w_full().items_center().gap(8.0);
                        if !compact {
                            toolbar = toolbar
                                .child(
                                    row()
                                        .grow(1.0)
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
                                .child(
                                    row()
                                        .key("admin-role-filter")
                                        .h(40.0)
                                        .px(14.0)
                                        .center()
                                        .radius(8.0)
                                        .fill(if s.admin_role_filter == "all" { t.surface } else { t.subtle })
                                        .border(1.0, if s.admin_role_filter == "all" { t.line } else { t.accent })
                                        .focusable(true)
                                        .on_press(|s: &mut State| {
                                            s.admin_role_filter = match s.admin_role_filter {
                                                "all" => "user",
                                                "user" => "demo",
                                                _ => "all",
                                            };
                                        })
                                        .child(
                                            text(match s.admin_role_filter {
                                                "user" => "Private",
                                                "demo" => "Demo",
                                                _ => "Filter",
                                            })
                                            .font(rune::tok::TextStyle::new(13.0, 500.0))
                                            .color(t.ink_secondary),
                                        ),
                                );
                        } else {
                            toolbar = toolbar.child(
                                row()
                                    .grow(1.0)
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
                            );
                        }
                        if !compact {
                            toolbar = toolbar.child(admin_action("add-user", "Add user", true, t, |s| {
                                s.close_admin_panel();
                                s.user_panel = UserPanel::Create;
                            }));
                        }
                        page = page.child(
                            col()
                                .w_full()
                                .gap(16.0)
                                .child(
                                    col()
                                        .gap(4.0)
                                        .child(
                                            row()
                                                .items_center()
                                                .gap(10.0)
                                                .child(text("Users").font(theme::PAGE_TITLE).color(t.ink))
                                                .child(
                                                    row()
                                                        .h(22.0)
                                                        .px(8.0)
                                                        .center()
                                                        .radius(11.0)
                                                        .fill(t.subtle)
                                                        .child(
                                                            text(total.to_string())
                                                                .font(rune::tok::TextStyle::new(12.0, 600.0))
                                                                .color(t.ink_secondary),
                                                        ),
                                                ),
                                        )
                                        .child(text(subtitle).font(theme::ENTRY_META).color(t.ink_muted)),
                                )
                                .child(toolbar),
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
                                        .font(theme::FORM_LABEL)
                                        .color(t.ink_muted),
                                    ),
                            );
                        } else {
                            if !compact {
                                card = card.child(
                                    col()
                                        .w_full()
                                        .fill(t.subtle)
                                        .child(
                                            row()
                                                .w_full()
                                                .px(20.0)
                                                .py(12.0)
                                                .child(text("Username").font(rune::tok::TextStyle::new(13.0, 500.0)).color(t.ink_secondary).grow(2.0))
                                                .child(text("Account type").font(rune::tok::TextStyle::new(13.0, 500.0)).color(t.ink_secondary).grow(1.0))
                                                .child(text("Status").font(rune::tok::TextStyle::new(13.0, 500.0)).color(t.ink_secondary).grow(1.0))
                                                .child(row().w(64.0).child(el().grow(1.0)).child(text("Actions").font(rune::tok::TextStyle::new(13.0, 500.0)).color(t.ink_secondary))),
                                        ),
                                );
                            }
                            for (idx, user) in filtered.iter().enumerate() {
                                let uid = user.id;
                                let is_demo = user.role == "demo";
                                let role = if is_demo { "Demo" } else { "Private" };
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
                                    t.brand_mint
                                } else {
                                    t.ink_muted
                                };
                                let initial = user.username.chars().next().unwrap_or('?').to_uppercase().to_string();
                                let handle = format!("@{}", user.username.to_lowercase());
                                if !compact || idx > 0 {
                                    card = card.child(el().w_full().h(1.0).fill(t.line));
                                }
                                if compact {
                                    card = card.child(
                                        row()
                                            .w_full()
                                            .key(format!("user-{uid}"))
                                            .px(16.0)
                                            .py(12.0)
                                            .gap(12.0)
                                            .items_center()
                                            .focusable(true)
                                            .on_press(move |s: &mut State| {
                                                s.close_admin_panel();
                                                s.user_panel = UserPanel::Details(uid);
                                            })
                                            .child(
                                                row()
                                                    .size(32.0, 32.0)
                                                    .center()
                                                    .radius(16.0)
                                                    .fill(t.subtle)
                                                    .child(text(initial).font(theme::CHIP_LABEL).color(t.ink_secondary)),
                                            )
                                            .child(
                                                col()
                                                    .grow(1.0)
                                                    .gap(2.0)
                                                    .child(text(user.username.clone()).font(theme::ENTRY_NAME).color(t.ink))
                                                    .child(
                                                        row()
                                                            .gap(6.0)
                                                            .items_center()
                                                            .child(text(role).font(theme::ENTRY_META).color(t.ink_muted))
                                                            .child(el().size(5.0, 5.0).radius(3.0).fill(dot_color))
                                                            .child(text(status_text).font(theme::ENTRY_META).color(t.ink_muted)),
                                                    ),
                                            )
                                            .child(icons::render(&icons::CHEVRON_RIGHT, 14.0, t.ink_muted)),
                                    );
                                    continue;
                                }
                                card = card.child(
                                    row()
                                        .w_full()
                                        .key(format!("user-{uid}"))
                                        .px(20.0)
                                        .py(12.0)
                                        .items_center()
                                        .focusable(true)
                                        .on_press(move |s: &mut State| {
                                            s.close_admin_panel();
                                            s.user_panel = UserPanel::Details(uid);
                                        })
                                        .child(
                                            row()
                                                .grow(2.0)
                                                .gap(12.0)
                                                .items_center()
                                                .child(
                                                    row()
                                                        .size(32.0, 32.0)
                                                        .center()
                                                        .radius(16.0)
                                                        .fill(t.subtle)
                                                        .child(text(initial).font(theme::CHIP_LABEL).color(t.ink_secondary)),
                                                )
                                                .child(
                                                    col()
                                                        .gap(1.0)
                                                        .child(text(user.username.clone()).font(theme::ENTRY_NAME).color(t.ink))
                                                        .child(text(handle).font(theme::ENTRY_META).color(t.ink_muted)),
                                                ),
                                        )
                                        .child(
                                            row()
                                                .grow(1.0)
                                                .items_center()
                                                .child(
                                                    row()
                                                        .px(9.0)
                                                        .py(3.0)
                                                        .radius(999.0)
                                                        .fill(if is_demo { t.subtle } else { t.warning_soft })
                                                        .child(
                                                            text(role)
                                                                .font(theme::ENTRY_META)
                                                                .color(if is_demo { t.ink_secondary } else { t.warning }),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            row()
                                                .grow(1.0)
                                                .gap(6.0)
                                                .items_center()
                                                .child(el().size(6.0, 6.0).radius(3.0).fill(dot_color))
                                                .child(text(status_text).font(theme::ENTRY_META).color(t.ink_secondary)),
                                        )
                                        .child(
                                            row()
                                                .w(64.0)
                                                .items_center()
                                                .child(el().grow(1.0))
                                                .child(text("...").font(theme::ENTRY_NAME).color(t.ink_muted)),
                                        ),
                                );
                            }
                        }
                        card = card.child(el().w_full().h(1.0).fill(t.line)).child(
                            row()
                                .w_full()
                                .px(20.0)
                                .py(10.0)
                                .child(
                                    text(format!("Showing {} of {} users", filtered.len(), total))
                                        .font(theme::ENTRY_META)
                                        .color(t.ink_muted),
                                ),
                        );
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

            page = page.child(auth_card).child(mgmt_card);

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

                let server_card = col()
                    .w_full()
                    .radius(16.0)
                    .fill(t.surface)
                    .border(1.0, t.line)
                    .child(
                        row()
                            .key("server-name-row")
                            .w_full()
                            .px(24.0)
                            .py(20.0)
                            .items_center()
                            .gap(16.0)
                            .focusable(true)
                            .on_press(|s: &mut State| {
                                s.server_name_sheet = !s.server_name_sheet;
                            })
                            .child(
                                col()
                                    .grow(1.0)
                                    .gap(4.0)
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
                    )
                    .child(el().w_full().h(1.0).fill(t.line))
                    .child(el().w_full().px(24.0).py(12.0).child(toggle_row(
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
                    .child(el().w_full().px(24.0).py(12.0).child(toggle_row(
                        "admin-maint-toggle",
                        "Maintenance mode",
                        "Pause changes for regular users while Admin stays available.",
                        s.admin_maintenance_mode,
                        t,
                        |s| {
                            s.admin_maintenance_mode = !s.admin_maintenance_mode;
                            s.save_server_settings();
                        },
                    )));

                page = page.child(server_card);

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
            page = page
                .child(
                    col()
                        .gap(4.0)
                        .child(text("Settings").font(theme::PAGE_TITLE).color(t.ink))
                        .child(
                            text("Theme, color palette, and version checks.")
                                .font(theme::FORM_LABEL)
                                .color(t.ink_muted),
                        ),
                )
                .child(settings::theme_card(s, t));
            for part in settings::palette_section(s, t) {
                page = page.child(part);
            }
            page = page.child(settings::updates_card(s, t));
        }
    }

    let drawer_open = s.admin_tab == AdminTab::Users && s.user_panel == UserPanel::Create;
    let main_area = col()
        .grow(1.0)
        .w(0.0)
        .h_full()
        .fill(t.canvas)
        .child(top_bar)
        .child(
            col()
                .grow(1.0)
                .w_full()
                .items_center()
                .key("admin-scroll")
                .scroll(rune::ScrollSpec { stick_bottom: false })
                .px(if drawer_open { 20.0 } else { 32.0 })
                .py(28.0)
                .child(page),
        );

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
                            )
                            .child(
                                col()
                                    .w_full()
                                    .gap(8.0)
                                    .child(
                                        text("Account type")
                                            .font(rune::tok::TextStyle::new(14.0, 500.0))
                                            .color(t.ink_secondary),
                                    )
                                    .child(
                                        row()
                                            .w_full()
                                            .px(4.0)
                                            .py(4.0)
                                            .radius(10.0)
                                            .fill(t.subtle)
                                            .border(1.0, t.line)
                                            .child(account_type("Private", false, s.new_demo, t))
                                            .child(account_type("Demo", true, s.new_demo, t)),
                                    )
                                    .child(
                                        text(if s.new_demo {
                                            "Temporary in-memory workspace that resets at sign-out."
                                        } else {
                                            "Keeps data in a persistent private workspace."
                                        })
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
                            .gap(10.0)
                            .items_center()
                            .child(el().grow(1.0))
                            .child(admin_action("cancel-create", "Cancel", false, t, State::close_admin_panel))
                            .child(admin_action("admin-create-user-btn", "Create user", true, t, State::create_admin_user)),
                    ),
            );
        root = root.child(drawer);
    }
    root
}
