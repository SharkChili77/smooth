//! Two rounded reveals share one screen-wide gradient behind the floating bar.
use smooth_compose::glass::span;
use smooth_platform::{image, util::Monitor};
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::{Color, Composition::*};
use windows_numerics::{Vector2, Vector3};

type Palette = [[u8; 3]; 5];
const STOPS: [f32; 5] = [0.0, 0.3, 0.5, 0.7, 1.0];

pub struct EdgeFill {
    layer: ContainerVisual,
    clips: [CompositionRoundedRectangleGeometry; 2],
    stops: Vec<CompositionColorGradientStop>,
    pub anchors: [f32; 2],
    source: Option<isize>,
    expanded: bool,
    size: (i32, i32),
    seam: i32,
    seam_applied: i32,
    sample_at: Instant,
    folded_at: Instant,
    colors: Option<Palette>,
    recent: VecDeque<(isize, Palette, i32)>,
    missing_since: Option<Instant>,
}

impl EdgeFill {
    pub fn new(c: &Compositor, root: &ContainerVisual) -> Result<Self> {
        let layer = c.CreateContainerVisual()?;
        root.Children()?.InsertAtBottom(&layer)?;
        let gradient = c.CreateLinearGradientBrush()?;
        gradient.SetEndPoint(Vector2 { X: 1.0, Y: 0.0 })?;
        let mut stops = Vec::new();
        for offset in STOPS {
            let stop = c.CreateColorGradientStop()?;
            stop.SetOffset(offset)?;
            gradient.ColorStops()?.Append(&stop)?;
            stops.push(stop);
        }
        let clips = [c.CreateRoundedRectangleGeometry()?, c.CreateRoundedRectangleGeometry()?];
        for clip in &clips {
            let sprite = c.CreateSpriteVisual()?;
            sprite.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
            sprite.SetBrush(&gradient)?;
            sprite.SetClip(&c.CreateGeometricClipWithGeometry(clip)?)?;
            layer.Children()?.InsertAtTop(&sprite)?;
        }
        let now = Instant::now();
        Ok(Self {
            layer, clips, stops, anchors: [0.0; 2], source: None, expanded: false, size: (0, 0),
            seam: 0, seam_applied: 0, sample_at: now, folded_at: now, colors: None, recent: VecDeque::new(), missing_since: None,
        })
    }

    pub fn active_height(&self) -> Option<i32> {
        self.expanded.then_some(self.size.1)
    }

    pub fn maximized(&self) -> bool {
        self.source.is_some()
    }

    /// Match each island to the brightness of the gradient at its center.
    pub fn lightness(&self, x: f32) -> f32 {
        let Some(colors) = self.colors.filter(|_| self.expanded) else { return 0.0 };
        let x = x.clamp(0.0, 1.0);
        let i = STOPS.partition_point(|&stop| stop < x).max(1);
        let t = (x - STOPS[i - 1]) / (STOPS[i] - STOPS[i - 1]);
        let luma = |[r, g, b]: [u8; 3]| 0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32;
        let brightness = luma(colors[i - 1]) * (1.0 - t) + luma(colors[i]) * t;
        let light = ((brightness - 80.0) / 150.0).clamp(0.0, 1.0);
        light * light * (3.0 - 2.0 * light)
    }

    pub fn update(&mut self, source: Option<isize>, m: &Monitor, height: i32, window_bottom: i32, enabled: bool, duration: Duration, fade: Duration) -> Result<()> {
        let now = Instant::now();
        let resized = self.size != (m.w, height);
        if source.is_none() && self.source.is_some() {
            // Ignore transient gaps as Windows rearranges the stack during app switches.
            if now.duration_since(*self.missing_since.get_or_insert(now)) < Duration::from_millis(90) {
                return Ok(());
            }
        } else {
            self.missing_since = None;
        }
        if let Some(window) = source.filter(|_| enabled && (!self.expanded || source != self.source || resized || now >= self.sample_at)) {
            // During a switch, DWM may still show the departing app. Never record
            // those pixels as the color of the window underneath it.
            let previous = self
                .recent
                .iter()
                .find(|(id, _, _)| *id == window)
                .map(|(_, palette, seam)| (*palette, if source == Some(window) { self.seam.max(*seam) } else { *seam }));
            let switching = source != self.source && self.expanded;
            let sampled = if switching {
                previous
            } else {
                image::edge_colors(window, m.x, window_bottom, m.w, previous)
            };
            if let Some((colors, seam)) = sampled {
                self.seam = seam;
                self.tint(colors, fade, now)?;
                self.recent.retain(|(id, _, _)| *id != window);
                self.recent.push_front((window, colors, seam));
                self.recent.truncate(12);
            } else if source != self.source {
                self.seam = 0;
            }
            // Sample again once Windows finishes animating the window frame.
            self.sample_at = now + Duration::from_millis(if source != self.source { 175 } else { 650 });
        }
        let open = enabled && source.is_some() && self.colors.is_some();
        let seam_changed = self.seam_applied != self.seam;
        if resized || seam_changed {
            let visual_h = height + self.seam;
            self.layer.SetOffset(Vector3 { X: 0.0, Y: (m.h - visual_h) as f32, Z: 0.0 })?;
            self.layer.SetSize(Vector2 { X: m.w as f32, Y: visual_h as f32 })?;
            self.size = (m.w, height);
            self.seam_applied = self.seam;
        }
        if open != self.expanded || resized && open {
            self.reveal(open, duration)?;
            self.expanded = open;
            if !open {
                self.folded_at = now + duration;
            }
        } else if seam_changed && open && self.expanded {
            self.snap_clip_heights()?;
        }
        self.source = source;
        Ok(())
    }
    fn snap_clip_heights(&self) -> Result<()> {
        let (w, h) = (self.size.0 as f32, (self.size.1 + self.seam) as f32);
        let middle = (w * 0.5).round();
        for (i, clip) in self.clips.iter().enumerate() {
            let start = if i == 0 { 0.0 } else { middle - 1.0 };
            let end = if i == 0 { middle + 1.0 } else { w };
            clip.SetOffset(Vector2 { X: start, Y: 0.0 })?;
            clip.SetSize(Vector2 { X: end - start, Y: h })?;
        }
        Ok(())
    }

    fn tint(&mut self, mut colors: Palette, duration: Duration, now: Instant) -> Result<()> {
        let c = self.layer.Compositor()?;
        let animate = !duration.is_zero() && (self.expanded || now < self.folded_at);
        for (i, stop) in self.stops.iter().enumerate() {
            if let Some(old) = self.colors {
                if old[i].iter().zip(colors[i]).all(|(a, b)| a.abs_diff(b) <= 2) {
                    colors[i] = old[i];
                    continue;
                }
            }
            let [r, g, b] = colors[i];
            let target = Color { A: 255, R: r, G: g, B: b };
            if animate {
                let fade = c.CreateColorKeyFrameAnimation()?;
                let ease = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.3, Y: 0.0 }, Vector2 { X: 0.25, Y: 1.0 })?;
                fade.InsertKeyFrameWithEasingFunction(1.0, target, &ease)?;
                fade.SetDuration(span(duration))?;
                if stop.StartAnimation(h!("Color"), &fade).is_ok() {
                    continue;
                }
            }
            stop.SetColor(target)?;
        }
        self.colors = Some(colors);
        Ok(())
    }

    fn reveal(&self, open: bool, duration: Duration) -> Result<()> {
        let c = self.layer.Compositor()?;
        let ease = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.32, Y: 0.0 }, Vector2 { X: 0.18, Y: 1.0 })?;
        let (w, h) = (self.size.0 as f32, (self.size.1 + self.seam) as f32);
        let middle = (w * 0.5).round();
        for (i, clip) in self.clips.iter().enumerate() {
            let anchor = self.anchors[i];
            let start = if i == 0 { 0.0 } else { middle - 1.0 };
            let end = if i == 0 { middle + 1.0 } else { w };
            let point = Vector2 { X: anchor, Y: h * 0.20 };
            let narrow = Vector2 { X: 0.0, Y: h * 0.60 };
            let radius = Vector2 { X: h * 0.30, Y: h * 0.30 };
            let props = [
                (h!("Offset"), point, Vector2 { X: start, Y: 0.0 }),
                (h!("Size"), narrow, Vector2 { X: end - start, Y: h }),
                (h!("CornerRadius"), radius, Vector2::default()),
            ];
            for (name, folded, full) in props {
                let animation = c.CreateVector2KeyFrameAnimation()?;
                // With no explicit first frame the compositor reverses from its current position.
                if open && !self.expanded && Instant::now() >= self.folded_at {
                    animation.InsertKeyFrame(0.0, folded)?;
                }
                animation.InsertKeyFrameWithEasingFunction(1.0, if open { full } else { folded }, &ease)?;
                animation.SetDuration(span(duration.max(Duration::from_millis(1))))?;
                clip.StartAnimation(name, &animation)?;
            }
        }
        Ok(())
    }
}
