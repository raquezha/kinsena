//! Admin user management, password, backup, session, and server actions.

use crate::{AdminResult, Mode, State, UserPanel, WorkerEvent, api};
use rune::TextEdit;
use std::thread;

impl State {
    pub(crate) fn apply_admin_backups(
        &mut self,
        token: &str,
        result: Result<Vec<api::Backup>, String>,
    ) {
        if self.session.token.as_deref() != Some(token) {
            return;
        }
        match result {
            Ok(backups) => self.admin_backups = backups,
            Err(e) => self.admin_backup_status = e,
        }
    }

    pub(crate) fn apply_admin_server_settings(
        &mut self,
        token: &str,
        result: Result<api::AdminSettings, String>,
    ) {
        if self.session.token.as_deref() != Some(token) {
            return;
        }
        match result {
            Ok(settings) => {
                self.admin_server_name = TextEdit::new(&settings.server_name);
                self.admin_demo_enabled = settings.demo_enabled;
                self.admin_maintenance_mode = settings.maintenance_mode;
                self.settings_loaded = true;
            }
            Err(e) => self.error = Some(e),
        }
    }

    pub(crate) fn apply_admin_result(
        &mut self,
        token: &str,
        result: Result<AdminResult, String>,
    ) {
        if self.session.token.as_deref() != Some(token) {
            return;
        }
        self.admin_pending = false;
        match result {
            Ok(done) => {
                if let Some(users) = done.users {
                    self.close_admin_panel();
                    self.admin_rotated_pw = done.generated;
                    self.admin_user_status = done.message.into();
                    match users {
                        Ok(list) => self.admin_users = list,
                        Err(e) => {
                            self.admin_users.clear();
                            self.error = Some(e);
                        }
                    }
                } else {
                    match self.admin_tab {
                        crate::AdminTab::Security => {
                            self.admin_pw_status = done.message.into();
                            self.admin_current_pw = TextEdit::new("").secure();
                            self.admin_new_pw = TextEdit::new("").secure();
                        }
                        crate::AdminTab::Backups => {
                            self.admin_backup_status = done.message.into();
                            self.reload_backups();
                        }
                        _ => self.admin_status = done.message.into(),
                    }
                }
            }
            Err(e) => self.error = Some(e),
        }
    }

    pub(crate) fn close_admin_panel(&mut self) {
        self.user_panel = UserPanel::List;
        self.new_demo = false;
        self.admin_new_user = TextEdit::new("");
        self.admin_new_user_pw = TextEdit::new("").secure();
        self.admin_rotated_pw = None;
        self.confirm_revoke = false;
        self.admin_user_status.clear();
        self.error = None;
    }

    pub(crate) fn run_admin(&mut self, message: &'static str, reload: bool, generated: Option<(String, String)>,
        op: impl FnOnce(&str, &str) -> Result<(), String> + Send + 'static) {
        if self.admin_pending { return; }
        let (Some(origin), Some(token)) = (self.session.origin.clone(), self.session.token.clone()) else { return; };
        self.admin_pending = true;
        self.error = None;
        self.admin_status.clear();
        self.admin_backup_status.clear();
        self.admin_pw_status.clear();
        self.admin_user_status.clear();
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let result = op(&origin, &token).map(|_| AdminResult {
                users: reload.then(|| api::fetch_users(&origin, &token)), generated, message,
            });
            let _ = tx.send(WorkerEvent::AdminResult(token, result));
            if let Some(w) = waker { w(); }
        });
    }

    pub(crate) fn change_user_password(&mut self) {
        if self.user_pw_busy {
            return;
        }
        let cur = self.user_current_pw.text.clone();
        let next = self.user_new_pw.text.clone();
        if cur.is_empty() {
            self.user_pw_error = "Enter your current password.".into();
            self.user_pw_status.clear();
            return;
        }
        if next.trim().chars().count() < 8 {
            self.user_pw_error = "New password must be at least 8 characters.".into();
            self.user_pw_status.clear();
            return;
        }
        self.user_pw_error.clear();
        self.user_pw_status.clear();
        if self.mode == Mode::Demo {
            self.user_current_pw = TextEdit::new("").secure();
            self.user_new_pw = TextEdit::new("").secure();
            self.user_pw_status = "Password updated (demo).".into();
            return;
        }
        let (Some(origin), Some(token)) = (self.session.origin.clone(), self.session.token.clone()) else {
            return;
        };
        self.user_pw_busy = true;
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let res = api::change_own_password(&origin, &token, &cur, &next);
            let _ = tx.send(WorkerEvent::PasswordChanged(token, res));
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub(crate) fn change_admin_password(&mut self) {
        let cur = self.admin_current_pw.text.clone();
        let next = self.admin_new_pw.text.clone();
        if next.trim().chars().count() < 8 {
            self.error = Some("New password must be at least 8 characters.".into());
            return;
        }
        self.error = None;
        if self.mode == Mode::Demo {
            self.admin_pw_status = "Password updated (demo).".into();
            self.admin_current_pw = TextEdit::new("").secure();
            self.admin_new_pw = TextEdit::new("").secure();
            return;
        }
        self.run_admin("Password updated.", false, None, move |origin, token| {
            api::change_own_password(origin, token, &cur, &next)
        });
    }

    pub(crate) fn create_admin_user(&mut self) {
        let role = if self.new_demo { "demo" } else { "user" };
        let username = self.admin_new_user.text.trim().to_string();
        let password = self.admin_new_user_pw.text.clone();
        if username.is_empty() {
            self.error = Some("Enter a username.".into());
            return;
        }
        if password.trim().chars().count() < 8 {
            self.error = Some("User password must be at least 8 characters.".into());
            return;
        }
        self.error = None;
        if self.mode == Mode::Demo {
            let next_id = self.admin_users.iter().map(|u| u.id).max().unwrap_or(0) + 1;
            self.admin_users.push(api::AdminUser {
                id: next_id,
                username: username.clone(),
                role: role.into(),
                enabled: true,
                banned: false,
                ban_reason: String::new(),
            });
            self.close_admin_panel();
            self.admin_user_status = format!("Created {username} (demo).");
            self.admin_new_user = TextEdit::new("");
            self.admin_new_user_pw = TextEdit::new("").secure();
            return;
        }
        self.run_admin("User created.", true, None, move |origin, token|
            api::create_user(origin, token, &username, &password, role));
    }

    pub(crate) fn toggle_admin_user_enabled(&mut self, id: i64) {
        let Some(u) = self.admin_users.iter_mut().find(|u| u.id == id) else {
            return;
        };
        let new_enabled = !u.enabled;
        if self.mode == Mode::Demo {
            u.enabled = new_enabled;
            self.close_admin_panel();
            self.admin_user_status = if new_enabled {
                "Account enabled (demo).".into()
            } else {
                "Account disabled (demo).".into()
            };
            return;
        }
        self.run_admin("Account updated.", true, None, move |origin, token| {
            api::set_user_enabled(origin, token, id, new_enabled)
        });
    }

    pub(crate) fn toggle_admin_user_banned(&mut self, id: i64) {
        let Some(u) = self.admin_users.iter_mut().find(|u| u.id == id) else {
            return;
        };
        let new_banned = !u.banned;
        if self.mode == Mode::Demo {
            u.banned = new_banned;
            u.enabled = !new_banned;
            self.close_admin_panel();
            self.admin_user_status = if new_banned {
                "Account banned (demo).".into()
            } else {
                "Account unbanned (demo).".into()
            };
            return;
        }
        self.run_admin(
            if new_banned { "Account banned." } else { "Account unbanned." },
            true,
            None,
            move |origin, token| api::set_user_banned(origin, token, id, new_banned),
        );
    }

    pub(crate) fn rotate_admin_user_password(&mut self, id: i64) {
        let Some(username) = self
            .admin_users
            .iter()
            .find(|u| u.id == id)
            .map(|u| u.username.clone())
        else {
            return;
        };
        let mut bytes = [0u8; 20];
        if getrandom::fill(&mut bytes).is_err() {
            self.error = Some("Could not generate a password.".into());
            return;
        }
        const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let generated: String = bytes.iter().map(|b| ALPHABET[(b & 63) as usize] as char).collect();
        let result = Some((username, generated.clone()));
        if self.mode == Mode::Demo {
            self.close_admin_panel();
            self.admin_rotated_pw = result;
            return;
        }
        self.run_admin("Password updated.", true, result, move |origin, token|
            api::reset_user_password(origin, token, id, &generated));
    }

    pub(crate) fn delete_admin_user(&mut self, id: i64) {
        if self.mode == Mode::Demo {
            self.admin_users.retain(|u| u.id != id);
            self.close_admin_panel();
            self.admin_user_status = "Deleted user (demo).".into();
            return;
        }
        self.run_admin("User deleted.", true, None, move |origin, token| api::delete_user(origin, token, id));
    }

    pub(crate) fn reload_backups(&self) {
        let (Some(o), Some(t)) = (self.session.origin.clone(), self.session.token.clone()) else { return; };
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let result = api::fetch_backups(&o, &t);
            let _ = tx.send(WorkerEvent::Backups(t, result));
            if let Some(w) = waker { w(); }
        });
    }

    pub(crate) fn create_admin_backup(&mut self) {
        self.error = None;
        if self.mode == Mode::Demo {
            self.admin_backup_status = "Backup created (demo).".into();
            return;
        }
        self.run_admin("Backup created.", false, None, api::create_backup);
    }

    pub(crate) fn revoke_all_user_sessions(&mut self) {
        self.error = None;
        if self.mode == Mode::Demo {
            self.admin_status = "Signed out all users (demo).".into();
            return;
        }
        self.run_admin("Signed out all users.", false, None, api::revoke_all_sessions);
    }

    pub(crate) fn save_server_settings(&mut self) {
        let name = self.admin_server_name.text.trim().to_string();
        if name.is_empty() {
            self.error = Some("Server name cannot be empty.".into());
            return;
        }
        let demo_enabled = self.admin_demo_enabled;
        if self.mode == Mode::Live && !self.settings_loaded { return; }
        let maintenance = self.admin_maintenance_mode;
        self.error = None;
        if self.mode == Mode::Demo {
            self.admin_status = "Saved locally (demo).".into();
            return;
        }
        self.run_admin("Saved.", false, None, move |origin, token| {
            api::update_server_settings(origin, token, &name, demo_enabled, maintenance)
        });
    }

}
