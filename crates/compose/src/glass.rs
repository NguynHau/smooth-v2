//! A piece of glass: backdrop, tint, rim, shadow and content that all follow one shape.
//!
//! The shape is five numbers in one property set. Springs run on those numbers inside the
//! compositor, and everything else is an expression of them, so no part can lag behind another.
use crate::effect::Effect;
use crate::gfx::Gfx;
use smooth_motion::{Animated, Spring};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::liquid::{glint, Liquid};
use smooth_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::{IReference, PropertyValue, TimeSpan};
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

pub fn ui_color(c: Color) -> windows::UI::Color {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    windows::UI::Color { A: q(c.a), R: q(c.r), G: q(c.g), B: q(c.b) }
}
pub fn single(v: f32) -> Result<IReference<f32>> {
    PropertyValue::CreateSingle(v)?.cast()
}
pub fn span(d: Duration) -> TimeSpan {
    TimeSpan { Duration: (d.as_nanos() / 100) as i64 }
}

/// How the glass is made; shared by all pieces on one screen.
#[derive(Clone)]
pub enum Backdrop {
    /// What is behind the window, blurred live by the compositor.
    Live,
    /// The wallpaper, blurred once. Placed at the origin of the overlay.
    Wallpaper(CompositionBrush),
    Solid,
}

pub struct GlassStyle {
    pub backdrop: Backdrop,
    /// None at all, if nobody wants one.
    shadow: Option<CompositionNineGridBrush>,
    shadow_reach: f32,
    /// How far it falls, and which way.
    shadow_drop: (f32, f32),
    /// What islands look like instead, if they do, and the shadow around them. There is none below clear glass, or it would
    /// be seen through it.
    liquid: Option<Liquid>,
    /// The edge and the shadow of clear glass, by how round it is. It takes few brushes for all islands.
    edges: RefCell<Vec<(u32, [CompositionNineGridBrush; 2])>>,
    strength: f32,
    scale: f32,
}

impl GlassStyle {
    /// `round`: 1 for a shadow of round corners, 0 for one of square ones. `way`: where it falls, `(0, 1)` is down.
    pub fn new(gfx: &Rc<Gfx>, backdrop: Backdrop, scale: f32, (strength, round): (f32, f32), way: (f32, f32), liquid: Option<Liquid>) -> Result<GlassStyle> {
        let reach = (34.0 * scale).round();
        let drop = (reach * 0.18).round();
        let drop = (way.0 * drop, way.1 * drop);
        let corner = (22.0 * scale * round).round();
        let shadow = if strength > 0.0 { Some(nine(gfx, reach + corner, |n| shadow_pixels(n, reach, corner, strength, None))?) } else { None };
        Ok(GlassStyle { backdrop, shadow, shadow_reach: reach, shadow_drop: drop, liquid, edges: RefCell::default(), strength, scale })
    }
    /// The edge and the shadow of clear glass that is so round.
    fn edges(&self, gfx: &Rc<Gfx>, l: &Liquid, radius: u32) -> Result<[CompositionNineGridBrush; 2]> {
        if let Some((_, b)) = self.edges.borrow().iter().find(|e| e.0 == radius) {
            return Ok(b.clone());
        }
        let (r, reach) = (radius as f32, self.shadow_reach);
        // Square glass has a bright edge too, and it reaches in as far.
        let inset = r.max((16.0 * self.scale).round());
        let rim = nine(gfx, inset, |n| rim_pixels(n, r, self.scale, l.shine))?;
        let halo = nine(gfx, reach + inset, |n| shadow_pixels(n, reach, r, self.strength, Some(self.shadow_drop)))?;
        let both = [rim, halo];
        self.edges.borrow_mut().push((radius, both.clone()));
        Ok(both)
    }
}

/// A picture of which only the middle is stretched. `inset`: how far the rest reaches in; `pixels` gets the length of its sides.
fn nine(gfx: &Rc<Gfx>, inset: f32, pixels: impl FnOnce(u32) -> Vec<u8>) -> Result<CompositionNineGridBrush> {
    let n = (inset * 2.0) as u32 + 2;
    let px = pixels(n);
    let layer = gfx.layer()?;
    layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &px))?;
    layer.stretch()?;
    let nine = gfx.compositor.CreateNineGridBrush()?;
    nine.SetInsets(inset)?;
    nine.SetSource(layer.brush())?;
    Ok(nine)
}

/// How far a point is from the edge of a square with round corners around the origin, and which way the edge faces there.
/// Inside it is negative.
fn edge_at((x, y): (f32, f32), half: f32, corner: f32) -> (f32, (f32, f32)) {
    let (qx, qy) = (x.abs() - half + corner, y.abs() - half + corner);
    let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
    let way = if qx > 0.0 && qy > 0.0 {
        let l = qx.hypot(qy);
        (qx / l, qy / l)
    } else if qx > qy {
        (1.0, 0.0)
    } else {
        (0.0, 1.0)
    };
    (d, (way.0.copysign(x), way.1.copysign(y)))
}

/// The light on the edge of clear glass.
fn rim_pixels(n: u32, corner: f32, scale: f32, shine: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (x, y) = (x as f32 + 0.5 - half, y as f32 + 0.5 - half);
            let (d, way) = edge_at((x, y), half, corner);
            let light = glint(-d / scale, way, 17.0, 0.5 - y / n as f32) * shine;
            let a = light.min(1.0) * (0.5 - d).clamp(0.0, 1.0);
            // A trace of blue in the white, blue first.
            out.extend([1.0, 0.97, 0.95, 1.0].map(|c| (a * c * 255.0).round() as u8));
        }
    }
    out
}

/// `hole`: leave out what is below the glass, and let the shadow fall that far from it.
fn shadow_pixels(n: u32, reach: f32, corner: f32, strength: f32, hole: Option<(f32, f32)>) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half - reach;
    let away = |x: f32, y: f32| edge_at((x - half, y - half), edge, corner).0;
    let (dx, dy) = hole.unwrap_or_default();
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = away(x - dx, y - dy);
            // A wide soft fall-off plus a tight contact shadow.
            let soft = (1.0 - (d / reach + 0.12).clamp(0.0, 1.0)).powi(3) * 0.62;
            let tight = (1.0 - (d / (reach * 0.22)).clamp(0.0, 1.0)).powi(2) * 0.30;
            let a = ((soft + tight) * strength).clamp(0.0, 1.0) * if hole.is_some() { (away(x, y) + 0.5).clamp(0.0, 1.0) } else { 1.0 };
            out.extend_from_slice(&[0, 0, 0, (a * 255.0).round() as u8]);
        }
    }
    out
}

/// Where a piece of glass is, in physical pixels of its overlay. `ax`/`ay` say which point of it
/// stays put while it grows: `(0.5, 1.0)` is the middle of the bottom edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub rect: Rect,
    pub radius: f32,
}

/// Where a piece of glass goes, all at the same time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Course {
    /// The resting point and the size.
    place: [Animated; 4],
    anchor: (f32, f32),
    /// Lifted by so much, and how large.
    moved: [Animated; 3],
    pub radius: f32,
}
impl Course {
    /// Its place every `step` seconds from `now` on; the last one is where it stays.
    pub fn stops(&self, now: Instant, step: f32) -> Vec<Rect> {
        let all = self.place.iter().chain(&self.moved).enumerate();
        // A tenth of a pixel, and for the scale as little on something large.
        let ways: Vec<Vec<f32>> = all.map(|(i, a)| a.stops(now, step, if i == 6 { 0.0002 } else { 0.1 })).collect();
        let n = ways.iter().map(Vec::len).max().unwrap_or(1);
        let at = |i: usize, k: usize| ways[k][i.min(ways[k].len() - 1)];
        (0..n)
            .map(|i| {
                let [px, py, w, h, dx, dy, s] = [0, 1, 2, 3, 4, 5, 6].map(|k| at(i, k));
                rect(px - w * self.anchor.0 + dx + w * (1.0 - s) / 2.0, py - h * self.anchor.1 + dy + h * (1.0 - s) / 2.0, w * s, h * s)
            })
            .collect()
    }
}

pub struct Glass {
    gfx: Rc<Gfx>,
    pub root: ContainerVisual,
    props: CompositionPropertySet,
    backdrop: SpriteVisual,
    tint: SpriteVisual,
    /// Hardly a trace of white, and only while the glass is drawn anew.
    veil: SpriteVisual,
    shadow: SpriteVisual,
    rim: ShapeVisual,
    /// Clipped to the shape; its origin is the overlay's origin.
    pub content: ContainerVisual,
    /// Not clipped; its origin is the overlay's origin too.
    pub above: ContainerVisual,
    anchor: Cell<(f32, f32)>,
    values: RefCell<[Animated; 5]>,
    visible: Cell<bool>,
    pressed: Cell<bool>,
    bare: Cell<bool>,
    lifted: Cell<(f32, f32)>,
    /// The same on its way, and how large it is while it is pressed: what `follow` tells about.
    moved: Cell<[Animated; 3]>,
    fade_until: Cell<Option<Instant>>,
    /// Blurs what other glass of the same window shows underneath.
    frost: RefCell<Option<SpriteVisual>>,
    /// Clear glass over the ordinary one, made when it is first wanted, and whether it is to be seen.
    wet: RefCell<Option<Wet>>,
    wet_on: Cell<bool>,
}

/// What makes glass liquid: a clear view of what is behind with light on it, the bright edge, and the shadow around it.
struct Wet {
    /// How much of the ordinary, blurred backdrop is left.
    frost: f32,
    halo: SpriteVisual,
    body: [SpriteVisual; 3],
    edge: SpriteVisual,
    /// What the last two are made for.
    radius: Cell<Option<u32>>,
}

/// From top to bottom.
fn gradient(c: &Compositor, (top, bottom): (Color, Color)) -> Result<CompositionLinearGradientBrush> {
    let b = c.CreateLinearGradientBrush()?;
    b.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
    b.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
    for (at, color) in [(0.0, top), (1.0, bottom)] {
        b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(color))?)?;
    }
    Ok(b)
}

/// What keeps text readable on clear glass. Live, it only covers what is too bright or too dark, and all else is seen through
/// it. A picture of the wallpaper is brought into that range itself.
fn guard(c: &Compositor, behind: &CompositionBrush, live: bool, l: &Liquid) -> Result<CompositionBrush> {
    let src = CompositionEffectSourceParameter::Create(h!("behind"))?.cast::<IGraphicsEffectSource>()?;
    let fx = if live {
        let (color, slope, offset) = l.scrim;
        Effect::veil(src, (color.r, color.g, color.b), slope, offset)
    } else {
        Effect::saturation(Effect::curve(src, l.curve).cast()?, l.saturation)
    };
    let brush = c.CreateEffectFactory(&fx)?.CreateBrush()?;
    brush.SetSourceParameter(h!("behind"), behind)?;
    brush.cast()
}

const NAMES: [&HSTRING; 5] = [h!("px"), h!("py"), h!("w"), h!("h"), h!("r")];

impl Glass {
    pub fn new(gfx: &Rc<Gfx>, overlay: (f32, f32)) -> Result<Glass> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        for n in NAMES.iter().chain(&[h!("ax"), h!("ay")]) {
            props.InsertScalar(n, 0.0)?;
        }
        let expr = |e: &HSTRING| -> Result<ExpressionAnimation> {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("g"), &props)?;
            Ok(x)
        };
        const POS: &str = "Vector2(g.px - g.w * g.ax, g.py - g.h * g.ay)";
        let pos2 = expr(&HSTRING::from(POS))?;
        let pos3 = expr(&HSTRING::from("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?;
        let size = expr(h!("Vector2(g.w, g.h)"))?;
        let radius = expr(h!("Vector2(Min(g.r, Min(g.w, g.h) / 2), Min(g.r, Min(g.w, g.h) / 2))"))?;

        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.StartAnimation(h!("Offset"), &pos2)?;
        geo.StartAnimation(h!("Size"), &size)?;
        geo.StartAnimation(h!("CornerRadius"), &radius)?;

        let root = c.CreateContainerVisual()?;
        let shadow = c.CreateSpriteVisual()?;
        let body = c.CreateContainerVisual()?;
        body.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let (backdrop, tint, veil) = (c.CreateSpriteVisual()?, c.CreateSpriteVisual()?, c.CreateSpriteVisual()?);
        veil.SetBrush(&c.CreateColorBrushWithColor(windows::UI::Color { A: 1, R: 255, G: 255, B: 255 })?)?;
        veil.SetOpacity(0.0)?;
        for v in [&backdrop, &tint, &veil] {
            v.StartAnimation(h!("Offset"), &pos3)?;
            v.StartAnimation(h!("Size"), &size)?;
            body.Children()?.InsertAtTop(v)?;
        }
        let content = c.CreateContainerVisual()?;
        body.Children()?.InsertAtTop(&content)?;
        let above = c.CreateContainerVisual()?;

        let rim = c.CreateShapeVisual()?;
        rim.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        let line = c.CreateRoundedRectangleGeometry()?;
        line.StartAnimation(h!("Offset"), &expr(h!("Vector2(g.px - g.w * g.ax + 0.5, g.py - g.h * g.ay + 0.5)"))?)?;
        line.StartAnimation(h!("Size"), &expr(h!("Vector2(Max(g.w - 1, 0), Max(g.h - 1, 0))"))?)?;
        line.StartAnimation(h!("CornerRadius"), &expr(h!("Vector2(Max(Min(g.r, Min(g.w, g.h) / 2) - 0.5, 0), Max(Min(g.r, Min(g.w, g.h) / 2) - 0.5, 0))"))?)?;
        let shape = c.CreateSpriteShapeWithGeometry(&line)?;
        shape.SetStrokeThickness(1.0)?;
        rim.Shapes()?.Append(&shape)?;

        let kids = root.Children()?;
        kids.InsertAtTop(&shadow)?;
        kids.InsertAtTop(&body)?;
        kids.InsertAtTop(&rim)?;
        kids.InsertAtTop(&above)?;
        root.SetIsVisible(false)?;
        Ok(Glass {
            gfx: gfx.clone(),
            root,
            props,
            backdrop,
            tint,
            veil,
            shadow,
            rim,
            content,
            above,
            anchor: Cell::new((0.0, 0.0)),
            values: RefCell::new([Animated::new(0.0); 5]),
            visible: Cell::new(false),
            pressed: Cell::new(false),
            bare: Cell::new(false),
            lifted: Cell::new((0.0, 0.0)),
            moved: Cell::new([Animated::new(0.0), Animated::new(0.0), Animated::new(1.0)]),
            fade_until: Cell::new(None),
            frost: RefCell::new(None),
            wet: RefCell::new(None),
            wet_on: Cell::new(false),
        })
    }

    /// For glass that lies on other glass. The live backdrop only knows what is behind the window, so
    /// without this the text underneath would shine through. Call it before `style`.
    pub fn over(&self) -> Result<()> {
        let v = self.gfx.compositor.CreateSpriteVisual()?;
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        self.backdrop.Parent()?.Children()?.InsertAbove(&v, &self.backdrop)?;
        self.frost.replace(Some(v));
        Ok(())
    }
    /// A formula in which `g` is the shape.
    fn expr(&self, e: &HSTRING) -> Result<ExpressionAnimation> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(e)?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        Ok(x)
    }

    /// Make it liquid, or ordinary again. `style` always leaves it ordinary.
    pub fn liquid(&self, on: bool, s: &GlassStyle, time: Duration) -> Result<()> {
        let on = on && s.liquid.is_some();
        let fresh = on && self.wet.borrow().is_none();
        if let (true, Some(l)) = (fresh, &s.liquid) {
            let w = self.pour(s, l)?;
            self.wet.replace(Some(w));
        }
        if let (true, Some(l), Some(w)) = (on, &s.liquid, &*self.wet.borrow()) {
            // The light on the edge depends on how round it is, and that changes with the size.
            let radius = self.target().radius.round().max(0.0) as u32;
            if w.radius.get() != Some(radius) {
                let [rim, halo] = s.edges(&self.gfx, l, radius)?;
                w.edge.SetBrush(&rim)?;
                if s.strength > 0.0 {
                    w.halo.SetBrush(&halo)?;
                }
                w.radius.set(Some(radius));
            }
        }
        if self.wet_on.replace(on) == on {
            return Ok(());
        }
        self.dress(if fresh { Duration::ZERO } else { time })
    }
    fn pour(&self, s: &GlassStyle, l: &Liquid) -> Result<Wet> {
        let c = &self.gfx.compositor;
        let (lens, tint, shade) = (c.CreateSpriteVisual()?, c.CreateSpriteVisual()?, c.CreateSpriteVisual()?);
        let behind = match &s.backdrop {
            Backdrop::Live => c.CreateHostBackdropBrush()?.cast()?,
            Backdrop::Wallpaper(b) => b.clone(),
            Backdrop::Solid => self.backdrop.Brush()?,
        };
        let live = matches!(s.backdrop, Backdrop::Live);
        lens.SetBrush(&guard(c, &behind, live, l)?)?;
        tint.SetBrush(&gradient(c, l.tint)?)?;
        shade.SetBrush(&gradient(c, l.shade)?)?;
        let body = [lens, tint, shade];
        for (i, v) in body.iter().enumerate() {
            if let (0, Backdrop::Wallpaper(_)) = (i, &s.backdrop) {
                // Drawn as if it were the whole screen.
                v.SetSize(self.rim.Size()?)?;
            } else {
                v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
                v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
            }
        }

        let (halo, edge) = (c.CreateSpriteVisual()?, c.CreateSpriteVisual()?);
        for (v, r) in [(&halo, s.shadow_reach), (&edge, 0.0)] {
            v.StartAnimation(h!("Offset"), &self.expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax - {r}, g.py - g.h * g.ay - {r}, 0)")))?)?;
            v.StartAnimation(h!("Size"), &self.expr(&HSTRING::from(format!("Vector2(g.w + {0}, g.h + {0})", r * 2.0)))?)?;
        }

        // Nothing of it goes in before all of it is made.
        let below = self.veil.Parent()?.Children()?;
        for v in &body {
            v.SetOpacity(0.0)?;
            below.InsertBelow(v, &self.veil)?;
        }
        edge.SetOpacity(0.0)?;
        self.root.Children()?.InsertAbove(&edge, &self.rim)?;
        halo.SetOpacity(0.0)?;
        self.root.Children()?.InsertAtBottom(&halo)?;
        Ok(Wet { frost: if live { l.frost } else { 1.0 }, halo, body, edge, radius: Cell::new(None) })
    }
    /// Show the parts that make up how it is to look now.
    fn dress(&self, time: Duration) -> Result<()> {
        let (whole, wet) = (!self.bare.get(), self.wet_on.get());
        let show = |v: &Visual, on: bool| fade(v, None, if on { 1.0 } else { 0.0 }, time, Duration::ZERO);
        let left = self.wet.borrow().as_ref().filter(|_| wet).map_or(1.0, |w| w.frost);
        fade(&self.backdrop, None, if whole { left } else { 0.0 }, time, Duration::ZERO)?;
        let plain: [Visual; 3] = [self.shadow.cast()?, self.tint.cast()?, self.rim.cast()?];
        plain.iter().try_for_each(|v| show(v, whole && !wet))?;
        if let Some(w) = &*self.wet.borrow() {
            w.body.iter().try_for_each(|v| show(&v.cast()?, whole && wet))?;
            show(&w.edge.cast()?, whole && wet)?;
            show(&w.halo.cast()?, whole && wet)?;
        }
        Ok(())
    }

    pub fn style(&self, s: &GlassStyle, p: &Palette) -> Result<()> {
        if let Some(w) = self.wet.take() {
            for v in &w.body {
                v.Parent()?.Children()?.Remove(v)?;
            }
            self.root.Children()?.Remove(&w.edge)?;
            self.root.Children()?.Remove(&w.halo)?;
        }
        if self.wet_on.replace(false) {
            self.dress(Duration::ZERO)?;
        }
        let c = &self.gfx.compositor;
        match &s.backdrop {
            Backdrop::Live => {
                if let Ok(behind) = c.CreateHostBackdropBrush() {
                    // Raw blur washes colours out; put some life back.
                    let src = CompositionEffectSourceParameter::Create(h!("behind"))?;
                    let fx = Effect::saturation(src.cast::<IGraphicsEffectSource>()?, if p.dark { 1.55 } else { 1.35 });
                    let brush = c.CreateEffectFactory(&fx)?.CreateBrush()?;
                    brush.SetSourceParameter(h!("behind"), &behind)?;
                    self.backdrop.SetBrush(&brush)?;
                } else {
                    self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?;
                }
            }
            Backdrop::Wallpaper(b) => self.backdrop.SetBrush(b)?,
            Backdrop::Solid => self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?,
        }
        if let Some(f) = &*self.frost.borrow() {
            let live = matches!(s.backdrop, Backdrop::Live);
            if live {
                let src = CompositionEffectSourceParameter::Create(h!("below"))?;
                let brush = c.CreateEffectFactory(&Effect::blur(src.cast::<IGraphicsEffectSource>()?, s.shadow_reach * 0.6))?.CreateBrush()?;
                brush.SetSourceParameter(h!("below"), &c.CreateBackdropBrush()?)?;
                f.SetBrush(&brush)?;
            }
            f.SetIsVisible(live)?;
        }
        // The wallpaper is drawn as if the sprite were the whole screen.
        let expr = |e: &HSTRING| self.expr(e);
        if let Backdrop::Wallpaper(_) = s.backdrop {
            self.backdrop.StopAnimation(h!("Offset"))?;
            self.backdrop.StopAnimation(h!("Size"))?;
            self.backdrop.SetOffset(Vector3::default())?;
            self.backdrop.SetSize(self.rim.Size()?)?;
        } else {
            self.backdrop.StartAnimation(h!("Offset"), &expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            self.backdrop.StartAnimation(h!("Size"), &expr(h!("Vector2(g.w, g.h)"))?)?;
        }
        let tint = c.CreateLinearGradientBrush()?;
        tint.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        tint.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(p.tint.0))?)?;
        tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(p.tint.1))?)?;
        self.tint.SetBrush(&tint)?;

        let rim = c.CreateLinearGradientBrush()?;
        rim.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        rim.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(p.rim.0))?)?;
        rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(p.rim.1))?)?;
        let line = self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?;
        line.SetStrokeBrush(&rim)?;
        line.SetStrokeThickness(if p.edge.is_some() { 2.0 } else { 1.0 })?;

        let Some(shadow) = &s.shadow else { return self.shadow.SetBrush(None::<&CompositionBrush>) };
        self.shadow.SetBrush(shadow)?;
        let (r, (dx, dy)) = (s.shadow_reach, s.shadow_drop);
        self.shadow.StartAnimation(h!("Offset"), &expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax - {}, g.py - g.h * g.ay - {}, 0)", r - dx, r - dy)))?)?;
        self.shadow.StartAnimation(h!("Size"), &expr(&HSTRING::from(format!("Vector2(g.w + {}, g.h + {})", r * 2.0, r * 2.0)))?)
    }

    pub fn resize_overlay(&self, w: f32, h: f32) -> Result<()> {
        let s = Vector2 { X: w, Y: h };
        self.rim.SetSize(s)?;
        self.content.Parent()?.cast::<Visual>()?.SetSize(s)
    }

    /// Tie content of size `w`×`h` to the resting point: while the glass grows from its bottom
    /// edge the content stays on that edge and is only uncovered.
    pub fn pin(&self, v: &ContainerVisual, w: f32, h: f32) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(g.px - {w} * g.ax, g.py - {h} * g.ay, 0)")))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }

    /// Keep something of the content so far above the lower edge, wherever that is on its way.
    pub fn hang(&self, v: &impl Interface, x: f32, up: f32) -> Result<()> {
        v.cast::<Visual>()?.StartAnimation(h!("Offset"), &self.expr(&HSTRING::from(format!("Vector3({x}, g.h - {up}, 0)")))?)
    }

    fn numbers(&self, s: Shape) -> [f32; 5] {
        let (ax, ay) = self.anchor.get();
        [s.rect.x + s.rect.w * ax, s.rect.y + s.rect.h * ay, s.rect.w, s.rect.h, s.radius]
    }

    /// Change the resting point without moving anything.
    pub fn set_anchor(&self, ax: f32, ay: f32) -> Result<()> {
        if self.anchor.get() == (ax, ay) {
            return Ok(());
        }
        let now = Instant::now();
        let shape = self.shape(now);
        self.anchor.set((ax, ay));
        self.props.InsertScalar(h!("ax"), ax)?;
        self.props.InsertScalar(h!("ay"), ay)?;
        self.move_to(shape, None)
    }

    /// Head for a shape. `None` jumps there.
    pub fn move_to(&self, s: Shape, spring: Option<Spring>) -> Result<()> {
        let now = Instant::now();
        let target = self.numbers(s);
        let mut vals = self.values.borrow_mut();
        for (i, a) in vals.iter_mut().enumerate() {
            if a.target() == target[i] && (spring.is_some() || a.settled(now)) {
                continue;
            }
            drive(&self.gfx.compositor, &self.props, NAMES[i], a, target[i], spring, now)?;
        }
        Ok(())
    }
    /// Put what has arrived where it belongs once more. A spring that runs while the screen is off can get
    /// stuck on its way, and nothing tells.
    pub fn settle(&self) -> Result<()> {
        let now = Instant::now();
        for (a, name) in self.values.borrow_mut().iter_mut().zip(NAMES) {
            if a.settled(now) {
                let to = a.target();
                drive(&self.gfx.compositor, &self.props, name, a, to, None, now)?;
            }
        }
        Ok(())
    }
    /// Where it is on screen right now.
    pub fn shape(&self, now: Instant) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].value(now));
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn target(&self) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].target());
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    /// How long until nothing of it is more than a pixel from where it belongs.
    pub fn left(&self, now: Instant) -> Duration {
        self.values.borrow().iter().map(|v| v.left(now, 1.0)).max().unwrap_or_default()
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.values.borrow().iter().all(|v| v.settled(now))
    }
    pub fn visible(&self) -> bool {
        self.visible.get()
    }
    pub fn show(&self) -> Result<()> {
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, None, 1.0, Duration::ZERO, Duration::ZERO)?;
        scale(&self.root, None, 1.0, None, Duration::ZERO)
    }
    pub fn hide(&self) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(None);
        self.root.SetIsVisible(false)
    }
    /// Have all of it drawn again for a moment. Windows keeps the blur it has until something in front of
    /// it changes, even one that was made while other glass was open.
    pub fn freshen(&self) -> Result<()> {
        fade(&self.veil, Some(1.0), 0.0, Duration::from_millis(1500), Duration::ZERO)
    }
    /// Only what is in it can be seen, because it lies on glass that is there for several.
    pub fn bare(&self, on: bool, time: Duration) -> Result<()> {
        if self.bare.replace(on) == on {
            return Ok(());
        }
        self.dress(time)
    }
    /// It ends where windows begin, so it throws no shadow on them.
    pub fn flat(&self) -> Result<()> {
        self.shadow.SetIsVisible(false)
    }
    fn move_on(&self, i: usize, to: f32, on: Option<Spring>) {
        let mut all = self.moved.get();
        all[i].go(Instant::now(), to, on);
        self.moved.set(all);
    }
    /// Its way, for what lies in another window and goes along, if it is clear glass that can be seen.
    pub fn follow(&self) -> Option<Course> {
        let seen = self.wet_on.get() && !self.bare.get() && self.visible.get();
        let v = self.values.borrow();
        seen.then(|| Course { place: [v[0], v[1], v[2], v[3]], anchor: self.anchor.get(), moved: self.moved.get(), radius: v[4].target() })
    }
    /// Give way a little under the finger.
    pub fn press(&self, down: bool, on: Option<Spring>) -> Result<()> {
        if self.pressed.replace(down) == down {
            return Ok(());
        }
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        let to = if down { 0.955 } else { 1.0 };
        self.move_on(2, to, on);
        scale(&self.root, None, to, on, Duration::ZERO)
    }
    /// Rise towards the pointer by so many pixels; none to lie down again.
    pub fn lift(&self, by: (f32, f32), on: Option<Spring>) -> Result<()> {
        let was = self.lifted.replace(by);
        if was.0 != by.0 {
            self.move_on(0, by.0, on);
            go(&self.root, h!("Offset.X"), None, by.0, on, Duration::ZERO)?;
        }
        if was.1 != by.1 {
            self.move_on(1, by.1, on);
            go(&self.root, h!("Offset.Y"), None, by.1, on, Duration::ZERO)?;
        }
        Ok(())
    }
    /// The point that stays while the glass grows, for expressions about it.
    pub(crate) fn rest(&self, v: &Visual) -> Result<()> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(h!("Vector3(g.px, g.py, 0)"))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("CenterPoint"), &x)
    }
    pub fn anchor(&self) -> (f32, f32) {
        self.anchor.get()
    }
    /// Fade and scale in from the point nearest its owner.
    pub fn pop_in(&self, from: (f32, f32), time: Duration) -> Result<()> {
        self.show()?;
        if time.is_zero() {
            return Ok(());
        }
        self.root.SetCenterPoint(Vector3 { X: from.0, Y: from.1, Z: 0.0 })?;
        fade(&self.root, Some(0.0), 1.0, time, Duration::ZERO)?;
        zoom(&self.root, Some(0.93), 1.0, time)
    }
    pub fn pop_out(&self, time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.fade_out(time)?;
        zoom(&self.root, None, 0.96, time)
    }
    /// Appear in place. On its way out it turns around where it is.
    pub fn fade_in(&self, time: Duration) -> Result<()> {
        let from = (!self.leaving()).then_some(0.0);
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, from, 1.0, time, Duration::ZERO)
    }
    pub fn fade_out(&self, time: Duration) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        fade(&self.root, None, 0.0, time, Duration::ZERO)
    }
    /// The same for what is to be seen on its way: it goes at the end.
    pub fn fade_out_late(&self, time: Duration) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        fade_late(&self.root, 0.0, time, Duration::ZERO)
    }
    /// On its way out, but still to be seen.
    pub fn leaving(&self) -> bool {
        self.fade_until.get().is_some()
    }
    /// Finish a `pop_out`. Returns when to call again.
    pub fn tick(&self, now: Instant) -> Result<Option<Instant>> {
        match self.fade_until.get() {
            Some(t) if now >= t => self.hide().map(|_| None),
            other => Ok(other),
        }
    }
}

/// Run one number on a spring in the compositor, starting from where it is and how fast it moves.
pub fn drive(c: &Compositor, props: &CompositionPropertySet, name: &HSTRING, a: &mut Animated, target: f32, spring: Option<Spring>, now: Instant) -> Result<()> {
    let from = a.value(now);
    let v = a.go(now, target, spring);
    match spring {
        Some(s) if !a.settled(now) => {
            let x = c.CreateSpringScalarAnimation()?;
            x.SetDampingRatio(s.zeta)?;
            x.SetPeriod(span(s.period()))?;
            x.SetInitialValue(&single(from)?)?;
            x.SetInitialVelocity(v)?;
            x.SetFinalValue(&single(target)?)?;
            props.StartAnimation(name, &x)
        }
        _ => {
            props.InsertScalar(name, target)?;
            put(props, name, target)
        }
    }
}

pub fn fade(v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    fade_by(ease, v, from, to, time, delay)
}
/// Stays in sight for most of the time, for what should be seen leaving.
pub fn fade_late(v: &impl Interface, to: f32, time: Duration, delay: Duration) -> Result<()> {
    fade_by(|c| c.CreateCubicBezierEasingFunction(Vector2 { X: 0.4, Y: 0.0 }, Vector2 { X: 0.85, Y: 1.0 }), v, None, to, time, delay)
}
fn fade_by(ease: impl Fn(&Compositor) -> Result<CubicBezierEasingFunction>, v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    if time.is_zero() {
        v.SetOpacity(to)?;
        return put(&v, h!("Opacity"), to);
    }
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time))?;
    if !delay.is_zero() {
        a.SetDelayTime(span(delay))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    v.StartAnimation(h!("Opacity"), &a)
}

/// Both sides of a visual's size, each animated on its own: other movements touch only one of them.
const SIDES: [&HSTRING; 2] = [h!("Scale.X"), h!("Scale.Y")];

pub fn zoom(v: &impl Interface, from: Option<f32>, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    SIDES.iter().try_for_each(|n| v.StartAnimation(n, &a))
}

/// Set one number of something that may be moving, at once. An animation surely takes the place of
/// the one before. A value set after stopping that one can get lost, because the compositor skips
/// what it believes to be there already and does not know where the animation has got to.
pub fn put(o: &impl Interface, name: &HSTRING, v: f32) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let a = o.Compositor()?.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, v)?;
    a.InsertKeyFrame(1.0, v)?;
    a.SetDuration(span(Duration::from_millis(1)))?;
    o.StartAnimation(name, &a)
}

/// Send one number of something to a value: on a spring that starts from where it is, as fast as it
/// moves, or from `from`; without a spring at once. It sets out `after` a while.
pub fn go(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    go_at(o, name, from, to, on, after, None)
}
/// The same with a speed of its own to set out with.
pub fn go_at(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration, speed: Option<f32>) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let c = o.Compositor()?;
    // A spring without a way to go would not even start, and leave everything as it is.
    let Some(s) = on.filter(|_| from != Some(to)) else {
        return put(&o, name, to);
    };
    let a = c.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetFinalValue(&single(to)?)?;
    if let Some(f) = from {
        a.SetInitialValue(&single(f)?)?;
    }
    if let Some(v) = speed {
        a.SetInitialVelocity(v)?;
    }
    if !after.is_zero() {
        a.SetDelayTime(span(after))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    o.StartAnimation(name, &a)
}
pub fn scale(v: &impl Interface, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    SIDES.iter().try_for_each(|n| go(v, n, from, to, on, after))
}

/// Quick start, long soft landing.
pub fn ease(c: &Compositor) -> Result<CubicBezierEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2 { X: 0.16, Y: 1.0 }, Vector2 { X: 0.3, Y: 1.0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edge_faces_outwards() {
        assert_eq!(edge_at((0.0, -20.0), 20.0, 20.0), (0.0, (0.0, -1.0)));
        assert_eq!(edge_at((-30.0, 5.0), 40.0, 10.0), (-10.0, (-1.0, 0.0)));
        let (d, (x, y)) = edge_at((40.0, 40.0), 40.0, 10.0);
        assert!(d > 4.0 && x > 0.7 && y > 0.7, "beyond a round corner");
    }
    /// The picture is bright at the top, dark in the middle, and there is nothing beyond the round corners. The shadow around clear
    /// glass is the other way round.
    #[test]
    fn light_on_the_edge_and_shadow_outside() {
        let at = |px: &[u8], n: u32, x: u32, y: u32| px[((y * n + x) * 4 + 3) as usize];
        let (n, r) = (48, 23.0);
        let rim = rim_pixels(n, r, 1.0, 1.2);
        assert_eq!(at(&rim, n, 0, 0), 0);
        assert!(at(&rim, n, 24, 0) > 90 && at(&rim, n, 24, 24) < 12);
        assert!(at(&rim, n, 24, 0) > at(&rim, n, 24, 47), "the light comes from above");
        assert!(at(&rim, n, 7, 7) > at(&rim, n, 40, 7), "and from the left");
        let (n, reach) = (2 * (34 + 23) + 2, 34.0);
        let halo = shadow_pixels(n, reach, r, 0.4, Some((0.0, 6.0)));
        assert_eq!(at(&halo, n, n / 2, n / 2), 0);
        assert!(at(&halo, n, n / 2, n - 32) > 20);
    }
    #[test]
    fn a_course_ends_where_the_glass_will_be() {
        let now = Instant::now();
        let still = |v| Animated::new(v);
        let mut x = still(100.0);
        x.go(now, 300.0, Some(Spring::new(15.0, 1.0)));
        let c = Course { place: [x, still(50.0), still(80.0), still(40.0)], anchor: (0.5, 1.0), moved: [still(0.0), still(-3.0), still(1.0)], radius: 20.0 };
        let all = c.stops(now, 1.0 / 60.0);
        assert_eq!((all[0].x.round(), *all.last().unwrap()), (60.0, rect(260.0, 7.0, 80.0, 40.0)));
        assert!(all.len() > 5 && all.windows(2).all(|p| p[0].x <= p[1].x + 0.2));
        let rests = Course { place: [still(100.0), still(50.0), still(80.0), still(40.0)], ..c };
        assert_eq!(rests.stops(now, 1.0 / 60.0).len(), 1, "nothing moves");
    }
}
