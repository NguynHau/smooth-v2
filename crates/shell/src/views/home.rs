//! The pill's main panel: music, timer, things kept, the day.
use super::bar::{greeting, music_color};
use crate::state::*;
use crate::ui::*;
use smooth_compose::parts::Sung;
use smooth_compose::Align;
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::date::{countdown, minutes, part, Date, Part};
use smooth_core::holidays::{self, Holiday};
use smooth_core::i18n::{capital, pair, tr, weekday_short};
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};

const W: f32 = 456.0;
pub const PAD: f32 = 18.0;
/// The list under the tabs, with three notifications in it, and with six.
const LIST: f32 = 186.0;
const LIST_MOST: f32 = 406.0;
/// And so much air on the panel of the pill, where there is room for it.
const AIR: f32 = 44.0;
/// Shorter than this a list is of no use.
const SHORT: f32 = 120.0;
/// A row in the list of the day, and how many of them show at once.
pub const EVENT: f32 = 40.0;
const EVENTS: usize = 4;
/// One name of the chosen day.
const NAME: f32 = 20.0;

fn tabs(st: &State) -> Vec<Tab> {
    let h = &st.cfg.home;
    [(h.stash, Tab::Stash), (h.todo, Tab::Todo), (h.notifications, Tab::Notes)].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
fn has_lyrics(st: &State) -> bool {
    st.cfg.pill.lyrics && st.music().is_some()
}
/// The tab on show; the chosen one may have been switched off.
fn tab(st: &State) -> Option<Tab> {
    // The words have their button where the song is.
    if st.tab == Tab::Lyrics && has_lyrics(st) {
        return Some(Tab::Lyrics);
    }
    let t = tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or(t.first().copied())
}
fn weeks(st: &State) -> usize {
    if !st.month {
        return 1;
    }
    let (first, len) = st.month_of(st.day);
    let start = first.week_start(st.first_day());
    ((first.days() - start.days() + len) as usize).div_ceil(7)
}

/// What there is room for.
struct Parts {
    media: bool,
    timer: bool,
    /// How tall the list under the tabs is.
    list: Option<f32>,
    events: usize,
}
impl Parts {
    fn height(&self, st: &State, weeks: usize) -> f32 {
        let mut y = PAD + 50.0 + 12.0;
        if self.media {
            y += MUSIC + 10.0;
        }
        if self.timer {
            y += 52.0 + 10.0;
        }
        if let Some(list) = self.list {
            // A single list needs no switch above it.
            y += if tabs(st).len() > 1 { 36.0 + 10.0 } else { 0.0 } + list + 10.0;
        }
        if st.cfg.home.calendar {
            y += 34.0 + 22.0 + weeks as f32 * 40.0 + 8.0 + self.events as f32 * EVENT + 8.0 + 40.0 + PAD - 4.0;
        }
        y
    }
}
/// The field for a new event is at the very end. To keep it in reach on a low screen the day shows fewer events and the
/// list gets shorter. What is above the calendar leaves only for the whole month, and is back when that is closed.
fn parts(st: &State, ctx: Ctx) -> Parts {
    let (h, room) = (&st.cfg.home, crate::layout::room(st, ctx));
    let mut p = Parts { media: h.media && st.track.is_some(), timer: h.timer, list: tab(st).map(|_| SHORT), events: 1 };
    if h.calendar && st.month {
        // As for the longest month, so that nothing comes and goes from one to the next.
        let leaving: [fn(&mut Parts); 3] = [|p| p.list = None, |p| p.timer = false, |p| p.media = false];
        for leave in leaving {
            if p.height(st, 6) > room {
                leave(&mut p);
            }
        }
    }
    let weeks = weeks(st);
    let more = ((room - p.height(st, weeks)) / EVENT).max(0.0) as usize;
    p.events = st.agenda(st.day).len().min(EVENTS).min(1 + more).max(1);
    let most = SHORT + room - p.height(st, weeks);
    // A longer list leaves the bar free, and a little air above the panel.
    let roomy = (needs(st).clamp(LIST, LIST_MOST) + AIR).min(most - crate::layout::strip(st) - 16.0);
    p.list = p.list.map(|_| most.min(LIST).max(roomy).max(SHORT));
    p
}
/// How tall the list has to be for all that waits there. The same for every tab, so that they stay where they are when
/// another one is chosen. What was copied is always a lot, and has a window of its own.
fn needs(st: &State) -> f32 {
    tabs(st).into_iter().map(|t| if t == Tab::Stash { 0.0 } else { rows(st, t) as f32 * row_height(t) + if t == Tab::Todo { 42.0 } else { 34.0 } }).fold(0.0, f32::max)
}
/// Whether the whole month leaves no room for the lists.
pub fn crowded_out(st: &State, ctx: Ctx) -> bool {
    tab(st).is_some() && parts(st, ctx).list.is_none()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    (W, parts(st, ctx).height(st, weeks(st)).min(ctx.h - 24.0))
}

pub fn player_size(st: &State) -> (f32, f32) {
    (W, PAD * 2.0 + MUSIC + if tab(st) == Some(Tab::Lyrics) { 10.0 + LIST } else { 0.0 })
}
pub fn draw_player(ui: &mut Ui) {
    let mut a = ui.p.area().inset(PAD, PAD);
    media(ui, a.cut_top(MUSIC), false);
    a.cut_top(10.0);
    if tab(ui.st) == Some(Tab::Lyrics) {
        match rows(ui.st, Tab::Lyrics) {
            0 => no_words(ui, a),
            n => ui.out.body = Some((a, n as f32 * row_height(Tab::Lyrics))),
        }
    }
}
/// How far what is on the music card across from the bar stays from its edges.
const RIM: f32 = 8.0;
/// How high a line is in one row and in two, and how high all of them are, with room for the grip: in the short form, then in
/// the long one. First the line that is sung, then the others.
const ROWS: [[[f32; 2]; 2]; 2] = [[[27.0, 46.0], [22.0, 38.0]], [[38.0, 58.0], [27.0, 46.0]]];
const SUNG_H: [f32; 2] = [74.0, 230.0];
/// In the long form the line that is sung is in the middle, and this is above it and below it.
const ASIDE: f32 = 74.0;
/// The size of the letters while a line is sung, and while it is not: in the short form, then in the long one. It never depends
/// on the words; a long line has two rows.
const LETTERS: [[f32; 2]; 2] = [[17.0, 13.5], [21.0, 17.0]];
/// How far the lines stay from the sides: the grip has the corner, and the lines are in the middle.
const BESIDE: f32 = RIM + 30.0;
/// How wide the card is, whatever is sung.
const WIDE: f32 = 560.0;
/// How high the music is on a panel, and how much larger everything on it is across from the bar, to go with the lines.
const MUSIC: f32 = 116.0;
const LARGER: f32 = 1.25;
/// How high the card is, and how high when it is pulled out. The same without words, when there is nothing to pull out.
pub fn aloft_heights(st: &State) -> (f32, f32) {
    let h = RIM * 2.0 + MUSIC * LARGER;
    if has_words(st) {
        (h + SUNG_H[0], h + SUNG_H[1])
    } else {
        (h, h)
    }
}
fn has_words(st: &State) -> bool {
    st.lyrics.as_ref().is_some_and(|l| !l.is_empty())
}
/// How high it is now, if nobody is pulling.
pub fn aloft_height(st: &State) -> f32 {
    let (short, long) = aloft_heights(st);
    if st.aloft.is_some_and(|a| a.long) {
        long
    } else {
        short
    }
}
pub fn aloft_size(st: &State, ctx: Ctx) -> (f32, f32) {
    (WIDE.min(ctx.w - 48.0), aloft_height(st))
}
/// How much black or white it takes over a picture as dark and as bright as that, so that no part of it comes too close to the
/// colour of the letters.
fn veil(dark: bool, (darkest, brightest): (f32, f32)) -> f32 {
    let (far, most) = if dark { (brightest, 0.32) } else { (1.0 - darkest, 0.2) };
    (1.0 - most / far.max(most)).max(0.3)
}
/// The music across from the bar, open, on the blurred picture of the song.
pub fn aloft(ui: &mut Ui) {
    let (st, c, all) = (ui.st, ui.c, ui.p.area());
    let radius = super::radius(st, &What::Aloft(true), (all.w, all.h));
    let mist = st.mist.as_ref().filter(|m| st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, &m.cover)));
    match mist.filter(|_| c.edge.is_none()) {
        Some(m) => {
            ui.p.image(&m.picture, all, radius, 1.0);
            // Whatever the picture is like, one has to be able to read on it.
            ui.p.fill(all, radius, if c.dark { Color::BLACK } else { Color::WHITE }.alpha(veil(c.dark, m.range)));
        }
        None => ui.wash(all, radius, music_color(st), 0.07),
    }
    let tall = aloft_height(st);
    // A click beside its keys makes it a pill again.
    ui.spot(rect(0.0, 0.0, all.w, tall), tr("Close"), 0.0, Act::Aloft(false)).glow = None;
    let mut a = all.inset(RIM, RIM);
    media(ui, a.cut_top(MUSIC * LARGER), true);
    let (Some(lines), Some(t), true) = (&st.lyrics, st.music(), has_words(st)) else { return };
    let long = st.aloft.is_some_and(|a| a.long);
    let a = a.inset(BESIDE - RIM, 0.0);
    let (sizes, rows) = (LETTERS[long as usize], ROWS[long as usize]);
    let (before, after) = if long { (2, 2) } else { (0, 1) };
    let near = smooth_core::lyrics::around(lines, t.now(), before, after);
    // Broken where it has to be in its largest letters, so that a line has the same rows wherever it is.
    let near = near.iter().map(|n| {
        let text = if n.text.is_empty() { "♪" } else { n.text };
        let broken = smooth_core::lyrics::in_two(text, a.w, |s| ui.p.measure(s, sizes[0], 600));
        let h = rows[(n.place != 0) as usize][broken.contains('\n') as usize];
        (n.place, n.id, text, broken, h)
    });
    let near: Vec<_> = near.collect();
    // Where each line begins. One that has no room left is not there.
    let mut at = vec![];
    if long {
        let middle = rows[0][1];
        for side in [-1, 1] {
            let mut room = ASIDE;
            let mut there: Vec<_> = (1..=2).filter_map(|n| near.iter().find(|l| l.0 == n * side)).collect();
            there.retain(|l| {
                let fits = l.4 <= room;
                room -= if fits { l.4 } else { room };
                fits
            });
            let gap = (ASIDE - there.iter().map(|l| l.4).sum::<f32>()) / 2.0;
            let mut far = 0.0;
            for l in there {
                far += gap;
                at.push((l.0, if side < 0 { ASIDE - far - l.4 } else { ASIDE + middle + far }));
                far += l.4;
            }
        }
        at.extend(near.iter().filter(|l| l.0 == 0).map(|l| (0, ASIDE + (middle - l.4) / 2.0)));
    } else {
        let mut y = 1.0;
        for l in near.iter().filter(|l| l.0 >= 0) {
            if y + l.4 <= SUNG_H[0] - 4.0 {
                at.push((l.0, y));
            }
            y += l.4;
        }
    }
    let mut sung = vec![];
    for (place, id, text, broken, h) in near {
        let Some((_, y)) = at.iter().find(|p| p.0 == place) else { continue };
        let r = rect(a.x, a.y + y, a.w, h);
        // Drawn out, one can go to any of them.
        if let Some(l) = usize::try_from(id).ok().and_then(|i| lines.get(i)).filter(|_| long && t.can_seek) {
            ui.spot(r, text, 10.0, Act::Seek(l.at));
        }
        let (size, weight) = (sizes[(place != 0) as usize], if place == 0 { 600 } else { 400 });
        let color = match place {
            0 => c.text,
            1 | -1 => c.dim.alpha(c.dim.a * 0.8),
            _ => c.dim.alpha(c.dim.a * 0.55),
        };
        sung.push(Sung { id, r, text: broken, style: Ui::style(size, weight, color, Align::Center) });
    }
    ui.out.chorus = Some((rect(a.x, a.y, a.w, SUNG_H[1] - 6.0), sung));
    // As far around the corner as the glass is.
    let d = radius.max(20.0);
    ui.out.grip = Some((all.w - d, d, d));
    let hold = ui.fixed(rect(all.w - d - 4.0, tall - d - 4.0, d, d), all);
    ui.spot(hold, tr("Lyrics"), d / 2.0, Act::Stretch).role = Role::Toggle(long);
}
fn no_words(ui: &mut Ui, list: Rect) {
    let st = ui.st;
    // Until there is an answer it only says whose words they are going to be.
    let title = if st.lyrics.is_some() { tr("No lyrics for this song") } else { st.track.as_ref().map_or("", |t| &t.title) };
    ui.empty(list, g::TEXT, title, tr("They come from lrclib.net"));
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let parts = parts(st, ui.ctx);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(50.0);
    a.cut_top(12.0);
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 30.0, 600) + 6.0;
    ui.right(&time, head.cut_right(w), 30.0, 600, c.text);
    head.cut_right(10.0);
    ui.text(&greeting(st), rect(head.x, head.y + 2.0, head.w, 26.0), 19.0, 600, c.text);
    let mut date = capital(&st.long_date(st.today()));
    if let Some(d) = st.second(st.today()) {
        date += &format!(" · {}", d.full);
    }
    ui.text(&date, rect(head.x, head.y + 28.0, head.w, 18.0), 12.5, 400, c.dim);

    if parts.media {
        media(ui, a.cut_top(MUSIC), false);
        a.cut_top(10.0);
    }
    if parts.timer {
        timer(ui, a.cut_top(52.0));
        a.cut_top(10.0);
    }
    if let (Some(on), Some(height)) = (tab(st), parts.list) {
        if tabs(st).len() > 1 {
            let items: Vec<_> = tabs(st)
                .into_iter()
                .map(|t| {
                    let (name, n) = match t {
                        Tab::Stash => (tr("Stash"), 0),
                        Tab::Todo => (tr("To do"), st.todos.iter().filter(|t| !t.done).count() + planned(st).iter().filter(|p| !p.past).count()),
                        Tab::Notes => (tr("Notifications"), st.unread()),
                        Tab::Lyrics => (tr("Lyrics"), 0),
                    };
                    (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on, Act::Tab(t))
                })
                .collect();
            ui.segments(a.cut_top(36.0), &items);
            a.cut_top(10.0);
        }
        let mut list = a.cut_top(height);
        a.cut_top(10.0);
        if on == Tab::Todo {
            ui.field(list.cut_bottom(36.0), Field::Todo, tr("Add a to-do"), Some(g::ADD), 13.0);
            list.cut_bottom(6.0);
        }
        let rows = rows(st, on);
        if on == Tab::Notes && rows > 0 {
            ui.button(list.cut_bottom(28.0).center(170.0, 28.0), None, tr("Clear everything"), Kind::Quiet, Act::NotesClear);
            list.cut_bottom(6.0);
        }
        if rows == 0 {
            match on {
                Tab::Stash => ui.empty(list, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you")),
                Tab::Todo => ui.empty(list, g::TODO, tr("All done"), tr("Write down what you must not forget")),
                Tab::Notes if st.notes_denied => {
                    ui.empty(rect(list.x, list.y, list.w, list.h - 40.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
                    let b = rect(list.cx() - 80.0, list.bottom() - 44.0, 160.0, 32.0);
                    ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
                }
                Tab::Notes => ui.empty(list, g::BELL, tr("No notifications"), tr("Enjoy the quiet")),
                Tab::Lyrics => no_words(ui, list),
            }
        } else {
            let extra = if on == Tab::Stash { 34.0 } else { 0.0 };
            ui.out.body = Some((list, rows as f32 * row_height(on) + extra));
        }
    }
    if st.cfg.home.calendar {
        calendar(ui, a, parts.events, None);
    }
}

/// How many weeks the calendar of the clock shows: always as many as the longest month has, so that it stays as it is while
/// one turns its leaves.
const WEEKS: usize = 6;
fn month_events(st: &State, ctx: Ctx) -> (usize, f32) {
    let names = holidays::on(st.day).len() as f32 * NAME;
    let rest = PAD + 34.0 + 22.0 + WEEKS as f32 * 40.0 + names + 8.0 + 8.0 + 40.0 + PAD - 4.0;
    let most = ((crate::layout::room(st, ctx) - rest) / EVENT).max(1.0) as usize;
    let n = st.agenda(st.day).len().clamp(1, EVENTS).min(most);
    (n, rest + n as f32 * EVENT)
}
pub fn month_size(st: &State, ctx: Ctx) -> (f32, f32) {
    if st.wide {
        return super::planner::size(st, ctx);
    }
    (384.0, month_events(st, ctx).1)
}
/// The month on its own, for the clock.
pub fn month(ui: &mut Ui) {
    if ui.st.wide {
        return super::planner::draw(ui);
    }
    let a = ui.area.inset(PAD, PAD);
    calendar(ui, a, month_events(ui.st, ui.ctx).0, Some(WEEKS));
}

fn player_target(st: &State, source: &str) -> Option<Act> {
    if source.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    if let Some(id) = smooth_core::tasks::media_owner(source, windows) {
        return Some(Act::App(id.to_owned()));
    }
    let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
    let idx = smooth_core::tasks::media_app(source, &apps)?;
    Some(Act::Launch(st.apps[idx].id.clone()))
}

/// The name of a program that plays. Some go by a file, others by a number.
pub fn player_name(st: &State, source: &str) -> String {
    match player_target(st, source) {
        Some(Act::App(id) | Act::Launch(id)) => st.app_name(&id),
        _ => st.app_name(source),
    }
}

/// `aloft`: across from the bar, where the card has a picture behind it and the words below.
fn media(ui: &mut Ui, r: Rect, aloft: bool) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let tint = music_color(st);
    let open = player_target(st, &t.app).map(|act| match act {
        Act::App(id) => Act::Playing(id),
        other => other,
    });
    if !aloft {
        ui.wash(r, 18.0, tint, 0.07);
    }
    let k = if aloft { LARGER } else { 1.0 };
    let mut a = r.inset(12.0 * k, 12.0 * k);
    let cover = a.cut_left(92.0 * k);
    match &st.cover {
        Some(p) => ui.p.image(&p.1, cover, 13.0 * k, 1.0),
        None => {
            ui.plate(cover, 13.0 * k, c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(44.0 * k, 44.0 * k));
        }
    }
    if let Some(act) = &open {
        let s = ui.spot(cover, tr("Open"), 13.0 * k, act.clone());
        s.detail = t.title.clone();
    }
    a.cut_left(14.0 * k);
    let mut top = a.cut_top(40.0 * k);
    // The buttons beside the title.
    let beside = |b: Rect| rect(b.x, b.y - 3.0 * k, 28.0 * k, 28.0 * k);
    if t.sources > 1 {
        use smooth_platform::media::Cmd;
        // With a dot for each, one goes straight to the right one. A long row of them says nothing.
        let dots = if t.sources <= 5 { t.sources } else { 0 };
        let b = top.cut_right((dots as f32 * 13.0).max(30.0) * k);
        ui.icon_button_of(15.0 * k, beside(rect(b.cx() - 14.0 * k, b.y, 0.0, 0.0)), g::CAST, tr("Another player"), Act::Media(Cmd::Source(t.source.map_or(0, |i| (i + 1) % t.sources))));
        for i in 0..dots {
            let r = rect(b.cx() + (i as f32 - dots as f32 / 2.0) * 13.0 * k, b.y + 25.0 * k, 13.0 * k, 15.0 * k);
            let on = t.source == Some(i);
            ui.p.circle(r.cx(), r.cy(), if on { 3.0 } else { 2.5 } * k, if on { c.text } else { c.faint });
            let who = st.players.get(i).filter(|_| st.players.len() == t.sources).map(|p| player_name(st, &p.app));
            let s = ui.spot(r, who.as_deref().unwrap_or(tr("Another player")), 6.5 * k, Act::Media(Cmd::Source(i)));
            s.role = Role::Toggle(on);
            s.tip = who;
        }
        top.cut_right(6.0 * k);
    }
    if has_lyrics(st) && !aloft {
        let on = tab(st) == Some(Tab::Lyrics);
        let b = beside(top.cut_right(34.0));
        if on {
            ui.p.fill(b, 14.0, tint.alpha(0.3));
        }
        let back = tabs(st).first().copied().unwrap_or_default();
        ui.icon_button(b, g::TEXT, tr("Lyrics"), Act::Tab(if on { back } else { Tab::Lyrics })).role = Role::Toggle(on);
    }
    if let Some(on) = st.repeats().filter(|_| aloft) {
        let b = beside(top.cut_right(34.0 * k));
        if on {
            ui.p.fill(b, 14.0 * k, c.text.alpha(0.16));
        }
        let s = ui.icon_button_of(15.0 * k, b, g::REPEAT_ONE, tr("Repeat this song"), Act::Again);
        s.role = Role::Toggle(on);
        if on {
            ui.p.icon(g::REPEAT_ONE, b, 15.0 * k, c.text);
        }
    }
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0 * k), 14.5 * k, 600, c.text);
    ui.text(artist, rect(top.x, top.y + 20.0 * k, top.w, 18.0 * k), 12.5 * k, 400, c.dim);
    // There a click on the name is one on the card.
    if let Some(act) = open.filter(|_| !aloft) {
        let tw = ui.p.measure(&t.title, 14.5, 600).max(ui.p.measure(artist, 12.5, 400));
        let hit = rect(top.x - 4.0, top.y, (tw + 8.0).min(top.w + 4.0), top.h);
        let s = ui.spot(hit, tr("Open"), 8.0, act);
        s.detail = t.title.clone();
    }
    let mut keys = a.cut_bottom(32.0 * k);
    let now = t.now();
    if t.duration > 0.0 {
        // A song runs from left to right in every language.
        let mut ends = [now, t.duration].map(|s| countdown(s as i64));
        let w = ui.p.measure(&ends[1], 11.5 * k, 400) + 10.0 * k;
        if st.rtl {
            ends.reverse();
        }
        let mut row = rect(a.x, a.y + 3.0 * k, a.w, 14.0 * k);
        ui.text(&ends[0], row.cut_left(w), 11.5 * k, 400, c.dim);
        ui.right(&ends[1], row.cut_right(w), 11.5 * k, 400, c.dim);
        let line = row;
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        let v = (now / t.duration) as f32;
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(ui.fixed(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), bar), 2.0, tint);
        if t.can_seek {
            ui.p.circle(ui.fixed(rect(bar.x + bar.w * v, bar.y, 0.0, 4.0), bar).x, bar.cy(), 5.0 * k, tint.mix(c.text, 0.3));
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
    }
    use smooth_platform::media::Cmd;
    transport_keys(ui, k, keys.cut_left(128.0 * k), t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
    keys.cut_left(18.0 * k);
    loudness(ui, k, keys);
}
/// The volume of the computer: the same number as in the quick settings and in Windows. `k`: how much larger than usual.
fn loudness(ui: &mut Ui, k: f32, mut r: Rect) {
    let st = ui.st;
    let v = if st.sound.muted { 0.0 } else { st.sound.volume };
    let icon = ui.icon_button_of(15.0 * k, r.cut_left(28.0 * k).center(28.0 * k, 28.0 * k), super::bar::volume_glyph(st), if st.sound.muted { tr("Unmute") } else { tr("Mute") }, Act::Mute);
    icon.role = Role::Toggle(st.sound.muted);
    // No higher than this, however large the rest is: a higher slider counts as one of the thick ones.
    let spot = ui.gauge(rect(r.x + 4.0, r.y, r.w - 10.0, r.h).center(r.w - 10.0, 24.0), v, tr("Volume"), Slide::Volume);
    spot.tip = Some(super::bar::percent(v));
}

/// `k`: how much larger than usual.
pub(super) fn transport_keys(
    ui: &mut Ui,
    k: f32,
    keys: Rect,
    playing: bool,
    prev: Option<smooth_platform::media::Cmd>,
    toggle: Option<smooth_platform::media::Cmd>,
    next: Option<smooth_platform::media::Cmd>,
) {
    let c = ui.c;
    let m = keys.center(128.0 * k, 32.0 * k);
    // They point along the song, so they stay in their order.
    let [p, t, n] = [0.0, 48.0, 96.0].map(|x| ui.fixed(rect(m.x + x * k, m.y, 32.0 * k, 32.0 * k), m));
    if let Some(cmd) = prev {
        ui.icon_button_of(15.0 * k, p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(t.cx(), t.cy(), 16.0 * k, c.text);
        let ink = match c.edge {
            Some(_) => c.solid,
            None if c.dark => smooth_core::color::rgb(0x111114),
            None => smooth_core::color::Color::WHITE,
        };
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, t, 14.0 * k, ink);
        ui.spot(t, if playing { tr("Pause") } else { tr("Play") }, 16.0 * k, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button_of(15.0 * k, n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(10.0, 9.0);
    if let Some(t) = &st.timer {
        let (time, full) = t.shown();
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, full, c.accent, c.track);
        a.cut_left(10.0);
        ui.text(&time, a.cut_left(86.0), 20.0, 600, c.text);
        ui.icon_button(a.cut_right(34.0), g::CLOSE, tr("End"), Act::TimerStop);
        a.cut_right(4.0);
        let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.icon_button(a.cut_right(34.0), gl, l, Act::TimerPause);
        let what = match t {
            t if t.focus => tr("Focus: alerts are quiet"),
            t if t.counts_up() => tr("Stopwatch"),
            _ => tr("Timer"),
        };
        ui.text(what, a, 12.5, 400, c.dim);
        return;
    }
    let label = format!("{} {}", tr("Focus"), st.cfg.home.focus_minutes);
    let focus = a.cut_right((ui.p.measure(&label, 13.0, 600) + 40.0).max(118.0));
    ui.button(focus, Some(g::FOCUS), &label, Kind::Primary, Act::Focus);
    a.cut_right(8.0);
    // A time that was typed can be started without Enter too, and has more room.
    if st.drafts.get(&Field::Timer).is_some_and(|t| !t.composing() && smooth_core::quickadd::duration(&t.text).is_some()) {
        ui.icon_button(a.cut_right(34.0), g::PLAY, tr("Set a timer"), Act::Submit(Field::Timer));
    } else {
        for n in st.cfg.home.timers.into_iter().rev() {
            let label = format!("{n} {}", tr("min"));
            let w = (ui.p.measure(&label, 13.0, 600) + 24.0).max(55.0);
            ui.button(a.cut_right(w), None, &label, Kind::Normal, Act::Timer(n * 60)).label = format!("{} {label}", tr("Timer"));
            a.cut_right(6.0);
        }
    }
    ui.spot(a, tr("Set a timer"), 10.0, Act::Field(Field::Timer)).role = Role::Field;
    ui.icon_button(a.cut_left(24.0).center(28.0, 28.0), g::TIMER, tr("Stopwatch"), Act::Stopwatch).tip = Some(tr("Stopwatch").into());
    a.cut_left(4.0);
    ui.edit(a, Field::Timer, tr("Timer: 1h 30…"), 13.0);
}

/// Something the calendar has for today, as it stands among what is to do.
struct Planned {
    title: String,
    /// How often it comes, and when it is.
    about: String,
    again: bool,
    past: bool,
}
fn planned(st: &State) -> Vec<Planned> {
    let today = st.today();
    let list = st.agenda(today);
    let times = times(st, today, &list);
    list.into_iter()
        .zip(times)
        .map(|((_, end, title, _, own, _), (all_day, when))| {
            let how = own.and_then(|i| st.own.get(i)).map(|e| e.repeat).filter(|r| !r.never());
            let about = format!("{} · {when}", how.map_or(tr("Calendar"), super::menu::how_often));
            Planned { title, about, again: how.is_some(), past: !all_day && end < st.now }
        })
        .collect()
}
fn rows(st: &State, t: Tab) -> usize {
    match t {
        Tab::Stash => st.stash.items.len(),
        // What the calendar has for today comes first.
        Tab::Todo => planned(st).len() + st.todos.len(),
        Tab::Lyrics => st.lyrics.as_ref().map_or(0, |l| l.len()),
        Tab::Notes => st.note_rows().len(),
    }
}
fn row_height(t: Tab) -> f32 {
    match t {
        Tab::Stash => 46.0,
        Tab::Todo => 36.0,
        Tab::Notes => 62.0,
        Tab::Lyrics => 34.0,
    }
}
pub fn ago(st: &State, utc: i64) -> String {
    let s = (super::bar::utc(st) - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} {}", s / 60, tr("min")),
        3600..=86399 => format!("{} {}", s / 3600, tr("h")),
        _ => smooth_core::i18n::plural((s / 86400) as u64, "day", "days"),
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = tab(st) else { return };
    let mut a = ui.p.area();
    let h = row_height(t);
    match t {
        Tab::Stash => {
            for i in &st.stash.items {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let title = super::clips::title(i);
                let sub = if matches!(i.kind, StashKind::Code { .. }) { super::clips::about(i) } else { String::new() };
                let s = ui.spot(hit, &pair(tr("Copy"), &title), 12.0, Act::StashCopy(i.id));
                s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
                s.take = Some(i.id);
                r.cut_left(6.0);
                super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
                if i.pinned {
                    ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
                }
                ui.right(&ago(st, i.at), r.cut_right(58.0), 11.5, 400, c.faint);
                r.cut_right(8.0);
                if sub.is_empty() {
                    ui.p.verbatim(|| ui.text(&title, r, 13.0, 400, c.text));
                } else {
                    ui.p.verbatim(|| ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text));
                    ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), 11.5, 400, c.dim);
                }
            }
            let [more, clear] = a.center(a.w.min(340.0), 28.0).columns(2, 8.0)[..] else { return };
            ui.button(more, None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
            ui.button(clear, None, tr("Clear everything"), Kind::Quiet, Act::StashClear);
        }
        Tab::Todo => {
            // To where it can be changed: the calendar on this panel, or the one of the clock.
            let there = || if st.cfg.home.calendar { Act::Day(st.today()) } else { Act::Open(What::Calendar) };
            for p in planned(st) {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                ui.spot(hit, &p.title, 10.0, there()).detail = p.about.clone();
                r.cut_left(8.0);
                ui.p.icon(if p.again { g::REPEAT } else { g::CALENDAR }, r.cut_left(20.0), 14.0, if p.past { c.faint } else { c.accent });
                r.cut_left(10.0);
                r.cut_right(8.0);
                let w = (ui.p.measure(&p.about, 12.0, 600) + 2.0).min(r.w * 0.6);
                ui.right(&p.about, r.cut_right(w), 12.0, 600, if p.past { c.faint } else { c.accent });
                r.cut_right(10.0);
                ui.text(&p.title, r, 13.0, 400, if p.past { c.faint } else { c.text });
            }
            for (i, t) in st.todos.iter().enumerate() {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let s = ui.spot(hit, &t.text, 10.0, Act::TodoDone(i));
                s.role = Role::Toggle(t.done);
                r.cut_left(8.0);
                let b = r.cut_left(20.0).center(18.0, 18.0);
                if t.done {
                    ui.p.fill(b, 6.0, c.accent);
                    ui.p.icon(g::CHECK, b, 11.0, c.on_accent);
                } else {
                    ui.p.stroke(b, 6.0, 1.6, c.faint);
                }
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
                ui.text(&t.text, r, 13.0, 400, if t.done { c.faint } else { c.text });
            }
        }
        Tab::Lyrics => {
            let now = st.line();
            let seek = st.track.as_ref().is_some_and(|t| t.can_seek);
            for (i, l) in st.lyrics.iter().flat_map(|l| l.iter()).enumerate() {
                let r = a.cut_top(h);
                let words = if l.text.is_empty() { "♪" } else { &l.text };
                if i == now.unwrap_or(0) {
                    ui.out.centre = Some(r);
                }
                if seek {
                    ui.spot(r.inset(0.0, 1.0), words, 10.0, Act::Seek(l.at));
                }
                let (size, weight, color) = if now == Some(i) { (14.5, 600, c.text) } else { (13.5, 400, c.dim) };
                ui.text(words, r.inset(12.0, 0.0), size, weight, color);
            }
        }
        Tab::Notes => {
            let rows = st.note_rows();
            if let Some(first) = rows.iter().position(|r| r.open) {
                let n = rows.iter().filter(|r| r.open).count();
                ui.plate(rect(a.x, a.y + first as f32 * h + 1.0, a.w, n as f32 * h - 2.0), 12.0, c.card);
            }
            for row in rows {
                let n = &st.notes[row.i];
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                ui.spot(hit, &pair(n.whole_sender(), format!("{}. {}", n.title, n.body)), 12.0, Act::NoteOpen(n.id)).alt = super::note::about(st, n, false).unwrap_or(Act::None);
                r.cut_left(8.0);
                ui.sender(n, r.cut_left(34.0).center(32.0, 32.0));
                r.cut_left(10.0);
                let close = r.cut_right(30.0).center(28.0, 28.0);
                if row.open || row.behind.is_empty() {
                    ui.icon_button(close, g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
                } else {
                    ui.icon_button(close, g::CLOSE, tr("Dismiss all"), Act::NotesDismiss(std::iter::once(n.id).chain(row.behind.iter().copied()).collect()));
                }
                ui.right(&ago(st, n.at), rect(r.right() - 60.0, r.y + 8.0, 56.0, 16.0), 11.5, 400, c.faint);
                ui.headline(&n.title, n.source.as_deref(), rect(r.x, r.y + 6.0, r.w - 64.0, 20.0), 13.0);
                let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
                let mut words = rect(r.x, r.y + 25.0, r.w, 32.0);
                if let Some(from) = row.group {
                    let b = words.cut_right(60.0);
                    let b = rect(b.x + 4.0, b.y + 3.0, 54.0, 24.0);
                    let label = if row.open { tr("Only the newest") } else { tr("Show all of them") };
                    ui.plate(b, 12.0, c.card);
                    ui.p.icon(if row.open { g::UP } else { g::DOWN }, rect(b.right() - 24.0, b.y, 20.0, b.h), 10.0, c.dim);
                    ui.right(&format!("+{}", row.behind.len()), rect(b.x, b.y, b.w - 26.0, b.h), 11.5, 600, c.dim);
                    ui.spot(b, label, 12.0, Act::Unfold(from)).detail = n.app.clone();
                }
                ui.p.text(&body, words, smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
            }
        }
    }
}

/// `fixed`: so many weeks of the whole month, whatever is chosen for the panel of the pill.
fn calendar(ui: &mut Ui, mut a: Rect, events: usize, fixed: Option<usize>) {
    let (st, c) = (ui.st, ui.c);
    let (whole, weeks) = (fixed.is_some() || st.month, fixed.unwrap_or_else(|| weeks(st)));
    let today = st.today();
    ui.out.leaves = Some(rect(a.x, a.y, a.w, 34.0 + 22.0 + weeks as f32 * 40.0));
    let mut head = a.cut_top(34.0);
    let step = |n: i64| Act::Day(st.leaf(n, whole));
    if fixed.is_some() {
        ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::BIGGER, tr("Bigger calendar"), Act::Wide(true));
    }
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Later"), step(1));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), step(-1));
    if st.day != today {
        ui.button(head.cut_right(68.0).inset(2.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    let title = st.month_year(st.day);
    let w = ui.p.measure(&title, 14.0, 600) + 34.0;
    let mut t = head.cut_left(w);
    if fixed.is_none() {
        ui.spot(t.inset(-4.0, 3.0), tr("Whole month"), 9.0, Act::Month).role = Role::Toggle(st.month);
        ui.p.icon(if st.month { g::UP } else { g::DOWN }, t.cut_right(20.0), 10.0, c.dim);
        head.cut_left(8.0);
    }
    ui.text(&title, t, 14.0, 600, c.text);
    // What the chosen day is called in the second calendar, if that fits.
    if let Some(d) = st.second(st.day).filter(|d| ui.p.measure(&d.full, 12.0, 400) <= head.w) {
        ui.text(&d.full, head, 12.0, 400, c.faint);
    }

    let (from, len) = st.month_of(st.day);
    let first = if whole { from } else { st.day }.week_start(st.first_day());
    let names = a.cut_top(22.0).columns(7, 4.0);
    for (i, r) in names.into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 11.5, 400, c.faint);
    }
    for week in 0..weeks {
        for (i, r) in a.cut_top(40.0).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let on = d == st.day;
            let q = r.center(36.0, 36.0);
            if on {
                ui.p.fill(q, 12.0, c.accent);
            } else if d == today {
                ui.p.stroke(q, 12.0, 1.5, c.accent);
            }
            let special = holidays::on(d);
            let col = match number_color(&c, &special) {
                _ if on => c.on_accent,
                _ if whole && !(0..len).contains(&(d.days() - from.days())) => c.faint,
                Some(col) => col,
                None => c.text,
            };
            let mut number = rect(q.x, q.y - 1.0, q.w, q.h - 4.0);
            let mut dots = q.bottom() - 6.5;
            let mut detail = vec![];
            // The day of the second calendar goes between the two, so that the month needs no more room.
            if let Some(o) = st.second(d) {
                number.y -= 4.5;
                dots += 2.5;
                let color = if on || col == c.faint {
                    col
                } else if o.marked(st.cfg.general.second_calendar) {
                    c.accent
                } else {
                    c.dim
                };
                // The first of a month says which one it is.
                let short = if o.first() && ui.p.measure(&o.title, 9.0, 400) <= r.w { &o.title } else { &o.number };
                ui.center(short, rect(r.x, q.y + 18.0, r.w, 12.0), 9.0, 400, color);
                detail.push(o.full.clone());
            }
            ui.center(&st.day_number(d), number, 13.5, 600, col);
            let n = st.count(d, 3);
            for k in 0..n {
                ui.p.circle(q.cx() + (k as f32 - (n as f32 - 1.0) / 2.0) * 5.0, dots, 1.7, if on { c.on_accent } else { c.accent });
            }
            detail.extend(special.iter().map(Holiday::name));
            let spot = ui.spot(q, &st.long_date(d), 12.0, Act::AddTo(d));
            spot.role = Role::Radio(on);
            spot.detail = detail.join(", ");
        }
    }
    if fixed.is_some() {
        for h in &holidays::on(st.day) {
            ui.text(&h.name(), a.cut_top(NAME).inset(4.0, 0.0), 12.5, 600, day_color(&c, h));
        }
    }
    a.cut_top(8.0);
    let list = a.cut_top(events as f32 * EVENT);
    match st.agenda(st.day).len() {
        0 => ui.text(tr("Nothing planned"), list.inset(4.0, 0.0), 13.0, 400, c.dim),
        n => ui.out.day = Some((list, n as f32 * EVENT)),
    }
    a.cut_top(8.0);
    let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field(a.cut_top(40.0), Field::Agenda, hint, Some(g::ADD), 13.0);
}

/// Holidays are orange and the days of mathematics blue, whatever the accent is. A contrast theme has colours of its own.
pub fn day_color(c: &Palette, h: &Holiday) -> Color {
    match (h.maths(), c.dark) {
        (maths, _) if c.edge.is_some() => {
            if maths {
                c.accent
            } else {
                c.text
            }
        }
        (true, true) => rgb(0x60a5fa),
        (true, false) => rgb(0x2563eb),
        (false, _) => orange(c.dark),
    }
}
pub fn orange(dark: bool) -> Color {
    rgb(if dark { 0xfb923c } else { 0xc2410c })
}
/// The colour of the number of a day with these: that of mathematics if it is among them.
pub fn number_color(c: &Palette, all: &[Holiday]) -> Option<Color> {
    all.iter().find(|h| h.maths()).or(all.first()).map(|h| day_color(c, h))
}
/// When what is planned on a day is there, and whether that is all day.
pub fn times(st: &State, day: Date, list: &[Entry]) -> Vec<(bool, String)> {
    list.iter()
        .map(|(start, end, _, _, own, _)| match part(*start, *end, day) {
            Part::Whole => (true, tr("All day").into()),
            // One of your own without a time is kept at midnight.
            Part::From(0) if own.is_some() => (true, tr("All day").into()),
            Part::From(m) => (false, st.clock(m)),
            Part::Until(m) => (false, format!("– {}", st.clock(m))),
        })
        .collect()
}

/// Where a row of the list of the day is.
pub fn day_row(w: f32, i: usize) -> Rect {
    rect(0.0, i as f32 * EVENT, w, EVENT)
}
/// The list of the day, which scrolls when it is long.
pub fn day(ui: &mut Ui) {
    let (st, c, w) = (ui.st, ui.c, ui.p.area().w);
    let list = st.agenda(st.day);
    let times = times(st, st.day, &list);
    // The titles stay in line, also behind a long time.
    let wide = times.iter().map(|t| ui.p.measure(&t.1, 12.5, 600) + 8.0).fold(62.0, f32::max);
    for (i, ((_, end, title, place, own, link), (all_day, when))) in list.iter().zip(&times).enumerate() {
        let mut r = day_row(w, i).inset(0.0, 2.0);
        ui.plate(r, 11.0, c.card);
        let past = st.day < st.today() || !all_day && *end < st.now;
        ui.p.fill(rect(r.x + 7.0, r.y + 8.0, 3.0, r.h - 16.0), 1.5, if past { c.faint } else { c.accent });
        r.cut_left(18.0);
        ui.text(when, r.cut_left(wide), 12.5, 600, c.dim);
        if let Some(e) = own.and_then(|k| st.own.get(k)) {
            let once = e.repeat.never();
            let gone = if once { Act::EventDelete(e.clone()) } else { Act::Open(What::Menu(Menu::Forget(e.clone()))) };
            ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), gone);
            let q = r.cut_right(28.0).center(26.0, 26.0);
            let s = ui.spot(q, tr("Repeat"), 9.0, Act::Open(What::Menu(Menu::Repeat(e.clone()))));
            s.detail = super::menu::repeats(e, e.repeat);
            s.tip = Some(pair(tr("Repeat"), &s.detail));
            ui.p.icon(g::REPEAT, q, 12.0, if once { c.faint } else { c.accent });
        }
        if let Some(link) = link.as_ref().filter(|_| !past) {
            let w = ui.p.measure(tr("Join"), 12.5, 600) + 22.0;
            ui.button(r.cut_right(w + 5.0).center(w, 26.0), None, tr("Join"), Kind::Normal, Act::Join(link.clone())).detail = title.clone();
            r.cut_right(6.0);
        }
        let w = ui.p.measure(title, 13.0, 400).min(r.w);
        ui.text(title, r, 13.0, 400, if past { c.dim } else { c.text });
        if !place.is_empty() && r.w - w > 60.0 {
            ui.text(place, rect(r.x + w + 10.0, r.y, r.w - w - 18.0, r.h), 12.0, 400, c.faint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{screen, state, Easel};
    use smooth_core::config::Edge;
    use smooth_platform::media::Track;
    use smooth_platform::notify::Note;

    fn notes(n: u32) -> Vec<Note> {
        (1..=n)
            .map(|id| Note { id, app: "Mail".into(), aumid: String::new(), title: "Hi".into(), body: String::new(), at: 0, face: None, click: None, source: None, tray: None, asks: false })
            .collect()
    }

    #[test]
    fn the_card_and_its_letters_stay_as_large_whatever_is_sung() {
        let easel = Easel::new();
        let (sh, ctx) = (&easel.gfx.shared, screen(1080.0));
        let mut broken = 0;
        let mut st = state();
        let words = ["Lamps", "Swaying in the rain", "", "Waiting for a train that nobody has seen for almost a year", "Oh"];
        st.lyrics = Some(words.iter().zip(1..).map(|(w, i)| smooth_core::lyrics::Line { at: 10.0 * i as f64, text: w.to_string() }).collect());
        for long in [false, true] {
            st.aloft = Some(Aloft { monitor: 0, open: true, long });
            let wide = aloft_size(&st, ctx).0;
            for position in [0.0, 15.0, 25.0, 35.0, 45.0, 55.0] {
                st.track = Some(Track { position, ..crate::state::tests::track("player", false) });
                assert_eq!(aloft_size(&st, ctx).0, WIDE);
                let out = easel.draw(&st, ctx, (wide, aloft_heights(&st).1), aloft);
                let lines = &out.chorus.as_ref().unwrap().1;
                // The volume is a thin line, and is set where one points.
                assert!(out.spots.iter().any(|s| matches!(s.act, Act::Slide(Slide::Volume)) && s.r.h <= 26.0));
                let now = st.line().map_or(-1, |i| i as isize);
                for l in lines {
                    assert_eq!(l.style.size, LETTERS[long as usize][(l.id != now) as usize]);
                    assert!(sh.measure(&l.text, l.style.size, l.style.weight, None).0 <= l.r.w, "{}", l.text);
                    assert!(sh.measure(&l.text, l.style.size, l.style.weight, None).1 <= l.r.h + 0.5, "{}", l.text);
                    broken += l.text.contains('\n') as usize;
                    // Only the long form is for choosing, and before the first line there is nothing to go to.
                    let to = out.spots.iter().rfind(|s| s.r.contains(l.r.cx(), l.r.cy())).map(|s| &s.act);
                    match to {
                        Some(Act::Seek(at)) => assert!(long && *at == 10.0 * (l.id + 1) as f64),
                        other => assert!((!long || l.id < 0) && matches!(other, Some(Act::Aloft(false)))),
                    }
                }
            }
        }
        // Nobody can go anywhere in a song that cannot be moved, and no card is wider than the screen.
        st.track.as_mut().unwrap().can_seek = false;
        let out = easel.draw(&st, ctx, (800.0, aloft_heights(&st).1), aloft);
        assert!(!out.spots.iter().any(|s| matches!(s.act, Act::Seek(_))));
        assert!(broken > 0);
        // Two rows everywhere: they stay apart, and within the card.
        st.lyrics = Some((0..5).map(|i| smooth_core::lyrics::Line { at: 10.0 * i as f64, text: words[3].into() }).collect());
        for long in [false, true] {
            st.aloft = Some(Aloft { monitor: 0, open: true, long });
            st.track = Some(Track { position: 25.0, ..crate::state::tests::track("player", false) });
            let tall = aloft_height(&st);
            let mut lines = easel.draw(&st, ctx, (WIDE, tall), aloft).chorus.unwrap().1;
            lines.sort_by(|a, b| a.r.y.total_cmp(&b.r.y));
            assert!(lines.iter().any(|l| l.id == 2) && lines.windows(2).all(|l| l[0].r.bottom() <= l[1].r.y + 0.01));
            assert!(lines.last().unwrap().r.bottom() <= tall);
        }
        assert_eq!(aloft_size(&st, Ctx { w: 600.0, ..ctx }).0, 552.0);
    }
    #[test]
    fn letters_stand_out_on_every_cover() {
        for l in [0.0f32, 0.2, 0.5, 0.8, 1.0] {
            let on = |dark| (veil(dark, (l, l)), l * (1.0 - veil(dark, (l, l))));
            assert!(on(true).1 <= 0.321 && on(false).0 + on(false).1 >= 0.799, "{l}");
        }
        assert_eq!(veil(true, (0.1, 0.2)), 0.3);
    }
    #[test]
    fn many_notifications_do_not_push_the_button_to_clear_them_out_of_sight() {
        let easel = Easel::new();
        let mut st = state();
        st.tab = Tab::Notes;
        let clear = |out: &Out| out.spots.iter().find(|s| matches!(s.act, Act::NotesClear)).map(|s| s.r);
        let ctx = screen(1080.0);
        assert!(clear(&easel.draw(&st, ctx, size(&st, ctx), draw)).is_none(), "nothing to clear");
        st.notes = notes(5);
        let out = easel.draw(&st, ctx, size(&st, ctx), draw);
        let (list, total) = out.body.unwrap();
        assert!(clear(&out).unwrap().y >= list.bottom());
        assert!(clear(&easel.draw(&st, ctx, (list.w, total), body)).is_none(), "one is enough");
    }
    #[test]
    fn older_ones_of_a_sender_wait_behind_the_newest() {
        let easel = Easel::new();
        let (ctx, mut st) = (screen(1080.0), state());
        st.tab = Tab::Notes;
        st.notes = notes(5);
        assert_eq!(st.note_rows().len(), 5, "one sender needs no group");
        st.notes[1].app = "Clock".into();
        let shown = |st: &State| easel.draw(st, ctx, (420.0, 400.0), body).spots.iter().filter_map(|s| if let Act::NoteOpen(id) = s.act { Some(id) } else { None }).collect::<Vec<_>>();
        assert_eq!(shown(&st), [1, 2]);
        let all = easel.draw(&st, ctx, (420.0, 400.0), body).spots.into_iter().find_map(|s| if let Act::NotesDismiss(ids) = s.act { Some(ids) } else { None });
        assert_eq!(all, Some(vec![1, 3, 4, 5]), "what cannot be seen goes as well");
        st.unfolded = st.note_rows()[0].group.clone();
        assert_eq!(shown(&st), [1, 3, 4, 5, 2]);
    }
    #[test]
    fn a_typed_time_has_one_button_to_start_it() {
        let easel = Easel::new();
        let (ctx, mut st) = (screen(1080.0), state());
        st.drafts.insert(Field::Timer, smooth_core::edit::TextBox::new("1h 30"));
        let out = easel.draw(&st, ctx, size(&st, ctx), draw);
        let buttons: Vec<_> = out.spots.iter().filter(|s| s.label == tr("Set a timer") && s.role != Role::Field).map(|s| &s.act).collect();
        assert!(matches!(buttons[..], [Act::Submit(Field::Timer)]), "{} buttons", buttons.len());
    }
    #[test]
    fn the_list_grows_with_what_waits_in_it() {
        let mut st = state();
        st.cfg.home.calendar = true;
        let list = |st: &State, h: f32| parts(st, screen(h)).list.unwrap();
        let few = size(&st, screen(1080.0)).1;
        assert_eq!(list(&st, 1080.0), LIST + AIR);
        st.notes = notes(5);
        let five = 5.0 * row_height(Tab::Notes) + 34.0;
        assert_eq!((list(&st, 1080.0), size(&st, screen(1080.0)).1), (five + AIR, few + five - LIST));
        st.tab = Tab::Notes;
        assert_eq!(list(&st, 1080.0), five + AIR, "the tabs stay where they are, whichever is chosen");
        st.notes = notes(40);
        assert_eq!(list(&st, 1080.0), LIST_MOST + AIR);
        assert_eq!(list(&st, 680.0), LIST, "a low screen keeps it as it was");
    }
    #[test]
    fn what_is_planned_for_today_is_among_what_is_to_do() {
        use smooth_core::{
            repeat::Repeat,
            store::{OwnEvent, Todo},
        };
        let easel = Easel::new();
        let (ctx, mut st) = (screen(1080.0), state());
        (st.tab, st.cfg.home.todo) = (Tab::Todo, true);
        st.events.clear();
        let today = st.today();
        st.todos = vec![Todo { text: "Milk".into(), done: false, day: today }];
        let own = |title: &str, d: i64, repeat| OwnEvent { title: title.into(), start: today.add(d).at(0), repeat, until: None };
        st.own = vec![own("Walk", -3, Repeat::Day), own("Class", -7, Repeat::Week), own("Other class", -6, Repeat::Week), own("Trip", 0, Repeat::Never), own("Later", 1, Repeat::Day)];
        // Whichever day the calendar shows.
        st.day = today.add(6);
        let (list, total) = easel.draw(&st, ctx, size(&st, ctx), draw).body.unwrap();
        assert_eq!(total, 4.0 * row_height(Tab::Todo));
        let out = easel.draw(&st, ctx, (list.w, total), body);
        let of = |t: &str| out.spots.iter().find(|s| s.label == t).map_or(String::new(), |s| s.detail.clone());
        assert!(of("Walk").starts_with(tr("Every day")) && of("Class").starts_with(tr("Every week")) && of("Trip").starts_with(tr("Calendar")));
        for on in [true, false] {
            st.cfg.home.calendar = on;
            let out = easel.draw(&st, ctx, (list.w, total), body);
            let walk = &out.spots.iter().find(|s| s.label == "Walk").unwrap().act;
            assert!(if on { matches!(walk, Act::Day(d) if *d == today) } else { matches!(walk, Act::Open(What::Calendar)) });
        }
        assert!(of("Other class").is_empty() && of("Later").is_empty());
        assert_eq!(out.spots.iter().filter(|s| matches!(s.act, Act::TodoDone(0))).count(), 1);
    }
    #[test]
    fn every_event_of_a_full_day_can_be_reached() {
        let easel = Easel::new();
        let mut st = state();
        st.cfg.home.calendar = true;
        st.own = (8..15).map(|h| smooth_core::store::OwnEvent { title: "Lunch".into(), start: st.day.at(h * 60), repeat: Default::default(), until: None }).collect();
        let ctx = screen(1080.0);
        let (list, total) = easel.draw(&st, ctx, size(&st, ctx), draw).day.unwrap();
        assert_eq!((list.h, total), (4.0 * EVENT, 7.0 * EVENT));
        let rows = easel.draw(&st, ctx, (list.w, total), day).spots;
        assert_eq!(rows.iter().filter(|s| matches!(s.act, Act::EventDelete(_))).count(), 7);
        assert_eq!(rows.iter().filter(|s| matches!(s.act, Act::Open(What::Menu(Menu::Repeat(_))))).count(), 7);
    }
    #[test]
    fn the_month_of_the_clock_keeps_its_height() {
        let easel = Easel::new();
        let mut st = state();
        for h in [1080.0, 617.0, 540.0] {
            let ctx = screen(h);
            // Four, five and six weeks.
            let tall: Vec<f32> = [(2027, 2), (2026, 9), (2026, 8)]
                .map(|(y, m)| {
                    st.day = smooth_core::date::Date::new(y, m, 1);
                    month_size(&st, ctx).1
                })
                .into();
            assert!(tall.iter().all(|t| *t == tall[0] && *t <= crate::layout::room(&st, ctx)), "{tall:?} on {h}");
            let out = easel.draw(&st, ctx, month_size(&st, ctx), month);
            assert_eq!(out.spots.iter().filter(|s| matches!(s.role, Role::Radio(_))).count(), 42);
            assert!(out.spots.iter().any(|s| matches!(s.act, Act::Field(Field::Agenda)) && s.r.bottom() <= tall[0]));
        }
    }
    #[test]
    fn a_new_event_can_be_typed_on_a_low_screen() {
        let easel = Easel::new();
        let mut st = state();
        (st.cfg.home.calendar, st.cfg.bar.distance) = (true, 8.0);
        // Six weeks, and more on that day than is ever shown.
        st.day = smooth_core::date::Date::new(2026, 8, 14);
        st.own = (8..14).map(|h| smooth_core::store::OwnEvent { title: "Lunch".into(), start: st.day.at(h * 60), repeat: Default::default(), until: None }).collect();
        st.track = Some(smooth_platform::media::Track {
            app: String::new(),
            title: "Song".into(),
            artist: String::new(),
            cover: None,
            playing: false,
            position: 0.0,
            duration: 60.0,
            at: std::time::Instant::now(),
            can_next: false,
            can_prev: false,
            can_seek: false,
            repeat: None,
            source: Some(0),
            sources: 1,
        });
        // 1080 lines at 100, 125, 150, 175 and 200 %, and a small laptop.
        for h in [1080.0, 864.0, 768.0, 720.0, 617.0, 540.0] {
            for (month, floating, edge) in [false, true].into_iter().flat_map(|m| [(m, false, Edge::Bottom), (m, true, Edge::Bottom), (m, false, Edge::Left)]) {
                (st.month, st.cfg.bar.floating_panels, st.cfg.bar.edge) = (month, floating, edge);
                let ctx = screen(h);
                assert!(month || !crowded_out(&st, ctx), "only the month takes the place of the list");
                if !month && h < 730.0 {
                    continue;
                }
                let (w, tall) = size(&st, ctx);
                let field = easel.draw(&st, ctx, (w, tall), draw).spots.into_iter().find(|s| matches!(s.act, Act::Field(Field::Agenda))).unwrap().r;
                let room = crate::layout::room(&st, ctx);
                // Beside a floating bar the lowest screen cuts a little of its edge.
                assert!(field.h >= 36.0 && field.bottom() <= tall && field.bottom() - 8.0 <= room, "{field:?} in {tall} of {room} on {h}, month: {month}");
            }
        }
    }
}
