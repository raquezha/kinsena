use crate::{api, format_money, icons, theme, CalendarListMode, HistoryRow, KinsenaTheme, State};
use crate::views::pill_action;
use rune::{El, col, el, row, text};

pub(crate) fn days_in_month(year: i32, month: u32) -> u8 {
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

/// Sakamoto's algorithm: 0 = Sun, 1 = Mon, ..., 6 = Sat.
fn weekday_of(year: i32, month: u32, day: u32) -> u32 {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if month < 3 { year - 1 } else { year };
    let m = month as usize;
    ((y + y / 4 - y / 100 + y / 400 + T[m - 1] + day as i32).rem_euclid(7)) as u32
}

fn weekday_short(wd: u32) -> &'static str {
    match wd {
        0 => "Sun",
        1 => "Mon",
        2 => "Tue",
        3 => "Wed",
        4 => "Thu",
        5 => "Fri",
        _ => "Sat",
    }
}

struct CalSlot {
    month_num: u32,
    sched_day: u8,
    pay_year: i32,
    pay_month: u32,
    pay_day: u8,
    weekday: u32,
    shifted: bool,
    reason: Option<String>,
}

fn shift_prev_working_day(
    year: i32,
    month: u32,
    day: u8,
    holidays: &[api::Holiday],
) -> (i32, u32, u8, u32, bool, Option<String>) {
    const MONTHS_SHORT: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let orig_wd = weekday_of(year, month, day as u32);
    let mut y = year;
    let mut m = month;
    let mut d = day as i32;
    let mut hit_weekend = false;
    let mut holiday_names: Vec<String> = Vec::new();

    for _ in 0..366 {
        let wd = weekday_of(y, m, d as u32);
        let iso = format!("{y:04}-{m:02}-{d:02}");
        let hol = holidays.iter().find(|h| h.date == iso);
        let is_weekend = wd == 0 || wd == 6;
        if !is_weekend && hol.is_none() {
            break;
        }
        if is_weekend {
            hit_weekend = true;
        }
        if let Some(h) = hol {
            if !holiday_names.contains(&h.name) {
                holiday_names.push(h.name.clone());
            }
        }
        d -= 1;
        if d < 1 {
            if m == 1 {
                y -= 1;
                m = 12;
            } else {
                m -= 1;
            }
            d = days_in_month(y, m) as i32;
        }
    }

    let new_wd = weekday_of(y, m, d as u32);
    if y == year && m == month && d == day as i32 {
        return (year, month, day, orig_wd, false, None);
    }
    let mut causes: Vec<String> = Vec::new();
    if hit_weekend {
        causes.push("weekend".to_string());
    }
    causes.extend(holiday_names);
    let cause_text = if causes.is_empty() {
        "non-working day".to_string()
    } else {
        causes.join(", ")
    };
    let reason = format!(
        "Moved from {} {} {} ({})",
        weekday_short(orig_wd),
        MONTHS_SHORT[(month - 1) as usize],
        day,
        cause_text
    );
    (y, m, d as u8, new_wd, true, Some(reason))
}

fn build_year_slots(year: i32, d1: u8, d2: u8, holidays: &[api::Holiday]) -> Vec<CalSlot> {
    let mut out = Vec::with_capacity(24);
    for m in 1..=12u32 {
        let max_d = days_in_month(year, m);
        let first = d1.min(max_d);
        let second = d2.min(max_d);
        let mut days = vec![first];
        if second != first {
            days.push(second);
        }
        days.sort_unstable();
        for sched_d in days {
            let (py, pm, pd, wd, shifted, reason) = shift_prev_working_day(year, m, sched_d, holidays);
            out.push(CalSlot {
                month_num: m,
                sched_day: sched_d,
                pay_year: py,
                pay_month: pm,
                pay_day: pd,
                weekday: wd,
                shifted,
                reason,
            });
        }
    }
    out
}

fn day_ordinal(iso: &str) -> Option<i32> {
    let mut parts = iso.get(0..10)?.split('-');
    let y: i32 = parts.next()?.parse().ok()?;
    let m: i32 = parts.next()?.parse().ok()?;
    let d: i32 = parts.next()?.parse().ok()?;
    let (y, m) = if m <= 2 { (y - 1, m + 12) } else { (y, m) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m - 3) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146097 + doe - 719468)
}

fn find_history_for_slot<'a>(
    history: &'a [HistoryRow],
    pay_iso: &str,
    sched_iso: &str,
) -> Option<&'a HistoryRow> {
    if let Some(exact) = history.iter().find(|h| h.pay_date == pay_iso || h.pay_date == sched_iso) {
        return Some(exact);
    }
    let target = day_ordinal(sched_iso)?;
    history
        .iter()
        .filter_map(|h| {
            let ord = day_ordinal(&h.pay_date)?;
            let dist = (ord - target).abs();
            if dist <= 3 { Some((dist, h)) } else { None }
        })
        .min_by_key(|(dist, _)| *dist)
        .map(|(_, h)| h)
}

fn payday_summary_line(row: &HistoryRow, currency: &str) -> String {
    if row.routed_cents > 0 {
        let mut s = format!("Checked off {}", format_money(row.routed_cents, currency));
        if row.money_in_cents > row.routed_cents {
            s.push_str(&format!(
                " · {} left",
                format_money(row.money_in_cents - row.routed_cents, currency)
            ));
        }
        s
    } else if row.money_in_cents > 0 {
        format!("{} in", format_money(row.money_in_cents, currency))
    } else {
        "Finished payday".to_string()
    }
}

pub(crate) fn view_calendar(s: &State, t: &KinsenaTheme) -> El {
    const MONTHS_FULL: [&str; 12] = [
        "January", "February", "March", "April", "May", "June",
        "July", "August", "September", "October", "November", "December",
    ];
    const MONTHS_SHORT: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun",
        "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];

    let today = api::today_iso();
    let cur_year: i32 = today.get(0..4).and_then(|v| v.parse().ok()).unwrap_or(2026);
    let cur_month: u32 = today.get(5..7).and_then(|v| v.parse().ok()).unwrap_or(1);
    let cur_day: u8 = today.get(8..10).and_then(|v| v.parse().ok()).unwrap_or(1);

    let slots = build_year_slots(s.calendar_year, s.first_payday_day, s.second_payday_day, &s.holidays);
    let shifted_count = slots.iter().filter(|sl| sl.shifted).count();
    let total_paydays = slots.len();

    let warning = t.warning;
    let warning_soft = t.warning_soft;
    let hol_future = t.info;
    let hol_future_soft = rune::Color::srgba_u8(96, 165, 250, 40);
    let hol_today = t.danger;
    let hol_today_soft = t.danger_soft;
    let hol_past = t.ink_muted;
    let hol_past_soft = t.subtle;

    let stat_btn = |key_id: &'static str,
                    dot: rune::Color,
                    label: &'static str,
                    value: String,
                    mode: CalendarListMode| {
        let active = s.calendar_list_mode == mode;
        col()
            .key(key_id)
            .grow(1.0)
            .px(16.0)
            .py(12.0)
            .gap(4.0)
            .focusable(true)
            .label(format!("View {label} list"))
            .on_press(move |s: &mut State| {
                if s.calendar_list_mode == mode {
                    s.calendar_list_mode = CalendarListMode::None;
                } else {
                    s.calendar_list_mode = mode;
                    s.calendar_selected_iso = None;
                }
            })
            .child(
                row()
                    .w_full()
                    .items_center()
                    .gap(6.0)
                    .child(el().size(7.0, 7.0).radius(4.0).fill(dot))
                    .child(text(label).font(theme::SUMMARY_LABEL).color(t.ink_muted))
                    .child(el().grow(1.0))
                    .child(
                        text(if active { "Hide" } else { "View list" })
                            .font(rune::tok::TextStyle::new(10.0, 500.0))
                            .color(if active { t.ink } else { t.ink_muted }),
                    ),
            )
            .child(text(value).font(theme::PAGE_TITLE).color(t.ink))
    };

    let mut timeline = row().w_full().gap(4.0).items_center();
    for sl in &slots {
        let is_past = (sl.pay_year, sl.pay_month, sl.pay_day) < (cur_year, cur_month, cur_day);
        let is_current = sl.pay_year == cur_year && sl.pay_month == cur_month && !is_past;
        let bar_color = if is_past {
            t.positive_bar_soft
        } else if is_current {
            t.accent
        } else if sl.shifted {
            warning
        } else {
            t.hover
        };
        timeline = timeline.child(el().grow(1.0).h(8.0).radius(4.0).fill(bar_color));
    }

    let summary_card = col()
        .w_full()
        .radius(20.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(
            row()
                .w_full()
                .child(stat_btn(
                    "cal-paydays-btn",
                    t.positive_bar_soft,
                    "Paydays",
                    total_paydays.to_string(),
                    CalendarListMode::Paydays,
                ))
                .child(el().w(1.0).h(62.0).fill(t.line))
                .child(stat_btn(
                    "cal-shifted-btn",
                    warning,
                    "Shifted",
                    shifted_count.to_string(),
                    CalendarListMode::Shifted,
                ))
                .child(el().w(1.0).h(62.0).fill(t.line))
                .child(stat_btn(
                    "cal-holidays-btn",
                    hol_future,
                    "Holidays",
                    s.holidays
                        .iter()
                        .filter(|h| h.date.starts_with(&format!("{}-", s.calendar_year)))
                        .count()
                        .to_string(),
                    CalendarListMode::Holidays,
                )),
        )
        .child(el().w_full().h(1.0).fill(t.line))
        .child(row().w_full().px(16.0).py(10.0).child(timeline));

    let mut grid = col().w_full().gap(10.0);
    for quad in (1..=12u32).collect::<Vec<u32>>().chunks(4) {
        let mut r = row().w_full().gap(10.0);
        for &m in quad {
            let is_current_month = s.calendar_year == cur_year && m == cur_month;
            let first_wd = weekday_of(s.calendar_year, m, 1) as usize;
            let max_d = days_in_month(s.calendar_year, m) as usize;
            let total_cells = ((first_wd + max_d) + 6) / 7 * 7;

            let mut wd_row = row().w_full();
            for (idx, lbl) in ["S", "M", "T", "W", "T", "F", "S"].iter().enumerate() {
                wd_row = wd_row.child(
                    row().grow(1.0).h(15.0).center().child(
                        text(*lbl)
                            .font(rune::tok::TextStyle::new(9.0, 600.0))
                            .color(if idx == 0 || idx == 6 { t.ink_muted } else { t.ink_secondary }),
                    ),
                );
            }

            let mut month_grid = col().w_full().px(8.0).py(6.0).gap(1.0).child(wd_row);
            for week in (0..total_cells).collect::<Vec<usize>>().chunks(7) {
                let mut wk_row = row().w_full();
                for &cell_idx in week {
                    if cell_idx < first_wd || cell_idx >= first_wd + max_d {
                        wk_row = wk_row.child(row().grow(1.0).h(22.0));
                        continue;
                    }
                    let day = (cell_idx - first_wd + 1) as u8;
                    let iso = format!("{:04}-{m:02}-{day:02}", s.calendar_year);
                    let slot = slots
                        .iter()
                        .find(|sl| sl.pay_year == s.calendar_year && sl.pay_month == m && sl.pay_day == day);
                    let day_hol = s.holidays.iter().find(|h| h.date == iso);
                    let is_holiday = day_hol.is_some();
                    let is_today = s.calendar_year == cur_year && m == cur_month && day == cur_day;
                    let is_past_day = (s.calendar_year, m, day) < (cur_year, cur_month, cur_day);
                    let is_selected = s.calendar_selected_iso.as_deref() == Some(iso.as_str());
                    let is_weekend = cell_idx % 7 == 0 || cell_idx % 7 == 6;

                    let (fill_col, ink_col) = if let Some(sl) = slot {
                        if sl.shifted {
                            (warning_soft, warning)
                        } else {
                            (t.positive_bar_soft, t.ink)
                        }
                    } else if is_holiday {
                        if is_today {
                            (hol_today_soft, hol_today)
                        } else if is_past_day {
                            (hol_past_soft, hol_past)
                        } else {
                            (hol_future_soft, hol_future)
                        }
                    } else {
                        (
                            rune::Color::srgba_u8(0, 0, 0, 0),
                            if is_weekend { t.ink_muted } else { t.ink_secondary },
                        )
                    };

                    let mut pill = row()
                        .size(20.0, 20.0)
                        .center()
                        .radius(10.0)
                        .fill(fill_col)
                        .child(
                            text(day.to_string())
                                .font(rune::tok::TextStyle::new(
                                    9.5,
                                    if slot.is_some() || is_holiday || is_today { 700.0 } else { 400.0 },
                                ))
                                .color(ink_col),
                        );
                    if is_selected {
                        pill = pill.border(1.5, t.accent);
                    } else if is_today && is_holiday {
                        pill = pill.border(1.5, hol_today);
                    } else if is_today {
                        pill = pill.border(1.5, t.ink);
                    } else if slot.is_some() && is_holiday {
                        pill = pill.border(1.5, if is_past_day { hol_past } else { hol_future });
                    }

                    let interactive = slot.is_some() || is_holiday;
                    let mut cell = col()
                        .grow(1.0)
                        .h(22.0)
                        .items_center()
                        .justify_center()
                        .child(pill);
                    if interactive {
                        let iso_click = iso.clone();
                        cell = cell
                            .key(format!("cal-day-{iso}"))
                            .focusable(true)
                            .label(format!("View {iso}"))
                            .on_press(move |s: &mut State| {
                                s.calendar_list_mode = CalendarListMode::None;
                                if s.calendar_selected_iso.as_deref() == Some(iso_click.as_str()) {
                                    s.calendar_selected_iso = None;
                                } else {
                                    s.calendar_selected_iso = Some(iso_click.clone());
                                }
                            });
                    }
                    wk_row = wk_row.child(cell);
                }
                month_grid = month_grid.child(wk_row);
            }

            let card = col()
                .grow(1.0)
                .radius(16.0)
                .fill(t.surface)
                .border(
                    if is_current_month { 1.5 } else { 1.0 },
                    if is_current_month { t.accent } else { t.line },
                )
                .child(
                    row()
                        .w_full()
                        .px(12.0)
                        .py(6.0)
                        .items_center()
                        .child(text(MONTHS_FULL[(m - 1) as usize]).font(theme::SMALL_LABEL).color(t.ink))
                        .child(el().grow(1.0))
                        .child(if is_current_month {
                            row()
                                .px(7.0)
                                .py(2.0)
                                .radius(999.0)
                                .fill(t.accent)
                                .child(text("Now").font(rune::tok::TextStyle::new(9.5, 600.0)).color(t.accent_ink))
                        } else {
                            el()
                        }),
                )
                .child(el().w_full().h(1.0).fill(t.line))
                .child(month_grid);
            r = r.child(card);
        }
        grid = grid.child(r);
    }

    let sheet_open = s.calendar_list_mode != CalendarListMode::None || s.calendar_selected_iso.is_some();

    let sheet_panel: Option<El> = match s.calendar_list_mode {
        CalendarListMode::Holidays => {
            let year_prefix = format!("{}-", s.calendar_year);
            let year_holidays: Vec<&api::Holiday> = s
                .holidays
                .iter()
                .filter(|h| h.date.starts_with(&year_prefix))
                .collect();
            let mut card = col().w_full().radius(14.0).border(1.0, t.line);
            if year_holidays.is_empty() {
                card = card.child(
                    col()
                        .w_full()
                        .px(16.0)
                        .py(24.0)
                        .items_center()
                        .gap(4.0)
                        .child(text(format!("No holidays for {}", s.calendar_year)).font(theme::ENTRY_NAME).color(t.ink))
                        .child(text("Add local holidays in Settings.").font(theme::ENTRY_META).color(t.ink_muted)),
                );
            } else {
                for (i, h) in year_holidays.iter().enumerate() {
                    if i > 0 {
                        card = card.child(el().w_full().h(1.0).fill(t.line));
                    }
                    let kind_label = if h.kind == "NATIONAL" { "National" } else { "Local" };
                    let dot_col = if h.date == today {
                        hol_today
                    } else if h.date < today {
                        hol_past
                    } else {
                        hol_future
                    };
                    let date_short = match (
                        h.date.get(5..7).and_then(|v| v.parse::<usize>().ok()),
                        h.date.get(8..10).and_then(|v| v.parse::<u32>().ok()),
                    ) {
                        (Some(m), Some(d)) if (1..=12).contains(&m) => {
                            format!("{} {d}", MONTHS_SHORT[m - 1])
                        }
                        _ => h.date.clone(),
                    };
                    card = card.child(
                        row()
                            .w_full()
                            .px(14.0)
                            .py(11.0)
                            .items_center()
                            .gap(10.0)
                            .child(el().size(7.0, 7.0).radius(4.0).fill(dot_col))
                            .child(
                                col()
                                    .grow(1.0)
                                    .gap(1.0)
                                    .child(text(h.name.clone()).font(theme::ENTRY_NAME).color(t.ink))
                                    .child(text(kind_label).font(theme::ENTRY_META).color(t.ink_muted)),
                            )
                            .child(text(date_short).font(theme::ENTRY_META).color(t.ink_secondary)),
                    );
                }
            }
            let list = col()
                .w_full()
                .grow(1.0)
                .px(16.0)
                .py(16.0)
                .scroll(rune::ScrollSpec { stick_bottom: false })
                .child(card);
            Some(
                col()
                    .key("cal-holidays-sheet")
                    .w_full()
                    .h_full()
                    .radius(22.0)
                    .fill(t.surface)
                    .border(1.0, t.line)
                    .child(
                        row()
                            .w_full()
                            .px(16.0)
                            .py(14.0)
                            .items_center()
                            .gap(10.0)
                            .child(
                                col()
                                    .grow(1.0)
                                    .gap(1.0)
                                    .child(text(format!("Holidays in {}", s.calendar_year)).font(theme::SMALL_LABEL).color(t.ink))
                                    .child(
                                        text(format!(
                                            "{} {} scheduled",
                                            year_holidays.len(),
                                            if year_holidays.len() == 1 { "holiday" } else { "holidays" }
                                        ))
                                        .font(theme::ENTRY_META)
                                        .color(t.ink_muted),
                                    ),
                            )
                            .child(
                                row()
                                    .key("cal-close-sheet")
                                    .size(28.0, 28.0)
                                    .center()
                                    .radius(14.0)
                                    .fill(t.subtle)
                                    .focusable(true)
                                    .label("Close")
                                    .on_press(|s: &mut State| {
                                        s.calendar_list_mode = CalendarListMode::None;
                                        s.calendar_selected_iso = None;
                                    })
                                    .child(icons::render(&icons::X, 14.0, t.ink_muted)),
                            ),
                    )
                    .child(el().w_full().h(1.0).fill(t.line))
                    .child(list),
            )
        }
        CalendarListMode::Paydays | CalendarListMode::Shifted => {
            let shifted_only = s.calendar_list_mode == CalendarListMode::Shifted;
            let list_slots: Vec<&CalSlot> = slots
                .iter()
                .filter(|sl| !shifted_only || sl.shifted)
                .collect();
            let title = if shifted_only {
                format!("Shifted paydays in {}", s.calendar_year)
            } else {
                format!("Paydays in {}", s.calendar_year)
            };
            let desc = if shifted_only {
                format!(
                    "{} {} moved from original date",
                    list_slots.len(),
                    if list_slots.len() == 1 { "payday" } else { "paydays" }
                )
            } else {
                format!(
                    "{} {} in {}",
                    list_slots.len(),
                    if list_slots.len() == 1 { "payday" } else { "paydays" },
                    s.calendar_year
                )
            };
            let mut list = col().w_full().grow(1.0).scroll(rune::ScrollSpec { stick_bottom: false });
            if list_slots.is_empty() {
                list = list.child(
                    col().w_full().px(16.0).py(24.0).items_center().child(
                        text(if shifted_only {
                            format!("No shifted paydays in {}.", s.calendar_year)
                        } else {
                            format!("No paydays in {}.", s.calendar_year)
                        })
                        .font(theme::ENTRY_META)
                        .color(t.ink_muted),
                    ),
                );
            } else {
                for (i, sl) in list_slots.iter().enumerate() {
                    if i > 0 {
                        list = list.child(el().w_full().h(1.0).fill(t.line));
                    }
                    let date_label = format!(
                        "{}, {} {}",
                        weekday_short(sl.weekday),
                        MONTHS_SHORT[(sl.pay_month - 1) as usize],
                        sl.pay_day
                    );
                    let pay_iso = format!("{:04}-{:02}-{:02}", sl.pay_year, sl.pay_month, sl.pay_day);
                    let sched_iso = format!("{:04}-{:02}-{:02}", s.calendar_year, sl.month_num, sl.sched_day);
                    let mut item = col()
                        .w_full()
                        .px(16.0)
                        .py(11.0)
                        .gap(2.0)
                        .child(
                            row()
                                .w_full()
                                .items_center()
                                .gap(6.0)
                                .child(text(date_label).font(theme::ENTRY_NAME).color(t.ink))
                                .child(el().grow(1.0))
                                .child(if sl.shifted {
                                    row()
                                        .px(6.0)
                                        .py(1.0)
                                        .radius(999.0)
                                        .fill(warning_soft)
                                        .child(text("Shifted").font(rune::tok::TextStyle::new(9.5, 600.0)).color(warning))
                                } else {
                                    el()
                                }),
                        );
                    if let Some(hist) = find_history_for_slot(&s.history, &pay_iso, &sched_iso) {
                        item = item.child(
                            text(payday_summary_line(hist, &s.currency))
                                .font(rune::tok::TextStyle::new(11.0, 500.0))
                                .color(t.positive_bar_soft),
                        );
                    }
                    if let Some(reason) = &sl.reason {
                        item = item.child(
                            text(reason.clone())
                                .font(rune::tok::TextStyle::new(10.0, 400.0))
                                .color(t.ink_muted),
                        );
                    }
                    list = list.child(item);
                }
            }
            Some(
                col()
                    .key(if shifted_only { "cal-shifted-sheet" } else { "cal-paydays-sheet" })
                    .w_full()
                    .h_full()
                    .radius(22.0)
                    .fill(t.surface)
                    .border(1.0, t.line)
                    .child(
                        row()
                            .w_full()
                            .px(16.0)
                            .py(14.0)
                            .items_center()
                            .gap(10.0)
                            .child(
                                col()
                                    .grow(1.0)
                                    .gap(1.0)
                                    .child(text(title).font(theme::SMALL_LABEL).color(t.ink))
                                    .child(text(desc).font(theme::ENTRY_META).color(t.ink_muted)),
                            )
                            .child(
                                row()
                                    .key("cal-close-sheet")
                                    .size(28.0, 28.0)
                                    .center()
                                    .radius(14.0)
                                    .fill(t.subtle)
                                    .focusable(true)
                                    .label("Close")
                                    .on_press(|s: &mut State| {
                                        s.calendar_list_mode = CalendarListMode::None;
                                        s.calendar_selected_iso = None;
                                    })
                                    .child(icons::render(&icons::X, 14.0, t.ink_muted)),
                            ),
                    )
                    .child(el().w_full().h(1.0).fill(t.line))
                    .child(list),
            )
        }
        CalendarListMode::None => s.calendar_selected_iso.as_ref().and_then(|sel_iso| {
            let slot = slots.iter().find(|sl| {
                format!("{:04}-{:02}-{:02}", sl.pay_year, sl.pay_month, sl.pay_day) == *sel_iso
            });
            let day_holidays: Vec<&api::Holiday> =
                s.holidays.iter().filter(|h| h.date == *sel_iso).collect();
            if slot.is_none() && day_holidays.is_empty() {
                return None;
            }
            let header_date = if let Some(sl) = slot {
                format!(
                    "{}, {} {}",
                    weekday_short(sl.weekday),
                    MONTHS_SHORT[(sl.pay_month - 1) as usize],
                    sl.pay_day
                )
            } else {
                sel_iso.clone()
            };
            let mut body = col()
                .w_full()
                .px(16.0)
                .py(16.0)
                .gap(10.0);
            if let Some(sl) = slot {
                let pay_iso = format!("{:04}-{:02}-{:02}", sl.pay_year, sl.pay_month, sl.pay_day);
                let sched_iso = format!("{:04}-{:02}-{:02}", s.calendar_year, sl.month_num, sl.sched_day);
                if let Some(hist) = find_history_for_slot(&s.history, &pay_iso, &sched_iso) {
                    body = body.child(
                        text(payday_summary_line(hist, &s.currency))
                            .font(theme::ENTRY_NAME)
                            .color(t.positive_bar_soft),
                    );
                }
                if let Some(reason) = &sl.reason {
                    body = body.child(text(reason.clone()).font(theme::ENTRY_META).color(t.ink_muted));
                }
            }
            for h in day_holidays {
                let h_dot = if h.date == today {
                    hol_today
                } else if h.date < today {
                    hol_past
                } else {
                    hol_future
                };
                body = body.child(
                    row()
                        .items_center()
                        .gap(6.0)
                        .child(el().size(6.0, 6.0).radius(3.0).fill(h_dot))
                        .child(text(h.name.clone()).font(theme::ENTRY_META).color(t.ink_secondary)),
                );
            }
            Some(
                col()
                    .key("cal-day-sheet")
                    .w_full()
                    .h_full()
                    .radius(22.0)
                    .fill(t.surface)
                    .border(1.0, t.line)
                    .child(
                        row()
                            .w_full()
                            .px(16.0)
                            .py(14.0)
                            .items_center()
                            .gap(10.0)
                            .child(
                                col()
                                    .grow(1.0)
                                    .gap(1.0)
                                    .child(text(header_date).font(theme::SMALL_LABEL).color(t.ink))
                                    .child(if slot.is_some_and(|sl| sl.shifted) {
                                        text("Shifted payday").font(theme::ENTRY_META).color(warning)
                                    } else if slot.is_some() {
                                        text("Payday").font(theme::ENTRY_META).color(t.ink_muted)
                                    } else {
                                        text("Holiday").font(theme::ENTRY_META).color(hol_future)
                                    }),
                            )
                            .child(
                                row()
                                    .key("cal-close-sheet")
                                    .size(28.0, 28.0)
                                    .center()
                                    .radius(14.0)
                                    .fill(t.subtle)
                                    .focusable(true)
                                    .label("Close")
                                    .on_press(|s: &mut State| {
                                        s.calendar_list_mode = CalendarListMode::None;
                                        s.calendar_selected_iso = None;
                                    })
                                    .child(icons::render(&icons::X, 14.0, t.ink_muted)),
                            ),
                    )
                    .child(el().w_full().h(1.0).fill(t.line))
                    .child(body),
            )
        }),
    };

    let mut controls = row().gap(6.0).items_center();
    if s.calendar_year != cur_year {
        controls = controls.child(pill_action("cal-this-year", "This year", false, t, move |s| {
            s.calendar_year = cur_year;
        }));
    }
    let switcher = row()
        .gap(2.0)
        .px(3.0)
        .py(3.0)
        .items_center()
        .radius(999.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(
            row()
                .key("cal-prev-year")
                .size(28.0, 28.0)
                .center()
                .radius(14.0)
                .focusable(true)
                .label("Previous year")
                .on_press(|s: &mut State| s.calendar_year -= 1)
                .child(icons::render(&icons::CHEVRON_LEFT, 15.0, t.ink)),
        )
        .child(
            row()
                .px(10.0)
                .h(28.0)
                .items_center()
                .child(text(format!("{}", s.calendar_year)).font(theme::CHIP_LABEL).color(t.ink)),
        )
        .child(
            row()
                .key("cal-next-year")
                .size(28.0, 28.0)
                .center()
                .radius(14.0)
                .focusable(true)
                .label("Next year")
                .on_press(|s: &mut State| s.calendar_year += 1)
                .child(icons::render(&icons::CHEVRON_RIGHT, 15.0, t.ink)),
        );
    controls = controls.child(switcher);

    let content = col()
        .grow(1.0)
        .h_full()
        .px(if sheet_open { 18.0 } else { 28.0 })
        .py(18.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(10.0)
                .child(
                    col()
                        .gap(2.0)
                        .child(text("Calendar").font(theme::PAGE_TITLE).color(t.ink))
                        .child(
                            text("Full-year pay schedule with automatic weekend shifts.")
                                .font(theme::ENTRY_META)
                                .color(t.ink_muted),
                        ),
                )
                .child(el().grow(1.0))
                .child(controls),
        )
        .child(summary_card)
        .child(grid);

    if let Some(sheet) = sheet_panel {
        return row()
            .grow(1.0)
            .h_full()
            .gap(8.0)
            .child(content)
            .child(col().w(300.0).h_full().py(12.0).pr(12.0).child(sheet));
    }
    content
}

