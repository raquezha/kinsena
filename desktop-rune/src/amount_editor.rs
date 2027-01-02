//! Dedicated numeric amount editor for Desktop Rune.
//!
//! Mirrors `web/src/lib/amount-expression.ts` and `backend/src/domain/mod.rs`
//! using exact integer centavo math (`i128`) with `+` and `-` expressions.

use crate::{KinsenaTheme, State, format_money, theme};
use rune::{El, col, el, row, text};

pub(crate) const MAX_AMOUNT_CENTS: i64 = 1_000_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AmountEditorTarget {
    BudgetAmount,
    ExpenseAmount,
    ActualBillAmount,
    EditBillAmount,
    IncomeAmount,
    NewItemAmount,
    DefaultTemplateAmount,
    TransferAmount,
    GroupItemAmount(usize),
    GroupCheckoutTotal,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct AmountEditorState {
    pub(crate) open: bool,
    pub(crate) target: Option<AmountEditorTarget>,
    pub(crate) title: String,
    pub(crate) subtitle: String,
    pub(crate) expr: String,
    pub(crate) allow_zero: bool,
    pub(crate) allow_empty: bool,
    pub(crate) error: Option<String>,
}

impl AmountEditorState {
    pub(crate) fn open_for(
        &mut self,
        target: AmountEditorTarget,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        initial: &str,
        allow_zero: bool,
        allow_empty: bool,
    ) {
        self.open = true;
        self.target = Some(target);
        self.title = title.into();
        self.subtitle = subtitle.into();
        self.expr = initial.trim().to_string();
        self.allow_zero = allow_zero;
        self.allow_empty = allow_empty;
        self.error = None;
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
        self.target = None;
        self.error = None;
    }

    pub(crate) fn press(&mut self, token: &str) {
        self.error = None;
        self.expr = append_token(&self.expr, token);
    }
}

pub(crate) fn append_token(current: &str, token: &str) -> String {
    match token {
        "AC" => String::new(),
        "BACK" => {
            let mut s = current.to_string();
            s.pop();
            s
        }
        "+" | "-" => {
            let trimmed = current.trim_end();
            if trimmed.is_empty() {
                return String::new();
            }
            if trimmed.ends_with('+') || trimmed.ends_with('-') || trimmed.ends_with('−') {
                let mut chars = trimmed.chars();
                chars.next_back();
                let base = chars.as_str().trim_end();
                return format!("{base} {token} ");
            }
            if trimmed.ends_with('.') {
                return format!("{trimmed}0 {token} ");
            }
            format!("{trimmed} {token} ")
        }
        "." => {
            let active = active_term(current);
            if active.contains('.') {
                current.to_string()
            } else if active.is_empty() {
                format!("{current}0.")
            } else {
                format!("{current}.")
            }
        }
        "00" => {
            let active = active_term(current);
            if active.is_empty() || active == "0" {
                return current.to_string();
            }
            if let Some(dot) = active.find('.') {
                let decimals = active.len() - dot - 1;
                if decimals >= 2 {
                    return current.to_string();
                }
                if decimals == 1 {
                    return format!("{current}0");
                }
            }
            format!("{current}00")
        }
        d if d.len() == 1 && d.as_bytes()[0].is_ascii_digit() => {
            let active = active_term(current);
            if let Some(dot) = active.find('.')
                && active.len() - dot - 1 >= 2
            {
                return current.to_string();
            }
            if active == "0" {
                let mut s = current.to_string();
                s.pop();
                s.push_str(d);
                return s;
            }
            format!("{current}{d}")
        }
        _ => current.to_string(),
    }
}

fn active_term(current: &str) -> &str {
    let last_op = current
        .rfind(['+', '-', '−'])
        .map(|idx| {
            let ch_len = current[idx..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
            idx + ch_len
        })
        .unwrap_or(0);
    current[last_op..].trim_start()
}

pub(crate) fn eval_expression(
    raw: &str,
    allow_zero: bool,
    allow_empty: bool,
) -> Result<Option<i64>, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        if allow_empty {
            return Ok(None);
        }
        return Err("Enter an amount.");
    }
    if trimmed.len() > 256 {
        return Err("Amount is too long.");
    }

    let normalized = trimmed.replace('−', "-");
    let mut terms: Vec<(i128, i128, usize)> = Vec::new();
    let mut start = 0usize;
    let mut sign = 1_i128;

    let mut parse_part = |part_sign: i128, slice: &str| -> Result<(), &'static str> {
        let s = slice.trim();
        if s.is_empty() {
            return Err("Finish the expression.");
        }
        let (whole_raw, frac) = match s.split_once('.') {
            Some((w, f)) => {
                if f.is_empty() || !f.chars().all(|c| c.is_ascii_digit()) {
                    return Err("Enter digits after the decimal point.");
                }
                (w, f)
            }
            None => (s, ""),
        };
        if whole_raw.is_empty() {
            return Err("Enter a valid number.");
        }
        let clean_whole: String = whole_raw.chars().filter(|&c| c != ',').collect();
        if clean_whole.is_empty() || !clean_whole.chars().all(|c| c.is_ascii_digit()) {
            return Err("Enter a valid number.");
        }
        let combined = format!("{clean_whole}{frac}");
        let digits = combined.parse::<i128>().map_err(|_| "Amount is too large.")?;
        terms.push((part_sign, digits, frac.len()));
        Ok(())
    };

    for (i, ch) in normalized.char_indices() {
        if ch == '+' || ch == '-' {
            let slice = normalized[start..i].trim();
            if !slice.is_empty() || i > 0 {
                parse_part(sign, slice)?;
            }
            sign = if ch == '-' { -1 } else { 1 };
            start = i + ch.len_utf8();
        }
    }
    parse_part(sign, &normalized[start..])?;

    let max_scale = terms.iter().map(|t| t.2).max().unwrap_or(2).max(2);
    let mut total = 0_i128;
    for (s, digits, scale) in terms {
        let factor = 10_i128
            .checked_pow((max_scale - scale) as u32)
            .ok_or("Amount is too large.")?;
        let scaled = digits.checked_mul(factor).ok_or("Amount is too large.")?;
        total = total.checked_add(s * scaled).ok_or("Amount is too large.")?;
    }

    let divisor = 10_i128
        .checked_pow((max_scale - 2) as u32)
        .ok_or("Amount is too large.")?;
    let neg = total < 0;
    let abs_total = total.unsigned_abs();
    let abs_div = divisor as u128;
    let rem = abs_total % abs_div;
    let round_up = abs_div > 1 && rem * 2 >= abs_div;
    let abs_cents = abs_total / abs_div + if round_up { 1 } else { 0 };
    if abs_cents > MAX_AMOUNT_CENTS as u128 {
        return Err("Amount is too large.");
    }
    if neg {
        return Err("Amount cannot be negative.");
    }
    let cents = abs_cents as i64;
    if cents == 0 && !allow_zero {
        return Err("Amount must be greater than zero.");
    }
    Ok(Some(cents))
}

/// Tap-to-edit monetary field button that opens the dedicated Amount Editor.
pub(crate) fn amount_button(
    key: &'static str,
    value_text: &str,
    currency: &str,
    placeholder: &str,
    t: &KinsenaTheme,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let trimmed = value_text.trim();
    let (label, label_color) = if trimmed.is_empty() {
        (placeholder.to_string(), t.ink_muted)
    } else if let Ok(Some(cents)) = eval_expression(trimmed, true, true) {
        (format_money(cents, currency), t.ink)
    } else {
        (format!("{currency} {trimmed}"), t.ink)
    };
    row()
        .key(key)
        .w_full()
        .h(40.0)
        .px(12.0)
        .items_center()
        .radius(12.0)
        .fill(t.subtle)
        .border(1.0, t.line)
        .focusable(true)
        .on_press(on_press)
        .child(text(label).font(theme::ENTRY_AMOUNT).color(label_color))
        .child(el().grow(1.0))
        .child(text("EDIT").font(theme::SMALL_LABEL).color(t.ink_muted))
}

/// Renders the dedicated 4x4 numeric keypad overlay when `s.amount_editor.open` is true.
pub(crate) fn view_amount_editor(s: &State, t: &KinsenaTheme) -> El {
    let ed = &s.amount_editor;
    let cur = &s.currency;
    let evaluated = eval_expression(&ed.expr, ed.allow_zero, ed.allow_empty);
    let preview = match evaluated {
        Ok(Some(cents)) => format_money(cents, cur),
        Ok(None) => format_money(0, cur),
        Err(_) if ed.expr.trim().is_empty() => format_money(0, cur),
        Err(_) => ed.expr.trim().to_string(),
    };
    let confirm_label = match evaluated {
        Ok(Some(cents)) => format!("Confirm {}", format_money(cents, cur)),
        Ok(None) => "Clear amount".to_string(),
        Err(_) => "Confirm".to_string(),
    };

    let rows: [&[(&str, &str, bool)]; 4] = [
        &[("1", "1", false), ("2", "2", false), ("3", "3", false), ("+", "+", true)],
        &[("4", "4", false), ("5", "5", false), ("6", "6", false), ("-", "−", true)],
        &[("7", "7", false), ("8", "8", false), ("9", "9", false), ("BACK", "⌫", true)],
        &[(".", ".", false), ("0", "0", false), ("00", "00", false), ("AC", "AC", true)],
    ];

    let mut keypad = col().w_full().gap(8.0);
    for (r_idx, r) in rows.iter().enumerate() {
        let mut r_el = row().w_full().gap(8.0);
        for &(tok, lbl, is_util) in *r {
            let tok_owned = tok.to_string();
            r_el = r_el.child(
                row()
                    .key(format!("amt-key-{r_idx}-{tok}"))
                    .grow(1.0)
                    .h(48.0)
                    .center()
                    .radius(12.0)
                    .fill(if is_util { t.subtle } else { t.surface })
                    .border(1.0, t.line)
                    .focusable(true)
                    .on_press(move |s: &mut State| s.amount_editor.press(&tok_owned))
                    .child(text(lbl).font(theme::ENTRY_NAME).color(t.ink)),
            );
        }
        keypad = keypad.child(r_el);
    }

    let sub_line = if ed.expr.contains('+') || ed.expr.contains('-') || ed.expr.contains('−') {
        ed.expr.trim().to_string()
    } else if !ed.subtitle.is_empty() {
        ed.subtitle.clone()
    } else {
        "Use + or − to calculate".to_string()
    };

    let mut card = col()
        .w(360.0)
        .px(20.0)
        .py(20.0)
        .gap(12.0)
        .radius(22.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(
            col()
                .w_full()
                .gap(2.0)
                .child(text(ed.title.clone()).font(theme::PAGE_TITLE).color(t.ink))
                .child(text(ed.subtitle.clone()).font(theme::ENTRY_META).color(t.ink_muted)),
        )
        .child(
            col()
                .w_full()
                .py(18.0)
                .px(16.0)
                .gap(4.0)
                .items_center()
                .radius(16.0)
                .fill(t.canvas)
                .border(1.0, t.line)
                .child(text(cur.clone()).font(theme::SUMMARY_LABEL).color(t.ink_muted))
                .child(text(preview).font(theme::SUMMARY_WHOLE).color(t.ink))
                .child(text(sub_line).font(theme::ENTRY_META).color(t.ink_muted)),
        );

    if let Some(err) = &ed.error {
        card = card.child(text(err.clone()).font(theme::ENTRY_META).color(t.danger));
    }

    card = card
        .child(keypad)
        .child(
            row()
                .key("amt-editor-confirm")
                .w_full()
                .h(44.0)
                .center()
                .radius(999.0)
                .fill(t.accent)
                .focusable(true)
                .on_press(|s: &mut State| s.confirm_amount_editor())
                .child(text(confirm_label).font(theme::CHIP_LABEL).color(t.accent_ink)),
        )
        .child(
            row()
                .key("amt-editor-cancel")
                .w_full()
                .h(36.0)
                .center()
                .radius(999.0)
                .focusable(true)
                .on_press(|s: &mut State| s.amount_editor.close())
                .child(text("Cancel").font(theme::ENTRY_META).color(t.ink_muted)),
        );

    // Centered modal backdrop
    col()
        .key("amt-editor-backdrop")
        .w_full()
        .h_full()
        .center()
        .fill(t.canvas)
        .child(card)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_expressions_exactly() {
        assert_eq!(eval_expression("420", false, false), Ok(Some(42_000)));
        assert_eq!(eval_expression("300 + 120", false, false), Ok(Some(42_000)));
        assert_eq!(eval_expression("500 - 80", false, false), Ok(Some(42_000)));
        assert_eq!(eval_expression("0.10 + 0.20", false, false), Ok(Some(30)));
        assert_eq!(eval_expression("0.005", false, false), Ok(Some(1)));
        assert!(eval_expression("10 - 20", false, false).is_err());
        assert!(eval_expression("0", false, false).is_err());
        assert_eq!(eval_expression("0", true, false), Ok(Some(0)));
        assert_eq!(eval_expression("", false, true), Ok(None));
    }

    #[test]
    fn keypad_tokens_guard_decimals_and_operators() {
        let mut expr = String::new();
        for tok in ["3", "0", "0", "+", "-", "+", "1", "2", "0", ".", ".", "5", "0", "9"] {
            expr = append_token(&expr, tok);
        }
        assert_eq!(expr, "300 + 120.50");
        expr = append_token(&expr, "BACK");
        assert_eq!(expr, "300 + 120.5");
        expr = append_token(&expr, "AC");
        assert_eq!(expr, "");
    }
}
