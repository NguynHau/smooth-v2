//! The last day of an event that comes again. Only days on which it does can be chosen, so nobody has to count weeks or look
//! up the moon.
use crate::state::*;
use crate::ui::*;
use smooth_core::date::Date;
use smooth_core::i18n::{capital, month_year, tr, weekday_short};
use smooth_core::repeat::{self, Repeat};
use smooth_core::store::OwnEvent;
use smooth_core::{calendars, rect, Rect};
use smooth_platform::util::short_date;

const W: f32 = 316.0;
const HEAD: f32 = 50.0;
const ROW: f32 = 34.0;
const PAGER: f32 = 34.0;
const DAYS: f32 = 20.0;
const CELL: f32 = 32.0;
const FOOT: f32 = 28.0;
/// Days that are far apart stand side by side instead of in their months.
const COLUMNS: usize = 3;
const LINES: usize = 4;
const EACH: usize = COLUMNS * LINES;
/// As far as one can go on: ten years of days, of weeks and of moons, and about fifty years of years.
const MONTHS: i32 = 120;
fn pages(e: &OwnEvent) -> i32 {
    match e.repeat {
        Repeat::Day | Repeat::Week => MONTHS,
        Repeat::MoonMonth => 10,
        _ => 4,
    }
}

pub fn size() -> (f32, f32) {
    (W, 14.0 + HEAD + 2.0 * ROW + PAGER + DAYS + 6.0 * CELL + FOOT)
}

/// A month of a daily or weekly one, counted from its first; of the others so many dozens.
pub fn page(e: &OwnEvent, day: Date) -> i32 {
    let (first, day) = (Date::of(e.start), e.until.unwrap_or(day).max(Date::of(e.start)));
    let page = match e.repeat {
        Repeat::Day | Repeat::Week => (day.y - first.y) * 12 + day.m as i32 - first.m as i32,
        _ => (repeat::days(e).take_while(|d| *d < day).take(EACH * pages(e) as usize).count() / EACH) as i32,
    };
    page.clamp(0, pages(e) - 1)
}

pub fn draw(ui: &mut Ui, e: &OwnEvent, page: i32) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    let all = OwnEvent { until: None, ..e.clone() };

    // What comes again and how. A click goes back to where that was chosen.
    let head = a.cut_top(HEAD).inset(0.0, 2.0);
    ui.spot(head, &e.title, 11.0, Act::Open(What::Menu(Menu::Repeat(e.clone())))).detail = super::menu::repeats(e, e.repeat);
    let mut r = head.inset(10.0, 3.0);
    ui.p.icon(g::BACK, r.cut_left(20.0), 12.0, c.dim);
    r.cut_left(8.0);
    ui.text(&e.title, r.cut_top(20.0), 13.5, 600, c.text);
    ui.text(&super::menu::repeats(&all, e.repeat), r, 12.0, 400, c.accent);

    let mut option = |ui: &mut Ui, on: bool, label: &str| {
        let q = a.cut_top(ROW);
        let mut r = q.inset(11.0, 0.0);
        let mark = r.cut_left(18.0).center(16.0, 16.0);
        ui.p.stroke(mark, 8.0, 1.5, if on { c.accent } else { c.faint });
        if on {
            ui.p.fill(mark.center(8.0, 8.0), 4.0, c.accent);
        }
        r.cut_left(10.0);
        ui.text(label, r, 13.0, 400, c.text);
        (q, r)
    };
    let (q, _) = option(ui, e.until.is_none(), tr("No end"));
    ui.spot(q, tr("No end"), 11.0, Act::EventUntil(e.clone(), None)).role = Role::Radio(e.until.is_none());
    // No button of its own: the days below are.
    let (_, r) = option(ui, e.until.is_some(), tr("Ends on"));
    if let Some(d) = e.until {
        ui.right(&short_date(d), r, 13.0, 600, c.accent);
    }

    let mut pager = a.cut_top(PAGER);
    let to = |by: i32| Act::Open(What::Menu(Menu::Until(e.clone(), page + by)));
    let (back, on) = (pager.cut_left(34.0), pager.cut_right(34.0));
    if page > 0 {
        ui.icon_button(back.center(28.0, 28.0), g::LEFT, tr("Earlier"), to(-1));
    }
    if page + 1 < pages(e) {
        ui.icon_button(on.center(28.0, 28.0), g::RIGHT, tr("Later"), to(1));
    }
    let foot = a.cut_bottom(FOOT);
    if matches!(e.repeat, Repeat::Day | Repeat::Week) {
        weeks(ui, e, &all, page, pager, a);
    } else {
        dozen(ui, e, &all, page, pager, a);
    }
    match e.until {
        Some(_) => {
            // How often that is, without a word that each language bends in its own way.
            let n = repeat::days(e).take(9999).count();
            ui.center(&format!("{} – {}  ·  {n}×", short_date(Date::of(e.start)), short_date(e.until.unwrap_or_default())), foot, 12.0, 400, c.dim)
        }
        None => ui.center(tr("Choose the last day"), foot, 12.0, 400, c.faint),
    }
}

/// A day that can be the last one.
fn choice(ui: &mut Ui, e: &OwnEvent, d: Date, q: Rect, radius: f32, label: &str, small: Option<&str>) {
    let c = ui.c;
    let on = e.until == Some(d);
    if on {
        ui.p.fill(q, radius, c.accent);
    } else {
        ui.plate(q, radius, c.accent.alpha(0.2));
    }
    let (text, dim) = if on { (c.on_accent, c.on_accent) } else { (c.text, c.dim) };
    match small {
        Some(small) => {
            let mut r = q.center(q.w - 8.0, 34.0);
            ui.center(label, r.cut_top(19.0), 13.5, 600, text);
            ui.center(small, r, 11.0, 400, dim);
        }
        None => ui.center(label, q, 13.0, 600, text),
    }
    ui.spot(q, &ui.st.long_date(d), radius, Act::EventUntil(e.clone(), Some(d))).role = Role::Radio(on);
}

/// A month, in which the days of the event stand out.
fn weeks(ui: &mut Ui, e: &OwnEvent, all: &OwnEvent, page: i32, title: Rect, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let month = Date { d: 1, ..Date::of(e.start) }.add_months(page);
    ui.center(&capital(&month_year(month)), title, 13.5, 600, c.text);
    let first = month.week_start(st.first_day());
    for (i, r) in a.cut_top(DAYS).columns(7, 0.0).into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 11.0, 400, c.faint);
    }
    for week in 0..6 {
        for (i, r) in a.cut_top(CELL).columns(7, 0.0).into_iter().enumerate() {
            let d = first.add(week * 7 + i as i64);
            if (d.y, d.m) != (month.y, month.m) {
                continue;
            }
            let q = r.center(36.0, CELL - 4.0);
            if repeat::On::new(d).start(all).is_some() {
                choice(ui, e, d, q, 10.0, &d.d.to_string(), None);
            } else {
                ui.center(&d.d.to_string(), q, 12.5, 400, c.faint);
            }
        }
    }
}

/// Twelve of its days. Those of the moon say both dates.
fn dozen(ui: &mut Ui, e: &OwnEvent, all: &OwnEvent, page: i32, title: Rect, a: Rect) {
    let c = ui.c;
    let days: Vec<Date> = repeat::days(all).skip(page as usize * EACH).take(EACH).collect();
    if let [first, .., last] = days[..] {
        ui.center(&format!("{} – {}", first.y, last.y), title, 13.5, 600, c.text);
    }
    let h = a.h / LINES as f32;
    for (i, d) in days.iter().enumerate() {
        let r = rect(a.x, a.y + (i / COLUMNS) as f32 * h, a.w, h).columns(COLUMNS, 6.0)[i % COLUMNS];
        let moon = calendars::vietnamese(*d).full;
        let (label, small) = match e.repeat {
            Repeat::Year => (d.y.to_string(), capital(smooth_core::i18n::weekday(d.weekday()))),
            _ => (short_date(*d), moon),
        };
        choice(ui, e, *d, r.inset(0.0, 3.0), 12.0, &label, Some(&small));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{screen, state, Easel};

    #[test]
    fn only_days_on_which_it_comes_can_be_the_last() {
        let (easel, st) = (Easel::new(), state());
        let first = Date::new(2026, 12, 30);
        for repeat in [Repeat::Day, Repeat::Week, Repeat::Year, Repeat::MoonMonth, Repeat::MoonYear] {
            let mut e = OwnEvent { title: "Calculus".into(), start: first.at(450), repeat, until: None };
            for at in 0..pages(&e) {
                let spots = easel.draw(&st, screen(1080.0), size(), |ui| draw(ui, &e, at)).spots;
                let last: Vec<Date> = spots.iter().filter_map(|s| if let Act::EventUntil(_, d) = &s.act { *d } else { None }).collect();
                assert!(!last.is_empty() || repeat == Repeat::Week && at == 0, "{repeat:?} {at}");
                assert!(last.iter().all(|d| repeat::On::new(*d).start(&e).is_some()), "{repeat:?} {at}");
                // Each of them is on the page that opens when it is the one.
                for d in last {
                    e.until = Some(d);
                    assert_eq!(page(&e, first), at, "{repeat:?} {d:?}");
                }
                e.until = None;
            }
        }
    }
}
