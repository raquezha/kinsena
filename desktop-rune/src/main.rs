#![forbid(unsafe_code)]

mod api;
mod icons;
mod palette_icons;
mod palettes;
mod theme;
mod updater;
mod views;

use api::WorkspaceSnapshot;
use rune::{AppSpec, Cx, El, TextEdit, Tx, Waker, row};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use theme::KinsenaTheme;

const BUNDLED_FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/GoogleSansFlex.ttf"),
];

const TOBY_REST_RGBA: &[u8] = include_bytes!("../assets/toby-rest.rgba");
const TOBY_QUIPS: &[&str] = &["meow", "bills paid?", "payday soon?", "all good", "nap time", "hmm..."];

fn toby_pixels() -> rune::Pixels {
    static PIX: std::sync::OnceLock<rune::Pixels> = std::sync::OnceLock::new();
    PIX.get_or_init(|| rune::Pixels::from_rgba(96, 104, TOBY_REST_RGBA.to_vec())).clone()
}

const CURRENCIES: &[&str] = &["PHP", "USD", "EUR", "GBP", "SGD", "JPY", "AUD", "CAD"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ThemePref {
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AdminTab {
    Users,
    Security,
    Server,
    Backups,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    Appearance,
    PayRule,
    Destinations,
    Account,
}

#[derive(Clone)]
struct DestinationRow {
    id: i64,
    name: String,
    kind: &'static str, // "ACCOUNT" or "BILLER"
    #[allow(dead_code)]
    opening_balance: i64,
    current_balance: i64,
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
    Admin,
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
    full_amount_cents: i64,
    amount_unknown: bool,
    due_date: Option<String>,
    paid: bool,
    skipped: bool,
    revision: i64,
    icon: Option<String>,
    linked_transaction_id: Option<i64>,
    actual_paid_amount: Option<i64>,
    paid_on: Option<String>,
    payment_method: Option<String>,
    has_kept_expense: bool,
    kept_expense_amount: Option<i64>,
    destination_id: Option<i64>,
}

#[derive(Clone)]
struct ExpenseRow {
    id: i64,
    revision: i64,
    name: String,
    category: String,
    meta: String,
    amount_cents: i64,
    currency: String,
    kind: String,
    occurred_on: String,
    payment_method: String,
    note: String,
    destination_id: Option<i64>,
    to_destination_id: Option<i64>,
    quantity: Option<String>,
    unit: Option<String>,
    billing_period_start: Option<String>,
    billing_period_end: Option<String>,
    budget_id: Option<i64>,
    route_item_id: Option<i64>,
    detached_from_route_item_id: Option<i64>,
    in_budget: bool,
}

#[derive(Clone)]
struct EditExpenseMeta {
    occurred_on: String,
    route_item_id: Option<i64>,
    revision: i64,
    original_budget_id: Option<i64>,
    note: String,
    destination_id: Option<i64>,
    to_destination_id: Option<i64>,
}

#[derive(Clone)]
struct HistoryRow {
    id: Option<i64>,
    year: u16,
    pay_date: String,
    title: String,
    date_label: String,
    money_in_cents: i64,
    routed_cents: i64,
    is_closed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CalendarListMode {
    None,
    Paydays,
    Shifted,
    Holidays,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HistoryTab {
    Overview,
    Insights,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InsightGroup {
    Trends,
    Bills,
    Income,
    Goals,
    All,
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
    icon: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum FinishStep {
    #[default]
    Confirm,
    Resolve,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum UserPanel {
    #[default]
    List,
    Create,
    Details(i64),
    Confirm(i64, &'static str),
}

struct AdminResult {
    users: Option<Result<Vec<api::AdminUser>, String>>,
    generated: Option<(String, String)>,
    message: &'static str,
}

enum CreatedPaydayRecord {
    Item(api::RouteItem),
    Income(api::PaydayDetail),
}

enum CreateKind {
    Item { name: String, prior_ids: Vec<i64> },
    Income { amount: i64, source: String, note: Option<String>, prior_ids: Vec<i64> },
}

struct CreateAttempt {
    payday_id: i64,
    kind: CreateKind,
}

impl CreateAttempt {
    fn matching_new_record(&self, detail: &api::PaydayDetail) -> bool {
        if detail.payday.id != self.payday_id { return false; }
        match &self.kind {
            CreateKind::Item { name, prior_ids } => detail.items.iter().any(|i|
                !prior_ids.contains(&i.id) && i.name.trim().eq_ignore_ascii_case(name.trim())),
            CreateKind::Income { amount, source, note, prior_ids } => detail.incomes.iter().any(|i|
                !prior_ids.contains(&i.id) && i.amount == *amount && i.source == *source && i.note == *note),
        }
    }
}

enum WorkerEvent {
    SignedIn {
        origin: String,
        token: String,
        profile: api::Profile,
        snapshot: Option<WorkspaceSnapshot>,
    },
    Refreshed {
        token: String,
        result: Result<WorkspaceSnapshot, String>,
        saved: bool,
        focus_payday: Option<i64>,
    },
    BillToggled {
        token: String,
        id: i64,
        error: Option<String>,
    },
    HistoryYearLoaded {
        token: String,
        year: u16,
        req_id: u64,
        result: Result<api::HistorySummary, String>,
    },
    SpendingReviewLoaded {
        token: String,
        req_id: u64,
        result: Result<api::SpendingReview, String>,
    },
    PaydayCreated {
        token: String,
        payday_id: i64,
        created: Result<CreatedPaydayRecord, api::CreateError>,
        refreshed: Result<WorkspaceSnapshot, String>,
    },
    RecapLoaded(api::BudgetRecap),
    AdminResult(String, Result<AdminResult, String>),
    Backups(String, Result<Vec<api::Backup>, String>),
    ServerSettings(String, Result<api::AdminSettings, String>),
    UpdateChecked(String),
    UpdateProgress(Option<f32>),
    UpdateVerifying,
    UpdateReady(std::path::PathBuf),
    UpdateFailed(String),
    PasswordChanged(String, Result<(), String>),
    Error(String),
}

const EXPENSE_CATEGORIES: &[&str] = &[
    "Food", "Groceries", "Transport", "Fuel", "Bills", "Electricity", "Water",
    "Home", "Pet", "Shopping", "Entertainment", "Health", "Other",
];
const MEASUREMENT_UNITS: &[&str] = &["", "kWh", "m³", "kg", "L"];
const BUDGET_CURRENCIES: &[&str] = &["PHP", "USD", "EUR", "GBP", "JPY", "SGD", "AUD", "CAD", "HKD", "KRW", "MYR", "THB", "TWD", "VND", "IDR", "INR", "CNY", "NZD", "CHF"];

#[derive(Clone, Debug, PartialEq)]
enum UpdateStage {
    Idle,
    Downloading(Option<f32>),
    Verifying,
    ReadyToRestart(std::path::PathBuf),
    Failed(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SecuritySheet {
    Password,
    RevokeConfirm,
}

struct State {
    theme_pref: ThemePref,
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
    server_settings_open: bool,
    user_input: TextEdit,
    pass_input: TextEdit,
    show_password: bool,
    session_origin: Option<String>,
    session_token: Option<String>,

    // Payday state.
    next_id: i64,
    payday_id: Option<i64>,
    payday_title: String,
    payday_date: String,
    payday_scheduled_date: String,
    expected_cents: Option<i64>,
    received_cents: i64,
    has_money_in: bool,
    has_salary: bool,
    income_other: bool,
    income_ids: Vec<i64>,
    pending_create: Option<CreateAttempt>,
    income_note_input: TextEdit,
    open_paydays: Vec<api::Payday>,
    workspace_pending: bool,
    pending_bill_ids: std::collections::HashSet<i64>,
    workspace_needs_refresh: bool,
    payday_notice: Option<String>,
    confirm_finish_payday: bool,
    bills: Vec<BillRow>,
    show_money_in: bool,
    show_add_item: bool,
    income_amount_input: TextEdit,
    item_name_input: TextEdit,
    item_amount_input: TextEdit,
    payday_search: TextEdit,
    selected_bill_id: Option<i64>,
    undo_linked_bill_id: Option<i64>,
    selected_bill_revision: Option<i64>,
    edit_bill_amount: TextEdit,
    actual_bill_amount: TextEdit,
    bill_payment_method: TextEdit,
    bill_show_details: bool,
    bill_quantity: TextEdit,
    bill_unit_idx: usize,
    bill_period_start: TextEdit,
    bill_period_end: TextEdit,
    record_bill_tx: bool,
    link_exclude_budget: bool,
    finish_open: bool,
    finish_step: FinishStep,

    // Spending state.
    budget_id: Option<i64>,
    budget_name: String,
    budget_currency: Option<String>,
    budget_net_spent: Option<i64>,
    budget_remaining: Option<i64>,
    budget_mismatched_count: usize,
    budget_recorded_by_currency: Vec<api::CurrencyTotal>,
    confirm_currency_idx: usize,
    budget_start: String,
    budget_end: String,
    budget_cents: i64,
    days_left: i64,
    expenses: Vec<ExpenseRow>,
    spending_by_category: bool,
    spending_mode: u8, // 0 = Entries, 1 = Categories (budget), 2 = Review (all recorded)
    spending_review: Option<api::SpendingReview>,
    review_category: String,
    review_start: TextEdit,
    review_end: TextEdit,
    review_currency: String,
    review_error: Option<String>,
    review_loading: bool,
    review_req_id: u64,
    show_recap: bool,
    recap: Option<api::BudgetRecap>,
    show_budget_form: bool,
    budget_amount_input: TextEdit,
    exp_category_idx: usize,
    /// Preserves legacy/custom categories when editing instead of resetting to index 0 (Food).
    exp_custom_category: Option<String>,
    exp_amount_input: TextEdit,
    exp_name_input: TextEdit,
    exp_payment_method: TextEdit,
    exp_show_details: bool,
    exp_quantity: TextEdit,
    exp_unit_idx: usize,
    exp_period_start: TextEdit,
    exp_period_end: TextEdit,
    /// 0 = Automatic (omit budgetId), 1 = Excluded (explicit null), 2 = Current budget (explicit ID).
    exp_budget_mode: u8,
    exp_is_refund: bool,
    editing_expense_id: Option<i64>,
    editing_expense_meta: Option<EditExpenseMeta>,

    // History / Insights state.
    history: Vec<HistoryRow>,
    history_summary: Option<api::HistorySummary>,
    history_summary_by_year: std::collections::HashMap<u16, api::HistorySummary>,
    history_loading_year: Option<u16>,
    history_year_req_id: u64,
    history_error: Option<String>,
    history_tab: HistoryTab,
    insight_group: InsightGroup,
    history_year: Option<u16>,
    selected_history_idx: Option<usize>,

    // Defaults state.
    defaults: Vec<DefaultTemplateRow>,
    show_add_default: bool,
    def_name_input: TextEdit,
    def_amount_input: TextEdit,
    def_fund_idx: usize,

    // Calendar state.
    calendar_year: i32,
    calendar_selected_iso: Option<String>,
    calendar_list_mode: CalendarListMode,
    holidays: Vec<api::Holiday>,
    shift_on_non_working: bool,

    // Settings state (mirrors web/src/app/(app)/settings/page.tsx).
    settings_tab: SettingsTab,
    toby_enabled: bool,
    toby_quip_idx: usize,
    toby_bubble: Option<&'static str>,
    palette_picker_open: bool,
    palette_page: usize,
    first_payday_day: u8,
    second_payday_day: u8,
    destinations: Vec<DestinationRow>,
    dest_filter: &'static str, // "ALL", "ACCOUNT", "BILLER"
    dest_name_input: TextEdit,
    dest_new_kind: &'static str,
    editing_dest_id: Option<i64>,
    edit_dest_name: TextEdit,
    transfer_from_idx: usize,
    transfer_to_idx: usize,
    transfer_amount_input: TextEdit,
    session_role: String,
    profile_username: TextEdit,
    profile_display_name: TextEdit,
    user_panel: UserPanel,
    new_demo: bool,
    confirm_revoke: bool,
    security_sheet: Option<SecuritySheet>,
    server_name_sheet: bool,
    admin_pending: bool,
    settings_loaded: bool,
    admin_tab: AdminTab,
    admin_sidebar_collapsed: bool,
    user_sidebar_collapsed: bool,
    user_current_pw: TextEdit,
    user_new_pw: TextEdit,
    user_pw_status: String,
    user_pw_error: String,
    user_pw_busy: bool,
    admin_user_search: TextEdit,
    admin_role_filter: &'static str,
    admin_users: Vec<api::AdminUser>,
    admin_rotated_pw: Option<(String, String)>,
    admin_server_name: TextEdit,
    admin_demo_enabled: bool,
    admin_backups: Vec<api::Backup>,
    admin_maintenance_mode: bool,
    admin_status: String,
    admin_backup_status: String,
    admin_current_pw: TextEdit,
    admin_new_pw: TextEdit,
    admin_pw_status: String,
    admin_new_user: TextEdit,
    admin_new_user_pw: TextEdit,
    admin_user_status: String,
    update_status: String,
    update_available_tag: Option<String>,
    update_stage: UpdateStage,
    checking_updates: bool,
    last_sync_at: f64,

    // Async worker channel.
    tx: Sender<WorkerEvent>,
    rx: Receiver<WorkerEvent>,
    waker: Option<Waker>,
}

impl Default for State {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            theme_pref: ThemePref::Dark,
            dark: true,
            palette_id: "dusk".into(),
            hide_money: false,
            tab: Tab::Login,
            mode: Mode::Demo,
            busy: false,
            status: String::new(),
            error: None,
            currency: "PHP".into(),
            spending_enabled: true,

            server_input: TextEdit::new(""),
            server_settings_open: false,
            user_input: TextEdit::new(""),
            pass_input: TextEdit::new("").secure(),
            show_password: false,
            session_origin: None,
            session_token: None,

            next_id: 100,
            payday_id: Some(1),
            payday_title: "July 15 Payday".into(),
            payday_date: "2026-07-15".into(),
            payday_scheduled_date: "2026-07-15".into(),
            expected_cents: Some(5_000_000),
            has_money_in: true,
            has_salary: true,
            income_other: true,
            income_ids: vec![],
            pending_create: None,
            income_note_input: TextEdit::new(""),
            open_paydays: vec![],
            workspace_pending: false,
            pending_bill_ids: std::collections::HashSet::new(),
            workspace_needs_refresh: false,
            payday_notice: None,
            confirm_finish_payday: false,
            received_cents: 5_000_000, // ₱50,000.00
            bills: vec![
                BillRow { id: 1, name: "Rent".into(), subtitle: "Landlord".into(), amount_cents: 1_200_000, full_amount_cents: 1_200_000, amount_unknown: false, due_date: None, paid: true, skipped: false, revision: 0, icon: Some("home".into()), destination_id: None, linked_transaction_id: None, actual_paid_amount: None, paid_on: None, payment_method: None, has_kept_expense: false, kept_expense_amount: None },
                BillRow { id: 2, name: "Emergency savings".into(), subtitle: "High-yield".into(), amount_cents: 1_000_000, full_amount_cents: 1_000_000, amount_unknown: false, due_date: None, paid: true, skipped: false, revision: 0, icon: Some("piggy-bank".into()), destination_id: None, linked_transaction_id: None, actual_paid_amount: None, paid_on: None, payment_method: None, has_kept_expense: false, kept_expense_amount: None },
                BillRow { id: 3, name: "Credit card".into(), subtitle: "BDO".into(), amount_cents: 800_000, full_amount_cents: 800_000, amount_unknown: false, due_date: None, paid: false, skipped: false, revision: 0, icon: None, destination_id: None, linked_transaction_id: None, actual_paid_amount: None, paid_on: None, payment_method: None, has_kept_expense: false, kept_expense_amount: None },
                BillRow { id: 4, name: "Electricity".into(), subtitle: "Meralco".into(), amount_cents: 250_000, full_amount_cents: 250_000, amount_unknown: false, due_date: None, paid: false, skipped: false, revision: 0, icon: None, destination_id: None, linked_transaction_id: None, actual_paid_amount: None, paid_on: None, payment_method: None, has_kept_expense: false, kept_expense_amount: None },
                BillRow { id: 5, name: "Internet".into(), subtitle: "DCTV".into(), amount_cents: 150_000, full_amount_cents: 150_000, amount_unknown: false, due_date: None, paid: false, skipped: false, revision: 0, icon: None, destination_id: None, linked_transaction_id: None, actual_paid_amount: None, paid_on: None, payment_method: None, has_kept_expense: false, kept_expense_amount: None },
                BillRow { id: 6, name: "Steam Deck".into(), subtitle: "Pag-IBIG · Savings".into(), amount_cents: 100_000, full_amount_cents: 100_000, amount_unknown: false, due_date: None, paid: false, skipped: false, revision: 0, icon: Some("brand:steam".into()), destination_id: None, linked_transaction_id: None, actual_paid_amount: None, paid_on: None, payment_method: None, has_kept_expense: false, kept_expense_amount: None },
            ],
            show_money_in: false,
            show_add_item: false,
            income_amount_input: TextEdit::new(""),
            item_name_input: TextEdit::new(""),
            item_amount_input: TextEdit::new(""),
            payday_search: TextEdit::new(""),
            selected_bill_id: None,
            undo_linked_bill_id: None,
            selected_bill_revision: None,
            edit_bill_amount: TextEdit::new(""),
            actual_bill_amount: TextEdit::new(""),
            bill_payment_method: TextEdit::new(""),
            bill_show_details: false,
            bill_quantity: TextEdit::new(""),
            bill_unit_idx: 0,
            bill_period_start: TextEdit::new(""),
            bill_period_end: TextEdit::new(""),
            record_bill_tx: true,
            link_exclude_budget: false,
            finish_open: false,
            finish_step: FinishStep::Confirm,

            budget_id: Some(1),
            budget_name: "Everyday spending".into(),
            budget_currency: Some("PHP".into()),
            budget_net_spent: Some(484_900),
            budget_remaining: Some(715_100),
            budget_mismatched_count: 0,
            budget_recorded_by_currency: Vec::new(),
            confirm_currency_idx: 0,
            budget_start: "2026-07-15".into(),
            budget_end: "2026-07-30".into(),
            budget_cents: 1_200_000, // ₱12,000.00
            days_left: 12,
            expenses: vec![
                ExpenseRow { id: 1, revision: 0, name: "Groceries".into(), category: "Groceries".into(), meta: "Groceries · Jul 16".into(), amount_cents: 284_900, currency: "PHP".into(), kind: "EXPENSE".into(), occurred_on: "2026-07-16".into(), payment_method: String::new(), note: String::new(), destination_id: None, to_destination_id: None, quantity: None, unit: None, billing_period_start: None, billing_period_end: None, budget_id: Some(1), route_item_id: None, detached_from_route_item_id: None, in_budget: true },
                ExpenseRow { id: 2, revision: 0, name: "Grab ride".into(), category: "Transport".into(), meta: "Transport · Jul 17".into(), amount_cents: 45_000, currency: "PHP".into(), kind: "EXPENSE".into(), occurred_on: "2026-07-17".into(), payment_method: String::new(), note: String::new(), destination_id: None, to_destination_id: None, quantity: None, unit: None, billing_period_start: None, billing_period_end: None, budget_id: Some(1), route_item_id: None, detached_from_route_item_id: None, in_budget: true },
                ExpenseRow { id: 3, revision: 0, name: "Coffee & lunch".into(), category: "Food".into(), meta: "Food · Jul 18".into(), amount_cents: 155_000, currency: "PHP".into(), kind: "EXPENSE".into(), occurred_on: "2026-07-18".into(), payment_method: String::new(), note: String::new(), destination_id: None, to_destination_id: None, quantity: None, unit: None, billing_period_start: None, billing_period_end: None, budget_id: Some(1), route_item_id: None, detached_from_route_item_id: None, in_budget: true },
            ],
            spending_by_category: false,
            spending_mode: 0,
            spending_review: None,
            review_category: String::new(),
            review_start: TextEdit::default(),
            review_end: TextEdit::default(),
            review_currency: String::new(),
            review_error: None,
            review_loading: false,
            review_req_id: 0,
            show_recap: false,
            recap: None,
            show_budget_form: false,
            budget_amount_input: TextEdit::new(""),
            exp_category_idx: 0,
            exp_custom_category: None,
            exp_amount_input: TextEdit::new(""),
            exp_name_input: TextEdit::new(""),
            exp_payment_method: TextEdit::new(""),
            exp_show_details: false,
            exp_quantity: TextEdit::new(""),
            exp_unit_idx: 0,
            exp_period_start: TextEdit::new(""),
            exp_period_end: TextEdit::new(""),
            exp_budget_mode: 0,
            exp_is_refund: false,
            editing_expense_id: None,
            editing_expense_meta: None,

            history: vec![
                HistoryRow { id: None, year: 2026, pay_date: "2026-12-30".into(), title: "December 30 Payday".into(), date_label: "Pay date Dec 30".into(), money_in_cents: 4_920_000, routed_cents: 3_480_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-12-15".into(), title: "December 15 Payday".into(), date_label: "Pay date Dec 15".into(), money_in_cents: 5_400_000, routed_cents: 3_650_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-11-30".into(), title: "November 30 Payday".into(), date_label: "Pay date Nov 30".into(), money_in_cents: 4_900_000, routed_cents: 3_450_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-11-13".into(), title: "November 15 Payday".into(), date_label: "Pay date Nov 13".into(), money_in_cents: 4_900_000, routed_cents: 3_420_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-10-30".into(), title: "October 30 Payday".into(), date_label: "Pay date Oct 30".into(), money_in_cents: 4_880_000, routed_cents: 3_410_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-10-15".into(), title: "October 15 Payday".into(), date_label: "Pay date Oct 15".into(), money_in_cents: 4_880_000, routed_cents: 3_390_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-09-30".into(), title: "September 30 Payday".into(), date_label: "Pay date Sep 30".into(), money_in_cents: 4_870_000, routed_cents: 3_400_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-09-15".into(), title: "September 15 Payday".into(), date_label: "Pay date Sep 15".into(), money_in_cents: 4_870_000, routed_cents: 3_380_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-08-28".into(), title: "August 30 Payday".into(), date_label: "Pay date Aug 28".into(), money_in_cents: 4_860_000, routed_cents: 3_360_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-08-14".into(), title: "August 15 Payday".into(), date_label: "Pay date Aug 14".into(), money_in_cents: 4_860_000, routed_cents: 3_340_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-07-30".into(), title: "July 30 Payday".into(), date_label: "Pay date Jul 30".into(), money_in_cents: 4_850_000, routed_cents: 3_380_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-07-15".into(), title: "July 15 Payday".into(), date_label: "Pay date Jul 15".into(), money_in_cents: 4_850_000, routed_cents: 3_350_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-06-30".into(), title: "June 30 Payday".into(), date_label: "Pay date Jun 30".into(), money_in_cents: 4_850_000, routed_cents: 3_400_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-06-15".into(), title: "June 15 Payday".into(), date_label: "Pay date Jun 15".into(), money_in_cents: 4_850_000, routed_cents: 3_350_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-05-29".into(), title: "May 30 Payday".into(), date_label: "Pay date May 29".into(), money_in_cents: 4_790_000, routed_cents: 3_200_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-05-15".into(), title: "May 15 Payday".into(), date_label: "Pay date May 15".into(), money_in_cents: 4_790_000, routed_cents: 3_150_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-04-30".into(), title: "April 30 Payday".into(), date_label: "Pay date Apr 30".into(), money_in_cents: 4_780_000, routed_cents: 3_180_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-04-15".into(), title: "April 15 Payday".into(), date_label: "Pay date Apr 15".into(), money_in_cents: 4_780_000, routed_cents: 3_160_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-03-30".into(), title: "March 30 Payday".into(), date_label: "Pay date Mar 30".into(), money_in_cents: 4_760_000, routed_cents: 3_140_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-03-13".into(), title: "March 15 Payday".into(), date_label: "Pay date Mar 13".into(), money_in_cents: 4_760_000, routed_cents: 3_120_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-02-27".into(), title: "February 28 Payday".into(), date_label: "Pay date Feb 27".into(), money_in_cents: 4_740_000, routed_cents: 3_100_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-02-13".into(), title: "February 15 Payday".into(), date_label: "Pay date Feb 13".into(), money_in_cents: 4_740_000, routed_cents: 3_080_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-01-30".into(), title: "January 30 Payday".into(), date_label: "Pay date Jan 30".into(), money_in_cents: 4_720_000, routed_cents: 3_090_000, is_closed: true },
                HistoryRow { id: None, year: 2026, pay_date: "2026-01-15".into(), title: "January 15 Payday".into(), date_label: "Pay date Jan 15".into(), money_in_cents: 4_720_000, routed_cents: 3_060_000, is_closed: true },
                HistoryRow { id: None, year: 2025, pay_date: "2025-12-30".into(), title: "December 30 Payday".into(), date_label: "Pay date Dec 30".into(), money_in_cents: 4_700_000, routed_cents: 3_050_000, is_closed: true },
                HistoryRow { id: None, year: 2025, pay_date: "2025-12-15".into(), title: "December 15 Payday".into(), date_label: "Pay date Dec 15".into(), money_in_cents: 5_200_000, routed_cents: 3_600_000, is_closed: true },
            ],
            history_summary: None,
            history_summary_by_year: std::collections::HashMap::new(),
            history_loading_year: None,
            history_year_req_id: 0,
            history_error: None,
            history_tab: HistoryTab::Overview,
            insight_group: InsightGroup::Trends,
            history_year: None,
            selected_history_idx: None,

            defaults: vec![
                DefaultTemplateRow { id: 1, name: "Rent".into(), destination: "Landlord".into(), amount_cents: 1_200_000, fund_from: "EVERY", due_day: Some(1), installments: None, balance_cents: None, active: true, icon: Some("home".into()) },
                DefaultTemplateRow { id: 2, name: "Emergency savings".into(), destination: "High-yield".into(), amount_cents: 1_000_000, fund_from: "EVERY", due_day: None, installments: None, balance_cents: Some(8_500_000), active: true, icon: Some("piggy-bank".into()) },
                DefaultTemplateRow { id: 3, name: "Phone installment".into(), destination: "BDO".into(), amount_cents: 800_000, fund_from: "MONTH_END", due_day: Some(25), installments: Some((4, 12)), balance_cents: None, active: true, icon: None },
                DefaultTemplateRow { id: 4, name: "Electricity".into(), destination: "Meralco".into(), amount_cents: 250_000, fund_from: "BEFORE_DUE", due_day: Some(18), installments: None, balance_cents: None, active: true, icon: None },
                DefaultTemplateRow { id: 5, name: "Internet".into(), destination: "DCTV".into(), amount_cents: 150_000, fund_from: "MID_MONTH", due_day: Some(14), installments: None, balance_cents: None, active: true, icon: None },
            ],
            show_add_default: false,
            def_name_input: TextEdit::new(""),
            def_amount_input: TextEdit::new(""),
            def_fund_idx: 3,

            calendar_year: 2026,
            calendar_selected_iso: None,
            calendar_list_mode: CalendarListMode::None,
            holidays: vec![
                api::Holiday { id: 1, date: "2026-01-01".into(), name: "New Year's Day".into(), kind: "NATIONAL".into() },
                api::Holiday { id: 2, date: "2026-04-09".into(), name: "Araw ng Kagitingan".into(), kind: "NATIONAL".into() },
                api::Holiday { id: 3, date: "2026-05-01".into(), name: "Labor Day".into(), kind: "NATIONAL".into() },
                api::Holiday { id: 4, date: "2026-06-12".into(), name: "Independence Day".into(), kind: "NATIONAL".into() },
                api::Holiday { id: 5, date: "2026-12-25".into(), name: "Christmas Day".into(), kind: "NATIONAL".into() },
                api::Holiday { id: 6, date: "2026-12-30".into(), name: "Rizal Day".into(), kind: "NATIONAL".into() },
            ],
            shift_on_non_working: true,

            settings_tab: SettingsTab::Appearance,
            toby_enabled: true,
            toby_quip_idx: 0,
            toby_bubble: None,
            palette_picker_open: false,
            palette_page: 0,
            first_payday_day: 15,
            second_payday_day: 30,
            destinations: vec![
                DestinationRow { id: 1, name: "High-yield savings".into(), kind: "ACCOUNT", opening_balance: 8_500_000, current_balance: 8_500_000 },
                DestinationRow { id: 5, name: "BPI Checking".into(), kind: "ACCOUNT", opening_balance: 1_500_000, current_balance: 1_500_000 },
                DestinationRow { id: 2, name: "Landlord".into(), kind: "BILLER", opening_balance: 0, current_balance: 0 },
                DestinationRow { id: 3, name: "Meralco".into(), kind: "BILLER", opening_balance: 0, current_balance: 0 },
                DestinationRow { id: 4, name: "Fiber Internet".into(), kind: "BILLER", opening_balance: 0, current_balance: 0 },
            ],
            dest_filter: "ALL",
            dest_name_input: TextEdit::new(""),
            dest_new_kind: "ACCOUNT",
            editing_dest_id: None,
            edit_dest_name: TextEdit::new(""),
            transfer_from_idx: 0,
            transfer_to_idx: 1,
            transfer_amount_input: TextEdit::new(""),
            session_role: String::new(),
            profile_username: TextEdit::new(""),
            profile_display_name: TextEdit::new(""),
            user_panel: UserPanel::List,
            new_demo: false,
            confirm_revoke: false,
            security_sheet: None,
            server_name_sheet: false,
            admin_pending: false,
            settings_loaded: false,
            admin_tab: AdminTab::Users,
            admin_sidebar_collapsed: false,
            user_sidebar_collapsed: false,
            user_current_pw: TextEdit::new("").secure(),
            user_new_pw: TextEdit::new("").secure(),
            user_pw_status: String::new(),
            user_pw_error: String::new(),
            user_pw_busy: false,
            admin_user_search: TextEdit::new(""),
            admin_role_filter: "all",
            admin_users: vec![
                api::AdminUser {
                    id: 1,
                    username: "mika".into(),
                    role: "user".into(),
                    enabled: true,
                    banned: false,
                    ban_reason: String::new(),
                },
                api::AdminUser {
                    id: 2,
                    username: "showcase".into(),
                    role: "user".into(),
                    enabled: true,
                    banned: false,
                    ban_reason: String::new(),
                },
            ],
            admin_rotated_pw: None,
            admin_server_name: TextEdit::new("Kinsena"),
            admin_demo_enabled: true,
            admin_backups: vec![],
            admin_maintenance_mode: false,
            admin_status: String::new(),
            admin_backup_status: String::new(),
            admin_current_pw: TextEdit::new("").secure(),
            admin_new_pw: TextEdit::new("").secure(),
            admin_pw_status: String::new(),
            admin_new_user: TextEdit::new(""),
            admin_new_user_pw: TextEdit::new("").secure(),
            admin_user_status: String::new(),
            update_status: format!("v{}", env!("CARGO_PKG_VERSION")),
            update_available_tag: None,
            update_stage: UpdateStage::Idle,
            checking_updates: false,
            last_sync_at: 0.0,

            tx,
            rx,
            waker: None,
        }
    }
}

impl State {
    fn ordered_bills(&self, q: &str) -> Vec<&BillRow> {
        let mut rows: Vec<_> = self.bills.iter()
            .filter(|b| q.is_empty() || b.name.to_lowercase().contains(q) || b.subtitle.to_lowercase().contains(q))
            .collect();
        // Stable sort groups status without discarding the server's sortOrder/id.
        rows.sort_by_key(|b| if b.skipped { 2 } else if b.paid { 1 } else { 0 });
        rows
    }

    fn planned_cents(&self) -> i64 {
        self.bills.iter().filter(|b| !b.skipped).map(|b| b.amount_cents).sum()
    }

    fn routed_cents(&self) -> i64 {
        self.bills.iter().filter(|b| !b.skipped && b.paid).map(|b| b.amount_cents).sum()
    }

    fn unpaid_cents(&self) -> i64 {
        self.planned_cents() - self.routed_cents()
    }

    fn unallocated_cents(&self) -> i64 {
        self.received_cents - self.planned_cents()
    }

    fn spent_cents(&self) -> i64 {
        self.expenses
            .iter()
            .filter(|e| e.in_budget)
            .map(|e| e.amount_cents)
            .sum()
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

    fn payday_can_toggle_bill(&mut self, id: i64) -> bool {
        if self.workspace_pending && self.pending_bill_ids.is_empty() {
            self.error = Some("Wait for the current payday request to finish.".into());
            return false;
        }
        if self.pending_bill_ids.contains(&id) {
            return false;
        }
        if self.workspace_needs_refresh || self.pending_create.is_some() {
            self.error = Some("Refresh the payday before making another change.".into());
            return false;
        }
        if self.mode == Mode::Live && (self.session_origin.is_none() || self.session_token.is_none()) {
            self.error = Some("Sign in again before changing the payday.".into());
            return false;
        }
        if self.payday_id.is_none() {
            self.error = Some("No open payday.".into());
            return false;
        }
        true
    }

    fn payday_can_write(&mut self) -> bool {
        if self.workspace_pending {
            self.error = Some("Wait for the current payday request to finish.".into());
            return false;
        }
        if self.workspace_needs_refresh || self.pending_create.is_some() {
            self.error = Some("Refresh the payday before making another change.".into());
            return false;
        }
        if self.mode == Mode::Live && (self.session_origin.is_none() || self.session_token.is_none()) {
            self.error = Some("Sign in again before changing the payday.".into());
            return false;
        }
        if self.payday_id.is_none() {
            self.error = Some("No open payday.".into());
            return false;
        }
        true
    }

    fn spawn_live(&mut self, op: impl FnOnce(&str, &str) -> Result<(), String> + Send + 'static) {
        self.spawn_live_for(None, op);
    }

    fn spawn_live_for(&mut self, focus_payday: Option<i64>, op: impl FnOnce(&str, &str) -> Result<(), String> + Send + 'static) {
        if self.workspace_pending || self.workspace_needs_refresh {
            self.error = Some("Wait for the workspace to refresh before making another change.".into());
            return;
        }
        let (Some(origin), Some(token)) = (self.session_origin.clone(), self.session_token.clone()) else {
            return;
        };
        self.workspace_pending = true;
        self.error = None;
        let selected_id = focus_payday.or(self.payday_id);
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let step = op(&origin, &token);
            let saved = step.is_ok();
            let result = step.and_then(|()| api::fetch_workspace_for(&origin, &token, selected_id));
            let _ = tx.send(WorkerEvent::Refreshed { token, result, saved, focus_payday });
            if let Some(w) = waker { w(); }
        });
    }

    fn spawn_payday_create(
        &mut self,
        payday_id: i64,
        op: impl FnOnce(&str, &str) -> Result<CreatedPaydayRecord, api::CreateError> + Send + 'static,
    ) {
        let (Some(origin), Some(token)) = (self.session_origin.clone(), self.session_token.clone()) else {
            return;
        };
        self.workspace_pending = true;
        self.error = None;
        self.payday_notice = None;
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let created = op(&origin, &token);
            // A lost response can still mean the server committed. Reconcile by reading,
            // never submit the creation again automatically.
            let refreshed = api::fetch_workspace_for(&origin, &token, Some(payday_id));
            let _ = tx.send(WorkerEvent::PaydayCreated { token, payday_id, created, refreshed });
            if let Some(w) = waker { w(); }
        });
    }

    fn bill_from_item(i: api::RouteItem) -> BillRow {
        let amount_cents = i.effective_amount();
        let skipped = i.decision == "SKIPPED";
        let amount_unknown = i.full_amount == 0 && i.full_amount_expr.as_deref().unwrap_or("").is_empty();
        let subtitle = match i.decision.as_str() {
            "FULL" => "Full amount",
            "MINIMUM" => "Minimum",
            "CUSTOM" => "Custom",
            "SKIPPED" => "Skipped",
            _ => "Planned",
        }.into();
        BillRow {
            id: i.id,
            name: i.name,
            subtitle,
            amount_cents,
            full_amount_cents: i.full_amount,
            amount_unknown,
            due_date: i.due_date,
            paid: i.is_done,
            skipped,
            revision: i.revision,
            icon: i.icon,
            linked_transaction_id: i.linked_transaction_id,
            actual_paid_amount: i.actual_paid_amount,
            paid_on: i.paid_on,
            payment_method: i.payment_method,
            has_kept_expense: i.has_kept_expense,
            kept_expense_amount: i.kept_expense_amount,
            destination_id: i.destination_id,
        }
    }

    fn apply_payday_detail(&mut self, detail: api::PaydayDetail) {
        if self.payday_id != Some(detail.payday.id) {
            self.close_payday_forms();
        }
        self.payday_id = Some(detail.payday.id);
        self.payday_title = detail.payday.title;
        self.payday_date = detail.payday.pay_date;
        self.payday_scheduled_date = detail.payday.scheduled_date;
        if self.payday_scheduled_date.is_empty() {
            self.payday_scheduled_date = self.payday_date.clone();
        }
        self.expected_cents = detail.payday.expected_amount;
        self.has_money_in = !detail.incomes.is_empty() || detail.payday.received_amount.is_some();
        self.income_ids = detail.incomes.iter().map(|i| i.id).collect();
        self.has_salary = detail.incomes.iter().any(|i| i.source == "SALARY")
            || (detail.incomes.is_empty() && detail.payday.received_amount.is_some());
        if !self.show_money_in {
            self.income_other = self.has_salary;
        }
        self.received_cents = if !detail.incomes.is_empty() {
            detail.incomes.iter().map(|i| i.amount).sum()
        } else {
            detail.payday.received_amount.unwrap_or(0)
        };
        self.bills = detail.items.into_iter().map(Self::bill_from_item).collect();
        if let Some(id) = self.selected_bill_id
            && !self.bills.iter().any(|b| b.id == id && Some(b.revision) == self.selected_bill_revision)
        {
            self.selected_bill_id = None;
            self.selected_bill_revision = None;
            self.payday_notice = Some("Item changed. Open it again to review its current details.".into());
        }
    }

    fn close_payday_forms(&mut self) {
        self.confirm_finish_payday = false;
        self.show_add_item = false;
        self.show_money_in = false;
        self.selected_bill_id = None;
        self.selected_bill_revision = None;
        self.income_amount_input = TextEdit::new("");
        self.income_note_input = TextEdit::new("");
        self.item_name_input = TextEdit::new("");
        self.item_amount_input = TextEdit::new("");
        self.payday_search = TextEdit::new("");
    }

    fn open_income_form(&mut self) {
        if !self.payday_can_write() { return; }
        self.show_money_in = !self.show_money_in;
        self.show_add_item = false;
        self.error = None;
        if self.show_money_in {
            self.set_income_source(self.has_salary);
        }
    }

    fn set_income_source(&mut self, other: bool) {
        if self.workspace_pending { return; }
        self.income_other = other;
        self.income_note_input = TextEdit::new("");
        self.income_amount_input = TextEdit::new(
            if other || self.has_salary { String::new() }
            else { self.expected_cents.map(api::format_cents_plain).unwrap_or_default() }
            .as_str()
        );
    }

    fn select_payday(&mut self, id: i64) {
        if self.workspace_pending || self.payday_id == Some(id) { return; }
        if self.pending_create.is_some() {
            self.error = Some("Refresh the current payday to reconcile the previous save first.".into());
            return;
        }
        if self.mode != Mode::Live || !self.open_paydays.iter().any(|p| p.id == id) { return; }
        if self.show_add_item || self.show_money_in || self.selected_bill_id.is_some() {
            self.error = Some("Close the open form before switching paydays.".into());
            return;
        }
        self.payday_notice = None;
        self.refresh_workspace_for(Some(id));
    }

    fn reconcile_create(&mut self, snap: &WorkspaceSnapshot) {
        let Some(attempt) = self.pending_create.as_ref() else { return; };
        let Some(detail) = snap.payday_detail.iter().chain(snap.history.iter())
            .find(|d| d.payday.id == attempt.payday_id) else {
            self.workspace_needs_refresh = true;
            self.error = Some("Save outcome still unknown. Refresh again before retrying.".into());
            return;
        };
        let found = attempt.matching_new_record(detail);
        let item = matches!(attempt.kind, CreateKind::Item { .. });
        self.pending_create = None;
        if found {
            if item { self.clear_item_draft(); } else { self.clear_income_draft(); }
            self.error = None;
            self.payday_notice = Some("A matching new record was found. Review it before adding again.".into());
        } else {
            self.error = Some("No new matching record found. Review your draft before retrying.".into());
        }
    }

    fn apply_snapshot(&mut self, snap: WorkspaceSnapshot) {
        self.reconcile_create(&snap);
        self.currency = snap.currency;
        self.spending_enabled = snap.spending_enabled;
        self.first_payday_day = snap.pay_days.0;
        self.second_payday_day = snap.pay_days.1;
        if !snap.holidays.is_empty() {
            self.holidays = snap.holidays;
        }

        self.destinations = snap
            .destinations
            .into_iter()
            .map(|d| DestinationRow {
                id: d.id,
                name: d.name,
                kind: if d.kind == "BILLER" { "BILLER" } else { "ACCOUNT" },
                opening_balance: d.opening_balance,
                current_balance: d.current_balance,
            })
            .collect();

        self.open_paydays = snap.open_paydays;
        if let Some(detail) = snap.payday_detail {
            self.apply_payday_detail(detail);
        } else {
            self.close_payday_forms();
            self.payday_id = None;
            self.payday_title = "No open payday".into();
            self.payday_date.clear();
            self.payday_scheduled_date.clear();
            self.expected_cents = None;
            self.has_money_in = false;
            self.has_salary = false;
            self.income_ids.clear();
            self.received_cents = 0;
            self.bills.clear();
        }

        {
            if let Some(ref hs) = snap.history_summary {
                self.history = hs
                    .paydays
                    .iter()
                    .map(|hp| HistoryRow {
                        id: Some(hp.id),
                        year: hp.year.max(0) as u16,
                        pay_date: hp.pay_date.clone(),
                        title: hp.title.clone(),
                        date_label: format!("Pay date {}", hp.pay_date),
                        money_in_cents: hp.received,
                        routed_cents: hp.checked_allocations,
                        is_closed: hp.is_closed,
                    })
                    .collect();
            } else {
                self.history.clear();
            }
            self.history_summary = snap.history_summary;
            self.history_summary_by_year = snap.history_summary_by_year;
            self.history_loading_year = None;
            self.review_req_id = self.review_req_id.wrapping_add(1);
            self.spending_review = None;
            if self.spending_mode == 2 {
                self.fetch_spending_review();
            }
            self.history_year_req_id = self.history_year_req_id.wrapping_add(1);
            self.history_error = None;
            let _ = snap.history;
            if let Some(active_year) = self.history_year {
                self.fetch_history_year_summary(active_year);
            }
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
                    icon: d.icon,
                }
            })
            .collect();

        if let Some(b) = snap.budgets.first() {
            self.budget_id = Some(b.id);
            self.budget_name = b.name.clone();
            self.budget_currency = b.currency.clone();
            self.budget_net_spent = b.net_spent;
            self.budget_remaining = b.remaining;
            self.budget_mismatched_count = b.mismatched_currency_count;
            self.budget_recorded_by_currency = b.recorded_by_currency.clone();
            if let Some(pos) = BUDGET_CURRENCIES.iter().position(|c| c.eq_ignore_ascii_case(&self.currency)) {
                self.confirm_currency_idx = pos;
            }
            self.budget_cents = b.amount;
            self.budget_start = b.start_date.clone();
            self.budget_end = b.end_date.clone();
        } else {
            self.budget_id = None;
            self.budget_name = "Everyday spending".into();
            self.budget_currency = Some(self.currency.clone());
            self.budget_net_spent = Some(0);
            self.budget_remaining = Some(0);
            self.budget_mismatched_count = 0;
            self.budget_recorded_by_currency.clear();
            self.budget_cents = 0;
            self.budget_start = api::today_iso();
            self.budget_end = api::today_iso();
        }
        let active_budget_id = self.budget_id;
        let b_start = self.budget_start.clone();
        let b_end = self.budget_end.clone();
        self.expenses = snap
            .entries
            .into_iter()
            .filter(|e| e.is_visible_in_spending(active_budget_id, &b_start, &b_end))
            .rev()
            .map(|e| {
                let prov = e.provenance_label();
                let title = if e.merchant.trim().is_empty() {
                    e.category.clone()
                } else {
                    e.merchant
                };
                let mut meta = format!("{} · {}", e.category, e.occurred_on);
                let pm = e.payment_method.clone().unwrap_or_default();
                if !pm.is_empty() {
                    meta.push_str(" · ");
                    meta.push_str(&pm);
                }
                if let (Some(q), Some(u)) = (e.quantity.as_deref(), e.unit.as_deref())
                    && !q.trim().is_empty()
                    && !u.trim().is_empty()
                {
                    meta.push_str(" · ");
                    meta.push_str(q);
                    meta.push(' ');
                    meta.push_str(u);
                }
                if let Some(label) = prov {
                    meta.push_str(" · ");
                    meta.push_str(label);
                }
                if e.kind == "REFUND" {
                    meta.push_str(" · Refund");
                }
                let in_budget = active_budget_id.is_none() || e.budget_id == active_budget_id;
                ExpenseRow {
                    id: e.id,
                    revision: e.revision,
                    name: title,
                    category: e.category.clone(),
                    meta,
                    amount_cents: if e.kind == "REFUND" { -e.amount } else { e.amount },
                    currency: if e.currency.trim().is_empty() { self.currency.clone() } else { e.currency.trim().to_ascii_uppercase() },
                    kind: e.kind,
                    occurred_on: e.occurred_on,
                    payment_method: pm,
                    note: e.note,
                    destination_id: e.destination_id,
                    to_destination_id: e.to_destination_id,
                    quantity: e.quantity,
                    unit: e.unit,
                    billing_period_start: e.billing_period_start,
                    billing_period_end: e.billing_period_end,
                    budget_id: e.budget_id,
                    route_item_id: e.route_item_id,
                    detached_from_route_item_id: e.detached_from_route_item_id,
                    in_budget,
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
            self.error = Some("Enter your password.".into());
            return;
        }
        self.busy = true;
        self.error = None;
        self.status = "Signing in...".into();
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let result = api::login(&origin, &username, &passphrase).and_then(|token| {
                let profile = api::fetch_profile(&origin, &token)?;
                let snapshot = if profile.role == "admin" {
                    None
                } else {
                    Some(api::fetch_workspace(&origin, &token)?)
                };
                Ok((token, profile, snapshot))
            });
            let event = match result {
                Ok((token, profile, snapshot)) => WorkerEvent::SignedIn {
                    origin,
                    token,
                    profile,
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
        if !self.payday_can_toggle_bill(id) { return; }
        let Some(bill) = self.bills.iter().find(|b| b.id == id) else { return; };
        if bill.skipped { return; }
        // Linked-expense uncheck confirmation applies whether Spending is enabled or disabled.
        if bill.paid && bill.linked_transaction_id.is_some() {
            if !self.payday_can_write() { return; }
            if self.selected_bill_id != Some(id) {
                self.open_bill_sheet(id);
            }
            self.undo_linked_bill_id = Some(id);
            return;
        }
        self.set_bill_checked(id);
    }

    fn confirm_undo_linked_bill(&mut self, id: i64, remove_transaction: bool) {
        if !self.payday_can_toggle_bill(id) { return; }
        let Some(bill) = self.bills.iter().find(|b| b.id == id) else { return; };
        if !bill.paid || bill.linked_transaction_id.is_none() {
            self.undo_linked_bill_id = None;
            return;
        }
        let revision = bill.revision;
        self.undo_linked_bill_id = None;
        self.selected_bill_id = None;
        if self.mode == Mode::Demo {
            if let Some(b) = self.bills.iter_mut().find(|b| b.id == id) {
                b.paid = false;
                b.linked_transaction_id = None;
                b.actual_paid_amount = None;
            }
            return;
        }
        let (Some(origin), Some(token)) = (self.session_origin.clone(), self.session_token.clone()) else {
            return;
        };
        self.pending_bill_ids.insert(id);
        self.workspace_pending = true;
        self.error = None;
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let result = api::undo_pay_item(&origin, &token, id, revision, remove_transaction);
            let _ = tx.send(WorkerEvent::BillToggled {
                token,
                id,
                error: result.err(),
            });
            if let Some(w) = waker {
                w();
            }
        });
    }

    fn set_bill_checked(&mut self, id: i64) {
        if !self.payday_can_toggle_bill(id) { return; }
        let Some(bill) = self.bills.iter_mut().find(|b| b.id == id) else { return; };
        if bill.skipped { return; }
        let next_done = !bill.paid;
        if self.mode == Mode::Demo {
            bill.paid = next_done;
            return;
        }
        let revision = bill.revision;
        let (Some(origin), Some(token)) = (self.session_origin.clone(), self.session_token.clone()) else {
            return;
        };
        self.pending_bill_ids.insert(id);
        self.workspace_pending = true;
        self.error = None;
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            // Never unconditionally delete linked expenses here; linked unchecks go through
            // confirm_undo_linked_bill via the confirmation side panel.
            let result = api::set_item_done(&origin, &token, id, next_done, revision);
            let _ = tx.send(WorkerEvent::BillToggled {
                token,
                id,
                error: result.err(),
            });
            if let Some(w) = waker {
                w();
            }
        });
    }

    fn confirm_bill_payment(&mut self, id: i64) {
        if !self.payday_can_write() { return; }
        let Some(bill) = self.bills.iter_mut().find(|b| b.id == id) else { return; };
        if bill.skipped || self.selected_bill_id != Some(id)
            || self.selected_bill_revision != Some(bill.revision) {
            self.error = Some("Item changed. Reopen its details before confirming.".into());
            return;
        }
        if bill.paid && (!self.record_bill_tx || !self.spending_enabled || bill.linked_transaction_id.is_some()) {
            self.selected_bill_id = None;
            return;
        }
        if !self.record_bill_tx || !self.spending_enabled {
            self.set_bill_checked(id);
            self.selected_bill_id = None;
            return;
        }
        let Some(cents) = api::parse_cents(&self.actual_bill_amount.text) else {
            self.error = Some("Enter a valid positive actual amount.".into());
            return;
        };
        let expected_revision = bill.revision;
        let dest_id = bill.destination_id;
        let pm = self.bill_payment_method.text.trim().to_string();
        let b_qty = self.bill_quantity.text.trim().to_string();
        let b_unit = MEASUREMENT_UNITS[self.bill_unit_idx % MEASUREMENT_UNITS.len()].to_string();
        let b_p_start = self.bill_period_start.text.trim().to_string();
        let b_p_end = self.bill_period_end.text.trim().to_string();
        self.selected_bill_id = None;
        self.bill_payment_method = TextEdit::new("");
        self.bill_show_details = false;
        self.bill_quantity = TextEdit::new("");
        self.bill_unit_idx = 0;
        self.bill_period_start = TextEdit::new("");
        self.bill_period_end = TextEdit::new("");
        self.error = None;
        if self.mode == Mode::Demo {
            // Actual payments never alter the plan.
            bill.paid = true;
            bill.actual_paid_amount = Some(cents);
            return;
        }
        let date = api::today_iso();
        self.spawn_live(move |origin, token| {
            let pm_opt = if pm.is_empty() { None } else { Some(pm.as_str()) };
            let qty_opt = if b_qty.is_empty() { None } else { Some(b_qty.as_str()) };
            let unit_opt = if b_unit.is_empty() { None } else { Some(b_unit.as_str()) };
            let ps_opt = if b_p_start.is_empty() { None } else { Some(b_p_start.as_str()) };
            let pe_opt = if b_p_end.is_empty() { None } else { Some(b_p_end.as_str()) };
            api::pay_item(origin, token, id, cents, expected_revision, true, dest_id, pm_opt, qty_opt, unit_opt, ps_opt, pe_opt, &date)
        });
    }

    fn link_expense_to_bill(&mut self, item_id: i64, tx_id: i64) {
        if !self.payday_can_write() { return; }
        let Some(expected_revision) = self.bills.iter().find(|b| b.id == item_id).map(|b| b.revision) else { return; };
        let Some(expected_tx_revision) = self.expenses.iter().find(|e| e.id == tx_id).map(|e| e.revision) else { return; };
        if self.selected_bill_id != Some(item_id) || self.selected_bill_revision != Some(expected_revision) {
            self.error = Some("Item changed. Reopen its details before linking.".into());
            return;
        }
        let exclude = self.link_exclude_budget;
        self.selected_bill_id = None;
        self.selected_bill_revision = None;
        self.link_exclude_budget = false;
        self.error = None;
        if self.mode == Mode::Demo {
            let amt = self.expenses.iter().find(|e| e.id == tx_id).map(|e| e.amount_cents.abs());
            if let Some(exp) = self.expenses.iter_mut().find(|e| e.id == tx_id) {
                exp.route_item_id = Some(item_id);
                exp.detached_from_route_item_id = None;
                if exclude {
                    exp.budget_id = None;
                    exp.in_budget = false;
                }
            }
            if let Some(bill) = self.bills.iter_mut().find(|b| b.id == item_id) {
                bill.linked_transaction_id = Some(tx_id);
                bill.actual_paid_amount = amt;
                bill.has_kept_expense = false;
                bill.kept_expense_amount = None;
            }
            return;
        }
        self.spawn_live(move |origin, token| {
            api::link_transaction(origin, token, item_id, tx_id, exclude, expected_revision, expected_tx_revision)
        });
    }

    fn toggle_skip_bill(&mut self, id: i64) {
        if !self.payday_can_write() { return; }
        let Some(bill) = self.bills.iter_mut().find(|b| b.id == id) else {
            return;
        };
        if bill.paid && !bill.skipped {
            self.error = Some("Undo the check before skipping this item.".into());
            return;
        }
        let next_skipped = !bill.skipped;
        if self.mode == Mode::Demo {
            bill.skipped = next_skipped;
            if next_skipped {
                bill.paid = false;
            } else {
                bill.amount_cents = bill.full_amount_cents;
            }
            return;
        }
        let decision = if next_skipped { "SKIPPED" } else { "FULL" };
        self.spawn_live(move |origin, token| api::decide_item(origin, token, id, decision));
    }

    fn open_bill_sheet(&mut self, id: i64) {
        if !self.payday_can_write() { return; }
        if self.selected_bill_id == Some(id) {
            self.selected_bill_id = None;
            return;
        }
        if let Some(b) = self.bills.iter().find(|b| b.id == id) {
            let is_account = b.destination_id.is_some_and(|did| {
                self.destinations.iter().any(|d| d.id == did && d.kind == "ACCOUNT")
            });
            self.edit_bill_amount = TextEdit::new(if b.amount_unknown { String::new() } else { api::format_cents_plain(b.full_amount_cents) });
            self.actual_bill_amount = TextEdit::new(api::format_cents_plain(b.amount_cents));
            self.bill_payment_method = TextEdit::new(b.payment_method.clone().unwrap_or_default());
            self.record_bill_tx = if b.paid { b.linked_transaction_id.is_none() && !b.has_kept_expense } else { !b.has_kept_expense && !is_account };
            self.link_exclude_budget = false;
            self.selected_bill_id = Some(id);
            self.finish_open = false;
            self.selected_bill_revision = Some(b.revision);
            self.error = None;
        }
    }

    fn open_finish_payday(&mut self) {
        if self.finish_open {
            self.finish_open = false;
            self.finish_step = FinishStep::Confirm;
            return;
        }
        self.selected_bill_id = None;
        self.finish_step = FinishStep::Confirm;
        self.finish_open = true;
        self.error = None;
    }

    fn select_history_year(&mut self, year: Option<u16>) {
        self.history_year = year;
        self.history_error = None;
        self.selected_history_idx = None;
        let Some(y) = year else {
            self.history_year_req_id = self.history_year_req_id.wrapping_add(1);
            self.history_loading_year = None;
            return;
        };
        if self.mode == Mode::Demo || self.history_summary_by_year.contains_key(&y) {
            self.history_year_req_id = self.history_year_req_id.wrapping_add(1);
            self.history_loading_year = None;
            return;
        }
        self.fetch_history_year_summary(y);
    }

    fn reset_spending_review(&mut self) {
        self.review_req_id = self.review_req_id.wrapping_add(1);
        self.spending_mode = 0;
        self.spending_review = None;
        self.review_category.clear();
        self.review_start = TextEdit::default();
        self.review_end = TextEdit::default();
        self.review_currency.clear();
        self.review_error = None;
        self.review_loading = false;
    }

    fn fetch_spending_review(&mut self) {
        if self.mode != Mode::Live {
            return;
        }
        let (Some(origin), Some(token)) = (self.session_origin.clone(), self.session_token.clone()) else {
            return;
        };
        self.review_req_id = self.review_req_id.wrapping_add(1);
        let req_id = self.review_req_id;
        // Clear previous review data immediately so stale totals never appear under new filters.
        self.spending_review = None;
        self.review_loading = true;
        self.review_error = None;
        let category = self.review_category.clone();
        let start = self.review_start.text.trim().to_string();
        let end = self.review_end.text.trim().to_string();
        let currency = self.review_currency.clone();
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let result = api::fetch_spending_review(
                &origin,
                &token,
                (!category.is_empty()).then_some(category.as_str()),
                (!start.is_empty()).then_some(start.as_str()),
                (!end.is_empty()).then_some(end.as_str()),
                (!currency.is_empty()).then_some(currency.as_str()),
            );
            let _ = tx.send(WorkerEvent::SpendingReviewLoaded {
                token,
                req_id,
                result,
            });
            if let Some(w) = waker {
                w();
            }
        });
    }

    fn fetch_history_year_summary(&mut self, year: u16) {
        if self.mode != Mode::Live {
            return;
        }
        let (Some(origin), Some(token)) = (self.session_origin.clone(), self.session_token.clone()) else {
            return;
        };
        self.history_year_req_id = self.history_year_req_id.wrapping_add(1);
        let req_id = self.history_year_req_id;
        self.history_loading_year = Some(year);
        self.history_error = None;
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let result = api::fetch_history_summary(&origin, &token, Some(year));
            let _ = tx.send(WorkerEvent::HistoryYearLoaded {
                token,
                year,
                req_id,
                result,
            });
            if let Some(w) = waker {
                w();
            }
        });
    }

    fn apply_history_year_loaded(
        &mut self,
        token: &str,
        year: u16,
        req_id: u64,
        result: Result<api::HistorySummary, String>,
    ) {
        if self.session_token.as_deref() != Some(token) {
            return;
        }
        if req_id != self.history_year_req_id {
            // Stale overlapping response from an earlier year selection.
            return;
        }
        self.history_loading_year = None;
        match result {
            Ok(summary) => {
                self.history_summary_by_year.insert(year, summary);
                if self.history_year == Some(year) {
                    self.history_error = None;
                }
            }
            Err(e) => {
                if self.history_year == Some(year) {
                    self.history_error = Some(e);
                }
            }
        }
    }

    fn finish_payday(&mut self, skip_open: bool) {
        if !self.payday_can_write() { return; }
        self.confirm_finish_payday = false;
        let open_ids: Vec<i64> = self
            .bills
            .iter()
            .filter(|b| !b.paid && !b.skipped)
            .map(|b| b.id)
            .collect();
        if self.mode == Mode::Demo {
            if skip_open {
                for b in &mut self.bills {
                    if !b.paid && !b.skipped {
                        b.skipped = true;
                    }
                }
            }
            let title = self.payday_title.clone();
            self.finish_open = false;
            self.finish_step = FinishStep::Confirm;
            self.status = format!("Finished {title}");
            return;
        }
        let Some(payday_id) = self.payday_id else {
            self.error = Some("No open payday to finish.".into());
            return;
        };
        let title = self.payday_title.clone();
        self.finish_open = false;
        self.finish_step = FinishStep::Confirm;
        self.status = format!("Finished {title}");
        self.spawn_live(move |origin, token| {
            if skip_open {
                for id in open_ids {
                    api::decide_item(origin, token, id, "SKIPPED")?;
                }
            }
            api::finish_payday(origin, token, payday_id)
        });
    }

    fn reopen_payday(&mut self, id: i64) {
        if self.mode != Mode::Live
            || self.history_summary.as_ref().and_then(api::HistorySummary::latest_closed_id) != Some(id)
        {
            return;
        }
        self.spawn_live_for(Some(id), move |origin, token| api::reopen_payday(origin, token, id));
    }

    fn save_bill_amount(&mut self, id: i64) {
        if !self.payday_can_write() { return; }
        let Some(bill) = self.bills.iter_mut().find(|b| b.id == id) else { return; };
        if self.selected_bill_id != Some(id) || self.selected_bill_revision != Some(bill.revision) {
            self.error = Some("Item changed. Reopen its details before saving.".into());
            return;
        }
        let cents = match api::parse_plan_cents(&self.edit_bill_amount.text) {
            Ok(cents) => cents,
            Err(msg) => { self.error = Some(msg.into()); return; }
        };
        if cents == (!bill.amount_unknown).then_some(bill.full_amount_cents) {
            self.selected_bill_id = None;
            return;
        }
        if self.mode == Mode::Demo {
            bill.full_amount_cents = cents.unwrap_or(0);
            bill.amount_cents = cents.unwrap_or(0);
            bill.amount_unknown = cents.is_none();
        }
        self.error = None;
        self.selected_bill_id = None;
        if self.mode == Mode::Live {
            self.spawn_live(move |origin, token| api::update_item_amount(origin, token, id, cents));
        }
    }

    fn delete_bill(&mut self, id: i64) {
        if !self.payday_can_write() { return; }
        if self.mode == Mode::Demo {
            self.bills.retain(|b| b.id != id);
        }
        if self.selected_bill_id == Some(id) {
            self.selected_bill_id = None;
        }
        if self.mode == Mode::Live {
            self.spawn_live(move |origin, token| api::delete_item(origin, token, id));
        }
    }

    fn save_pay_rule(&mut self) {
        let d1 = self.first_payday_day.clamp(1, 31);
        let d2 = self.second_payday_day.clamp(1, 31);
        let shift = self.shift_on_non_working;
        self.error = None;
        if self.mode == Mode::Demo {
            self.status = "Pay rule saved (offline demo).".into();
            return;
        }
        self.spawn_live(move |origin, token| api::update_pay_rule(origin, token, d1, d2, shift));
    }

    fn refresh_workspace(&mut self) {
        self.refresh_workspace_for(self.pending_create.as_ref().map(|a| a.payday_id).or(self.payday_id));
    }

    fn refresh_workspace_for(&mut self, selected_id: Option<i64>) {
        if self.workspace_pending { return; }
        self.error = None;
        if self.mode == Mode::Demo {
            self.status = "Up to date (offline demo).".into();
            return;
        }
        let (Some(origin), Some(token)) = (self.session_origin.clone(), self.session_token.clone()) else {
            return;
        };
        self.workspace_pending = true;
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let result = api::fetch_workspace_for(&origin, &token, selected_id);
            let _ = tx.send(WorkerEvent::Refreshed { token, result, saved: false, focus_payday: None });
            if let Some(w) = waker { w(); }
        });
    }

    fn clear_income_draft(&mut self) {
        self.income_amount_input = TextEdit::new("");
        self.income_note_input = TextEdit::new("");
        self.show_money_in = false;
        self.income_other = self.has_salary;
    }

    fn clear_item_draft(&mut self) {
        self.item_name_input = TextEdit::new("");
        self.item_amount_input = TextEdit::new("");
        self.show_add_item = false;
    }

    fn add_income(&mut self) {
        if !self.payday_can_write() { return; }
        let Some(cents) = api::parse_cents(&self.income_amount_input.text) else {
            self.error = Some("Enter a valid positive amount.".into());
            return;
        };
        let note = self.income_note_input.text.trim().to_string();
        if self.income_other && note.is_empty() {
            self.error = Some("Describe other income.".into());
            return;
        }
        let source = if self.income_other { "OTHER" } else { "SALARY" };
        self.error = None;
        if self.mode == Mode::Demo {
            self.received_cents += cents;
            self.has_money_in = true;
            self.has_salary |= !self.income_other;
            self.clear_income_draft();
            self.payday_notice = Some("Money in recorded.".into());
            return;
        }
        let payday_id = self.payday_id.unwrap();
        self.pending_create = Some(CreateAttempt {
            payday_id,
            kind: CreateKind::Income {
                amount: cents, source: source.into(), note: (!note.is_empty()).then(|| note.clone()),
                prior_ids: self.income_ids.clone(),
            },
        });
        self.spawn_payday_create(payday_id, move |origin, token| {
            api::add_income(origin, token, payday_id, cents, source, (!note.is_empty()).then_some(note.as_str()))
                .map(CreatedPaydayRecord::Income)
        });
    }

    fn add_item(&mut self) {
        if !self.payday_can_write() { return; }
        let name = self.item_name_input.text.trim().to_string();
        if name.is_empty() {
            self.error = Some("Enter an item name.".into());
            return;
        }
        let cents = match api::parse_plan_cents(&self.item_amount_input.text) {
            Ok(cents) => cents,
            Err(msg) => { self.error = Some(msg.into()); return; }
        };
        self.error = None;
        if self.mode == Mode::Demo {
            let id = self.alloc_id();
            self.bills.push(BillRow {
                id,
                name: name.clone(),
                subtitle: "Added".into(),
                amount_cents: cents.unwrap_or(0),
                full_amount_cents: cents.unwrap_or(0),
                amount_unknown: cents.is_none(),
                due_date: None,
                paid: false,
                skipped: false,
                revision: 0,
                icon: None,
                destination_id: None, linked_transaction_id: None,
                actual_paid_amount: None,
                paid_on: None,
                payment_method: None,
                has_kept_expense: false,
                kept_expense_amount: None,
            });
            self.clear_item_draft();
            self.payday_notice = Some(format!("Added {name} · {} planned items", self.bills.iter().filter(|b| !b.skipped).count()));
            return;
        }
        let payday_id = self.payday_id.unwrap();
        self.pending_create = Some(CreateAttempt {
            payday_id,
            kind: CreateKind::Item { name: name.clone(), prior_ids: self.bills.iter().map(|b| b.id).collect() },
        });
        self.spawn_payday_create(payday_id, move |origin, token| {
            api::add_route_item(origin, token, payday_id, &name, cents).map(CreatedPaydayRecord::Item)
        });
    }

    fn toggle_recap(&mut self) {
        self.show_recap = !self.show_recap;
        if !self.show_recap {
            return;
        }
        if self.mode == Mode::Demo {
            let mut totals: std::collections::BTreeMap<String, i64> = std::collections::BTreeMap::new();
            for e in &self.expenses {
                *totals.entry(e.category.clone()).or_insert(0) += e.amount_cents;
            }
            let mut top_categories: Vec<api::CategorySpend> = totals
                .into_iter()
                .map(|(category, amount)| api::CategorySpend { category, amount })
                .collect();
            top_categories.sort_by_key(|a| std::cmp::Reverse(a.amount));
            top_categories.truncate(5);
            let net_spent = self.spent_cents();
            let remaining = self.budget_cents - net_spent;
            let percent_used = if self.budget_cents > 0 {
                (net_spent.max(0) * 100) / self.budget_cents
            } else {
                0
            };
            self.recap = Some(api::BudgetRecap {
                currency: self.budget_currency.clone(),
                net_spent: Some(net_spent),
                remaining: Some(remaining),
                budget_amount: self.budget_cents,
                percent_used: Some(percent_used),
                is_overspent: Some(net_spent > self.budget_cents),
                recorded_by_currency: Vec::new(),
                top_categories,
                payday_variance: None,
            });
            return;
        }
        let (Some(origin), Some(token), Some(bid)) = (
            self.session_origin.clone(),
            self.session_token.clone(),
            self.budget_id,
        ) else {
            return;
        };
        self.busy = true;
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let event = match api::fetch_budget_recap(&origin, &token, bid) {
                Ok(recap) => WorkerEvent::RecapLoaded(recap),
                Err(msg) => WorkerEvent::Error(msg),
            };
            let _ = tx.send(event);
            if let Some(w) = waker {
                w();
            }
        });
    }

    fn confirm_budget_currency(&mut self) {
        let Some(bid) = self.budget_id else { return; };
        let code = BUDGET_CURRENCIES[self.confirm_currency_idx % BUDGET_CURRENCIES.len()].to_string();
        if self.mode == Mode::Demo {
            self.budget_currency = Some(code);
            return;
        }
        self.spawn_live(move |origin, token| api::confirm_budget_currency(origin, token, bid, &code));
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

    fn start_edit_expense(&mut self, id: i64) {
        let from_expenses = self.expenses.iter().find(|x| x.id == id).map(|e| {
            (
                e.name.clone(),
                e.amount_cents.abs(),
                e.payment_method.clone(),
                e.kind.clone(),
                e.category.clone(),
                e.quantity.clone(),
                e.unit.clone(),
                e.billing_period_start.clone(),
                e.billing_period_end.clone(),
                EditExpenseMeta {
                    occurred_on: e.occurred_on.clone(),
                    route_item_id: e.route_item_id,
                    revision: e.revision,
                    original_budget_id: e.budget_id,
                    note: e.note.clone(),
                    destination_id: e.destination_id,
                    to_destination_id: e.to_destination_id,
                },
            )
        });
        let found = from_expenses.or_else(|| {
            self.spending_review
                .as_ref()
                .and_then(|r| r.entries.iter().find(|x| x.id == id))
                .map(|re| {
                    let title = if re.merchant.trim().is_empty() {
                        re.category.clone()
                    } else {
                        re.merchant.clone()
                    };
                    (
                        title,
                        re.amount,
                        re.payment_method.clone().unwrap_or_default(),
                        re.tx_type.clone(),
                        re.category.clone(),
                        re.quantity.clone(),
                        re.unit.clone(),
                        re.billing_period_start.clone(),
                        re.billing_period_end.clone(),
                        EditExpenseMeta {
                            occurred_on: re.occurred_on.clone(),
                            route_item_id: re.route_item_id,
                            revision: re.revision,
                            original_budget_id: re.budget_id,
                            note: re.note.clone(),
                            destination_id: re.destination_id,
                            to_destination_id: re.to_destination_id,
                        },
                    )
                })
        });
        let Some((name, abs_cents, pm, kind, category, qty, unit, p_start, p_end, meta)) = found else {
            return;
        };
        self.editing_expense_id = Some(id);
        self.exp_name_input = TextEdit::new(name);
        self.exp_amount_input = TextEdit::new(api::format_cents_plain(abs_cents));
        self.exp_payment_method = TextEdit::new(pm);
        self.exp_is_refund = kind == "REFUND";
        if let Some(pos) = EXPENSE_CATEGORIES.iter().position(|c| *c == category) {
            self.exp_category_idx = pos;
            self.exp_custom_category = None;
        } else {
            self.exp_category_idx = 0;
            self.exp_custom_category = Some(category);
        }
        self.exp_quantity = TextEdit::new(qty.clone().unwrap_or_default());
        self.exp_unit_idx = unit
            .as_deref()
            .and_then(|u| MEASUREMENT_UNITS.iter().position(|p| *p == u))
            .unwrap_or(0);
        self.exp_period_start = TextEdit::new(p_start.clone().unwrap_or_default());
        self.exp_period_end = TextEdit::new(p_end.clone().unwrap_or_default());
        self.exp_show_details = qty.is_some()
            || unit.is_some()
            || p_start.is_some()
            || p_end.is_some();
        self.exp_budget_mode = if meta.original_budget_id.is_some() { 2 } else { 1 };
        self.editing_expense_meta = Some(meta);
        self.error = None;
    }

    fn cancel_edit_expense(&mut self) {
        self.editing_expense_id = None;
        self.editing_expense_meta = None;
        self.exp_name_input = TextEdit::new("");
        self.exp_amount_input = TextEdit::new("");
        self.exp_payment_method = TextEdit::new("");
        self.exp_custom_category = None;
        self.exp_show_details = false;
        self.exp_quantity = TextEdit::new("");
        self.exp_unit_idx = 0;
        self.exp_period_start = TextEdit::new("");
        self.exp_period_end = TextEdit::new("");
        self.exp_is_refund = false;
        self.exp_budget_mode = 0;
        self.error = None;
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
            if self.exp_is_refund { "Refund".to_string() } else { "Expense".to_string() }
        } else {
            label
        };
        let category = self
            .exp_custom_category
            .clone()
            .unwrap_or_else(|| EXPENSE_CATEGORIES[self.exp_category_idx % EXPENSE_CATEGORIES.len()].to_string());
        let kind = if self.exp_is_refund { "REFUND" } else { "EXPENSE" };
        let signed_cents = if self.exp_is_refund { -cents } else { cents };
        let qty_str = self.exp_quantity.text.trim().to_string();
        let unit_str = MEASUREMENT_UNITS[self.exp_unit_idx % MEASUREMENT_UNITS.len()].to_string();
        let p_start = self.exp_period_start.text.trim().to_string();
        let p_end = self.exp_period_end.text.trim().to_string();

        if self.mode == Mode::Demo {
            let pm = self.exp_payment_method.text.trim().to_string();
            let mut meta = format!("{category} · Jul 19");
            if !pm.is_empty() {
                meta.push_str(" · ");
                meta.push_str(&pm);
            }
            if !qty_str.is_empty() && !unit_str.is_empty() {
                meta.push_str(" · ");
                meta.push_str(&qty_str);
                meta.push(' ');
                meta.push_str(&unit_str);
            }
            if self.exp_is_refund {
                meta.push_str(" · Refund");
            }
            let qty_opt = if qty_str.is_empty() { None } else { Some(qty_str) };
            let unit_opt = if unit_str.is_empty() { None } else { Some(unit_str) };
            let ps_opt = if p_start.is_empty() { None } else { Some(p_start) };
            let pe_opt = if p_end.is_empty() { None } else { Some(p_end) };
            if let Some(edit_id) = self.editing_expense_id {
                let budget_id = match self.exp_budget_mode {
                    1 => None,
                    2 => self.budget_id,
                    _ => if self.exp_is_refund { None } else { self.budget_id },
                };
                if let Some(e) = self.expenses.iter_mut().find(|x| x.id == edit_id) {
                    e.name = display_name;
                    e.category = category;
                    e.meta = meta;
                    e.amount_cents = signed_cents;
                    e.kind = kind.into();
                    e.payment_method = pm;
                    e.quantity = qty_opt;
                    e.unit = unit_opt;
                    e.billing_period_start = ps_opt;
                    e.billing_period_end = pe_opt;
                    e.budget_id = budget_id;
                    e.in_budget = self.budget_id.is_none() || budget_id == self.budget_id;
                }
            } else {
                let id = self.alloc_id();
                let budget_id = match self.exp_budget_mode {
                    1 => None,
                    2 => self.budget_id,
                    _ => if self.exp_is_refund { None } else { self.budget_id },
                };
                self.expenses.push(ExpenseRow {
                    id,
                    revision: 0,
                    name: display_name,
                    category,
                    meta,
                    amount_cents: signed_cents,
                    currency: self.currency.clone(),
                    kind: kind.into(),
                    occurred_on: "2026-07-19".into(),
                    payment_method: pm,
                    note: String::new(),
                    destination_id: None,
                    to_destination_id: None,
                    quantity: qty_opt,
                    unit: unit_opt,
                    billing_period_start: ps_opt,
                    billing_period_end: pe_opt,
                    budget_id,
                    route_item_id: None,
                    detached_from_route_item_id: None,
                    in_budget: self.budget_id.is_none() || budget_id == self.budget_id,
                });
            }
            self.cancel_edit_expense();
            return;
        }

        if self.workspace_pending || self.workspace_needs_refresh { return; }
        let pm = self.exp_payment_method.text.trim().to_string();
        let edit_id = self.editing_expense_id;
        let saved_meta = self.editing_expense_meta.clone();
        let existing_meta = saved_meta.or_else(|| {
            edit_id.and_then(|eid| {
                self.expenses.iter().find(|x| x.id == eid).map(|x| EditExpenseMeta {
                    occurred_on: x.occurred_on.clone(),
                    route_item_id: x.route_item_id,
                    revision: x.revision,
                    original_budget_id: x.budget_id,
                    note: x.note.clone(),
                    destination_id: x.destination_id,
                    to_destination_id: x.to_destination_id,
                })
            })
        });
        let (budget_id, auto_budget) = match self.exp_budget_mode {
            1 => (Some(None), Some(false)),
            // Preserve the edited expense's original budget ID so editing a historical-budget
            // entry from Review never silently reassigns it to the active budget.
            2 => {
                let target_bid = existing_meta
                    .as_ref()
                    .and_then(|m| m.original_budget_id)
                    .or(self.budget_id);
                (target_bid.map(Some), Some(false))
            }
            _ if self.exp_is_refund => (Some(None), Some(false)),
            _ => (None, edit_id.is_some().then_some(true)),
        };
        let cat = category;
        self.cancel_edit_expense();
        let date = existing_meta
            .as_ref()
            .map(|m| m.occurred_on.clone())
            .unwrap_or_else(api::today_iso);
        let route_item_id = existing_meta.as_ref().and_then(|m| m.route_item_id);
        let expected_rev = existing_meta.as_ref().map(|m| m.revision);
        let note = existing_meta.as_ref().map(|m| m.note.clone()).unwrap_or_default();
        let dest_id = existing_meta.as_ref().and_then(|m| m.destination_id);
        let to_dest_id = existing_meta.as_ref().and_then(|m| m.to_destination_id);
        self.spawn_live(move |origin, token| {
            let pm_opt = if pm.is_empty() { None } else { Some(pm.as_str()) };
            let qty_opt = if qty_str.is_empty() { None } else { Some(qty_str.as_str()) };
            let unit_opt = if unit_str.is_empty() { None } else { Some(unit_str.as_str()) };
            let ps_opt = if p_start.is_empty() { None } else { Some(p_start.as_str()) };
            let pe_opt = if p_end.is_empty() { None } else { Some(p_end.as_str()) };
            if let Some(eid) = edit_id {
                api::update_expense(origin, token, eid, kind, cents, &cat, &display_name, &note, dest_id, to_dest_id, &date, pm_opt, qty_opt, unit_opt, ps_opt, pe_opt, budget_id, auto_budget, route_item_id, expected_rev)
            } else {
                api::create_expense(origin, token, kind, cents, &cat, &display_name, &date, pm_opt, qty_opt, unit_opt, ps_opt, pe_opt, budget_id)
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
                icon: None,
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
            self.destinations.push(DestinationRow {
                id,
                name,
                kind,
                opening_balance: 0,
                current_balance: 0,
            });
            return;
        }
        self.spawn_live(move |origin, token| api::create_destination(origin, token, &name, kind));
    }

    fn save_profile(&mut self) {
        let username = self.profile_username.text.trim().to_string();
        let display_name = self.profile_display_name.text.trim().to_string();
        if username.is_empty() {
            self.error = Some("Username cannot be empty.".into());
            return;
        }
        self.error = None;
        if self.mode == Mode::Demo {
            self.status = "Demo profile updated in memory only.".into();
            return;
        }
        self.spawn_live(move |origin, token| {
            api::update_profile(origin, token, &username, &display_name)
        });
    }

    fn close_admin_panel(&mut self) {
        self.user_panel = UserPanel::List;
        self.new_demo = false;
        self.admin_new_user = TextEdit::new("");
        self.admin_new_user_pw = TextEdit::new("").secure();
        self.admin_rotated_pw = None;
        self.confirm_revoke = false;
        self.admin_user_status.clear();
        self.error = None;
    }

    fn run_admin(&mut self, message: &'static str, reload: bool, generated: Option<(String, String)>,
        op: impl FnOnce(&str, &str) -> Result<(), String> + Send + 'static) {
        if self.admin_pending { return; }
        let (Some(origin), Some(token)) = (self.session_origin.clone(), self.session_token.clone()) else { return; };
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

    fn change_user_password(&mut self) {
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
        let (Some(origin), Some(token)) = (self.session_origin.clone(), self.session_token.clone()) else {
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

    fn change_admin_password(&mut self) {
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

    fn create_admin_user(&mut self) {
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

    fn toggle_admin_user_enabled(&mut self, id: i64) {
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

    fn toggle_admin_user_banned(&mut self, id: i64) {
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

    fn rotate_admin_user_password(&mut self, id: i64) {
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

    fn delete_admin_user(&mut self, id: i64) {
        if self.mode == Mode::Demo {
            self.admin_users.retain(|u| u.id != id);
            self.close_admin_panel();
            self.admin_user_status = "Deleted user (demo).".into();
            return;
        }
        self.run_admin("User deleted.", true, None, move |origin, token| api::delete_user(origin, token, id));
    }

    fn reload_backups(&self) {
        let (Some(o), Some(t)) = (self.session_origin.clone(), self.session_token.clone()) else { return; };
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let result = api::fetch_backups(&o, &t);
            let _ = tx.send(WorkerEvent::Backups(t, result));
            if let Some(w) = waker { w(); }
        });
    }

    fn create_admin_backup(&mut self) {
        self.error = None;
        if self.mode == Mode::Demo {
            self.admin_backup_status = "Backup created (demo).".into();
            return;
        }
        self.run_admin("Backup created.", false, None, api::create_backup);
    }

    fn revoke_all_user_sessions(&mut self) {
        self.error = None;
        if self.mode == Mode::Demo {
            self.admin_status = "Signed out all users (demo).".into();
            return;
        }
        self.run_admin("Signed out all users.", false, None, api::revoke_all_sessions);
    }

    fn save_server_settings(&mut self) {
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

    fn record_transfer(&mut self) {
        let accounts: Vec<i64> = self
            .destinations
            .iter()
            .filter(|d| d.kind == "ACCOUNT")
            .map(|d| d.id)
            .collect();
        if accounts.len() < 2 {
            self.error = Some("Add at least two accounts to transfer.".into());
            return;
        }
        let from_id = accounts[self.transfer_from_idx % accounts.len()];
        let to_id = accounts[self.transfer_to_idx % accounts.len()];
        if from_id == to_id {
            self.error = Some("Pick two different accounts.".into());
            return;
        }
        let Some(cents) = api::parse_cents(&self.transfer_amount_input.text) else {
            self.error = Some("Enter a valid positive transfer amount.".into());
            return;
        };
        self.transfer_amount_input = TextEdit::new("");
        self.error = None;
        if self.mode == Mode::Demo {
            for d in &mut self.destinations {
                if d.id == from_id {
                    d.current_balance -= cents;
                } else if d.id == to_id {
                    d.current_balance += cents;
                }
            }
            return;
        }
        let date = api::today_iso();
        self.spawn_live(move |origin, token| {
            api::create_transfer(origin, token, from_id, to_id, cents, &date)
        });
    }

    fn delete_destination(&mut self, id: i64) {
        if self.editing_dest_id == Some(id) {
            self.editing_dest_id = None;
        }
        if self.mode == Mode::Demo {
            self.destinations.retain(|d| d.id != id);
            return;
        }
        self.spawn_live(move |origin, token| api::delete_destination(origin, token, id));
    }

    fn save_destination_rename(&mut self, id: i64) {
        let name = self.edit_dest_name.text.trim().to_string();
        if name.is_empty() {
            self.error = Some("Enter a destination name.".into());
            return;
        }
        if let Some(d) = self.destinations.iter_mut().find(|d| d.id == id) {
            d.name = name.clone();
        }
        self.editing_dest_id = None;
        self.error = None;
        if self.mode == Mode::Live {
            self.spawn_live(move |origin, token| api::rename_destination(origin, token, id, &name));
        }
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

    fn set_theme_pref(&mut self, pref: ThemePref) {
        self.theme_pref = pref;
        match pref {
            ThemePref::Light => self.dark = false,
            ThemePref::Dark => self.dark = true,
            ThemePref::System => {}
        }
        self.save_appearance_prefs();
    }

    fn set_palette_id(&mut self, id: &str) {
        self.palette_id = palettes::palette_by_id(id).id.to_string();
        self.save_appearance_prefs();
    }

    fn appearance_prefs_path() -> Option<std::path::PathBuf> {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
            && !xdg.trim().is_empty()
        {
            return Some(std::path::PathBuf::from(xdg).join("kinsena").join("appearance.json"));
        }
        if let Ok(appdata) = std::env::var("APPDATA")
            && !appdata.trim().is_empty()
        {
            return Some(std::path::PathBuf::from(appdata).join("kinsena").join("appearance.json"));
        }
        std::env::var("HOME")
            .ok()
            .filter(|h| !h.trim().is_empty())
            .map(|h| std::path::PathBuf::from(h).join(".config").join("kinsena").join("appearance.json"))
    }

    fn encode_appearance_prefs(&self) -> String {
        let theme = match self.theme_pref {
            ThemePref::System => "system",
            ThemePref::Light => "light",
            ThemePref::Dark => "dark",
        };
        serde_json::json!({
            "theme": theme,
            "palette": self.palette_id,
        })
        .to_string()
    }

    fn apply_appearance_json(&mut self, raw: &str) {
        let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
            return;
        };
        if let Some(t) = val.get("theme").and_then(|v| v.as_str()) {
            match t {
                "light" => {
                    self.theme_pref = ThemePref::Light;
                    self.dark = false;
                }
                "dark" => {
                    self.theme_pref = ThemePref::Dark;
                    self.dark = true;
                }
                "system" => {
                    self.theme_pref = ThemePref::System;
                }
                _ => {}
            }
        }
        if let Some(p) = val.get("palette").and_then(|v| v.as_str()) {
            self.palette_id = palettes::palette_by_id(p).id.to_string();
        }
    }

    fn save_appearance_prefs(&self) {
        if cfg!(test) || std::env::args().any(|a| a == "--scene" || a == "--snap") {
            return;
        }
        let Some(path) = Self::appearance_prefs_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, self.encode_appearance_prefs());
    }

    fn load_appearance_prefs(&mut self) {
        if cfg!(test) || std::env::args().any(|a| a == "--scene" || a == "--snap") {
            return;
        }
        let Some(path) = Self::appearance_prefs_path() else {
            return;
        };
        if let Ok(raw) = std::fs::read_to_string(path) {
            self.apply_appearance_json(&raw);
        }
    }

    fn check_for_updates(&mut self) {
        if self.checking_updates {
            return;
        }
        self.checking_updates = true;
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

    fn start_self_update(&mut self) {
        if matches!(self.update_stage, UpdateStage::Downloading(_) | UpdateStage::Verifying) {
            return;
        }
        let Some(tag) = self.update_available_tag.clone() else {
            return;
        };
        let (Some(current_ver), Some(next_ver)) = (
            api::parse_desktop_version(&format!("desktop-v{}", env!("CARGO_PKG_VERSION"))),
            api::parse_desktop_version(&tag),
        ) else {
            self.update_stage = UpdateStage::Failed("Invalid desktop version tag.".into());
            return;
        };
        if !api::is_newer_version(next_ver, current_ver) {
            self.update_stage = UpdateStage::Failed("Refusing to install non-newer version.".into());
            return;
        }
        let Some(pub_pem) = updater::configured_public_key() else {
            self.update_stage = UpdateStage::Failed(
                "Self-update disabled: no trusted Ed25519 public key configured.".into(),
            );
            return;
        };
        let Some(platform) = updater::current_platform() else {
            self.update_stage = UpdateStage::Failed("Unsupported platform for self-update.".into());
            return;
        };
        let target_exe = match std::env::current_exe() {
            Ok(p) => p,
            Err(e) => {
                self.update_stage = UpdateStage::Failed(format!("Could not locate current binary: {e}"));
                return;
            }
        };
        self.update_stage = UpdateStage::Downloading(None);
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let res = (|| -> Result<std::path::PathBuf, String> {
                let assets = updater::fetch_release_assets(&tag, platform)?;
                let tx_prog = tx.clone();
                let waker_prog = waker.clone();
                let archive = updater::download_and_verify(&assets, &pub_pem, platform, |p| {
                    let _ = tx_prog.send(WorkerEvent::UpdateProgress(p));
                    if let Some(w) = &waker_prog {
                        w();
                    }
                })?;
                let _ = tx.send(WorkerEvent::UpdateVerifying);
                if let Some(w) = &waker {
                    w();
                }
                let swap_res = updater::extract_and_swap(&archive, &target_exe);
                let _ = std::fs::remove_file(&archive);
                swap_res?;
                Ok(target_exe)
            })();
            match res {
                Ok(exe) => {
                    let _ = tx.send(WorkerEvent::UpdateReady(exe));
                }
                Err(e) => {
                    let _ = tx.send(WorkerEvent::UpdateFailed(e));
                }
            }
            if let Some(w) = waker {
                w();
            }
        });
    }

    fn restart_updated_app(&mut self) {
        if let UpdateStage::ReadyToRestart(exe) = &self.update_stage {
            match updater::restart_app(exe) {
                Ok(()) => std::process::exit(0),
                Err(e) => self.update_stage = UpdateStage::Failed(e),
            }
        }
    }

    fn logout(&mut self) {
        self.close_admin_panel();
        self.admin_current_pw = TextEdit::new("").secure();
        self.admin_new_pw = TextEdit::new("").secure();
        self.user_current_pw = TextEdit::new("").secure();
        self.user_new_pw = TextEdit::new("").secure();
        self.user_pw_status.clear();
        self.user_pw_error.clear();
        self.user_pw_busy = false;
        self.session_role.clear();
        self.profile_username = TextEdit::new("");
        self.profile_display_name = TextEdit::new("");
        self.admin_users.clear();
        self.admin_pending = false;
        self.admin_backups.clear();
        self.settings_loaded = false;
        self.admin_tab = AdminTab::Users;
        if let (Some(origin), Some(token)) = (self.session_origin.take(), self.session_token.take()) {
            thread::spawn(move || api::logout(&origin, &token));
        }
        let fresh = Self::default();
        self.next_id = fresh.next_id;
        self.payday_id = fresh.payday_id;
        self.payday_title = fresh.payday_title;
        self.received_cents = fresh.received_cents;
        self.bills = fresh.bills;
        self.selected_bill_id = fresh.selected_bill_id;
        self.budget_id = fresh.budget_id;
        self.budget_name = fresh.budget_name;
        self.budget_start = fresh.budget_start;
        self.budget_end = fresh.budget_end;
        self.budget_cents = fresh.budget_cents;
        self.days_left = fresh.days_left;
        self.expenses = fresh.expenses;
        self.recap = fresh.recap;
        self.history = fresh.history;
        self.history_summary = None;
        self.history_summary_by_year.clear();
        self.history_loading_year = None;
        self.history_year_req_id = self.history_year_req_id.wrapping_add(1);
        self.history_error = None;
        self.reset_spending_review();
        self.defaults = fresh.defaults;
        self.destinations = fresh.destinations;
        self.holidays = fresh.holidays;
        self.currency = fresh.currency;
        self.mode = Mode::Demo;
        self.workspace_pending = false;
        self.pending_bill_ids.clear();
        self.workspace_needs_refresh = false;
        self.pending_create = None;
        self.payday_notice = None;
        self.close_payday_forms();
        self.tab = Tab::Login;
        self.settings_tab = SettingsTab::Appearance;
        self.pass_input = TextEdit::new("").secure();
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

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let effective_dark = match s.theme_pref {
        ThemePref::System => cx.system_dark(),
        ThemePref::Light => false,
        ThemePref::Dark => true,
    };
    let t = theme::theme(&s.palette_id, effective_dark);
    if s.tab == Tab::Login {
        return views::view_login(s, &t, cx.window_size().0);
    }
    if s.tab == Tab::Admin {
        return views::view_admin(s, &t);
    }
    let body = match s.tab {
        Tab::Payday => views::view_payday(s, &t),
        Tab::Spending => views::view_spending(s, &t),
        Tab::History => views::view_history(s, &t),
        Tab::Defaults => views::view_defaults(s, &t),
        Tab::Calendar => views::view_calendar(s, &t),
        Tab::Settings => views::view_settings(s, &t),
        Tab::Admin | Tab::Login => unreachable!(),
    };
    let content_max_w = match s.tab {
        Tab::Payday if s.selected_bill_id.is_some() || s.finish_open => 1120.0,
        _ => 680.0,
    };
    let centered_body = rune::col()
        .grow(1.0)
        .w(0.0)
        .h_full()
        .items_center()
        .child(rune::col().w_full().max_w(content_max_w).h_full().child(body));
    row().w_full().h_full().fill(t.canvas).child(views::view_sidebar(s, &t)).child(centered_body)
}

fn setup(s: &mut State, waker: Waker) {
    s.waker = Some(waker);
    let headless = std::env::args().any(|a| a == "--scene" || a == "--snap");
    if !headless {
        updater::cleanup_old_binary();
        s.load_appearance_prefs();
        s.check_for_updates();
    }
}

fn poll(s: &mut State, now: f64, _tx: &mut Tx) -> bool {
    let mut changed = false;
    while let Ok(event) = s.rx.try_recv() {
        changed = true;
        s.busy = false;
        s.status.clear();
        match event {
            WorkerEvent::SignedIn {
                origin,
                token,
                profile,
                snapshot,
            } => {
                s.session_origin = Some(origin);
                s.session_token = Some(token);
                s.pass_input = TextEdit::new("").secure();
                s.mode = Mode::Live;
                s.last_sync_at = now;
                s.error = None;
                if let Some(snap) = snapshot {
                    s.apply_snapshot(snap);
                }
                s.profile_username = TextEdit::new(&profile.username);
                s.profile_display_name = TextEdit::new(&profile.display_name);
                s.session_role = profile.role;
                if s.session_role == "admin" {
                    s.tab = Tab::Admin;
                    s.admin_users.clear();
                    s.reload_backups();
                    s.run_admin("", true, None, |_, _| Ok(()));
                    if let (Some(o), Some(t)) = (s.session_origin.clone(), s.session_token.clone()) {
                        let tx = s.tx.clone();
                        let waker = s.waker.clone();
                        thread::spawn(move || {
                            let result = api::fetch_admin_settings(&o, &t);
                            let _ = tx.send(WorkerEvent::ServerSettings(t, result));
                            if let Some(w) = waker { w(); }
                        });
                    }
                } else {
                    s.tab = Tab::Payday;
                }
            }
            WorkerEvent::BillToggled { token, id, error } => {
                if s.session_token.as_ref() != Some(&token) { continue; }
                s.pending_bill_ids.remove(&id);
                if let Some(msg) = error {
                    s.error = Some(msg);
                }
                if s.pending_bill_ids.is_empty() {
                    s.workspace_pending = false;
                    s.refresh_workspace();
                }
            }
            WorkerEvent::Refreshed { token, result, saved, focus_payday } => {
                if s.session_token.as_ref() != Some(&token) { continue; }
                s.workspace_pending = false;
                s.last_sync_at = now;
                match result {
                    Ok(snapshot) => {
                        s.error = None;
                        s.workspace_needs_refresh = false;
                        s.apply_snapshot(snapshot);
                        if focus_payday.is_some() && s.payday_id == focus_payday && s.tab == Tab::History {
                            s.selected_history_idx = None;
                            s.tab = Tab::Payday;
                        }
                    }
                    Err(msg) => {
                        s.workspace_needs_refresh = true;
                        s.error = Some(if saved {
                            format!("Saved, but could not refresh. Retry refresh only. {msg}")
                        } else {
                            format!("Could not confirm current data. Refresh before retrying. {msg}")
                        });
                    }
                }
            }
            WorkerEvent::PaydayCreated { token, payday_id, created, refreshed } => {
                if s.session_token.as_ref() != Some(&token) { continue; }
                s.workspace_pending = false;
                s.last_sync_at = now;
                if s.payday_id != Some(payday_id) { continue; }
                let confirmed = match created {
                    Ok(CreatedPaydayRecord::Item(item)) => {
                        s.pending_create = None;
                        let name = item.name.clone();
                        if !s.bills.iter().any(|b| b.id == item.id) {
                            s.bills.push(State::bill_from_item(item));
                        }
                        s.clear_item_draft();
                        Some(format!("Added {name} · {} planned items", s.bills.iter().filter(|b| !b.skipped).count()))
                    }
                    Ok(CreatedPaydayRecord::Income(detail)) => {
                        s.pending_create = None;
                        s.apply_payday_detail(detail);
                        s.clear_income_draft();
                        Some("Money in recorded.".into())
                    }
                    Err(err) => {
                        if err.rejected {
                            s.pending_create = None;
                            s.error = Some(err.message);
                        } else {
                            s.error = Some(format!("{}. Checking whether the save reached the server.", err.message));
                        }
                        None
                    }
                };
                s.payday_notice = confirmed.clone();
                match refreshed {
                    Ok(snapshot) => {
                        s.workspace_needs_refresh = false;
                        s.apply_snapshot(snapshot);
                    }
                    Err(msg) => {
                        s.workspace_needs_refresh = true;
                        s.error = Some(if confirmed.is_some() {
                            format!("Saved. Refresh failed; retry refresh only. {msg}")
                        } else {
                            format!("Save not confirmed. Refresh before retrying. {msg}")
                        });
                    }
                }
            }
            WorkerEvent::HistoryYearLoaded { token, year, req_id, result } => {
                s.apply_history_year_loaded(&token, year, req_id, result);
            }
            WorkerEvent::SpendingReviewLoaded { token, req_id, result } => {
                if s.session_token.as_deref() == Some(token.as_str())
                    && req_id == s.review_req_id
                {
                    s.review_loading = false;
                    match result {
                        Ok(review) => {
                            s.spending_review = Some(review);
                            s.review_error = None;
                        }
                        Err(err) => {
                            s.review_error = Some(err);
                        }
                    }
                }
            }
            WorkerEvent::Backups(token, result) => {
                if s.session_token.as_ref() != Some(&token) { continue; }
                match result {
                    Ok(backups) => s.admin_backups = backups,
                    Err(e) => s.admin_backup_status = e,
                }
            }
            WorkerEvent::ServerSettings(token, result) => {
                if s.session_token.as_ref() != Some(&token) { continue; }
                match result {
                    Ok(settings) => {
                        s.admin_server_name = TextEdit::new(&settings.server_name);
                        s.admin_demo_enabled = settings.demo_enabled;
                        s.admin_maintenance_mode = settings.maintenance_mode;
                        s.settings_loaded = true;
                    }
                    Err(e) => s.error = Some(e),
                }
            }
            WorkerEvent::AdminResult(token, result) => {
                if s.session_token.as_ref() != Some(&token) { continue; }
                s.admin_pending = false;
                match result {
                    Ok(done) => {
                        if let Some(users) = done.users {
                            s.close_admin_panel();
                            s.admin_rotated_pw = done.generated;
                            s.admin_user_status = done.message.into();
                            match users {
                                Ok(list) => s.admin_users = list,
                                Err(e) => { s.admin_users.clear(); s.error = Some(e); }
                            }
                        } else {
                            match s.admin_tab {
                                AdminTab::Security => {
                                    s.admin_pw_status = done.message.into();
                                    s.admin_current_pw = TextEdit::new("").secure();
                                    s.admin_new_pw = TextEdit::new("").secure();
                                }
                                AdminTab::Backups => { s.admin_backup_status = done.message.into(); s.reload_backups(); }
                                _ => s.admin_status = done.message.into(),
                            }
                        }
                    }
                    Err(e) => s.error = Some(e),
                }
            }
            WorkerEvent::RecapLoaded(recap) => {
                s.recap = Some(recap);
            }
            WorkerEvent::UpdateChecked(msg) => {
                s.checking_updates = false;
                if !matches!(s.update_stage, UpdateStage::ReadyToRestart(_)) {
                    if let Some(tag) = msg.strip_prefix("Update available: ") {
                        s.update_available_tag = Some(tag.to_string());
                    } else if msg.starts_with("Current (") {
                        s.update_available_tag = None;
                        s.update_stage = UpdateStage::Idle;
                    }
                    s.update_status = msg;
                }
            }
            WorkerEvent::UpdateProgress(progress) => {
                s.update_stage = UpdateStage::Downloading(progress);
            }
            WorkerEvent::UpdateVerifying => {
                s.update_stage = UpdateStage::Verifying;
            }
            WorkerEvent::UpdateReady(exe) => {
                s.update_stage = UpdateStage::ReadyToRestart(exe);
                s.update_status = "Update verified and ready. Restart to finish.".into();
            }
            WorkerEvent::UpdateFailed(err) => {
                s.update_stage = UpdateStage::Failed(err);
            }
            WorkerEvent::PasswordChanged(token, result) => {
                if s.session_token.as_ref() != Some(&token) {
                    continue;
                }
                s.user_pw_busy = false;
                match result {
                    Ok(()) => {
                        s.user_current_pw = TextEdit::new("").secure();
                        s.user_new_pw = TextEdit::new("").secure();
                        s.user_pw_error.clear();
                        s.user_pw_status = "Password updated. Other sessions were signed out.".into();
                    }
                    Err(e) => {
                        s.user_pw_status.clear();
                        s.user_pw_error = e;
                    }
                }
            }
            WorkerEvent::Error(msg) => {
                s.error = Some(msg);
            }
        }
    }
    // Periodic live sync every 30s when signed in to a real server.
    if s.tab != Tab::Admin && s.mode == Mode::Live && !s.busy && !s.workspace_pending && now - s.last_sync_at >= 30.0 {
        s.last_sync_at = now;
        s.refresh_workspace();
        changed = true;
    }
    changed
}

fn main() {
    rune::run(AppSpec::<State> {
        fonts: BUNDLED_FONTS,
        scenes: &[
            ("payday", |s| s.tab = Tab::Payday),
            ("payday-overage", |s| {
                s.tab = Tab::Payday;
                s.received_cents = 3_300_000;
            }),
            ("payday-sheet", |s| {
                s.tab = Tab::Payday;
                s.open_bill_sheet(6);
            }),
            ("payday-finish-confirm", |s| {
                s.tab = Tab::Payday;
                s.finish_open = true;
                s.finish_step = FinishStep::Confirm;
            }),
            ("payday-finish-resolve", |s| {
                s.tab = Tab::Payday;
                s.finish_open = true;
                s.finish_step = FinishStep::Resolve;
            }),
            ("payday-light", |s| {
                s.theme_pref = ThemePref::Light;
                s.dark = false;
                s.tab = Tab::Payday;
            }),
            ("spending", |s| s.tab = Tab::Spending),
            ("spending-recap", |s| {
                s.tab = Tab::Spending;
                s.toggle_recap();
            }),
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
            ("settings-account", |s| {
                s.tab = Tab::Settings;
                s.settings_tab = SettingsTab::Account;
            }),
            ("settings-live", |s| {
                s.mode = Mode::Live;
                s.profile_username = TextEdit::new("raquezha");
                s.profile_display_name = TextEdit::new("raquezha");
                s.tab = Tab::Settings;
                s.settings_tab = SettingsTab::Appearance;
            }),
            ("settings-light", |s| {
                s.theme_pref = ThemePref::Light;
                s.dark = false;
                s.palette_id = "espresso".into();
                s.tab = Tab::Settings;
                s.settings_tab = SettingsTab::Appearance;
            }),
            ("admin", |s| s.tab = Tab::Admin),
            ("admin-update", |s| {
                s.tab = Tab::Admin;
                s.update_available_tag = Some("desktop-v0.2.0".into());
            }),
            ("admin-settings-update", |s| {
                s.tab = Tab::Admin;
                s.admin_tab = AdminTab::Settings;
                s.update_available_tag = Some("desktop-v0.2.0".into());
            }),
            ("admin-user", |s| {
                s.tab = Tab::Admin;
                s.user_panel = UserPanel::Details(s.admin_users[0].id);
            }),
            ("admin-create", |s| { s.tab = Tab::Admin; s.user_panel = UserPanel::Create; }),
            ("admin-security", |s| { s.tab = Tab::Admin; s.admin_tab = AdminTab::Security; }),
            ("admin-server", |s| { s.tab = Tab::Admin; s.admin_tab = AdminTab::Server; }),
            ("admin-backups", |s| { s.tab = Tab::Admin; s.admin_tab = AdminTab::Backups; }),
            ("admin-settings", |s| { s.tab = Tab::Admin; s.admin_tab = AdminTab::Settings; }),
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
    fn appearance_prefs_round_trip_and_fallback_unknown_palette() {
        let s = State {
            theme_pref: ThemePref::Light,
            dark: false,
            palette_id: "mercury".into(),
            ..Default::default()
        };
        let encoded = s.encode_appearance_prefs();

        let mut restored = State::default();
        restored.apply_appearance_json(&encoded);
        assert_eq!(restored.theme_pref, ThemePref::Light);
        assert!(!restored.dark);
        assert_eq!(restored.palette_id, "mercury");

        restored.apply_appearance_json(r#"{"theme":"system","palette":"does-not-exist"}"#);
        assert_eq!(restored.theme_pref, ThemePref::System);
        assert_eq!(restored.palette_id, "dusk");
    }

    #[test]
    fn paying_a_reserved_bill_does_not_reduce_spending_budget() {
        let env = Env { system_dark: true, scale: 2.0 };
        let mut rt = Runtime::new(State::default(), view, (980.0, 680.0), env);
        rt.frame(0.0);
        let (dx, dy) = rt.find("demo-btn").unwrap();
        rt.pointer_down(dx, dy);
        rt.pointer_up(dx, dy);
        rt.frame(0.5);

        assert_eq!(rt.state.spending_left_cents(), 715_100);
        assert_eq!(rt.state.daily_allowance_cents(), 59_591);

        let (x, y) = rt.find("bill-4").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.5);

        assert!(rt.state.bills.iter().find(|b| b.id == 4).unwrap().paid);
        assert_eq!(rt.state.spending_left_cents(), 715_100);
    }

    #[test]
    fn adding_expense_reduces_spending_and_floors_daily_allowance() {
        let env = Env { system_dark: true, scale: 2.0 };
        let mut rt = Runtime::new(State::default(), view, (980.0, 680.0), env);
        rt.frame(0.0);
        let (dx, dy) = rt.find("demo-btn").unwrap();
        rt.pointer_down(dx, dy);
        rt.pointer_up(dx, dy);
        rt.frame(0.5);

        let (sx, sy) = rt.find("nav-Spending").unwrap();
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(0.5);

        rt.state.exp_name_input = TextEdit::new("Lunch");
        rt.state.exp_amount_input = TextEdit::new("180.00");
        let (ax, ay) = rt.find("add-expense-btn").unwrap();
        rt.pointer_down(ax, ay);
        rt.pointer_up(ax, ay);
        rt.frame(0.5);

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
        s.income_note_input = TextEdit::new("Bonus");
        s.add_income();
        assert_eq!(s.unallocated_cents(), before_free + 250_000);

        s.item_name_input = TextEdit::new("Water");
        s.item_amount_input = TextEdit::new("500.00");
        s.add_item();
        assert_eq!(s.unallocated_cents(), before_free + 200_000);
    }

    #[test]
    fn payday_overage_is_scoped_to_the_plan_not_checklist_progress() {
        let mut s = State::default();
        s.bills.clear();
        s.received_cents = 1_200_000;
        for (name, amount) in [("A", "2500.00"), ("B", "4000.00"), ("C", "6000.00")] {
            s.item_name_input = TextEdit::new(name);
            s.item_amount_input = TextEdit::new(amount);
            s.add_item();
        }
        assert_eq!(s.planned_cents(), 1_250_000);
        assert_eq!(s.unallocated_cents(), -50_000);
        let id = s.bills[0].id;
        s.open_bill_sheet(id);
        s.actual_bill_amount = TextEdit::new("2450.00");
        s.confirm_bill_payment(id);
        assert_eq!(s.routed_cents(), 250_000);
        assert_eq!(s.unpaid_cents(), 1_000_000);
        assert_eq!(s.unallocated_cents(), -50_000);
        let other_ids: Vec<_> = s.bills[1..].iter().map(|b| b.id).collect();
        for id in other_ids { s.set_bill_checked(id); }
        assert_eq!(s.unpaid_cents(), 0);
        assert_eq!(s.unallocated_cents(), -50_000);
        assert_eq!(s.bills.iter().filter(|b| b.paid && !b.skipped).count(), 3);
    }

    #[test]
    fn checklist_keeps_manual_order_and_searches_checked_items() {
        let mut s = State::default();
        // API manual priority is intentionally not ID order.
        s.bills.reverse();
        let order: Vec<_> = s.ordered_bills("").into_iter().map(|b| b.id).collect();
        assert_eq!(order, vec![6, 5, 4, 3, 2, 1]);
        let hits = s.ordered_bills("rent");
        assert_eq!(hits.len(), 1);
        assert!(hits[0].paid);
    }

    #[test]
    fn other_income_preserves_draft_when_note_missing() {
        let mut s = State::default();
        let original = s.received_cents;
        s.income_other = true;
        s.income_amount_input = TextEdit::new("100.00");
        s.add_income();
        assert_eq!(s.received_cents, original);
        assert_eq!(s.income_amount_input.text, "100.00");
        assert!(s.error.is_some());
        s.income_note_input = TextEdit::new("Gift");
        s.add_income();
        assert_eq!(s.received_cents, original + 10_000);
    }

    #[test]
    fn pending_legacy_rows_keep_effective_amount_and_blanks_stay_unknown() {
        let item: api::RouteItem = serde_json::from_value(serde_json::json!({
            "id": 1, "name": "Bill", "fullAmount": 250000, "chosenAmount": 0,
            "decision": "PENDING", "isDone": true
        })).unwrap();
        let row = State::bill_from_item(item);
        assert_eq!(row.amount_cents, 250_000);
        assert!(row.paid);
        assert!(!row.amount_unknown);
        let item: api::RouteItem = serde_json::from_value(serde_json::json!({
            "id": 2, "name": "Bill", "fullAmount": 0, "chosenAmount": 0,
            "decision": "PENDING", "isDone": false
        })).unwrap();
        assert!(State::bill_from_item(item).amount_unknown);
    }

    #[test]
    fn due_warnings_require_valid_date_and_today_or_earlier() {
        assert!(api::is_due_or_overdue("2026-12-29", "2026-12-29"));
        assert!(api::is_due_or_overdue("2026-12-28", "2026-12-29"));
        assert!(!api::is_due_or_overdue("2026-12-30", "2026-12-29"));
        assert!(!api::is_due_or_overdue("2026-02-30", "2026-12-29"));
        assert!(!api::is_due_or_overdue("not a date", "2026-12-29"));
    }

    #[test]
    fn linked_uncheck_keeps_an_already_open_item_panel() {
        let mut s = State::default();
        let id = s.bills.iter().find(|b| b.paid).unwrap().id;
        s.bills.iter_mut().find(|b| b.id == id).unwrap().linked_transaction_id = Some(123);
        s.open_bill_sheet(id);
        s.toggle_bill(id);
        assert_eq!(s.selected_bill_id, Some(id));
        assert_eq!(s.undo_linked_bill_id, Some(id));
        assert!(s.bills.iter().find(|b| b.id == id).unwrap().paid);
    }

    #[test]
    fn ordinary_live_check_is_one_tap_with_spending_enabled() {
        let mut s = State {
            mode: Mode::Live,
            spending_enabled: true,
            session_origin: Some("http://127.0.0.1:1".into()),
            session_token: Some("synthetic".into()),
            ..Default::default()
        };
        let id = s.bills.iter().find(|b| !b.paid && !b.skipped && b.amount_cents > 0).unwrap().id;
        s.toggle_bill(id);
        assert!(s.pending_bill_ids.contains(&id));
        assert!(s.selected_bill_id.is_none());
        assert!(s.undo_linked_bill_id.is_none());
    }

    #[test]
    fn stale_bill_sheet_cannot_confirm_with_a_newer_revision() {
        let mut s = State::default();
        s.open_bill_sheet(3);
        s.record_bill_tx = false;
        s.bills.iter_mut().find(|b| b.id == 3).unwrap().revision += 1;
        s.confirm_bill_payment(3);
        assert!(!s.bills.iter().find(|b| b.id == 3).unwrap().paid);
        assert!(s.error.is_some());
    }

    #[test]
    fn full_amount_edit_uses_full_even_for_minimum_or_skipped() {
        let mut s = State::default();
        let item: api::RouteItem = serde_json::from_value(serde_json::json!({
            "id": 20, "name": "Bill", "fullAmount": 250000, "chosenAmount": 100000,
            "decision": "MINIMUM", "isDone": false
        })).unwrap();
        s.bills = vec![State::bill_from_item(item)];
        s.open_bill_sheet(20);
        assert_eq!(s.edit_bill_amount.text, "2500.00");
        assert_eq!(s.actual_bill_amount.text, "1000.00");
        s.save_bill_amount(20);
        assert_eq!(s.planned_cents(), 100000);
        s.open_bill_sheet(20);
        s.edit_bill_amount = TextEdit::new("");
        s.save_bill_amount(20);
        assert!(s.bills[0].amount_unknown);
    }

    #[test]
    fn zero_is_known_and_blank_is_unknown() {
        let mut s = State::default();
        s.bills.clear();
        s.item_name_input = TextEdit::new("Free");
        s.item_amount_input = TextEdit::new("0.00");
        s.add_item();
        s.item_name_input = TextEdit::new("Unknown");
        s.add_item();
        assert!(!s.bills[0].amount_unknown);
        assert!(s.bills[1].amount_unknown);
        assert_eq!(s.planned_cents(), 0);
        assert_eq!(api::parse_plan_cents(""), Ok(None));
        assert_eq!(api::parse_plan_cents("0.00"), Ok(Some(0)));
        assert!(api::parse_plan_cents("-0.01").is_err());
    }

    #[test]
    fn ambiguous_create_only_matches_new_ids_on_the_correct_payday() {
        let detail: api::PaydayDetail = serde_json::from_value(serde_json::json!({
            "payday": {"id": 7, "title": "Payday", "payDate": "2026-12-30"},
            "items": [
                {"id": 11, "name": "Bill", "fullAmount": 10000, "chosenAmount": 0,
                 "decision": "PENDING", "isDone": false},
                {"id": 12, "name": "Bill", "fullAmount": 10000, "chosenAmount": 0,
                 "decision": "PENDING", "isDone": false}
            ],
            "incomes": [
                {"id": 31, "amount": 10000, "source": "OTHER", "note": "Gift"}
            ]
        })).unwrap();
        let mut attempt = CreateAttempt { payday_id: 7,
            kind: CreateKind::Item { name: "Bill".into(), prior_ids: vec![11] } };
        assert!(attempt.matching_new_record(&detail));
        attempt.payday_id = 8;
        assert!(!attempt.matching_new_record(&detail));
        attempt.payday_id = 7;
        attempt.kind = CreateKind::Item { name: "Bill".into(), prior_ids: vec![11,12] };
        assert!(!attempt.matching_new_record(&detail));
        attempt.kind = CreateKind::Income { amount: 10000, source: "OTHER".into(), note: Some("Gift".into()), prior_ids: vec![] };
        assert!(attempt.matching_new_record(&detail));
    }

    #[test]
    fn can_navigate_all_primary_tabs() {
        let env = Env { system_dark: true, scale: 2.0 };
        let mut rt = Runtime::new(State::default(), view, (980.0, 680.0), env);
        rt.frame(0.0);
        let (dx, dy) = rt.find("demo-btn").unwrap();
        rt.pointer_down(dx, dy);
        rt.pointer_up(dx, dy);
        rt.frame(1.0 / 60.0);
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
        assert_eq!(views::calendar::days_in_month(2024, 2), 29);
        assert_eq!(views::calendar::days_in_month(2026, 2), 28);
        assert_eq!(views::calendar::days_in_month(2000, 2), 29);
        assert_eq!(views::calendar::days_in_month(1900, 2), 28);
        assert_eq!(funding_label("BEFORE_DUE"), "Before due date");
        assert_eq!(funding_label("MID_MONTH"), "Mid month");
        assert_eq!(funding_label("MONTH_END"), "End of month");
        assert_eq!(funding_label("EVERY"), "Split monthly");
    }

    #[test]
    fn live_account_changes_wait_for_server_confirmation() {
        let mut s = State {
            mode: Mode::Live,
            ..Default::default()
        };
        let id = s.admin_users[0].id;
        let count = s.admin_users.len();
        // A disconnected client has no token and cannot commit the request.
        s.toggle_admin_user_enabled(id);
        s.delete_admin_user(id);
        s.rotate_admin_user_password(id);
        assert_eq!(s.admin_users.len(), count);
        assert!(s.admin_users[0].enabled);
        assert!(s.admin_rotated_pw.is_none());
    }

    #[test]
    fn destinations_and_logout_clear_sensitive_state() {
        let mut s = State {
            dest_name_input: TextEdit::new("BDO Savings"),
            dest_new_kind: "ACCOUNT",
            ..Default::default()
        };
        s.add_destination();
        let id = s.destinations.last().unwrap().id;
        assert_eq!(s.destinations.last().unwrap().name, "BDO Savings");
        s.delete_destination(id);
        assert!(!s.destinations.iter().any(|d| d.id == id));

        s.session_origin = Some("https://kinsena.example.com".into());
        s.session_token = Some("secret-token".into());
        s.admin_rotated_pw = Some(("sample".into(), "private".into()));
        s.admin_new_user_pw = TextEdit::new("unsaved").secure();
        s.pass_input = TextEdit::new("secret-pass");
        s.mode = Mode::Live;
        s.logout();
        assert!(s.session_origin.is_none());
        assert!(s.session_token.is_none());
        assert!(s.admin_rotated_pw.is_none());
        assert!(s.admin_new_user_pw.text.is_empty());
        assert!(s.admin_users.is_empty());
        assert!(s.pass_input.text.is_empty());
        assert!(s.mode == Mode::Demo);
        assert!(s.tab == Tab::Login);
    }

    #[test]
    fn demo_resets_completely_on_relaunch_and_starts_on_login() {
        let env = Env { system_dark: true, scale: 2.0 };
        let mut rt = Runtime::new(State::default(), view, (980.0, 680.0), env);
        assert!(rt.state.tab == Tab::Login);
        assert!(rt.state.mode == Mode::Demo);
        let original_received = rt.state.received_cents;
        let original_bill_count = rt.state.bills.len();
        let original_spent = rt.state.spent_cents();

        rt.frame(0.0);
        let (dx, dy) = rt.find("demo-btn").unwrap();
        rt.pointer_down(dx, dy);
        rt.pointer_up(dx, dy);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.tab == Tab::Payday);

        // Mutate demo data across income, items, and expenses.
        rt.state.income_amount_input = TextEdit::new("9999.00");
        rt.state.income_note_input = TextEdit::new("Bonus");
        rt.state.add_income();
        rt.state.item_name_input = TextEdit::new("Temp bill");
        rt.state.item_amount_input = TextEdit::new("500.00");
        rt.state.add_item();
        rt.state.exp_name_input = TextEdit::new("Temp coffee");
        rt.state.exp_amount_input = TextEdit::new("250.00");
        rt.state.add_expense();
        assert_ne!(rt.state.received_cents, original_received);
        assert_eq!(rt.state.bills.len(), original_bill_count + 1);
        assert_ne!(rt.state.spent_cents(), original_spent);

        // Closing and relaunching creates a fresh State::default().
        let relaunched = State::default();
        assert!(relaunched.tab == Tab::Login);
        assert_eq!(relaunched.received_cents, original_received);
        assert_eq!(relaunched.bills.len(), original_bill_count);
        assert_eq!(relaunched.spent_cents(), original_spent);
    }

    #[test]
    fn rapid_bill_toggles_allow_distinct_items_only() {
        let mut s = State {
            workspace_pending: true,
            ..Default::default()
        };
        s.pending_bill_ids.insert(1);
        assert!(!s.payday_can_toggle_bill(1));
        assert!(s.payday_can_toggle_bill(2));

        // A non-toggle payday write still blocks toggles.
        s.pending_bill_ids.clear();
        assert!(!s.payday_can_toggle_bill(2));
    }

    #[test]
    fn start_edit_expense_loads_review_entry_not_in_active_budget_and_preserves_meta() {
        let mut s = State {
            budget_id: Some(99),
            ..Default::default()
        };
        s.expenses.clear();
        s.spending_review = Some(serde_json::from_value(serde_json::json!({
            "currency": "PHP",
            "availableCurrencies": ["PHP"],
            "hasMixedCurrencies": false,
            "selectedCategory": "Electricity",
            "availableCategories": ["Electricity"],
            "totalExpenses": 245000,
            "totalRefunds": 0,
            "netRecorded": 245000,
            "budgetIncludedNet": 245000,
            "excludedNet": 0,
            "recordCount": 1,
            "measuredCount": 1,
            "costOnlyCount": 0,
            "multiMonthExcludedCount": 0,
            "unitTotals": [],
            "categories": [],
            "entries": [{
                "id": 777,
                "type": "EXPENSE",
                "amount": 245000,
                "currency": "PHP",
                "category": "Electricity",
                "merchant": "Old Utility",
                "note": "Prior budget",
                "paymentMethod": "GCash",
                "quantity": "185.5",
                "unit": "kWh",
                "billingPeriodStart": "2026-09-01",
                "billingPeriodEnd": "2026-09-30",
                "budgetId": 12,
                "routeItemId": 42,
                "occurredOn": "2026-09-15",
                "revision": 3
            }],
            "monthlySeries": [],
            "trendEligible": false,
            "trendUnit": null,
            "seriesTruncated": false,
            "measurementKind": "USAGE"
        })).unwrap());

        s.start_edit_expense(777);
        assert_eq!(s.editing_expense_id, Some(777));
        assert_eq!(s.exp_name_input.text, "Old Utility");
        assert_eq!(s.exp_amount_input.text, "2450.00");
        assert_eq!(s.exp_payment_method.text, "GCash");
        assert_eq!(s.exp_quantity.text, "185.5");
        assert_eq!(s.exp_period_start.text, "2026-09-01");
        assert_eq!(s.exp_period_end.text, "2026-09-30");
        assert!(s.exp_show_details);
        assert_eq!(s.exp_budget_mode, 2);
        let meta = s.editing_expense_meta.as_ref().expect("meta preserved");
        assert_eq!(meta.original_budget_id, Some(12));
        assert_eq!(meta.route_item_id, Some(42));
        assert_eq!(meta.occurred_on, "2026-09-15");
        assert_eq!(meta.revision, 3);
    }

    #[test]
    fn logout_and_reset_clear_spending_review_and_invalidate_inflight_requests() {
        let mut s = State {
            session_token: Some("user-a-token".into()),
            spending_mode: 2,
            review_category: "Electricity".into(),
            review_start: TextEdit::new("2026-10-01"),
            review_end: TextEdit::new("2026-12-31"),
            review_currency: "USD".into(),
            review_error: Some("Timeout".into()),
            review_loading: true,
            review_req_id: 7,
            spending_review: Some(serde_json::from_value(serde_json::json!({
            "currency": "USD",
            "availableCurrencies": ["PHP", "USD"],
            "hasMixedCurrencies": true,
            "selectedCategory": "Electricity",
            "availableCategories": ["Electricity"],
            "totalExpenses": 245000,
            "totalRefunds": 0,
            "netRecorded": 245000,
            "budgetIncludedNet": 0,
            "excludedNet": 245000,
            "recordCount": 1,
            "measuredCount": 1,
            "costOnlyCount": 0,
            "multiMonthExcludedCount": 0,
            "unitTotals": [],
            "categories": [],
            "entries": [],
            "monthlySeries": [],
            "trendEligible": false,
            "trendUnit": null,
            "seriesTruncated": false,
            "measurementKind": "USAGE"
        })).unwrap()),
            ..Default::default()
        };

        s.logout();

        assert_eq!(s.spending_mode, 0);
        assert!(s.spending_review.is_none());
        assert!(s.review_category.is_empty());
        assert!(s.review_start.text.is_empty());
        assert!(s.review_end.text.is_empty());
        assert!(s.review_currency.is_empty());
        assert!(s.review_error.is_none());
        assert!(!s.review_loading);
        assert!(s.review_req_id > 7);
    }

    #[test]
    fn history_year_req_id_ignores_stale_overlapping_responses() {
        let mut s = State {
            mode: Mode::Live,
            ..Default::default()
        };
        s.session_token = Some("tok-1".into());
        s.history_year = Some(2025);
        s.history_loading_year = Some(2025);
        s.history_year_req_id = 2;

        let make_summary = |year: i32, received: i64| api::HistorySummary {
            selected_year: Some(year),
            available_years: vec![2026, 2025],
            received_total: received,
            checked_allocation_total: 0,
            actual_paid_total: 0,
            average_received: Some(received),
            free_total: Some(received),
            average_free: Some(received),
            is_over_allocated: Some(false),
            free_rate_pct: None,
            finished_count: 1,
            open_with_activity_count: 0,
            monthly_totals: vec![],
            destination_ranking: vec![],
            cutoff_comparison: vec![],
            paydays: vec![],
        };

        // Stale response (req_id = 1 for 2026) MUST be ignored and must not clear 2025 loading state.
        s.apply_history_year_loaded("tok-1", 2026, 1, Ok(make_summary(2026, 9_900_000)));
        assert!(!s.history_summary_by_year.contains_key(&2026));
        assert_eq!(s.history_loading_year, Some(2025));

        // Stale error (req_id = 1) MUST NOT show an error for the newer 2025 selection.
        s.apply_history_year_loaded("tok-1", 2025, 1, Err("timeout".into()));
        assert_eq!(s.history_error, None);
        assert_eq!(s.history_loading_year, Some(2025));

        // Current response (req_id = 2 for 2025) MUST be applied and clear loading state.
        s.apply_history_year_loaded("tok-1", 2025, 2, Ok(make_summary(2025, 1_500_000)));
        assert_eq!(s.history_summary_by_year[&2025].received_total, 1_500_000);
        assert_eq!(s.history_loading_year, None);
        assert_eq!(s.history_error, None);
    }

    #[test]
    fn money_formatting_handles_zero_and_negatives() {
        assert_eq!(format_money(0, "PHP"), "₱0.00");
        assert_eq!(format_money(-5_025, "PHP"), "-₱50.25");
        assert_eq!(format_short_money(1_500_000, "PHP"), "₱15k");
        assert_eq!(format_short_money(-250_000, "USD"), "-$2.5k");
    }

    #[test]
    fn editing_legacy_custom_category_preserves_category_and_measurement() {
        let mut s = State::default();
        s.expenses.push(ExpenseRow {
            id: 99,
            revision: 1,
            name: "Solar credit".into(),
            category: "Custom Legacy Cat".into(),
            meta: "Custom Legacy Cat · Jul 19 · 0 kWh".into(),
            amount_cents: 120_000,
            currency: "PHP".into(),
            kind: "EXPENSE".into(),
            occurred_on: "2026-07-19".into(),
            payment_method: "GCash".into(),
            note: String::new(),
            destination_id: None,
            to_destination_id: None,
            quantity: Some("0".into()),
            unit: Some("kWh".into()),
            billing_period_start: Some("2026-07-01".into()),
            billing_period_end: Some("2026-07-31".into()),
            budget_id: None,
            route_item_id: None,
            detached_from_route_item_id: None,
            in_budget: false,
        });
        s.start_edit_expense(99);
        assert_eq!(s.exp_custom_category.as_deref(), Some("Custom Legacy Cat"));
        assert_eq!(s.exp_quantity.text, "0");
        assert_eq!(s.exp_unit_idx, 1); // kWh
        assert!(s.exp_show_details);
        s.add_expense();
        let edited = s.expenses.iter().find(|e| e.id == 99).unwrap();
        assert_eq!(edited.category, "Custom Legacy Cat");
        assert_eq!(edited.quantity.as_deref(), Some("0"));
        assert_eq!(edited.unit.as_deref(), Some("kWh"));
    }

    #[test]
    fn editing_review_expense_saves_untouched_note_destination_and_meta() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            let mut captured_put = None;
            // Expect PUT /api/v1/transactions/777 then GET /api/v1/sync
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut raw = Vec::new();
                let mut chunk = [0u8; 4096];
                let header_end = loop {
                    let n = stream.read(&mut chunk).unwrap();
                    assert!(n > 0, "unexpected EOF before headers");
                    raw.extend_from_slice(&chunk[..n]);
                    if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        break pos + 4;
                    }
                };
                let headers = String::from_utf8_lossy(&raw[..header_end]).into_owned();
                let content_len = headers
                    .lines()
                    .find_map(|line| {
                        let (k, v) = line.split_once(':')?;
                        k.eq_ignore_ascii_case("content-length")
                            .then(|| v.trim().parse::<usize>().ok())
                            .flatten()
                    })
                    .unwrap_or(0);
                while raw.len() < header_end + content_len {
                    let n = stream.read(&mut chunk).unwrap();
                    assert!(n > 0, "unexpected EOF before body");
                    raw.extend_from_slice(&chunk[..n]);
                }
                if headers.starts_with("PUT /api/v1/transactions/777 ") {
                    let body = &raw[header_end..header_end + content_len];
                    captured_put = Some(serde_json::from_slice::<serde_json::Value>(body).unwrap());
                    let resp = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}";
                    stream.write_all(resp.as_bytes()).unwrap();
                } else {
                    let resp = "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\n\r\n";
                    stream.write_all(resp.as_bytes()).unwrap();
                }
            }
            captured_put.expect("PUT request captured")
        });

        let mut s = State {
            mode: Mode::Live,
            ..Default::default()
        };
        s.session_origin = Some(format!("http://127.0.0.1:{port}"));
        s.session_token = Some("tok-review-edit".into());
        s.budget_id = Some(99);
        s.expenses.clear();
        s.spending_review = Some(serde_json::from_value(serde_json::json!({
            "currency": "USD",
            "availableCurrencies": ["USD"],
            "hasMixedCurrencies": false,
            "selectedCategory": "Electricity",
            "availableCategories": ["Electricity"],
            "totalExpenses": 245000,
            "totalRefunds": 0,
            "netRecorded": 245000,
            "budgetIncludedNet": 245000,
            "excludedNet": 0,
            "recordCount": 1,
            "measuredCount": 1,
            "costOnlyCount": 0,
            "multiMonthExcludedCount": 0,
            "unitTotals": [],
            "categories": [],
            "entries": [{
                "id": 777,
                "type": "EXPENSE",
                "amount": 245000,
                "currency": "USD",
                "category": "Electricity",
                "merchant": "Old Utility",
                "note": "Keep untouched memo",
                "destinationId": 7,
                "toDestinationId": 9,
                "paymentMethod": "GCash",
                "quantity": "185.5",
                "unit": "kWh",
                "billingPeriodStart": "2026-09-01",
                "billingPeriodEnd": "2026-09-30",
                "budgetId": 12,
                "routeItemId": 42,
                "occurredOn": "2026-09-15",
                "revision": 3
            }],
            "monthlySeries": [],
            "trendEligible": false,
            "trendUnit": null,
            "seriesTruncated": false,
            "measurementKind": "USAGE"
        })).unwrap());

        s.start_edit_expense(777);
        s.exp_amount_input = TextEdit::new("2500.00");
        s.add_expense();

        let put_body = handle.join().unwrap();
        assert_eq!(put_body["amount"], 250000);
        assert_eq!(put_body["note"], "Keep untouched memo");
        assert_eq!(put_body["destinationId"], 7);
        assert_eq!(put_body["toDestinationId"], 9);
        assert_eq!(put_body["budgetId"], 12);
        assert_eq!(put_body["routeItemId"], 42);
        assert_eq!(put_body["occurredOn"], "2026-09-15");
        assert_eq!(put_body["expectedRevision"], 3);
        assert_eq!(put_body["quantity"], "185.5");
        assert_eq!(put_body["unit"], "kWh");
        assert_eq!(put_body["billingPeriodStart"], "2026-09-01");
        assert_eq!(put_body["billingPeriodEnd"], "2026-09-30");
    }
}
