//! The calendar made bigger: the month with what is in it, and beside it the chosen day.
use super::home::{day_color, kind_color, times, EVENT, PAD};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::color::Color;
use smooth_core::date::Date;
use smooth_core::holidays;
use smooth_core::i18n::{capital, pair, plural, tr, weekday_short};
use smooth_core::store::{ahead, Kind as Sort};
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
    let mut a = ui.p.area().inset(PAD, PAD);
    let side = a.cut_right(SIDE);
    a.cut_right(14.0);
    month(ui, a);
    day(ui, side);
}

fn month(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.out.leaves = Some(a);
    let mut head = a.cut_top(36.0);
    let step = |n| Act::Day(st.leaf(n, true));
    ui.icon_button(head.cut_right(32.0).center(30.0, 30.0), g::SMALLER, tr("Smaller calendar"), Act::Wide(false));
    head.cut_right(6.0);
    ui.icon_button(head.cut_right(32.0).center(30.0, 30.0), g::RIGHT, tr("Later"), step(1));
    ui.icon_button(head.cut_right(32.0).center(30.0, 30.0), g::LEFT, tr("Earlier"), step(-1));
    if st.day != st.today() {
        ui.button(head.cut_right(84.0).inset(4.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(st.today()));
    }
    ui.text(&capital(&st.month_year(st.day)), head.inset(6.0, 0.0), 19.0, 600, c.text);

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
    let col = match special.first() {
        _ if d == st.today() => c.on_accent,
        _ if !here => c.faint,
        Some(h) => day_color(&c, h.of),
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
    let mut names = special.iter().map(|h| Line::Holiday(h.name(), day_color(&c, h.of)));
    let mut lines: Vec<Line> = names.next().into_iter().collect();
    let agenda = st.agenda(d);
    for (e, (whole, when)) in agenda.iter().zip(times(st, d, &agenda)) {
        let text = if whole { e.2.clone() } else { format!("{when} {}", e.2) };
        lines.push(Line::Event(text, e.4.map_or(c.accent, |i| kind_color(&c, st.own[i].kind))));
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
    for h in holidays::on(st.day) {
        let mut r = a.cut_top(22.0);
        let col = day_color(&c, h.of);
        ui.p.circle(r.x + 4.0, r.cy(), 3.0, col);
        r.cut_left(14.0);
        ui.text(&h.name(), r, 12.5, 600, col);
    }
    a.cut_top(10.0);
    let kinds = [(Sort::Event, tr("Event")), (Sort::Exam, tr("Exam")), (Sort::Deadline, tr("Deadline"))];
    ui.segments(a.cut_top(34.0), &kinds.map(|(k, name)| (name.to_string(), k == st.kind, Act::Kind(k))));
    a.cut_top(8.0);
    let hint = match st.kind {
        Sort::Event if st.day == st.today() => tr("Add to today: lunch 13:00"),
        Sort::Event => tr("Add to this day: lunch 13:00"),
        Sort::Exam => tr("Add an exam: Calculus 7:30"),
        Sort::Deadline => tr("Add a deadline: essay 23:59"),
    };
    ui.field(a.cut_top(40.0), Field::Agenda, hint, Some(g::ADD), 13.0);
    a.cut_top(10.0);

    let next = ahead(&st.own, st.now);
    let next = &next[..next.len().min(3)];
    if !next.is_empty() {
        let mut b = a.cut_bottom(26.0 + 40.0 * next.len() as f32);
        a.cut_bottom(8.0);
        ui.text(tr("Coming up"), b.cut_top(26.0), 12.5, 600, c.dim);
        for e in next {
            let q = b.cut_top(40.0).inset(0.0, 2.0);
            let d = Date::of(e.start);
            let col = kind_color(&c, e.kind);
            ui.p.fill(q, 11.0, col.alpha(0.16));
            let mut r = q.inset(10.0, 0.0);
            let left = match d.days() - st.today().days() {
                0 => tr("Today").to_string(),
                1 => tr("Tomorrow").to_string(),
                n => tr("{} left").replace("{}", &plural(n as u64, "day", "days")),
            };
            let w = ui.p.measure(&left, 12.0, 600) + 4.0;
            ui.right(&left, r.cut_right(w), 12.0, 600, c.text);
            r.cut_right(8.0);
            ui.text(&e.title, r, 13.0, 400, c.text);
            let s = ui.spot(q, &e.title, 11.0, Act::Day(d));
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
