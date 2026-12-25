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
pub struct Settings {
    pub currency: String,
    #[serde(default = "default_true")]
    pub spending_enabled: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
#[serde(rename_all = "camelCase")]
pub struct Payday {
    pub id: i64,
    pub title: String,
    pub pay_date: String,
    #[serde(default)]
    pub received_amount: Option<i64>,
    #[serde(default)]
    pub is_closed: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaydayIncome {
    pub amount: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteItem {
    pub id: i64,
    pub name: String,
    pub full_amount: i64,
    pub chosen_amount: i64,
    pub decision: String,
    pub is_done: bool,
    #[serde(default)]
    pub revision: i64,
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
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
#[serde(rename_all = "camelCase")]
pub struct Budget {
    pub id: i64,
    pub name: String,
    pub amount: i64,
    pub start_date: String,
    pub end_date: String,
    pub net_spent: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
#[serde(rename_all = "camelCase")]
pub struct SpendingEntry {
    pub id: i64,
    pub kind: String,
    pub amount: i64,
    pub category: String,
    #[serde(default)]
    pub merchant: String,
    pub occurred_on: String,
}

#[derive(Debug, Clone)]
pub struct WorkspaceSnapshot {
    pub currency: String,
    pub spending_enabled: bool,
    pub payday_detail: Option<PaydayDetail>,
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
struct CreateEntryBody<'a> {
    kind: &'a str,
    amount: i64,
    category: &'a str,
    merchant: &'a str,
    payment_method: &'a str,
    note: &'a str,
    occurred_on: &'a str,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .build()
        .into()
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
        .map_err(|e| format!("Sign in failed: {e}"))?;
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

    let paydays: Vec<Payday> = client
        .get(&format!("{origin}/api/v1/paydays"))
        .header("Authorization", &auth)
        .call()
        .map_err(|e| format!("Could not load paydays: {e}"))?
        .body_mut()
        .read_json()
        .map_err(|e| format!("Invalid paydays JSON: {e}"))?;

    let open = paydays.into_iter().find(|p| !p.is_closed);
    let payday_detail = match open {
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
            .get(&format!("{origin}/api/v1/spending/entries"))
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

    Ok(WorkspaceSnapshot {
        currency: settings.currency,
        spending_enabled: settings.spending_enabled,
        payday_detail,
        budgets,
        entries,
    })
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

pub fn create_expense(
    origin: &str,
    token: &str,
    amount_cents: i64,
    category: &str,
    merchant: &str,
    occurred_on: &str,
) -> Result<(), String> {
    agent()
        .post(&format!("{origin}/api/v1/spending/entries"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&CreateEntryBody {
            kind: "EXPENSE",
            amount: amount_cents,
            category,
            merchant,
            payment_method: "",
            note: "",
            occurred_on,
        })
        .map_err(|e| format!("Could not save expense: {e}"))?;
    Ok(())
}

/// Returns today's UTC date formatted as `YYYY-MM-DD` without extra crates.
pub fn today_iso() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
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

/// Strictly parses a positive currency string into integer centavos.
/// Rejects negative values, multiple decimal points, and overflow.
pub fn parse_cents(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('-') {
        return None;
    }
    let cleaned: String = trimmed
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if cleaned.is_empty() || cleaned.chars().filter(|c| *c == '.').count() > 1 {
        return None;
    }
    let (whole_s, frac_s) = match cleaned.split_once('.') {
        Some((w, f)) => (w, f),
        None => (cleaned.as_str(), ""),
    };
    if frac_s.len() > 2 || (whole_s.is_empty() && frac_s.is_empty()) {
        return None;
    }
    let whole: i64 = if whole_s.is_empty() {
        0
    } else {
        whole_s.parse().ok()?
    };
    let frac: i64 = match frac_s.len() {
        0 => 0,
        1 => frac_s.parse::<i64>().ok()?.checked_mul(10)?,
        2 => frac_s.parse().ok()?,
        _ => return None,
    };
    let total = whole.checked_mul(100)?.checked_add(frac)?;
    if total <= 0 { None } else { Some(total) }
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
    fn parses_money_into_integer_centavos() {
        assert_eq!(parse_cents("180"), Some(18_000));
        assert_eq!(parse_cents("₱1,250.50"), Some(125_050));
        assert_eq!(parse_cents("12.5"), Some(1_250));
        assert_eq!(parse_cents("0"), None);
        assert_eq!(parse_cents("-50"), None);
        assert_eq!(parse_cents("12.345"), None);
        assert_eq!(parse_cents("1.2.3"), None);
        assert_eq!(parse_cents(""), None);
    }
}
