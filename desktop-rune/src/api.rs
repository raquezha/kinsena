use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Only allow HTTPS origins, or plain HTTP for loopback development.
pub fn validate_origin(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("Enter your Kinsena server URL.".into());
    }
    let (scheme, rest) = trimmed
        .split_once("://")
        .ok_or_else(|| "Include https:// (or http://localhost for local dev).".to_string())?;
    if rest.contains('/') || rest.contains('?') || rest.contains('#') || rest.contains('@') {
        return Err("Enter only the server origin (no path, query, or credentials).".into());
    }
    let host = if let Some(after) = rest.strip_prefix('[') {
        after
            .split_once(']')
            .map(|(h, _)| h)
            .ok_or_else(|| "Invalid IPv6 host.".to_string())?
    } else {
        rest.split(':').next().unwrap_or("")
    };
    if host.is_empty() {
        return Err("Server hostname is missing.".into());
    }
    let is_local = matches!(host, "localhost" | "127.0.0.1" | "::1");
    match scheme {
        "https" => Ok(format!("https://{rest}")),
        "http" if is_local => Ok(format!("http://{rest}")),
        _ => Err("Server URL must use HTTPS (HTTP is allowed only on localhost).".into()),
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginResponse {
    pub token: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PayRule {
    #[serde(default)]
    pub days_of_month: Vec<u8>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub currency: String,
    #[serde(default = "default_true")]
    pub spending_enabled: bool,
    #[serde(default)]
    pub pay_rule: Option<PayRule>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
#[serde(rename_all = "camelCase")]
pub struct PaydaySummary {
    #[serde(default)]
    pub money_in: i64,
    #[serde(default)]
    pub routed: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
#[serde(rename_all = "camelCase")]
pub struct Payday {
    pub id: i64,
    pub title: String,
    pub pay_date: String,
    #[serde(default)]
    pub scheduled_date: String,
    #[serde(default)]
    pub expected_amount: Option<i64>,
    #[serde(default)]
    pub received_amount: Option<i64>,
    #[serde(default)]
    pub is_closed: bool,
    #[serde(default)]
    pub currency: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaydayIncome {
    pub id: i64,
    #[serde(default)]
    pub note: Option<String>,
    pub amount: i64,
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct RouteItem {
    pub id: i64,
    #[serde(default)]
    pub destination_id: Option<i64>,
    pub name: String,
    pub full_amount: i64,
    pub chosen_amount: i64,
    #[serde(default)]
    pub full_amount_expr: Option<String>,
    #[serde(default)]
    pub due_date: Option<String>,
    pub decision: String,
    pub is_done: bool,
    #[serde(default)]
    pub revision: i64,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub linked_transaction_id: Option<i64>,
    #[serde(default)]
    pub actual_paid_amount: Option<i64>,
    #[serde(default)]
    pub paid_on: Option<String>,
    #[serde(default)]
    pub payment_method: Option<String>,
    #[serde(default)]
    pub has_kept_expense: bool,
    #[serde(default)]
    pub kept_expense_amount: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct HistoryMonthlyTotal {
    pub key: String,
    pub label: String,
    pub year: i32,
    pub received: i64,
    pub checked_allocations: i64,
    pub actual_paid: i64,
    pub free: Option<i64>,
    pub is_over_allocated: Option<bool>,
    pub payday_count: usize,
    pub routed_count: usize,
    pub income_only_count: usize,
    #[serde(default)]
    pub missing_routing_count: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct HistoryDestinationRank {
    pub key: String,
    pub destination_id: Option<i64>,
    pub name: String,
    pub amount: i64,
    pub item_count: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct HistoryCutoffBucket {
    pub cadence: String,
    pub label: String,
    pub payday_count: usize,
    pub received_total: i64,
    pub checked_total: i64,
    pub average_received: i64,
    pub average_checked: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct HistoryPaydayRow {
    pub id: i64,
    pub title: String,
    pub cadence: String,
    #[serde(default)]
    pub scheduled_date: String,
    pub pay_date: String,
    #[serde(default)]
    pub expected_amount: Option<i64>,
    pub year: i32,
    pub is_closed: bool,
    pub received: i64,
    pub checked_allocations: i64,
    pub actual_paid: i64,
    pub free: Option<i64>,
    pub is_over_allocated: Option<bool>,
    pub has_routing: bool,
    pub has_missing_details: bool,
    #[serde(default)]
    pub routing_status: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryCurrencyTotal {
    pub currency: String,
    pub received_total: i64,
    pub payday_count: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct HistorySummary {
    pub selected_year: Option<i32>,
    #[serde(default)]
    pub available_years: Vec<i32>,
    #[serde(default)]
    pub available_currencies: Vec<String>,
    #[serde(default)]
    pub has_mixed_currencies: bool,
    #[serde(default)]
    pub unknown_currency_count: usize,
    #[serde(default)]
    pub currency_totals: Vec<HistoryCurrencyTotal>,
    pub received_total: Option<i64>,
    pub checked_allocation_total: Option<i64>,
    pub actual_paid_total: Option<i64>,
    #[serde(default)]
    pub average_received: Option<i64>,
    pub free_total: Option<i64>,
    #[serde(default)]
    pub average_free: Option<i64>,
    pub is_over_allocated: Option<bool>,
    pub free_rate_pct: Option<f64>,
    pub finished_count: usize,
    pub open_with_activity_count: usize,
    #[serde(default)]
    pub monthly_totals: Vec<HistoryMonthlyTotal>,
    #[serde(default)]
    pub destination_ranking: Vec<HistoryDestinationRank>,
    #[serde(default)]
    pub cutoff_comparison: Vec<HistoryCutoffBucket>,
    #[serde(default)]
    pub paydays: Vec<HistoryPaydayRow>,
}

impl HistorySummary {
    pub fn latest_closed_id(&self) -> Option<i64> {
        self.paydays
            .iter()
            .filter(|payday| payday.is_closed)
            .max_by_key(|payday| (&payday.pay_date, payday.id))
            .map(|payday| payday.id)
    }
}

impl RouteItem {
    pub fn effective_amount(&self) -> i64 {
        match self.decision.as_str() {
            "SKIPPED" => 0,
            "PENDING" => self.full_amount,
            _ => self.chosen_amount,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaydayDetail {
    pub payday: Payday,
    #[serde(default)]
    pub incomes: Vec<PaydayIncome>,
    #[serde(default)]
    pub items: Vec<RouteItem>,
    #[serde(default)]
    #[allow(dead_code)]
    pub summary: Option<PaydaySummary>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DestinationCurrencyBalance {
    pub currency: String,
    pub balance: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Destination {
    pub id: i64,
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub opening_balance: i64,
    #[serde(default)]
    pub current_balance: Option<i64>,
    #[serde(default)]
    pub current_balance_currency: Option<String>,
    #[serde(default)]
    pub balances_by_currency: Vec<DestinationCurrencyBalance>,
}

fn null_as_zero<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<i64>::deserialize(deserializer)?.unwrap_or(0))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateItem {
    pub id: i64,
    pub name: String,
    #[serde(default, deserialize_with = "null_as_zero")]
    pub default_amount: i64,
    #[serde(default)]
    pub due_day: Option<i64>,
    pub fund_from: String,
    #[serde(default)]
    pub destination_id: Option<i64>,
    #[serde(default)]
    pub installment_count: Option<i64>,
    #[serde(default, deserialize_with = "null_as_zero")]
    pub installments_completed: i64,
    #[serde(default)]
    pub balance_snapshot: Option<i64>,
    #[serde(default = "default_true")]
    pub is_active: bool,
    #[serde(default)]
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
#[serde(rename_all = "camelCase")]
pub struct CurrencyTotal {
    pub currency: String,
    #[serde(default)]
    pub total_expenses: i64,
    #[serde(default)]
    pub total_refunds: i64,
    pub net_spent: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
#[serde(rename_all = "camelCase")]
pub struct Budget {
    pub id: i64,
    pub name: String,
    pub amount: i64,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default)]
    pub currency_status: String,
    pub start_date: String,
    pub end_date: String,
    pub net_spent: Option<i64>,
    #[serde(default)]
    pub remaining: Option<i64>,
    #[serde(default)]
    pub mismatched_currency_count: usize,
    #[serde(default)]
    pub recorded_by_currency: Vec<CurrencyTotal>,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
#[serde(rename_all = "camelCase")]
pub struct SpendingEntry {
    pub route_item_id: Option<i64>,
    #[serde(default)]
    pub detached_from_route_item_id: Option<i64>,
    pub budget_id: Option<i64>,
    pub id: i64,
    #[serde(default)]
    pub revision: i64,
    #[serde(rename = "type", alias = "kind")]
    pub kind: String,
    pub amount: i64,
    #[serde(default)]
    pub currency: String,
    pub category: String,
    pub merchant: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub destination_id: Option<i64>,
    #[serde(default)]
    pub to_destination_id: Option<i64>,
    #[serde(default)]
    pub payment_method: Option<String>,
    #[serde(default)]
    pub quantity: Option<String>,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub billing_period_start: Option<String>,
    #[serde(default)]
    pub billing_period_end: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    pub occurred_on: String,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
#[serde(rename_all = "camelCase")]
pub struct Holiday {
    pub id: i64,
    pub date: String,
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone)]
pub struct WorkspaceSnapshot {
    pub currency: String,
    pub spending_enabled: bool,
    pub pay_days: (u8, u8),
    pub payday_detail: Option<PaydayDetail>,
    pub open_paydays: Vec<Payday>,
    pub history: Vec<PaydayDetail>,
    pub history_summary: Option<HistorySummary>,
    pub history_summary_by_year: std::collections::HashMap<u16, HistorySummary>,
    pub defaults: Vec<TemplateItem>,
    pub destinations: Vec<Destination>,
    pub holidays: Vec<Holiday>,
    pub budgets: Vec<Budget>,
    pub entries: Vec<SpendingEntry>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LoginBody<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    username: Option<&'a str>,
    passphrase: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SetDoneBody {
    is_done: bool,
    expected_revision: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DecideBody<'a> {
    decision: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateItemAmountBody {
    full_amount: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RenameDestinationBody<'a> {
    name: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PayRuleBody {
    days_of_month: [u8; 2],
    short_month_policy: &'static str,
    shift_on_non_working: bool,
    shift: &'static str,
    weekend_days: Vec<u8>,
    include_national_holidays: bool,
    include_local_holidays: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdatePayRuleSettingsBody {
    pay_rule: PayRuleBody,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AddIncomeBody<'a> {
    amount: String,
    source: &'a str,
    note: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AddItemBody<'a> {
    name: &'a str,
    full_amount: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CreateDefaultBody<'a> {
    name: &'a str,
    default_amount: String,
    fund_from: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CreateDestinationBody<'a> {
    name: &'a str,
    kind: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PatchSettingsBody<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    spending_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    currency: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BudgetBody<'a> {
    name: &'a str,
    amount: i64,
    start_date: &'a str,
    end_date: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CreateEntryBody<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    amount: i64,
    category: &'a str,
    merchant: &'a str,
    note: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    payment_method: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    quantity: Option<Option<&'a str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unit: Option<Option<&'a str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    billing_period_start: Option<Option<&'a str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    billing_period_end: Option<Option<&'a str>>,
    /// Tri-state: None = omitted (auto-match EXPENSE), Some(None) = explicit null (excluded),
    /// Some(Some(id)) = explicit budget.
    #[serde(skip_serializing_if = "Option::is_none")]
    budget_id: Option<Option<i64>>,
    occurred_on: &'a str,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_resolve(Some(Duration::from_secs(5)))
        .timeout_connect(Some(Duration::from_secs(5)))
        .timeout_global(Some(Duration::from_secs(12)))
        .build()
        .into()
}

pub fn format_cents_plain(cents: i64) -> String {
    let abs = cents.unsigned_abs();
    format!("{}.{:02}", abs / 100, abs % 100)
}

pub fn login(origin: &str, username: &str, passphrase: &str) -> Result<String, String> {
    let trimmed_user = username.trim();
    let body = LoginBody {
        username: if trimmed_user.is_empty() {
            None
        } else {
            Some(trimmed_user)
        },
        passphrase,
    };
    let mut res = agent()
        .post(&format!("{origin}/api/v1/auth/login"))
        .send_json(&body)
        .map_err(|e| match e {
            ureq::Error::HostNotFound | ureq::Error::Timeout(_) | ureq::Error::ConnectionFailed => {
                "Could not reach server. Check the server address and try again.".to_string()
            }
            other => format!("Sign in failed: {other}"),
        })?;
    let parsed: LoginResponse = res
        .body_mut()
        .read_json()
        .map_err(|e| format!("Invalid login response: {e}"))?;
    Ok(parsed.token)
}

pub fn logout(origin: &str, token: &str) {
    let _ = agent()
        .post(&format!("{origin}/api/v1/auth/logout"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_empty();
}

pub fn fetch_workspace(origin: &str, token: &str) -> Result<WorkspaceSnapshot, String> {
    fetch_workspace_for(origin, token, None)
}

pub fn fetch_workspace_for(origin: &str, token: &str, selected_id: Option<i64>) -> Result<WorkspaceSnapshot, String> {
    let auth = format!("Bearer {token}");
    let client = agent();

    let settings: Settings = client
        .get(&format!("{origin}/api/v1/settings"))
        .header("Authorization", &auth)
        .call()
        .map_err(|e| format!("Could not load settings: {e}"))?
        .body_mut()
        .read_json()
        .map_err(|e| format!("Invalid settings JSON: {e}"))?;

    let pay_days = settings
        .pay_rule
        .as_ref()
        .and_then(|r| {
            if r.days_of_month.len() >= 2 {
                Some((r.days_of_month[0], r.days_of_month[1]))
            } else {
                None
            }
        })
        .unwrap_or((15, 30));

    // Match web's lifecycle: create the next scheduled paydays if needed.
    client.post(&format!("{origin}/api/v1/paydays/ensure-upcoming"))
        .header("Authorization", &auth)
        .send_empty()
        .map_err(|e| format!("Could not prepare upcoming paydays: {e}"))?;
    let paydays: Vec<Payday> = client
        .get(&format!("{origin}/api/v1/paydays"))
        .header("Authorization", &auth)
        .call()
        .map_err(|e| format!("Could not load paydays: {e}"))?
        .body_mut()
        .read_json()
        .map_err(|e| format!("Invalid paydays JSON: {e}"))?;

    let mut open_paydays: Vec<_> = paydays.iter().filter(|p| !p.is_closed).cloned().collect();
    open_paydays.sort_by(|a, b| a.pay_date.cmp(&b.pay_date).then(a.id.cmp(&b.id)));
    let open = open_paydays.iter().find(|p| Some(p.id) == selected_id).or_else(|| open_paydays.first());
    let payday_detail: Option<PaydayDetail> = match open {
        Some(p) => Some(
            client
                .get(&format!("{origin}/api/v1/paydays/{}", p.id))
                .header("Authorization", &auth)
                .call()
                .map_err(|e| format!("Could not load payday {}: {e}", p.id))?
                .body_mut()
                .read_json()
                .map_err(|e| format!("Invalid payday detail JSON: {e}"))?,
        ),
        None => None,
    };

    if let Some(detail) = &payday_detail
        && (open.is_none_or(|p| p.id != detail.payday.id) || detail.payday.is_closed)
    {
        return Err("Selected payday changed. Refresh again.".into());
    }
    // Single authoritative History summary request on workspace init.
    // Do NOT bulk-fetch 120 payday details or every year's summary eagerly.
    let history_summary: Option<HistorySummary> = client
        .get(&format!("{origin}/api/v1/history/summary"))
        .header("Authorization", &auth)
        .call()
        .ok()
        .and_then(|mut r| r.body_mut().read_json().ok());

    let history_summary_by_year = std::collections::HashMap::new();
    let history = Vec::new();

    let defaults: Vec<TemplateItem> = client
        .get(&format!("{origin}/api/v1/defaults"))
        .header("Authorization", &auth)
        .call()
        .map_err(|e| format!("Could not load defaults: {e}"))?
        .body_mut()
        .read_json()
        .map_err(|e| format!("Invalid defaults JSON: {e}"))?;

    let destinations: Vec<Destination> = client
        .get(&format!("{origin}/api/v1/destinations"))
        .header("Authorization", &auth)
        .call()
        .map_err(|e| format!("Could not load destinations: {e}"))?
        .body_mut()
        .read_json()
        .map_err(|e| format!("Invalid destinations JSON: {e}"))?;

    let (budgets, entries) = if settings.spending_enabled {
        let budgets: Vec<Budget> = client
            .get(&format!("{origin}/api/v1/spending/budgets"))
            .header("Authorization", &auth)
            .call()
            .map_err(|e| format!("Could not load budgets: {e}"))?
            .body_mut()
            .read_json()
            .map_err(|e| format!("Invalid budgets JSON: {e}"))?;
        let entries: Vec<SpendingEntry> = client
            .get(&format!("{origin}/api/v1/transactions"))
            .header("Authorization", &auth)
            .call()
            .map_err(|e| format!("Could not load entries: {e}"))?
            .body_mut()
            .read_json()
            .map_err(|e| format!("Invalid entries JSON: {e}"))?;
        (budgets, entries)
    } else {
        (Vec::new(), Vec::new())
    };

    let year = today_iso().get(0..4).and_then(|s| s.parse::<i32>().ok()).unwrap_or(2026);
    let holidays: Vec<Holiday> = client
        .get(&format!("{origin}/api/v1/holidays?year={year}"))
        .header("Authorization", &auth)
        .call()
        .ok()
        .and_then(|mut r| r.body_mut().read_json().ok())
        .unwrap_or_default();

    Ok(WorkspaceSnapshot {
        currency: settings.currency,
        spending_enabled: settings.spending_enabled,
        pay_days,
        payday_detail,
        open_paydays,
        history,
        history_summary,
        history_summary_by_year,
        defaults,
        destinations,
        holidays,
        budgets,
        entries,
    })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewUnitTotal {
    pub unit: String,
    #[allow(dead_code)]
    pub expense_quantity: String,
    #[allow(dead_code)]
    pub return_quantity: String,
    pub net_quantity: String,
    #[allow(dead_code)]
    pub measured_count: usize,
    #[allow(dead_code)]
    pub return_count: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewCategorySummary {
    pub category: String,
    #[allow(dead_code)]
    pub total_expenses: i64,
    #[allow(dead_code)]
    pub total_refunds: i64,
    pub net_recorded: i64,
    #[allow(dead_code)]
    pub budget_included_net: i64,
    #[allow(dead_code)]
    pub excluded_net: i64,
    pub record_count: usize,
    #[allow(dead_code)]
    pub expense_count: usize,
    #[allow(dead_code)]
    pub refund_count: usize,
    pub measured_count: usize,
    #[allow(dead_code)]
    pub cost_only_count: usize,
    #[serde(default)]
    pub unit_totals: Vec<ReviewUnitTotal>,
    #[serde(default)]
    #[allow(dead_code)]
    pub measurement_kind: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewEntry {
    pub id: i64,
    #[serde(rename = "type")]
    pub tx_type: String,
    pub amount: i64,
    pub currency: String,
    pub category: String,
    pub merchant: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub destination_id: Option<i64>,
    #[serde(default)]
    pub to_destination_id: Option<i64>,
    pub payment_method: Option<String>,
    pub quantity: Option<String>,
    pub unit: Option<String>,
    pub billing_period_start: Option<String>,
    pub billing_period_end: Option<String>,
    pub budget_id: Option<i64>,
    #[allow(dead_code)]
    pub route_item_id: Option<i64>,
    pub occurred_on: String,
    #[serde(default)]
    pub revision: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewMonthlyBucket {
    #[allow(dead_code)]
    pub key: String,
    pub label: String,
    #[allow(dead_code)]
    pub is_gap: bool,
    #[serde(default)]
    pub record_count: usize,
    #[serde(default)]
    pub measured_count: usize,
    #[serde(default)]
    pub cost_only_count: usize,
    pub net_quantity: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpendingReview {
    pub currency: String,
    #[serde(default)]
    pub available_currencies: Vec<String>,
    pub has_mixed_currencies: bool,
    #[allow(dead_code)]
    pub selected_category: Option<String>,
    #[serde(default)]
    pub available_categories: Vec<String>,
    #[serde(default)]
    pub available_payment_methods: Vec<String>,
    #[allow(dead_code)]
    pub total_expenses: i64,
    pub total_refunds: i64,
    pub net_recorded: i64,
    #[allow(dead_code)]
    pub budget_included_net: i64,
    #[allow(dead_code)]
    pub excluded_net: i64,
    pub record_count: usize,
    pub measured_count: usize,
    pub cost_only_count: usize,
    pub multi_month_excluded_count: usize,
    #[serde(default)]
    pub unit_totals: Vec<ReviewUnitTotal>,
    #[serde(default)]
    pub categories: Vec<ReviewCategorySummary>,
    #[serde(default)]
    pub entries: Vec<ReviewEntry>,
    #[serde(default)]
    pub monthly_series: Vec<ReviewMonthlyBucket>,
    pub trend_eligible: bool,
    pub trend_unit: Option<String>,
    #[serde(default)]
    pub series_truncated: bool,
    #[serde(default)]
    pub measurement_kind: String,
}

pub fn fetch_spending_review(
    origin: &str,
    token: &str,
    category: Option<&str>,
    start_date: Option<&str>,
    end_date: Option<&str>,
    currency: Option<&str>,
    payment_method: Option<&str>,
) -> Result<SpendingReview, String> {
    let mut params: Vec<(&str, &str)> = Vec::new();
    if let Some(c) = category.map(str::trim).filter(|s| !s.is_empty()) {
        params.push(("category", c));
    }
    if let Some(pm) = payment_method.map(str::trim).filter(|s| !s.is_empty()) {
        params.push(("paymentMethod", pm));
    }
    if let Some(s) = start_date.map(str::trim).filter(|s| !s.is_empty()) {
        params.push(("startDate", s));
    }
    if let Some(e) = end_date.map(str::trim).filter(|s| !s.is_empty()) {
        params.push(("endDate", e));
    }
    if let Some(cur) = currency.map(str::trim).filter(|s| !s.is_empty()) {
        params.push(("currency", cur));
    }
    let mut url = format!("{origin}/api/v1/spending/review");
    if !params.is_empty() {
        let query = params
            .into_iter()
            .map(|(k, v)| {
                let enc: String = v
                    .bytes()
                    .flat_map(|b| match b {
                        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                            vec![b as char]
                        }
                        b' ' => vec!['+'],
                        _ => format!("%{b:02X}").chars().collect(),
                    })
                    .collect();
                format!("{k}={enc}")
            })
            .collect::<Vec<_>>()
            .join("&");
        url.push('?');
        url.push_str(&query);
    }
    agent()
        .get(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| format!("Could not load spending review: {e}"))?
        .body_mut()
        .read_json()
        .map_err(|e| format!("Invalid spending review JSON: {e}"))
}

#[allow(dead_code)]
pub fn fetch_history_summary(
    origin: &str,
    token: &str,
    year: Option<u16>,
) -> Result<HistorySummary, String> {
    let url = match year {
        Some(y) => format!("{origin}/api/v1/history/summary?year={y}"),
        None => format!("{origin}/api/v1/history/summary"),
    };
    agent()
        .get(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| format!("Could not load history summary: {e}"))?
        .body_mut()
        .read_json()
        .map_err(|e| format!("Invalid history summary JSON: {e}"))
}

pub fn set_item_done(
    origin: &str,
    token: &str,
    item_id: i64,
    is_done: bool,
    expected_revision: i64,
) -> Result<(), String> {
    agent()
        .put(&format!("{origin}/api/v1/items/{item_id}/done"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&SetDoneBody {
            is_done,
            expected_revision,
        })
        .map_err(|e| format!("Could not update item: {e}"))?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PayItemBody<'a> {
    actual_amount: i64,
    expected_revision: i64,
    record_transaction: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    tx_type: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    destination_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    payment_method: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    quantity: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unit: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    billing_period_start: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    billing_period_end: Option<&'a str>,
    occurred_on: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LinkTransactionBody {
    transaction_id: i64,
    exclude_from_budget: bool,
    expected_revision: i64,
    expected_tx_revision: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UndoPayItemBody {
    expected_revision: i64,
    remove_transaction: bool,
}

pub struct PayItemRequest<'a> {
    pub item_id: i64,
    pub actual_amount: i64,
    pub expected_revision: i64,
    pub record_transaction: bool,
    pub destination_id: Option<i64>,
    pub payment_method: Option<&'a str>,
    pub quantity: Option<&'a str>,
    pub unit: Option<&'a str>,
    pub billing_period_start: Option<&'a str>,
    pub billing_period_end: Option<&'a str>,
    pub occurred_on: &'a str,
}

pub struct LinkTransactionRequest {
    pub item_id: i64,
    pub transaction_id: i64,
    pub exclude_from_budget: bool,
    pub expected_revision: i64,
    pub expected_tx_revision: i64,
}

fn trim_non_empty(raw: Option<&str>) -> Option<&str> {
    raw.map(str::trim).filter(|s| !s.is_empty())
}

fn pay_item_body<'a>(req: &PayItemRequest<'a>) -> PayItemBody<'a> {
    PayItemBody {
        actual_amount: req.actual_amount,
        expected_revision: req.expected_revision,
        record_transaction: req.record_transaction,
        tx_type: if req.record_transaction { Some("EXPENSE") } else { None },
        destination_id: req.destination_id,
        payment_method: trim_non_empty(req.payment_method),
        quantity: trim_non_empty(req.quantity),
        unit: trim_non_empty(req.unit),
        billing_period_start: trim_non_empty(req.billing_period_start),
        billing_period_end: trim_non_empty(req.billing_period_end),
        occurred_on: req.occurred_on,
    }
}

pub fn pay_item(origin: &str, token: &str, req: PayItemRequest<'_>) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/items/{}/pay", req.item_id))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(pay_item_body(&req))
        .map_err(|e| format!("Could not record bill payment: {e}"))?;
    Ok(())
}

pub fn link_transaction(origin: &str, token: &str, req: LinkTransactionRequest) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/items/{}/link-transaction", req.item_id))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&LinkTransactionBody {
            transaction_id: req.transaction_id,
            exclude_from_budget: req.exclude_from_budget,
            expected_revision: req.expected_revision,
            expected_tx_revision: req.expected_tx_revision,
        })
        .map_err(|e| format!("Could not link existing expense: {e}"))?;
    Ok(())
}

pub fn undo_pay_item(
    origin: &str,
    token: &str,
    item_id: i64,
    expected_revision: i64,
    remove_transaction: bool,
) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/items/{item_id}/undo-pay"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&UndoPayItemBody {
            expected_revision,
            remove_transaction,
        })
        .map_err(|e| format!("Could not undo bill payment: {e}"))?;
    Ok(())
}

pub fn decide_item(
    origin: &str,
    token: &str,
    item_id: i64,
    decision: &str,
) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/items/{item_id}/decide"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&DecideBody { decision })
        .map_err(|e| format!("Could not update item decision: {e}"))?;
    Ok(())
}

pub fn update_item_amount(
    origin: &str,
    token: &str,
    item_id: i64,
    amount_cents: Option<i64>,
) -> Result<(), String> {
    agent()
        .patch(&format!("{origin}/api/v1/items/{item_id}"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&UpdateItemAmountBody {
            full_amount: amount_cents.map(format_cents_plain).unwrap_or_default(),
        })
        .map_err(|e| format!("Could not update item amount: {e}"))?;
    Ok(())
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategorySpend {
    pub category: String,
    pub amount: i64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BillVariance {
    pub name: String,
    pub planned_amount: i64,
    pub actual_amount: i64,
    #[serde(default)]
    pub actual_currency: String,
    #[serde(default)]
    pub is_currency_mismatch: bool,
    #[allow(dead_code)]
    pub variance: Option<i64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaydayVariance {
    pub payday_title: String,
    #[serde(default)]
    pub payday_currency: Option<String>,
    pub variance: Option<i64>,
    #[serde(default)]
    pub mismatched_currency_count: usize,
    pub bills: Vec<BillVariance>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetRecap {
    #[serde(default)]
    pub currency: Option<String>,
    pub net_spent: Option<i64>,
    pub remaining: Option<i64>,
    #[allow(dead_code)]
    pub budget_amount: i64,
    pub percent_used: Option<i64>,
    pub is_overspent: Option<bool>,
    pub top_categories: Vec<CategorySpend>,
    pub payday_variance: Option<PaydayVariance>,
}

pub fn confirm_budget_currency(
    origin: &str,
    token: &str,
    budget_id: i64,
    currency: &str,
) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/spending/budgets/{budget_id}/confirm-currency"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(serde_json::json!({ "currency": currency }))
        .map_err(|e| format!("Could not confirm budget currency: {e}"))?;
    Ok(())
}

pub fn confirm_payday_currency(
    origin: &str,
    token: &str,
    payday_id: i64,
    currency: &str,
) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/paydays/{payday_id}/confirm-currency"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(serde_json::json!({ "currency": currency }))
        .map_err(|e| format!("Could not confirm payday currency: {e}"))?;
    Ok(())
}

pub fn fetch_budget_recap(
    origin: &str,
    token: &str,
    budget_id: i64,
) -> Result<BudgetRecap, String> {
    agent()
        .get(&format!("{origin}/api/v1/spending/budgets/{budget_id}/recap"))
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| format!("Could not load recap: {e}"))?
        .body_mut()
        .read_json::<BudgetRecap>()
        .map_err(|e| format!("Invalid recap JSON: {e}"))
}

pub fn delete_item(origin: &str, token: &str, item_id: i64) -> Result<(), String> {
    agent()
        .delete(&format!("{origin}/api/v1/items/{item_id}"))
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| format!("Could not delete item: {e}"))?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TransferBody<'a> {
    #[serde(rename = "type")]
    tx_type: &'static str,
    amount: i64,
    destination_id: i64,
    to_destination_id: i64,
    occurred_on: &'a str,
}

pub fn create_transfer(
    origin: &str,
    token: &str,
    from_id: i64,
    to_id: i64,
    amount_cents: i64,
    occurred_on: &str,
) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/transactions"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&TransferBody {
            tx_type: "TRANSFER",
            amount: amount_cents,
            destination_id: from_id,
            to_destination_id: to_id,
            occurred_on,
        })
        .map_err(|e| format!("Could not record transfer: {e}"))?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateProfileBody<'a> {
    username: &'a str,
    display_name: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateServerSettingsBody<'a> {
    server_name: &'a str,
    demo_enabled: bool,
    maintenance_mode: bool,
}

pub fn update_profile(
    origin: &str,
    token: &str,
    username: &str,
    display_name: &str,
) -> Result<(), String> {
    agent()
        .patch(&format!("{origin}/api/v1/profile"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&UpdateProfileBody {
            username,
            display_name,
        })
        .map_err(|e| format!("Could not update profile: {e}"))?;
    Ok(())
}

pub fn update_server_settings(
    origin: &str,
    token: &str,
    server_name: &str,
    demo_enabled: bool,
    maintenance_mode: bool,
) -> Result<(), String> {
    agent()
        .patch(&format!("{origin}/api/v1/admin/settings"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&UpdateServerSettingsBody {
            server_name,
            demo_enabled,
            maintenance_mode,
        })
        .map_err(|e| format!("Could not update server settings: {e}"))?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChangeOwnPasswordBody<'a> {
    current_password: &'a str,
    new_password: &'a str,
}

pub fn change_own_password(
    origin: &str,
    token: &str,
    current_password: &str,
    new_password: &str,
) -> Result<(), String> {
    agent()
        .put(&format!("{origin}/api/v1/profile/password"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&ChangeOwnPasswordBody {
            current_password,
            new_password,
        })
        .map_err(|e| format!("Could not change password: {e}"))?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub role: String,
    pub username: String,
    pub display_name: String,
}

pub fn fetch_profile(origin: &str, token: &str) -> Result<Profile, String> {
    agent().get(&format!("{origin}/api/v1/profile"))
        .header("Authorization", &format!("Bearer {token}"))
        .call().map_err(|e| format!("Could not read profile: {e}"))?
        .body_mut().read_json().map_err(|e| format!("Invalid profile: {e}"))
}

#[derive(Serialize)]
struct CreateUserBody<'a> {
    username: &'a str,
    password: &'a str,
    role: &'a str,
}

pub fn create_user(
    origin: &str,
    token: &str,
    username: &str,
    password: &str,
    role: &str,
) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/users"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&CreateUserBody {
            username,
            password,
            role,
        })
        .map_err(|e| format!("Could not create user: {e}"))?;
    Ok(())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminUser {
    pub id: i64,
    pub username: String,
    pub role: String,
    pub enabled: bool,
    #[serde(default)]
    pub banned: bool,
    #[serde(default)]
    pub ban_reason: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UserStatusBody {
    #[serde(skip_serializing_if = "Option::is_none")]
    enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    banned: Option<bool>,
}

#[derive(Serialize)]
struct ResetPasswordBody<'a> {
    password: &'a str,
}

pub fn fetch_users(origin: &str, token: &str) -> Result<Vec<AdminUser>, String> {
    let mut res = agent()
        .get(&format!("{origin}/api/v1/users"))
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| format!("Could not load users: {e}"))?;
    res.body_mut()
        .read_json()
        .map_err(|e| format!("Invalid users response: {e}"))
}

pub fn set_user_enabled(
    origin: &str,
    token: &str,
    id: i64,
    enabled: bool,
) -> Result<(), String> {
    agent()
        .patch(&format!("{origin}/api/v1/users/{id}"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&UserStatusBody {
            enabled: Some(enabled),
            banned: None,
        })
        .map_err(|e| format!("Could not update user: {e}"))?;
    Ok(())
}

pub fn set_user_banned(
    origin: &str,
    token: &str,
    id: i64,
    banned: bool,
) -> Result<(), String> {
    agent()
        .patch(&format!("{origin}/api/v1/users/{id}"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&UserStatusBody {
            enabled: None,
            banned: Some(banned),
        })
        .map_err(|e| format!("Could not update ban status: {e}"))?;
    Ok(())
}

pub fn reset_user_password(
    origin: &str,
    token: &str,
    id: i64,
    password: &str,
) -> Result<(), String> {
    agent()
        .put(&format!("{origin}/api/v1/users/{id}/password"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&ResetPasswordBody { password })
        .map_err(|e| format!("Could not rotate password: {e}"))?;
    Ok(())
}

pub fn delete_user(origin: &str, token: &str, id: i64) -> Result<(), String> {
    agent()
        .delete(&format!("{origin}/api/v1/users/{id}?permanent=true"))
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| format!("Could not delete user: {e}"))?;
    Ok(())
}

pub fn create_backup(origin: &str, token: &str) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/admin/backups"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_empty()
        .map_err(|e| format!("Could not create backup: {e}"))?;
    Ok(())
}

pub fn revoke_all_sessions(origin: &str, token: &str) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/admin/sessions/revoke-all"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_empty()
        .map_err(|e| format!("Could not revoke sessions: {e}"))?;
    Ok(())
}

pub fn rename_destination(origin: &str, token: &str, id: i64, name: &str) -> Result<(), String> {
    agent()
        .patch(&format!("{origin}/api/v1/destinations/{id}"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&RenameDestinationBody { name })
        .map_err(|e| format!("Could not rename destination: {e}"))?;
    Ok(())
}

pub fn update_pay_rule(
    origin: &str,
    token: &str,
    first_day: u8,
    second_day: u8,
    shift_on_non_working: bool,
) -> Result<(), String> {
    agent()
        .patch(&format!("{origin}/api/v1/settings"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&UpdatePayRuleSettingsBody {
            pay_rule: PayRuleBody {
                days_of_month: [first_day.clamp(1, 31), second_day.clamp(1, 31)],
                short_month_policy: "LAST_DAY",
                shift_on_non_working,
                shift: "PREVIOUS",
                weekend_days: vec![0, 6],
                include_national_holidays: true,
                include_local_holidays: true,
            },
        })
        .map_err(|e| format!("Could not update pay rule: {e}"))?;
    Ok(())
}

/// A rejected request is distinct from transport failure or an unreadable success.
#[derive(Debug)]
pub struct CreateError {
    pub message: String,
    pub rejected: bool,
}

impl CreateError {
    fn request(operation: &str, error: ureq::Error) -> Self {
        let rejected = matches!(&error, ureq::Error::StatusCode(400 | 401 | 403 | 404 | 409 | 422));
        Self { message: format!("{operation}: {error}"), rejected }
    }

    fn response(operation: &str, error: impl std::fmt::Display) -> Self {
        Self { message: format!("{operation}: {error}"), rejected: false }
    }
}

pub fn add_income(
    origin: &str,
    token: &str,
    payday_id: i64,
    amount_cents: i64,
    source: &str,
    note: Option<&str>,
) -> Result<PaydayDetail, CreateError> {
    agent()
        .post(&format!("{origin}/api/v1/paydays/{payday_id}/incomes"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&AddIncomeBody {
            amount: format_cents_plain(amount_cents),
            source,
            note,
        })
        .map_err(|e| CreateError::request("Could not add income", e))?
        .body_mut()
        .read_json()
        .map_err(|e| CreateError::response("Could not read saved income", e))
}

pub fn add_route_item(
    origin: &str,
    token: &str,
    payday_id: i64,
    name: &str,
    amount_cents: Option<i64>,
) -> Result<RouteItem, CreateError> {
    agent()
        .post(&format!("{origin}/api/v1/paydays/{payday_id}/items"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&AddItemBody {
            name,
            full_amount: amount_cents.map(format_cents_plain).unwrap_or_default(),
        })
        .map_err(|e| CreateError::request("Could not add item", e))?
        .body_mut()
        .read_json()
        .map_err(|e| CreateError::response("Could not read saved item", e))
}

pub fn finish_payday(origin: &str, token: &str, payday_id: i64) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/paydays/{payday_id}/finish"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_empty()
        .map_err(|e| format!("Could not finish payday: {e}"))?;
    Ok(())
}

pub fn reopen_payday(origin: &str, token: &str, payday_id: i64) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/paydays/{payday_id}/reopen"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_empty()
        .map_err(|e| format!("Could not reopen payday: {e}"))?;
    Ok(())
}

pub fn create_default(
    origin: &str,
    token: &str,
    name: &str,
    amount_cents: i64,
    fund_from: &str,
) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/defaults"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&CreateDefaultBody {
            name,
            default_amount: format_cents_plain(amount_cents),
            fund_from,
        })
        .map_err(|e| format!("Could not create default: {e}"))?;
    Ok(())
}

pub fn toggle_default_active(origin: &str, token: &str, id: i64) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/defaults/{id}/toggle-active"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_empty()
        .map_err(|e| format!("Could not toggle default: {e}"))?;
    Ok(())
}

pub fn create_destination(
    origin: &str,
    token: &str,
    name: &str,
    kind: &str,
) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/destinations"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&CreateDestinationBody { name, kind })
        .map_err(|e| format!("Could not add destination: {e}"))?;
    Ok(())
}

pub fn delete_destination(origin: &str, token: &str, id: i64) -> Result<(), String> {
    agent()
        .delete(&format!("{origin}/api/v1/destinations/{id}"))
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| format!("Could not delete destination: {e}"))?;
    Ok(())
}

pub fn update_settings(
    origin: &str,
    token: &str,
    spending_enabled: Option<bool>,
    currency: Option<&str>,
) -> Result<(), String> {
    agent()
        .patch(&format!("{origin}/api/v1/settings"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&PatchSettingsBody {
            spending_enabled,
            currency,
        })
        .map_err(|e| format!("Could not update settings: {e}"))?;
    Ok(())
}

pub fn save_budget(
    origin: &str,
    token: &str,
    budget_id: Option<i64>,
    name: &str,
    amount_cents: i64,
    start_date: &str,
    end_date: &str,
) -> Result<(), String> {
    let body = BudgetBody {
        name,
        amount: amount_cents,
        start_date,
        end_date,
    };
    let res = match budget_id {
        Some(id) => agent()
            .put(&format!("{origin}/api/v1/spending/budgets/{id}"))
            .header("Authorization", &format!("Bearer {token}"))
            .send_json(&body),
        None => agent()
            .post(&format!("{origin}/api/v1/spending/budgets"))
            .header("Authorization", &format!("Bearer {token}"))
            .send_json(&body),
    };
    res.map_err(|e| format!("Could not save budget: {e}"))?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateEntryBody<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    amount: i64,
    category: &'a str,
    merchant: &'a str,
    note: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    destination_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    to_destination_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    payment_method: Option<Option<&'a str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    quantity: Option<Option<&'a str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unit: Option<Option<&'a str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    billing_period_start: Option<Option<&'a str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    billing_period_end: Option<Option<&'a str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    budget_id: Option<Option<i64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    auto_budget: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    route_item_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expected_revision: Option<i64>,
    occurred_on: &'a str,
}

pub struct CreateExpenseRequest<'a> {
    pub kind: &'a str,
    pub amount_cents: i64,
    pub category: &'a str,
    pub merchant: &'a str,
    pub occurred_on: &'a str,
    pub payment_method: Option<&'a str>,
    pub quantity: Option<&'a str>,
    pub unit: Option<&'a str>,
    pub billing_period_start: Option<&'a str>,
    pub billing_period_end: Option<&'a str>,
    pub budget_id: Option<Option<i64>>,
}

pub struct UpdateExpenseRequest<'a> {
    pub entry_id: i64,
    pub kind: &'a str,
    pub amount_cents: i64,
    pub category: &'a str,
    pub merchant: &'a str,
    pub note: &'a str,
    pub destination_id: Option<i64>,
    pub to_destination_id: Option<i64>,
    pub occurred_on: &'a str,
    pub payment_method: Option<&'a str>,
    pub quantity: Option<&'a str>,
    pub unit: Option<&'a str>,
    pub billing_period_start: Option<&'a str>,
    pub billing_period_end: Option<&'a str>,
    pub budget_id: Option<Option<i64>>,
    pub auto_budget: Option<bool>,
    pub route_item_id: Option<i64>,
    pub expected_revision: Option<i64>,
}

fn create_expense_body<'a>(req: &CreateExpenseRequest<'a>) -> CreateEntryBody<'a> {
    CreateEntryBody {
        kind: req.kind,
        amount: req.amount_cents,
        category: req.category,
        merchant: req.merchant,
        note: "",
        payment_method: trim_non_empty(req.payment_method),
        quantity: trim_non_empty(req.quantity).map(Some),
        unit: trim_non_empty(req.unit).map(Some),
        billing_period_start: trim_non_empty(req.billing_period_start).map(Some),
        billing_period_end: trim_non_empty(req.billing_period_end).map(Some),
        budget_id: req.budget_id,
        occurred_on: req.occurred_on,
    }
}

fn update_expense_body<'a>(req: &UpdateExpenseRequest<'a>) -> UpdateEntryBody<'a> {
    UpdateEntryBody {
        kind: req.kind,
        amount: req.amount_cents,
        category: req.category,
        merchant: req.merchant,
        note: req.note,
        destination_id: req.destination_id,
        to_destination_id: req.to_destination_id,
        payment_method: Some(trim_non_empty(req.payment_method)),
        quantity: Some(trim_non_empty(req.quantity)),
        unit: Some(trim_non_empty(req.unit)),
        billing_period_start: Some(trim_non_empty(req.billing_period_start)),
        billing_period_end: Some(trim_non_empty(req.billing_period_end)),
        budget_id: req.budget_id,
        auto_budget: req.auto_budget,
        route_item_id: req.route_item_id,
        expected_revision: req.expected_revision,
        occurred_on: req.occurred_on,
    }
}

pub fn create_expense(
    origin: &str,
    token: &str,
    req: CreateExpenseRequest<'_>,
) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/transactions"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(create_expense_body(&req))
        .map_err(|e| format!("Could not save expense: {e}"))?;
    Ok(())
}

pub fn update_expense(
    origin: &str,
    token: &str,
    req: UpdateExpenseRequest<'_>,
) -> Result<(), String> {
    agent()
        .put(&format!("{origin}/api/v1/transactions/{}", req.entry_id))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(update_expense_body(&req))
        .map_err(|e| format!("Could not update expense: {e}"))?;
    Ok(())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategorySummary {
    pub name: String,
    pub entry_count: usize,
    pub net_recorded: i64,
    pub currency: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentMethodSummary {
    pub name: String,
    pub entry_count: usize,
    pub retired: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RenameCategoryBody<'a> {
    from_category: &'a str,
    to_category: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MergeCategoryBody<'a> {
    source_category: &'a str,
    target_category: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PaymentMethodToggleBody<'a> {
    name: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupItemPayload {
    #[serde(rename = "type")]
    pub tx_type: String,
    pub amount: i64,
    pub category: String,
    pub merchant: String,
    pub note: String,
    pub budget_id: Option<i64>,
    pub auto_budget: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quantity: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePurchaseGroupPayload {
    pub title: String,
    pub occurred_on: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payment_method: Option<String>,
    pub note: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checkout_total: Option<i64>,
    pub currency: String,
    pub items: Vec<GroupItemPayload>,
}

pub fn fetch_categories(origin: &str, token: &str) -> Result<Vec<CategorySummary>, String> {
    agent()
        .get(&format!("{origin}/api/v1/spending/categories"))
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| format!("Could not load categories: {e}"))?
        .into_body()
        .read_json()
        .map_err(|e| format!("Could not parse categories: {e}"))
}

pub fn rename_category(
    origin: &str,
    token: &str,
    from_category: &str,
    to_category: &str,
) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/spending/categories/rename"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(RenameCategoryBody {
            from_category,
            to_category,
        })
        .map_err(|e| format!("Could not rename category: {e}"))?;
    Ok(())
}

pub fn merge_categories(
    origin: &str,
    token: &str,
    source_category: &str,
    target_category: &str,
) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/spending/categories/merge"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(MergeCategoryBody {
            source_category,
            target_category,
        })
        .map_err(|e| format!("Could not merge category: {e}"))?;
    Ok(())
}

pub fn fetch_payment_methods(
    origin: &str,
    token: &str,
) -> Result<Vec<PaymentMethodSummary>, String> {
    agent()
        .get(&format!(
            "{origin}/api/v1/spending/payment-methods?includeRetired=true"
        ))
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| format!("Could not load payment methods: {e}"))?
        .into_body()
        .read_json()
        .map_err(|e| format!("Could not parse payment methods: {e}"))
}

pub fn set_payment_method_retired(
    origin: &str,
    token: &str,
    name: &str,
    retire: bool,
) -> Result<(), String> {
    let action = if retire { "retire" } else { "restore" };
    agent()
        .post(&format!("{origin}/api/v1/spending/payment-methods/{action}"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(PaymentMethodToggleBody { name })
        .map_err(|e| format!("Could not update payment method: {e}"))?;
    Ok(())
}

pub fn create_purchase_group(
    origin: &str,
    token: &str,
    payload: &CreatePurchaseGroupPayload,
) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/spending/groups"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(payload)
        .map_err(|e| format!("Could not save grouped purchase: {e}"))?;
    Ok(())
}

pub fn delete_expense(origin: &str, token: &str, entry_id: i64) -> Result<(), String> {
    agent()
        .delete(&format!("{origin}/api/v1/transactions/{entry_id}"))
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| format!("Could not delete expense: {e}"))?;
    Ok(())
}

#[derive(Debug, Clone, Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

pub fn parse_desktop_version(tag: &str) -> Option<(u64, u64, u64)> {
    let ver = tag.strip_prefix("desktop-v")?;
    let mut parts = ver.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn is_newer_version(candidate: (u64, u64, u64), current: (u64, u64, u64)) -> bool {
    candidate > current
}

/// Checks the public GitHub Releases API with zero credentials and fails closed.
pub fn check_desktop_update(current_version: &str) -> Result<Option<String>, String> {
    let cur = parse_desktop_version(&format!("desktop-v{current_version}"))
        .ok_or_else(|| "Invalid local desktop version.".to_string())?;
    let mut best: Option<((u64, u64, u64), String)> = None;

    for page in 1..=3 {
        let url = format!(
            "https://api.github.com/repos/raquezha/kinsena/releases?per_page=100&page={page}"
        );
        let mut resp = agent()
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "kinsena-rune-desktop")
            .call()
            .map_err(|e| match e {
                ureq::Error::StatusCode(403) | ureq::Error::StatusCode(429) => {
                    "GitHub rate limit reached. Try again later.".to_string()
                }
                ureq::Error::Timeout(_) => "Update check timed out.".to_string(),
                ureq::Error::StatusCode(code) => {
                    format!("Update check failed (HTTP {code}).")
                }
                _ => "Could not reach GitHub. Check your connection.".to_string(),
            })?;
        let releases: Vec<GithubRelease> = resp
            .body_mut()
            .read_json()
            .map_err(|_| "Unexpected response from GitHub.".to_string())?;
        let count = releases.len();
        for r in releases {
            if r.draft || r.prerelease {
                continue;
            }
            if let Some(v) = parse_desktop_version(&r.tag_name)
                && is_newer_version(v, cur)
                && best.as_ref().is_none_or(|(b, _)| v > *b)
            {
                best = Some((v, r.tag_name));
            }
        }
        if count < 100 || best.is_some() {
            break;
        }
    }
    Ok(best.map(|(_, tag)| tag))
}

/// Returns today's local calendar date formatted as `YYYY-MM-DD` without extra crates,
/// caching per minute so immediate-mode UI render loops never shell out per frame, and
/// falling back to UTC if the OS local date query is unavailable.
pub fn today_iso() -> String {
    use std::sync::Mutex;
    use std::time::{SystemTime, UNIX_EPOCH};

    static CACHE: Mutex<Option<(i64, String)>> = Mutex::new(None);

    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let minute = secs.div_euclid(60);

    if let Ok(guard) = CACHE.lock()
        && let Some((cached_min, cached_date)) = guard.as_ref()
        && *cached_min == minute
    {
        return cached_date.clone();
    }

    let resolved = resolve_today_iso(local_today_iso, || utc_today_iso_from_secs(secs));
    if let Ok(mut guard) = CACHE.lock() {
        *guard = Some((minute, resolved.clone()));
    }
    resolved
}

fn resolve_today_iso(
    fetch_local: impl FnOnce() -> Option<String>,
    fallback_utc: impl FnOnce() -> String,
) -> String {
    fetch_local()
        .filter(|s| crate::format::parse_iso_date(s).is_some())
        .unwrap_or_else(fallback_utc)
}

fn local_today_iso() -> Option<String> {
    #[cfg(unix)]
    let out = std::process::Command::new("date")
        .arg("+%Y-%m-%d")
        .output()
        .ok()?;
    #[cfg(windows)]
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", "Get-Date -Format yyyy-MM-dd"])
        .output()
        .ok()?;
    #[cfg(not(any(unix, windows)))]
    return None;

    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8(out.stdout).ok()?.trim().to_string();
    crate::format::parse_iso_date(&s).map(|_| s)
}

fn utc_today_iso_from_secs(secs: i64) -> String {
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn is_due_or_overdue(date: &str, today: &str) -> bool {
    if date.len() != 10 || !date.bytes().enumerate().all(|(i, b)| {
        if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() }
    }) {
        return false;
    }
    let Some(year) = date.get(0..4).and_then(|v| v.parse::<i32>().ok()) else { return false; };
    let Some(month) = date.get(5..7).and_then(|v| v.parse::<u32>().ok()) else { return false; };
    let Some(day) = date.get(8..10).and_then(|v| v.parse::<u8>().ok()) else { return false; };
    year > 0 && (1..=12).contains(&month) && day > 0
        && day <= crate::views::calendar::days_in_month(year, month) && date <= today
}

fn is_valid_whole(whole: &str) -> bool {
    if whole.is_empty() {
        return false;
    }
    if whole.contains(',') {
        let mut parts = whole.split(',');
        let Some(first) = parts.next() else {
            return false;
        };
        if first.is_empty() || first.len() > 3 || !first.chars().all(|c| c.is_ascii_digit()) {
            return false;
        }
        parts.all(|group| group.len() == 3 && group.chars().all(|c| c.is_ascii_digit()))
    } else {
        whole.chars().all(|c| c.is_ascii_digit())
    }
}

/// Strictly parses a positive currency string into integer centavos.
/// Accepts optional leading currency symbols, validates comma grouping, and
/// rejects negative values, malformed commas, multiple decimal points, and overflow.
pub fn parse_cents(raw: &str) -> Option<i64> {
    parse_nonnegative_cents(raw).filter(|&cents| cents > 0)
}

pub fn parse_plan_cents(raw: &str) -> Result<Option<i64>, &'static str> {
    if raw.trim().is_empty() { return Ok(None); }
    parse_nonnegative_cents(raw).map(Some)
        .ok_or("Enter a valid nonnegative amount or leave it blank.")
}

fn parse_nonnegative_cents(raw: &str) -> Option<i64> {
    let trimmed = raw
        .trim()
        .trim_start_matches(|c: char| !c.is_ascii_digit() && c != '.' && c != '-' && c != ',');
    if trimmed.is_empty() || trimmed.contains('-') {
        return None;
    }
    let (whole_raw, frac_s) = match trimmed.split_once('.') {
        Some((w, f)) => {
            if f.contains('.') || f.len() > 2 || !f.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            (w, f)
        }
        None => (trimmed, ""),
    };
    if whole_raw.is_empty() && frac_s.is_empty() {
        return None;
    }
    let whole: i64 = if whole_raw.is_empty() {
        0
    } else {
        if !is_valid_whole(whole_raw) {
            return None;
        }
        let whole_clean: String = whole_raw.chars().filter(|&c| c != ',').collect();
        whole_clean.parse().ok()?
    };
    let frac: i64 = match frac_s.len() {
        0 => 0,
        1 => frac_s.parse::<i64>().ok()?.checked_mul(10)?,
        2 => frac_s.parse().ok()?,
        _ => return None,
    };
    let total = whole.checked_mul(100)?.checked_add(frac)?;
    Some(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_https_except_loopback() {
        assert_eq!(
            validate_origin("https://kinsena.example.com/").unwrap(),
            "https://kinsena.example.com"
        );
        assert_eq!(
            validate_origin("http://localhost:6123").unwrap(),
            "http://localhost:6123"
        );
        assert_eq!(
            validate_origin("http://127.0.0.1:6123/").unwrap(),
            "http://127.0.0.1:6123"
        );
        for bad in [
            "",
            "http://kinsena.example.com",
            "https://user:pass@kinsena.example.com",
            "https://kinsena.example.com/api",
            "https://kinsena.example.com?x=1",
        ] {
            assert!(validate_origin(bad).is_err(), "should reject {bad:?}");
        }
    }

    #[test]
    fn phase1_deserializes_history_summary_route_item_and_payment_method() {
        let mut hs: HistorySummary = serde_json::from_str(
            r#"{
                "selectedYear": 2026,
                "availableYears": [2026],
                "receivedTotal": 3000000,
                "checkedAllocationTotal": 0,
                "actualPaidTotal": 0,
                "freeTotal": null,
                "isOverAllocated": null,
                "freeRatePct": null,
                "finishedCount": 0,
                "openWithActivityCount": 1,
                "monthlyTotals": [],
                "destinationRanking": [],
                "cutoffComparison": [],
                "paydays": [{
                    "id": 1, "title": "June 15", "cadence": "MID_MONTH",
                    "scheduledDate": "2026-06-15", "payDate": "2026-06-15",
                    "expectedAmount": 3000000, "year": 2026, "isClosed": false,
                    "received": 3000000, "checkedAllocations": 0, "actualPaid": 0,
                    "free": null, "isOverAllocated": null, "hasRouting": false,
                    "hasMissingDetails": true, "routingStatus": "MISSING_DETAILS"
                }]
            }"#,
        )
        .unwrap();
        assert_eq!(hs.paydays[0].routing_status, "MISSING_DETAILS");
        assert_eq!(hs.paydays[0].free, None);
        assert_eq!(hs.latest_closed_id(), None);
        let mut closed = hs.paydays[0].clone();
        closed.is_closed = true;
        closed.id = 3;
        hs.paydays.insert(0, closed.clone());
        closed.id = 2;
        hs.paydays.push(closed);
        assert_eq!(hs.latest_closed_id(), Some(3));

        let item: RouteItem = serde_json::from_str(
            r#"{
                "id": 10, "name": "Electricity", "fullAmount": 300000, "chosenAmount": 300000,
                "decision": "FULL", "isDone": false, "revision": 2,
                "hasKeptExpense": true, "keptExpenseAmount": 320000, "paymentMethod": "BANK"
            }"#,
        )
        .unwrap();
        assert!(item.has_kept_expense);
        assert_eq!(item.kept_expense_amount, Some(320000));
        assert_eq!(item.payment_method.as_deref(), Some("BANK"));

        let entry: SpendingEntry = serde_json::from_str(
            r#"{
                "id": 1, "type": "EXPENSE", "amount": 70000, "category": "Food",
                "merchant": "Shop", "paymentMethod": "CARD", "occurredOn": "2026-06-15",
                "budgetId": null, "routeItemId": null
            }"#,
        )
        .unwrap();
        assert_eq!(entry.payment_method.as_deref(), Some("CARD"));
    }

    #[test]
    fn template_item_handles_null_default_amount() {
        let json = r#"{"id":1,"name":"Electric","defaultAmount":null,"fundFrom":"EVERY","installmentsCompleted":null}"#;
        let item: TemplateItem = serde_json::from_str(json).unwrap();
        assert_eq!(item.default_amount, 0);
        assert_eq!(item.installments_completed, 0);
    }

    #[test]
    fn parses_money_into_integer_centavos() {
        assert_eq!(parse_cents("180"), Some(18_000));
        assert_eq!(parse_cents("₱1,250.50"), Some(125_050));
        assert_eq!(parse_cents("1,234.56"), Some(123_456));
        assert_eq!(parse_cents("1345.01"), Some(134_501));
        assert_eq!(parse_cents("12.5"), Some(1_250));
        assert_eq!(parse_cents("1345,01"), None);
        assert_eq!(parse_cents("1,23"), None);
        assert_eq!(parse_cents("1,2345"), None);
        assert_eq!(parse_cents("0"), None);
        assert_eq!(parse_cents("-50"), None);
        assert_eq!(parse_cents("12.345"), None);
        assert_eq!(parse_cents("1.2.3"), None);
        assert_eq!(parse_cents(""), None);
    }

    #[test]
    fn formats_cents_plain_for_backend_decimal_inputs() {
        assert_eq!(format_cents_plain(125_050), "1250.50");
        assert_eq!(format_cents_plain(500), "5.00");
        assert_eq!(format_cents_plain(0), "0.00");
    }

    #[test]
    fn compares_desktop_release_tags_numerically() {
        assert_eq!(parse_desktop_version("desktop-v0.1.0"), Some((0, 1, 0)));
        assert_eq!(parse_desktop_version("desktop-v0.10.2"), Some((0, 10, 2)));
        assert_eq!(parse_desktop_version("v0.8.52"), None);
        assert_eq!(parse_desktop_version("desktop-v1.2"), None);
        assert!(is_newer_version((0, 10, 0), (0, 2, 9)));
        assert!(!is_newer_version((0, 1, 0), (0, 1, 0)));
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminSettings {
    pub server_name: String,
    pub demo_enabled: bool,
    pub maintenance_mode: bool,
}

pub fn fetch_admin_settings(origin: &str, token: &str) -> Result<AdminSettings, String> {
    agent().get(&format!("{origin}/api/v1/admin/settings"))
        .header("Authorization", &format!("Bearer {token}"))
        .call().map_err(|e| format!("Could not load server settings: {e}"))?
        .body_mut().read_json().map_err(|e| format!("Invalid settings: {e}"))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub filename: String,
    pub size_bytes: u64,
}

pub fn fetch_backups(origin: &str, token: &str) -> Result<Vec<Backup>, String> {
    agent().get(&format!("{origin}/api/v1/admin/backups"))
        .header("Authorization", &format!("Bearer {token}"))
        .call().map_err(|e| format!("Could not load backups: {e}"))?
        .body_mut().read_json().map_err(|e| format!("Invalid backups: {e}"))
}

impl SpendingEntry {
    #[cfg(test)]
    pub fn belongs_to_spending(&self, budget: Option<i64>) -> bool {
        self.route_item_id.is_none()
            && matches!(self.kind.as_str(), "EXPENSE" | "REFUND")
            && (budget.is_none() || budget == self.budget_id)
    }

    pub fn is_visible_in_spending(&self, budget: Option<i64>, start: &str, end: &str) -> bool {
        if !matches!(self.kind.as_str(), "EXPENSE" | "REFUND") {
            return false;
        }
        let Some(bid) = budget else {
            return true;
        };
        if self.budget_id == Some(bid) {
            return true;
        }
        let is_linked_or_prior = self.route_item_id.is_some()
            || self.detached_from_route_item_id.is_some()
            || self.source.as_deref() == Some("PAYDAY");
        self.budget_id.is_none()
            && is_linked_or_prior
            && self.occurred_on.as_str() >= start
            && self.occurred_on.as_str() <= end
    }

    pub fn provenance_label(&self) -> Option<&'static str> {
        if self.route_item_id.is_some() && self.budget_id.is_none() {
            return Some("Not in budget");
        }
        if self.route_item_id.is_none()
            && (self.detached_from_route_item_id.is_some()
                || self.source.as_deref() == Some("PAYDAY"))
        {
            return Some("Previously linked to Payday");
        }
        None
    }
}

#[test]
fn daily_entries_exclude_transfers_income_bills_and_other_budgets() {
    let mut entry: SpendingEntry = serde_json::from_str(
        r#"{"id":1,"type":"EXPENSE","category":"Food","merchant":"","amount":123,"occurredOn":"2026-04-01","budgetId":1}"#,
    ).unwrap();
    assert!(entry.belongs_to_spending(Some(1)));
    assert!(!entry.belongs_to_spending(Some(2)));
    for kind in ["TRANSFER", "INCOME"] {
        entry.kind = kind.into();
        assert!(!entry.belongs_to_spending(None));
    }
    entry.kind = "REFUND".into();
    assert!(entry.belongs_to_spending(None));
    entry.route_item_id = Some(4);
    assert!(!entry.belongs_to_spending(None));
}

#[test]
fn link_transaction_body_serializes_expected_revisions() {
    let body = LinkTransactionBody {
        transaction_id: 42,
        exclude_from_budget: true,
        expected_revision: 7,
        expected_tx_revision: 3,
    };
    let json: serde_json::Value = serde_json::to_value(&body).unwrap();
    assert_eq!(json["transactionId"], 42);
    assert_eq!(json["excludeFromBudget"], true);
    assert_eq!(json["expectedRevision"], 7);
    assert_eq!(json["expectedTxRevision"], 3);
}

#[test]
fn deserializes_legacy_null_budget_and_entry_currency() {
    let legacy: Budget = serde_json::from_str(
        r#"{"id":1,"name":"Old","amount":1200000,"currency":null,"currencyStatus":"LEGACY_UNKNOWN","startDate":"2026-07-01","endDate":"2026-07-31","netSpent":null,"remaining":null,"mismatchedCurrencyCount":0,"recordedByCurrency":[{"currency":"PHP","totalExpenses":484900,"totalRefunds":0,"netSpent":484900}]}"#,
    )
    .unwrap();
    assert_eq!(legacy.currency, None);
    assert_eq!(legacy.net_spent, None);
    assert_eq!(legacy.remaining, None);
    assert_eq!(legacy.recorded_by_currency[0].currency, "PHP");

    let entry: SpendingEntry = serde_json::from_str(
        r#"{"id":2,"type":"EXPENSE","amount":1999,"currency":"USD","category":"Bills","merchant":"Cloud","occurredOn":"2027-01-02","budgetId":null,"routeItemId":null}"#,
    )
    .unwrap();
    assert_eq!(entry.currency, "USD");
}

#[test]
fn typed_request_structs_preserve_omitted_null_zero_and_revisions() {
    let pay_json = serde_json::to_value(pay_item_body(&PayItemRequest {
        item_id: 9,
        actual_amount: 260_000,
        expected_revision: 4,
        record_transaction: true,
        destination_id: Some(2),
        payment_method: Some("  GCash "),
        quantity: Some("0"),
        unit: Some("kWh"),
        billing_period_start: Some("2026-12-01"),
        billing_period_end: Some("2026-12-31"),
        occurred_on: "2027-01-16",
    }))
    .unwrap();
    assert_eq!(pay_json["actualAmount"], 260_000);
    assert_eq!(pay_json["expectedRevision"], 4);
    assert_eq!(pay_json["txType"], "EXPENSE");
    assert_eq!(pay_json["paymentMethod"], "GCash");
    assert_eq!(pay_json["quantity"], "0");
    assert_eq!(pay_json["unit"], "kWh");

    let create_json = serde_json::to_value(create_expense_body(&CreateExpenseRequest {
        kind: "EXPENSE",
        amount_cents: 50_000,
        category: "Food",
        merchant: "Market",
        occurred_on: "2027-01-02",
        payment_method: Some("   "),
        quantity: Some("0"),
        unit: Some("kg"),
        billing_period_start: None,
        billing_period_end: None,
        budget_id: None,
    }))
    .unwrap();
    assert_eq!(create_json["quantity"], "0");
    assert_eq!(create_json["unit"], "kg");
    assert!(create_json.get("budgetId").is_none());
    assert!(create_json.get("paymentMethod").is_none());

    let clear_json = serde_json::to_value(update_expense_body(&UpdateExpenseRequest {
        entry_id: 12,
        kind: "EXPENSE",
        amount_cents: 52_000,
        category: "Food",
        merchant: "Market",
        note: "Cleared",
        destination_id: Some(1),
        to_destination_id: None,
        occurred_on: "2027-01-02",
        payment_method: None,
        quantity: None,
        unit: None,
        billing_period_start: None,
        billing_period_end: None,
        budget_id: Some(None),
        auto_budget: Some(false),
        route_item_id: None,
        expected_revision: Some(5),
    }))
    .unwrap();
    assert_eq!(clear_json["budgetId"], serde_json::Value::Null);
    assert_eq!(clear_json["autoBudget"], false);
    assert_eq!(clear_json["quantity"], serde_json::Value::Null);
    assert_eq!(clear_json["unit"], serde_json::Value::Null);
    assert_eq!(clear_json["expectedRevision"], 5);
}

#[test]
fn today_iso_prefers_valid_local_date_and_falls_back_to_utc() {
    assert_eq!(
        resolve_today_iso(|| Some("2027-01-03".into()), || "2027-01-02".into()),
        "2027-01-03"
    );
    assert_eq!(
        resolve_today_iso(|| None, || "2027-01-02".into()),
        "2027-01-02"
    );
    assert_eq!(
        resolve_today_iso(|| Some("not-a-date".into()), || "2027-01-02".into()),
        "2027-01-02"
    );
    // 2026-12-31T23:59:59Z -> 2027-01-01T00:00:00Z boundary
    assert_eq!(utc_today_iso_from_secs(1_798_761_599), "2026-12-31");
    assert_eq!(utc_today_iso_from_secs(1_798_761_600), "2027-01-01");
    // Leap day 2024-02-29T00:00:00Z
    assert_eq!(utc_today_iso_from_secs(1_709_164_800), "2024-02-29");
}
