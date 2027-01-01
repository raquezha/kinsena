use crate::{
    HistoryRow, HistoryTab, InsightGroup, State, format_money, format_short_money, icons, theme,
    KinsenaTheme,
};
use rune::tok::motion;
use rune::{El, col, el, row, text};
use std::collections::BTreeMap;

fn row_free(row: &HistoryRow, live: Option<&crate::api::HistoryPaydayRow>, is_live: bool) -> Option<i64> {
    if is_live {
        live.and_then(|payday| payday.free)
    } else {
        Some(row.money_in_cents - row.routed_cents)
    }
}

pub(crate) fn view_history(s: &State, t: &KinsenaTheme) -> El {
    let tab_btn = |key: &'static str, label: &'static str, target: HistoryTab| {
        let active = s.history.tab == target;
        row()
            .key(key)
            .px(16.0)
            .h(30.0)
            .items_center()
            .radius(15.0)
            .fill(if active { t.accent } else { theme::transparent() })
            .focusable(true)
            .motion(motion::SNAPPY)
            .on_press(move |s: &mut State| s.history.tab = target)
            .child(text(label).font(theme::CHIP_LABEL).color(if active { t.accent_ink } else { t.ink_secondary }))
    };

    let tab_bar = row()
        .px(4.0)
        .py(4.0)
        .gap(2.0)
        .radius(19.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(tab_btn("history-tab-overview", "Overview", HistoryTab::Overview))
        .child(tab_btn("history-tab-insights", "Insights", HistoryTab::Insights));

    let year_pill = |key: String, label: String, year: Option<u16>| {
        let active = s.history.year == year;
        row()
            .key(key)
            .px(12.0)
            .h(28.0)
            .items_center()
            .radius(14.0)
            .fill(if active { t.accent } else { t.surface })
            .border(if active { 0.0 } else { 1.0 }, t.line)
            .focusable(true)
            .on_press(move |s: &mut State| s.select_history_year(year))
            .child(text(label).font(theme::CHIP_LABEL).color(if active { t.accent_ink } else { t.ink_secondary }))
    };

    let mut years: Vec<u16> = if s.mode == crate::Mode::Live {
        s.history.summary
            .as_ref()
            .filter(|hs| !hs.available_years.is_empty())
            .map(|hs| hs.available_years.iter().filter_map(|&y| u16::try_from(y).ok()).collect())
            .unwrap_or_else(|| s.history.rows.iter().map(|h| h.year).collect())
    } else {
        s.history.rows.iter().map(|h| h.year).collect()
    };
    years.sort_unstable_by(|a, b| b.cmp(a));
    years.dedup();

    let mut year_bar = row().gap(6.0).child(year_pill("hist-yr-all".into(), "All".into(), None));
    for y in years {
        year_bar = year_bar.child(year_pill(format!("hist-yr-{y}"), y.to_string(), Some(y)));
    }

    let scoped: Vec<&HistoryRow> = s
        .history
        .rows
        .iter()
        .filter(|h| s.history.year.is_none_or(|y| h.year == y))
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

    let active_summary = match s.history.year {
        Some(y) => s.history.summary_by_year.get(&y),
        None => s.history.summary.as_ref(),
    };
    let is_live = s.mode == crate::Mode::Live;
    let live_by_id: BTreeMap<i64, &crate::api::HistoryPaydayRow> = s
        .history
        .summary
        .iter()
        .flat_map(|summary| &summary.paydays)
        .filter(|row| s.history.year.is_none_or(|year| i32::from(year) == row.year))
        .map(|row| (row.id, row))
        .collect();
    let free_for = |row: &HistoryRow| {
        let live = row.id.and_then(|id| live_by_id.get(&id).copied());
        row_free(row, live, is_live)
    };
    let latest_closed = s.history.summary.as_ref().and_then(crate::api::HistorySummary::latest_closed_id);
    let average_free = active_summary.and_then(|summary| summary.average_free)
        .or_else(|| (!is_live).then_some(avg_free));
    let history_currency = active_summary
        .filter(|hs| hs.available_currencies.len() == 1 && hs.unknown_currency_count == 0)
        .map(|hs| hs.available_currencies[0].as_str())
        .unwrap_or(&s.currency);
    let avg_free_label = average_free.map_or_else(|| "Unknown".into(), |free| format_short_money(free, history_currency));
    let total_received_label = match active_summary {
        Some(hs) => match hs.received_total {
            Some(total) => format_money(total, history_currency),
            None if hs.has_mixed_currencies => "Mixed".into(),
            None => "Unconfirmed".into(),
        },
        None if is_live && s.history.loading_year.is_some() => "Loading...".into(),
        None if is_live => "Unavailable".into(),
        None => format_money(total_in, history_currency),
    };
    let finished_label = match active_summary {
        Some(hs) => format!("{}", hs.finished_count),
        None if is_live && s.history.loading_year.is_some() => "...".into(),
        None if is_live => "N/A".into(),
        None => format!("{}", scoped.iter().filter(|h| h.is_closed).count()),
    };
    let free_rate_label = match active_summary {
        Some(hs) => match hs.free_rate_pct {
            Some(pct) => format!("{}%", pct.round() as i64),
            None => "Unknown".into(),
        },
        None if is_live && s.history.loading_year.is_some() => "...".into(),
        None if is_live => "Unavailable".into(),
        None => format!("{free_rate}%"),
    };
    let sum_col = |label: &'static str, value: String| {
        col()
            .grow(1.0)
            .px(16.0)
            .py(11.0)
            .gap(3.0)
            .child(text(label).font(theme::SUMMARY_LABEL).color(t.ink_muted))
            .child(text(value).font(theme::BRAND_WORDMARK).color(t.ink))
    };
    let summary_strip = row()
        .w_full()
        .radius(18.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(sum_col("Total received", total_received_label))
        .child(el().w(1.0).h(54.0).fill(t.line))
        .child(sum_col("Finished", finished_label))
        .child(el().w(1.0).h(54.0).fill(t.line))
        .child(sum_col("Free rate", free_rate_label.clone()));

    let mut page = col()
        .grow(1.0)
        .h_full()
        .px(28.0)
        .py(18.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .items_center()
                .child(text("History").font(theme::PAGE_TITLE).color(t.ink))
                .child(el().grow(1.0))
                .child(tab_bar),
        )
        .child(summary_strip);

    if let Some(hs) = active_summary
        && (hs.has_mixed_currencies || hs.unknown_currency_count > 0)
    {
        let mut parts: Vec<String> = hs
            .currency_totals
            .iter()
            .map(|c| {
                format!(
                    "{} {} ({} paydays)",
                    c.currency,
                    format_money(c.received_total, &c.currency),
                    c.payday_count
                )
            })
            .collect();
        if hs.unknown_currency_count > 0 {
            parts.push(format!("{} unconfirmed", hs.unknown_currency_count));
        }
        let line = if parts.is_empty() {
            "Confirm payday currency to view combined totals.".to_string()
        } else {
            parts.join(" · ")
        };
        page = page.child(
            row()
                .w_full()
                .px(16.0)
                .py(8.0)
                .radius(12.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(text(line).font(theme::ENTRY_META).color(t.ink_muted)),
        );
    }

    if let Some(err) = &s.error {
        page = page.child(super::error_banner(err.clone(), t));
    }

    if let (Some(y), Some(err)) = (s.history.year, s.history.error.as_ref()) {
        page = page.child(
            row()
                .w_full()
                .px(16.0)
                .py(10.0)
                .gap(10.0)
                .items_center()
                .radius(14.0)
                .fill(t.surface)
                .border(1.0, t.danger)
                .child(text(format!("Could not load {y} summary: {err}")).font(theme::ENTRY_META).color(t.danger).grow(1.0))
                .child(
                    row()
                        .key("retry-history-year")
                        .px(12.0)
                        .h(28.0)
                        .items_center()
                        .radius(14.0)
                        .fill(t.subtle)
                        .border(1.0, t.line)
                        .focusable(true)
                        .on_press(move |s: &mut State| s.fetch_history_year_summary(y))
                        .child(text("Retry").font(theme::CHIP_LABEL).color(t.ink)),
                ),
        );
    }

    match s.history.tab {
        HistoryTab::Overview => {
            let mut list = col().w_full().radius(22.0).fill(t.surface).border(1.0, t.line);
            for (idx, h) in scoped.iter().enumerate() {
                if idx > 0 {
                    list = list.child(el().w_full().h(1.0).fill(t.line));
                }
                let free = free_for(h).map_or_else(
                    || "Free amount unknown".into(),
                    |free| format!("{} free", format_short_money(free, history_currency)),
                );
                let selected = s.history.selected_idx == Some(idx);
                list = list.child(
                    row()
                        .key(format!("hist-row-{idx}"))
                        .w_full()
                        .px(20.0)
                        .py(12.0)
                        .items_center()
                        .fill(if selected { t.subtle } else { theme::transparent() })
                        .focusable(true)
                        .on_press(move |s: &mut State| {
                            s.history.selected_idx = if s.history.selected_idx == Some(idx) {
                                None
                            } else {
                                Some(idx)
                            };
                        })
                        .child(
                            col()
                                .grow(1.0)
                                .gap(2.0)
                                .child(text(h.title.clone()).font(theme::ENTRY_NAME).color(t.ink))
                                .child(text(format!("{} · {} · {} checked off", h.year, h.date_label, format_short_money(h.routed_cents, history_currency))).font(theme::ENTRY_META).color(t.ink_muted)),
                        )
                        .child(
                            col()
                                .gap(2.0)
                                .child(text(format_money(h.money_in_cents, history_currency)).font(theme::ENTRY_AMOUNT).color(t.ink))
                                .child(text(free).font(theme::ENTRY_META).color(t.ink_muted)),
                        ),
                );
            }
            page = page
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .child(text("Payday history").font(theme::FORM_LABEL).color(t.ink_muted))
                        .child(el().grow(1.0))
                        .child(year_bar),
                )
                .child(list);

            if let Some(sel_idx) = s.history.selected_idx
                && let Some(h) = scoped.get(sel_idx)
            {
                let free = free_for(h).map_or_else(|| "Unknown".into(), |free| {
                        let money = format_money(free, history_currency);
                        if h.money_in_cents > 0 {
                            let rate = ((free as f64 / h.money_in_cents as f64) * 100.0).round() as i64;
                            format!("{money} ({rate}%)")
                        } else {
                            money
                        }
                    });
                    let mut detail = col()
                        .w(268.0)
                        .h_full()
                        .px(20.0)
                        .py(20.0)
                        .gap(12.0)
                        .radius(22.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .child(
                            row()
                                .w_full()
                                .items_center()
                                .child(
                                    col()
                                        .grow(1.0)
                                        .gap(2.0)
                                        .child(text(h.title.clone()).font(theme::ENTRY_NAME).color(t.ink))
                                        .child(text(format!("{} · {}", h.date_label, h.year)).font(theme::ENTRY_META).color(t.ink_muted)),
                                )
                                .child(
                                    row()
                                        .key("close-hist-sheet")
                                        .size(28.0, 28.0)
                                        .center()
                                        .radius(14.0)
                                        .fill(t.subtle)
                                        .focusable(true)
                                        .label("Close")
                                        .on_press(|s: &mut State| s.history.selected_idx = None)
                                        .child(icons::render(&icons::X, 14.0, t.ink_muted)),
                                ),
                        )
                        .child(el().w_full().h(1.0).fill(t.line))
                        .child(text("Money in").font(theme::SUMMARY_LABEL).color(t.ink_muted))
                        .child(text(format_money(h.money_in_cents, history_currency)).font(theme::PAGE_TITLE).color(t.ink))
                        .child(text("Checked off").font(theme::SUMMARY_LABEL).color(t.ink_muted))
                        .child(text(format_money(h.routed_cents, history_currency)).font(theme::BRAND_WORDMARK).color(t.accent))
                        .child(text("Unallocated").font(theme::SUMMARY_LABEL).color(t.ink_muted))
                        .child(text(free).font(theme::BRAND_WORDMARK).color(t.positive_bar_soft));
                    if let Some(id) = h.id.filter(|id| Some(*id) == latest_closed)
                        && !s.workspace_pending
                        && !s.workspace_needs_refresh
                    {
                        detail = detail.child(
                            row()
                                .key("reopen-payday")
                                .h(44.0)
                                .center()
                                .radius(22.0)
                                .fill(t.accent)
                                .focusable(true)
                                .on_press(move |s: &mut State| s.reopen_payday(id))
                                .child(text("Reopen payday").font(theme::CHIP_LABEL).color(t.accent_ink)),
                        );
                    }
                    return row()
                        .grow(1.0)
                        .h_full()
                        .gap(8.0)
                        .child(page)
                        .child(col().w(280.0).h_full().py(12.0).pr(12.0).child(detail));
            }
        }
        HistoryTab::Insights => {
            let group_pill = |key: &'static str, label: &'static str, g: InsightGroup| {
                let active = s.history.insight_group == g;
                row()
                    .key(key)
                    .px(13.0)
                    .h(28.0)
                    .items_center()
                    .radius(14.0)
                    .fill(if active { t.accent } else { t.surface })
                    .border(if active { 0.0 } else { 1.0 }, t.line)
                    .focusable(true)
                    .on_press(move |s: &mut State| s.history.insight_group = g)
                    .child(text(label).font(theme::CHIP_LABEL).color(if active { t.accent_ink } else { t.ink_secondary }))
            };

            let group_bar = row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(group_pill("ins-grp-trends", "Trends", InsightGroup::Trends))
                .child(group_pill("ins-grp-bills", "Bills", InsightGroup::Bills))
                .child(group_pill("ins-grp-income", "Income", InsightGroup::Income))
                .child(group_pill("ins-grp-goals", "Goals", InsightGroup::Goals))
                .child(group_pill("ins-grp-all", "All", InsightGroup::All))
                .child(el().grow(1.0))
                .child(year_bar);

            page = page.child(group_bar);

            let max_in = scoped.iter().map(|h| h.money_in_cents).max().unwrap_or(1).max(1) as f32;
            let bar_max_h = 92.0_f32;
            let total_bars = scoped.len();
            let label_step = if total_bars > 16 { 6 } else if total_bars > 10 { 3 } else { 1 };
            let mut bars = row().w_full().h(bar_max_h + 6.0).gap(2.0).items_end();
            let mut bar_labels = row().w_full().gap(2.0).items_center();
            for (pos, h) in scoped.iter().rev().enumerate() {
                let total_h = ((h.money_in_cents as f32 / max_in) * bar_max_h).max(10.0);
                let routed_h = ((h.routed_cents as f32 / h.money_in_cents.max(1) as f32) * total_h).max(4.0);
                let free_h = free_for(h).filter(|&free| free > 0)
                    .map_or(0.0, |_| (total_h - routed_h).max(3.0));
                let near_end = pos + 1 < total_bars && (total_bars - 1 - pos) < (label_step / 2).max(2);
                let show_lbl = (pos % label_step == 0 && !near_end) || pos + 1 == total_bars;
                let short_lbl = if show_lbl {
                    h.pay_date.get(5..).unwrap_or(&h.pay_date).to_string()
                } else {
                    String::new()
                };
                bars = bars.child(
                    col()
                        .grow(1.0)
                        .gap(1.0)
                        .child(el().w_full().h(free_h).radius(3.0).fill(t.hover))
                        .child(el().w_full().h(routed_h).radius(3.0).fill(t.accent)),
                );
                bar_labels = bar_labels.child(
                    text(short_lbl)
                        .grow(1.0)
                        .font(rune::tok::TextStyle::new(8.0, 500.0))
                        .color(t.ink_muted),
                );
            }

            let trend_card = col()
                .grow(1.35)
                .px(16.0)
                .py(14.0)
                .gap(10.0)
                .radius(20.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .child(text("Payday trend").font(theme::ENTRY_NAME).color(t.ink))
                        .child(el().grow(1.0))
                        .child(
                            row()
                                .gap(8.0)
                                .items_center()
                                .child(row().gap(4.0).items_center().child(el().size(7.0, 7.0).radius(4.0).fill(t.accent)).child(text("Checked off").font(theme::LEGEND_LABEL).color(t.ink_muted)))
                                .child(row().gap(4.0).items_center().child(el().size(7.0, 7.0).radius(4.0).fill(t.hover)).child(text("Free").font(theme::LEGEND_LABEL).color(t.ink_muted))),
                        ),
                )
                .child(text(format!("Avg {} per payday", format_short_money(avg_in, history_currency))).font(theme::ENTRY_META).color(t.ink_muted))
                .child(bars)
                .child(bar_labels);

            let max_rate_h = 74.0_f32;
            let mut rate_bars = row().w_full().h(max_rate_h + 20.0).gap(2.0).items_end();
            let mut rate_labels = row().w_full().gap(2.0).items_center();
            for (pos, h) in scoped.iter().rev().enumerate() {
                let rate = free_for(h).filter(|_| h.money_in_cents > 0)
                    .map(|free| free as f32 / h.money_in_cents as f32);
                let height = rate.filter(|&rate| rate > 0.0).map_or(0.0, |rate| (rate.min(1.0) * max_rate_h).max(4.0));
                let near_end = pos + 1 < total_bars && (total_bars - 1 - pos) < (label_step / 2).max(2);
                let show_lbl = (pos % label_step == 0 && !near_end) || pos + 1 == total_bars;
                let lbl = if show_lbl {
                    rate.map_or_else(|| "?".into(), |r| format!("{}%", (r * 100.0).round() as i64))
                } else {
                    String::new()
                };
                rate_bars = rate_bars.child(
                    el()
                        .grow(1.0)
                        .h(height)
                        .radius(3.0)
                        .fill(t.positive_bar_soft),
                );
                rate_labels = rate_labels.child(
                    text(lbl)
                        .grow(1.0)
                        .font(rune::tok::TextStyle::new(8.0, 500.0))
                        .color(t.ink_muted),
                );
            }

            let free_card = col()
                .grow(1.0)
                .px(16.0)
                .py(14.0)
                .gap(10.0)
                .radius(20.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(text("Unallocated routing rate").font(theme::ENTRY_NAME).color(t.ink))
                .child(text(format!("{free_rate_label} avg · {avg_free_label} unallocated")).font(theme::ENTRY_META).color(t.ink_muted))
                .child(rate_bars)
                .child(rate_labels);

            let top_pair = row().w_full().gap(12.0).child(trend_card.clone()).child(free_card);

            // Monthly totals directly from authoritative backend summary (no local BTreeMap aggregation in Live mode).
            let mut monthly_rows = col().w_full().gap(8.0);
            if let Some(summary) = active_summary {
                let max_m = summary
                    .monthly_totals
                    .iter()
                    .map(|m| m.received)
                    .max()
                    .unwrap_or(1)
                    .max(1) as f32;
                for m in &summary.monthly_totals {
                    let r_frac = (m.checked_allocations.max(0) as f32 / max_m).clamp(0.0, 1.0);
                    let f_frac = match m.free {
                        Some(free) => (free.max(0) as f32 / max_m).clamp(0.0, 1.0 - r_frac),
                        None => 0.0,
                    };
                    let rem_frac = (1.0 - r_frac - f_frac).max(0.0);
                    let total_lbl = match m.free {
                        Some(_) => format_short_money(m.received, history_currency),
                        None => format!("{} (partial)", format_short_money(m.received, history_currency)),
                    };
                    monthly_rows = monthly_rows.child(
                        row()
                            .w_full()
                            .items_center()
                            .gap(10.0)
                            .child(text(m.label.clone()).font(theme::SMALL_LABEL).color(t.ink_secondary).w(36.0))
                            .child(
                                row()
                                    .grow(1.0)
                                    .gap(2.0)
                                    .items_center()
                                    .child(el().h(10.0).grow(r_frac.max(0.001)).radius(4.0).fill(t.accent))
                                    .child(el().h(10.0).grow(f_frac).radius(4.0).fill(t.hover))
                                    .child(el().h(10.0).grow(rem_frac)),
                            )
                            .child(text(total_lbl).font(theme::LEGEND_VALUE).color(t.ink)),
                    );
                }
            } else {
                // Demo-only fallback (no backend session).
                let mut by_month: BTreeMap<String, (String, i64, i64)> = BTreeMap::new();
                for h in &scoped {
                    let ym = h.pay_date.get(0..7).unwrap_or(&h.pay_date).to_string();
                    let lbl = h
                        .date_label
                        .strip_prefix("Pay date ")
                        .and_then(|d| d.split_whitespace().next())
                        .unwrap_or(&ym)
                        .to_string();
                    let entry = by_month.entry(ym).or_insert((lbl, 0, 0));
                    entry.1 += h.money_in_cents;
                    entry.2 += h.routed_cents;
                }
                let max_m = by_month.values().map(|v| v.1).max().unwrap_or(1).max(1) as f32;
                let multi_year = by_month.keys().map(|ym| ym.get(0..4).unwrap_or("")).collect::<std::collections::BTreeSet<_>>().len() > 1;
                for (ym, (m, m_in, m_routed)) in &by_month {
                    let row_lbl = if multi_year {
                        format!("{m} {}", ym.get(2..4).unwrap_or(""))
                    } else {
                        m.clone()
                    };
                    let r_frac = ((*m_routed).max(0) as f32 / max_m).clamp(0.0, 1.0);
                    let f_frac = ((*m_in - *m_routed).max(0) as f32 / max_m).clamp(0.0, 1.0 - r_frac);
                    let rem_frac = (1.0 - r_frac - f_frac).max(0.0);
                    monthly_rows = monthly_rows.child(
                        row()
                            .w_full()
                            .items_center()
                            .gap(10.0)
                            .child(text(row_lbl).font(theme::SMALL_LABEL).color(t.ink_secondary).w(52.0))
                            .child(
                                row()
                                    .grow(1.0)
                                    .gap(2.0)
                                    .items_center()
                                    .child(el().h(10.0).grow(r_frac.max(0.001)).radius(4.0).fill(t.accent))
                                    .child(el().h(10.0).grow(f_frac).radius(4.0).fill(t.hover))
                                    .child(el().h(10.0).grow(rem_frac)),
                            )
                            .child(text(format_short_money(*m_in, history_currency)).font(theme::LEGEND_VALUE).color(t.ink)),
                    );
                }
            }
            let monthly_card = col()
                .w_full()
                .px(16.0)
                .py(14.0)
                .gap(10.0)
                .radius(20.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(text("Monthly totals").font(theme::ENTRY_NAME).color(t.ink))
                .child(monthly_rows);

            // Variance from average card.
            let mut var_rows = col().w_full().gap(6.0);
            for h in scoped.iter().take(4) {
                let diff = h.money_in_cents - avg_in;
                let sign = if diff >= 0 { "+" } else { "-" };
                var_rows = var_rows.child(
                    row()
                        .w_full()
                        .items_center()
                        .child(text(h.title.clone()).font(theme::SMALL_LABEL).color(t.ink_secondary))
                        .child(el().grow(1.0))
                        .child(
                            text(format!("{sign}{}", format_short_money(diff.abs(), history_currency)))
                                .font(theme::LEGEND_VALUE)
                                .color(if diff >= 0 { t.positive_bar_soft } else { t.danger }),
                        ),
                );
            }
            let variance_card = col()
                .w_full()
                .px(16.0)
                .py(14.0)
                .gap(8.0)
                .radius(20.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(text("Variance vs average").font(theme::ENTRY_NAME).color(t.ink))
                .child(var_rows);

            // Destination ranking from authoritative year-scoped backend summary (never defaults).
            let mut bills_rows = col().w_full().gap(10.0);
            if let Some(summary) = active_summary {
                if summary.destination_ranking.is_empty() {
                    bills_rows = bills_rows.child(
                        text("No routed history yet.")
                            .font(theme::ENTRY_META)
                            .color(t.ink_muted),
                    );
                } else {
                    let max_rank = summary.destination_ranking.iter().map(|d| d.amount).max().unwrap_or(1).max(1) as f32;
                    for d in &summary.destination_ranking {
                        let w = ((d.amount as f32 / max_rank) * 320.0).max(12.0);
                        bills_rows = bills_rows.child(
                            row()
                                .w_full()
                                .items_center()
                                .gap(10.0)
                                .child(icons::item_badge(&d.name, &d.name, None, t))
                                .child(
                                    col()
                                        .grow(1.0)
                                        .gap(4.0)
                                        .child(
                                            row()
                                                .w_full()
                                                .child(text(d.name.clone()).font(theme::ENTRY_NAME).color(t.ink))
                                                .child(el().grow(1.0))
                                                .child(text(format_money(d.amount, history_currency)).font(theme::ENTRY_AMOUNT).color(t.ink)),
                                        )
                                        .child(el().h(6.0).w(w).radius(3.0).fill(t.accent)),
                                ),
                        );
                    }
                }
            } else {
                bills_rows = bills_rows.child(
                    text("Historical ranking unavailable.")
                        .font(theme::ENTRY_META)
                        .color(t.ink_muted),
                );
            }
            let bills_card = col()
                .w_full()
                .px(18.0)
                .py(16.0)
                .gap(12.0)
                .radius(20.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(text("Destination ranking").font(theme::ENTRY_NAME).color(t.ink))
                .child(bills_rows);

            // Income cutoff compare from authoritative year-scoped backend cadence buckets (never title text).
            let (sum_15, cnt_15, sum_30, cnt_30) = if let Some(hs) = active_summary {
                let mut m = (0i64, 0i64, 0i64, 0i64);
                for b in &hs.cutoff_comparison {
                    if b.cadence == "MID_MONTH" {
                        m.0 = b.received_total;
                        m.1 = b.payday_count as i64;
                    } else if b.cadence == "MONTH_END" {
                        m.2 = b.received_total;
                        m.3 = b.payday_count as i64;
                    }
                }
                m
            } else {
                let (mut s15, mut c15, mut s30, mut c30) = (0i64, 0i64, 0i64, 0i64);
                for h in &scoped {
                    if h.title.contains("15") {
                        s15 += h.money_in_cents;
                        c15 += 1;
                    } else {
                        s30 += h.money_in_cents;
                        c30 += 1;
                    }
                }
                (s15, c15, s30, c30)
            };
            let avg_15 = sum_15 / cnt_15.max(1);
            let avg_30 = sum_30 / cnt_30.max(1);
            let income_card = row()
                .w_full()
                .gap(12.0)
                .child(
                    col()
                        .grow(1.0)
                        .px(18.0)
                        .py(16.0)
                        .gap(4.0)
                        .radius(20.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .child(text("15th cutoff avg").font(theme::SUMMARY_LABEL).color(t.ink_muted))
                        .child(text(format_money(avg_15, history_currency)).font(theme::PAGE_TITLE).color(t.ink))
                        .child(text(format!("{cnt_15} paydays")).font(theme::ENTRY_META).color(t.ink_muted)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .px(18.0)
                        .py(16.0)
                        .gap(4.0)
                        .radius(20.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .child(text("30th cutoff avg").font(theme::SUMMARY_LABEL).color(t.ink_muted))
                        .child(text(format_money(avg_30, history_currency)).font(theme::PAGE_TITLE).color(t.ink))
                        .child(text(format!("{cnt_30} paydays")).font(theme::ENTRY_META).color(t.ink_muted)),
                );

            // Goals: installments + balance snapshots.
            let mut goal_rows = col().w_full().gap(12.0);
            for d in &s.defaults {
                if let Some((done, total)) = d.installments {
                    let ratio = (done as f32 / total.max(1) as f32).clamp(0.0, 1.0);
                    goal_rows = goal_rows.child(
                        col()
                            .w_full()
                            .gap(6.0)
                            .child(
                                row()
                                    .w_full()
                                    .items_center()
                                    .child(text(d.name.clone()).font(theme::ENTRY_NAME).color(t.ink))
                                    .child(el().grow(1.0))
                                    .child(text(format!("{done}/{total} paid")).font(theme::ENTRY_META).color(t.ink_muted)),
                            )
                            .child(
                                row()
                                    .w_full()
                                    .h(8.0)
                                    .radius(4.0)
                                    .fill(t.subtle)
                                    .child(el().h(8.0).grow(ratio.max(0.001)).radius(4.0).fill(t.accent))
                                    .child(el().h(8.0).grow((1.0 - ratio).max(0.0))),
                            ),
                    );
                }
                if let Some(bal) = d.balance_cents {
                    goal_rows = goal_rows.child(
                        row()
                            .w_full()
                            .items_center()
                            .child(text(d.name.clone()).font(theme::ENTRY_NAME).color(t.ink))
                            .child(el().grow(1.0))
                            .child(text(format_money(bal, history_currency)).font(theme::ENTRY_AMOUNT).color(t.positive_bar_soft)),
                    );
                }
            }
            let goals_card = col()
                .w_full()
                .px(18.0)
                .py(16.0)
                .gap(12.0)
                .radius(20.0)
                .fill(t.surface)
                .border(1.0, t.line)
                .child(text("Installments & balances").font(theme::ENTRY_NAME).color(t.ink))
                .child(goal_rows);

            match s.history.insight_group {
                InsightGroup::Trends => {
                    page = page.child(top_pair).child(monthly_card).child(variance_card);
                }
                InsightGroup::Bills => {
                    page = page.child(bills_card);
                }
                InsightGroup::Income => {
                    let est_13th = avg_in * 2; // Estimated full monthly salary from semi-monthly average.
                    let bills_ratio = if avg_in > 0 {
                        ((s.planned_cents() as f64 / avg_in as f64) * 100.0).round() as i64
                    } else {
                        0
                    };
                    let health_label = if bills_ratio <= 65 {
                        "Healthy"
                    } else if bills_ratio <= 90 {
                        "Tight"
                    } else {
                        "Overcommitted"
                    };
                    let extra_pair = row()
                        .w_full()
                        .gap(12.0)
                        .child(
                            col()
                                .grow(1.0)
                                .px(18.0)
                                .py(14.0)
                                .gap(4.0)
                                .radius(20.0)
                                .fill(t.surface)
                                .border(1.0, t.line)
                                .child(text("13th month estimate").font(theme::SUMMARY_LABEL).color(t.ink_muted))
                                .child(text(format_money(est_13th, history_currency)).font(theme::BRAND_WORDMARK).color(t.ink))
                                .child(text("Based on semi-monthly avg").font(theme::ENTRY_META).color(t.ink_muted)),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .px(18.0)
                                .py(14.0)
                                .gap(4.0)
                                .radius(20.0)
                                .fill(t.surface)
                                .border(1.0, t.line)
                                .child(text("Salary health").font(theme::SUMMARY_LABEL).color(t.ink_muted))
                                .child(text(format!("{health_label} · {bills_ratio}%")).font(theme::BRAND_WORDMARK).color(if bills_ratio <= 90 { t.positive_bar_soft } else { t.danger }))
                                .child(text("Planned bills vs avg payday").font(theme::ENTRY_META).color(t.ink_muted)),
                        );
                    page = page.child(income_card).child(extra_pair).child(trend_card);
                }
                InsightGroup::Goals => {
                    page = page.child(goals_card);
                }
                InsightGroup::All => {
                    page = page.child(top_pair).child(monthly_card).child(income_card).child(goals_card);
                }
            }
        }
    }

    page
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_history_keeps_unknown_zero_and_negative_free() {
        let state = State::default();
        let demo_row = &state.history.rows[0];
        let mut live: crate::api::HistoryPaydayRow = serde_json::from_value(serde_json::json!({
            "id": 2, "title": "Synthetic", "cadence": "OTHER", "payDate": "2026-01-15",
            "year": 2026, "isClosed": true, "received": 100, "checkedAllocations": 0,
            "actualPaid": 0, "free": null, "isOverAllocated": null, "hasRouting": false,
            "hasMissingDetails": true
        })).unwrap();
        assert_eq!(row_free(demo_row, Some(&live), true), None);
        assert_eq!(row_free(demo_row, None, true), None);
        live.free = Some(0);
        assert_eq!(row_free(demo_row, Some(&live), true), Some(0));
        live.free = Some(-100);
        assert_eq!(row_free(demo_row, Some(&live), true), Some(-100));
        assert_eq!(row_free(demo_row, None, false), Some(demo_row.money_in_cents - demo_row.routed_cents));
    }
}

