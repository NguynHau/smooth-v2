//! What each piece of glass shows. Views only read the state; clicking returns an `Act`.
pub mod bar;
pub mod clips;
pub mod home;
pub mod marks;
pub mod menu;
pub mod note;
pub mod planner;
pub mod quick;
pub mod settings;
pub mod start;
pub mod switcher;
pub mod until;
pub mod update;
pub mod welcome;
pub mod widgets;

use crate::state::*;
use crate::ui::{Ctx, Ui};
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island};
use smooth_core::rect;

/// Parts of the state. A view is painted again only when one of its parts changed.
pub mod topic {
    pub const CLOCK: u32 = 1;
    pub const MEDIA: u32 = 1 << 1;
    pub const SOUND: u32 = 1 << 2;
    pub const NET: u32 = 1 << 3;
    pub const POWER: u32 = 1 << 4;
    pub const CPU: u32 = 1 << 5;
    pub const APPS: u32 = 1 << 6;
    pub const ICONS: u32 = 1 << 7;
    pub const NOTES: u32 = 1 << 8;
    pub const TRAY: u32 = 1 << 9;
    pub const WEATHER: u32 = 1 << 10;
    pub const AGENDA: u32 = 1 << 11;
    pub const LISTS: u32 = 1 << 12;
    pub const TIMER: u32 = 1 << 13;
    pub const SEARCH: u32 = 1 << 14;
    pub const LIMITS: u32 = 1 << 15;
    pub const GITHUB: u32 = 1 << 16;
    pub const SCREEN: u32 = 1 << 17;
    pub const WALL: u32 = 1 << 18;
    pub const EDIT: u32 = 1 << 19;
    pub const PRIVACY: u32 = 1 << 20;
    pub const PILL: u32 = 1 << 21;
    pub const VIEW: u32 = 1 << 22;
    pub const UPDATE: u32 = 1 << 23;
    pub const PLAYERS: u32 = 1 << 24;
    pub const MEMORY: u32 = 1 << 25;
    pub const DISKS: u32 = 1 << 26;
    pub const TRAFFIC: u32 = 1 << 27;
    pub const GPU: u32 = 1 << 30;
    pub const STATS: u32 = CPU | MEMORY | DISKS | TRAFFIC | GPU;
    pub const KEYBOARD: u32 = 1 << 28;
    /// Another second on the clock of the bar.
    pub const SECOND: u32 = 1 << 29;
    pub const ALL: u32 = u32::MAX;
}

/// What a surface is called, for those who cannot see it.
pub fn title(st: &State, w: &What) -> String {
    use smooth_core::i18n::tr;
    match w {
        What::Home => tr("Home").into(),
        What::Player | What::Aloft(_) => tr("Music").into(),
        What::StartFolder(_) => st.start_folder().map_or_else(|| tr("Folder").into(), |f| f.name.clone()),
        What::Calendar => tr("Calendar").into(),
        What::Start => tr("Start").into(),
        What::Code => tr("Login code").into(),
        What::Clips => tr("Clipboard").into(),
        What::Shot => tr("Screenshot").into(),
        What::Update => tr("New version").into(),
        What::Ask => tr("Ask Claude").into(),
        What::Quick(_) => tr("Quick settings").into(),
        What::Weather => tr("Weather").into(),
        What::Windows(id) => st.app_name(id),
        What::Carried(w) => st.wins.iter().find(|x| x.hwnd == *w).map_or(String::new(), |x| x.title.clone()),
        What::Settings(_) => tr("Settings").into(),
        What::Welcome(_) => smooth_core::APP.into(),
        What::Switcher => tr("Switch windows").into(),
        What::Menu(Menu::Uninstall(id)) => menu::question(st, id),
        What::Menu(Menu::End(p)) => menu::ending(st, p),
        What::Menu(Menu::Reset(p)) => settings::reset(*p).0.into(),
        What::Menu(Menu::Keyboard) => tr("Keyboard language").into(),
        What::Menu(Menu::Desktops) => tr("Virtual desktops").into(),
        What::Menu(_) => tr("Menu").into(),
        What::Tip(t) => t.clone(),
        What::Note => tr("Notifications").into(),
        What::Island(i) | What::Widget(i) => settings::island_name(*i).into(),
    }
}

pub fn topics(w: &What) -> u32 {
    use smooth_core::config::Island as I;
    use topic::*;
    match w {
        What::Island(I::Pill) => PILL | MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | SOUND | LISTS | KEYBOARD | WEATHER,
        What::Island(I::Status) => CLOCK | SECOND | NET | SOUND | POWER | WEATHER | PRIVACY | KEYBOARD,
        What::Island(I::Tray) | What::Widget(I::Tray) => TRAY | ICONS,
        What::Island(I::ShowDesktop | I::Translate) => 0,
        What::Widget(I::Translate) => EDIT | VIEW,
        What::Island(I::Desktops) => APPS,
        What::Island(I::Apps) | What::Widget(I::Apps) => APPS | ICONS,
        What::Island(I::Memory) => MEMORY,
        What::Island(I::Cpu) => CPU,
        What::Island(I::Gpu) => GPU,
        What::Island(I::Disk) => DISKS,
        What::Island(I::Network) => TRAFFIC,
        What::Widget(I::Memory | I::Cpu | I::Gpu | I::Disk | I::Network) => STATS | ICONS,
        What::Island(I::Ai) | What::Widget(I::Ai) => LIMITS | CLOCK,
        What::Island(I::Github) | What::Widget(I::Github) => GITHUB,
        What::Island(I::ScreenTime) | What::Widget(I::ScreenTime) => SCREEN | ICONS | VIEW,
        What::Island(I::Wallpaper) | What::Widget(I::Wallpaper) => WALL | ICONS,
        What::Widget(_) => VIEW,
        What::Home => MEDIA | SOUND | TIMER | NOTES | ICONS | AGENDA | CLOCK | LISTS | EDIT | VIEW,
        What::Player => MEDIA | SOUND | ICONS | VIEW,
        What::Aloft(_) => MEDIA | SOUND | ICONS | VIEW | PILL,
        What::Start | What::StartFolder(_) => SEARCH | ICONS | APPS | EDIT | VIEW,
        What::Calendar => AGENDA | CLOCK | EDIT | VIEW,
        What::Code => PILL | VIEW,
        What::Clips => LISTS | ICONS | EDIT | VIEW | CLOCK,
        What::Shot => PILL | LISTS | ICONS | VIEW,
        What::Update => UPDATE | VIEW,
        What::Ask => EDIT | VIEW,
        What::Switcher => VIEW | ICONS | EDIT,
        What::Quick(_) => SOUND | NET | POWER | PRIVACY | TRAY | ICONS | VIEW | EDIT | TIMER,
        What::Weather => WEATHER | VIEW,
        What::Windows(_) => APPS | ICONS | PLAYERS | MEDIA,
        What::Carried(_) => APPS | ICONS,
        What::Menu(Menu::Keyboard) => VIEW | KEYBOARD,
        What::Menu(Menu::Desktops) => VIEW | APPS,
        What::Menu(_) => VIEW,
        What::Tip(_) => 0,
        What::Note => NOTES | ICONS,
        What::Settings(_) | What::Welcome(_) => VIEW | EDIT | ICONS | UPDATE | PLAYERS,
    }
}

/// What a surface is, in two parts: the panel around the list, and the list in it. The month
/// in Home is in neither: opening it only makes the panel taller, painted in place.
pub struct Key {
    shell: String,
    content: String,
}

/// How much of a surface a change replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The same list: paint in place.
    InPlace,
    /// The same panel, another list in it: the chrome stays, only the list cross-fades. An island and the calendar have no
    /// list: what is different on them cross-fades.
    Content,
    /// Another panel: the whole page cross-fades.
    Page,
}

pub fn change(old: &Key, new: &Key) -> Change {
    if old.shell != new.shell {
        Change::Page
    } else if old.content != new.content {
        Change::Content
    } else {
        Change::InPlace
    }
}

pub fn key(st: &State, w: &What, monitor: isize) -> Key {
    use smooth_core::config::Island as I;
    let (shell, content) = match w {
        What::Island(I::Pill) => (
            match st.pill(monitor) {
                Pill::Media => format!("m{}", st.track.as_ref().map_or("", |t| t.title.as_str())),
                Pill::Shot => format!("s{}", st.shot.map_or(0, |s| s.id)),
                Pill::Toast => st.toast.as_ref().map_or(String::new(), |t| format!("t{}{}", t.note.id, t.note.title)),
                Pill::Hint => st.hint.as_ref().map_or(String::new(), |h| format!("h{}{}", h.what, h.how)),
                Pill::Idle => format!("{:?}", st.cfg.pill.at_rest),
                p => format!("{p:?}"),
            },
            if st.pill(monitor) == Pill::Media { beside_the_cover(st, monitor) } else { "" }.to_string() + if st.pill_lies(monitor) { " lies" } else { "" },
        ),
        What::Island(i) => (format!("{i:?}"), String::new()),
        What::Note => (st.toast.as_ref().map_or(String::new(), |t| format!("note{}{}", t.note.id, t.note.title)), String::new()),
        What::Home => ("home".into(), format!("{:?}", st.tab)),
        // The months and the year share what is around them.
        What::Calendar => (format!("calendar{}", st.wide), st.year.to_string()),
        What::Player => ("player".into(), (st.tab == Tab::Lyrics).to_string()),
        What::Aloft(open) => (format!("aloft{open}{}", st.track.as_ref().map_or("", |t| t.title.as_str())), if *open { "" } else { beside_the_cover(st, monitor) }.into()),
        What::Clips => (format!("clips{}", st.peek), format!("{:?}", st.sort)),
        // The results are chrome, not a list, and the panel changes size: a page change.
        What::Start => (format!("start{}", st.draft(Field::Search).trim().is_empty()), String::new()),
        What::Update => (format!("update{:?}", std::mem::discriminant(&st.update.stage)), String::new()),
        What::Settings(_) if settings::finding(st) => ("settings".into(), "find".into()),
        What::Settings(p) => ("settings".into(), format!("{p:?}")),
        What::Tip(_) => ("tip".into(), String::new()),
        w => (format!("{w:?}"), String::new()),
    };
    Key { shell, content }
}

/// What the pill has next to the cover: the keys of the music, its words, or its name.
fn beside_the_cover(st: &State, monitor: isize) -> &'static str {
    match st.keys {
        Some(k) if k.monitor == monitor => "keys",
        _ if bar::singing(st) => "words",
        _ => "",
    }
}

/// The island whose own buttons are still there while it is this panel, along the edge of the screen: from there one gets to
/// another part of it, or back.
fn buttons(st: &State, monitor: isize, w: &What) -> Option<Island> {
    crate::overlay::grown_from(st, monitor, w).filter(|i| matches!(i, Island::Apps | Island::Status))
}

/// The parts of the state that a view shows on that screen, with the buttons along its edge.
pub fn shows(st: &State, monitor: isize, w: &What) -> u32 {
    topics(w) | buttons(st, monitor, w).map_or(0, |i| topics(&What::Island(i)))
}

/// What of a page is painted. The card of the music has all of its length from the start, and the glass uncovers as much of it as
/// it is pulled out, so nothing is painted on the way.
pub fn canvas(st: &State, w: &What, r: smooth_core::Rect) -> smooth_core::Rect {
    match w {
        What::Aloft(true) => smooth_core::Rect { h: home::aloft_heights(st).1, ..r },
        _ => r,
    }
}

/// Size in units of the interface, before scaling.
pub fn size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    let Some(i) = buttons(st, ctx.monitor, w) else { return own_size(st, sh, ctx, w) };
    let row = bar::size(st, sh, ctx, i);
    let own = own_size(st, sh, Ctx { h: ctx.h - row.1, ..ctx }, w);
    // On both sides, as the apps can be in the middle of it. Apps that fill the screen leave no more than there is.
    let row = if *w == What::Start { ((row.0 + 2.0 * start::corner_width(st)).min(ctx.w - 2.0 * st.cfg.bar.distance).max(row.0), row.1) } else { row };
    (own.0.max(row.0), own.1 + row.1)
}
fn own_size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    match w {
        What::Island(i) => bar::size(st, sh, ctx, *i),
        What::Home => home::size(st, ctx),
        What::Player => home::player_size(st),
        What::Aloft(false) => bar::aloft_size(st, sh, ctx),
        What::Aloft(true) => home::aloft_size(st, ctx),
        What::Calendar => home::month_size(st, ctx),
        What::Start => start::size(st, ctx),
        What::StartFolder(_) => start::folder_size(st, ctx),
        What::Code => bar::CODE_SIZE,
        What::Clips => clips::size(ctx),
        What::Shot => clips::shot_size(st),
        What::Update => update::size(st, sh, ctx),
        What::Switcher => switcher::size(st, ctx),
        What::Quick(q) => quick::size(st, ctx, *q),
        What::Widget(_) | What::Weather | What::Windows(_) | What::Ask => widgets::size(st, ctx, w),
        What::Carried(_) => widgets::PREVIEW,
        What::Menu(Menu::Until(..)) => until::size(),
        What::Menu(m) => menu::size(st, sh, ctx, m),
        What::Note => note::size(st, sh),
        What::Tip(t) => (sh.measure(t, 12.5, 400, None).0.min(640.0).ceil() + 22.0 + if swatch(t).is_some() { 22.0 } else { 0.0 }, 30.0),
        What::Settings(_) => (settings::W.min(ctx.w - 24.0), settings::H.min(ctx.h - 90.0)),
        What::Welcome(_) => welcome::SIZE,
    }
}

/// Whether one simply takes the place of the other, as colours under a moving pointer do.
pub fn flows(a: &What, b: &What) -> bool {
    matches!((a, b), (What::Tip(a), What::Tip(b)) if swatch(a).is_some() && swatch(b).is_some())
}
/// A tip that names a colour shows it too.
fn swatch(t: &str) -> Option<smooth_core::color::Color> {
    t.starts_with('#').then(|| smooth_core::color::Color::parse(t)).flatten()
}

/// Corner radius of glass of that size.
pub fn radius(what: &What, (w, h): (f32, f32)) -> f32 {
    match what {
        What::Island(_) | What::Aloft(false) => (w.min(h) / 2.0).min(24.0),
        What::Menu(_) | What::Widget(smooth_core::config::Island::Tray) => 18.0,
        What::Carried(_) => 15.0,
        What::Tip(_) => 11.0,
        What::Widget(_) | What::Weather | What::Calendar | What::Windows(_) | What::Note | What::Ask => 24.0,
        _ => 28.0,
    }
}

pub fn draw(ui: &mut Ui, w: &What) {
    let ctx = ui.ctx;
    // The big calendar covers most of the screen, so there is little beside it to click on, also where it floats.
    let big = *w == What::Calendar && ui.st.wide;
    if big || *w != What::Shot && crate::overlay::grown_from(ui.st, ctx.monitor, w).is_some() {
        // Where there is nothing else, a click makes the panel an island again. Whatever there is lies on top.
        ui.spot(ui.area, smooth_core::i18n::tr("Close"), 0.0, Act::Close).glow = None;
    }
    let row = buttons(ui.st, ctx.monitor, w).map(|i| {
        let r = if ui.st.cfg.bar.edge == Edge::Bottom { ui.area.cut_bottom(bar::H) } else { ui.area.cut_top(bar::H) };
        (i, ctx.rest.unwrap_or(r))
    });
    if row.is_some() {
        ui.ctx.h -= bar::H;
    }
    view(ui, w);
    ui.ctx = ctx;
    // These come and go, and the focus is kept by number.
    if let Some((i, r)) = row {
        bar::row(ui, i, r);
        if *w == What::Start {
            let line = rect(10.0, r.y, ui.p.area().w - 20.0, r.h);
            start::corner(ui, line, r);
        }
    }
}
fn view(ui: &mut Ui, w: &What) {
    match w {
        What::Island(i) => bar::draw(ui, *i),
        What::Home => home::draw(ui),
        What::Player => home::draw_player(ui),
        What::Aloft(false) => bar::aloft(ui),
        What::Aloft(true) => home::aloft(ui),
        What::Calendar => home::month(ui),
        What::Start => start::draw(ui),
        What::StartFolder(_) => start::folder(ui),
        What::Code => bar::code(ui),
        What::Clips => clips::draw(ui),
        What::Shot => clips::shot(ui),
        What::Update => update::draw(ui),
        What::Switcher => switcher::draw(ui),
        What::Quick(q) => quick::draw(ui, *q),
        What::Widget(_) | What::Weather | What::Windows(_) | What::Carried(_) | What::Ask => widgets::draw(ui, w),
        What::Menu(Menu::Until(e, page)) => until::draw(ui, e, *page),
        What::Menu(m) => menu::draw(ui, m),
        What::Note => note::draw(ui),
        What::Tip(t) => {
            let mut a = ui.p.area();
            if let Some(c) = swatch(t) {
                a.cut_left(9.0);
                ui.p.fill(a.cut_left(16.0).center(16.0, 16.0), 5.0, c);
            }
            ui.center(t, a.inset(6.0, 0.0), 12.5, 400, ui.c.text)
        }
        What::Settings(p) => settings::draw(ui, *p),
        What::Welcome(n) => welcome::draw(ui, *n),
    }
}

pub use bar::singing;
pub use home::{crowded_out, day, day_row};
/// The scrolled part, if `draw` declared one. The area is as wide as the window onto it.
pub fn body(ui: &mut Ui, w: &What) {
    match w {
        What::Home | What::Player => home::body(ui),
        What::Start => start::body(ui),
        What::StartFolder(_) => start::folder_body(ui),
        What::Clips => clips::body(ui),
        What::Quick(q) => quick::body(ui, *q),
        What::Settings(p) => settings::body(ui, *p),
        What::Update => update::body(ui),
        What::Menu(m) => menu::body(ui, m),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::body(ui, w),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_click_on_an_empty_place_closes_the_panel() {
        use windows::Win32::System::WinRT::*;
        // The compositor wants one on its thread.
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.cfg.bar.put(Island::Memory, Some(smooth_core::config::Zone::Middle));
        let gfx = smooth_compose::Gfx::new().unwrap();
        for edge in [Edge::Bottom, Edge::Top] {
            (st.cfg.bar.edge, st.cfg.search.start_at) = (edge, smooth_core::config::StartAt::Pill);
            for w in [What::Home, What::Start, What::Calendar, What::Quick(Quick::Main), What::Widget(Island::Memory)] {
                let mut ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0, rest: None };
                let grown = crate::overlay::grown_from(&st, 0, &w).map(|i| (i, size(&st, &gfx.shared, ctx, &w)));
                let places = crate::layout::islands(&st, &gfx.shared, &mut ctx, grown);
                let r = places.iter().find(|p| Some(p.0) == grown.map(|g| g.0)).unwrap().1;
                let rest = ctx.rest.unwrap();
                let mut out = Default::default();
                gfx.offscreen(r.w.ceil() as u32, r.h.ceil() as u32, 1.0, |p| {
                    let mut ui = Ui::new(p, &st, ctx);
                    draw(&mut ui, &w);
                    out = ui.done();
                })
                .unwrap();
                let hit = |x: f32, y: f32| out.spots.iter().rposition(|s| s.r.contains(x, y)).map(|i| &out.spots[i].act);
                // All around it, whatever is in the middle.
                for (x, y) in [1.0, r.w / 2.0, r.w - 1.0].into_iter().flat_map(|x| [(x, 1.0), (x, r.h - 1.0)]).chain([(1.0, r.h / 2.0), (r.w - 1.0, r.h / 2.0)]) {
                    assert!(matches!(hit(x, y), Some(Act::Close)), "{w:?} at {edge:?}: {x} {y}");
                }
                assert_eq!(out.spots.iter().filter(|s| s.shuts()).count(), 1);
                if let Some(i) = buttons(&st, 0, &w) {
                    // Its own buttons are on it, at the same place, and nothing else reaches there.
                    let row: Vec<_> = out.spots.iter().filter(|s| s.r.y >= rest.y && s.r.bottom() <= rest.bottom()).collect();
                    assert_eq!(row.iter().filter(|s| matches!(s.act, Act::Toggle(_))).count(), if i == Island::Status { 2 } else { 1 });
                    if let Some((a, _)) = out.body {
                        assert!(a.bottom() <= rest.y || a.y >= rest.bottom());
                    }
                }
            }
        }
    }
    #[test]
    fn only_the_list_changes_under_the_same_chrome() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let home = key(&st, &What::Home, 0);
        st.tab = Tab::Todo;
        let todo = key(&st, &What::Home, 0);
        assert_eq!(change(&home, &todo), Change::Content);
        st.month = true;
        assert_eq!(change(&todo, &key(&st, &What::Home, 0)), Change::InPlace);
        assert_eq!(change(&key(&st, &What::Settings(Page::General), 0), &key(&st, &What::Settings(Page::Look), 0)), Change::Content);
        let clips = key(&st, &What::Clips, 0);
        st.sort = smooth_core::stash::Sort::Pictures;
        assert_eq!(change(&clips, &key(&st, &What::Clips, 0)), Change::Content);
        let start = key(&st, &What::Start, 0);
        st.start_folder = Some(1);
        assert_eq!(change(&start, &key(&st, &What::Start, 0)), Change::InPlace);
        assert_eq!(change(&key(&st, &What::Quick(Quick::Main), 0), &key(&st, &What::Quick(Quick::Wifi), 0)), Change::Page);
        assert_eq!(change(&key(&st, &What::Welcome(0), 0), &key(&st, &What::Welcome(1), 0)), Change::Page);
        assert_eq!(change(&home, &key(&st, &What::Settings(Page::General), 0)), Change::Page);
        let tip = |t: &str| What::Tip(t.into());
        assert_eq!(change(&key(&st, &tip("12 MB/s"), 0), &key(&st, &tip("13 MB/s"), 0)), Change::InPlace);
        assert!(flows(&tip("#ff0000"), &tip("#ff0011")) && !flows(&tip("One icon"), &tip("Another")));
        let pill = |st: &State, monitor| key(st, &What::Island(smooth_core::config::Island::Pill), monitor);
        st.track = Some(crate::state::tests::track("player", true));
        let plain = pill(&st, 1);
        // A click opens the card as another page, and there the keys change nothing.
        let (small, large) = (key(&st, &What::Aloft(false), 1), key(&st, &What::Aloft(true), 1));
        st.keys = Some(Keys { monitor: 1, width: 200.0, hold: false });
        assert_eq!((change(&small, &large), change(&small, &key(&st, &What::Aloft(false), 1)), change(&large, &key(&st, &What::Aloft(true), 1))), (Change::Page, Change::Content, Change::InPlace));
        assert_eq!((change(&plain, &pill(&st, 1)), change(&plain, &pill(&st, 2))), (Change::Content, Change::InPlace));
        // The words take the place of the title, and that of the next line is no news.
        let line = |at| smooth_core::lyrics::Line { at, text: "La".into() };
        st.lyrics = Some([line(0.0), line(1.0)].into());
        let words = pill(&st, 2);
        assert_eq!((change(&plain, &words), change(&words, &pill(&st, 1))), (Change::Content, Change::Content));
        st.track.as_mut().unwrap().position = 1.5;
        assert_eq!(change(&words, &pill(&st, 2)), Change::InPlace);
    }
}
