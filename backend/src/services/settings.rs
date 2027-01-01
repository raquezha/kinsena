//! Workspace settings, holidays, and pay-date overrides.

use crate::auth::now_ms;
use crate::db::Db;
use crate::domain::currency::parse_currency;
use crate::domain::{
    HolidayKind, PayRule, parse_iso_date, parse_optional_amount, ph_national_holidays,
    shift_pay_date,
};
use crate::error::AppError;
use crate::services::common::{map_err, map_service_err};
use crate::services::models::{
    CreateHolidayInput, Holiday, PayDateOverride, SetPayOverrideInput, Settings,
    UpdateSettingsInput,
};
use chrono::{Datelike, NaiveDate};
use rusqlite::params;
use std::collections::{HashMap, HashSet};

pub fn get_settings(db: &Db) -> Result<Settings, AppError> {
    db.with_conn(|conn| {
		conn.query_row(
			"SELECT currency, mid_month_salary, month_end_salary, pay_rule, spending_enabled FROM settings WHERE id = 1",
			[],
			|r| {
				let currency: String = r.get(0)?;
				let mid: Option<i64> = r.get(1)?;
				let end: Option<i64> = r.get(2)?;
				let rule_raw: Option<String> = r.get(3)?;
				let pay_rule = rule_raw
					.as_deref()
					.and_then(|s| serde_json::from_str::<PayRule>(s).ok())
					.map(|pr| pr.normalized())
					.unwrap_or_default();
				Ok(Settings {
					spending_enabled: r.get(4)?,
					currency,
					mid_month_salary: mid,
					month_end_salary: end,
					pay_rule,
				})
			},
		)
		.map_err(|e| e.to_string())
	})
	.map_err(map_err)
}

pub fn update_settings(db: &Db, input: UpdateSettingsInput) -> Result<Settings, AppError> {
    let cur = get_settings(db)?;
    let currency = match input
        .currency
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => parse_currency(raw).map_err(AppError::bad_request)?,
        None => cur.currency,
    };
    let mid = match input.mid_month_salary {
        Some(v) => parse_optional_amount(Some(&v)).map_err(AppError::bad_request)?,
        None => cur.mid_month_salary,
    };
    let end = match input.month_end_salary {
        Some(v) => parse_optional_amount(Some(&v)).map_err(AppError::bad_request)?,
        None => cur.month_end_salary,
    };
    let pay_rule_changed = input.pay_rule.is_some();
    let rule = input
        .pay_rule
        .map(|r| r.normalized())
        .unwrap_or(cur.pay_rule);
    let rule_json = serde_json::to_string(&rule).map_err(map_err)?;
    db.with_conn(|conn| {
		conn.execute(
			"UPDATE settings SET currency = ?1, mid_month_salary = ?2, month_end_salary = ?3, pay_rule = ?4, spending_enabled = COALESCE(?5, spending_enabled) WHERE id = 1",
			params![currency, mid, end, rule_json, input.spending_enabled],
		)
		.map_err(|e| e.to_string())?;
		if pay_rule_changed {
			// Remove empty, unreceived scheduled open paydays so ensure_upcoming creates clean slots for the new rule
			conn.execute(
				"DELETE FROM paydays WHERE is_closed = 0 AND cadence IN ('MID_MONTH', 'MONTH_END') AND received_amount IS NULL AND NOT EXISTS (SELECT 1 FROM route_items WHERE payday_id = paydays.id) AND NOT EXISTS (SELECT 1 FROM payday_incomes WHERE payday_id = paydays.id)",
				[],
			)
			.map_err(|e| e.to_string())?;
		}
		Ok(())
	})
	.map_err(map_err)?;

    get_settings(db)
}

pub fn list_holidays(db: &Db) -> Result<Vec<Holiday>, AppError> {
    list_holidays_for_year(db, None)
}

pub fn list_holidays_for_year(db: &Db, year: Option<i32>) -> Result<Vec<Holiday>, AppError> {
    let mut rows = db
        .with_conn(|conn| {
            let mut stmt = conn
                .prepare("SELECT id, date, name, kind, created_at FROM holidays ORDER BY date ASC")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| {
                    Ok(Holiday {
                        id: r.get(0)?,
                        date: r.get(1)?,
                        name: r.get(2)?,
                        kind: HolidayKind::from_db(&r.get::<_, String>(3)?),
                        created_at: r.get(4)?,
                    })
                })
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            Ok(rows)
        })
        .map_err(map_err)?;

    let mut seen: HashSet<(String, String)> = rows
        .iter()
        .map(|h| (h.date.clone(), h.name.clone()))
        .collect();
    let cur_year = chrono::Local::now().year();
    let (start_year, end_year) = match year {
        Some(y) => {
            let clamped = y.clamp(2000, 2100);
            (clamped - 1, clamped + 1)
        }
        None => (cur_year, cur_year + 1),
    };
    for y in start_year..=end_year {
        for (date, name) in ph_national_holidays(y) {
            let iso = date.format("%Y-%m-%d").to_string();
            if seen.insert((iso.clone(), name.to_string())) {
                let synthetic_id =
                    -((y as i64) * 10_000 + (date.month() as i64) * 100 + (date.day() as i64));
                rows.push(Holiday {
                    id: synthetic_id,
                    date: iso,
                    name: name.to_string(),
                    kind: HolidayKind::National,
                    created_at: 0,
                });
            }
        }
    }
    rows.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.name.cmp(&b.name)));
    Ok(rows)
}

pub fn add_holiday(db: &Db, input: CreateHolidayInput) -> Result<Holiday, AppError> {
    parse_iso_date(&input.date).map_err(AppError::bad_request)?;
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::bad_request("Holiday name is required"));
    }
    let now = now_ms();
    let id = db
        .with_conn(|conn| {
            conn.execute(
                "INSERT INTO holidays (date, name, kind, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![input.date.trim(), name, input.kind.as_str(), now],
            )
            .map_err(|e| e.to_string())?;
            Ok(conn.last_insert_rowid())
        })
        .map_err(map_err)?;

    list_holidays(db)?
        .into_iter()
        .find(|h| h.id == id)
        .ok_or_else(|| AppError::internal("Created holiday missing"))
}

pub fn remove_holiday(db: &Db, holiday_id: i64) -> Result<(), AppError> {
    db.with_conn(|conn| {
        let changed = conn
            .execute("DELETE FROM holidays WHERE id = ?1", [holiday_id])
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Err("HOLIDAY_NOT_FOUND".to_string());
        }
        Ok(())
    })
    .map_err(map_service_err)
}

pub(crate) fn load_holiday_map(db: &Db) -> Result<HashMap<NaiveDate, HolidayKind>, AppError> {
    let mut map = HashMap::new();
    let cur_year = chrono::Local::now().year();
    for year in (cur_year - 1)..=(cur_year + 5) {
        for (date, _) in ph_national_holidays(year) {
            map.insert(date, HolidayKind::National);
        }
    }
    for h in list_holidays(db)? {
        if let Ok(d) = parse_iso_date(&h.date) {
            map.entry(d).or_insert(h.kind);
        }
    }
    Ok(map)
}

pub fn list_pay_overrides(db: &Db) -> Result<Vec<PayDateOverride>, AppError> {
    db.with_conn(|conn| {
        let mut stmt = conn
			.prepare("SELECT scheduled_date, pay_date FROM pay_date_overrides ORDER BY scheduled_date ASC")
			.map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(PayDateOverride {
                    scheduled_date: r.get(0)?,
                    pay_date: r.get(1)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    })
    .map_err(map_err)
}

pub fn set_pay_override(db: &Db, input: SetPayOverrideInput) -> Result<PayDateOverride, AppError> {
    parse_iso_date(&input.scheduled_date).map_err(AppError::bad_request)?;
    parse_iso_date(&input.pay_date).map_err(AppError::bad_request)?;
    let sd = input.scheduled_date.trim().to_string();
    let pd = input.pay_date.trim().to_string();
    db.with_conn(|conn| {
		conn.execute(
			"INSERT INTO pay_date_overrides (scheduled_date, pay_date) VALUES (?1, ?2) ON CONFLICT(scheduled_date) DO UPDATE SET pay_date = excluded.pay_date",
			params![sd, pd],
		)
		.map_err(|e| e.to_string())?;
		conn.execute(
			"UPDATE paydays SET pay_date = ?1 WHERE scheduled_date = ?2 AND is_closed = 0",
			params![pd, sd],
		)
		.map_err(|e| e.to_string())?;
		Ok(())
	})
	.map_err(map_err)?;
    Ok(PayDateOverride {
        scheduled_date: sd,
        pay_date: pd,
    })
}

pub fn clear_pay_override(db: &Db, scheduled_date: &str) -> Result<(), AppError> {
    let sched = parse_iso_date(scheduled_date).map_err(AppError::bad_request)?;
    let settings = get_settings(db)?;
    let holidays_map = load_holiday_map(db)?;
    let mut overrides_map = load_override_map(db)?;
    overrides_map.remove(&sched);
    let recomputed = shift_pay_date(sched, &settings.pay_rule, &holidays_map, &overrides_map)
        .format("%Y-%m-%d")
        .to_string();

    db.with_conn(|conn| {
        conn.execute(
            "DELETE FROM pay_date_overrides WHERE scheduled_date = ?1",
            [scheduled_date.trim()],
        )
        .map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE paydays SET pay_date = ?1 WHERE scheduled_date = ?2 AND is_closed = 0",
            params![recomputed, scheduled_date.trim()],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .map_err(map_err)
}

pub(crate) fn load_override_map(db: &Db) -> Result<HashMap<NaiveDate, NaiveDate>, AppError> {
    db.with_conn(|conn| {
        let mut stmt = conn
            .prepare("SELECT scheduled_date, pay_date FROM pay_date_overrides")
            .map_err(|e| e.to_string())?;
        let mut map = HashMap::new();
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (s, p) = row.map_err(|e| e.to_string())?;
            if let (Ok(sd), Ok(pd)) = (parse_iso_date(&s), parse_iso_date(&p)) {
                map.insert(sd, pd);
            }
        }
        Ok(map)
    })
    .map_err(map_err)
}
