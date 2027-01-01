//! A piece of glass: backdrop, tint, rim, shadow and content that all follow one shape.
//!
//! The shape is five numbers in one property set. Springs run on those numbers inside the
//! compositor, and everything else is an expression of them, so no part can lag behind another.
use crate::effect::Effect;
use crate::gfx::Gfx;
use smooth_motion::{Animated, PeelSprings, Spring};
use smooth_shapes::color::{Color, Palette};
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
    circle_shadow: Option<CompositionSurfaceBrush>,
    bezel: CompositionNineGridBrush,
    circle_bezel: CompositionSurfaceBrush,
    shadow_reach: f32,
    /// How far it falls, and which way.
    shadow_drop: (f32, f32),
}

impl GlassStyle {
    /// `round`: 1 for a shadow of round corners, 0 for one of square ones. `way`: where it falls, `(0, 1)` is down.
    pub fn new(gfx: &Rc<Gfx>, backdrop: Backdrop, scale: f32, (strength, round): (f32, f32), way: (f32, f32)) -> Result<GlassStyle> {
        let (reach, corner) = ((34.0 * scale).round(), (22.0 * scale * round).round());
        let make = || -> Result<CompositionNineGridBrush> {
            let inset = reach + corner;
            let n = (inset * 2.0) as u32 + 2;
            let px = shadow_pixels(n, reach, corner, strength);
            let layer = gfx.layer()?;
            layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &px))?;
            layer.stretch()?;
            let nine = gfx.compositor.CreateNineGridBrush()?;
            nine.SetInsets(inset)?;
            nine.SetSource(layer.brush())?;
            Ok(nine)
        };
        let make_circle_shadow = || -> Result<CompositionSurfaceBrush> {
            let n = 192u32;
            let px = circle_shadow_pixels(n, strength);
            let layer = gfx.layer()?;
            layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &px))?;
            layer.stretch()?;
            layer.brush().SetStretch(CompositionStretch::Fill)?;
            Ok(layer.brush().clone())
        };
        let shadow = if strength > 0.0 { Some(make()?) } else { None };
        let circle_shadow = if strength > 0.0 { Some(make_circle_shadow()?) } else { None };
        let bezel_inset = (18.0 * scale).round().max(12.0);
        let bn = (bezel_inset * 2.0) as u32 + 4;
        let bpx = bezel_pixels(bn, scale, bezel_inset - 1.0);
        let blayer = gfx.layer()?;
        blayer.paint(bn as f32, bn as f32, 1.0, |p| p.raw(bn, bn, &bpx))?;
        blayer.stretch()?;
        let bezel = gfx.compositor.CreateNineGridBrush()?;
        bezel.SetInsets(bezel_inset)?;
        bezel.SetSource(blayer.brush())?;
        let cn = 192u32;
        let cpx = circle_bezel_pixels(cn, scale);
        let clayer = gfx.layer()?;
        clayer.paint(cn as f32, cn as f32, 1.0, |p| p.raw(cn, cn, &cpx))?;
        clayer.stretch()?;
        clayer.brush().SetStretch(CompositionStretch::Fill)?;
        let circle_bezel = clayer.brush().clone();
        let drop = (reach * 0.18).round();
        Ok(GlassStyle { backdrop, shadow, circle_shadow, bezel, circle_bezel, shadow_reach: reach, shadow_drop: (way.0 * drop, way.1 * drop) })
    }
}

fn bezel_pixels(n: u32, scale: f32, corner: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    let s = scale.max(1.0);
    for y in 0..n {
        for x in 0..n {
            let (px, py) = ((x as f32 + 0.5 - half).abs(), (y as f32 + 0.5 - half).abs());
            let (qx, qy) = (px - edge + corner, py - edge + corner);
            let sdf = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            let d = -sdf;
            if d <= 0.0 || d >= 13.0 * s {
                out.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            // Outer white crystal cushion (0..1.6s), inner dark total-internal-reflection groove (1.2..4.2s),
            // and soft peripheral caustic halo (3.4..12.5s), leaving center > 13s crystal clear.
            let lip = (-((d - 0.5 * s) / (0.85 * s)).powi(2)).exp() * 0.24;
            let groove = (-((d - 2.5 * s) / (1.05 * s)).powi(2)).exp() * 0.44;
            let halo_t = ((d - 3.6 * s) / (8.8 * s)).clamp(0.0, 1.0);
            let halo_rise = ((d - 2.8 * s) / (2.0 * s)).clamp(0.0, 1.0);
            let halo = halo_rise * (1.0 - halo_t).powf(2.2) * 0.19;
            let light_a = (lip + halo).clamp(0.0, 1.0);
            // Blend cool white caustic light and dark refraction groove into premultiplied BGRA.
            let total_a = (light_a + groove * (1.0 - light_a)).clamp(0.0, 1.0);
            let r = (226.0 * halo + 255.0 * lip).min(255.0);
            let g = (239.0 * halo + 255.0 * lip).min(255.0);
            let b = (255.0 * (halo + lip)).min(255.0);
            let factor = if total_a > 0.001 { light_a / total_a } else { 0.0 };
            out.extend_from_slice(&[
                (b * total_a * factor).round() as u8,
                (g * total_a * factor).round() as u8,
                (r * total_a * factor).round() as u8,
                (total_a * 255.0).round() as u8,
            ]);
        }
    }
    out
}

fn circle_bezel_pixels(n: u32, scale: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let s = scale.max(1.0);
    // Map normalized texture onto an ideal ~260*scale sphere so edge optics wrap smoothly all 360 degrees.
    let virtual_radius = 130.0 * s;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 + 0.5 - half, y as f32 + 0.5 - half);
            let dist = dx.hypot(dy);
            let d = (half - dist) / half * virtual_radius;
            if d <= 0.0 || d >= 14.0 * s {
                out.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let top_left = (-dx - dy) / (dist.max(1.0) * 1.414);
            let specular = (0.72 + 0.28 * top_left).clamp(0.35, 1.15);
            let lip = (-((d - 0.6 * s) / (0.9 * s)).powi(2)).exp() * 0.26 * specular;
            let groove = (-((d - 2.6 * s) / (1.1 * s)).powi(2)).exp() * 0.42;
            let halo_t = ((d - 3.6 * s) / (9.8 * s)).clamp(0.0, 1.0);
            let halo_rise = ((d - 2.8 * s) / (2.0 * s)).clamp(0.0, 1.0);
            let halo = halo_rise * (1.0 - halo_t).powf(2.1) * 0.21;
            let light_a = (lip + halo).clamp(0.0, 1.0);
            let total_a = (light_a + groove * (1.0 - light_a)).clamp(0.0, 1.0);
            let r = (224.0 * halo + 255.0 * lip).min(255.0);
            let g = (238.0 * halo + 255.0 * lip).min(255.0);
            let b = (255.0 * (halo + lip)).min(255.0);
            let factor = if total_a > 0.001 { light_a / total_a } else { 0.0 };
            out.extend_from_slice(&[
                (b * total_a * factor).round() as u8,
                (g * total_a * factor).round() as u8,
                (r * total_a * factor).round() as u8,
                (total_a * 255.0).round() as u8,
            ]);
        }
    }
    out
}

fn circle_shadow_pixels(n: u32, strength: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    // Matches (D + 2*reach) where circle edge sits near r = 0.793 * half for D = 260, reach = 34.
    let edge = half * 0.793;
    let reach = half - edge;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let d = (x as f32 + 0.5 - half).hypot(y as f32 + 0.5 - half) - edge;
            let soft = (1.0 - (d / reach + 0.12).clamp(0.0, 1.0)).powi(3) * 0.62;
            let tight = (1.0 - (d / (reach * 0.22)).clamp(0.0, 1.0)).powi(2) * 0.30;
            let a = ((soft + tight) * strength).clamp(0.0, 1.0);
            out.extend_from_slice(&[0, 0, 0, (a * 255.0).round() as u8]);
        }
    }
    out
}

fn shadow_pixels(n: u32, reach: f32, corner: f32, strength: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half - reach;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (px, py) = ((x as f32 + 0.5 - half).abs(), (y as f32 + 0.5 - half).abs());
            let (qx, qy) = (px - edge + corner, py - edge + corner);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            // A wide soft fall-off plus a tight contact shadow.
            let soft = (1.0 - (d / reach + 0.12).clamp(0.0, 1.0)).powi(3) * 0.62;
            let tight = (1.0 - (d / (reach * 0.22)).clamp(0.0, 1.0)).powi(2) * 0.30;
            let a = ((soft + tight) * strength).clamp(0.0, 1.0);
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

struct Reflection {
    edge: SpriteVisual,
    spot: SpriteVisual,
    brush: CompositionRadialGradientBrush,
    last: Option<(f32, f32, f32)>,
    strength: f32,
    dark: bool,
}

pub struct Glass {
    gfx: Rc<Gfx>,
    pub root: ContainerVisual,
    props: CompositionPropertySet,
    backdrop: SpriteVisual,
    tint: SpriteVisual,
    tint_stops: Vec<CompositionColorGradientStop>,
    bezel: SpriteVisual,
    bezel_opacity: Cell<f32>,
    rect_bezel: RefCell<Option<CompositionBrush>>,
    circle_bezel: RefCell<Option<CompositionBrush>>,
    meniscus: SpriteVisual,
    meniscus_opacity: Cell<f32>,
    /// Hardly a trace of white, and only while the glass is drawn anew.
    veil: SpriteVisual,
    shadow: SpriteVisual,
    shadow_opacity: Cell<f32>,
    rect_shadow: RefCell<Option<CompositionBrush>>,
    circle_shadow: RefCell<Option<CompositionBrush>>,
    is_circle: Cell<bool>,
    white: SpriteVisual,
    white_opacity: Cell<f32>,
    glass_mix: Cell<(f32, f32)>,
    reflection: RefCell<Option<Reflection>>,
    rim: ShapeVisual,
    rim_brush: CompositionLinearGradientBrush,
    rim_shape: CompositionSpriteShape,
    rim_stops: Vec<CompositionColorGradientStop>,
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
    fade_until: Cell<Option<Instant>>,
    /// Blurs what other glass of the same window shows underneath.
    frost: RefCell<Option<SpriteVisual>>,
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
        let (backdrop, tint, bezel, meniscus, white, veil) = (
            c.CreateSpriteVisual()?,
            c.CreateSpriteVisual()?,
            c.CreateSpriteVisual()?,
            c.CreateSpriteVisual()?,
            c.CreateSpriteVisual()?,
            c.CreateSpriteVisual()?,
        );
        let tint_brush = c.CreateLinearGradientBrush()?;
        tint_brush.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        tint_brush.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        let mut tint_stops = Vec::with_capacity(4);
        for offset in [0.0_f32, 0.22, 0.78, 1.0] {
            let stop = c.CreateColorGradientStop()?;
            stop.SetOffset(offset)?;
            tint_brush.ColorStops()?.Append(&stop)?;
            tint_stops.push(stop);
        }
        tint.SetBrush(&tint_brush)?;
        bezel.SetOpacity(0.0)?;

        // Apple Liquid Glass diagonal specular arc sheen with clear crystal middle (zero center mud).
        let meniscus_brush = c.CreateLinearGradientBrush()?;
        meniscus_brush.SetStartPoint(Vector2 { X: 0.05, Y: 0.0 })?;
        meniscus_brush.SetEndPoint(Vector2 { X: 0.95, Y: 1.0 })?;
        let cool = Color::from_hsl(214.0, 0.48, 0.86);
        for (at, col) in [
            (0.0, Color::WHITE.alpha(0.22)),
            (0.09, Color::WHITE.alpha(0.05)),
            (0.50, Color::WHITE.alpha(0.0)),
            (0.91, cool.alpha(0.04)),
            (1.0, Color::WHITE.alpha(0.14)),
        ] {
            meniscus_brush.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(col))?)?;
        }
        meniscus.SetBrush(&meniscus_brush)?;
        meniscus.SetOpacity(0.0)?;

        white.SetBrush(&c.CreateColorBrushWithColor(windows::UI::Color { A: 255, R: 255, G: 255, B: 255 })?)?;
        white.SetOpacity(0.0)?;
        veil.SetBrush(&c.CreateColorBrushWithColor(windows::UI::Color { A: 1, R: 255, G: 255, B: 255 })?)?;
        veil.SetOpacity(0.0)?;
        for v in [&backdrop, &tint, &bezel, &meniscus, &white, &veil] {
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
        let rim_brush = c.CreateLinearGradientBrush()?;
        rim_brush.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        rim_brush.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        let mut rim_stops = Vec::with_capacity(5);
        for offset in [0.0_f32, 0.20, 0.50, 0.80, 1.0] {
            let stop = c.CreateColorGradientStop()?;
            stop.SetOffset(offset)?;
            rim_brush.ColorStops()?.Append(&stop)?;
            rim_stops.push(stop);
        }
        shape.SetStrokeBrush(&rim_brush)?;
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
            tint_stops,
            bezel,
            bezel_opacity: Cell::new(0.0),
            rect_bezel: RefCell::new(None),
            circle_bezel: RefCell::new(None),
            meniscus,
            meniscus_opacity: Cell::new(0.0),
            veil,
            shadow,
            shadow_opacity: Cell::new(1.0),
            rect_shadow: RefCell::new(None),
            circle_shadow: RefCell::new(None),
            is_circle: Cell::new(false),
            white,
            white_opacity: Cell::new(0.0),
            glass_mix: Cell::new((1.0, 1.0)),
            reflection: RefCell::new(None),
            rim,
            rim_brush,
            rim_shape: shape,
            rim_stops,
            content,
            above,
            anchor: Cell::new((0.0, 0.0)),
            values: RefCell::new([Animated::new(0.0); 5]),
            visible: Cell::new(false),
            pressed: Cell::new(false),
            bare: Cell::new(false),
            lifted: Cell::new((0.0, 0.0)),
            fade_until: Cell::new(None),
            frost: RefCell::new(None),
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

    pub fn style(&self, s: &GlassStyle, p: &Palette) -> Result<()> {
        self.apply_style(s, p, Duration::ZERO)
    }

    pub fn restyle_smooth(&self, s: &GlassStyle, p: &Palette, time: Duration) -> Result<()> {
        self.apply_style(s, p, time)
    }

    fn apply_style(&self, s: &GlassStyle, p: &Palette, time: Duration) -> Result<()> {
        let c = &self.gfx.compositor;
        match &s.backdrop {
            Backdrop::Live => {
                if let Ok(behind) = c.CreateHostBackdropBrush() {
                    // Raw blur washes colours out; higher chroma boost keeps liquid glass vivid.
                    let src = CompositionEffectSourceParameter::Create(h!("behind"))?;
                    let fx = Effect::saturation(src.cast::<IGraphicsEffectSource>()?, if p.dark { 1.88 } else { 1.35 });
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

        *self.rect_bezel.borrow_mut() = s.bezel.cast::<CompositionBrush>().ok();
        *self.circle_bezel.borrow_mut() = s.circle_bezel.cast::<CompositionBrush>().ok();
        *self.rect_shadow.borrow_mut() = s.shadow.as_ref().and_then(|b| b.cast::<CompositionBrush>().ok());
        *self.circle_shadow.borrow_mut() = s.circle_shadow.as_ref().and_then(|b| b.cast::<CompositionBrush>().ok());
        self.sync_shape_brushes()?;
        let liquid = p.dark && p.edge.is_none();
        if liquid {
            self.rim_brush.SetStartPoint(Vector2 { X: 0.08, Y: 0.0 })?;
            self.rim_brush.SetEndPoint(Vector2 { X: 0.92, Y: 1.0 })?;
        } else {
            self.rim_brush.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
            self.rim_brush.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        }
        animate_stops(c, &self.tint_stops, &tint_stop_colors(p), time)?;
        animate_stops(c, &self.rim_stops, &rim_stop_colors(p), time)?;
        self.rim_shape.SetStrokeThickness(if p.edge.is_some() { 2.0 } else if liquid { 1.5 } else { 1.0 })?;

        let layer_alpha = if liquid { 1.0 } else { 0.0 };
        self.bezel_opacity.set(layer_alpha);
        self.meniscus_opacity.set(layer_alpha);
        let shown = if self.bare.get() { 0.0 } else { layer_alpha };
        if time.is_zero() {
            self.bezel.StopAnimation(h!("Opacity"))?;
            self.bezel.SetOpacity(shown)?;
            self.meniscus.StopAnimation(h!("Opacity"))?;
            self.meniscus.SetOpacity(shown)?;
        } else {
            fade(&self.bezel, None, shown, time, Duration::ZERO)?;
            fade(&self.meniscus, None, shown, time, Duration::ZERO)?;
        }

        let has_shadow = self.rect_shadow.borrow().is_some();
        if !has_shadow {
            return self.shadow.SetBrush(None::<&CompositionBrush>);
        }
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

    fn numbers(&self, s: Shape) -> [f32; 5] {
        let (ax, ay) = self.anchor.get();
        [s.rect.x + s.rect.w * ax, s.rect.y + s.rect.h * ay, s.rect.w, s.rect.h, s.radius]
    }

    // Reuse the native blur and the island clip. No screen textures or animation loop.
    fn reflection(&self, strength: f32, dark: bool) -> Result<()> {
        let mut slot = self.reflection.borrow_mut();
        if let Some(r) = slot.as_mut() {
            if strength == r.strength && dark == r.dark {
                return Ok(());
            }
            if strength == 0.0 {
                let kids = self.content.Parent()?.Children()?;
                kids.Remove(&r.spot)?;
                kids.Remove(&r.edge)?;
                *slot = None;
                return Ok(());
            }
        } else if strength == 0.0 {
            return Ok(());
        } else {
            let c = &self.gfx.compositor;
            let brush = c.CreateRadialGradientBrush()?;
            let edge = c.CreateSpriteVisual()?;
            let spot = c.CreateSpriteVisual()?;
            let sheen = c.CreateLinearGradientBrush()?;
            sheen.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
            sheen.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
            let cool = Color::from_hsl(213.0, 0.48, 0.61);
            for (at, color) in [(0.0, Color::WHITE), (0.045, Color::WHITE.alpha(0.85)),
                (0.14, Color::WHITE.alpha(0.36)), (0.43, Color::WHITE.alpha(0.035)),
                (0.73, cool.alpha(0.055)), (0.90, cool.alpha(0.26)),
                (0.965, Color::WHITE.alpha(0.58)), (1.0, Color::WHITE.alpha(0.92))] {
                sheen.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(color))?)?;
            }
            for (at, color) in [(0.0, Color::WHITE), (0.30, Color::WHITE.alpha(0.72)),
                (0.66, cool.alpha(0.34)), (1.0, cool.alpha(0.0))] {
                brush.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(color))?)?;
            }
            edge.SetBrush(&sheen)?;
            spot.SetBrush(&brush)?;
            spot.SetOpacity(0.0)?;
            let pos = self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?;
            let size = self.expr(h!("Vector2(g.w, g.h)"))?;
            for v in [&edge, &spot] {
                v.StartAnimation(h!("Offset"), &pos)?;
                v.StartAnimation(h!("Size"), &size)?;
            }
            let kids = self.content.Parent()?.Children()?;
            kids.InsertBelow(&edge, &self.content)?;
            if let Err(e) = kids.InsertBelow(&spot, &self.content) {
                let _ = kids.Remove(&edge);
                return Err(e);
            }
            *slot = Some(Reflection { edge, spot, brush, last: None, strength: 0.0, dark });
        }
        if let Some(r) = slot.as_mut() {
            r.edge.SetOpacity(strength * if dark { 0.65 } else { 1.0 })?;
            r.dark = dark;
            r.strength = strength;
            r.last = None;
            r.spot.SetOpacity(0.0)?;
        }
        Ok(())
    }

    pub fn reflect(&self, point: Option<(f32, f32, f32)>) -> Result<()> {
        let mut slot = self.reflection.borrow_mut();
        let Some(r) = slot.as_mut() else { return Ok(()) };
        if point == r.last {
            return Ok(());
        }
        if let Some((x, y, aspect)) = point {
            if r.last.map(|p| p.2) != Some(aspect) {
                r.brush.SetEllipseRadius(Vector2 { X: 1.65 / aspect.max(1.0), Y: 1.12 })?;
            }
            r.brush.SetEllipseCenter(Vector2 { X: x.clamp(0.0, 1.0), Y: y.clamp(0.0, 1.0) * 0.55 })?;
            if r.last.is_none() {
                fade(&r.spot, None, r.strength * if r.dark { 0.72 } else { 1.0 }, Duration::from_millis(100), Duration::ZERO)?;
            }
        } else {
            fade(&r.spot, None, 0.0, Duration::from_millis(210), Duration::ZERO)?;
        }
        r.last = point;
        Ok(())
    }

    pub fn panel_finish(&self, strength: f32, dark: bool, liquid_clarity: f32, refraction: f32, rim_glow: f32, duration: Duration) -> Result<()> {
        let _ = self.reflection(strength, dark);
        let tint = if dark { (1.0 - liquid_clarity * 0.85).clamp(0.08, 1.0) } else { 1.0 };
        let (last_backdrop, last_tint) = self.glass_mix.get();
        if (last_backdrop - 1.0).abs() > 0.003 || (last_tint - tint).abs() > 0.003 {
            fade(&self.backdrop, None, 1.0, duration, Duration::ZERO)?;
            fade(&self.tint, None, tint, duration, Duration::ZERO)?;
            self.glass_mix.set((1.0, tint));
        }
        if dark {
            let b_target = if self.bare.get() { 0.0 } else { refraction };
            let m_target = if self.bare.get() { 0.0 } else { rim_glow };
            fade(&self.bezel, None, b_target, duration, Duration::ZERO)?;
            fade(&self.meniscus, None, m_target, duration, Duration::ZERO)?;
            fade(&self.rim, None, 0.20 + 0.80 * rim_glow, duration, Duration::ZERO)?;
            self.bezel_opacity.set(refraction);
            self.meniscus_opacity.set(rim_glow);
        }
        if self.white_opacity.get() > 0.005 {
            fade(&self.white, None, 0.0, duration, Duration::ZERO)?;
            if !dark {
                fade(&self.rim, None, 1.0, duration, Duration::ZERO)?;
            }
            self.white_opacity.set(0.0);
        }
        Ok(())
    }

    pub fn island_finish(
        &self,
        opacity: f32,
        white: f32,
        duration: Duration,
        strength: f32,
        dark: bool,
        clarity: f32,
        liquid_clarity: f32,
        refraction: f32,
        rim_glow: f32,
    ) -> Result<()> {
        let _ = self.reflection(strength, dark);
        // Host backdrop samples the wallpaper behind the overlay. On white, mix in
        // the actual edge fill below the island so dark wallpaper cannot muddy it.
        let backdrop = 1.0 - white * (1.0 - (1.0 - clarity).powi(2)) * 0.965;
        let tint = if dark {
            (1.0 - liquid_clarity * 0.85).clamp(0.08, 1.0)
        } else {
            1.0 - clarity * (0.52 + 0.27 * white)
        };
        let (last_backdrop, last_tint) = self.glass_mix.get();
        if (last_backdrop - backdrop).abs() > 0.003 || (last_tint - tint).abs() > 0.003 {
            fade(&self.backdrop, None, backdrop, duration, Duration::ZERO)?;
            fade(&self.tint, None, tint, duration, Duration::ZERO)?;
            self.glass_mix.set((backdrop, tint));
        }
        let white = white * (1.0 - clarity);
        if dark {
            let b_target = if self.bare.get() { 0.0 } else { refraction };
            let m_target = if self.bare.get() { 0.0 } else { rim_glow };
            fade(&self.bezel, None, b_target, duration, Duration::ZERO)?;
            fade(&self.meniscus, None, m_target, duration, Duration::ZERO)?;
            fade(&self.rim, None, 0.20 + 0.80 * rim_glow, duration, Duration::ZERO)?;
            self.bezel_opacity.set(refraction);
            self.meniscus_opacity.set(rim_glow);
        }
        if (self.white_opacity.get() - white).abs() > 0.005 {
            fade(&self.white, None, white, duration, Duration::ZERO)?;
            if !dark {
                fade(&self.rim, None, 1.0 - white, duration, Duration::ZERO)?;
            }
            self.white_opacity.set(white);
        }
        if (self.shadow_opacity.get() - opacity).abs() > 0.005 {
            fade(&self.shadow, None, opacity, duration, Duration::ZERO)?;
            self.shadow_opacity.set(opacity);
        }
        Ok(())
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

    fn sync_shape_brushes(&self) -> Result<()> {
        let circle = self.is_circle.get();
        if let Some(b) = if circle { self.circle_bezel.borrow().clone() } else { self.rect_bezel.borrow().clone() } {
            self.bezel.SetBrush(&b)?;
        }
        if let Some(s) = if circle { self.circle_shadow.borrow().clone() } else { self.rect_shadow.borrow().clone() } {
            self.shadow.SetBrush(&s)?;
        }
        Ok(())
    }

    fn note_circle(&self, s: Shape) {
        let circle = s.rect.w > 90.0 && (s.rect.w - s.rect.h).abs() < 2.0 && s.radius >= s.rect.w * 0.45;
        if circle != self.is_circle.get() {
            self.is_circle.set(circle);
            let _ = self.sync_shape_brushes();
        }
    }

    /// Head for a shape. `None` jumps there.
    pub fn move_to(&self, s: Shape, spring: Option<Spring>) -> Result<()> {
        self.note_circle(s);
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
        let parts: [Visual; 4] = [self.shadow.cast()?, self.backdrop.cast()?, self.tint.cast()?, self.rim.cast()?];
        parts.iter().try_for_each(|v| fade(v, None, if on { 0.0 } else { 1.0 }, time, Duration::ZERO))?;
        fade(&self.bezel, None, if on { 0.0 } else { self.bezel_opacity.get() }, time, Duration::ZERO)?;
        fade(&self.meniscus, None, if on { 0.0 } else { self.meniscus_opacity.get() }, time, Duration::ZERO)
    }
    /// It ends where windows begin, so it throws no shadow on them.
    pub fn flat(&self) -> Result<()> {
        self.shadow.SetIsVisible(false)
    }
    /// Give way a little under the finger.
    pub fn press(&self, down: bool, on: Option<Spring>) -> Result<()> {
        if self.pressed.replace(down) == down {
            return Ok(());
        }
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        scale(&self.root, None, if down { 0.955 } else { 1.0 }, on, Duration::ZERO)
    }
    /// Springy Q-bounce pop impulse around the glass anchor (e.g. bottom-center of the pill).
    pub fn pop_bounce(&self, on: Option<Spring>) -> Result<()> {
        let Some(on) = on else { return Ok(()) };
        let t = self.target().rect;
        let (ax, ay) = self.anchor.get();
        self.root.SetCenterPoint(Vector3 { X: t.x + t.w * ax, Y: t.y + t.h * ay, Z: 0.0 })?;
        scale(&self.root, Some(0.88), 1.0, Some(on), Duration::ZERO)
    }
    /// Center-origin liquid squeeze and spring rebound when the orb absorbs dropped files.
    pub fn absorb(&self, on: Option<Spring>) -> Result<()> {
        let Some(on) = on else { return Ok(()) };
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        scale(&self.root, Some(0.84), 1.0, Some(on), Duration::ZERO)
    }
    /// Tactile recoil when a floating card peels away from this capsule.
    pub fn recoil(&self, on: Option<Spring>) -> Result<()> {
        let Some(on) = on else { return Ok(()) };
        if self.pressed.get() {
            return Ok(());
        }
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        scale(&self.root, Some(0.968), 1.0, Some(on), Duration::ZERO)
    }
    /// A window snapshot must meet the real frame without overshoot. Use the
    /// same clock and monotone curve for position, size and clipping radius.
    pub fn window_glide(&self, from: Option<Shape>, to: Shape, incoming: bool, time: Duration, hold: Duration) -> Result<()> {
        // On reversal, leave the running properties alone. Without a first keyframe
        // Composition starts at the presented value, including between UI ticks.
        if from.is_some() {
            self.move_to(to, None)?;
            self.show()?;
        } else {
            self.visible.set(true);
            self.fade_until.set(None);
            self.root.SetIsVisible(true)?;
        }
        let c = &self.gfx.compositor;
        let curve = if incoming {
            c.CreateCubicBezierEasingFunction(Vector2 { X: 0.20, Y: 0.02 }, Vector2 { X: 0.18, Y: 1.0 })?
        } else {
            c.CreateCubicBezierEasingFunction(Vector2 { X: 0.42, Y: 0.0 }, Vector2 { X: 0.32, Y: 1.0 })?
        };
        let start = from.map(|s| self.numbers(s));
        for (i, (name, end)) in NAMES.into_iter().zip(self.numbers(to)).enumerate() {
            let a = c.CreateScalarKeyFrameAnimation()?;
            if let Some(start) = start {
                a.InsertKeyFrame(0.0, start[i])?;
            }
            a.InsertKeyFrameWithEasingFunction(1.0, end, &curve)?;
            a.SetDuration(span(time))?;
            if !hold.is_zero() {
                a.SetDelayTime(span(hold))?;
                a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
            }
            self.props.StartAnimation(name, &a)?;
        }
        if incoming {
            fade(&self.root, from.map(|_| 0.0), 1.0, time.mul_f32(0.24), Duration::ZERO)
        } else {
            self.visible.set(false);
            self.fade_until.set(Some(Instant::now() + hold + time));
            if from.is_none() {
                return fade_late(&self.root, 0.0, time, Duration::ZERO);
            }
            let tail = time.mul_f32(0.32);
            fade(&self.root, Some(1.0), 0.0, tail, hold + time - tail)
        }
    }
    /// Peel and expand outward from a source capsule `from` to final card `to`.
    pub fn peel_in(&self, from: Shape, to: Shape, springs: PeelSprings, fade_time: Duration) -> Result<()> {
        if fade_time.is_zero() {
            self.move_to(to, None)?;
            return self.show();
        }
        self.move_to(from, None)?;
        self.note_circle(to);
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        scale(&self.root, None, 1.0, None, Duration::ZERO)?;
        fade(&self.root, Some(0.45), 1.0, fade_time.mul_f32(0.55), Duration::ZERO)?;
        let now = Instant::now();
        let target = self.numbers(to);
        let axes = [springs.x, springs.y, springs.w, springs.h, springs.r];
        let mut vals = self.values.borrow_mut();
        for (i, a) in vals.iter_mut().enumerate() {
            drive(&self.gfx.compositor, &self.props, NAMES[i], a, target[i], axes[i], now)?;
        }
        Ok(())
    }
    /// Shrink back into a source capsule `to` and fade cleanly as it lands.
    pub fn peel_out(&self, to: Shape, springs: PeelSprings, time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        let now = Instant::now();
        let target = self.numbers(to);
        let axes = [springs.x, springs.y, springs.w, springs.h, springs.r];
        let mut vals = self.values.borrow_mut();
        for (i, a) in vals.iter_mut().enumerate() {
            drive(&self.gfx.compositor, &self.props, NAMES[i], a, target[i], axes[i], now)?;
        }
        let fade_len = time.mul_f32(0.55);
        let delay = time.saturating_sub(fade_len);
        fade(&self.root, None, 0.0, fade_len, delay)
    }
    /// Stretch a visual inside `content` to fill the morphing glass shape.
    pub fn stretch_layer(&self, v: &Visual) -> Result<()> {
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)
    }
    /// Rise towards the pointer by so many pixels; none to lie down again.
    pub fn lift(&self, by: (f32, f32), on: Option<Spring>) -> Result<()> {
        let was = self.lifted.replace(by);
        if was.0 != by.0 {
            go(&self.root, h!("Offset.X"), None, by.0, on, Duration::ZERO)?;
        }
        if was.1 != by.1 {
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
    /// Spring-driven pop-in from a point (used for centered cards and menus).
    pub fn pop_in_spring(&self, from: (f32, f32), start_scale: f32, spring: Option<Spring>, fade_time: Duration) -> Result<()> {
        self.show()?;
        if fade_time.is_zero() || spring.is_none() {
            return Ok(());
        }
        self.root.SetCenterPoint(Vector3 { X: from.0, Y: from.1, Z: 0.0 })?;
        fade(&self.root, Some(0.0), 1.0, fade_time, Duration::ZERO)?;
        scale(&self.root, Some(start_scale), 1.0, spring, Duration::ZERO)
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

fn tint_stop_colors(p: &Palette) -> [Color; 4] {
    if p.dark && p.edge.is_none() {
        [
            p.tint.0.mix(Color::WHITE, 0.045),
            p.tint.0.mix(p.tint.1, 0.55),
            p.tint.1,
            p.tint.1.mix(p.accent, 0.10).mix(Color::WHITE, 0.05),
        ]
    } else {
        [p.tint.0, p.tint.0.mix(p.tint.1, 0.22), p.tint.0.mix(p.tint.1, 0.78), p.tint.1]
    }
}

fn rim_stop_colors(p: &Palette) -> [Color; 5] {
    if p.dark && p.edge.is_none() {
        if p.rim.0.a <= 0.001 {
            return [Color::WHITE.alpha(0.0); 5];
        }
        let peak = p.rim.0.a.max(0.75);
        let bot = p.rim.1.a.max(0.55);
        let cool = Color::from_hsl(212.0, 0.36, 0.94);
        [
            Color::WHITE.alpha((peak * 1.12).min(0.92)),
            Color::WHITE.alpha(peak * 0.34),
            Color::WHITE.alpha(peak * 0.08),
            cool.alpha(bot * 0.42),
            cool.alpha((bot * 1.15).min(0.76)),
        ]
    } else {
        [0.0_f32, 0.20, 0.50, 0.80, 1.0].map(|t| p.rim.0.mix(p.rim.1, t))
    }
}

fn animate_stops(c: &Compositor, stops: &[CompositionColorGradientStop], colors: &[Color], duration: Duration) -> Result<()> {
    for (stop, &color) in stops.iter().zip(colors.iter()) {
        let target = ui_color(color);
        if duration.is_zero() {
            stop.StopAnimation(h!("Color"))?;
            stop.SetColor(target)?;
        } else {
            let anim = c.CreateColorKeyFrameAnimation()?;
            let curve = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.3, Y: 0.0 }, Vector2 { X: 0.25, Y: 1.0 })?;
            anim.InsertKeyFrameWithEasingFunction(1.0, target, &curve)?;
            anim.SetDuration(span(duration))?;
            if stop.StartAnimation(h!("Color"), &anim).is_err() {
                stop.SetColor(target)?;
            }
        }
    }
    Ok(())
}
