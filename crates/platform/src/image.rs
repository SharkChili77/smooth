//! Pictures in and out of memory: icons, files, bitmaps.
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Storage::Xps::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Premultiplied BGRA.
#[derive(Clone, PartialEq)]
pub struct Pixels {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
}
impl std::fmt::Debug for Pixels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}x{}", self.w, self.h)
    }
}

impl Pixels {
    pub fn rgba(&self) -> Vec<u8> {
        self.bgra.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], p[3]]).collect()
    }
    /// Shrink by averaging; used for colour extraction and blurring.
    pub fn shrink(&self, w: u32, h: u32) -> Pixels {
        let (w, h) = (w.clamp(1, self.w.max(1)), h.clamp(1, self.h.max(1)));
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            let (y0, y1) = (y * self.h / h, ((y + 1) * self.h / h).max(y * self.h / h + 1));
            for x in 0..w {
                let (x0, x1) = (x * self.w / w, ((x + 1) * self.w / w).max(x * self.w / w + 1));
                let mut s = [0u32; 4];
                for yy in y0..y1 {
                    for p in self.bgra[((yy * self.w + x0) * 4) as usize..((yy * self.w + x1) * 4) as usize].as_chunks::<4>().0 {
                        for i in 0..4 {
                            s[i] += p[i] as u32;
                        }
                    }
                }
                let n = (y1 - y0) * (x1 - x0);
                out.extend(s.map(|v| (v / n) as u8));
            }
        }
        Pixels { w, h, bgra: out }
    }
    /// Three box passes: close to a Gaussian and fast.
    pub fn blur(&mut self, radius: usize) {
        let (w, h) = (self.w as usize, self.h as usize);
        if w == 0 || h == 0 || radius == 0 {
            return;
        }
        let mut tmp = vec![0u8; self.bgra.len()];
        let pass = |src: &[u8], dst: &mut [u8], n: usize, lines: usize, step: usize, line: usize| {
            for l in 0..lines {
                let at = |i: isize| l * line + (i.clamp(0, n as isize - 1) as usize) * step;
                for c in 0..4 {
                    let r = radius as isize;
                    let mut sum: u32 = (-r..=r).map(|i| src[at(i) + c] as u32).sum();
                    for i in 0..n as isize {
                        dst[at(i) + c] = (sum / (2 * r as u32 + 1)) as u8;
                        sum = sum + src[at(i + r + 1) + c] as u32 - src[at(i - r) + c] as u32;
                    }
                }
            }
        };
        for _ in 0..3 {
            pass(&self.bgra, &mut tmp, w, h, 4, w * 4);
            pass(&tmp, &mut self.bgra, h, w, w * 4, 4);
        }
    }
}

pub(crate) fn wic() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}
/// The most pixels one picture may have, which is half a gigabyte. A file of a few bytes can claim to be any size.
pub(crate) const MOST_PIXELS: usize = 128 << 20;
/// Room for so many pixels, or an error where the program would otherwise end.
fn room(w: u32, h: u32) -> Result<Vec<u8>> {
    let n = w as usize * h as usize;
    let mut b = vec![];
    if n > MOST_PIXELS || b.try_reserve_exact(n * 4).is_err() {
        return Err(E_OUTOFMEMORY.into());
    }
    b.resize(n * 4, 0);
    Ok(b)
}
fn copy_out(f: &IWICImagingFactory, src: &IWICBitmapSource, max: u32) -> Result<Pixels> {
    unsafe {
        let (mut w, mut h) = (0, 0);
        src.GetSize(&mut w, &mut h)?;
        if w == 0 || h == 0 {
            return Err(E_FAIL.into());
        }
        let mut src = src.clone();
        if max > 0 && w.max(h) > max {
            let k = max as f64 / w.max(h) as f64;
            (w, h) = (((w as f64 * k) as u32).max(1), ((h as f64 * k) as u32).max(1));
            let s = f.CreateBitmapScaler()?;
            s.Initialize(&src, w, h, WICBitmapInterpolationModeFant)?;
            src = s.cast()?;
        }
        let c = f.CreateFormatConverter()?;
        c.Initialize(&src, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut bgra = room(w, h)?;
        c.CopyPixels(std::ptr::null(), w * 4, &mut bgra)?;
        Ok(Pixels { w, h, bgra })
    }
}
/// Decode a picture file, scaled down so that its longer side is at most `max` (0: as it is).
pub fn load(path: &str, max: u32) -> Result<Pixels> {
    unsafe {
        let f = wic()?;
        let d = f.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        // Icon files hold several sizes; take the biggest.
        let mut best: Option<(u32, IWICBitmapFrameDecode)> = None;
        for i in 0..d.GetFrameCount()?.min(16) {
            let fr = d.GetFrame(i)?;
            let (mut w, mut h) = (0, 0);
            fr.GetSize(&mut w, &mut h)?;
            if best.as_ref().is_none_or(|b| w > b.0) {
                best = Some((w, fr));
            }
        }
        let (_, fr) = best.ok_or(Error::from(E_FAIL))?;
        copy_out(&f, &fr.cast()?, max)
    }
}
pub fn decode(bytes: &[u8], max: u32) -> Result<Pixels> {
    unsafe {
        let f = wic()?;
        let s = f.CreateStream()?;
        s.InitializeFromMemory(bytes)?;
        let d = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        copy_out(&f, &d.GetFrame(0)?.cast()?, max)
    }
}
pub fn save_png(path: &std::path::Path, p: &Pixels) -> Result<()> {
    Ok(std::fs::write(path, png(p)?)?)
}
/// As a PNG file has it.
pub fn png(p: &Pixels) -> Result<Vec<u8>> {
    unsafe {
        let f = wic()?;
        let bmp = f.CreateBitmapFromMemory(p.w, p.h, &GUID_WICPixelFormat32bppPBGRA, p.w * 4, &p.bgra)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&bmp, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let s = SHCreateMemStream(None).ok_or(Error::from(E_OUTOFMEMORY))?;
        let e = f.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        e.Initialize(&s, WICBitmapEncoderNoCache)?;
        let mut fr = None;
        e.CreateNewFrame(&mut fr, std::ptr::null_mut())?;
        let fr = fr.ok_or(Error::from(E_FAIL))?;
        fr.Initialize(None)?;
        fr.SetSize(p.w, p.h)?;
        let mut fmt = GUID_WICPixelFormat32bppBGRA;
        fr.SetPixelFormat(&mut fmt)?;
        fr.WriteSource(&c, std::ptr::null())?;
        fr.Commit()?;
        e.Commit()?;
        let mut n = 0;
        s.Seek(0, STREAM_SEEK_END, Some(&mut n))?;
        s.Seek(0, STREAM_SEEK_SET, None)?;
        let mut out = vec![0; n as usize];
        s.Read(out.as_mut_ptr() as _, n as u32, None).ok()?;
        Ok(out)
    }
}

unsafe fn scale_dc_to_pixels(screen: HDC, src_dc: HDC, sx: i32, sy: i32, sw: i32, sh: i32, dw: i32, dh: i32) -> Option<Pixels> {
    let dc = CreateCompatibleDC(Some(screen));
    let bitmap = CreateCompatibleBitmap(screen, dw, dh);
    let out = if dc.is_invalid() || bitmap.is_invalid() {
        None
    } else {
        let old = SelectObject(dc, bitmap.into());
        let _ = SetStretchBltMode(dc, HALFTONE);
        let _ = SetBrushOrgEx(dc, 0, 0, None);
        let ok = StretchBlt(dc, 0, 0, dw, dh, Some(src_dc), sx, sy, sw, sh, SRCCOPY).as_bool();
        let _ = SelectObject(dc, old);
        if ok { from_hbitmap(bitmap) } else { None }
    };
    let _ = DeleteObject(bitmap.into());
    let _ = DeleteDC(dc);
    out
}

/// Capture a desktop screen rectangle scaled so its longest side is at most `max_side`.
pub fn capture_region(x: i32, y: i32, w: i32, h: i32, max_side: i32) -> Option<Pixels> {
    if w <= 0 || h <= 0 || max_side <= 0 {
        return None;
    }
    let scale = (max_side as f32 / w.max(h) as f32).min(1.0);
    let (dw, dh) = (((w as f32 * scale).round() as i32).max(1), ((h as f32 * scale).round() as i32).max(1));
    let mut pixels = unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }
        let out = scale_dc_to_pixels(screen, screen, x, y, w, h, dw, dh);
        ReleaseDC(None, screen);
        out?
    };
    for p in pixels.bgra.as_chunks_mut::<4>().0 {
        p[3] = 255;
    }
    Some(pixels)
}

/// Capture a specific non-minimized window directly (even if partially covered) via `PrintWindow`,
/// cropped to `(fx, fy, fw, fh)` and scaled so its longest side is at most `max_side`.
pub fn capture_window(hwnd: isize, fx: i32, fy: i32, fw: i32, fh: i32, max_side: i32) -> Option<Pixels> {
    if hwnd == 0 || fw <= 0 || fh <= 0 || max_side <= 0 {
        return None;
    }
    let w = crate::util::hwnd(hwnd);
    unsafe {
        if !IsWindow(Some(w)).as_bool() || IsIconic(w).as_bool() {
            return None;
        }
        let mut wr = RECT::default();
        if GetWindowRect(w, &mut wr).is_err() {
            return None;
        }
        let (ww, wh) = (wr.right - wr.left, wr.bottom - wr.top);
        if ww <= 0 || wh <= 0 {
            return None;
        }
        let sx = (fx - wr.left).clamp(0, ww - 1);
        let sy = (fy - wr.top).clamp(0, wh - 1);
        let sw = fw.min(ww - sx).max(1);
        let sh = fh.min(wh - sy).max(1);
        let scale = (max_side as f32 / sw.max(sh) as f32).min(1.0);
        let (dw, dh) = (((sw as f32 * scale).round() as i32).max(1), ((sh as f32 * scale).round() as i32).max(1));

        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }
        let src_dc = CreateCompatibleDC(Some(screen));
        let full_bmp = CreateCompatibleBitmap(screen, ww, wh);
        let out = if src_dc.is_invalid() || full_bmp.is_invalid() {
            None
        } else {
            let old = SelectObject(src_dc, full_bmp.into());
            let ok = PrintWindow(w, src_dc, PRINT_WINDOW_FLAGS(2)).as_bool();
            let res = if ok { scale_dc_to_pixels(screen, src_dc, sx, sy, sw, sh, dw, dh) } else { None };
            let _ = SelectObject(src_dc, old);
            res
        };
        let _ = DeleteObject(full_bmp.into());
        let _ = DeleteDC(src_dc);
        ReleaseDC(None, screen);

        let mut pixels = out?;
        // Reject blank hardware surfaces that PrintWindow failed to capture.
        if !pixels.bgra.as_chunks::<4>().0.iter().step_by(19).any(|p| p[0] > 2 || p[1] > 2 || p[2] > 2) {
            return None;
        }
        for p in pixels.bgra.as_chunks_mut::<4>().0 {
            p[3] = 255;
        }
        Some(pixels)
    }
}

fn luma_rgb(r: u8, g: u8, b: u8) -> f32 {
    0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32
}

/// The last few rows may already show our own fill. Measure the exposed
/// part of the border immediately above it, in physical pixels.
fn bright_seam_rows(pixels: &Pixels, end_row: usize, base_luma: f32) -> i32 {
    if base_luma >= 200.0 || pixels.w == 0 || end_row == 0 {
        return 0;
    }
    let w = pixels.w as usize;
    let end = end_row.min(pixels.h as usize);
    let mut seam = 0_i32;
    for row in (0..end).rev().take(6) {
        let mut lumas = [0.0_f32; 5];
        for (i, slot) in lumas.iter_mut().enumerate() {
            let col = ((i * 2 + 1) * w / 10).min(w - 1);
            let p = &pixels.bgra[(row * w + col) * 4..];
            *slot = luma_rgb(p[2], p[1], p[0]);
        }
        lumas.sort_by(|a, b| a.total_cmp(b));
        let med = lumas[2];
        if med >= 200.0 && med - base_luma >= 45.0 {
            seam += 1;
        } else {
            break;
        }
    }
    seam
}

/// Read the bottom edge gradient of `source` along with any 1–6px white non-client seam above `work_bottom`.
pub fn edge_colors(source: isize, x: i32, work_bottom: i32, width: i32, previous: Option<([[u8; 3]; 5], i32)>) -> Option<([[u8; 3]; 5], i32)> {
    if width <= 0 {
        return previous;
    }
    let (frame_bottom, client_bottom) = unsafe {
        let w = crate::util::hwnd(source);
        let mut frame = RECT::default();
        let fb = DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut frame as *mut _ as _, size_of::<RECT>() as u32)
            .is_ok()
            .then_some(frame.bottom)
            .unwrap_or(work_bottom);
        let mut cr = RECT::default();
        let mut pt = POINT::default();
        let cb = if GetClientRect(w, &mut cr).is_ok() && ClientToScreen(w, &mut pt).as_bool() {
            pt.y + cr.bottom
        } else {
            fb
        };
        (fb, cb)
    };
    // Sample above the maximum overlap, even after a seam has been covered.
    let sample_y = frame_bottom.min(work_bottom) - 9;
    let strip_h = (work_bottom - sample_y).clamp(1, 24);
    let strip = unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }
        let dc = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, strip_h);
        let pixels = if dc.is_invalid() || bitmap.is_invalid() {
            None
        } else {
            let old = SelectObject(dc, bitmap.into());
            let copied = BitBlt(dc, 0, 0, width, strip_h, Some(screen), x, sample_y, SRCCOPY).is_ok();
            let _ = SelectObject(dc, old);
            if copied { from_hbitmap(bitmap) } else { None }
        };
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        pixels?
    };
    // Ignore sections under floating windows, including menus and screen-edge popups.
    let stride = strip.w as usize;
    let pixels = &strip.bgra.as_chunks::<4>().0[..stride];
    let mut samples = [None; 5];
    for (i, sample) in samples.iter_mut().enumerate() {
        let mut visible = Vec::new();
        for j in 0..9 {
            let index = (i * 18 + j * 2 + 1) * pixels.len() / 90;
            let point = POINT { x: x + index as i32, y: sample_y };
            let owner = unsafe { GetAncestor(WindowFromPoint(point), GA_ROOT) };
            if owner == crate::util::hwnd(source) {
                visible.push(pixels[index]);
            }
        }
        if !visible.is_empty() {
            let mid = visible.len() / 2;
            *sample = Some([2, 1, 0].map(|channel| {
                visible.select_nth_unstable_by_key(mid, |p| p[channel]).1[channel]
            }));
        }
    }
    if samples.iter().all(Option::is_none) {
        return previous;
    }
    let mut colors = [[0; 3]; 5];
    let prev_colors = previous.map(|p| p.0);
    for (i, color) in colors.iter_mut().enumerate() {
        *color = samples[i].or_else(|| prev_colors.map(|p| p[i])).or_else(|| {
            (0..5).filter(|&j| samples[j].is_some()).min_by_key(|j| i.abs_diff(*j)).and_then(|j| samples[j])
        })?;
    }
    let base_luma = colors.iter().map(|&[r, g, b]| luma_rgb(r, g, b)).sum::<f32>() / 5.0;
    let frame_gap = (work_bottom - frame_bottom).clamp(0, 6);
    let seam = if base_luma >= 200.0 {
        frame_gap
    } else {
        let client_gap = (work_bottom - client_bottom).clamp(0, 4);
        let covered = previous.map_or(0, |(_, rows)| rows).max(frame_gap);
        let end = (work_bottom - sample_y).clamp(0, strip.h as i32) as usize;
        let exposed = end.saturating_sub(covered as usize);
        let bright = bright_seam_rows(&strip, exposed, base_luma);
        (covered + bright).max(client_gap).min(6)
    };
    Some((colors, seam))
}

/// Sample average screen luminance across a 1px horizontal row at `(x, y)` (outside Smooth's own bars).
pub fn bottom_luma(x: i32, y: i32, width: i32) -> Option<f32> {
    if width <= 0 {
        return None;
    }
    let row = unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }
        let dc = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, 1);
        let pixels = if dc.is_invalid() || bitmap.is_invalid() {
            None
        } else {
            let old = SelectObject(dc, bitmap.into());
            let copied = BitBlt(dc, 0, 0, width, 1, Some(screen), x, y, SRCCOPY).is_ok();
            let _ = SelectObject(dc, old);
            if copied { from_hbitmap(bitmap) } else { None }
        };
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        pixels?
    };
    let px = row.bgra.as_chunks::<4>().0;
    if px.is_empty() {
        return None;
    }
    let mut sum = 0.0_f32;
    let pts = [15, 32, 50, 68, 85];
    for p in pts {
        let idx = (px.len() * p / 100).min(px.len() - 1);
        let q = px[idx];
        sum += luma_rgb(q[2], q[1], q[0]);
    }
    Some(sum / pts.len() as f32)
}

/// Pixels of a GDI bitmap. Frees nothing.
pub fn from_hbitmap(b: HBITMAP) -> Option<Pixels> {
    unsafe {
        let mut m = BITMAP::default();
        if GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut m as *mut _ as _)) == 0 || m.bmWidth <= 0 || m.bmHeight == 0 {
            return None;
        }
        let (w, h) = (m.bmWidth, m.bmHeight.abs());
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut bgra = vec![0u8; w as usize * h as usize * 4];
        let dc = GetDC(None);
        let n = GetDIBits(dc, b, 0, h as u32, Some(bgra.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        (n != 0).then_some(Pixels { w: w as u32, h: h as u32, bgra })
    }
}
fn premultiply(p: &mut Pixels) {
    for q in p.bgra.as_chunks_mut::<4>().0 {
        let a = q[3] as u32;
        for c in &mut q[..3] {
            *c = (*c as u32 * a / 255) as u8;
        }
    }
}
pub fn from_hicon(icon: HICON) -> Option<Pixels> {
    unsafe {
        let mut i = ICONINFO::default();
        GetIconInfo(icon, &mut i).ok()?;
        let color = (!i.hbmColor.is_invalid()).then(|| from_hbitmap(i.hbmColor)).flatten();
        let mask = from_hbitmap(i.hbmMask);
        let _ = DeleteObject(i.hbmColor.into());
        let _ = DeleteObject(i.hbmMask.into());
        let mut p = color?;
        if p.bgra.as_chunks::<4>().0.iter().all(|q| q[3] == 0) {
            // An old icon without alpha: the mask says what is transparent.
            let m = mask?;
            for (q, m) in p.bgra.as_chunks_mut::<4>().0.iter_mut().zip(m.bgra.as_chunks::<4>().0) {
                q[3] = if m[0] == 0 { 255 } else { 0 };
            }
        }
        premultiply(&mut p);
        Some(p)
    }
}
fn exchange(p: &Pixels) -> Pixels {
    let mut out = p.clone();
    for q in out.bgra.as_chunks_mut::<4>().0 {
        let (most, least) = (q[0].max(q[1]).max(q[2]) as i32, q[0].min(q[1]).min(q[2]) as i32);
        let a = (q[3] as i32).max(most);
        for c in &mut q[..3] {
            *c = (*c as i32 + a - most - least) as u8;
        }
    }
    out
}
/// An icon drawn in black for a light taskbar, with light and dark exchanged; `None` for any other. Colours stay.
pub fn for_dark(p: &Pixels) -> Option<Pixels> {
    let (mut all, mut dark, mut light, mut seen) = (0u32, 0, 0, 0);
    for q in p.bgra.as_chunks::<4>().0 {
        let (a, most, least) = (q[3] as u32, q[0].max(q[1]).max(q[2]) as u32, q[0].min(q[1]).min(q[2]) as u32);
        all += a;
        dark += if most * 3 < a { a } else { 0 };
        light += if least * 5 > a * 3 { a } else { 0 };
        seen += if most * 5 > a * 2 { a } else { 0 };
    }
    // White on black can be seen already, and so can colours on a black tile. A tile fills most of the square.
    let tile = all / 255 * 10 > p.w * p.h * 7 && seen * 20 > all;
    if dark * 2 < all || light * 10 > all || tile || all == 0 {
        return None;
    }
    Some(exchange(p))
}
/// An icon drawn in white for a dark taskbar, with light and dark exchanged; `None` for any other. Colours stay.
pub fn for_light(p: &Pixels) -> Option<Pixels> {
    let (mut all, mut dark, mut light, mut colored) = (0u32, 0, 0, 0);
    for q in p.bgra.as_chunks::<4>().0 {
        let (a, most, least) = (q[3] as u32, q[0].max(q[1]).max(q[2]) as u32, q[0].min(q[1]).min(q[2]) as u32);
        all += a;
        dark += if most * 3 < a { a } else { 0 };
        light += if least * 5 > a * 3 { a } else { 0 };
        colored += if (most - least) * 6 > a { a } else { 0 };
    }
    // Dark on white can be seen already, and so can colours on a white tile. A tile fills most of the square.
    let tile = all / 255 * 10 > p.w * p.h * 7 && (dark + colored) * 20 > all;
    if light * 2 < all || dark * 10 > all || colored * 5 > all * 2 || tile || all == 0 {
        return None;
    }
    Some(exchange(p))
}
/// Trim transparent margins, so icons from different sources end up the same size.
/// Take the corners off a picture that fills its square. One with a shape of its own stays as it is.
pub fn round_off(mut p: Pixels) -> Pixels {
    let (w, h) = (p.w as usize, p.h as usize);
    let full = |x: usize, y: usize| p.bgra.get((y * w + x) * 4 + 3).is_some_and(|a| *a > 250);
    if w == 0 || h == 0 || ![(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)].iter().all(|c| full(c.0, c.1)) {
        return p;
    }
    let r = w.min(h) as f32 * 0.22;
    for (i, q) in p.bgra.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        // How far it is inside the corner next to it.
        let deep = |at: usize, size: usize| r - (at as f32 + 0.5).min(size as f32 - at as f32 - 0.5);
        let (x, y) = (deep(i % w, w), deep(i / w, h));
        if x > 0.0 && y > 0.0 {
            let part = (r - x.hypot(y) + 0.5).clamp(0.0, 1.0);
            q.iter_mut().for_each(|v| *v = (*v as f32 * part).round() as u8);
        }
    }
    p
}
pub fn trim(p: Pixels) -> Pixels {
    let (w, h) = (p.w as usize, p.h as usize);
    let on = |x: usize, y: usize| p.bgra[(y * w + x) * 4 + 3] > 12;
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if on(x, y) {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
            }
        }
    }
    if x1 <= x0 {
        return p;
    }
    // Keep it square and centred.
    let s = (x1 - x0).max(y1 - y0);
    if s * 100 >= w.max(h) * 92 {
        return p;
    }
    let (cx, cy) = (x0 + x1, y0 + y1);
    let mut out = vec![0u8; s * s * 4];
    for y in 0..s {
        for x in 0..s {
            let (sx, sy) = ((cx + 2 * x) as isize - s as isize, (cy + 2 * y) as isize - s as isize);
            let (sx, sy) = (sx / 2, sy / 2);
            if sx >= 0 && sy >= 0 && (sx as usize) < w && (sy as usize) < h {
                let i = (sy as usize * w + sx as usize) * 4;
                out[(y * s + x) * 4..][..4].copy_from_slice(&p.bgra[i..i + 4]);
            }
        }
    }
    Pixels { w: s as u32, h: s as u32, bgra: out }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_full_squares_lose_their_corners() {
        let alpha = |p: &Pixels, x: usize, y: usize| p.bgra[(y * 32 + x) * 4 + 3];
        let square = || Pixels { w: 32, h: 32, bgra: vec![255; 32 * 32 * 4] };
        let p = round_off(square());
        assert_eq!([(0, 0), (31, 0), (0, 31), (31, 31)].map(|(x, y)| alpha(&p, x, y)), [0; 4]);
        assert_eq!([(16, 0), (0, 16), (31, 16), (16, 31), (3, 3)].map(|(x, y)| alpha(&p, x, y)), [255; 5]);
        let mut shaped = square();
        shaped.bgra[3] = 0;
        assert_eq!(alpha(&round_off(shaped), 31, 0), 255);
    }
    #[test]
    fn trimming_keeps_the_drawing() {
        let mut p = Pixels { w: 32, h: 32, bgra: vec![0; 32 * 32 * 4] };
        for y in 12..20 {
            for x in 8..24 {
                p.bgra[(y * 32 + x) * 4 + 3] = 255;
            }
        }
        let t = trim(p);
        assert_eq!((t.w, t.h), (16, 16));
        assert_eq!(t.bgra.as_chunks::<4>().0.iter().filter(|q| q[3] == 255).count(), 8 * 16);
    }
    /// A picture of a few bytes that says it is this big, and has nothing in it.
    fn claims(w: u32, h: u32) -> Vec<u8> {
        let crc = |b: &[u8]| !b.iter().fold(!0u32, |c, x| (0..8).fold(c ^ *x as u32, |c, _| if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 }));
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let size = [w.to_be_bytes(), h.to_be_bytes()].concat();
        for (name, data) in [(b"IHDR", [&size[..], &[8, 6, 0, 0, 0]].concat()), (b"IDAT", vec![0x78, 0x9c, 3, 0, 0, 0, 0, 1]), (b"IEND", vec![])] {
            let body = [&name[..], &data[..]].concat();
            out.extend((data.len() as u32).to_be_bytes());
            out.extend(&body);
            out.extend(crc(&body).to_be_bytes());
        }
        out
    }
    #[test]
    fn a_small_file_cannot_ask_for_all_the_memory() {
        std::thread::spawn(|| {
            unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.unwrap();
            assert_eq!(decode(&claims(300, 200), 0).map(|p| (p.w, p.h, p.bgra.len())).unwrap(), (300, 200, 240_000));
            // The first was 1.6 GB, the second more than CopyPixels can be told.
            for (w, h) in [(20_000, 20_000), (34_000, 32_000)] {
                assert!(decode(&claims(w, h), 0).is_err(), "{w}x{h}");
            }
        })
        .join()
        .unwrap();
    }
    #[test]
    fn black_icons_turn_light_and_others_stay() {
        let icon = |v: &[[u8; 4]]| Pixels { w: v.len() as u32, h: 1, bgra: v.concat() };
        let (black, red, white, clear) = ([0, 0, 0, 255], [0, 0, 255, 255], [255; 4], [0; 4]);
        let lit = for_dark(&icon(&[black, black, black, red, clear, clear, [0, 0, 0, 100], [20, 20, 20, 255]])).unwrap();
        assert_eq!(lit.bgra.as_chunks::<4>().0, [white, white, white, red, clear, clear, [100; 4], [235, 235, 235, 255]]);
        assert!(for_dark(&icon(&[black, black, white])).is_none(), "a white drawing on black");
        assert!(for_dark(&icon(&[red, [255, 120, 0, 255], black])).is_none());
        assert!(for_dark(&icon(&[black, black, black, red])).is_none(), "a coloured drawing on a black tile");
        assert!(for_dark(&icon(&[clear, clear])).is_none() && for_dark(&icon(&[])).is_none());
    }
    #[test]
    fn white_icons_turn_dark_and_others_stay() {
        let icon = |v: &[[u8; 4]]| Pixels { w: v.len() as u32, h: 1, bgra: v.concat() };
        let (black, red, white, clear) = ([0, 0, 0, 255], [0, 0, 255, 255], [255; 4], [0; 4]);
        let dim = for_light(&icon(&[white, white, white, red, clear, clear, [100; 4], [235, 235, 235, 255]])).unwrap();
        assert_eq!(dim.bgra.as_chunks::<4>().0, [black, black, black, red, clear, clear, [0, 0, 0, 100], [20, 20, 20, 255]]);
        assert!(for_light(&icon(&[white, white, black])).is_none(), "a black drawing on white");
        assert!(for_light(&icon(&[red, [255, 120, 0, 255], white])).is_none());
        assert!(for_light(&icon(&[white, white, white, red])).is_none(), "a coloured drawing on a white tile");
        assert!(for_light(&icon(&[clear, clear])).is_none() && for_light(&icon(&[])).is_none());
        // A filled white rounded-square tile with a coloured centre stays untouched.
        let mut tile = Pixels { w: 16, h: 16, bgra: vec![0; 16 * 16 * 4] };
        for y in 1..15 {
            for x in 1..15 {
                let c = if (6..10).contains(&x) && (6..10).contains(&y) { [244, 133, 66, 255] } else { [250, 250, 250, 255] };
                tile.bgra[(y * 16 + x) * 4..][..4].copy_from_slice(&c);
            }
        }
        assert!(for_light(&tile).is_none(), "a white app tile with a coloured logo");
    }
    #[test]
    fn blur_keeps_brightness() {
        let mut p = Pixels { w: 40, h: 20, bgra: vec![100; 40 * 20 * 4] };
        p.blur(6);
        assert!(p.bgra.iter().all(|v| *v == 100));
        assert_eq!(p.shrink(4, 4).bgra, vec![100; 64]);
    }
    #[test]
    fn detects_bright_bottom_seam_only_above_darker_content() {
        let (w, h) = (20u32, 6u32);
        let mut dark = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            let v = if y >= 4 { 243u8 } else { 18u8 };
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                dark[i..i + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        let p = Pixels { w, h, bgra: dark };
        assert_eq!(bright_seam_rows(&p, h as usize, 18.0), 2);
        assert_eq!(bright_seam_rows(&p, h as usize, 240.0), 0);
    }
    #[test]
    fn detects_seam_growth_above_an_existing_fill() {
        let mut p = Pixels { w: 10, h: 9, bgra: vec![19; 10 * 9 * 4] };
        // The bottom two rows are covered by the previous fill.
        p.bgra[5 * 40..7 * 40].fill(245);
        assert_eq!(bright_seam_rows(&p, 9, 19.0), 0);
        assert_eq!(bright_seam_rows(&p, 7, 19.0), 2);
        assert_eq!(bright_seam_rows(&p, 5, 19.0), 0);
    }
}
