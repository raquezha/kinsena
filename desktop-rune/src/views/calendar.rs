use crate::{api, icons, theme, KinsenaTheme, State};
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
    pay_year: i32,
    pay_month: u32,
    pay_day: u8,
    weekday: u32,
    shifted: bool,
    reason: Option<String>,
}

fn shift_prev_working_day(year: i32, month: u32, day: u8) -> (i32, u32, u8, u32, bool, Option<String>) {
    const MONTHS_SHORT: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let orig_wd = weekday_of(year, month, day as u32);
    if orig_wd != 0 && orig_wd != 6 {
        return (year, month, day, orig_wd, false, None);
    }
    let back = if orig_wd == 6 { 1 } else { 2 };
    let (mut y, mut m, mut d) = (year, month, day as i32 - back);
    if d < 1 {
        if m == 1 {
            y -= 1;
            m = 12;
        } else {
            m -= 1;
        }
        d += days_in_month(y, m) as i32;
    }
    let new_wd = weekday_of(y, m, d as u32);
    let reason = format!(
        "From {}, {} {}",
        weekday_short(orig_wd),
        MONTHS_SHORT[(month - 1) as usize],
        day
    );
    (y, m, d as u8, new_wd, true, Some(reason))
}

fn build_year_slots(year: i32, d1: u8, d2: u8) -> Vec<CalSlot> {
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
            let (py, pm, pd, wd, shifted, reason) = shift_prev_working_day(year, m, sched_d);
            out.push(CalSlot {
                month_num: m,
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

    let slots = build_year_slots(s.calendar_year, s.first_payday_day, s.second_payday_day);
    let shifted_count = slots.iter().filter(|sl| sl.shifted).count();
    let total_paydays = slots.len();

    let warning = rune::Color::srgba_u8(245, 158, 11, 255);
    let warning_soft = rune::Color::srgba_u8(245, 158, 11, 36);
    let blue = rune::Color::srgba_u8(59, 130, 246, 255);

    let stat_col = |dot: rune::Color, label: &'static str, value: String| {
        col()
            .grow(1.0)
            .px(16.0)
            .py(12.0)
            .gap(4.0)
            .child(
                row()
                    .items_center()
                    .gap(6.0)
                    .child(el().size(7.0, 7.0).radius(4.0).fill(dot))
                    .child(text(label).font(theme::SUMMARY_LABEL).color(t.ink_muted)),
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
                .child(stat_col(t.positive_bar_soft, "Paydays", total_paydays.to_string()))
                .child(el().w(1.0).h(62.0).fill(t.line))
                .child(stat_col(warning, "Shifted", shifted_count.to_string()))
                .child(el().w(1.0).h(62.0).fill(t.line))
                .child(stat_col(
                    blue,
                    "Holidays",
                    s.holidays
                        .iter()
                        .filter(|h| h.date.starts_with(&format!("{}-", s.calendar_year)))
                        .count()
                        .to_string(),
                )),
        )
        .child(el().w_full().h(1.0).fill(t.line))
        .child(row().w_full().px(16.0).py(10.0).child(timeline));

    let mut grid = col().w_full().gap(10.0);
    for triple in (1..=12u32).collect::<Vec<u32>>().chunks(3) {
        let mut r = row().w_full().gap(10.0);
        for &m in triple {
            let is_current_month = s.calendar_year == cur_year && m == cur_month;
            let month_slots: Vec<&CalSlot> = slots.iter().filter(|sl| sl.month_num == m).collect();

            let mut card = col()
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
                        .py(7.0)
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
                );

            for sl in month_slots {
                let is_past = (sl.pay_year, sl.pay_month, sl.pay_day) < (cur_year, cur_month, cur_day);
                let label = format!(
                    "{}, {} {}",
                    weekday_short(sl.weekday),
                    MONTHS_SHORT[(sl.pay_month - 1) as usize],
                    sl.pay_day
                );
                let mut slot_col = col()
                    .w_full()
                    .px(12.0)
                    .py(7.0)
                    .gap(2.0)
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .gap(6.0)
                            .child(
                                text(label)
                                    .font(theme::LEGEND_VALUE)
                                    .color(if is_past { t.ink_muted } else { t.ink }),
                            )
                            .child(el().grow(1.0))
                            .child(if sl.shifted {
                                row()
                                    .px(6.0)
                                    .py(2.0)
                                    .radius(999.0)
                                    .fill(warning_soft)
                                    .child(text("Shifted").font(rune::tok::TextStyle::new(9.5, 600.0)).color(warning))
                            } else {
                                el()
                            }),
                    );
                if let Some(reason) = &sl.reason {
                    slot_col = slot_col.child(
                        text(reason.clone())
                            .font(rune::tok::TextStyle::new(10.0, 400.0))
                            .color(t.ink_muted),
                    );
                }
                card = card.child(el().w_full().h(1.0).fill(t.line)).child(slot_col);
            }
            r = r.child(card);
        }
        grid = grid.child(r);
    }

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

    col()
        .grow(1.0)
        .h_full()
        .px(28.0)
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
        .child(grid)
}

