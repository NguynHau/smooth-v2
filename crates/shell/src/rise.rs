//! A window that was put away pours out of its icon, and goes back into it the same way.
//!
//! The picture is live, and a window that opens is empty until it has painted itself, for about a tenth of a second
//! (measured). So the real window opens first, at its place, but underneath a still picture of the screen without it. Then its
//! picture pours out of the icon above that, and in the end both pictures go: the window has long been there.
//!
//! On the way back the picture covers the window first, and waits; then that is put away underneath, and keeps its last
//! picture. Only when it is gone the picture sets out.
//!
//! A click turns it around. Only a window on its way back cannot turn on the spot, for its picture would be empty while it
//! opens: it hurries into the icon and comes out again.
use crate::app::{App, Tick};
use crate::jobs::Msg;
use crate::surface::{px, Poke};
use crate::win;
use smooth_core::layout::{fills, reaches};
use smooth_core::{rect, Rect};
use smooth_motion::Animated;
use smooth_platform::{util, wins};
use std::time::{Duration, Instant};

pub struct Rise {
    win: isize,
    /// The screen it flies on.
    monitor: isize,
    /// Where the window will be and where its icon is, on the desktop.
    place: Rect,
    icon: Rect,
    /// Whether Windows rounds its corners.
    round: bool,
    /// The window with the still picture.
    still: Option<isize>,
    /// It was clicked on its way back, so it comes out again: the screen of that icon, and where it is there.
    again: Option<(isize, Rect)>,
    since: Instant,
    /// 0 in the icon, 1 at its place.
    way: Animated,
    stage: Stage,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    /// The still picture of the screen is being taken.
    Shooting,
    /// The real window was asked to open underneath, then.
    Lifting(Instant),
    /// It is open and has the keyboard, but may not have painted itself yet.
    Painting,
    /// Its picture is on its way.
    Pouring,
    /// It is there and fades away; the still picture is gone.
    Settling,
    Back,
    /// The picture lies still, right over the window that is still open.
    Leaving,
    /// The real window was asked to go away underneath, then.
    Folding(Instant),
}

/// The picture lies on the real window but for a pixel or two when this much is left, and the rest would look like
/// standing still. Going at once would show: it is a little less sharp, and it lies over the bar. So it fades meanwhile.
const CLOSE: f32 = 0.04;
/// And it is back in the icon when this much is left: a dot, even of the largest window.
const GONE: f32 = 0.02;
/// This much is small enough to come out again.
const SMALL: f32 = 0.08;
/// All in milliseconds. A still picture is ready long before this, or never.
const COPY: u64 = 250;
/// Two frames at 60 Hz: until a picture is on the screen for sure.
const SHOWN: u64 = 34;
/// Before its picture sets out, a window gets this long to paint itself. The rest nobody sees: it is tiny then.
const READY: u64 = 50;
/// The still picture reaches this far around the window, for its shadow. In units of the interface.
const SHADOW: f32 = 64.0;
/// A panel of ours that closes gives the keyboard back about now; that is not a choice.
const OURS: Duration = Duration::from_millis(150);
/// A program that hangs does not open at all.
const PATIENCE: Duration = Duration::from_millis(700);

impl Rise {
    /// Whether it is on its way into the icon.
    fn returns(&self) -> bool {
        matches!(self.stage, Stage::Back | Stage::Leaving | Stage::Folding(_))
    }
}

impl App {
    /// Bring a window to the front. If it was put away, it comes out of `icon`: on which screen that is, and where.
    pub fn call_up(&mut self, h: isize, icon: Option<(isize, Rect)>) {
        let same = self.rise.as_ref().is_some_and(|r| r.win == h && !r.returns());
        self.rise_now();
        if same {
            return;
        }
        if !icon.is_some_and(|(monitor, at)| wins::folded(h) && self.lifts(h, monitor, at)) {
            wins::activate(h);
        }
    }
    /// Put a window away, into `icon` if there is one.
    pub fn put_away(&mut self, h: isize, icon: Option<(isize, Rect)>) {
        self.rise_now();
        if !icon.is_some_and(|(monitor, at)| !wins::folded(h) && self.leaves(h, monitor, at)) {
            wins::minimize(h);
        }
    }
    /// Where a window flies: on which screen, its place, whether that is round, and where its icon is. `None`: better not.
    fn way_for(&self, h: isize, monitor: isize, at: Rect) -> Option<(isize, Rect, bool, Rect)> {
        let s = self.screen(monitor)?;
        let side = self.st.cfg.bar.icon_size;
        let icon = px(at.center(side, side), s.scale).offset(s.m.x as f32, s.m.y as f32);
        let (to, seen, round) = wins::home(h, s.last_size(h)?, self.places.get(&h).copied())?;
        let whole = |m: &util::Monitor| rect(m.x as f32, m.y as f32, m.w as f32, m.h as f32);
        // One that fills the screen comes and goes the way of Windows, as do all beside an upright bar: they pour up or down.
        if !self.st.cfg.look.genie || self.st.cfg.bar.edge.upright() || wins::maximized(h) || fills(seen, whole(&self.screen(to)?.m)) {
            return None;
        }
        // Both pictures end at the edge of the screen, so one that lies across two would be torn, with a bar on both or not.
        if util::monitors().iter().any(|m| m.id != to && reaches(seen, whole(m))) {
            return None;
        }
        // Asked here, so that nothing sets out that cannot arrive.
        (!self.game && !wins::hides_from_pictures(h) && wins::still(h, false)).then_some((to, seen, round, icon))
    }
    /// Open it underneath a still picture, and let it pour out of the icon.
    fn lifts(&mut self, h: isize, monitor: isize, at: Rect) -> bool {
        if self.motion.rise().is_none() || wins::topmost(h) {
            return false;
        }
        let Some((to, place, round, icon)) = self.way_for(h, monitor, at) else { return false };
        // A window that cannot be in the picture would turn black for a while.
        if self.st.wins.iter().any(|w| w.monitor == to && !w.minimized && wins::hides_from_pictures(w.hwnd)) {
            return false;
        }
        let Some(s) = self.screen(to) else { return false };
        let m = rect(s.m.x as f32, s.m.y as f32, s.m.w as f32, s.m.h as f32);
        let wide = place.inset(-(SHADOW * s.scale).round(), -(SHADOW * s.scale).round());
        let (x, y) = (wide.x.max(m.x), wide.y.max(m.y));
        let all = rect(x, y, wide.right().min(m.right()) - x, wide.bottom().min(m.bottom()) - y);
        let show = s.show;
        let Some(still) = win::still(all, show) else { return false };
        let post = self.link.post(|(h, ok)| Msg::Still(h, ok));
        util::thread("still", move || post((still, win::picture(still, all, show))));
        let (way, since) = (Animated::new(0.0), Instant::now());
        self.rise = Some(Rise { win: h, monitor: to, place, icon, round, still: Some(still), again: None, since, way, stage: Stage::Shooting });
        self.later(Tick::Rise, COPY);
        true
    }
    /// Let its picture go back into the icon, starting right over the window.
    fn leaves(&mut self, h: isize, monitor: isize, at: Rect) -> bool {
        if self.motion.rise().is_none() {
            return false;
        }
        let Some((to, place, round, icon)) = self.way_for(h, monitor, at) else { return false };
        let apart = |a: Rect| (a.x - place.x).abs().max((a.y - place.y).abs()) > 2.0;
        if wins::frame(h).is_none_or(apart) {
            return false;
        }
        let Some(s) = self.screens.iter_mut().find(|s| s.m.id == to) else { return false };
        let (way, since) = (Animated::new(1.0), Instant::now());
        if !s.rise(h, icon, place, round, &way, since) {
            return false;
        }
        self.later(Tick::Rise, SHOWN);
        self.rise = Some(Rise { win: h, monitor: to, place, icon, round, still: None, again: None, since, way, stage: Stage::Leaving });
        true
    }
    /// A click on the icon of a window that is on its way. `false`: there is none, so the click means what it always does.
    pub fn turn_around(&mut self, id: &str, windows: &[isize], icon: Option<(isize, Rect)>) -> bool {
        let Some(r) = self.rise.as_mut().filter(|r| windows.contains(&r.win)) else { return false };
        let now = Instant::now();
        let hurry = match r.stage {
            // A matter of milliseconds.
            Stage::Leaving | Stage::Folding(_) | Stage::Shooting | Stage::Lifting(_) | Stage::Painting => return true,
            Stage::Pouring | Stage::Settling => false,
            // Not from the bar, so there is nowhere to come out of.
            Stage::Back if icon.is_none() => {
                let h = r.win;
                self.end_rise();
                wins::activate(h);
                return true;
            }
            Stage::Back => true,
        };
        r.way.go(now, 0.0, if hurry { self.motion.retreat() } else { self.motion.rise() });
        let (win, way, monitor) = (r.win, r.way, r.monitor);
        let next = if hurry {
            r.again = icon;
            way.left(now, SMALL).as_millis() as u64
        } else {
            r.stage = Stage::Folding(now);
            wins::still(win, true);
            wins::minimize(win);
            20
        };
        if let Some(s) = self.screen(monitor) {
            s.steer(&way, now);
        }
        self.later(Tick::Rise, next);
        self.poke(id, if hurry { Poke::Up } else { Poke::Dip });
        true
    }
    pub fn go_on_rising(&mut self) {
        let Some(r) = self.rise.as_mut() else { return };
        let now = Instant::now();
        match r.stage {
            Stage::Back => {
                let (h, again) = (r.win, r.again);
                self.end_rise();
                if again.is_some() {
                    self.call_up(h, again);
                }
                return;
            }
            // It takes too long.
            Stage::Shooting => return self.finish_rise(),
            Stage::Lifting(asked) => {
                if !wins::exists(r.win) || now - asked >= PATIENCE {
                    return self.finish_rise();
                }
                if !wins::folded(r.win) {
                    (r.stage, r.since) = (Stage::Painting, now);
                    wins::front(r.win);
                    return self.later(Tick::Rise, READY);
                }
                return self.later(Tick::Rise, 8);
            }
            Stage::Painting => {
                wins::still(r.win, false);
                // Now it can be asked where it is, instead of worked out.
                let off = |a: &Rect| [a.x - r.place.x, a.y - r.place.y, a.w - r.place.w, a.h - r.place.h].iter().any(|d| d.abs() > 4.0);
                let Some(place) = wins::frame(r.win).filter(|a| !off(a)) else { return self.end_rise() };
                r.stage = Stage::Pouring;
                r.place = place;
                r.way.go(now, 1.0, self.motion.rise());
                let (h, icon, round, way, monitor) = (r.win, r.icon, r.round, r.way, r.monitor);
                if !self.screens.iter_mut().find(|s| s.m.id == monitor).is_some_and(|s| s.rise(h, icon, place, round, &way, now)) {
                    return self.end_rise();
                }
                return self.later(Tick::Rise, way.left(now, CLOSE).as_millis() as u64);
            }
            Stage::Pouring => {
                r.stage = Stage::Settling;
                if let Some(h) = r.still.take() {
                    win::destroy(h);
                }
                let (monitor, motion) = (r.monitor, self.motion);
                let time = self.screen(monitor).map_or(Duration::ZERO, |s| s.uncover(motion));
                // And a frame more.
                return self.later(Tick::Rise, time.as_millis() as u64 + 20);
            }
            Stage::Settling => return self.end_rise(),
            Stage::Leaving => {
                r.stage = Stage::Folding(now);
                wins::still(r.win, true);
                wins::minimize(r.win);
            }
            Stage::Folding(asked) => {
                if wins::folded(r.win) {
                    r.stage = Stage::Back;
                    wins::still(r.win, false);
                    if let Some(h) = r.still.take() {
                        win::destroy(h);
                    }
                    // Unless it is on its way already.
                    if r.way.target() != 0.0 {
                        r.way.go(now, 0.0, self.motion.rise());
                        if let Some(s) = self.screens.iter().find(|s| s.m.id == r.monitor) {
                            s.steer(&r.way, now);
                        }
                    }
                    let left = r.way.left(now, GONE);
                    return self.later(Tick::Rise, left.as_millis() as u64);
                }
                // It is gone, or does not want to go.
                if !wins::exists(r.win) || now - asked >= PATIENCE {
                    return self.end_rise();
                }
            }
        }
        self.later(Tick::Rise, 8);
    }
    /// A still picture is shown, or will not be.
    pub fn pictured(&mut self, h: isize, ok: bool) {
        let Some(r) = self.rise.as_mut().filter(|r| r.still.unwrap_or(0) == h) else { return };
        match r.stage {
            Stage::Shooting if ok => {
                r.stage = Stage::Lifting(Instant::now());
                wins::still(r.win, true);
                wins::unfold(r.win);
                self.later(Tick::Rise, 8);
            }
            Stage::Shooting => self.finish_rise(),
            _ => {}
        }
    }
    /// Another window came to the front.
    pub fn chosen_on_the_way(&mut self) {
        let h = wins::foreground();
        let known = self.st.wins.iter().any(|w| w.hwnd == h);
        // It is under the still picture, and must be seen.
        let hidden = |r: &Rise| matches!(r.stage, Stage::Pouring | Stage::Settling) && r.win != h && r.since.elapsed() > OURS;
        if known && self.rise.as_ref().is_some_and(hidden) {
            self.end_rise();
        }
    }
    /// Do not wait for the rest of the way: something else is about to happen.
    pub fn rise_now(&mut self) {
        self.finish_rise();
    }
    /// The real window goes where its picture was going, with the keyboard if it opens and has not got that yet.
    fn finish_rise(&mut self) {
        match self.rise.as_ref().map(|r| (r.stage, r.win)) {
            // It was asked to come out again.
            Some((Stage::Back, h)) if self.rise.as_ref().is_some_and(|r| r.again.is_some()) => wins::activate(h),
            None | Some((Stage::Pouring | Stage::Settling | Stage::Back | Stage::Folding(_), _)) => {}
            Some((Stage::Leaving, h)) => wins::minimize(h),
            Some((_, h)) => wins::activate(h),
        }
        self.end_rise();
    }
    fn end_rise(&mut self) {
        let Some(r) = self.rise.take() else { return };
        self.cancel(Tick::Rise);
        wins::still(r.win, false);
        if let Some(s) = self.screens.iter_mut().find(|s| s.m.id == r.monitor) {
            s.risen();
        }
        if let Some(h) = r.still {
            win::destroy(h);
        }
    }
}
