#![forbid(unsafe_code)]

mod api;
mod theme;

use api::WorkspaceSnapshot;
use rune::tok::motion;
use rune::{AppSpec, Cx, El, TextEdit, Tx, Waker, col, el, row, text, text_input};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use theme::KinsenaTheme;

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

    fn unpaid_cents(&self) -> i64 {
        self.bills.iter().filter(|b| !b.paid).map(|b| b.amount_cents).sum()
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

        self.budget_cents = snap.budgets.first().map(|b| b.amount).unwrap_or(0);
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

/// Faithful Kinsena mark: hero-bg rounded square, bold 15, mint 30 pill.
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

/// Matches `web/src/lib/dashboard.tsx` `summaryAmount`: muted symbol, bold whole, muted cents.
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

fn nav_button(label: &'static str, target: Tab, active: bool, t: &KinsenaTheme) -> El {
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
        .h(40.0)
        .px(12.0)
        .items_center()
        .radius(13.0)
        .fill(bg)
        .focusable(true)
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut State| {
            s.error = None;
            s.tab = target;
        })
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
                .pb(20.0)
                .child(brand_logo(32.0, t))
                .child(text("kinsena").font(theme::BRAND_WORDMARK).color(t.ink)),
        )
        .child(nav_button("Payday", Tab::Payday, s.tab == Tab::Payday, t));

    if s.spending_enabled {
        side = side.child(nav_button("Spending", Tab::Spending, s.tab == Tab::Spending, t));
    }

    side = side
        .child(nav_button("Connect", Tab::Login, s.tab == Tab::Login, t))
        .child(el().grow(1.0));

    if s.mode == Mode::Live {
        side = side.child(
            row()
                .key("logout-btn")
                .w_full()
                .h(36.0)
                .px(12.0)
                .items_center()
                .radius(12.0)
                .focusable(true)
                .on_press(|s: &mut State| s.logout())
                .child(text("Log out").font(theme::SMALL_LABEL).color(t.danger)),
        );
    }

    let sidebar_body = side.child(
        row()
            .key("theme-toggle")
            .w_full()
            .h(36.0)
            .px(12.0)
            .items_center()
            .radius(12.0)
            .fill(t.subtle)
            .focusable(true)
            .on_press(|s: &mut State| s.dark = !s.dark)
            .child(
                text(if s.dark { "Light mode" } else { "Dark mode" })
                    .font(theme::SMALL_LABEL)
                    .color(t.ink_secondary),
            ),
    );

    // Web sidebar uses a single right hairline divider (`border-r`), not a full box border.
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

    // 3-part segmented paycheck bar matching `web/src/app/(app)/page.tsx`
    let bar_total = s.received_cents.max(planned).max(1) as f32;
    let track_w = 636.0_f32; // inner usable width inside 980px window - 239px sidebar - 56px pad - 48px card pad
    let paid_w = if routed > 0 {
        ((routed as f32 / bar_total) * track_w).max(12.0)
    } else {
        0.0
    };
    let unpaid_w = if unpaid > 0 {
        ((unpaid as f32 / bar_total) * track_w).max(12.0)
    } else {
        0.0
    };
    let free_w = if free > 0 {
        ((free as f32 / bar_total) * track_w).max(12.0)
    } else {
        0.0
    };

    let mut seg_bar = row()
        .w_full()
        .h(12.0)
        .px(2.0)
        .py(2.0)
        .gap(4.0)
        .radius(6.0)
        .fill(t.subtle);
    if paid_w > 0.0 {
        seg_bar = seg_bar.child(
            el().key("payday-seg-paid")
                .h(8.0)
                .w(paid_w)
                .radius(4.0)
                .fill(t.accent)
                .motion(motion::SNAPPY),
        );
    }
    if unpaid_w > 0.0 {
        seg_bar = seg_bar.child(
            el().key("payday-seg-unpaid")
                .h(8.0)
                .w(unpaid_w)
                .radius(4.0)
                .fill(t.positive_bar_soft)
                .motion(motion::SNAPPY),
        );
    }
    if free_w > 0.0 {
        seg_bar = seg_bar.child(
            el().key("payday-seg-free")
                .h(8.0)
                .w(free_w)
                .radius(4.0)
                .fill(t.hover)
                .motion(motion::SNAPPY),
        );
    }

    let legend_item = |dot_color: rune::Color, dot_border: Option<rune::Color>, label: &'static str, value: String| {
        let mut dot = el().size(8.0, 8.0).radius(4.0).fill(dot_color);
        if let Some(b) = dot_border {
            dot = dot.border(1.0, b);
        }
        col()
            .grow(1.0)
            .gap(3.0)
            .child(
                row()
                    .items_center()
                    .gap(6.0)
                    .child(dot)
                    .child(text(label).font(theme::LEGEND_LABEL).color(t.ink_muted)),
            )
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
                .child(
                    text(if free >= 0 {
                        "LEFT AFTER BILLS"
                    } else {
                        "SHORT OF BILLS"
                    })
                    .font(theme::SUMMARY_LABEL)
                    .color(t.ink_muted),
                )
                .child(el().grow(1.0))
                .child(
                    row()
                        .key("toggle-hide-money")
                        .px(10.0)
                        .py(5.0)
                        .radius(999.0)
                        .fill(t.subtle)
                        .focusable(true)
                        .on_press(|s: &mut State| s.hide_money = !s.hide_money)
                        .child(
                            text(if masked { "Show" } else { "Hide" })
                                .font(theme::LEGEND_LABEL)
                                .color(t.ink_secondary),
                        ),
                ),
        )
        .child(summary_amount(free.abs(), &s.currency, masked, t))
        .child(
            text(format!(
                "{} in · {} bills",
                money_str(s.received_cents),
                money_str(planned)
            ))
            .font(theme::ENTRY_META)
            .color(t.ink_muted),
        )
        .child(seg_bar)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(legend_item(t.accent, None, "Paid", short_str(routed)))
                .child(legend_item(
                    t.positive_bar_soft,
                    None,
                    "Unpaid",
                    short_str(unpaid),
                ))
                .child(legend_item(
                    t.hover,
                    Some(t.line_strong),
                    "Free",
                    if free >= 0 {
                        short_str(free)
                    } else {
                        format!("-{}", short_str(free.abs()))
                    },
                )),
        );

    // Product invariant (AGENTS.md): open items before done items.
    let mut ordered: Vec<&BillRow> = s.bills.iter().collect();
    ordered.sort_by_key(|b| b.paid);

    let mut list = col()
        .w_full()
        .radius(22.0)
        .fill(t.surface)
        .border(1.0, t.line);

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
            .fill(if bill.paid {
                t.accent
            } else {
                theme::transparent()
            })
            .border(1.5, if bill.paid { t.accent } else { t.line_strong })
            .child(
                text(if bill.paid { "✓" } else { "" })
                    .font(theme::LEGEND_LABEL)
                    .color(t.accent_ink),
            );

        let row_ink = if bill.paid { t.ink_muted } else { t.ink };
        let r = row()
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
                    .child(text(bill.subtitle.clone()).font(theme::ENTRY_META).color(t.ink_muted)),
            )
            .child(
                text(money_str(bill.amount_cents))
                    .font(theme::ENTRY_AMOUNT)
                    .color(row_ink),
            );
        list = list.child(r);
    }

    let badge = if s.mode == Mode::Demo {
        "Demo · Mika"
    } else {
        "Live server"
    };

    col()
        .grow(1.0)
        .h_full()
        .px(28.0)
        .py(20.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .items_center()
                .child(text(s.payday_title.clone()).font(theme::PAGE_TITLE).color(t.ink))
                .child(el().grow(1.0))
                .child(
                    row()
                        .px(10.0)
                        .py(5.0)
                        .radius(999.0)
                        .fill(t.subtle)
                        .child(text(badge).font(theme::LEGEND_LABEL).color(t.ink_secondary)),
                ),
        )
        .child(hero)
        .child(text("CHECKLIST").font(theme::SUMMARY_LABEL).color(t.ink_muted))
        .child(list)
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

    let hero = col()
        .w_full()
        .px(24.0)
        .py(22.0)
        .gap(10.0)
        .radius(22.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(
            text(if left < 0 {
                "OVER BUDGET"
            } else {
                "BUDGET LEFT"
            })
            .font(theme::SUMMARY_LABEL)
            .color(t.ink_muted),
        )
        .child(summary_amount(left.abs(), &s.currency, s.hide_money, t))
        .child(
            text(format!(
                "{} spent of {}",
                format_money(spent, &s.currency),
                format_money(s.budget_cents, &s.currency)
            ))
            .font(theme::ENTRY_META)
            .color(t.ink_muted),
        )
        .child(
            el().w_full()
                .h(8.0)
                .radius(4.0)
                .fill(t.subtle)
                .child(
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
                .pt(2.0)
                .child(
                    text(format!("{} / day", format_money(daily, &s.currency)))
                        .font(theme::LEGEND_VALUE)
                        .color(t.ink),
                )
                .child(el().grow(1.0))
                .child(
                    text(if s.days_left == 1 {
                        "1 day left".to_string()
                    } else {
                        format!("{} days left", s.days_left)
                    })
                    .font(theme::ENTRY_META)
                    .color(t.ink_muted),
                ),
        );

    let add_bar = row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(
            text_input(&s.exp_name_input, theme::INPUT_TEXT)
                .key("exp-name")
                .label("Merchant")
                .placeholder("Lunch or coffee", t.ink_muted)
                .color(t.ink)
                .grow(1.0)
                .h(42.0)
                .px(14.0)
                .py(11.0)
                .radius(14.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .focus_border(t.accent)
                .on_edit(|s: &mut State| &mut s.exp_name_input),
        )
        .child(
            text_input(&s.exp_amount_input, theme::INPUT_TEXT)
                .key("exp-amount")
                .label("Amount")
                .placeholder("180.00", t.ink_muted)
                .color(t.ink)
                .w(124.0)
                .h(42.0)
                .px(14.0)
                .py(11.0)
                .radius(14.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .focus_border(t.accent)
                .on_edit(|s: &mut State| &mut s.exp_amount_input)
                .on_submit(|s: &mut State, _: &mut Tx| s.add_expense()),
        )
        .child(
            row()
                .key("add-expense-btn")
                .h(42.0)
                .px(18.0)
                .items_center()
                .radius(21.0)
                .fill(t.accent)
                .focusable(true)
                .on_press(|s: &mut State| s.add_expense())
                .child(text("Add").font(theme::BUTTON_LABEL).color(t.accent_ink)),
        );

    let mut list = col()
        .w_full()
        .radius(22.0)
        .fill(t.surface)
        .border(1.0, t.line);

    for (idx, exp) in s.expenses.iter().rev().enumerate() {
        if idx > 0 {
            list = list.child(el().w_full().h(1.0).fill(t.line));
        }
        let sign = if exp.amount_cents < 0 { "+" } else { "-" };
        list = list.child(
            row()
                .key(format!("exp-{idx}-{}", exp.name))
                .w_full()
                .px(20.0)
                .py(13.0)
                .items_center()
                .gap(12.0)
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(text(exp.name.clone()).font(theme::ENTRY_NAME).color(t.ink))
                        .child(text(exp.meta.clone()).font(theme::ENTRY_META).color(t.ink_muted)),
                )
                .child(
                    text(format!("{sign}{}", format_money(exp.amount_cents.abs(), &s.currency)))
                        .font(theme::ENTRY_AMOUNT)
                        .color(t.ink),
                ),
        );
    }

    let mut page = col()
        .grow(1.0)
        .h_full()
        .px(28.0)
        .py(26.0)
        .gap(16.0)
        .child(text("Spending").font(theme::PAGE_TITLE).color(t.ink))
        .child(hero)
        .child(add_bar);

    if let Some(err) = &s.error {
        page = page.child(error_banner(err.clone(), t));
    }

    page.child(text("ENTRIES").font(theme::SUMMARY_LABEL).color(t.ink_muted))
        .child(list)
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
                        .child(
                            text("Payday routing checklist")
                                .font(theme::ENTRY_META)
                                .color(t.ink_muted),
                        ),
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

    // Web signature login button: full pill, left label, right circular mint arrow badge.
    let sign_in_btn = row()
        .key("signin-btn")
        .w_full()
        .h(48.0)
        .px(8.0)
        .items_center()
        .radius(24.0)
        .fill(t.cta_bg)
        .focusable(true)
        .on_press(|s: &mut State| s.start_login())
        .child(
            row()
                .grow(1.0)
                .px(12.0)
                .child(
                    text(if s.busy { "Signing in..." } else { "Sign in" })
                        .font(theme::BUTTON_LABEL)
                        .color(t.cta_ink),
                ),
        )
        .child(
            row()
                .size(32.0, 32.0)
                .center()
                .radius(16.0)
                .fill(t.pastel_mint)
                .child(text("→").font(theme::BUTTON_LABEL).color(t.pastel_mint_ink)),
        );

    card = card
        .child(el().h(4.0))
        .child(sign_in_btn)
        .child(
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
                        .font(theme::SMALL_LABEL)
                        .color(t.ink_secondary),
                ),
        );

    // Centered calmly on canvas without sidebar clutter (matches web /login).
    col()
        .w_full()
        .h_full()
        .center()
        .fill(t.canvas)
        .px(28.0)
        .py(28.0)
        .child(card)
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let t = theme::theme(s.dark);
    if s.tab == Tab::Login {
        return view_login(s, &t);
    }
    let body = match s.tab {
        Tab::Payday => view_payday(s, &t),
        Tab::Spending => view_spending(s, &t),
        Tab::Login => unreachable!(),
    };
    row()
        .w_full()
        .h_full()
        .fill(t.canvas)
        .child(view_sidebar(s, &t))
        .child(body)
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
            ("payday-light", |s| {
                s.dark = false;
                s.tab = Tab::Payday;
            }),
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
