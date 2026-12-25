#![forbid(unsafe_code)]

mod api;
mod icons;
mod palettes;
mod theme;

use api::WorkspaceSnapshot;
use rune::tok::motion;
use rune::{AppSpec, Cx, El, TextEdit, Tx, Waker, col, el, row, text, text_input};
use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use theme::KinsenaTheme;

const BUNDLED_FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/BricolageGrotesque.ttf"),
    include_bytes!("../assets/fonts/Fraunces.ttf"),
];

const CURRENCIES: &[&str] = &["PHP", "USD", "EUR", "GBP", "SGD", "JPY", "AUD", "CAD"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    Appearance,
    PayRule,
    Destinations,
}

#[derive(Clone)]
struct DestinationRow {
    id: i64,
    name: String,
    kind: &'static str, // "ACCOUNT" or "BILLER"
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Login,
    Payday,
    Spending,
    History,
    Defaults,
    Calendar,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Demo,
    Live,
}

#[derive(Clone)]
struct BillRow {
    id: i64,
    name: String,
    subtitle: String,
    amount_cents: i64,
    paid: bool,
    skipped: bool,
    revision: i64,
}

#[derive(Clone)]
struct ExpenseRow {
    id: i64,
    name: String,
    category: String,
    meta: String,
    amount_cents: i64,
}

#[derive(Clone)]
struct HistoryRow {
    year: u16,
    title: String,
    date_label: String,
    money_in_cents: i64,
    routed_cents: i64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HistoryTab {
    Overview,
    Insights,
}

const FUND_OPTIONS: &[&str] = &["BEFORE_DUE", "MID_MONTH", "MONTH_END", "EVERY"];

#[derive(Clone)]
struct DefaultTemplateRow {
    id: i64,
    name: String,
    destination: String,
    amount_cents: i64,
    fund_from: &'static str, // BEFORE_DUE, MID_MONTH, MONTH_END, EVERY
    due_day: Option<u8>,
    installments: Option<(u8, u8)>, // (completed, total)
    balance_cents: Option<i64>,
    active: bool,
}

enum WorkerEvent {
    SignedIn {
        origin: String,
        token: String,
        snapshot: WorkspaceSnapshot,
    },
    Refreshed(WorkspaceSnapshot),
    UpdateChecked(String),
    Error(String),
}

const EXPENSE_CATEGORIES: &[&str] = &["Food", "Transport", "Bills", "Shopping", "Other"];

struct State {
    dark: bool,
    palette_id: String,
    hide_money: bool,
    tab: Tab,
    mode: Mode,
    busy: bool,
    status: String,
    error: Option<String>,
    currency: String,
    spending_enabled: bool,

    // Connection / sign-in fields (token lives in memory only).
    server_input: TextEdit,
    user_input: TextEdit,
    pass_input: TextEdit,
    session_origin: Option<String>,
    session_token: Option<String>,

    // Payday state.
    next_id: i64,
    payday_id: Option<i64>,
    payday_title: String,
    received_cents: i64,
    bills: Vec<BillRow>,
    show_money_in: bool,
    show_add_item: bool,
    income_amount_input: TextEdit,
    item_name_input: TextEdit,
    item_amount_input: TextEdit,

    // Spending state.
    budget_id: Option<i64>,
    budget_name: String,
    budget_start: String,
    budget_end: String,
    budget_cents: i64,
    days_left: i64,
    expenses: Vec<ExpenseRow>,
    spending_by_category: bool,
    show_budget_form: bool,
    budget_amount_input: TextEdit,
    exp_category_idx: usize,
    exp_amount_input: TextEdit,
    exp_name_input: TextEdit,

    // History / Insights state.
    history: Vec<HistoryRow>,
    history_tab: HistoryTab,
    history_year: Option<u16>,

    // Defaults state.
    defaults: Vec<DefaultTemplateRow>,
    show_add_default: bool,
    def_name_input: TextEdit,
    def_amount_input: TextEdit,
    def_fund_idx: usize,

    // Calendar state.
    calendar_year: i32,

    // Settings state (mirrors web/src/app/(app)/settings/page.tsx).
    settings_tab: SettingsTab,
    toby_enabled: bool,
    palette_picker_open: bool,
    palette_page: usize,
    first_payday_day: u8,
    second_payday_day: u8,
    destinations: Vec<DestinationRow>,
    dest_filter: &'static str, // "ALL", "ACCOUNT", "BILLER"
    dest_name_input: TextEdit,
    dest_new_kind: &'static str,
    update_status: String,

    // Async worker channel.
    tx: Sender<WorkerEvent>,
    rx: Receiver<WorkerEvent>,
    waker: Option<Waker>,
}

impl Default for State {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            dark: true,
            palette_id: "forest".into(),
            hide_money: false,
            tab: Tab::Payday,
            mode: Mode::Demo,
            busy: false,
            status: String::new(),
            error: None,
            currency: "PHP".into(),
            spending_enabled: true,

            server_input: TextEdit::new("https://kinsena.example.com"),
            user_input: TextEdit::new("owner"),
            pass_input: TextEdit::new(""),
            session_origin: None,
            session_token: None,

            next_id: 100,
            payday_id: Some(1),
            payday_title: "July 15 Payday".into(),
            received_cents: 5_000_000, // ₱50,000.00
            bills: vec![
                BillRow { id: 1, name: "Rent".into(), subtitle: "Landlord".into(), amount_cents: 1_200_000, paid: true, skipped: false, revision: 0 },
                BillRow { id: 2, name: "Emergency savings".into(), subtitle: "High-yield".into(), amount_cents: 1_000_000, paid: true, skipped: false, revision: 0 },
                BillRow { id: 3, name: "Credit card".into(), subtitle: "Bank".into(), amount_cents: 800_000, paid: false, skipped: false, revision: 0 },
                BillRow { id: 4, name: "Electricity".into(), subtitle: "Meralco".into(), amount_cents: 250_000, paid: false, skipped: false, revision: 0 },
                BillRow { id: 5, name: "Internet".into(), subtitle: "Fiber".into(), amount_cents: 150_000, paid: false, skipped: false, revision: 0 },
                BillRow { id: 6, name: "Mobile".into(), subtitle: "Telco".into(), amount_cents: 100_000, paid: false, skipped: false, revision: 0 },
            ],
            show_money_in: false,
            show_add_item: false,
            income_amount_input: TextEdit::new(""),
            item_name_input: TextEdit::new(""),
            item_amount_input: TextEdit::new(""),

            budget_id: Some(1),
            budget_name: "Everyday spending".into(),
            budget_start: "2026-07-15".into(),
            budget_end: "2026-07-30".into(),
            budget_cents: 1_200_000, // ₱12,000.00
            days_left: 12,
            expenses: vec![
                ExpenseRow { id: 1, name: "Groceries".into(), category: "Food".into(), meta: "Food · Jul 16".into(), amount_cents: 284_900 },
                ExpenseRow { id: 2, name: "Grab ride".into(), category: "Transport".into(), meta: "Transport · Jul 17".into(), amount_cents: 45_000 },
                ExpenseRow { id: 3, name: "Coffee & lunch".into(), category: "Food".into(), meta: "Food · Jul 18".into(), amount_cents: 155_000 },
            ],
            spending_by_category: false,
            show_budget_form: false,
            budget_amount_input: TextEdit::new(""),
            exp_category_idx: 0,
            exp_amount_input: TextEdit::new(""),
            exp_name_input: TextEdit::new(""),

            history: vec![
                HistoryRow { year: 2026, title: "June 30 Payday".into(), date_label: "Paid Jun 30".into(), money_in_cents: 4_850_000, routed_cents: 3_400_000 },
                HistoryRow { year: 2026, title: "June 15 Payday".into(), date_label: "Paid Jun 15".into(), money_in_cents: 4_850_000, routed_cents: 3_350_000 },
                HistoryRow { year: 2026, title: "May 30 Payday".into(), date_label: "Paid May 30".into(), money_in_cents: 4_790_000, routed_cents: 3_200_000 },
                HistoryRow { year: 2026, title: "May 15 Payday".into(), date_label: "Paid May 15".into(), money_in_cents: 4_790_000, routed_cents: 3_150_000 },
                HistoryRow { year: 2025, title: "December 30 Payday".into(), date_label: "Paid Dec 30".into(), money_in_cents: 4_700_000, routed_cents: 3_050_000 },
                HistoryRow { year: 2025, title: "December 15 Payday".into(), date_label: "Paid Dec 15".into(), money_in_cents: 5_200_000, routed_cents: 3_600_000 },
            ],
            history_tab: HistoryTab::Overview,
            history_year: None,

            defaults: vec![
                DefaultTemplateRow { id: 1, name: "Rent".into(), destination: "Landlord".into(), amount_cents: 1_200_000, fund_from: "EVERY", due_day: Some(1), installments: None, balance_cents: None, active: true },
                DefaultTemplateRow { id: 2, name: "Emergency savings".into(), destination: "High-yield".into(), amount_cents: 1_000_000, fund_from: "EVERY", due_day: None, installments: None, balance_cents: Some(8_500_000), active: true },
                DefaultTemplateRow { id: 3, name: "Phone installment".into(), destination: "Credit card".into(), amount_cents: 800_000, fund_from: "MONTH_END", due_day: Some(25), installments: Some((4, 12)), balance_cents: None, active: true },
                DefaultTemplateRow { id: 4, name: "Electricity".into(), destination: "Meralco".into(), amount_cents: 250_000, fund_from: "BEFORE_DUE", due_day: Some(18), installments: None, balance_cents: None, active: true },
                DefaultTemplateRow { id: 5, name: "Internet".into(), destination: "Fiber".into(), amount_cents: 150_000, fund_from: "MID_MONTH", due_day: Some(14), installments: None, balance_cents: None, active: true },
            ],
            show_add_default: false,
            def_name_input: TextEdit::new(""),
            def_amount_input: TextEdit::new(""),
            def_fund_idx: 3,

            calendar_year: 2026,

            settings_tab: SettingsTab::Appearance,
            toby_enabled: true,
            palette_picker_open: false,
            palette_page: 0,
            first_payday_day: 15,
            second_payday_day: 30,
            destinations: vec![
                DestinationRow { id: 1, name: "High-yield savings".into(), kind: "ACCOUNT" },
                DestinationRow { id: 2, name: "Landlord".into(), kind: "BILLER" },
                DestinationRow { id: 3, name: "Meralco".into(), kind: "BILLER" },
                DestinationRow { id: 4, name: "Fiber Internet".into(), kind: "BILLER" },
            ],
            dest_filter: "ALL",
            dest_name_input: TextEdit::new(""),
            dest_new_kind: "ACCOUNT",
            update_status: format!("v{}", env!("CARGO_PKG_VERSION")),

            tx,
            rx,
            waker: None,
        }
    }
}

impl State {
    fn planned_cents(&self) -> i64 {
        self.bills.iter().filter(|b| !b.skipped).map(|b| b.amount_cents).sum()
    }

    fn routed_cents(&self) -> i64 {
        self.bills.iter().filter(|b| !b.skipped && b.paid).map(|b| b.amount_cents).sum()
    }

    fn unpaid_cents(&self) -> i64 {
        self.bills.iter().filter(|b| !b.skipped && !b.paid).map(|b| b.amount_cents).sum()
    }

    fn unallocated_cents(&self) -> i64 {
        self.received_cents - self.planned_cents()
    }

    fn spent_cents(&self) -> i64 {
        self.expenses.iter().map(|e| e.amount_cents).sum()
    }

    fn spending_left_cents(&self) -> i64 {
        self.budget_cents - self.spent_cents()
    }

    fn daily_allowance_cents(&self) -> i64 {
        let remaining = self.spending_left_cents();
        if self.days_left <= 0 || remaining <= 0 {
            0
        } else {
            remaining / self.days_left
        }
    }

    fn alloc_id(&mut self) -> i64 {
        self.next_id += 1;
        self.next_id
    }

    fn spawn_live(&mut self, op: impl FnOnce(&str, &str) -> Result<(), String> + Send + 'static) {
        let (Some(origin), Some(token)) = (self.session_origin.clone(), self.session_token.clone()) else {
            return;
        };
        self.busy = true;
        self.error = None;
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let res = op(&origin, &token).and_then(|()| api::fetch_workspace(&origin, &token));
            let event = match res {
                Ok(snapshot) => WorkerEvent::Refreshed(snapshot),
                Err(msg) => WorkerEvent::Error(msg),
            };
            let _ = tx.send(event);
            if let Some(w) = waker {
                w();
            }
        });
    }

    fn apply_snapshot(&mut self, snap: WorkspaceSnapshot) {
        self.currency = snap.currency;
        self.spending_enabled = snap.spending_enabled;
        self.first_payday_day = snap.pay_days.0;
        self.second_payday_day = snap.pay_days.1;

        self.destinations = snap
            .destinations
            .into_iter()
            .map(|d| DestinationRow {
                id: d.id,
                name: d.name,
                kind: if d.kind == "BILLER" { "BILLER" } else { "ACCOUNT" },
            })
            .collect();

        if let Some(detail) = snap.payday_detail {
            self.payday_id = Some(detail.payday.id);
            self.payday_title = detail.payday.title;
            let inc_sum: i64 = detail.incomes.iter().map(|i| i.amount).sum();
            self.received_cents = if !detail.incomes.is_empty() {
                inc_sum
            } else {
                detail.payday.received_amount.unwrap_or(0)
            };
            self.bills = detail
                .items
                .into_iter()
                .map(|i| {
                    let amount_cents = i.effective_amount();
                    let skipped = i.decision == "SKIPPED";
                    BillRow {
                        id: i.id,
                        name: i.name,
                        subtitle: i.decision,
                        amount_cents,
                        paid: i.is_done,
                        skipped,
                        revision: i.revision,
                    }
                })
                .collect();
        } else {
            self.payday_id = None;
            self.payday_title = "No open payday".into();
            self.received_cents = 0;
            self.bills.clear();
        }

        if !snap.history.is_empty() {
            self.history = snap
                .history
                .into_iter()
                .map(|h| {
                    let year = h.payday.pay_date.get(0..4).and_then(|s| s.parse().ok()).unwrap_or(2026);
                    let money_in_cents = h
                        .summary
                        .as_ref()
                        .map(|s| s.money_in)
                        .filter(|&v| v > 0)
                        .unwrap_or_else(|| h.incomes.iter().map(|i| i.amount).sum());
                    let routed_cents = h
                        .summary
                        .as_ref()
                        .map(|s| s.routed)
                        .unwrap_or_else(|| h.items.iter().filter(|i| i.is_done).map(|i| i.effective_amount()).sum());
                    HistoryRow {
                        year,
                        title: h.payday.title,
                        date_label: format!("Paid {}", h.payday.pay_date),
                        money_in_cents,
                        routed_cents,
                    }
                })
                .collect();
        }

        self.defaults = snap
            .defaults
            .into_iter()
            .map(|d| {
                let destination = d
                    .destination_id
                    .and_then(|did| self.destinations.iter().find(|x| x.id == did).map(|x| x.name.clone()))
                    .unwrap_or_else(|| "Unassigned".into());
                let fund_from = match d.fund_from.as_str() {
                    "BEFORE_DUE" => "BEFORE_DUE",
                    "MID_MONTH" => "MID_MONTH",
                    "MONTH_END" => "MONTH_END",
                    _ => "EVERY",
                };
                let installments = d
                    .installment_count
                    .filter(|&c| c > 0)
                    .map(|c| (d.installments_completed.max(0) as u8, c as u8));
                DefaultTemplateRow {
                    id: d.id,
                    name: d.name,
                    destination,
                    amount_cents: d.default_amount,
                    fund_from,
                    due_day: d.due_day.map(|v| v.clamp(1, 31) as u8),
                    installments,
                    balance_cents: d.balance_snapshot,
                    active: d.is_active,
                }
            })
            .collect();

        if let Some(b) = snap.budgets.first() {
            self.budget_id = Some(b.id);
            self.budget_name = b.name.clone();
            self.budget_cents = b.amount;
            self.budget_start = b.start_date.clone();
            self.budget_end = b.end_date.clone();
        } else {
            self.budget_id = None;
            self.budget_name = "Everyday spending".into();
            self.budget_cents = 0;
            self.budget_start = api::today_iso();
            self.budget_end = api::today_iso();
        }
        self.expenses = snap
            .entries
            .into_iter()
            .rev()
            .map(|e| {
                let title = if e.merchant.trim().is_empty() {
                    e.category.clone()
                } else {
                    e.merchant
                };
                ExpenseRow {
                    id: e.id,
                    name: title,
                    category: e.category.clone(),
                    meta: format!("{} · {}", e.category, e.occurred_on),
                    amount_cents: if e.kind == "REFUND" { -e.amount } else { e.amount },
                }
            })
            .collect();
    }

    fn start_login(&mut self) {
        if self.busy {
            return;
        }
        let origin = match api::validate_origin(&self.server_input.text) {
            Ok(o) => o,
            Err(msg) => {
                self.error = Some(msg);
                return;
            }
        };
        let username = self.user_input.text.clone();
        let passphrase = self.pass_input.text.clone();
        if passphrase.is_empty() {
            self.error = Some("Enter your passphrase.".into());
            return;
        }
        self.busy = true;
        self.error = None;
        self.status = "Signing in...".into();
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let result = api::login(&origin, &username, &passphrase).and_then(|token| {
                let snapshot = api::fetch_workspace(&origin, &token)?;
                Ok((token, snapshot))
            });
            let event = match result {
                Ok((token, snapshot)) => WorkerEvent::SignedIn {
                    origin,
                    token,
                    snapshot,
                },
                Err(msg) => WorkerEvent::Error(msg),
            };
            let _ = tx.send(event);
            if let Some(w) = waker {
                w();
            }
        });
    }

    fn toggle_bill(&mut self, id: i64) {
        let Some(bill) = self.bills.iter_mut().find(|b| b.id == id) else {
            return;
        };
        if bill.skipped {
            return;
        }
        if self.mode == Mode::Demo {
            bill.paid = !bill.paid;
            return;
        }
        let (Some(origin), Some(token)) = (self.session_origin.clone(), self.session_token.clone()) else {
            return;
        };
        let next_done = !bill.paid;
        let expected_revision = bill.revision;
        self.busy = true;
        self.error = None;
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let res = api::set_item_done(&origin, &token, id, next_done, expected_revision)
                .and_then(|()| api::fetch_workspace(&origin, &token));
            let event = match res {
                Ok(snapshot) => WorkerEvent::Refreshed(snapshot),
                Err(msg) => WorkerEvent::Error(msg),
            };
            let _ = tx.send(event);
            if let Some(w) = waker {
                w();
            }
        });
    }

    fn toggle_skip_bill(&mut self, id: i64) {
        let Some(bill) = self.bills.iter_mut().find(|b| b.id == id) else {
            return;
        };
        let next_skipped = !bill.skipped;
        if self.mode == Mode::Demo {
            bill.skipped = next_skipped;
            if next_skipped {
                bill.paid = false;
            }
            return;
        }
        let decision = if next_skipped { "SKIPPED" } else { "FULL" };
        self.spawn_live(move |origin, token| api::decide_item(origin, token, id, decision));
    }

    fn add_income(&mut self) {
        let Some(cents) = api::parse_cents(&self.income_amount_input.text) else {
            self.error = Some("Enter a valid positive amount.".into());
            return;
        };
        self.income_amount_input = TextEdit::new("");
        self.show_money_in = false;
        self.error = None;
        if self.mode == Mode::Demo {
            self.received_cents += cents;
            return;
        }
        let Some(payday_id) = self.payday_id else {
            self.error = Some("No open payday.".into());
            return;
        };
        self.spawn_live(move |origin, token| api::add_income(origin, token, payday_id, cents));
    }

    fn add_item(&mut self) {
        let name = self.item_name_input.text.trim().to_string();
        if name.is_empty() {
            self.error = Some("Enter an item name.".into());
            return;
        }
        let Some(cents) = api::parse_cents(&self.item_amount_input.text) else {
            self.error = Some("Enter a valid positive amount.".into());
            return;
        };
        self.item_name_input = TextEdit::new("");
        self.item_amount_input = TextEdit::new("");
        self.show_add_item = false;
        self.error = None;
        if self.mode == Mode::Demo {
            let id = self.alloc_id();
            self.bills.push(BillRow {
                id,
                name,
                subtitle: "Added".into(),
                amount_cents: cents,
                paid: false,
                skipped: false,
                revision: 0,
            });
            return;
        }
        let Some(payday_id) = self.payday_id else {
            self.error = Some("No open payday.".into());
            return;
        };
        self.spawn_live(move |origin, token| api::add_route_item(origin, token, payday_id, &name, cents));
    }

    fn save_budget(&mut self) {
        let Some(cents) = api::parse_cents(&self.budget_amount_input.text) else {
            self.error = Some("Enter a valid positive budget.".into());
            return;
        };
        self.budget_amount_input = TextEdit::new("");
        self.show_budget_form = false;
        self.error = None;
        if self.mode == Mode::Demo {
            self.budget_cents = cents;
            return;
        }
        let bid = self.budget_id;
        let name = self.budget_name.clone();
        let start = self.budget_start.clone();
        let end = self.budget_end.clone();
        self.spawn_live(move |origin, token| api::save_budget(origin, token, bid, &name, cents, &start, &end));
    }

    fn add_expense(&mut self) {
        let cents = match api::parse_cents(&self.exp_amount_input.text) {
            Some(c) => c,
            None => {
                self.error = Some("Enter a valid positive amount.".into());
                return;
            }
        };
        let label = self.exp_name_input.text.trim().to_string();
        let display_name = if label.is_empty() {
            "Expense".to_string()
        } else {
            label
        };
        let category = EXPENSE_CATEGORIES[self.exp_category_idx % EXPENSE_CATEGORIES.len()];

        if self.mode == Mode::Demo {
            let id = self.alloc_id();
            self.expenses.push(ExpenseRow {
                id,
                name: display_name,
                category: category.into(),
                meta: format!("{category} · Jul 19"),
                amount_cents: cents,
            });
            self.exp_amount_input = TextEdit::new("");
            self.exp_name_input = TextEdit::new("");
            self.error = None;
            return;
        }

        let (Some(origin), Some(token)) = (self.session_origin.clone(), self.session_token.clone()) else {
            return;
        };
        self.busy = true;
        self.error = None;
        self.exp_amount_input = TextEdit::new("");
        self.exp_name_input = TextEdit::new("");
        let cat = category.to_string();
        let date = api::today_iso();
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let res = api::create_expense(&origin, &token, cents, &cat, &display_name, &date)
                .and_then(|()| api::fetch_workspace(&origin, &token));
            let event = match res {
                Ok(snapshot) => WorkerEvent::Refreshed(snapshot),
                Err(msg) => WorkerEvent::Error(msg),
            };
            let _ = tx.send(event);
            if let Some(w) = waker {
                w();
            }
        });
    }

    fn delete_expense(&mut self, id: i64) {
        if self.mode == Mode::Demo {
            self.expenses.retain(|e| e.id != id);
            return;
        }
        self.spawn_live(move |origin, token| api::delete_expense(origin, token, id));
    }

    fn add_default(&mut self) {
        let name = self.def_name_input.text.trim().to_string();
        if name.is_empty() {
            self.error = Some("Enter a default name.".into());
            return;
        }
        let Some(cents) = api::parse_cents(&self.def_amount_input.text) else {
            self.error = Some("Enter a valid positive amount.".into());
            return;
        };
        let fund_from = FUND_OPTIONS[self.def_fund_idx % FUND_OPTIONS.len()];
        self.def_name_input = TextEdit::new("");
        self.def_amount_input = TextEdit::new("");
        self.show_add_default = false;
        self.error = None;
        if self.mode == Mode::Demo {
            let id = self.alloc_id();
            self.defaults.push(DefaultTemplateRow {
                id,
                name,
                destination: "Unassigned".into(),
                amount_cents: cents,
                fund_from,
                due_day: None,
                installments: None,
                balance_cents: None,
                active: true,
            });
            return;
        }
        self.spawn_live(move |origin, token| api::create_default(origin, token, &name, cents, fund_from));
    }

    fn toggle_default(&mut self, id: i64) {
        if self.mode == Mode::Demo {
            if let Some(d) = self.defaults.iter_mut().find(|d| d.id == id) {
                d.active = !d.active;
            }
            return;
        }
        self.spawn_live(move |origin, token| api::toggle_default_active(origin, token, id));
    }

    fn add_destination(&mut self) {
        let name = self.dest_name_input.text.trim().to_string();
        if name.is_empty() {
            self.error = Some("Enter a destination name.".into());
            return;
        }
        let kind = self.dest_new_kind;
        self.dest_name_input = TextEdit::new("");
        self.error = None;
        if self.mode == Mode::Demo {
            let id = self.alloc_id();
            self.destinations.push(DestinationRow { id, name, kind });
            return;
        }
        self.spawn_live(move |origin, token| api::create_destination(origin, token, &name, kind));
    }

    fn delete_destination(&mut self, id: i64) {
        if self.mode == Mode::Demo {
            self.destinations.retain(|d| d.id != id);
            return;
        }
        self.spawn_live(move |origin, token| api::delete_destination(origin, token, id));
    }

    fn toggle_spending_enabled(&mut self) {
        let next = !self.spending_enabled;
        if self.mode == Mode::Demo {
            self.spending_enabled = next;
            return;
        }
        self.spawn_live(move |origin, token| api::update_settings(origin, token, Some(next), None));
    }

    fn cycle_currency(&mut self) {
        let idx = CURRENCIES.iter().position(|c| *c == self.currency).unwrap_or(0);
        let next = CURRENCIES[(idx + 1) % CURRENCIES.len()];
        if self.mode == Mode::Demo {
            self.currency = next.to_string();
            return;
        }
        self.spawn_live(move |origin, token| api::update_settings(origin, token, None, Some(next)));
    }

    fn check_for_updates(&mut self) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.update_status = "Checking...".into();
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let msg = match api::check_desktop_update(env!("CARGO_PKG_VERSION")) {
                Ok(Some(tag)) => format!("Update available: {tag}"),
                Ok(None) => format!("Current (v{})", env!("CARGO_PKG_VERSION")),
                Err(e) => e,
            };
            let _ = tx.send(WorkerEvent::UpdateChecked(msg));
            if let Some(w) = waker {
                w();
            }
        });
    }

    fn logout(&mut self) {
        if let (Some(origin), Some(token)) = (self.session_origin.take(), self.session_token.take()) {
            thread::spawn(move || api::logout(&origin, &token));
        }
        self.mode = Mode::Demo;
        self.tab = Tab::Login;
        self.pass_input = TextEdit::new("");
        self.status.clear();
        self.error = None;
    }
}

fn funding_label(fund_from: &str) -> &'static str {
    // Exact funding label invariants matching web/src/lib/types.ts & AGENTS.md
    match fund_from {
        "EVERY" => "Split monthly",
        "BEFORE_DUE" => "Before due date",
        "MID_MONTH" => "Mid month",
        "MONTH_END" => "End of month",
        _ => "Before due date",
    }
}

fn currency_symbol(currency: &str) -> &'static str {
    match currency {
        "USD" => "$",
        "EUR" => "€",
        "GBP" => "£",
        "JPY" => "¥",
        _ => "₱",
    }
}

fn group_digits(whole: u64) -> String {
    let digits = whole.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    grouped.chars().rev().collect()
}

fn format_money(cents: i64, currency: &str) -> String {
    let sym = currency_symbol(currency);
    let neg = cents < 0;
    let abs = cents.unsigned_abs();
    let whole = group_digits(abs / 100);
    let frac = abs % 100;
    if neg {
        format!("-{sym}{whole}.{frac:02}")
    } else {
        format!("{sym}{whole}.{frac:02}")
    }
}

fn format_short_money(cents: i64, currency: &str) -> String {
    let sym = currency_symbol(currency);
    let neg = cents < 0;
    let abs = cents.unsigned_abs() as f64 / 100.0;
    let body = if abs >= 1000.0 {
        let s = format!("{:.1}", abs / 1000.0);
        let trimmed = s.strip_suffix(".0").unwrap_or(&s);
        format!("{sym}{trimmed}k")
    } else {
        format!("{sym}{}", abs.round() as u64)
    };
    if neg { format!("-{body}") } else { body }
}

fn brand_logo(size: f32, t: &KinsenaTheme) -> El {
    let radius = size * 0.24;
    let pill_w = size * 0.42;
    let pill_h = size * 0.27;
    let pill_r = size * 0.06;
    let main_font = rune::tok::TextStyle::new(size * 0.44, 800.0);
    let badge_font = rune::tok::TextStyle::new(size * 0.17, 700.0);

    col()
        .size(size, size)
        .radius(radius)
        .fill(t.hero_bg)
        .border(1.0, t.hero_line)
        .px(size * 0.11)
        .py(size * 0.09)
        .child(
            row()
                .w_full()
                .child(text("15").font(main_font).color(t.hero_ink))
                .child(el().grow(1.0)),
        )
        .child(el().grow(1.0))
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

fn summary_amount(cents: i64, currency: &str, masked: bool, t: &KinsenaTheme) -> El {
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

fn error_banner(msg: String, t: &KinsenaTheme) -> El {
    row()
        .w_full()
        .px(14.0)
        .py(10.0)
        .radius(12.0)
        .fill(t.danger_soft)
        .child(text(msg).font(theme::ENTRY_META).color(t.danger))
}

fn pill_action(key: impl Into<String>, label: &'static str, primary: bool, t: &KinsenaTheme, on_click: impl Fn(&mut State) + 'static) -> El {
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

fn nav_button(icon: &'static rune::Icon, label: &'static str, target: Tab, active: bool, t: &KinsenaTheme) -> El {
    let bg = if active { t.accent } else { theme::transparent() };
    let fg = if active { t.accent_ink } else { t.ink_muted };
    let font = if active {
        theme::NAV_LABEL_ACTIVE
    } else {
        theme::NAV_LABEL
    };
    row()
        .key(format!("nav-{label}"))
        .w_full()
        .h(38.0)
        .px(12.0)
        .gap(10.0)
        .items_center()
        .radius(13.0)
        .fill(bg)
        .focusable(true)
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut State| {
            s.error = None;
            s.tab = target;
        })
        .child(icons::render(icon, 17.0, fg))
        .child(text(label).font(font).color(fg))
}

fn view_sidebar(s: &State, t: &KinsenaTheme) -> El {
    let mut side = col()
        .w(238.0)
        .h_full()
        .px(14.0)
        .py(20.0)
        .gap(4.0)
        .fill(t.surface)
        .child(
            row()
                .items_center()
                .gap(10.0)
                .px(8.0)
                .pb(18.0)
                .child(brand_logo(32.0, t))
                .child(text("kinsena").font(theme::BRAND_WORDMARK).color(t.ink)),
        )
        .child(nav_button(&icons::CHECK_SQUARE, "Payday", Tab::Payday, s.tab == Tab::Payday, t));

    if s.spending_enabled {
        side = side.child(nav_button(&icons::WALLET, "Spending", Tab::Spending, s.tab == Tab::Spending, t));
    }

    side = side
        .child(nav_button(&icons::CLOCK, "History", Tab::History, s.tab == Tab::History, t))
        .child(nav_button(&icons::BOOKMARK, "Defaults", Tab::Defaults, s.tab == Tab::Defaults, t))
        .child(nav_button(&icons::CALENDAR, "Calendar", Tab::Calendar, s.tab == Tab::Calendar, t))
        .child(nav_button(&icons::SETTINGS, "Settings", Tab::Settings, s.tab == Tab::Settings, t))
        .child(el().grow(1.0));

    if s.mode == Mode::Live {
        side = side.child(
            row()
                .key("logout-btn")
                .w_full()
                .h(34.0)
                .px(12.0)
                .gap(10.0)
                .items_center()
                .radius(12.0)
                .focusable(true)
                .on_press(|s: &mut State| s.logout())
                .child(icons::render(&icons::LOG_OUT, 16.0, t.danger))
                .child(text("Log out").font(theme::SMALL_LABEL).color(t.danger)),
        );
    }

    let sidebar_body = side.child(nav_button(&icons::PLUG, "Connect", Tab::Login, s.tab == Tab::Login, t));

    row()
        .h_full()
        .child(sidebar_body)
        .child(el().w(1.0).h_full().fill(t.line))
}

fn view_payday(s: &State, t: &KinsenaTheme) -> El {
    let planned = s.planned_cents();
    let routed = s.routed_cents();
    let unpaid = s.unpaid_cents();
    let free = s.unallocated_cents();
    let masked = s.hide_money;

    let money_str = |v: i64| {
        if masked {
            "••••".to_string()
        } else {
            format_money(v, &s.currency)
        }
    };
    let short_str = |v: i64| {
        if masked {
            "••••".to_string()
        } else {
            format_short_money(v, &s.currency)
        }
    };

    let bar_total = s.received_cents.max(planned).max(1) as f32;
    let track_w = 636.0_f32;
    let paid_w = if routed > 0 { ((routed as f32 / bar_total) * track_w).max(12.0) } else { 0.0 };
    let unpaid_w = if unpaid > 0 { ((unpaid as f32 / bar_total) * track_w).max(12.0) } else { 0.0 };
    let free_w = if free > 0 { ((free as f32 / bar_total) * track_w).max(12.0) } else { 0.0 };

    let mut seg_bar = row().w_full().h(12.0).px(2.0).py(2.0).gap(4.0).radius(6.0).fill(t.subtle);
    if paid_w > 0.0 {
        seg_bar = seg_bar.child(el().key("payday-seg-paid").h(8.0).w(paid_w).radius(4.0).fill(t.accent).motion(motion::SNAPPY));
    }
    if unpaid_w > 0.0 {
        seg_bar = seg_bar.child(el().key("payday-seg-unpaid").h(8.0).w(unpaid_w).radius(4.0).fill(t.positive_bar_soft).motion(motion::SNAPPY));
    }
    if free_w > 0.0 {
        seg_bar = seg_bar.child(el().key("payday-seg-free").h(8.0).w(free_w).radius(4.0).fill(t.hover).motion(motion::SNAPPY));
    }

    let legend_item = |dot_color: rune::Color, dot_border: Option<rune::Color>, label: &'static str, value: String| {
        let mut dot = el().size(8.0, 8.0).radius(4.0).fill(dot_color);
        if let Some(b) = dot_border {
            dot = dot.border(1.0, b);
        }
        col()
            .grow(1.0)
            .gap(3.0)
            .child(row().items_center().gap(6.0).child(dot).child(text(label).font(theme::LEGEND_LABEL).color(t.ink_muted)))
            .child(text(value).font(theme::LEGEND_VALUE).color(t.ink))
    };

    let hero = col()
        .w_full()
        .px(22.0)
        .py(18.0)
        .gap(9.0)
        .radius(22.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(
            row()
                .w_full()
                .items_center()
                .child(text(if free >= 0 { "LEFT AFTER BILLS" } else { "SHORT OF BILLS" }).font(theme::SUMMARY_LABEL).color(t.ink_muted))
                .child(el().grow(1.0))
                .child(pill_action("toggle-hide-money", if masked { "Show" } else { "Hide" }, false, t, |s| s.hide_money = !s.hide_money)),
        )
        .child(summary_amount(free.abs(), &s.currency, masked, t))
        .child(text(format!("{} in · {} bills", money_str(s.received_cents), money_str(planned))).font(theme::ENTRY_META).color(t.ink_muted))
        .child(seg_bar)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(legend_item(t.accent, None, "Paid", short_str(routed)))
                .child(legend_item(t.positive_bar_soft, None, "Unpaid", short_str(unpaid)))
                .child(legend_item(
                    t.hover,
                    Some(t.line_strong),
                    "Free",
                    if free >= 0 { short_str(free) } else { format!("-{}", short_str(free.abs())) },
                )),
        );

    let mut page = col()
        .grow(1.0)
        .h_full()
        .px(28.0)
        .py(20.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(text(s.payday_title.clone()).font(theme::PAGE_TITLE).color(t.ink))
                .child(el().grow(1.0))
                .child(pill_action("open-money-in", "+ Money in", false, t, |s| {
                    s.show_money_in = !s.show_money_in;
                    s.show_add_item = false;
                    s.error = None;
                }))
                .child(pill_action("open-add-item", "+ Item", true, t, |s| {
                    s.show_add_item = !s.show_add_item;
                    s.show_money_in = false;
                    s.error = None;
                })),
        )
        .child(hero);

    if s.show_money_in {
        page = page.child(
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .child(
                    text_input(&s.income_amount_input, theme::INPUT_TEXT)
                        .key("income-amount")
                        .label("Income amount")
                        .placeholder("Add income amount (e.g. 5000.00)", t.ink_muted)
                        .color(t.ink)
                        .grow(1.0)
                        .h(40.0)
                        .px(14.0)
                        .py(10.0)
                        .radius(12.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.income_amount_input)
                        .on_submit(|s: &mut State, _: &mut Tx| s.add_income()),
                )
                .child(pill_action("save-income-btn", "Save", true, t, |s| s.add_income())),
        );
    }

    if s.show_add_item {
        page = page.child(
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .child(
                    text_input(&s.item_name_input, theme::INPUT_TEXT)
                        .key("new-item-name")
                        .label("Item name")
                        .placeholder("Bill or savings name", t.ink_muted)
                        .color(t.ink)
                        .grow(1.0)
                        .h(40.0)
                        .px(14.0)
                        .py(10.0)
                        .radius(12.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.item_name_input),
                )
                .child(
                    text_input(&s.item_amount_input, theme::INPUT_TEXT)
                        .key("new-item-amount")
                        .label("Item amount")
                        .placeholder("1000.00", t.ink_muted)
                        .color(t.ink)
                        .w(120.0)
                        .h(40.0)
                        .px(14.0)
                        .py(10.0)
                        .radius(12.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.item_amount_input)
                        .on_submit(|s: &mut State, _: &mut Tx| s.add_item()),
                )
                .child(pill_action("save-item-btn", "Add", true, t, |s| s.add_item())),
        );
    }

    if let Some(err) = &s.error {
        page = page.child(error_banner(err.clone(), t));
    }

    // Product invariant (AGENTS.md): skipped last, open before done, then sort order/id.
    let mut ordered: Vec<&BillRow> = s.bills.iter().collect();
    ordered.sort_by_key(|b| (if b.skipped { 2 } else if b.paid { 1 } else { 0 }, b.id));

    let mut list = col().w_full().radius(22.0).fill(t.surface).border(1.0, t.line);
    for (idx, bill) in ordered.iter().enumerate() {
        let id = bill.id;
        if idx > 0 {
            list = list.child(el().w_full().h(1.0).fill(t.line));
        }
        let check = row()
            .key(format!("check-{id}"))
            .size(22.0, 22.0)
            .center()
            .radius(11.0)
            .fill(if bill.paid { t.accent } else { theme::transparent() })
            .border(1.5, if bill.paid { t.accent } else { t.line_strong })
            .child(if bill.paid {
                icons::render(&icons::CHECK, 13.0, t.accent_ink)
            } else {
                el()
            });

        let row_ink = if bill.paid || bill.skipped { t.ink_muted } else { t.ink };
        let subtitle = if bill.skipped { "Skipped".to_string() } else { bill.subtitle.clone() };
        list = list.child(
            row()
                .key(format!("bill-{id}"))
                .w_full()
                .px(20.0)
                .py(10.0)
                .items_center()
                .gap(12.0)
                .focusable(true)
                .on_press(move |s: &mut State| s.toggle_bill(id))
                .child(check)
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(text(bill.name.clone()).font(theme::ENTRY_NAME).color(row_ink))
                        .child(text(subtitle).font(theme::ENTRY_META).color(t.ink_muted)),
                )
                .child(
                    row()
                        .key(format!("skip-{id}"))
                        .px(8.0)
                        .py(4.0)
                        .radius(10.0)
                        .focusable(true)
                        .on_press(move |s: &mut State| s.toggle_skip_bill(id))
                        .child(text(if bill.skipped { "Restore" } else { "Skip" }).font(theme::LEGEND_LABEL).color(t.ink_muted)),
                )
                .child(text(money_str(bill.amount_cents)).font(theme::ENTRY_AMOUNT).color(row_ink)),
        );
    }

    page.child(text("CHECKLIST").font(theme::SUMMARY_LABEL).color(t.ink_muted)).child(list)
}

fn view_spending(s: &State, t: &KinsenaTheme) -> El {
    let spent = s.spent_cents();
    let left = s.spending_left_cents();
    let daily = s.daily_allowance_cents();
    let ratio = if s.budget_cents > 0 {
        (spent as f32 / s.budget_cents as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let track_w = 640.0_f32;
    let cat_label = EXPENSE_CATEGORIES[s.exp_category_idx % EXPENSE_CATEGORIES.len()];

    let hero = col()
        .w_full()
        .px(22.0)
        .py(18.0)
        .gap(9.0)
        .radius(22.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(
            row()
                .w_full()
                .items_center()
                .child(text(if left < 0 { "OVER BUDGET" } else { "BUDGET LEFT" }).font(theme::SUMMARY_LABEL).color(t.ink_muted))
                .child(el().grow(1.0))
                .child(pill_action("edit-budget-btn", "Edit budget", false, t, |s| {
                    s.show_budget_form = !s.show_budget_form;
                    s.error = None;
                })),
        )
        .child(summary_amount(left.abs(), &s.currency, s.hide_money, t))
        .child(text(format!("{} spent of {}", format_money(spent, &s.currency), format_money(s.budget_cents, &s.currency))).font(theme::ENTRY_META).color(t.ink_muted))
        .child(
            el().w_full().h(8.0).radius(4.0).fill(t.subtle).child(
                el().key("spending-progress")
                    .h(8.0)
                    .w(ratio * track_w)
                    .radius(4.0)
                    .fill(if left < 0 { t.danger } else { t.accent })
                    .motion(motion::SNAPPY),
            ),
        )
        .child(
            row()
                .w_full()
                .child(text(format!("{} / day", format_money(daily, &s.currency))).font(theme::LEGEND_VALUE).color(t.ink))
                .child(el().grow(1.0))
                .child(text(if s.days_left == 1 { "1 day left".to_string() } else { format!("{} days left", s.days_left) }).font(theme::ENTRY_META).color(t.ink_muted)),
        );

    let mut page = col()
        .grow(1.0)
        .h_full()
        .px(28.0)
        .py(20.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .items_center()
                .child(text("Spending").font(theme::PAGE_TITLE).color(t.ink))
                .child(el().grow(1.0))
                .child(pill_action("toggle-spending-mode", if s.spending_by_category { "Entries" } else { "Categories" }, false, t, |s| {
                    s.spending_by_category = !s.spending_by_category;
                })),
        )
        .child(hero);

    if s.show_budget_form {
        page = page.child(
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .child(
                    text_input(&s.budget_amount_input, theme::INPUT_TEXT)
                        .key("budget-amount-input")
                        .label("Budget amount")
                        .placeholder("New budget amount (e.g. 15000.00)", t.ink_muted)
                        .color(t.ink)
                        .grow(1.0)
                        .h(40.0)
                        .px(14.0)
                        .py(10.0)
                        .radius(12.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.budget_amount_input)
                        .on_submit(|s: &mut State, _: &mut Tx| s.save_budget()),
                )
                .child(pill_action("save-budget-btn", "Save budget", true, t, |s| s.save_budget())),
        );
    }

    let add_bar = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            text_input(&s.exp_name_input, theme::INPUT_TEXT)
                .key("exp-name")
                .label("Merchant")
                .placeholder("Lunch or coffee", t.ink_muted)
                .color(t.ink)
                .grow(1.0)
                .h(40.0)
                .px(14.0)
                .py(10.0)
                .radius(14.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .focus_border(t.accent)
                .on_edit(|s: &mut State| &mut s.exp_name_input),
        )
        .child(pill_action("cycle-category", cat_label, false, t, |s| {
            s.exp_category_idx = (s.exp_category_idx + 1) % EXPENSE_CATEGORIES.len();
        }))
        .child(
            text_input(&s.exp_amount_input, theme::INPUT_TEXT)
                .key("exp-amount")
                .label("Amount")
                .placeholder("180.00", t.ink_muted)
                .color(t.ink)
                .w(108.0)
                .h(40.0)
                .px(14.0)
                .py(10.0)
                .radius(14.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .focus_border(t.accent)
                .on_edit(|s: &mut State| &mut s.exp_amount_input)
                .on_submit(|s: &mut State, _: &mut Tx| s.add_expense()),
        )
        .child(pill_action("add-expense-btn", "Add", true, t, |s| s.add_expense()));

    page = page.child(add_bar);

    if let Some(err) = &s.error {
        page = page.child(error_banner(err.clone(), t));
    }

    let mut list = col().w_full().radius(22.0).fill(t.surface).border(1.0, t.line);
    if s.spending_by_category {
        let mut totals: BTreeMap<String, i64> = BTreeMap::new();
        for e in &s.expenses {
            *totals.entry(e.category.clone()).or_insert(0) += e.amount_cents;
        }
        let mut sorted: Vec<(String, i64)> = totals.into_iter().collect();
        sorted.sort_by(|a, b| b.1.cmp(&a.1));
        for (idx, (cat, total)) in sorted.iter().enumerate() {
            if idx > 0 {
                list = list.child(el().w_full().h(1.0).fill(t.line));
            }
            list = list.child(
                row()
                    .w_full()
                    .px(20.0)
                    .py(12.0)
                    .items_center()
                    .child(text(cat.clone()).font(theme::ENTRY_NAME).color(t.ink))
                    .child(el().grow(1.0))
                    .child(text(format_money(*total, &s.currency)).font(theme::ENTRY_AMOUNT).color(t.ink)),
            );
        }
    } else {
        for (idx, exp) in s.expenses.iter().rev().enumerate() {
            if idx > 0 {
                list = list.child(el().w_full().h(1.0).fill(t.line));
            }
            let id = exp.id;
            let sign = if exp.amount_cents < 0 { "+" } else { "-" };
            list = list.child(
                row()
                    .key(format!("exp-{id}"))
                    .w_full()
                    .px(20.0)
                    .py(11.0)
                    .items_center()
                    .gap(12.0)
                    .child(
                        col()
                            .grow(1.0)
                            .gap(2.0)
                            .child(text(exp.name.clone()).font(theme::ENTRY_NAME).color(t.ink))
                            .child(text(exp.meta.clone()).font(theme::ENTRY_META).color(t.ink_muted)),
                    )
                    .child(text(format!("{sign}{}", format_money(exp.amount_cents.abs(), &s.currency))).font(theme::ENTRY_AMOUNT).color(t.ink))
                    .child(
                        row()
                            .key(format!("del-exp-{id}"))
                            .px(8.0)
                            .py(4.0)
                            .radius(8.0)
                            .focusable(true)
                            .on_press(move |s: &mut State| s.delete_expense(id))
                            .child(text("×").font(theme::ENTRY_NAME).color(t.ink_muted)),
                    ),
            );
        }
    }

    let section = if s.spending_by_category { "BY CATEGORY" } else { "ENTRIES" };
    page.child(text(section).font(theme::SUMMARY_LABEL).color(t.ink_muted)).child(list)
}

fn view_history(s: &State, t: &KinsenaTheme) -> El {
    let tab_btn = |key: &'static str, label: &'static str, target: HistoryTab| {
        let active = s.history_tab == target;
        row()
            .key(key)
            .px(16.0)
            .h(32.0)
            .items_center()
            .radius(16.0)
            .fill(if active { t.accent } else { theme::transparent() })
            .focusable(true)
            .motion(motion::SNAPPY)
            .on_press(move |s: &mut State| s.history_tab = target)
            .child(text(label).font(theme::CHIP_LABEL).color(if active { t.accent_ink } else { t.ink_secondary }))
    };

    let tab_bar = row()
        .px(4.0)
        .py(4.0)
        .gap(2.0)
        .radius(20.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(tab_btn("history-tab-overview", "Overview", HistoryTab::Overview))
        .child(tab_btn("history-tab-insights", "Insights", HistoryTab::Insights));

    let year_pill = |key: &'static str, label: &'static str, year: Option<u16>| {
        let active = s.history_year == year;
        row()
            .key(key)
            .px(12.0)
            .h(28.0)
            .items_center()
            .radius(14.0)
            .fill(if active { t.accent } else { t.surface })
            .border(if active { 0.0 } else { 1.0 }, t.line)
            .focusable(true)
            .on_press(move |s: &mut State| s.history_year = year)
            .child(text(label).font(theme::CHIP_LABEL).color(if active { t.accent_ink } else { t.ink_secondary }))
    };

    let scoped: Vec<&HistoryRow> = s
        .history
        .iter()
        .filter(|h| s.history_year.map_or(true, |y| h.year == y))
        .collect();

    let count = scoped.len().max(1) as i64;
    let total_in: i64 = scoped.iter().map(|h| h.money_in_cents).sum();
    let total_routed: i64 = scoped.iter().map(|h| h.routed_cents).sum();
    let avg_in = total_in / count;
    let avg_free = (total_in - total_routed) / count;
    let free_rate = if total_in > 0 {
        (((total_in - total_routed) as f64 / total_in as f64) * 100.0).round() as i64
    } else {
        0
    };

    let mut page = col()
        .grow(1.0)
        .h_full()
        .px(28.0)
        .py(20.0)
        .gap(14.0)
        .child(
            row()
                .w_full()
                .items_center()
                .child(text("History").font(theme::PAGE_TITLE).color(t.ink))
                .child(el().grow(1.0))
                .child(
                    row()
                        .gap(6.0)
                        .child(year_pill("hist-yr-all", "All", None))
                        .child(year_pill("hist-yr-2026", "2026", Some(2026)))
                        .child(year_pill("hist-yr-2025", "2025", Some(2025))),
                ),
        )
        .child(row().w_full().child(tab_bar).child(el().grow(1.0)));

    match s.history_tab {
        HistoryTab::Overview => {
            let mut list = col().w_full().radius(22.0).fill(t.surface).border(1.0, t.line);
            for (idx, h) in scoped.iter().enumerate() {
                if idx > 0 {
                    list = list.child(el().w_full().h(1.0).fill(t.line));
                }
                let free = h.money_in_cents - h.routed_cents;
                list = list.child(
                    row()
                        .w_full()
                        .px(20.0)
                        .py(12.0)
                        .items_center()
                        .child(
                            col()
                                .grow(1.0)
                                .gap(2.0)
                                .child(text(h.title.clone()).font(theme::ENTRY_NAME).color(t.ink))
                                .child(text(format!("{} · {} · {} routed", h.year, h.date_label, format_short_money(h.routed_cents, &s.currency))).font(theme::ENTRY_META).color(t.ink_muted)),
                        )
                        .child(
                            col()
                                .gap(2.0)
                                .child(text(format_money(h.money_in_cents, &s.currency)).font(theme::ENTRY_AMOUNT).color(t.ink))
                                .child(text(format!("{} free", format_short_money(free, &s.currency))).font(theme::ENTRY_META).color(t.ink_muted)),
                        ),
                );
            }
            page = page
                .child(text(format!("FINISHED PAYDAYS ({})", scoped.len())).font(theme::SUMMARY_LABEL).color(t.ink_muted))
                .child(list);
        }
        HistoryTab::Insights => {
            let stat = |label: &'static str, value: String| {
                col()
                    .grow(1.0)
                    .px(18.0)
                    .py(14.0)
                    .gap(4.0)
                    .radius(20.0)
                    .fill(t.surface)
                    .border(1.0, t.line)
                    .child(text(label).font(theme::SUMMARY_LABEL).color(t.ink_muted))
                    .child(text(value).font(theme::BRAND_WORDMARK).color(t.ink))
            };

            let max_in = scoped.iter().map(|h| h.money_in_cents).max().unwrap_or(1).max(1) as f32;
            let bar_max_h = 110.0_f32;
            let mut bars = row().w_full().h(bar_max_h + 24.0).gap(12.0).items_end();
            for h in scoped.iter().rev() {
                let total_h = ((h.money_in_cents as f32 / max_in) * bar_max_h).max(14.0);
                let routed_h = ((h.routed_cents as f32 / h.money_in_cents.max(1) as f32) * total_h).max(6.0);
                let free_h = (total_h - routed_h).max(4.0);
                let short_lbl = h.date_label.strip_prefix("Paid ").unwrap_or(&h.date_label).to_string();
                bars = bars.child(
                    col()
                        .grow(1.0)
                        .gap(6.0)
                        .items_center()
                        .child(
                            col()
                                .w(28.0)
                                .gap(2.0)
                                .child(el().w(28.0).h(free_h).radius(6.0).fill(t.hover))
                                .child(el().w(28.0).h(routed_h).radius(6.0).fill(t.accent)),
                        )
                        .child(text(short_lbl).font(theme::LEGEND_LABEL).color(t.ink_muted)),
                );
            }

            let trend_card = col()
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
                        .child(text("PAYDAY TREND").font(theme::SUMMARY_LABEL).color(t.ink_muted))
                        .child(el().grow(1.0))
                        .child(
                            row()
                                .gap(10.0)
                                .items_center()
                                .child(row().gap(4.0).items_center().child(el().size(8.0, 8.0).radius(4.0).fill(t.accent)).child(text("Routed").font(theme::LEGEND_LABEL).color(t.ink_muted)))
                                .child(row().gap(4.0).items_center().child(el().size(8.0, 8.0).radius(4.0).fill(t.hover)).child(text("Free").font(theme::LEGEND_LABEL).color(t.ink_muted))),
                        ),
                )
                .child(bars);

            let max_rate_h = 64.0_f32;
            let mut rate_bars = row().w_full().h(max_rate_h + 22.0).gap(12.0).items_end();
            for h in scoped.iter().rev() {
                let rate = if h.money_in_cents > 0 {
                    ((h.money_in_cents - h.routed_cents) as f32 / h.money_in_cents as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let pct = (rate * 100.0).round() as i64;
                rate_bars = rate_bars.child(
                    col()
                        .grow(1.0)
                        .gap(4.0)
                        .items_center()
                        .child(text(format!("{pct}%")).font(theme::LEGEND_LABEL).color(t.ink_secondary))
                        .child(el().w(28.0).h((rate * max_rate_h).max(6.0)).radius(6.0).fill(t.positive_bar_soft)),
                );
            }

            let free_card = col()
                .w_full()
                .px(20.0)
                .py(16.0)
                .gap(8.0)
                .radius(22.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(text("KEPT FREE RATE").font(theme::SUMMARY_LABEL).color(t.ink_muted))
                .child(rate_bars);

            page = page
                .child(
                    row()
                        .w_full()
                        .gap(12.0)
                        .child(stat("AVG MONEY IN", format_short_money(avg_in, &s.currency)))
                        .child(stat("AVG KEPT FREE", format_short_money(avg_free, &s.currency)))
                        .child(stat("FREE RATE", format!("{free_rate}%"))),
                )
                .child(trend_card)
                .child(free_card);
        }
    }

    page
}

fn view_defaults(s: &State, t: &KinsenaTheme) -> El {
    let mut page = col()
        .grow(1.0)
        .h_full()
        .px(28.0)
        .py(20.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .items_center()
                .child(text("Defaults").font(theme::PAGE_TITLE).color(t.ink))
                .child(el().grow(1.0))
                .child(pill_action("open-add-default", "+ Default", true, t, |s| {
                    s.show_add_default = !s.show_add_default;
                    s.error = None;
                })),
        );

    if s.show_add_default {
        let cur_fund = FUND_OPTIONS[s.def_fund_idx % FUND_OPTIONS.len()];
        page = page.child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    text_input(&s.def_name_input, theme::INPUT_TEXT)
                        .key("def-name")
                        .label("Default name")
                        .placeholder("Template name", t.ink_muted)
                        .color(t.ink)
                        .grow(1.0)
                        .h(40.0)
                        .px(14.0)
                        .py(10.0)
                        .radius(12.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.def_name_input),
                )
                .child(pill_action("toggle-def-fund", funding_label(cur_fund), false, t, |s| {
                    s.def_fund_idx = (s.def_fund_idx + 1) % FUND_OPTIONS.len();
                }))
                .child(
                    text_input(&s.def_amount_input, theme::INPUT_TEXT)
                        .key("def-amount")
                        .label("Default amount")
                        .placeholder("1200.00", t.ink_muted)
                        .color(t.ink)
                        .w(108.0)
                        .h(40.0)
                        .px(14.0)
                        .py(10.0)
                        .radius(12.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focus_border(t.accent)
                        .on_edit(|s: &mut State| &mut s.def_amount_input)
                        .on_submit(|s: &mut State, _: &mut Tx| s.add_default()),
                )
                .child(pill_action("save-default-btn", "Save", true, t, |s| s.add_default())),
        );
    }

    if let Some(err) = &s.error {
        page = page.child(error_banner(err.clone(), t));
    }

    let mut list = col().w_full().radius(22.0).fill(t.surface).border(1.0, t.line);
    for (idx, d) in s.defaults.iter().enumerate() {
        let id = d.id;
        if idx > 0 {
            list = list.child(el().w_full().h(1.0).fill(t.line));
        }
        let ink = if d.active { t.ink } else { t.ink_muted };
        let mut meta_parts = vec![d.destination.clone(), funding_label(d.fund_from).to_string()];
        if let Some(day) = d.due_day {
            meta_parts.push(format!("Due {day}"));
        }
        if let Some((done, total)) = d.installments {
            meta_parts.push(format!("{done}/{total} paid"));
        }
        if let Some(bal) = d.balance_cents {
            meta_parts.push(format!("Bal {}", format_short_money(bal, &s.currency)));
        }

        list = list.child(
            row()
                .key(format!("default-{id}"))
                .w_full()
                .px(20.0)
                .py(13.0)
                .items_center()
                .gap(12.0)
                .focusable(true)
                .on_press(move |s: &mut State| s.toggle_default(id))
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(text(d.name.clone()).font(theme::ENTRY_NAME).color(ink))
                        .child(text(meta_parts.join(" · ")).font(theme::ENTRY_META).color(t.ink_muted)),
                )
                .child(
                    row()
                        .px(9.0)
                        .py(4.0)
                        .radius(999.0)
                        .fill(if d.active { t.pastel_mint } else { t.subtle })
                        .child(text(if d.active { "Active" } else { "Paused" }).font(theme::LEGEND_LABEL).color(if d.active { t.pastel_mint_ink } else { t.ink_muted })),
                )
                .child(text(format_money(d.amount_cents, &s.currency)).font(theme::ENTRY_AMOUNT).color(ink)),
        );
    }

    page.child(text("RECURRING TEMPLATES · 4 FUNDING RULES").font(theme::SUMMARY_LABEL).color(t.ink_muted)).child(list)
}

fn days_in_month(year: i32, month: u32) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
            if leap { 29 } else { 28 }
        }
        _ => 30,
    }
}

fn view_calendar(s: &State, t: &KinsenaTheme) -> El {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let d1 = s.first_payday_day;
    let d2 = s.second_payday_day;

    let mut grid = col().w_full().gap(8.0);
    for pair in (0..12).collect::<Vec<usize>>().chunks(2) {
        let mut r = row().w_full().gap(8.0);
        for &m in pair {
            let month_num = (m + 1) as u32;
            let max_d = days_in_month(s.calendar_year, month_num);
            let slot1 = d1.min(max_d);
            let slot2 = d2.min(max_d);
            let is_current = s.calendar_year == 2026 && month_num == 7;
            r = r.child(
                row()
                    .grow(1.0)
                    .px(16.0)
                    .py(11.0)
                    .gap(10.0)
                    .items_center()
                    .radius(16.0)
                    .fill(t.surface)
                    .border(if is_current { 1.5 } else { 1.0 }, if is_current { t.accent } else { t.line })
                    .child(text(MONTHS[m]).font(theme::ENTRY_NAME).color(t.ink))
                    .child(el().grow(1.0))
                    .child(
                        row()
                            .px(9.0)
                            .py(4.0)
                            .radius(10.0)
                            .fill(t.subtle)
                            .child(text(format!("{} {slot1}", MONTHS[m])).font(theme::LEGEND_LABEL).color(t.ink_secondary)),
                    )
                    .child(
                        row()
                            .px(9.0)
                            .py(4.0)
                            .radius(10.0)
                            .fill(if is_current { t.accent } else { t.subtle })
                            .child(text(format!("{} {slot2}", MONTHS[m])).font(theme::LEGEND_LABEL).color(if is_current { t.accent_ink } else { t.ink_secondary })),
                    ),
            );
        }
        grid = grid.child(r);
    }

    let switcher = row()
        .gap(6.0)
        .items_center()
        .child(
            row()
                .key("cal-prev-year")
                .size(34.0, 34.0)
                .center()
                .radius(17.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .focusable(true)
                .label("Previous year")
                .on_press(|s: &mut State| s.calendar_year -= 1)
                .child(icons::render(&icons::CHEVRON_LEFT, 16.0, t.ink)),
        )
        .child(
            row()
                .px(12.0)
                .h(34.0)
                .items_center()
                .radius(17.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(text(format!("{}", s.calendar_year)).font(theme::ENTRY_NAME).color(t.ink)),
        )
        .child(
            row()
                .key("cal-next-year")
                .size(34.0, 34.0)
                .center()
                .radius(17.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .focusable(true)
                .label("Next year")
                .on_press(|s: &mut State| s.calendar_year += 1)
                .child(icons::render(&icons::CHEVRON_RIGHT, 16.0, t.ink)),
        );

    col()
        .grow(1.0)
        .h_full()
        .px(28.0)
        .py(20.0)
        .gap(14.0)
        .child(
            row()
                .w_full()
                .items_center()
                .child(text("Calendar").font(theme::PAGE_TITLE).color(t.ink))
                .child(el().grow(1.0))
                .child(switcher),
        )
        .child(text(format!("FULL YEAR SCHEDULE · DAYS {d1} & {d2} (24 PAYDAYS)")).font(theme::SUMMARY_LABEL).color(t.ink_muted))
        .child(grid)
}

fn toggle_switch(key: &'static str, label: &'static str, on: bool, t: &KinsenaTheme, on_toggle: impl Fn(&mut State) + 'static) -> El {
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

fn view_settings(s: &State, t: &KinsenaTheme) -> El {
    let tab_btn = |key: &'static str, label: &'static str, target: SettingsTab| {
        let active = s.settings_tab == target;
        row()
            .key(key)
            .px(16.0)
            .h(32.0)
            .items_center()
            .radius(16.0)
            .fill(if active { t.accent } else { theme::transparent() })
            .focusable(true)
            .motion(motion::SNAPPY)
            .on_press(move |s: &mut State| {
                s.settings_tab = target;
                s.error = None;
            })
            .child(
                text(label)
                    .font(theme::CHIP_LABEL)
                    .color(if active { t.accent_ink } else { t.ink_secondary }),
            )
    };

    let tab_bar = row()
        .px(4.0)
        .py(4.0)
        .gap(2.0)
        .radius(20.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(tab_btn("settings-tab-appearance", "Appearance", SettingsTab::Appearance))
        .child(tab_btn("settings-tab-pay-rule", "Pay rule", SettingsTab::PayRule))
        .child(tab_btn("settings-tab-destinations", "Destinations", SettingsTab::Destinations));

    let mut page = col()
        .grow(1.0)
        .h_full()
        .px(28.0)
        .py(20.0)
        .gap(16.0)
        .child(text("Settings").font(theme::PAGE_TITLE).color(t.ink))
        .child(row().w_full().child(tab_bar).child(el().grow(1.0)));

    match s.settings_tab {
        SettingsTab::Appearance => {
            let active_pal = palettes::palette_by_id(&s.palette_id);
            let theme_mode_btn = |key: &'static str, icon: &'static rune::Icon, label: &'static str, dark: bool| {
                let active = s.dark == dark;
                let fg = if active { t.ink } else { t.ink_muted };
                row()
                    .key(key)
                    .px(12.0)
                    .h(30.0)
                    .gap(6.0)
                    .items_center()
                    .radius(15.0)
                    .fill(if active { t.surface } else { theme::transparent() })
                    .border(if active { 1.0 } else { 0.0 }, if active { t.line } else { theme::transparent() })
                    .focusable(true)
                    .on_press(move |s: &mut State| s.dark = dark)
                    .child(icons::render(icon, 14.0, fg))
                    .child(text(label).font(theme::CHIP_LABEL).color(fg))
            };

            let theme_card = row()
                .w_full()
                .px(20.0)
                .py(14.0)
                .items_center()
                .radius(22.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(text("Theme").font(theme::ENTRY_NAME).color(t.ink))
                .child(el().grow(1.0))
                .child(
                    row()
                        .px(4.0)
                        .py(4.0)
                        .gap(2.0)
                        .radius(19.0)
                        .fill(t.subtle)
                        .child(theme_mode_btn("theme-light", &icons::SUN, "Light", false))
                        .child(theme_mode_btn("theme-dark", &icons::MOON, "Dark", true)),
                );

            let switches_card = col()
                .w_full()
                .radius(22.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(
                    row()
                        .w_full()
                        .px(20.0)
                        .h(56.0)
                        .items_center()
                        .child(text("Spending").font(theme::ENTRY_NAME).color(t.ink))
                        .child(el().grow(1.0))
                        .child(toggle_switch("switch-spending", "Spending", s.spending_enabled, t, |s| {
                            s.toggle_spending_enabled();
                        })),
                )
                .child(el().w_full().h(1.0).fill(t.line))
                .child(
                    row()
                        .w_full()
                        .px(20.0)
                        .h(56.0)
                        .items_center()
                        .child(text("Toby companion").font(theme::ENTRY_NAME).color(t.ink))
                        .child(el().grow(1.0))
                        .child(toggle_switch("switch-toby", "Toby companion", s.toby_enabled, t, |s| {
                            s.toby_enabled = !s.toby_enabled;
                        })),
                );

            let sw_hero = rune::Color::srgba_u8(active_pal.hero[0], active_pal.hero[1], active_pal.hero[2], active_pal.hero[3]);
            let sw_acc = rune::Color::srgba_u8(active_pal.accent[0], active_pal.accent[1], active_pal.accent[2], active_pal.accent[3]);
            let palette_trigger = row()
                .key("palette-trigger")
                .w_full()
                .px(20.0)
                .py(14.0)
                .gap(12.0)
                .items_center()
                .radius(22.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .focusable(true)
                .on_press(|s: &mut State| s.palette_picker_open = !s.palette_picker_open)
                .child(
                    row()
                        .size(38.0, 38.0)
                        .center()
                        .radius(12.0)
                        .fill(sw_hero)
                        .child(el().size(14.0, 14.0).radius(7.0).fill(sw_acc)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(text(active_pal.name).font(theme::ENTRY_NAME).color(t.ink))
                        .child(text(active_pal.note).font(theme::ENTRY_META).color(t.ink_muted)),
                )
                .child(el().size(16.0, 16.0).radius(8.0).fill(sw_hero).border(1.0, t.line_strong))
                .child(el().size(16.0, 16.0).radius(8.0).fill(sw_acc).border(1.0, t.line_strong))
                .child(
                    text(if s.palette_picker_open { "Hide" } else { "Change" })
                        .font(theme::CHIP_LABEL)
                        .color(t.ink_muted),
                );

            page = page
                .child(theme_card)
                .child(switches_card)
                .child(text(format!("COLOR PALETTE · {}", palettes::PALETTES.len())).font(theme::SUMMARY_LABEL).color(t.ink_muted))
                .child(palette_trigger)
                .child(
                    row()
                        .w_full()
                        .px(20.0)
                        .py(14.0)
                        .items_center()
                        .radius(22.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .child(
                            col()
                                .gap(2.0)
                                .child(text("Desktop updates").font(theme::ENTRY_NAME).color(t.ink))
                                .child(text(s.update_status.clone()).font(theme::ENTRY_META).color(t.ink_muted)),
                        )
                        .child(el().grow(1.0))
                        .child(pill_action("check-updates-btn", "Check", false, t, |s| {
                            s.check_for_updates();
                        })),
                );

            if s.palette_picker_open {
                let per_page = 8usize;
                let total_pages = (palettes::PALETTES.len() + per_page - 1) / per_page;
                let page_idx = s.palette_page.min(total_pages.saturating_sub(1));
                let start = page_idx * per_page;
                let slice = &palettes::PALETTES[start..(start + per_page).min(palettes::PALETTES.len())];
                let mut grid = col().w_full().gap(8.0);
                for chunk in slice.chunks(2) {
                    let mut r = row().w_full().gap(8.0);
                    for p in chunk {
                        let pid = p.id;
                        let active = s.palette_id == p.id;
                        let sw = if s.dark { p.dark_accent } else { p.hero };
                        let sw_c = rune::Color::srgba_u8(sw[0], sw[1], sw[2], sw[3]);
                        r = r.child(
                            row()
                                .key(format!("pal-{pid}"))
                                .grow(1.0)
                                .h(40.0)
                                .px(12.0)
                                .gap(10.0)
                                .items_center()
                                .radius(14.0)
                                .fill(t.surface)
                                .border(if active { 2.0 } else { 1.0 }, if active { t.accent } else { t.line })
                                .focusable(true)
                                .on_press(move |s: &mut State| s.palette_id = pid.to_string())
                                .child(el().size(16.0, 16.0).radius(8.0).fill(sw_c))
                                .child(text(p.name).font(theme::CHIP_LABEL).color(t.ink)),
                        );
                    }
                    grid = grid.child(r);
                }
                page = page
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .gap(8.0)
                            .child(text(format!("Page {} of {}", page_idx + 1, total_pages)).font(theme::ENTRY_META).color(t.ink_muted))
                            .child(el().grow(1.0))
                            .child(pill_action("pal-prev", "Prev", false, t, move |s| {
                                s.palette_page = if s.palette_page == 0 { total_pages - 1 } else { s.palette_page - 1 };
                            }))
                            .child(pill_action("pal-next", "Next", false, t, move |s| {
                                s.palette_page = (s.palette_page + 1) % total_pages;
                            })),
                    )
                    .child(grid);
            }
        }
        SettingsTab::PayRule => {
            let cur_card = row()
                .w_full()
                .px(20.0)
                .py(14.0)
                .items_center()
                .radius(22.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(
                    col()
                        .gap(2.0)
                        .child(text("Currency").font(theme::ENTRY_NAME).color(t.ink))
                        .child(text("Display symbol for amounts").font(theme::ENTRY_META).color(t.ink_muted)),
                )
                .child(el().grow(1.0))
                .child(
                    row()
                        .key("currency-cycle")
                        .px(14.0)
                        .h(36.0)
                        .items_center()
                        .radius(12.0)
                        .fill(t.subtle)
                        .focusable(true)
                        .on_press(|s: &mut State| s.cycle_currency())
                        .child(text(s.currency.clone()).font(theme::CHIP_LABEL).color(t.ink)),
                );

            let rule_card = col()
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
                        .gap(12.0)
                        .child(
                            col()
                                .grow(1.0)
                                .gap(6.0)
                                .child(text("First payday").font(theme::ENTRY_META).color(t.ink_muted))
                                .child(
                                    row()
                                        .w_full()
                                        .h(42.0)
                                        .px(14.0)
                                        .items_center()
                                        .radius(12.0)
                                        .fill(t.subtle)
                                        .child(text(format!("Day {}", s.first_payday_day)).font(theme::ENTRY_NAME).color(t.ink)),
                                ),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .gap(6.0)
                                .child(text("Second payday").font(theme::ENTRY_META).color(t.ink_muted))
                                .child(
                                    row()
                                        .w_full()
                                        .h(42.0)
                                        .px(14.0)
                                        .items_center()
                                        .radius(12.0)
                                        .fill(t.subtle)
                                        .child(text(format!("Day {}", s.second_payday_day)).font(theme::ENTRY_NAME).color(t.ink)),
                                ),
                        ),
                );

            page = page
                .child(cur_card)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .child(text("PAY RULE").font(theme::SUMMARY_LABEL).color(t.ink_muted))
                        .child(el().grow(1.0))
                        .child(pill_action("goto-calendar", "View full-year pay calendar", false, t, |s| {
                            s.tab = Tab::Calendar;
                        })),
                )
                .child(rule_card);
        }
        SettingsTab::Destinations => {
            let acc_count = s.destinations.iter().filter(|d| d.kind == "ACCOUNT").count();
            let bil_count = s.destinations.len() - acc_count;
            let filtered: Vec<&DestinationRow> = s
                .destinations
                .iter()
                .filter(|d| s.dest_filter == "ALL" || d.kind == s.dest_filter)
                .collect();

            let filter_btn = |key: &'static str, label: String, id: &'static str| {
                let active = s.dest_filter == id;
                row()
                    .key(key)
                    .px(12.0)
                    .h(30.0)
                    .items_center()
                    .radius(15.0)
                    .fill(if active { t.accent } else { t.subtle })
                    .focusable(true)
                    .on_press(move |s: &mut State| s.dest_filter = id)
                    .child(text(label).font(theme::CHIP_LABEL).color(if active { t.accent_ink } else { t.ink_secondary }))
            };

            let mut list = col().w_full();
            for (idx, d) in filtered.iter().enumerate() {
                if idx > 0 {
                    list = list.child(el().w_full().h(1.0).fill(t.line));
                }
                let id = d.id;
                list = list.child(
                    row()
                        .key(format!("dest-{id}"))
                        .w_full()
                        .py(12.0)
                        .items_center()
                        .gap(10.0)
                        .child(
                            col()
                                .grow(1.0)
                                .gap(1.0)
                                .child(text(d.name.clone()).font(theme::ENTRY_NAME).color(t.ink))
                                .child(text(if d.kind == "ACCOUNT" { "Account" } else { "Biller" }).font(theme::ENTRY_META).color(t.ink_muted)),
                        )
                        .child(
                            row()
                                .key(format!("del-dest-{id}"))
                                .px(8.0)
                                .py(4.0)
                                .radius(8.0)
                                .focusable(true)
                                .on_press(move |s: &mut State| s.delete_destination(id))
                                .child(text("×").font(theme::ENTRY_NAME).color(t.ink_muted)),
                        ),
                );
            }

            let card = col()
                .w_full()
                .px(20.0)
                .py(18.0)
                .gap(14.0)
                .radius(22.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(
                            text_input(&s.dest_name_input, theme::INPUT_TEXT)
                                .key("dest-name-input")
                                .label("Destination name")
                                .placeholder("e.g. BDO Savings or Meralco", t.ink_muted)
                                .color(t.ink)
                                .grow(1.0)
                                .h(40.0)
                                .px(14.0)
                                .py(10.0)
                                .radius(12.0)
                                .fill(t.subtle)
                                .border(1.0, t.line)
                                .focus_border(t.ink)
                                .on_edit(|s: &mut State| &mut s.dest_name_input)
                                .on_submit(|s: &mut State, _: &mut Tx| s.add_destination()),
                        )
                        .child(pill_action("dest-kind-toggle", if s.dest_new_kind == "ACCOUNT" { "Account" } else { "Biller" }, false, t, |s| {
                            s.dest_new_kind = if s.dest_new_kind == "ACCOUNT" { "BILLER" } else { "ACCOUNT" };
                        }))
                        .child(pill_action("add-dest-btn", "+ Add", true, t, |s| s.add_destination())),
                )
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .child(filter_btn("dest-filter-all", format!("All ({})", s.destinations.len()), "ALL"))
                        .child(filter_btn("dest-filter-acc", format!("Accounts ({acc_count})"), "ACCOUNT"))
                        .child(filter_btn("dest-filter-bil", format!("Billers ({bil_count})"), "BILLER")),
                )
                .child(list);

            if let Some(err) = &s.error {
                page = page.child(error_banner(err.clone(), t));
            }
            page = page.child(card);
        }
    }

    page
}

fn view_login(s: &State, t: &KinsenaTheme) -> El {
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
                .placeholder("owner", t.ink_muted)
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
    );

    col().w_full().h_full().center().fill(t.canvas).px(28.0).py(28.0).child(card)
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let t = theme::theme(&s.palette_id, s.dark);
    if s.tab == Tab::Login {
        return view_login(s, &t);
    }
    let body = match s.tab {
        Tab::Payday => view_payday(s, &t),
        Tab::Spending => view_spending(s, &t),
        Tab::History => view_history(s, &t),
        Tab::Defaults => view_defaults(s, &t),
        Tab::Calendar => view_calendar(s, &t),
        Tab::Settings => view_settings(s, &t),
        Tab::Login => unreachable!(),
    };
    row().w_full().h_full().fill(t.canvas).child(view_sidebar(s, &t)).child(body)
}

fn setup(s: &mut State, waker: Waker) {
    s.waker = Some(waker);
}

fn poll(s: &mut State, _now: f64, _tx: &mut Tx) -> bool {
    let mut changed = false;
    while let Ok(event) = s.rx.try_recv() {
        changed = true;
        s.busy = false;
        s.status.clear();
        match event {
            WorkerEvent::SignedIn {
                origin,
                token,
                snapshot,
            } => {
                s.session_origin = Some(origin);
                s.session_token = Some(token);
                s.pass_input = TextEdit::new("");
                s.mode = Mode::Live;
                s.error = None;
                s.apply_snapshot(snapshot);
                s.tab = Tab::Payday;
            }
            WorkerEvent::Refreshed(snapshot) => {
                s.error = None;
                s.apply_snapshot(snapshot);
            }
            WorkerEvent::UpdateChecked(msg) => {
                s.update_status = msg;
            }
            WorkerEvent::Error(msg) => {
                s.error = Some(msg);
            }
        }
    }
    changed
}

fn main() {
    rune::run(AppSpec::<State> {
        fonts: BUNDLED_FONTS,
        scenes: &[
            ("payday", |s| s.tab = Tab::Payday),
            ("payday-light", |s| {
                s.dark = false;
                s.tab = Tab::Payday;
            }),
            ("spending", |s| s.tab = Tab::Spending),
            ("history", |s| s.tab = Tab::History),
            ("history-insights", |s| {
                s.tab = Tab::History;
                s.history_tab = HistoryTab::Insights;
            }),
            ("defaults", |s| s.tab = Tab::Defaults),
            ("calendar", |s| s.tab = Tab::Calendar),
            ("settings", |s| {
                s.tab = Tab::Settings;
                s.settings_tab = SettingsTab::Appearance;
            }),
            ("settings-pay-rule", |s| {
                s.tab = Tab::Settings;
                s.settings_tab = SettingsTab::PayRule;
            }),
            ("settings-destinations", |s| {
                s.tab = Tab::Settings;
                s.settings_tab = SettingsTab::Destinations;
            }),
            ("login", |s| s.tab = Tab::Login),
        ],
        setup: Some(setup),
        poll: Some(poll),
        ..AppSpec::new("Kinsena", (980.0, 680.0), State::default, view)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn paying_a_reserved_bill_does_not_reduce_spending_budget() {
        let env = Env { system_dark: true, scale: 2.0 };
        let mut rt = Runtime::new(State::default(), view, (980.0, 680.0), env);
        rt.frame(0.0);

        assert_eq!(rt.state.spending_left_cents(), 715_100);
        assert_eq!(rt.state.daily_allowance_cents(), 59_591);

        let (x, y) = rt.find("bill-4").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);

        assert!(rt.state.bills.iter().find(|b| b.id == 4).unwrap().paid);
        assert_eq!(rt.state.spending_left_cents(), 715_100);
    }

    #[test]
    fn adding_expense_reduces_spending_and_floors_daily_allowance() {
        let env = Env { system_dark: true, scale: 2.0 };
        let mut rt = Runtime::new(State::default(), view, (980.0, 680.0), env);
        rt.frame(0.0);

        let (sx, sy) = rt.find("nav-Spending").unwrap();
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(1.0 / 60.0);

        rt.state.exp_name_input = TextEdit::new("Lunch");
        rt.state.exp_amount_input = TextEdit::new("180.00");
        let (ax, ay) = rt.find("add-expense-btn").unwrap();
        rt.pointer_down(ax, ay);
        rt.pointer_up(ax, ay);
        rt.frame(1.0 / 60.0);

        assert_eq!(rt.state.spending_left_cents(), 697_100);
        assert_eq!(rt.state.daily_allowance_cents(), 58_091);
    }

    #[test]
    fn all_42_palettes_resolve_in_light_and_dark() {
        assert_eq!(palettes::PALETTES.len(), 42);
        for p in palettes::PALETTES {
            let _light = theme::theme(p.id, false);
            let _dark = theme::theme(p.id, true);
        }
        assert_eq!(funding_label("EVERY"), "Split monthly");
        assert_eq!(funding_label("BEFORE_DUE"), "Before due date");
    }

    #[test]
    fn payday_income_and_item_management_updates_totals() {
        let mut s = State::default();
        let before_free = s.unallocated_cents();
        s.income_amount_input = TextEdit::new("2500.00");
        s.add_income();
        assert_eq!(s.unallocated_cents(), before_free + 250_000);

        s.item_name_input = TextEdit::new("Water");
        s.item_amount_input = TextEdit::new("500.00");
        s.add_item();
        assert_eq!(s.unallocated_cents(), before_free + 200_000);
    }

    #[test]
    fn can_navigate_all_primary_tabs() {
        let env = Env { system_dark: true, scale: 2.0 };
        let mut rt = Runtime::new(State::default(), view, (980.0, 680.0), env);
        rt.frame(0.0);
        for label in ["nav-History", "nav-Defaults", "nav-Calendar", "nav-Settings", "nav-Spending", "nav-Payday"] {
            let (x, y) = rt.find(label).unwrap();
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(1.0 / 60.0);
        }
        assert!(rt.state.tab == Tab::Payday);
    }

    #[test]
    fn skip_excludes_bill_from_totals_and_prevents_toggle_paid() {
        let mut s = State::default();
        let before_planned = s.planned_cents();
        s.toggle_skip_bill(4); // Electricity: ₱2,500.00
        assert_eq!(s.planned_cents(), before_planned - 250_000);
        s.toggle_bill(4);
        assert!(!s.bills.iter().find(|b| b.id == 4).unwrap().paid);
        s.toggle_skip_bill(4); // Restore
        assert_eq!(s.planned_cents(), before_planned);
    }

    #[test]
    fn leap_years_and_all_four_funding_labels_hold() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(funding_label("BEFORE_DUE"), "Before due date");
        assert_eq!(funding_label("MID_MONTH"), "Mid month");
        assert_eq!(funding_label("MONTH_END"), "End of month");
        assert_eq!(funding_label("EVERY"), "Split monthly");
    }

    #[test]
    fn destinations_and_logout_clear_sensitive_state() {
        let mut s = State::default();
        s.dest_name_input = TextEdit::new("BDO Savings");
        s.dest_new_kind = "ACCOUNT";
        s.add_destination();
        let id = s.destinations.last().unwrap().id;
        assert_eq!(s.destinations.last().unwrap().name, "BDO Savings");
        s.delete_destination(id);
        assert!(!s.destinations.iter().any(|d| d.id == id));

        s.session_origin = Some("https://kinsena.example.com".into());
        s.session_token = Some("secret-token".into());
        s.pass_input = TextEdit::new("secret-pass");
        s.mode = Mode::Live;
        s.logout();
        assert!(s.session_origin.is_none());
        assert!(s.session_token.is_none());
        assert!(s.pass_input.text.is_empty());
        assert!(s.mode == Mode::Demo);
        assert!(s.tab == Tab::Login);
    }

    #[test]
    fn money_formatting_handles_zero_and_negatives() {
        assert_eq!(format_money(0, "PHP"), "₱0.00");
        assert_eq!(format_money(-5_025, "PHP"), "-₱50.25");
        assert_eq!(format_short_money(15_000_00, "PHP"), "₱15k");
        assert_eq!(format_short_money(-2_500_00, "USD"), "-$2.5k");
    }
}
