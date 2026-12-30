//! The calendar made bigger: the month with what is in it, and beside it the chosen day.
use super::home::{day_color, number_color, times, EVENT, PAD};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::color::Color;
use smooth_core::date::Date;
use smooth_core::holidays;
use smooth_core::i18n::{capital, pair, plural, tr, weekday_short};
use smooth_core::repeat;
use smooth_core::store::ahead;
use smooth_core::{rect, Rect};

const W: f32 = 1200.0;
const H: f32 = 720.0;
/// The part about the chosen day.
const SIDE: f32 = 288.0;
/// A line in a day of the month.
const LINE: f32 = 18.0;

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    (W.min(ctx.w - 16.0), H.min(crate::layout::room(st, ctx)))
}

pub fn draw(ui: &mut Ui) {
    let mut a = ui.area.inset(PAD, PAD);
    let side = a.cut_right(SIDE);
    a.cut_right(14.0);
    if ui.st.year {
        year(ui, a);
    } else {
        month(ui, a);
    }
    day(ui, side);
}

/// What is above the months: how much is shown, and where to go from there.
fn head(ui: &mut Ui, mut head: Rect, title: &str) {
    let (st, c) = (ui.st, ui.c);
    let step = |n| Act::Day(st.leaf(n, true));
    ui.icon_button(head.cut_right(32.0).center(30.0, 30.0), g::SMALLER, tr("Smaller calendar"), Act::Wide(false));
    head.cut_right(6.0);
    ui.icon_button(head.cut_right(32.0).center(30.0, 30.0), g::RIGHT, tr("Later"), step(1));
    ui.icon_button(head.cut_right(32.0).center(30.0, 30.0), g::LEFT, tr("Earlier"), step(-1));
    head.cut_right(8.0);
    let shows = [(tr("Month"), !st.year, Act::Year(false)), (tr("Year"), st.year, Act::Year(true))];
    let w = ui.switch_width(&shows);
    ui.switch(head.cut_right(w).center(w, 32.0), &shows);
    if st.day != st.today() {
        head.cut_right(6.0);
        ui.button(head.cut_right(84.0).inset(4.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(st.today()));
    }
    ui.text(title, head.inset(6.0, 0.0), 19.0, 600, c.text);
}

/// Three rows of four months.
fn year(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.out.leaves = Some(a);
    head(ui, a.cut_top(36.0), &st.day.y.to_string());
    let h = a.h / 3.0;
    for row in 0..3 {
        for (i, r) in a.cut_top(h).columns(4, 8.0).into_iter().enumerate() {
            let from = Date::new(st.day.y, (row * 4 + i + 1) as u8, 1);
            let q = rect(r.x, r.y + 4.0, r.w, r.h - 8.0);
            ui.plate(q, 16.0, c.card);
            // All of it leads to the month, but for the days, which lie on top. Its chosen day stays chosen.
            let name = capital(smooth_core::i18n::month(from.m));
            ui.spot(q, &name, 16.0, Act::MonthOf(if from.m == st.day.m { st.day } else { from }));
            let mut m = q.inset(8.0, 6.0);
            let title = m.cut_top(22.0);
            let here = (from.y, from.m) == (st.today().y, st.today().m);
            ui.text(&name, title.inset(6.0, 0.0), 13.0, 600, if here { c.accent } else { c.text });
            small(ui, m, from);
        }
    }
}
fn small(ui: &mut Ui, mut a: Rect, from: Date) {
    let (st, c) = (ui.st, ui.c);
    let first = from.week_start(st.first_day());
    for (i, r) in a.cut_top(14.0).columns(7, 0.0).into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 9.5, 400, c.faint);
    }
    // As many rows as the longest month has, so that all of them stand in line.
    let h = a.h / 6.0;
    for week in 0..6 {
        for (i, r) in a.cut_top(h).columns(7, 0.0).into_iter().enumerate() {
            let d = first.add(week * 7 + i as i64);
            if (d.y, d.m) != (from.y, from.m) {
                continue;
            }
            let q = r.center(r.w.min(26.0), (h - 1.0).min(24.0));
            let (today, special) = (d == st.today(), holidays::on(d));
            if today {
                ui.p.fill(q, 7.0, c.accent);
            }
            if d == st.day {
                ui.p.stroke(q, 7.0, 1.5, if today { c.text } else { c.accent });
            }
            let col = match number_color(&c, &special) {
                _ if today => c.on_accent,
                Some(col) => col,
                None => c.text,
            };
            ui.center(&d.d.to_string(), rect(q.x, q.y - 1.5, q.w, q.h), 11.0, if special.is_empty() && !today { 400 } else { 600 }, col);
            let agenda = st.agenda(d);
            if !agenda.is_empty() {
                ui.p.circle(q.cx(), q.bottom() - 3.0, 1.5, if today { c.on_accent } else { c.accent });
            }
            let names: Vec<_> = special.iter().map(holidays::Holiday::name).chain(agenda.into_iter().map(|e| e.2)).collect();
            let s = ui.spot(q, &st.long_date(d), 7.0, Act::AddTo(d));
            s.role = Role::Radio(d == st.day);
            s.detail = names.join(", ");
            s.tip = (!names.is_empty()).then(|| s.detail.clone());
        }
    }
}

fn month(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.out.leaves = Some(a);
    head(ui, a.cut_top(36.0), &capital(&st.month_year(st.day)));

    let (from, len) = st.month_of(st.day);
    let first = from.week_start(st.first_day());
    for (i, r) in a.cut_top(24.0).columns(7, 4.0).into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 11.5, 400, c.faint);
    }
    let n = ((from.days() - first.days() + len) as usize).div_ceil(7);
    let h = a.h / n as f32;
    for week in 0..n {
        for (i, r) in a.cut_top(h).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            cell(ui, rect(r.x, r.y + 2.0, r.w, r.h - 4.0), d, (0..len).contains(&(d.days() - from.days())));
        }
    }
}

/// Something written in a day of the month.
enum Line {
    Holiday(String, Color),
    Event(String, Color),
}

/// `here`: it belongs to the month on show.
fn cell(ui: &mut Ui, q: Rect, d: Date, here: bool) {
    let (st, c) = (ui.st, ui.c);
    let on = d == st.day;
    let special = holidays::on(d);
    if here {
        ui.plate(q, 12.0, if on { c.raised } else { c.card });
    }
    if on {
        ui.p.stroke(q, 12.0, 1.5, c.accent);
    }
    let mut a = q.inset(6.0, 4.0);
    let mut top = a.cut_top(22.0);
    let number = top.cut_left(26.0);
    if d == st.today() {
        ui.p.fill(number.center(26.0, 20.0), 10.0, c.accent);
    }
    let col = match number_color(&c, &special) {
        _ if d == st.today() => c.on_accent,
        _ if !here => c.faint,
        Some(col) => col,
        None => c.text,
    };
    ui.center(&st.day_number(d), number, 13.5, 600, col);
    let second = st.second(d);
    if let Some(o) = &second {
        let col = match () {
            _ if !here => c.faint,
            _ if o.marked(st.cfg.general.second_calendar) => c.accent,
            _ => c.dim,
        };
        ui.right(if o.first() { &o.title } else { &o.number }, top.inset(2.0, 0.0), 10.5, 400, col);
    }

    // What the user has written comes right after the first name of the day, so that it is not what is left out.
    let mut names = special.iter().map(|h| Line::Holiday(h.name(), day_color(&c, h)));
    let mut lines: Vec<Line> = names.next().into_iter().collect();
    let agenda = st.agenda(d);
    for (e, (whole, when)) in agenda.iter().zip(times(st, d, &agenda)) {
        let text = if whole { e.2.clone() } else { format!("{when} {}", e.2) };
        lines.push(Line::Event(text, c.accent));
    }
    lines.extend(names);
    let room = (a.h / LINE) as usize;
    let shown = if lines.len() <= room { lines.len() } else { room.saturating_sub(1) };
    let mut spare = room - shown.min(room);
    let fade = |col: Color| if here { col } else { col.alpha(0.5) };
    for l in &lines[..shown] {
        match l {
            Line::Holiday(name, col) => {
                // A long name goes on in the next line if that is free.
                let two = spare > 0 && ui.p.measure(name, 11.0, 400) > a.w;
                spare -= two as usize;
                let r = a.cut_top(if two { 2.0 * LINE } else { LINE });
                ui.p.text(name, r, smooth_compose::TextStyle { size: 11.0, weight: 400, align: Align::Left, color: fade(*col), wrap: two });
            }
            Line::Event(text, col) => {
                let mut r = a.cut_top(LINE).inset(0.0, 1.0);
                ui.p.fill(r, 6.0, fade(*col).alpha(if here { 0.2 } else { 0.1 }));
                ui.p.fill(rect(r.x + 3.0, r.y + 3.0, 2.5, r.h - 6.0), 1.25, fade(*col));
                r.cut_left(9.0);
                ui.text(text, r, 11.0, 400, if here { c.text } else { c.dim });
            }
        }
    }
    if shown < lines.len() && room > 0 {
        ui.text(&format!("+{}", lines.len() - shown), a.cut_top(LINE), 11.0, 600, c.dim);
    }
    let s = ui.spot(q, &st.long_date(d), 12.0, Act::AddTo(d));
    s.role = Role::Radio(on);
    let names = special.iter().map(holidays::Holiday::name).chain(agenda.into_iter().map(|e| e.2));
    s.detail = second.map(|o| o.full.clone()).into_iter().chain(names).collect::<Vec<_>>().join(", ");
}

fn day(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(14.0, 12.0);
    ui.text(&capital(&st.long_date(st.day)), a.cut_top(24.0), 16.0, 600, c.text);
    if let Some(o) = st.second(st.day) {
        ui.text(&pair(super::settings::calendar_name(st.cfg.general.second_calendar), &o.full), a.cut_top(20.0), 12.5, 400, c.dim);
    }
    for h in &holidays::on(st.day) {
        let mut r = a.cut_top(22.0);
        let col = day_color(&c, h);
        ui.p.circle(r.x + 4.0, r.cy(), 3.0, col);
        r.cut_left(14.0);
        ui.text(&h.name(), r, 12.5, 600, col);
    }
    a.cut_top(10.0);
    let hint = if st.day == st.today() { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field(a.cut_top(40.0), Field::Agenda, hint, Some(g::ADD), 13.0);
    a.cut_top(10.0);

    // The chosen day has its own list above.
    let own = st.own.iter().filter_map(|e| Some((repeat::next(e, st.now, st.day)?, e.title.as_str())));
    let events = st.events.iter().map(|e| (e.start, e.title.as_str())).filter(|e| Date::of(e.0) != st.day);
    let next = ahead(own.chain(events), st.now);
    let next = &next[..next.len().min(3)];
    if !next.is_empty() {
        let mut b = a.cut_bottom(26.0 + 40.0 * next.len() as f32);
        a.cut_bottom(8.0);
        ui.text(tr("Coming up"), b.cut_top(26.0), 12.5, 600, c.dim);
        for (start, title) in next {
            let q = b.cut_top(40.0).inset(0.0, 2.0);
            let d = Date::of(*start);
            ui.p.fill(q, 11.0, c.accent.alpha(0.16));
            let mut r = q.inset(10.0, 0.0);
            let left = match d.days() - st.today().days() {
                0 => tr("Today").to_string(),
                1 => tr("Tomorrow").to_string(),
                n => tr("{} left").replace("{}", &plural(n as u64, "day", "days")),
            };
            let w = ui.p.measure(&left, 12.0, 600) + 4.0;
            ui.right(&left, r.cut_right(w), 12.0, 600, c.text);
            r.cut_right(8.0);
            ui.text(title, r, 13.0, 400, c.text);
            let s = ui.spot(q, title, 11.0, Act::Day(d));
            s.detail = format!("{}, {left}", st.long_date(d));
        }
    }
    let n = st.agenda(st.day).len();
    if n == 0 {
        if a.h >= 78.0 {
            ui.empty(a, g::CALENDAR, tr("Nothing planned"), tr("Click a day, write and press Enter"));
        }
    } else {
        ui.out.day = Some((a, n as f32 * EVENT));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{screen, state, Easel};

    #[test]
    fn empty_places_close_it_or_lead_to_their_month() {
        use smooth_core::config::Edge;
        let (easel, mut st) = (Easel::new(), state());
        st.wide = true;
        for edge in [Edge::Bottom, Edge::Left] {
            st.cfg.bar.edge = edge;
            for year in [false, true] {
                st.year = year;
                let ctx = screen(1080.0);
                let s = size(&st, ctx);
                let spots = easel.draw(&st, ctx, s, |ui| crate::views::draw(ui, &What::Calendar)).spots;
                let hit = |x: f32, y: f32| spots.iter().rfind(|s| s.r.contains(x, y)).map(|s| &s.act);
                assert_eq!(spots.iter().filter(|s| s.shuts()).count(), 1);
                for (x, y) in [(2.0, 2.0), (s.0 - 2.0, 2.0), (2.0, s.1 / 2.0), (s.0 / 2.0, 2.0), (s.0 - 40.0, s.1 / 2.0)] {
                    assert!(matches!(hit(x, y), Some(Act::Close)), "{edge:?} {year} {x} {y}");
                }
                for m in spots.iter().filter(|s| matches!(s.act, Act::MonthOf(_))) {
                    for (x, y) in [(m.r.x + 3.0, m.r.y + 3.0), (m.r.right() - 3.0, m.r.cy()), (m.r.cx(), m.r.bottom() - 2.0)] {
                        assert!(matches!(hit(x, y), Some(Act::MonthOf(_))), "{edge:?} {x} {y}");
                    }
                }
            }
        }
    }
    #[test]
    fn the_choice_glides_between_months_and_year() {
        let (easel, mut st, ctx) = (Easel::new(), state(), screen(1080.0));
        st.wide = true;
        let mut knob = |year| {
            st.year = year;
            let k = easel.draw(&st, ctx, size(&st, ctx), draw).knob.unwrap();
            (k, crate::views::key(&st, &What::Calendar, 0))
        };
        let (((all, a), month), ((same, b), year)) = (knob(false), knob(true));
        assert!(all == same && a.right() == b.x && a.x > all.x && b.right() < all.right());
        // The page stays, and with it the pill that glides.
        assert_eq!(crate::views::change(&month, &year), crate::views::Change::Content);
    }
    #[test]
    fn a_year_has_every_day_once() {
        let (easel, mut st) = (Easel::new(), state());
        (st.wide, st.year) = (true, true);
        for (y, n) in [(2027, 365), (2028, 366)] {
            st.day = Date::new(y, 2, 28);
            for tall in [1080.0, 768.0] {
                let spots = easel.draw(&st, screen(tall), size(&st, screen(tall)), draw).spots;
                assert_eq!(spots.iter().filter(|s| matches!(s.act, Act::AddTo(d) if d.y == y)).count(), n);
                assert_eq!(spots.iter().filter(|s| matches!(s.act, Act::MonthOf(_))).count(), 12);
            }
        }
        assert_eq!(st.leaf(1, true), Date::new(2029, 2, 28));
        st.year = false;
        assert_eq!(st.leaf(1, true), Date::new(2028, 3, 28));
    }
}
