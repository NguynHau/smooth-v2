//! The shape of a window that pours out of its icon, like a genie out of its lamp.
use crate::Rect;

/// A level line of the window on its way: where it starts, how high it is, and how wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

/// How wide the window is in the middle of its icon: a point to the eye, but not nothing, for `between` divides by it.
const POINT: f32 = 2.0;

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// From 0 to 1 while `t` goes from `a` to `b`. It starts and ends without a jolt.
fn ease(t: f32, a: f32, b: f32) -> f32 {
    let t = ((t - a) / (b - a)).clamp(0.0, 1.0);
    t * t * t * (t * (6.0 * t - 15.0) + 10.0)
}

/// The same, but more even on the way.
fn glide(t: f32, a: f32, b: f32) -> f32 {
    let t = ((t - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The same place with its two directions exchanged. Beside the window everything here is as it is above and below, once it is
/// turned like this.
pub fn turned(r: Rect) -> Rect {
    Rect { x: r.y, y: r.x, w: r.h, h: r.w }
}

/// Where a level line of the window is, `v` from 0 at its top to 1 at its bottom, when `p` of the way is done.
/// The end far from the icon is pulled out first, and grows as wide as it is far; the near one stays in the icon until
/// the rest is on its way.
pub fn line(win: Rect, icon: Rect, v: f32, p: f32) -> Line {
    let mouth = icon.cy();
    let below = mouth > win.cy();
    let (far, near) = if below { (win.y, win.bottom()) } else { (win.bottom(), win.y) };
    let head = lerp(mouth, far, glide(p, 0.0, 0.9));
    let tail = lerp(mouth, near, ease(p, 0.4, 1.0));
    let y = lerp(head, tail, if below { v } else { 1.0 - v });
    // The body bends along one fixed funnel, which opens at the end.
    let narrow = glide((y - far) / (mouth - far), 0.0, 1.0) * (1.0 - ease(p, 0.4, 1.0));
    Line { x: lerp(win.x, icon.cx() - POINT / 2.0, narrow), y, w: lerp(win.w, POINT, narrow) }
}

/// What turns a strip, `w` wide and `h` high, into the piece between two level lines, straight at the sides. As
/// `[xx, yx, x, yy, y, yw]`: a point `(x, y)` goes to `(xx·x + yx·y + x0, yy·y + y0) / (1 + yw·y)`.
pub fn between(top: Line, bottom: Line, w: f32, h: f32) -> [f32; 6] {
    let k = top.w / bottom.w;
    [top.w / w, (bottom.x * k - top.x) / h, top.x, (bottom.y * k - top.y) / h, top.y, (k - 1.0) / h]
}

/// Where the numbers of `between` belong in the matrix of a strip, as `(row, column)`. `aside`: they were made for turned
/// places, and the strip itself stands upright.
pub fn cells(aside: bool) -> [(i32, i32); 6] {
    if aside {
        [(1, 1), (0, 1), (3, 1), (0, 0), (3, 0), (0, 3)]
    } else {
        [(0, 0), (1, 0), (3, 0), (1, 1), (3, 1), (1, 3)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rect;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.05
    }

    #[test]
    fn it_starts_in_the_icon_and_ends_as_the_window() {
        let win = rect(300.0, 200.0, 1000.0, 700.0);
        for icon in [rect(1400.0, 1040.0, 40.0, 40.0), rect(500.0, 10.0, 40.0, 40.0), rect(500.0, 870.0, 40.0, 40.0)] {
            for v in [0.0, 0.3, 1.0] {
                let l = line(win, icon, v, 0.0);
                assert!(close(l.x + l.w / 2.0, icon.cx()) && close(l.y, icon.cy()) && close(l.w, POINT), "{l:?}");
                let l = line(win, icon, v, 1.0);
                assert!(close(l.x, win.x) && close(l.y, win.y + v * win.h) && close(l.w, win.w), "{l:?}");
            }
        }
    }
    #[test]
    fn halfway_the_near_end_is_narrow_and_the_far_end_wide() {
        let win = rect(300.0, 200.0, 1000.0, 700.0);
        let below = rect(700.0, 1040.0, 40.0, 40.0);
        let above = rect(700.0, 10.0, 40.0, 40.0);
        let wide = |icon, v| line(win, icon, v, 0.5).w;
        assert!(wide(below, 0.0) > 3.0 * wide(below, 1.0));
        assert!(wide(above, 1.0) > 3.0 * wide(above, 0.0));
    }
    #[test]
    fn it_grows_as_wide_as_it_is_pulled_far() {
        let win = rect(300.0, 200.0, 1000.0, 700.0);
        for (icon, v) in [(rect(700.0, 1040.0, 40.0, 40.0), 0.0), (rect(700.0, 10.0, 40.0, 40.0), 1.0)] {
            let far = win.y + v * win.h;
            for p in 0..=50 {
                let l = line(win, icon, v, p as f32 / 50.0);
                let pulled = (l.y - icon.cy()) / (far - icon.cy());
                let grown = (l.w - POINT) / (win.w - POINT);
                assert!((pulled - grown).abs() < 0.2, "{p}: {pulled} {grown}");
            }
        }
    }
    #[test]
    fn beside_the_window_it_pours_sideways() {
        let win = rect(300.0, 200.0, 1000.0, 700.0);
        for icon in [rect(10.0, 500.0, 40.0, 40.0), rect(1870.0, 500.0, 40.0, 40.0)] {
            let (n, w) = (20, win.w / 20.0);
            // Where the compositor puts a point of an upright strip.
            let at = |i: usize, p: f32, x: f32, y: f32| {
                let line = |i: usize| line(turned(win), turned(icon), i as f32 / n as f32, p);
                let mut m = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0f32]];
                for ((row, column), v) in cells(true).into_iter().zip(between(line(i), line(i + 1), win.h, w)) {
                    m[row as usize][column as usize] = v;
                }
                let to = |c: usize| x * m[0][c] + y * m[1][c] + m[3][c];
                (to(0) / to(3), to(1) / to(3))
            };
            for i in 0..n {
                for (x, y) in [(0.0, 0.0), (w, 0.0), (0.0, win.h), (w, win.h)] {
                    let there = at(i, 1.0, x, y);
                    assert!(close(there.0, win.x + i as f32 * w + x) && close(there.1, win.y + y), "{i}: {there:?}");
                    let lamp = at(i, 0.0, x, y);
                    assert!((lamp.0 - icon.cx()).abs() < 1.5 && (lamp.1 - icon.cy()).abs() < 1.5, "{i}: {lamp:?}");
                }
            }
            // Halfway the side next to the icon is the narrow one.
            let tall = |i: usize, x: f32| at(i, 0.5, x, win.h).1 - at(i, 0.5, x, 0.0).1;
            let (left, right) = (tall(0, 0.0), tall(n - 1, w));
            assert!(if icon.x < win.x { right > 3.0 * left } else { left > 3.0 * right }, "{left} {right}");
        }
    }
    #[test]
    fn lines_never_cross() {
        let win = rect(0.0, 0.0, 1920.0, 1080.0);
        for icon in [rect(900.0, 1030.0, 40.0, 40.0), rect(900.0, 10.0, 40.0, 40.0)] {
            for p in 0..=50 {
                let y = |i: i32| line(win, icon, i as f32 / 20.0, p as f32 / 50.0).y;
                assert!((0..20).all(|i| y(i) <= y(i + 1) + 0.01), "{p}");
            }
        }
    }
    #[test]
    fn a_strip_meets_all_four_corners() {
        let (a, b) = (Line { x: 10.0, y: 20.0, w: 50.0 }, Line { x: 30.0, y: 90.0, w: 400.0 });
        let [xx, yx, x0, yy, y0, yw] = between(a, b, 800.0, 25.0);
        let at = |x: f32, y: f32| ((xx * x + yx * y + x0) / (1.0 + yw * y), (yy * y + y0) / (1.0 + yw * y));
        for (from, to) in [((0.0, 0.0), (10.0, 20.0)), ((800.0, 0.0), (60.0, 20.0)), ((0.0, 25.0), (30.0, 90.0)), ((800.0, 25.0), (430.0, 90.0))] {
            let q = at(from.0, from.1);
            assert!(close(q.0, to.0) && close(q.1, to.1), "{q:?} {to:?}");
        }
    }
}
