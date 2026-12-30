//! Live pictures of other windows, drawn by the window manager on top of everything else in ours.
use smooth_motion::{curve, Animated};
use smooth_shapes::{pour, rect, Rect};
use std::ffi::c_void;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::*;
use windows_numerics::Matrix3x2;

type Shared = unsafe extern "system" fn(HWND, HWND, u32, *const DWM_THUMBNAIL_PROPERTIES, *mut c_void, *mut *mut c_void, *mut isize) -> HRESULT;

/// Not in the documentation, but what the system's own window switcher is made of. Without it
/// the pictures still work, only their corners are square.
fn shared() -> Option<Shared> {
    unsafe {
        let f = GetProcAddress(GetModuleHandleW(w!("dwmapi.dll")).ok()?, PCSTR(147 as _))?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Shared>(f))
    }
}

struct Tree {
    dev: IDCompositionDesktopDevice,
    host: IDCompositionVisual2,
    _target: IDCompositionTarget,
}

impl Tree {
    fn new(win: HWND) -> Option<Tree> {
        unsafe {
            (|| -> Result<Tree> {
                let dev: IDCompositionDesktopDevice = DCompositionCreateDevice2(None)?;
                let _target = dev.CreateTargetForHwnd(win, true)?;
                let host = dev.CreateVisual()?;
                _target.SetRoot(&host)?;
                Ok(Tree { dev, host, _target })
            })()
            .ok()
        }
    }
    fn valid(&self) -> bool {
        unsafe {
            match self.dev.cast::<IDCompositionDevice>() {
                Ok(d) => d.CheckDeviceState().is_ok_and(|ok| ok.as_bool()),
                Err(_) => true,
            }
        }
    }
}

/// How many times faster than it comes out a window on its way becomes visible.
const SEEN: f32 = 20.0;
/// The curves of its way are made of pieces this long, in seconds.
const STEP: f32 = 1.0 / 60.0;
/// They end when this much of the way is left: `pour` is so flat there that nothing can be seen of the rest.
const REST: f32 = 0.005;
/// Each strip reaches this far under the next, so no gap shows between them.
const LAP: f32 = 2.0;

pub struct Thumbs {
    win: HWND,
    tree: Option<Tree>,
    shown: Vec<Pic>,
    /// The last list applied on the current tree, including windows DWM refused to register.
    wanted: Vec<(isize, Rect)>,
    flight: Option<Flight>,
}

/// The picture of a window between its icon and its place, cut into strips that bend together: level ones, or upright ones if
/// the icon is beside it.
struct Flight {
    all: IDCompositionVisual2,
    strips: Vec<Strip>,
    /// Both turned, if it goes sideways.
    icon: Rect,
    to: Rect,
    aside: bool,
}
struct Strip {
    id: isize,
    turn: IDCompositionMatrixTransform3D,
}

struct Pic {
    source: isize,
    /// The place it was given, and the part of it that it fills.
    at: Rect,
    fills: Rect,
    id: isize,
    /// Only with rounded corners.
    page: Option<IDCompositionVisual2>,
}

#[derive(Debug, PartialEq)]
enum Recovery {
    /// Committed cleanly, or nothing needed DirectComposition.
    Done,
    /// Device failed on first try: drop it, build a fresh one, and try rounded thumbnails again.
    Rebuild,
    /// Still failing after a rebuild: drop it and fall back to plain DWM thumbnails.
    Plain,
}

fn after_commit(ok: bool, rebuilt: bool) -> Recovery {
    if ok {
        Recovery::Done
    } else if !rebuilt {
        Recovery::Rebuild
    } else {
        Recovery::Plain
    }
}

fn settled(tree_valid: bool, wanted: &[(isize, Rect)], list: &[(isize, Rect)]) -> bool {
    tree_valid && wanted == list
}

impl Thumbs {
    pub fn new(win: isize) -> Thumbs {
        Thumbs { win: HWND(win as _), tree: None, shown: vec![], wanted: vec![], flight: None }
    }
    /// Whether the composition device, if created, is still valid.
    pub fn healthy(&self) -> bool {
        self.tree.as_ref().is_none_or(Tree::valid)
    }
    fn tree(&mut self) -> Option<&Tree> {
        if !self.healthy() {
            self.tree = None;
        }
        if self.tree.is_none() {
            self.tree = Tree::new(self.win);
        }
        self.tree.as_ref()
    }
    /// Whether this exact list has already been applied on a healthy device.
    pub fn shows(&self, list: &[(isize, Rect)]) -> bool {
        settled(self.healthy(), &self.wanted, list)
    }
    /// Drop the composition device so the next preview builds a fresh one after a display or DWM reset.
    pub fn recover(&mut self) {
        self.end_flight();
        self.clear();
        self.tree = None;
    }
    /// Show exactly these windows at these places, in pixels of our window. Each is fitted inside its place.
    pub fn show(&mut self, list: &[(isize, Rect)], radius: f32) {
        if !self.healthy() {
            self.recover();
        }
        if self.wanted == list {
            return;
        }
        self.apply(list, radius, true);
        let mut rebuilt = false;
        loop {
            let ok = self.tree.as_ref().is_none_or(|t| unsafe { t.dev.Commit() }.is_ok());
            match after_commit(ok, rebuilt) {
                Recovery::Done => break,
                Recovery::Rebuild => {
                    rebuilt = true;
                    self.recover();
                    self.apply(list, radius, true);
                }
                Recovery::Plain => {
                    self.recover();
                    self.apply(list, radius, false);
                    break;
                }
            }
        }
        self.wanted.clear();
        self.wanted.extend_from_slice(list);
    }
    fn apply(&mut self, list: &[(isize, Rect)], radius: f32, rounded: bool) {
        let mut old = std::mem::take(&mut self.shown);
        for (source, at) in list {
            // Starting over makes it blink, so one that has only moved is moved. Rounding to whole
            // pixels may have changed its size by one.
            let same = |p: &Pic| p.source == *source && (p.at.w - at.w).abs() < 1.5 && (p.at.h - at.h).abs() < 1.5;
            let pic = match old.iter().position(same) {
                Some(i) => Some(old.remove(i).moved(*at)),
                None => self.add(*source, *at, radius, rounded),
            };
            self.shown.extend(pic);
        }
        for p in old {
            self.drop_pic(p);
        }
    }
    /// Whether any of these windows is on show.
    pub fn any(&self, list: &[(isize, Rect)]) -> bool {
        self.shown.iter().any(|p| list.iter().any(|l| l.0 == p.source))
    }
    pub fn clear(&mut self) {
        self.wanted.clear();
        if self.shown.is_empty() {
            if !self.healthy() {
                self.tree = None;
            }
            return;
        }
        for p in std::mem::take(&mut self.shown) {
            self.drop_pic(p);
        }
        if let Some(t) = &self.tree {
            if !t.valid() || unsafe { t.dev.Commit() }.is_err() {
                self.tree = None;
            }
        }
    }
    fn drop_pic(&self, p: Pic) {
        unsafe {
            let _ = DwmUnregisterThumbnail(p.id);
            if let (Some(v), Some(t)) = (p.page, &self.tree) {
                let _ = t.host.RemoveVisual(&v);
            }
        }
    }
    /// How large the picture of a window is. One that was put away keeps its last; one that was never open has none.
    pub fn size(&self, source: isize) -> Option<(f32, f32)> {
        unsafe {
            let id = DwmRegisterThumbnail(self.win, HWND(source as _)).ok()?;
            let size = DwmQueryThumbnailSourceSize(id);
            let _ = DwmUnregisterThumbnail(id);
            size.ok().filter(|s| s.cx > 0 && s.cy > 0).map(|s| (s.cx as f32, s.cy as f32))
        }
    }
    /// Let the picture of a window pour out of its icon to its place, in pixels of our window, as far along as `way`
    /// says, from 0 to 1. `aside`: to the left or right instead of up or down. The compositor moves it. `false`: it cannot.
    #[allow(clippy::too_many_arguments)]
    pub fn fly(&mut self, source: isize, icon: Rect, to: Rect, aside: bool, radius: f32, way: &Animated, now: Instant) -> bool {
        self.end_flight();
        let win = self.win;
        let Some(t) = self.tree() else { return false };
        let Ok(all) = (unsafe { t.dev.CreateVisual() }) else { return false };
        let n = (if aside { to.w } else { to.h } / 36.0).clamp(12.0, 24.0) as usize;
        let mut strips = Vec::with_capacity(n);
        let whole = (0..n).all(|i| strip(win, HWND(source as _), t, &all, to, aside, radius, i, n).map(|s| strips.push(s)).is_some());
        let on = whole && unsafe { t.host.AddVisual(&all, false, None) }.is_ok();
        let turn = |r: Rect| if aside { pour::turned(r) } else { r };
        self.flight = Some(Flight { all, strips, icon: turn(icon), to: turn(to), aside });
        let on = on && self.steer(way, now);
        if !on {
            self.end_flight();
        }
        on
    }
    /// It has a new way to go, from where it is.
    pub fn steer(&self, way: &Animated, now: Instant) -> bool {
        let (Some(f), Some(t)) = (&self.flight, &self.tree) else { return false };
        let mut stops: Vec<f32> = way.stops(now, STEP, REST).into_iter().map(|p| p.clamp(0.0, 1.0)).collect();
        // A curve has a length, even that of a picture that waits.
        if stops.len() == 1 {
            stops.push(stops[0]);
        }
        let n = f.strips.len();
        let h = f.to.h / n as f32;
        let go = || -> Result<()> {
            unsafe {
                let dev: IDCompositionDevice2 = t.dev.cast()?;
                let along = |values: &[f32]| -> Result<IDCompositionAnimation> {
                    let c = dev.CreateAnimation()?;
                    for (at, [c0, c1, c2, c3]) in curve(values, STEP) {
                        c.AddCubic(at as f64, c0, c1, c2, c3)?;
                    }
                    c.End(((values.len() - 1) as f32 * STEP) as f64, values[values.len() - 1])?;
                    Ok(c)
                };
                let mut line: Vec<_> = stops.iter().map(|p| pour::line(f.to, f.icon, 0.0, *p)).collect();
                for (i, s) in f.strips.iter().enumerate() {
                    let next: Vec<_> = stops.iter().map(|p| pour::line(f.to, f.icon, (i + 1) as f32 / n as f32, *p)).collect();
                    let shapes: Vec<_> = line.iter().zip(&next).map(|(a, b)| pour::between(*a, *b, f.to.w, h)).collect();
                    for (k, (row, column)) in pour::cells(f.aside).into_iter().enumerate() {
                        let values: Vec<f32> = shapes.iter().map(|m| m[k]).collect();
                        s.turn.SetMatrixElement(row, column, &along(&values)?)?;
                    }
                    line = next;
                }
                let seen: Vec<f32> = stops.iter().map(|p| (p * SEEN).min(1.0)).collect();
                f.all.cast::<IDCompositionVisual3>()?.SetOpacity(&along(&seen)?)?;
                t.dev.Commit()
            }
        };
        go().is_ok()
    }
    /// Let the picture fade away where it is.
    pub fn fade_flight(&self, time: Duration) {
        let (Some(f), Some(t)) = (&self.flight, &self.tree) else { return };
        let time = time.as_secs_f32().max(0.001);
        let go = || -> Result<()> {
            unsafe {
                let c = t.dev.cast::<IDCompositionDevice2>()?.CreateAnimation()?;
                c.AddCubic(0.0, 1.0, -1.0 / time, 0.0, 0.0)?;
                c.End(time as f64, 0.0)?;
                f.all.cast::<IDCompositionVisual3>()?.SetOpacity(&c)?;
                t.dev.Commit()
            }
        };
        let _ = go();
    }
    pub fn end_flight(&mut self) {
        let Some(f) = self.flight.take() else { return };
        unsafe {
            for s in &f.strips {
                let _ = DwmUnregisterThumbnail(s.id);
            }
            if let Some(t) = &self.tree {
                let _ = t.host.RemoveVisual(&f.all);
                let _ = t.dev.Commit();
            }
        }
    }
    fn add(&mut self, src: isize, at: Rect, radius: f32, rounded: bool) -> Option<Pic> {
        let win = self.win;
        let source = HWND(src as _);
        unsafe {
            let plain = DwmRegisterThumbnail(win, source).ok()?;
            let size = DwmQueryThumbnailSourceSize(plain).unwrap_or_default();
            if size.cx <= 0 || size.cy <= 0 {
                let _ = DwmUnregisterThumbnail(plain);
                return None;
            }
            let (w, h) = (size.cx as f32, size.cy as f32);
            let k = (at.w / w).min(at.h / h).min(1.0);
            let q = at.center((w * k).round().max(1.0), (h * k).round().max(1.0));
            let q = rect(q.x.round(), q.y.round(), q.w, q.h);
            let whole = RECT { left: 0, top: 0, right: size.cx, bottom: size.cy };
            if rounded {
                if let (Some(f), Some(t)) = (shared(), self.tree()) {
                    const ENABLE_3D: u32 = 0x400_0000;
                    // Windows makes it small. Shrunk by the compositor, text loses whole rows of pixels.
                    let p = DWM_THUMBNAIL_PROPERTIES {
                        dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | ENABLE_3D,
                        rcDestination: RECT { left: 0, top: 0, right: q.w as i32, bottom: q.h as i32 },
                        rcSource: whole,
                        opacity: 255,
                        fVisible: true.into(),
                        ..Default::default()
                    };
                    let (mut v, mut id) = (std::ptr::null_mut(), 0isize);
                    if f(win, source, 2, &p, t.dev.as_raw(), &mut v, &mut id).is_ok() && !v.is_null() {
                        let v = IUnknown::from_raw(v);
                        if let Ok(page) = place(t, &v, q, radius) {
                            let _ = DwmUnregisterThumbnail(plain);
                            return Some(Pic { source: src, at, fills: q, id, page: Some(page) });
                        }
                        let _ = DwmUnregisterThumbnail(id);
                    }
                }
            }
            let p = Pic { source: src, at, fills: q, id: plain, page: None };
            p.put();
            Some(p)
        }
    }
}

impl Pic {
    fn moved(mut self, at: Rect) -> Pic {
        let q = at.center(self.fills.w, self.fills.h);
        // Between two pixels it would be blurred.
        self.fills = rect(q.x.round(), q.y.round(), q.w, q.h);
        self.at = at;
        self.put();
        self
    }
    fn put(&self) {
        let q = self.fills;
        unsafe {
            let _ = match &self.page {
                Some(v) => v.SetTransform2(&Matrix3x2::translation(q.x, q.y)),
                None => {
                    let to = RECT { left: q.x as i32, top: q.y as i32, right: q.right() as i32, bottom: q.bottom() as i32 };
                    let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION, rcDestination: to, fVisible: true.into(), ..Default::default() };
                    DwmUpdateThumbnailProperties(self.id, &p)
                }
            };
        }
    }
}

/// The picture of a window as something that can be put into a tree, and what to give back afterwards.
fn live(win: HWND, source: HWND, size: SIZE, more: u32, t: &Tree) -> Option<(IUnknown, isize)> {
    const ENABLE_3D: u32 = 0x400_0000;
    let whole = RECT { left: 0, top: 0, right: size.cx, bottom: size.cy };
    let p = DWM_THUMBNAIL_PROPERTIES {
        dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY | ENABLE_3D | more,
        rcDestination: whole,
        rcSource: whole,
        opacity: 255,
        fVisible: true.into(),
        ..Default::default()
    };
    let (mut v, mut id) = (std::ptr::null_mut(), 0isize);
    unsafe { (shared()?(win, source, 2, &p, t.dev.as_raw(), &mut v, &mut id).is_ok() && !v.is_null()).then(|| (IUnknown::from_raw(v), id)) }
}

/// One of `n` strips of the picture of a window that will be at `to`.
#[allow(clippy::too_many_arguments)]
fn strip(win: HWND, source: HWND, t: &Tree, all: &IDCompositionVisual2, to: Rect, aside: bool, radius: f32, i: usize, n: usize) -> Option<Strip> {
    // What the strip shows of the picture. All but the last reach under the next.
    let lap = if i + 1 < n { LAP } else { 0.0 };
    let (w, h, wide, high) = if aside { (to.w / n as f32, 0.0, to.w / n as f32 + lap, to.h) } else { (0.0, to.h / n as f32, to.w, to.h / n as f32 + lap) };
    let (first, last) = (i == 0, i + 1 == n);
    // Without saying which part of the window: that would count from its invisible edge, and the picture would lie beside it.
    let (v, id) = live(win, source, SIZE { cx: to.w as i32, cy: to.h as i32 }, 0, t)?;
    let make = || -> Result<IDCompositionMatrixTransform3D> {
        unsafe {
            let v: IDCompositionVisual2 = v.cast()?;
            v.SetOffsetX2(-w * i as f32)?;
            v.SetOffsetY2(-h * i as f32)?;
            let clip = t.dev.CreateRectangleClip()?;
            clip.SetLeft2(0.0)?;
            clip.SetTop2(0.0)?;
            clip.SetRight2(wide)?;
            clip.SetBottom2(high)?;
            if first {
                clip.SetTopLeftRadiusX2(radius)?;
                clip.SetTopLeftRadiusY2(radius)?;
            }
            if if aside { last } else { first } {
                clip.SetTopRightRadiusX2(radius)?;
                clip.SetTopRightRadiusY2(radius)?;
            }
            if if aside { first } else { last } {
                clip.SetBottomLeftRadiusX2(radius)?;
                clip.SetBottomLeftRadiusY2(radius)?;
            }
            if last {
                clip.SetBottomRightRadiusX2(radius)?;
                clip.SetBottomRightRadiusY2(radius)?;
            }
            let cut = t.dev.CreateVisual()?;
            cut.SetClip(&clip)?;
            cut.AddVisual(&v, false, None)?;
            let turn = t.dev.cast::<IDCompositionDevice2>()?.CreateMatrixTransform3D()?;
            let page = t.dev.CreateVisual()?;
            page.SetEffect(&turn)?;
            page.AddVisual(&cut, false, None)?;
            all.AddVisual(&page, false, None)?;
            Ok(turn)
        }
    };
    match make() {
        Ok(turn) => Some(Strip { id, turn }),
        Err(_) => {
            let _ = unsafe { DwmUnregisterThumbnail(id) };
            None
        }
    }
}

fn place(t: &Tree, v: &IUnknown, at: Rect, radius: f32) -> Result<IDCompositionVisual2> {
    unsafe {
        let v: IDCompositionVisual2 = v.cast()?;
        let clip = t.dev.CreateRectangleClip()?;
        clip.SetLeft2(0.0)?;
        clip.SetTop2(0.0)?;
        clip.SetRight2(at.w)?;
        clip.SetBottom2(at.h)?;
        clip.SetTopLeftRadiusX2(radius)?;
        clip.SetTopLeftRadiusY2(radius)?;
        clip.SetTopRightRadiusX2(radius)?;
        clip.SetTopRightRadiusY2(radius)?;
        clip.SetBottomLeftRadiusX2(radius)?;
        clip.SetBottomLeftRadiusY2(radius)?;
        clip.SetBottomRightRadiusX2(radius)?;
        clip.SetBottomRightRadiusY2(radius)?;
        let page = t.dev.CreateVisual()?;
        page.SetTransform2(&Matrix3x2::translation(at.x, at.y))?;
        page.SetClip(&clip)?;
        page.AddVisual(&v, false, None)?;
        t.host.AddVisual(&page, false, None)?;
        Ok(page)
    }
}

impl Drop for Thumbs {
    fn drop(&mut self) {
        self.end_flight();
        self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_failure_rebuilds_once_then_falls_back_to_plain() {
        assert_eq!(after_commit(true, false), Recovery::Done);
        assert_eq!(after_commit(true, true), Recovery::Done);
        assert_eq!(after_commit(false, false), Recovery::Rebuild);
        assert_eq!(after_commit(false, true), Recovery::Plain);
    }

    #[test]
    fn strips_hold_together_between_the_stops() {
        let (icon, to) = (rect(1200.0, 1040.0, 40.0, 40.0), rect(300.0, 100.0, 1200.0, 800.0));
        let t0 = Instant::now();
        let mut way = Animated::new(0.0);
        way.go(t0, 1.0, smooth_motion::Motion::default().rise());
        let stops = way.stops(t0, STEP, REST);
        let (n, h) = (22, 800.0 / 22.0);
        // Halfway between two stops, as the compositor computes it.
        let shape = |i: usize, at: usize| -> [f32; 6] {
            let line = |i: usize, p: f32| pour::line(to, icon, i as f32 / n as f32, p);
            let all: Vec<_> = stops.iter().map(|p| pour::between(line(i, *p), line(i + 1, *p), to.w, h)).collect();
            std::array::from_fn(|k| {
                let (_, [a, b, c, d]) = curve(&all.iter().map(|m| m[k]).collect::<Vec<_>>(), STEP).nth(at).unwrap();
                let u = STEP / 2.0;
                a + u * (b + u * (c + u * d))
            })
        };
        let point = |[xx, yx, x0, yy, y0, yw]: [f32; 6], x: f32, y: f32| ((xx * x + yx * y + x0) / (1.0 + yw * y), (yy * y + y0) / (1.0 + yw * y));
        let mut worst = 0.0f32;
        for at in 0..stops.len() - 1 {
            for i in 0..n - 1 {
                for x in [0.0, to.w] {
                    let (a, b) = (point(shape(i, at), x, h), point(shape(i + 1, at), x, 0.0));
                    worst = worst.max((a.0 - b.0).abs()).max((a.1 - b.1).abs());
                }
            }
        }
        assert!(worst < 1.5, "{worst} px apart");
    }

    #[test]
    fn settled_list_requires_a_healthy_device_and_matching_targets() {
        let a = [(1, rect(0.0, 0.0, 100.0, 60.0))];
        let b = [(2, rect(0.0, 0.0, 100.0, 60.0))];
        assert!(settled(true, &a, &a));
        assert!(!settled(false, &a, &a), "a lost device must rebuild even for the same list");
        assert!(!settled(true, &a, &b));
        assert!(!settled(true, &[], &a));
    }
}
