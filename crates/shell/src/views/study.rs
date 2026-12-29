//! Native focus controls. Digits and tick marks share a cylindrical projection.
use crate::{
    focus::{minutes, Drum},
    state::{Act, Field, State},
    ui::*,
};
use smooth_compose::{painter::Shared, Align};
use smooth_core::{color::Color, date::countdown, i18n::tr, rect, Rect};

fn glass(ui: &mut Ui, b: Rect, color: Color, icon: char, text: &str, act: Act) {
    let radius = b.h / 2.0;
    let light = Color::WHITE;
    let deep = color.mix(Color::BLACK, 0.10);
    ui.p.fill(b.offset(0.0, 1.0), radius, deep.alpha(0.10));
    ui.p.fill_gradient(b, radius, &[(0.0, color.mix(light, 0.16).alpha(0.95)), (0.55, color.alpha(0.94)), (1.0, deep.alpha(0.94))], false);
    ui.p.stroke(b, radius, 0.8, deep.alpha(0.18));
    ui.p.stroke(b.inset(0.8, 0.8), radius, 0.8, light.alpha(0.24));
    let hi = rect(b.x + 5.0, b.y + 2.0, b.w - 10.0, b.h * 0.42);
    ui.p.fill_gradient(hi, hi.h / 2.0, &[(0.0, light.alpha(0.14)), (1.0, light.alpha(0.0))], false);
    let label = if b.w > b.h * 1.5 { text } else { "" };
    let w = if label.is_empty() { 0.0 } else { ui.p.measure(label, 13.0, 600) + 6.0 };
    let mut line = b.center(16.0 + w, b.h);
    let glyph = line.cut_left(16.0).offset(0.6, 0.0);
    ui.p.icon(icon, glyph, if w == 0.0 { 13.5 } else { 12.5 }, light);
    if w > 0.0 {
        line.cut_left(5.0);
        ui.center(label, line, 13.0, 600, light);
    }
    ui.spot(b, text, radius, act);
}

fn wheel(ui: &mut Ui, r: Rect, drum: Drum, small: bool) {
    let (st, c) = (ui.st, ui.c);
    let ink = c.accent;
    let n = minutes(st, drum.work());
    let offset = st.study.offsets[drum as usize];
    let center = if drum == Drum::Hour { (n / 60) as f32 + offset } else { n as f32 + offset };
    let editing = st.study.entry.as_ref().filter(|e| e.drum == drum);
    let opens = small;
    let small = small || r.h < 60.0;
    let radius = if small { 9.0 } else { 15.0 };
    let black = Color::BLACK;
    let white = Color::WHITE;
    let face = if c.dark { c.raised.mix(white, 0.045) } else { white.mix(ink, 0.035) };
    ui.p.fill(r.offset(0.0, 0.9), radius, white.alpha(if c.dark { 0.1 } else { 0.8 }));
    ui.p.fill(r, radius, face);
    let shade = if c.dark { 0.47 } else { 0.19 };
    ui.p.fill_gradient(
        r,
        radius,
        &[(0.0, black.alpha(shade)), (0.09, black.alpha(shade * 0.46)), (0.34, black.alpha(0.0)), (0.61, black.alpha(0.0)), (0.85, black.alpha(shade * 0.34)), (1.0, black.alpha(shade))],
        false,
    );
    ui.p.fill_gradient(r, radius, &[(0.0, black.alpha(0.11)), (0.08, black.alpha(0.0)), (0.92, black.alpha(0.0)), (1.0, black.alpha(0.10))], true);
    let band = r.center(r.w - 5.0, if small { 20.0 } else { 34.0 });
    ui.p.fill(band, 6.0, ink.alpha(0.08 + offset.abs().min(1.0) * 0.07));
    let pitch = if small { 17.0 } else { 30.0 };
    let depth = if small { 19.5 } else { r.h * 0.485 };
    let unit: f32 = pitch / depth;
    ui.p.clip(r.inset(1.5, 1.0));
    for i in -14..=14 {
        let angle = (i as f32 / 4.0 - center.fract()) * unit;
        if angle.abs() > 1.45 {
            continue;
        }
        let y = r.cy() + depth * angle.sin();
        let length = if i % 4 == 0 {
            if small {
                3.5
            } else {
                7.0
            }
        } else {
            if small {
                1.5
            } else {
                3.0
            }
        };
        let inset = if small { 3.0 } else { 6.0 };
        for x in [r.x + inset, r.right() - inset - length] {
            ui.p.fill(rect(x, y - 0.55, length, 1.1), 0.5, ink.alpha(angle.cos() * if i % 4 == 0 { 0.62 } else { 0.25 }));
        }
    }
    for k in -4..=4 {
        let item = center.floor() as i64 + k;
        let angle = (item as f32 - center) * unit;
        if angle.abs() > 1.49 {
            continue;
        }
        let v = match drum {
            Drum::Hour if (0..=4).contains(&item) => item,
            Drum::Minute if (1..=240).contains(&item) => item % 60,
            Drum::Rest if (1..=60).contains(&item) => item,
            _ => continue,
        };
        let cos = angle.cos();
        let y = r.cy() + depth * angle.sin();
        let main = angle.abs() < unit * 0.51;
        if main && editing.is_some() {
            continue;
        }
        let size = if small {
            16.0
        } else if main {
            23.0
        } else {
            19.0
        };
        let color = if main { c.text } else { c.dim.alpha(cos.powi(2) * 0.85) };
        let style = Ui::style(size, if main { 650 } else { 450 }, color, Align::Center);
        ui.p.drum_text(&format!("{v:02}"), rect(r.x, y - 16.0, r.w, 32.0), style, cos.max(0.12));
    }
    if let Some(e) = editing {
        let size = if small { 16.0 } else { 23.0 };
        let w = ui.p.measure(&e.digits, size, 650);
        let field = band.center((w + 12.0).max(24.0), band.h - 2.0);
        if e.selected {
            ui.p.fill(field, 5.0, ink.alpha(0.22));
        }
        ui.center(&e.digits, band, size, 650, c.text);
        if !e.selected {
            ui.p.fill(rect(band.cx() + w / 2.0 + 1.5, band.cy() - size * 0.50, 1.6, size), 0.8, ink);
        }
        ui.p.stroke(band, 6.0, 1.3, ink.alpha(0.85));
    }
    ui.p.unclip();
    ui.p.stroke(r, radius, 0.9, black.alpha(if c.dark { 0.42 } else { 0.14 }));
    let shine = rect(r.x + 3.0, band.y + 0.6, r.w - 6.0, band.h * 0.38);
    ui.p.fill_gradient(shine, 4.0, &[(0.0, white.alpha(0.31)), (1.0, white.alpha(0.0))], false);
    let title = match drum {
        Drum::Hour => tr("Hour drum"),
        Drum::Minute => tr("Minute drum"),
        Drum::Rest => tr("Break duration"),
    };
    let s = ui.spot(r, &format!("{title} {:02}", center.round() as i64), radius, Act::Dial(drum, opens));
    s.glow = None;
    s.detail = tr("Scroll to adjust, click to expand").into();
}

fn pair(ui: &mut Ui, r: Rect, small: bool) {
    let gap = if small { 12.0 } else { 18.0 };
    let w = (r.w - gap) * 0.5;
    wheel(ui, rect(r.x, r.y, w, r.h), Drum::Hour, small);
    wheel(ui, rect(r.right() - w, r.y, w, r.h), Drum::Minute, small);
    for dir in [-1.0, 1.0] {
        ui.p.circle(r.cx(), r.cy() + dir * if small { 3.0 } else { 5.0 }, if small { 1.25 } else { 1.85 }, ui.c.dim);
    }
    if small {
        ui.spot(r.center(gap, r.h), tr("Focus duration"), 3.0, Act::Dial(Drum::Minute, true)).glow = None;
    }
}

pub fn compact(ui: &mut Ui, mut r: Rect) {
    let play = r.cut_right(34.0);
    r.cut_right(7.0);
    pair(ui, r, true);
    glass(ui, play, ui.c.accent, g::PLAY, tr("Start focus"), Act::Focus);
}

pub fn row(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let alarm = a.cut_left(34.0);
    if st.drafts.get(&Field::Timer).is_some_and(|t| !t.composing() && smooth_core::quickadd::duration(&t.text).is_some()) {
        ui.icon_button(alarm, g::PLAY, tr("Set a timer"), Act::Submit(Field::Timer));
    } else {
        ui.icon_button(alarm, g::TIMER, tr("Set a timer"), Act::RegularTimer);
    }
    a.cut_left(7.0);
    for (i, n) in st.cfg.home.focus_presets.into_iter().enumerate() {
        let b = a.cut_left(55.0).inset(0.0, 1.0);
        ui.p.fill(b, 11.0, c.track);
        ui.p.stroke(b, 11.0, 0.8, c.line);
        ui.center(&format!("{n}"), b, 15.0, 600, c.text);
        let s = ui.spot(b, &format!("{} {n} {}", tr("Focus"), tr("min")), 11.0, Act::Preset(i));
        s.alt = Act::StorePreset(i);
        s.tip = Some(format!("{} {n} {} · {}", tr("Focus"), tr("min"), tr("Right-click a shortcut to save the current duration.")));
        a.cut_left(7.0);
    }
    let mut right = a.cut_right(187.0);
    let play = right.cut_right(37.0).center(34.0, 34.0);
    right.cut_right(10.0);
    pair(ui, right.center(right.w, 40.0), true);
    glass(ui, play, c.accent, g::PLAY, tr("Start focus"), Act::Focus);
}

pub fn picker(ui: &mut Ui) {
    let c = ui.c;
    ui.icon_button(rect(14.0, 12.0, 32.0, 32.0), g::BACK, tr("Back"), Act::Picker(false));
    ui.center(tr("Focus"), rect(52.0, 12.0, 276.0, 32.0), 18.0, 650, c.text);
    ui.center(tr("Focus duration"), rect(19.0, 47.0, 213.0, 22.0), 13.0, 600, c.text);
    ui.center(tr("Break duration"), rect(258.0, 47.0, 102.0, 22.0), 13.0, 600, c.text);
    pair(ui, rect(19.0, 74.0, 213.0, 132.0), false);
    wheel(ui, rect(258.0, 74.0, 102.0, 132.0), Drum::Rest, false);
    ui.center(tr("Drag or scroll to set minutes"), rect(12.0, 208.0, 356.0, 26.0), 11.5, 400, c.dim);
    glass(ui, rect(109.0, 236.0, 162.0, super::bar::H), c.accent, g::PLAY, tr("Start focus"), Act::Focus);
}

pub fn details(ui: &mut Ui, r: Rect) {
    let Some(t) = &ui.st.study.timer else { return };
    let c = ui.c;
    let paused = t.paused.is_some();
    let ink = if paused { c.dim } else { c.accent };
    let left = t.left().as_secs_f32();
    let ring = rect(r.x + 17.0, r.cy() - 31.0, 62.0, 62.0);
    ui.p.fill_gradient(r, 16.0, &[(0.0, ink.alpha(0.1)), (0.8, ink.alpha(0.0))], true);
    ui.p.circle(ring.cx(), ring.cy(), 25.5, ink.alpha(0.09));
    ui.p.ring(ring.cx(), ring.cy(), 29.0, 4.2, left / t.total.max(1) as f32, ink, c.track);
    ui.p.icon(if t.focus { g::FOCUS } else { g::CLOCK }, ring, 22.0, ink);
    let label = if paused {
        tr("Paused")
    } else if t.focus {
        tr("Focus")
    } else {
        tr("Break")
    };
    let desc = format!("{label}  ·  {} {}", t.total / 60, tr("min"));
    let x = ring.right() + 16.0;
    ui.text(&desc, rect(x, r.y + 8.0, 186.0, 18.0), 12.0, 600, ink);
    ui.text(&countdown(left.ceil() as i64), rect(x - 1.0, r.cy() - 22.0, 180.0, 39.0), 30.0, 650, c.text);
    let end = smooth_core::date::minutes(smooth_platform::util::local_now() + left.ceil() as i64);
    let subtitle = if paused { tr("Paused").to_string() } else { tr("Ends at {}").replace("{}", &ui.st.clock(end)) };
    ui.text(&subtitle, rect(x, r.bottom() - 29.0, 180.0, 20.0), 12.0, 400, c.dim);
    ui.icon_button(rect(r.right() - 155.0, r.cy() - 16.0, 32.0, 32.0), g::TIMER, tr("Set a timer"), Act::RegularTimer);
    glass(ui, rect(r.right() - 111.0, r.cy() - 21.0, 42.0, 42.0), ink, if paused { g::PLAY } else { g::PAUSE }, if paused { tr("Resume") } else { tr("Pause") }, Act::StudyPause);
    let stop = rect(r.right() - 59.0, r.cy() - 21.0, 42.0, 42.0);
    ui.p.fill(stop, 21.0, c.track);
    ui.p.fill(stop.center(13.0, 13.0), 3.0, c.dim);
    ui.spot(stop, tr("End"), 21.0, Act::StudyStop);
}

pub fn running_width(st: &State, sh: &Shared) -> f32 {
    let Some(t) = &st.study.timer else { return 168.0 };
    let phase = if t.focus { tr("Focus") } else { tr("Break") };
    let left = t.left().as_secs_f32().ceil() as i64;
    let like = if t.total >= 3600 { "8:88:88" } else { "88:88" };
    let text_w = sh
        .measure(phase, 10.0, 600, None)
        .0
        .max(sh.measure(tr("Paused"), 10.0, 600, None).0)
        .max(sh.measure(&countdown(left), 15.0, 650, None).0)
        .max(sh.measure(like, 15.0, 650, None).0)
        .ceil()
        .max(48.0);
    7.0 + 26.0 + 9.0 + text_w + 12.0 + 26.0 + 5.0 + 26.0 + 7.0
}

pub fn running(ui: &mut Ui, r: Rect) {
    let Some(t) = &ui.st.study.timer else { return };
    let c = ui.c;
    let paused = t.paused.is_some();
    let ink = if paused { c.dim } else { c.accent };
    let radius = r.h / 2.0;
    if paused {
        ui.p.fill_gradient(r, radius, &[(0.0, c.dim.alpha(0.06)), (0.6, c.dim.alpha(0.0)), (1.0, c.dim.alpha(0.0))], true);
    } else {
        ui.p.fill_gradient(
            r,
            radius,
            &[(0.0, ink.alpha(if c.dark { 0.16 } else { 0.11 })), (0.6, ink.alpha(if c.dark { 0.03 } else { 0.02 })), (1.0, ink.alpha(0.0))],
            true,
        );
    }
    let left = t.left().as_secs_f32();
    let ring = rect(r.x + 7.0, r.cy() - 13.0, 26.0, 26.0);
    ui.p.circle(ring.cx(), ring.cy(), 9.2, ink.alpha(if paused { 0.08 } else if c.dark { 0.16 } else { 0.11 }));
    ui.p.ring(ring.cx(), ring.cy(), 11.6, 2.2, left / t.total.max(1) as f32, ink, ink.alpha(if c.dark { 0.18 } else { 0.15 }));
    ui.p.icon(if t.focus { g::FOCUS } else { g::CLOCK }, ring, 11.0, ink);
    let label = if paused {
        tr("Paused")
    } else if t.focus {
        tr("Focus")
    } else {
        tr("Break")
    };
    let text_w = (r.w - 42.0 - 76.0).max(48.0);
    ui.text(label, rect(r.x + 42.0, r.cy() - 14.5, text_w, 12.0), 10.0, 600, ink);
    ui.text(&countdown(left.ceil() as i64), rect(r.x + 41.0, r.cy() - 2.0, text_w + 1.0, 17.0), 15.0, 650, if paused { c.dim } else { c.text });
    let pause = rect(r.right() - 64.0, r.cy() - 13.0, 26.0, 26.0);
    let stop = rect(r.right() - 33.0, r.cy() - 13.0, 26.0, 26.0);
    if paused {
        ui.p.fill(pause, 13.0, c.accent);
        ui.p.stroke(pause, 13.0, 0.8, Color::WHITE.alpha(if c.dark { 0.18 } else { 0.25 }));
        ui.p.icon(g::PLAY, pause.offset(0.7, 0.0), 10.5, c.on_accent);
    } else {
        ui.p.fill(pause, 13.0, ink.alpha(if c.dark { 0.20 } else { 0.13 }));
        ui.p.stroke(pause, 13.0, 0.8, ink.alpha(if c.dark { 0.30 } else { 0.22 }));
        ui.p.icon(g::PAUSE, pause, 10.5, ink);
    }
    ui.spot(pause, if paused { tr("Resume") } else { tr("Pause") }, 13.0, Act::StudyPause);
    ui.p.fill(stop, 13.0, if c.dark { c.track } else { Color::BLACK.alpha(0.06) });
    ui.p.stroke(stop, 13.0, 0.8, c.line);
    ui.p.fill(stop.center(8.0, 8.0), 2.2, c.dim);
    ui.spot(stop, tr("End"), 13.0, Act::StudyStop);
}

pub fn prompt(ui: &mut Ui, r: Rect, done: bool) {
    let c = ui.c;
    let ink = c.accent;
    ui.p.fill_gradient(
        r,
        26.0,
        &[(0.0, ink.alpha(if c.dark { 0.15 } else { 0.10 })), (0.48, ink.alpha(0.0)), (1.0, ink.alpha(0.0))],
        false,
    );
    let icon = rect(r.x + 16.0, r.y + 13.0, 29.0, 29.0);
    ui.p.circle(icon.cx(), icon.cy(), 14.5, ink.alpha(if c.dark { 0.20 } else { 0.14 }));
    ui.p.stroke(icon, 14.5, 0.8, ink.alpha(if c.dark { 0.32 } else { 0.22 }));
    ui.p.icon(g::CHECK, icon, 15.0, ink);
    ui.text(if done { tr("Focus complete") } else { tr("Time to study again") }, rect(r.x + 54.0, r.y + 11.0, 218.0, 33.0), 16.0, 650, c.text);
    ui.icon_button(rect(r.right() - 43.0, r.y + 12.0, 30.0, 30.0), g::CLOSE, tr("End"), Act::StudyStop);
    let mut strip = rect(r.x + 15.0, r.y + 53.0, r.w - 30.0, 62.0);
    ui.p.fill(strip, 16.0, c.card);
    ui.p.stroke(strip, 16.0, 0.8, c.line);
    strip = strip.inset(12.0, 8.0);
    ui.text(if done { tr("Break duration") } else { tr("Focus duration") }, strip.cut_left(105.0), 13.5, 600, c.text);
    if done {
        ui.right(tr("min"), strip.cut_right(33.0), 12.0, 500, c.dim);
        wheel(ui, strip.cut_right(85.0), Drum::Rest, false);
    } else {
        pair(ui, strip.cut_right(156.0), false);
    }
    let side = rect(r.x + 16.0, r.y + 129.0, 140.0, 37.0);
    ui.button(side, None, if done { tr("Keep focusing") } else { tr("Another break") }, Kind::Normal, Act::StudyStart(done));
    glass(ui, rect(r.x + 165.0, r.y + 129.0, 151.0, 37.0), ink, g::PLAY, if done { tr("Start break") } else { tr("Back to study") }, Act::StudyStart(!done));
}
