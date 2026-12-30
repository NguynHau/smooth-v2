//! The curved edge of clear glass: what is behind it is seen bent there.
//!
//! The compositor gives nobody the pixels behind a window, but the window manager has live pictures of the windows there, the ones
//! its own previews are made of. A window right under ours shows such pictures in rings, each drawn a little more together than
//! the one inside it, and the clear glass lies on top. The window manager does all of it on the graphics card, whenever
//! something on the screen changes. All calls are made on a thread of its own, because some of them wait.
//!
//! The calls are not in the documentation. Where they fail nothing is bent, and the glass is as clear as before. Should they ever
//! take the program down, a file that was left behind tells the next one to leave them alone.
use crate::glass::Course;
use smooth_motion::curve;
use smooth_shapes::liquid::{ring, RINGS};
use smooth_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::*;

type Create = unsafe extern "system" fn(HWND, *mut c_void, *mut *mut c_void, *mut isize) -> HRESULT;
type Update = unsafe extern "system" fn(isize, *const HWND, u32, *const HWND, u32, *const RECT, *const SIZE, u32) -> HRESULT;

/// The curves of a way are made of pieces this long, in seconds.
const STEP: f32 = 1.0 / 60.0;

/// What is to be seen bent now.
#[derive(Clone, Debug, PartialEq)]
pub struct Aim {
    /// The part of the desktop all of it is in: `left, top, right, bottom`.
    pub area: (i32, i32, i32, i32),
    /// The origin of the courses on the desktop.
    pub origin: (i32, i32),
    pub scale: f32,
    /// Each piece of glass, by a number that stays the same.
    pub glass: Vec<(usize, Course)>,
    /// How long one takes to appear or to go.
    pub fade: Duration,
}

enum Order {
    Aim(Aim),
    /// Go right under the window of the glass again.
    Under,
    /// The graphics device may be another one now.
    Again,
}

pub struct Bender {
    to: Option<Sender<Order>>,
    thread: u32,
    last: Option<Aim>,
}

impl Bender {
    /// `glass`: the window it belongs under. `input`: another one of ours that should not be seen in it. `mark`: the file that
    /// is there while the calls are tried.
    pub fn new(glass: isize, input: isize, mark: PathBuf) -> Option<Bender> {
        let (to, orders) = channel();
        let (tell, told) = channel();
        std::thread::Builder::new()
            .name("bend".into())
            .spawn(move || {
                unsafe {
                    // This gives the thread its queue, before anybody writes to it.
                    let _ = PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE);
                    let _ = tell.send(GetCurrentThreadId());
                }
                work(glass, input, mark, orders);
            })
            .ok()?;
        Some(Bender { to: Some(to), thread: told.recv().ok()?, last: None })
    }
    fn send(&self, o: Order) {
        if self.to.as_ref().is_some_and(|t| t.send(o).is_ok()) {
            self.wake();
        }
    }
    fn wake(&self) {
        let _ = unsafe { PostThreadMessageW(self.thread, WM_APP, WPARAM(0), LPARAM(0)) };
    }
    /// Only what is new is passed on.
    pub fn aim(&mut self, a: Aim) {
        if self.last.as_ref() != Some(&a) {
            self.last = Some(a.clone());
            self.send(Order::Aim(a));
        }
    }
    pub fn under(&self) {
        self.send(Order::Under);
    }
    pub fn again(&self) {
        self.send(Order::Again);
    }
}
impl Drop for Bender {
    fn drop(&mut self) {
        // The thread ends when nobody can write to it any more.
        self.to = None;
        self.wake();
    }
}

fn work(glass: isize, input: isize, mark: PathBuf, orders: Receiver<Order>) {
    use std::sync::mpsc::TryRecvError;
    let mut room: Option<Room> = None;
    let mut aim: Option<Aim> = None;
    // Whatever fails once would fail again and again.
    let mut tries = 2;
    unsafe {
        let mut m = MSG::default();
        loop {
            let (mut new, mut under) = (false, false);
            loop {
                match orders.try_recv() {
                    // Only the last one counts.
                    Ok(Order::Aim(a)) => (aim, new) = (Some(a), true),
                    Ok(Order::Under) => under = true,
                    Ok(Order::Again) => (room, new, tries) = (None, true, 2),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return,
                }
            }
            if let (true, Some(a)) = (new, &aim) {
                if room.as_ref().is_some_and(|r| r.area != a.area || !r.valid()) {
                    room = None;
                }
                if room.is_none() && tries > 0 && !a.glass.is_empty() {
                    room = Room::new(HWND(glass as _), HWND(input as _), a.area, &mark).ok();
                    tries -= i32::from(room.is_none());
                    under = true;
                }
                if let Some(r) = &mut room {
                    if r.follow(a).is_err() {
                        room = None;
                        tries -= 1;
                    }
                }
            }
            if let (true, Some(r)) = (NEWS.replace(false), &mut room) {
                if r.look_again().is_err() {
                    room = None;
                    tries -= 1;
                }
            }
            if let (true, Some(r)) = (under, &room) {
                r.under();
            }
            if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                return;
            }
            DispatchMessageW(&m);
        }
    }
}

thread_local! {
    /// Windows have come, gone or changed places.
    static NEWS: Cell<bool> = const { Cell::new(false) };
    /// The part of the desktop that matters, and the windows that were in it when they last moved.
    static NEAR: RefCell<(RECT, Vec<isize>)> = const { RefCell::new((RECT { left: 0, top: 0, right: 0, bottom: 0 }, Vec::new())) };
}
/// Which windows are in a picture, where and in which order is settled once, so it has to be told again when that changes. What is
/// in them it follows by itself.
const CHANGES: [(u32, u32); 5] = [
    (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
    (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
    (EVENT_OBJECT_SHOW, EVENT_OBJECT_REORDER),
    (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
    (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
];
/// Whether a window that moves is there now or was before.
unsafe fn near(h: HWND) -> bool {
    let mut r = RECT::default();
    let _ = GetWindowRect(h, &mut r);
    NEAR.with_borrow_mut(|(a, all)| {
        let was = all.iter().position(|w| *w == h.0 as isize);
        let is = r.left < a.right && a.left < r.right && r.top < a.bottom && a.top < r.bottom;
        match was {
            Some(i) if !is => drop(all.swap_remove(i)),
            None if is => all.push(h.0 as isize),
            _ => {}
        }
        is || was.is_some()
    })
}
unsafe extern "system" fn remember(h: HWND, _: LPARAM) -> BOOL {
    near(h);
    BOOL(1)
}
unsafe extern "system" fn news(_: HWINEVENTHOOK, event: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
    // Only whole windows, and the desktop, whose order is theirs. The pointer moves all the time and is none.
    let whole = || object == OBJID_WINDOW.0 && !h.is_invalid() && GetAncestor(h, GA_ROOT) == h;
    let order = || object == OBJID_CLIENT.0 && h == GetDesktopWindow();
    if !NEWS.get() && (whole() || order()) && (event != EVENT_OBJECT_LOCATIONCHANGE || near(h)) {
        NEWS.set(true);
        let _ = PostThreadMessageW(GetCurrentThreadId(), WM_APP, WPARAM(0), LPARAM(0));
    }
}

/// The window, and the pictures in it.
struct Room {
    win: HWND,
    glass: HWND,
    input: HWND,
    area: (i32, i32, i32, i32),
    calls: (Create, Update),
    dev: IDCompositionDesktopDevice,
    host: IDCompositionVisual2,
    _target: IDCompositionTarget,
    lenses: Vec<Lens>,
    on: bool,
    /// Only while there is something to see.
    hooks: Vec<HWINEVENTHOOK>,
}
struct Lens {
    key: usize,
    all: IDCompositionVisual2,
    rings: Vec<Ring>,
    /// When it was laid under its glass, if it is there.
    since: Option<Instant>,
    /// The part of the room its pictures show. Each costs as much as it is large, whenever something changes there.
    part: Rect,
}
struct Ring {
    id: isize,
    clip: IDCompositionRectangleClip,
    turn: IDCompositionMatrixTransform,
}

/// The two calls, once it is known that they do no harm.
fn calls(mark: &PathBuf, try_it: impl FnOnce((Create, Update)) -> Result<()>) -> Result<(Create, Update)> {
    use std::sync::Mutex;
    static WORKS: Mutex<Option<bool>> = Mutex::new(None);
    let mut works = WORKS.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let dwm = GetModuleHandleW(w!("dwmapi.dll"))?;
        let get = |n: usize| GetProcAddress(dwm, PCSTR(n as _)).ok_or(Error::from(E_NOTIMPL));
        let both: (Create, Update) = (std::mem::transmute::<unsafe extern "system" fn() -> isize, Create>(get(163)?), std::mem::transmute::<unsafe extern "system" fn() -> isize, Update>(get(164)?));
        match *works {
            Some(true) => return Ok(both),
            Some(false) => return Err(E_NOTIMPL.into()),
            None => {}
        }
        // Somebody began to try and never came back.
        *works = Some(false);
        if mark.exists() || std::fs::write(mark, "").is_err() {
            return Err(E_NOTIMPL.into());
        }
        let went = try_it(both);
        let _ = std::fs::remove_file(mark);
        went?;
        *works = Some(true);
        Ok(both)
    }
}

impl Room {
    fn new(glass: HWND, input: HWND, area: (i32, i32, i32, i32), mark: &PathBuf) -> Result<Room> {
        unsafe {
            let (w, h) = (area.2 - area.0, area.3 - area.1);
            let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_LAYERED;
            let win = CreateWindowExW(ex, w!("STATIC"), w!(""), WS_POPUP, area.0, area.1, w, h, None, None, None, None)?;
            let make = || -> Result<Room> {
                SetLayeredWindowAttributes(win, COLORREF(0), 255, LWA_ALPHA)?;
                // As for the window of the glass.
                let _ = SetPropW(win, w!("NonRudeHWND"), Some(HANDLE(1 as _)));
                let on = BOOL(1);
                let _ = DwmSetWindowAttribute(win, DWMWA_EXCLUDED_FROM_PEEK, &on as *const _ as _, 4);
                let dev: IDCompositionDesktopDevice = DCompositionCreateDevice2(None)?;
                let _target = dev.CreateTargetForHwnd(win, true)?;
                let host = dev.CreateVisual()?;
                _target.SetRoot(&host)?;
                let calls = calls(mark, |both| {
                    let (_, id) = picture(both, &dev, win, &[glass, input, win], area)?;
                    dev.Commit()?;
                    let _ = DwmFlush();
                    DwmUnregisterThumbnail(id)
                })?;
                Ok(Room { win, glass, input, area, calls, dev, host, _target, lenses: vec![], on: false, hooks: vec![] })
            };
            make().inspect_err(|_| {
                let _ = DestroyWindow(win);
            })
        }
    }
    fn valid(&self) -> bool {
        self.dev.cast::<IDCompositionDevice>().is_ok_and(|d| unsafe { d.CheckDeviceState() }.is_ok_and(|ok| ok.as_bool()))
    }
    fn under(&self) {
        let _ = unsafe { SetWindowPos(self.win, Some(self.glass), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER) };
    }
    fn lens(&self, key: usize, part: Rect) -> Result<Lens> {
        unsafe {
            let all = self.dev.CreateVisual()?;
            let mut lens = Lens { key, all, rings: vec![], since: None, part };
            let mut fill = || -> Result<()> {
                for _ in RINGS {
                    let (seen, id) = picture(self.calls, &self.dev, self.win, &self.ours(), self.on_desktop(part))?;
                    let (hold, clip, turn) = (self.dev.CreateVisual()?, self.dev.CreateRectangleClip()?, self.dev.CreateMatrixTransform()?);
                    lens.rings.push(Ring { id, clip, turn });
                    let r = &lens.rings[lens.rings.len() - 1];
                    seen.SetTransform(&r.turn)?;
                    hold.SetClip(&r.clip)?;
                    hold.AddVisual(&seen, false, None)?;
                    // Each covers the middle of the one before.
                    lens.all.AddVisual(&hold, false, None)?;
                }
                Ok(())
            };
            match fill() {
                Ok(()) => Ok(lens),
                Err(e) => {
                    lens.forget();
                    Err(e)
                }
            }
        }
    }
    /// What should not be seen in the pictures.
    fn ours(&self) -> [HWND; 3] {
        [self.glass, self.input, self.win]
    }
    fn on_desktop(&self, r: Rect) -> (i32, i32, i32, i32) {
        (self.area.0 + r.x as i32, self.area.1 + r.y as i32, self.area.0 + r.right() as i32, self.area.1 + r.bottom() as i32)
    }
    /// Tell all pictures which windows there are now.
    fn pictures(&self) -> Result<()> {
        let rings = self.lenses.iter().flat_map(|l| l.rings.iter().map(move |r| (r.id, l.part)));
        rings.into_iter().try_for_each(|(id, part)| unsafe { show_part(self.calls.1, id, &self.ours(), self.on_desktop(part)) })
    }
    fn look_again(&mut self) -> Result<()> {
        if !self.on {
            return Ok(());
        }
        self.pictures()?;
        unsafe { self.dev.Commit() }
    }
    fn deaf(&mut self) {
        for h in self.hooks.drain(..) {
            let _ = unsafe { UnhookWinEvent(h) };
        }
    }
    fn follow(&mut self, a: &Aim) -> Result<()> {
        unsafe {
            let (dx, dy) = ((a.origin.0 - self.area.0) as f32, (a.origin.1 - self.area.1) as f32);
            let all = rect(0.0, 0.0, (self.area.2 - self.area.0) as f32, (self.area.3 - self.area.1) as f32);
            let stops = |c: &Course| -> Vec<Rect> { c.stops(Instant::now(), STEP).into_iter().map(|r| r.offset(dx, dy)).collect() };
            for (key, c) in &a.glass {
                let wanted = part(&stops(c), all);
                match self.lenses.iter().position(|l| l.key == *key) {
                    None => {
                        let l = self.lens(*key, wanted)?;
                        self.lenses.push(l);
                    }
                    Some(i) if !fits(self.lenses[i].part, wanted) => {
                        for r in &self.lenses[i].rings {
                            show_part(self.calls.1, r.id, &self.ours(), self.on_desktop(wanted))?;
                        }
                        self.lenses[i].part = wanted;
                    }
                    Some(_) => {}
                }
            }
            for l in &mut self.lenses {
                let way = a.glass.iter().find(|g| g.0 == l.key).map(|g| g.1);
                match way {
                    Some(way) => {
                        if l.since.is_none() {
                            self.host.AddVisual(&l.all, false, None)?;
                        }
                        let since = *l.since.get_or_insert_with(Instant::now);
                        let mut stops = stops(&way);
                        let age = since.elapsed().as_secs_f32();
                        let grows = growth(age, a.fade.as_secs_f32());
                        // Both ways end together: what is there first stays.
                        let last = stops[stops.len() - 1];
                        stops.resize(stops.len().max(grows.len()), last);
                        let full = grows.into_iter().chain(std::iter::repeat(1.0));
                        let stops: Vec<(Rect, f32)> = stops.into_iter().zip(full).collect();
                        for (i, r) in l.rings.iter().enumerate() {
                            r.bend(&self.dev, i, &stops, l.part, way.radius, a.scale)?;
                        }
                    }
                    None if l.since.take().is_some() => self.host.RemoveVisual(&l.all)?,
                    None => {}
                }
            }
            // What is handed over while the window is hidden is not drawn when it appears.
            let on = !a.glass.is_empty();
            let turned = std::mem::replace(&mut self.on, on) != on;
            if turned && on {
                let _ = ShowWindow(self.win, SW_SHOWNOACTIVATE);
                self.hooks = CHANGES.iter().map(|(from, to)| SetWinEventHook(*from, *to, None, Some(news), 0, 0, WINEVENT_OUTOFCONTEXT)).collect();
                let (left, top, right, bottom) = self.area;
                NEAR.set((RECT { left, top, right, bottom }, vec![]));
                let _ = EnumWindows(Some(remember), LPARAM(0));
                // What happened in the meantime.
                self.pictures()?;
                self.under();
            }
            self.dev.Commit()?;
            if turned && !on {
                let _ = ShowWindow(self.win, SW_HIDE);
                self.deaf();
            }
            Ok(())
        }
    }
}
impl Drop for Room {
    fn drop(&mut self) {
        self.deaf();
        self.lenses.iter().for_each(Lens::forget);
        let _ = unsafe { DestroyWindow(self.win) };
    }
}
impl Lens {
    fn forget(&self) {
        for r in &self.rings {
            let _ = unsafe { DwmUnregisterThumbnail(r.id) };
        }
    }
}

/// How much of the bend there is, every `STEP` seconds, `age` seconds after it was laid there. It begins flat, which looks as if it
/// were not there, waits for as long as its glass takes to appear, and bends in the same time again. It does not fade in, because
/// the window manager sometimes leaves out pictures that were too faint to see for good.
fn growth(age: f32, time: f32) -> Vec<f32> {
    let left = if time > 0.0 { ((2.0 * time - age) / STEP).ceil().max(0.0) as usize } else { 0 };
    let at = |i: usize| ((age + i as f32 * STEP) / time - 1.0).clamp(0.0, 1.0);
    (0..left).map(|i| at(i) * at(i) * (3.0 - 2.0 * at(i))).chain([1.0]).collect()
}
/// What pictures have to show for this way, in steps, so that little changes make no difference.
fn part(stops: &[Rect], all: Rect) -> Rect {
    const GRID: f32 = 16.0;
    let far = |f: fn(f32, f32) -> f32, v: fn(&Rect) -> f32| stops.iter().map(v).reduce(f).unwrap_or(0.0);
    let (l, t) = ((far(f32::min, |r| r.x) / GRID).floor() * GRID, (far(f32::min, |r| r.y) / GRID).floor() * GRID);
    let (r, b) = ((far(f32::max, |r| r.right()) / GRID).ceil() * GRID, (far(f32::max, |r| r.bottom()) / GRID).ceil() * GRID);
    let (l, t) = (l.max(0.0), t.max(0.0));
    rect(l, t, (r.min(all.w) - l).max(1.0), (b.min(all.h) - t).max(1.0))
}
/// Whether pictures of `has` do for `wanted`, and are not much larger than that.
fn fits(has: Rect, wanted: Rect) -> bool {
    let within = has.x <= wanted.x && has.y <= wanted.y && has.right() >= wanted.right() && has.bottom() >= wanted.bottom();
    within && has.w * has.h <= wanted.w * wanted.h * 1.5
}

/// A live picture of all that is in this part of the desktop, without these windows.
unsafe fn picture((create, update): (Create, Update), dev: &IDCompositionDesktopDevice, win: HWND, without: &[HWND], area: (i32, i32, i32, i32)) -> Result<(IDCompositionVisual, isize)> {
    let (mut raw, mut id) = (std::ptr::null_mut(), 0isize);
    create(win, dev.as_raw(), &mut raw, &mut id).ok()?;
    if raw.is_null() {
        return Err(E_POINTER.into());
    }
    let v = IDCompositionVisual::from_raw(raw);
    show_part(update, id, without, area).inspect_err(|_| {
        let _ = DwmUnregisterThumbnail(id);
    })?;
    Ok((v, id))
}
unsafe fn show_part(update: Update, id: isize, without: &[HWND], area: (i32, i32, i32, i32)) -> Result<()> {
    let (from, size) = (RECT { left: area.0, top: area.1, right: area.2, bottom: area.3 }, SIZE { cx: area.2 - area.0, cy: area.3 - area.1 });
    update(id, std::ptr::null(), 0, without.as_ptr(), without.len() as u32, &from, &size, 1).ok()
}

/// Through these values, which are `step` seconds apart.
fn way_of(dev: &IDCompositionDesktopDevice, values: &[f32], step: f32) -> Result<IDCompositionAnimation> {
    unsafe {
        let c = dev.cast::<IDCompositionDevice2>()?.CreateAnimation()?;
        for (at, [c0, c1, c2, c3]) in curve(values, step) {
            c.AddCubic(at as f64, c0, c1, c2, c3)?;
        }
        c.End(((values.len() - 1) as f32 * step) as f64, values[values.len() - 1])?;
        Ok(c)
    }
}

impl Ring {
    fn bend(&self, dev: &IDCompositionDesktopDevice, i: usize, stops: &[(Rect, f32)], part: Rect, radius: f32, scale: f32) -> Result<()> {
        // Left, top, right and bottom, and how the picture is drawn: its size and where it begins, across and down.
        let shapes: Vec<[f32; 8]> = stops
            .iter()
            .map(|(r, g)| {
                let (from, (kx, ky)) = ring(i, (r.w / scale / 2.0, r.h / scale / 2.0));
                let (kx, ky) = (1.0 + (kx - 1.0) * g, 1.0 + (ky - 1.0) * g);
                // Half a pixel less than the glass, so that nothing of it sticks out.
                let d = from * scale + 0.5;
                [r.x + d, r.y + d, r.right() - d, r.bottom() - d, 1.0 / kx, 1.0 / ky, r.cx() + (part.x - r.cx()) / kx, r.cy() + (part.y - r.cy()) / ky]
            })
            .collect();
        let end = shapes[shapes.len() - 1];
        let c = &self.clip;
        unsafe {
            let round = (radius - (end[0] - stops[stops.len() - 1].0.x)).max(0.0);
            c.SetTopLeftRadiusX2(round)?;
            c.SetTopLeftRadiusY2(round)?;
            c.SetTopRightRadiusX2(round)?;
            c.SetTopRightRadiusY2(round)?;
            c.SetBottomLeftRadiusX2(round)?;
            c.SetBottomLeftRadiusY2(round)?;
            c.SetBottomRightRadiusX2(round)?;
            c.SetBottomRightRadiusY2(round)?;
            for (k, to) in end.into_iter().enumerate() {
                let moves = shapes.iter().any(|s| (s[k] - to).abs() > 0.0001);
                let way = if moves { Some(way_of(dev, &shapes.iter().map(|s| s[k]).collect::<Vec<_>>(), STEP)?) } else { None };
                match (k, &way) {
                    (0, Some(w)) => c.SetLeft(w)?,
                    (1, Some(w)) => c.SetTop(w)?,
                    (2, Some(w)) => c.SetRight(w)?,
                    (3, Some(w)) => c.SetBottom(w)?,
                    (0, None) => c.SetLeft2(to)?,
                    (1, None) => c.SetTop2(to)?,
                    (2, None) => c.SetRight2(to)?,
                    (3, None) => c.SetBottom2(to)?,
                    _ => {
                        let (row, column) = [(0, 0), (1, 1), (2, 0), (2, 1)][k - 4];
                        match &way {
                            Some(w) => self.turn.SetMatrixElement(row, column, w)?,
                            None => self.turn.SetMatrixElement2(row, column, to)?,
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_begins_flat_and_ends_bent() {
        let all = growth(0.0, 0.15);
        assert_eq!((all[0], all[8], *all.last().unwrap()), (0.0, 0.0, 1.0));
        assert!(all.windows(2).all(|g| g[0] <= g[1]));
        assert_eq!(growth(0.2, 0.15).last(), Some(&1.0), "told again on its way");
        assert_eq!((growth(5.0, 0.15), growth(0.0, 0.0)), (vec![1.0], vec![1.0]));
    }
    #[test]
    fn pictures_are_no_larger_than_needed() {
        let all = rect(0.0, 0.0, 1920.0, 120.0);
        let still = part(&[rect(100.0, 40.0, 170.0, 46.0)], all);
        assert_eq!(still, rect(96.0, 32.0, 176.0, 64.0));
        assert!(fits(still, part(&[rect(101.0, 37.0, 170.0, 46.0)], all)), "lifted a little");
        // On its way it needs all that lies between, and less again when it is there.
        let way = part(&[rect(100.0, 40.0, 170.0, 46.0), rect(500.0, 40.0, 170.0, 46.0)], all);
        assert!(!fits(still, way) && way.x <= 100.0 && way.right() >= 670.0);
        assert!(!fits(way, part(&[rect(500.0, 40.0, 170.0, 46.0)], all)));
        // Never beyond the room.
        let out = part(&[rect(-30.0, 90.0, 60.0, 60.0)], all);
        assert_eq!((out.x, out.right(), out.bottom()), (0.0, 32.0, 120.0));
    }
}
