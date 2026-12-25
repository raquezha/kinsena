#![forbid(unsafe_code)]

mod api;

use api::WorkspaceSnapshot;
use rune::tok::{self, TextStyle, motion, type_};
use rune::{AppSpec, Color, Cx, El, TextEdit, Tx, Waker, col, el, row, text, text_input};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

const DISPLAY_STYLE: TextStyle = TextStyle::new(30.0, 700.0);
const PAGE_TITLE_STYLE: TextStyle = TextStyle::new(19.0, 700.0);
const BODY_STRONG: TextStyle = TextStyle::new(13.5, 600.0);

fn accent_ink() -> Color {
    Color::srgba_u8(15, 23, 42, 255)
}
fn transparent() -> Color {
    Color::srgba_u8(0, 0, 0, 0)
}
fn danger_color() -> Color {
    Color::srgba_u8(248, 113, 113, 255)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Login,
    Payday,
    Spending,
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
    revision: i64,
}

#[derive(Clone)]
struct ExpenseRow {
    name: String,
    meta: String,
    amount_cents: i64,
}

enum WorkerEvent {
    SignedIn {
        origin: String,
        token: String,
        snapshot: WorkspaceSnapshot,
    },
    Refreshed(WorkspaceSnapshot),
    Error(String),
}

struct State {
    dark: bool,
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
    payday_title: String,
    received_cents: i64,
    bills: Vec<BillRow>,

    // Spending state.
    budget_cents: i64,
    days_left: i64,
    expenses: Vec<ExpenseRow>,
    exp_amount_input: TextEdit,
    exp_name_input: TextEdit,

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
            tab: Tab::Payday,
            mode: Mode::Demo,
            busy: false,
            status: String::new(),
            error: None,
            currency: "PHP".into(),
            spending_enabled: true,

            server_input: TextEdit::new("https://kinsena.example.com"),
            user_input: TextEdit::new(""),
            pass_input: TextEdit::new(""),
            session_origin: None,
            session_token: None,

            payday_title: "July 15 Payday".into(),
            received_cents: 5_000_000, // ₱50,000.00
            bills: vec![
                BillRow { id: 1, name: "Rent".into(), subtitle: "Landlord".into(), amount_cents: 1_200_000, paid: true, revision: 0 },
                BillRow { id: 2, name: "Emergency savings".into(), subtitle: "High-yield".into(), amount_cents: 1_000_000, paid: true, revision: 0 },
                BillRow { id: 3, name: "Credit card".into(), subtitle: "Bank".into(), amount_cents: 800_000, paid: false, revision: 0 },
                BillRow { id: 4, name: "Electricity".into(), subtitle: "Meralco".into(), amount_cents: 250_000, paid: false, revision: 0 },
                BillRow { id: 5, name: "Internet".into(), subtitle: "Fiber".into(), amount_cents: 150_000, paid: false, revision: 0 },
                BillRow { id: 6, name: "Mobile".into(), subtitle: "Telco".into(), amount_cents: 100_000, paid: false, revision: 0 },
            ],

            budget_cents: 1_200_000, // ₱12,000.00
            days_left: 12,
            expenses: vec![
                ExpenseRow { name: "Groceries".into(), meta: "Food · Jul 16".into(), amount_cents: 284_900 },
                ExpenseRow { name: "Grab ride".into(), meta: "Transport · Jul 17".into(), amount_cents: 45_000 },
                ExpenseRow { name: "Coffee & lunch".into(), meta: "Food · Jul 18".into(), amount_cents: 155_000 },
            ],
            exp_amount_input: TextEdit::new(""),
            exp_name_input: TextEdit::new(""),

            tx,
            rx,
            waker: None,
        }
    }
}

impl State {
    fn planned_cents(&self) -> i64 {
        self.bills.iter().map(|b| b.amount_cents).sum()
    }

    fn routed_cents(&self) -> i64 {
        self.bills.iter().filter(|b| b.paid).map(|b| b.amount_cents).sum()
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

    /// Integer floor division matching the Blood `daily()` experiment.
    fn daily_allowance_cents(&self) -> i64 {
        let remaining = self.spending_left_cents();
        if self.days_left <= 0 || remaining <= 0 {
            0
        } else {
            remaining / self.days_left
        }
    }

    fn apply_snapshot(&mut self, snap: WorkspaceSnapshot) {
        self.currency = snap.currency;
        self.spending_enabled = snap.spending_enabled;

        if let Some(detail) = snap.payday_detail {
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
                .filter(|i| i.decision != "SKIPPED")
                .map(|i| {
                    let amount_cents = i.effective_amount();
                    BillRow {
                        id: i.id,
                        name: i.name,
                        subtitle: i.decision,
                        amount_cents,
                        paid: i.is_done,
                        revision: i.revision,
                    }
                })
                .collect();
        } else {
            self.payday_title = "No open payday".into();
            self.received_cents = 0;
            self.bills.clear();
        }

        if let Some(b) = snap.budgets.first() {
            self.budget_cents = b.amount;
        } else {
            self.budget_cents = 0;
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
                    name: title,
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

        if self.mode == Mode::Demo {
            self.expenses.push(ExpenseRow {
                name: display_name,
                meta: "Food · Jul 19".into(),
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
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let res = api::create_expense(&origin, &token, cents, "Food", &display_name, "2026-12-25")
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

fn format_money(cents: i64, currency: &str) -> String {
    let sym = match currency {
        "USD" => "$",
        "EUR" => "€",
        "GBP" => "£",
        "JPY" => "¥",
        _ => "₱",
    };
    let neg = cents < 0;
    let abs = cents.unsigned_abs();
    let whole = abs / 100;
    let frac = abs % 100;
    let digits = whole.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let grouped: String = grouped.chars().rev().collect();
    if neg {
        format!("-{sym}{grouped}.{frac:02}")
    } else {
        format!("{sym}{grouped}.{frac:02}")
    }
}

fn nav_button(label: &'static str, target: Tab, active: bool, t: &tok::Theme, accent: Color) -> El {
    let bg = if active { accent } else { transparent() };
    let fg = if active { accent_ink() } else { t.text_secondary };
    row()
        .key(format!("nav-{label}"))
        .w_full()
        .h(38.0)
        .px(12.0)
        .items_center()
        .radius(10.0)
        .fill(bg)
        .focusable(true)
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut State| {
            s.error = None;
            s.tab = target;
        })
        .child(text(label).font(type_::TITLE).color(fg))
}

fn view_sidebar(s: &State, t: &tok::Theme, accent: Color) -> El {
    let mut side = col()
        .w(210.0)
        .h_full()
        .px(16.0)
        .py(16.0)
        .gap(6.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .child(
            row()
                .items_center()
                .gap(10.0)
                .pb(18.0)
                .child(
                    row()
                        .size(32.0, 32.0)
                        .center()
                        .radius(8.0)
                        .fill(accent)
                        .child(text("15").font(BODY_STRONG).color(accent_ink())),
                )
                .child(text("kinsena").font(PAGE_TITLE_STYLE).color(t.text)),
        )
        .child(nav_button("Payday", Tab::Payday, s.tab == Tab::Payday, t, accent));

    if s.spending_enabled {
        side = side.child(nav_button("Spending", Tab::Spending, s.tab == Tab::Spending, t, accent));
    }

    side = side
        .child(nav_button("Connect", Tab::Login, s.tab == Tab::Login, t, accent))
        .child(el().grow(1.0));

    if s.mode == Mode::Live {
        side = side.child(
            row()
                .key("logout-btn")
                .w_full()
                .h(34.0)
                .px(12.0)
                .items_center()
                .radius(10.0)
                .focusable(true)
                .on_press(|s: &mut State| s.logout())
                .child(text("Log out").font(type_::LABEL).color(danger_color())),
        );
    }

    side.child(
        row()
            .key("theme-toggle")
            .w_full()
            .h(34.0)
            .px(12.0)
            .items_center()
            .radius(10.0)
            .fill(t.bg)
            .border(1.0, t.card_border)
            .focusable(true)
            .on_press(|s: &mut State| s.dark = !s.dark)
            .child(
                text(if s.dark { "Light mode" } else { "Dark mode" })
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            ),
    )
}

fn view_payday(s: &State, t: &tok::Theme, accent: Color) -> El {
    let planned = s.planned_cents();
    let routed = s.routed_cents();
    let unallocated = s.unallocated_cents();
    let progress = if planned > 0 {
        (routed as f32 / planned as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let hero = col()
        .w_full()
        .px(22.0)
        .py(22.0)
        .gap(10.0)
        .radius(20.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .child(text("LEFT AFTER BILLS").font(type_::SECTION).color(t.text_secondary))
        .child(text(format_money(unallocated, &s.currency)).font(DISPLAY_STYLE).color(t.text))
        .child(
            text(format!(
                "{} in · {} planned · {} routed",
                format_money(s.received_cents, &s.currency),
                format_money(planned, &s.currency),
                format_money(routed, &s.currency)
            ))
            .font(type_::LABEL)
            .color(t.text_secondary),
        )
        .child(
            el().w_full()
                .h(8.0)
                .radius(4.0)
                .fill(t.control_track)
                .child(
                    el().key("payday-progress")
                        .h(8.0)
                        .w(progress * 668.0)
                        .radius(4.0)
                        .fill(accent)
                        .motion(motion::SNAPPY),
                ),
        );

    let mut list = col()
        .w_full()
        .radius(18.0)
        .fill(t.card)
        .border(1.0, t.card_border);

    for (idx, bill) in s.bills.iter().enumerate() {
        let id = bill.id;
        if idx > 0 {
            list = list.child(el().w_full().h(1.0).fill(t.separator));
        }
        let check = row()
            .key(format!("check-{id}"))
            .size(22.0, 22.0)
            .center()
            .radius(11.0)
            .fill(if bill.paid { accent } else { transparent() })
            .border(1.5, if bill.paid { accent } else { t.indicator })
            .child(
                text(if bill.paid { "✓" } else { "" })
                    .font(type_::LABEL)
                    .color(accent_ink()),
            );

        let r = row()
            .key(format!("bill-{id}"))
            .w_full()
            .px(18.0)
            .py(13.0)
            .items_center()
            .gap(12.0)
            .focusable(true)
            .on_press(move |s: &mut State| s.toggle_bill(id))
            .child(check)
            .child(
                col()
                    .grow(1.0)
                    .gap(2.0)
                    .child(
                        text(bill.name.clone())
                            .font(BODY_STRONG)
                            .color(if bill.paid { t.text_secondary } else { t.text }),
                    )
                    .child(text(bill.subtitle.clone()).font(type_::LABEL).color(t.text_secondary)),
            )
            .child(
                text(format_money(bill.amount_cents, &s.currency))
                    .font(BODY_STRONG)
                    .color(if bill.paid { t.text_secondary } else { t.text }),
            );
        list = list.child(r);
    }

    let badge = if s.mode == Mode::Demo { "Demo · Mika" } else { "Live server" };

    col()
        .grow(1.0)
        .h_full()
        .px(28.0)
        .py(28.0)
        .gap(18.0)
        .child(
            row()
                .w_full()
                .items_center()
                .child(text(s.payday_title.clone()).font(PAGE_TITLE_STYLE).color(t.text))
                .child(el().grow(1.0))
                .child(text(badge).font(type_::LABEL).color(t.text_secondary)),
        )
        .child(hero)
        .child(text("CHECKLIST").font(type_::SECTION).color(t.text_secondary))
        .child(list)
}

fn view_spending(s: &State, t: &tok::Theme, accent: Color) -> El {
    let spent = s.spent_cents();
    let left = s.spending_left_cents();
    let daily = s.daily_allowance_cents();
    let ratio = if s.budget_cents > 0 {
        (spent as f32 / s.budget_cents as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let hero = col()
        .w_full()
        .px(22.0)
        .py(22.0)
        .gap(10.0)
        .radius(20.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .child(text("BUDGET LEFT").font(type_::SECTION).color(t.text_secondary))
        .child(text(format_money(left, &s.currency)).font(DISPLAY_STYLE).color(t.text))
        .child(
            text(format!(
                "{} spent of {}",
                format_money(spent, &s.currency),
                format_money(s.budget_cents, &s.currency)
            ))
            .font(type_::LABEL)
            .color(t.text_secondary),
        )
        .child(
            el().w_full()
                .h(8.0)
                .radius(4.0)
                .fill(t.control_track)
                .child(
                    el().key("spending-progress")
                        .h(8.0)
                        .w(ratio * 668.0)
                        .radius(4.0)
                        .fill(accent)
                        .motion(motion::SNAPPY),
                ),
        )
        .child(
            row()
                .w_full()
                .pt(4.0)
                .child(
                    text(format!("{} / day", format_money(daily, &s.currency)))
                        .font(BODY_STRONG)
                        .color(t.text),
                )
                .child(el().grow(1.0))
                .child(
                    text(format!("{} days left", s.days_left))
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                ),
        );

    let add_bar = row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(
            text_input(&s.exp_name_input, type_::BODY)
                .key("exp-name")
                .label("Merchant")
                .placeholder("Lunch or coffee", t.text_secondary)
                .color(t.text)
                .grow(1.0)
                .h(38.0)
                .px(12.0)
                .py(9.0)
                .radius(12.0)
                .fill(t.card)
                .border(1.0, t.card_border)
                .focus_border(accent)
                .on_edit(|s: &mut State| &mut s.exp_name_input),
        )
        .child(
            text_input(&s.exp_amount_input, type_::BODY)
                .key("exp-amount")
                .label("Amount")
                .placeholder("180.00", t.text_secondary)
                .color(t.text)
                .w(120.0)
                .h(38.0)
                .px(12.0)
                .py(9.0)
                .radius(12.0)
                .fill(t.card)
                .border(1.0, t.card_border)
                .focus_border(accent)
                .on_edit(|s: &mut State| &mut s.exp_amount_input)
                .on_submit(|s: &mut State, _: &mut Tx| s.add_expense()),
        )
        .child(
            row()
                .key("add-expense-btn")
                .h(38.0)
                .px(16.0)
                .items_center()
                .radius(19.0)
                .fill(accent)
                .focusable(true)
                .on_press(|s: &mut State| s.add_expense())
                .child(text("Add").font(BODY_STRONG).color(accent_ink())),
        );

    let mut list = col()
        .w_full()
        .radius(18.0)
        .fill(t.card)
        .border(1.0, t.card_border);

    for (idx, exp) in s.expenses.iter().rev().enumerate() {
        if idx > 0 {
            list = list.child(el().w_full().h(1.0).fill(t.separator));
        }
        let sign = if exp.amount_cents < 0 { "+" } else { "-" };
        list = list.child(
            row()
                .key(format!("exp-{idx}-{}", exp.name))
                .w_full()
                .px(18.0)
                .py(13.0)
                .items_center()
                .gap(12.0)
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(text(exp.name.clone()).font(BODY_STRONG).color(t.text))
                        .child(text(exp.meta.clone()).font(type_::LABEL).color(t.text_secondary)),
                )
                .child(
                    text(format!("{sign}{}", format_money(exp.amount_cents.abs(), &s.currency)))
                        .font(BODY_STRONG)
                        .color(t.text),
                ),
        );
    }

    let mut page = col()
        .grow(1.0)
        .h_full()
        .px(28.0)
        .py(28.0)
        .gap(16.0)
        .child(text("Spending").font(PAGE_TITLE_STYLE).color(t.text))
        .child(hero)
        .child(add_bar);

    if let Some(err) = &s.error {
        page = page.child(text(err.clone()).font(type_::LABEL).color(danger_color()));
    }

    page.child(text("ENTRIES").font(type_::SECTION).color(t.text_secondary))
        .child(list)
}

fn view_login(s: &State, t: &tok::Theme, accent: Color) -> El {
    let mut card = col()
        .w(380.0)
        .px(26.0)
        .py(26.0)
        .gap(12.0)
        .radius(22.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .child(
            row()
                .items_center()
                .gap(10.0)
                .child(
                    row()
                        .size(36.0, 36.0)
                        .center()
                        .radius(10.0)
                        .fill(accent)
                        .child(text("15").font(BODY_STRONG).color(accent_ink())),
                )
                .child(text("kinsena").font(PAGE_TITLE_STYLE).color(t.text)),
        )
        .child(
            text("Connect to your Kinsena server.")
                .font(type_::BODY)
                .color(t.text_secondary),
        )
        .child(text("SERVER ADDRESS").font(type_::SECTION).color(t.text_secondary))
        .child(
            text_input(&s.server_input, type_::BODY)
                .key("server-input")
                .label("Server address")
                .placeholder("https://kinsena.example.com", t.text_secondary)
                .color(t.text)
                .w_full()
                .h(38.0)
                .px(12.0)
                .py(9.0)
                .radius(12.0)
                .fill(t.bg)
                .border(1.0, t.card_border)
                .focus_border(accent)
                .on_edit(|s: &mut State| &mut s.server_input),
        )
        .child(text("USERNAME (OPTIONAL FOR OWNER)").font(type_::SECTION).color(t.text_secondary))
        .child(
            text_input(&s.user_input, type_::BODY)
                .key("user-input")
                .label("Username")
                .placeholder("Leave blank for owner", t.text_secondary)
                .color(t.text)
                .w_full()
                .h(38.0)
                .px(12.0)
                .py(9.0)
                .radius(12.0)
                .fill(t.bg)
                .border(1.0, t.card_border)
                .focus_border(accent)
                .on_edit(|s: &mut State| &mut s.user_input),
        )
        .child(text("PASSPHRASE").font(type_::SECTION).color(t.text_secondary))
        .child(
            text_input(&s.pass_input, type_::BODY)
                .key("pass-input")
                .label("Passphrase")
                .placeholder("Enter passphrase", t.text_secondary)
                .color(t.text)
                .w_full()
                .h(38.0)
                .px(12.0)
                .py(9.0)
                .radius(12.0)
                .fill(t.bg)
                .border(1.0, t.card_border)
                .focus_border(accent)
                .on_edit(|s: &mut State| &mut s.pass_input)
                .on_submit(|s: &mut State, _: &mut Tx| s.start_login()),
        );

    if let Some(err) = &s.error {
        card = card.child(text(err.clone()).font(type_::LABEL).color(danger_color()));
    } else if !s.status.is_empty() {
        card = card.child(text(s.status.clone()).font(type_::LABEL).color(t.text_secondary));
    }

    card = card
        .child(
            row()
                .key("signin-btn")
                .w_full()
                .h(42.0)
                .center()
                .radius(21.0)
                .fill(accent)
                .focusable(true)
                .on_press(|s: &mut State| s.start_login())
                .child(
                    text(if s.busy { "Signing in..." } else { "Sign in" })
                        .font(BODY_STRONG)
                        .color(accent_ink()),
                ),
        )
        .child(
            row()
                .key("demo-btn")
                .w_full()
                .h(38.0)
                .center()
                .radius(19.0)
                .fill(t.bg)
                .border(1.0, t.card_border)
                .focusable(true)
                .on_press(|s: &mut State| {
                    let dark = s.dark;
                    let tx = s.tx.clone();
                    let waker = s.waker.clone();
                    *s = State::default();
                    s.dark = dark;
                    s.tx = tx;
                    s.waker = waker;
                    s.tab = Tab::Payday;
                })
                .child(
                    text("Open offline demo (Mika)")
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                ),
        );

    col().grow(1.0).h_full().center().px(28.0).py(28.0).child(card)
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let t = tok::theme(s.dark);
    let accent = tok::accent(0, s.dark);
    let body = match s.tab {
        Tab::Login => view_login(s, &t, accent),
        Tab::Payday => view_payday(s, &t, accent),
        Tab::Spending => view_spending(s, &t, accent),
    };
    row().w_full().h_full().fill(t.bg).child(view_sidebar(s, &t, accent)).child(body)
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
            WorkerEvent::Error(msg) => {
                s.error = Some(msg);
            }
        }
    }
    changed
}

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[
            ("payday", |s| s.tab = Tab::Payday),
            ("spending", |s| s.tab = Tab::Spending),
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
}
