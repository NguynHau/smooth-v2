// SPDX-License-Identifier: GPL-3.0-only
//! What clear glass with a bright, curved edge looks like. How its light falls, how it bends what is behind and how it protects
//! what is written on it are taken from the shader of MotlySCL's player bar (GPL-3.0-only), so this file is under that licence,
//! unlike the rest of this crate.
use crate::color::{Color, Palette};

/// Clear glass with a bright edge, for the islands.
#[derive(Clone, Debug, PartialEq)]
pub struct Liquid {
    /// How much of what is seen through it is blurred. The rest is as sharp as without glass.
    pub frost: f32,
    /// A colour over what is behind, `.1 * brightness + .2` dense: dark glass covers only what is bright, light glass only what
    /// is dark.
    pub scrim: (Color, f32, f32),
    /// The same for a picture of the wallpaper, which hides what is behind: it becomes `.0 * value ^ .1 + .2`.
    pub curve: (f32, f32, f32),
    pub saturation: f32,
    /// Top and bottom.
    pub tint: (Color, Color),
    /// The lower part is a little darker, as on anything round: top and bottom.
    pub shade: (Color, Color),
    /// How bright the edge is, see `glint`.
    pub shine: f32,
}

impl Liquid {
    /// The strength of the tint in the settings is for panels, which have more to read on them. This is always as clear.
    pub fn new(p: &Palette) -> Self {
        let (frost, body) = if p.dark { (0.26, 0.13) } else { (0.32, 0.28) };
        Self {
            frost,
            scrim: if p.dark { (p.tint.1.alpha(1.0), 1.0, -0.3) } else { (Color::WHITE, -0.8, 0.5) },
            curve: if p.dark { (0.45, 0.6, 0.0) } else { (0.45, 0.8, 0.55) },
            saturation: if p.dark { 1.5 } else { 1.34 },
            tint: (p.tint.0.alpha(body), p.tint.1.alpha(body)),
            shade: (Color::BLACK.alpha(0.0), Color::BLACK.alpha(if p.dark { 0.06 } else { 0.03 })),
            shine: 1.2,
        }
    }
}

/// How bright the edge of round glass is `inside` units within it, where it faces `(x, y)`, down being positive. `deep`: how far
/// in the glass is curved; `up`: 1 at its top and 0 at its bottom. There is a strong light on the upper left and a weak one on
/// the lower right.
pub fn glint(inside: f32, (x, y): (f32, f32), deep: f32, up: f32) -> f32 {
    let smooth = |from: f32, to: f32, v: f32| {
        let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let unit = |v: [f32; 3]| {
        let l = v.iter().map(|c| c * c).sum::<f32>().sqrt();
        v.map(|c| c / l)
    };
    let dot = |a: [f32; 3], b: [f32; 3]| (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).max(0.0);
    let (inside, up_y) = (inside.max(0.0), -y);
    let t = (1.0 - inside / deep).clamp(0.0, 1.0);
    let slope = t / (1.0 - t * t).max(0.0).sqrt().max(0.22);
    let n = unit([x * slope * 0.5, up_y * slope * 0.5, 1.0]);
    let key = dot(n, unit([-0.68, 0.72, 0.50])).powi(18) * 0.68;
    let fill = dot(n, unit([0.74, -0.58, 0.42])).powi(14) * 0.28;
    let grazing = (1.0 - n[2]).clamp(0.0, 1.0).powf(2.2);
    let flat = [x, up_y, 0.0];
    let line = dot(flat, unit([-0.65, 0.76, 0.0])).powf(2.2) * 0.52 + dot(flat, unit([0.70, -0.71, 0.0])).powf(2.6) * 0.28;
    let bevel = (1.0 - smooth(0.0, deep * 0.55, inside)) * smooth(0.35, 1.0, up) * 0.14;
    (1.0 - smooth(0.0, 1.8, inside)) * (0.17 + line) + (-inside / 3.8).exp() * (0.06 + (key + fill) * 0.85 + grazing * 0.24) + bevel
}

/// How far the curved part reaches in from the edge of glass that is `side` units across at its narrowest.
pub fn deep(side: f32) -> f32 {
    (side * 0.38).clamp(12.0, 34.0)
}
/// From how much further in light comes to a point `inside` units within the edge.
pub fn bend(inside: f32, deep: f32) -> f32 {
    let t = (1.0 - inside.max(0.0) / deep).clamp(0.0, 1.0);
    let slope = t / (1.0 - t * t).max(0.0).sqrt().max(0.22);
    let b = t * t * (3.0 - 2.0 * t);
    (b * b * 0.68 + slope * 0.15 * b) * 26.0
}
/// The flat part enlarges a little: this much of what it covers is seen in it.
const ENLARGES: f32 = 0.981;
/// Where the rings begin that stand for the curve, as parts of `deep`. The last one is the flat part.
/// The window manager draws each of them again with everything it draws, so there are not more than it takes.
pub const RINGS: [f32; 7] = [0.0, 0.1, 0.22, 0.36, 0.52, 0.72, 1.0];

/// A ring of glass with half sides `w` and `h`, all in units: how far in it begins, and which part of the way from the middle
/// the light comes from that is seen at its edge.
pub fn ring(i: usize, (w, h): (f32, f32)) -> (f32, (f32, f32)) {
    let deep = deep(2.0 * w.min(h));
    let from = RINGS[i] * deep;
    let to = RINGS.get(i + 1).map_or(from, |r| r * deep);
    let by = bend((from + to) / 2.0, deep);
    let part = |half: f32| {
        let half = (half - from).max(1.0);
        ((half - by) / half).max(0.2) * ENLARGES
    };
    (from, (part(w), part(h)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::rgb;

    /// Whatever grey is behind the clear glass, from black to white.
    #[test]
    fn text_on_liquid_glass_is_readable() {
        for dark in [true, false] {
            let p = Palette::new(dark, rgb(0xfb923c), 0.6);
            let l = Liquid::new(&p);
            for v in (0..=20).map(|i| i as f32 / 20.0) {
                let grey = |v| Color { r: v, g: v, b: v, a: 1.0 };
                let covered = grey(v).mix(l.scrim.0, (l.scrim.1 * v + l.scrim.2).clamp(0.0, 1.0));
                let picture = grey((l.curve.0 * v.powf(l.curve.1) + l.curve.2).min(1.0));
                let ends = [(l.tint.0, l.shade.0), (l.tint.1, l.shade.1)];
                for (behind, (tint, shade)) in [covered, picture].into_iter().flat_map(|b| ends.map(|e| (b, e))) {
                    let on = [tint, shade].into_iter().fold(behind, |c, t| c.mix(t.alpha(1.0), t.a));
                    assert!(p.text.contrast(on) >= 4.5, "dark {dark}, {v}: {}", p.text.contrast(on));
                }
            }
        }
    }
    /// The tint of the settings changes panels, not the clearness of the islands.
    #[test]
    fn liquid_glass_is_always_as_clear() {
        let at = |s| Liquid::new(&Palette::new(true, rgb(0xfb923c), s));
        assert_eq!(at(0.3), at(0.95));
        assert_eq!((at(0.6).tint.0.a, at(0.6).frost), (0.13, 0.26));
    }
    #[test]
    fn light_falls_on_the_edge_from_the_upper_left() {
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let on = |n, up| glint(0.0, n, 17.0, up);
        let (left_top, top, right_top) = (on((-s, -s), 0.9), on((0.0, -1.0), 1.0), on((s, -s), 0.9));
        let (left_bottom, bottom, right_bottom) = (on((-s, s), 0.1), on((0.0, 1.0), 0.0), on((s, s), 0.1));
        assert!(left_top > top && top > right_top && right_bottom > bottom && bottom > left_bottom);
        assert!(left_top > right_bottom);
        // It gets lost further in, and the middle is plain.
        assert!(glint(3.0, (0.0, -1.0), 17.0, 1.0) < top / 2.0);
        assert!(glint(20.0, (0.0, -1.0), 17.0, 0.5) < 0.01);
    }
    #[test]
    fn the_edge_bends_and_the_middle_does_not() {
        let d = deep(46.0);
        assert!(bend(1.0, d) > 15.0 && bend(d * 0.5, d) < 7.0 && bend(d, d) == 0.0);
        let all: Vec<_> = (0..RINGS.len()).map(|i| ring(i, (200.0, 23.0))).collect();
        assert!(all.windows(2).all(|r| r[0].0 < r[1].0 && r[0].1 .1 <= r[1].1 .1), "less and less further in");
        assert_eq!(all[RINGS.len() - 1].1, (ENLARGES, ENLARGES));
        // Never turned around, however small the glass is.
        assert!((0..RINGS.len()).all(|i| ring(i, (4.0, 4.0)).1 .0 > 0.0));
    }
}
