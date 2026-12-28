//! Software framebuffer and drawing helpers. Everything the player sees -
//! the 3D view, sprites, UI panels and text - passes through this one type.
//! Pixels are 0xAARRGGBB. The 3D renderer writes opaque pixels; UI code blends.

use crate::font;

pub const SCREEN_W: usize = 640;
pub const SCREEN_H: usize = 360;

// Shared palette. Kept here so every screen speaks the same colour language.
pub const AMBER: u32 = rgb(255, 179, 71);
pub const GOLD: u32 = rgb(255, 210, 122);
pub const SEAFOAM: u32 = rgb(134, 214, 197);
pub const GREEN: u32 = rgb(118, 250, 162);
pub const PINK: u32 = rgb(255, 125, 156);
pub const CORAL: u32 = rgb(226, 101, 74);
pub const BONE: u32 = rgb(241, 228, 198);
pub const MUTED: u32 = rgb(147, 167, 164);
pub const DARK: u32 = rgb(8, 16, 20);
pub const RED: u32 = rgb(255, 92, 80);

#[inline]
pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    0xFF00_0000 | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

#[inline]
pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

#[inline]
pub const fn alpha(c: u32) -> u32 {
    (c >> 24) & 0xFF
}

#[inline]
pub const fn red(c: u32) -> u32 {
    (c >> 16) & 0xFF
}

#[inline]
pub const fn green(c: u32) -> u32 {
    (c >> 8) & 0xFF
}

#[inline]
pub const fn blue(c: u32) -> u32 {
    c & 0xFF
}

#[inline]
pub fn with_alpha(c: u32, a: u8) -> u32 {
    (c & 0x00FF_FFFF) | ((a as u32) << 24)
}

/// Linear blend between two colours (ignores alpha, returns opaque colour).
#[inline]
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ar = red(a) as f32;
    let ag = green(a) as f32;
    let ab = blue(a) as f32;
    let br = red(b) as f32;
    let bg = green(b) as f32;
    let bb = blue(b) as f32;
    rgb(
        (ar + (br - ar) * t) as u8,
        (ag + (bg - ag) * t) as u8,
        (ab + (bb - ab) * t) as u8,
    )
}

#[inline]
pub fn shade(c: u32, f: f32) -> u32 {
    let f = f.clamp(0.0, 4.0);
    let r = (red(c) as f32 * f).min(255.0) as u8;
    let g = (green(c) as f32 * f).min(255.0) as u8;
    let b = (blue(c) as f32 * f).min(255.0) as u8;
    (c & 0xFF00_0000) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

#[inline]
pub fn tint(c: u32, t: u32, amount: f32) -> u32 {
    mix(c, t, amount)
}

/// A 2D RGBA canvas. Also used to build textures, sprites and signs at load time.
#[derive(Clone)]
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self {
        Canvas { w, h, px: vec![0; w * h] }
    }

    pub fn filled(w: usize, h: usize, color: u32) -> Self {
        Canvas { w, h, px: vec![color; w * h] }
    }

    #[inline]
    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h
    }

    #[inline]
    pub fn put(&mut self, x: i32, y: i32, color: u32) {
        if self.in_bounds(x, y) {
            let i = y as usize * self.w + x as usize;
            self.px[i] = color;
        }
    }

    /// Source-over alpha blend. Opaque destinations take the fast path.
    #[inline]
    pub fn blend(&mut self, x: i32, y: i32, color: u32) {
        if !self.in_bounds(x, y) {
            return;
        }
        let sa = alpha(color);
        if sa == 0 {
            return;
        }
        let i = y as usize * self.w + x as usize;
        let d = self.px[i];
        if sa == 255 {
            let da = alpha(d);
            if da == 255 || da == 0 {
                self.px[i] = color;
                return;
            }
            // Keep coverage when drawing opaque pixels onto a translucent sprite edge.
            let inv = 255 - da;
            let r = (red(color) * (255 - inv) + red(d) * inv) / 255;
            let g = (green(color) * (255 - inv) + green(d) * inv) / 255;
            let b = (blue(color) * (255 - inv) + blue(d) * inv) / 255;
            self.px[i] = rgba(r as u8, g as u8, b as u8, da as u8);
            return;
        }
        let da = alpha(d);
        if da == 0 {
            self.px[i] = color;
            return;
        }
        if da == 255 {
            let inv = 255 - sa;
            let r = (red(color) * sa + red(d) * inv) / 255;
            let g = (green(color) * sa + green(d) * inv) / 255;
            let b = (blue(color) * sa + blue(d) * inv) / 255;
            self.px[i] = rgb(r as u8, g as u8, b as u8);
            return;
        }
        // General source-over on translucent sprite edges.
        let inv = 255 - sa;
        let da_contrib = da * inv / 255;
        let out_a = sa + da_contrib;
        if out_a == 0 {
            return;
        }
        let r = (red(color) * sa + red(d) * da_contrib) / out_a;
        let g = (green(color) * sa + green(d) * da_contrib) / out_a;
        let b = (blue(color) * sa + blue(d) * da_contrib) / out_a;
        self.px[i] = rgba(r as u8, g as u8, b as u8, out_a as u8);
    }

    pub fn clear(&mut self, color: u32) {
        self.px.fill(color);
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        if w <= 0 || h <= 0 || alpha(color) == 0 {
            return;
        }
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.w as i32);
        let y1 = (y + h).min(self.h as i32);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        if alpha(color) == 255 {
            for yy in y0..y1 {
                let row = yy as usize * self.w;
                for xx in x0..x1 {
                    self.px[row + xx as usize] = color;
                }
            }
        } else {
            for yy in y0..y1 {
                for xx in x0..x1 {
                    self.blend(xx, yy, color);
                }
            }
        }
    }

    pub fn rect_outline(&mut self, x: i32, y: i32, w: i32, h: i32, thickness: i32, color: u32) {
        let t = thickness.max(1);
        self.rect(x, y, w, t, color);
        self.rect(x, y + h - t, w, t, color);
        self.rect(x, y, t, h, color);
        self.rect(x + w - t, y, t, h, color);
    }

    pub fn hline(&mut self, x: i32, y: i32, w: i32, color: u32) {
        self.rect(x, y, w, 1, color);
    }

    pub fn vline(&mut self, x: i32, y: i32, h: i32, color: u32) {
        self.rect(x, y, 1, h, color);
    }

    /// Bresenham line, alpha blended.
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: u32) {
        let mut x0 = x0;
        let mut y0 = y0;
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.blend(x0, y0, color);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, color: u32) {
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        let x0 = (cx - rx).floor().max(0.0) as i32;
        let x1 = (cx + rx).ceil().min((self.w - 1) as f32) as i32;
        let y0 = (cy - ry).floor().max(0.0) as i32;
        let y1 = (cy + ry).ceil().min((self.h - 1) as f32) as i32;
        for y in y0..=y1 {
            let dy = (y as f32 + 0.5 - cy) / ry;
            for x in x0..=x1 {
                let dx = (x as f32 + 0.5 - cx) / rx;
                if dx * dx + dy * dy <= 1.0 {
                    self.blend(x, y, color);
                }
            }
        }
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, color: u32) {
        self.ellipse(cx, cy, r, r, color);
    }

    pub fn ring(&mut self, cx: f32, cy: f32, outer: f32, inner: f32, color: u32) {
        let x0 = (cx - outer).floor().max(0.0) as i32;
        let x1 = (cx + outer).ceil().min((self.w - 1) as f32) as i32;
        let y0 = (cy - outer).floor().max(0.0) as i32;
        let y1 = (cy + outer).ceil().min((self.h - 1) as f32) as i32;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                if d <= outer && d >= inner {
                    self.blend(x, y, color);
                }
            }
        }
    }

    pub fn text_width(s: &str, scale: i32) -> i32 {
        let n = s.chars().count() as i32;
        if n == 0 {
            0
        } else {
            n * 6 * scale - scale
        }
    }

    /// Draws a single line of upper-case bitmap text with its top-left at (x, y).
    pub fn text(&mut self, x: i32, y: i32, s: &str, color: u32, scale: i32) {
        if scale <= 0 || alpha(color) == 0 {
            return;
        }
        let mut cursor = x;
        for ch in s.chars() {
            if ch == '\n' {
                continue;
            }
            let rows = font::glyph(ch);
            for (ry, row) in rows.split('/').enumerate() {
                for (cx, bit) in row.bytes().enumerate() {
                    if bit == b'1' {
                        let px = cursor + cx as i32 * scale;
                        let py = y + ry as i32 * scale;
                        if scale == 1 {
                            self.blend(px, py, color);
                        } else {
                            self.rect(px, py, scale, scale, color);
                        }
                    }
                }
            }
            cursor += 6 * scale;
        }
    }

    pub fn text_shadow(&mut self, x: i32, y: i32, s: &str, color: u32, shadow: u32, scale: i32) {
        let off = scale.max(1);
        self.text(x + off, y + off, s, shadow, scale);
        self.text(x, y, s, color, scale);
    }

    pub fn text_center(&mut self, cx: i32, y: i32, s: &str, color: u32, scale: i32) {
        let w = Self::text_width(s, scale);
        self.text(cx - w / 2, y, s, color, scale);
    }

    pub fn text_center_shadow(&mut self, cx: i32, y: i32, s: &str, color: u32, shadow: u32, scale: i32) {
        let off = scale.max(1);
        let w = Self::text_width(s, scale);
        self.text(cx - w / 2 + off, y + off, s, shadow, scale);
        self.text(cx - w / 2, y, s, color, scale);
    }

    pub fn text_right(&mut self, right_x: i32, y: i32, s: &str, color: u32, scale: i32) {
        let w = Self::text_width(s, scale);
        self.text(right_x - w, y, s, color, scale);
    }

    /// Splits a string into lines of at most `max_chars` characters. Respects '\n'.
    pub fn wrap_text(s: &str, max_chars: usize) -> Vec<String> {
        let max_chars = max_chars.max(1);
        let mut out = Vec::new();
        for paragraph in s.split('\n') {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                if line.is_empty() {
                    if word.chars().count() <= max_chars {
                        line.push_str(word);
                    } else {
                        // Hard-break a very long token.
                        let mut chunk = String::new();
                        for ch in word.chars() {
                            chunk.push(ch);
                            if chunk.chars().count() >= max_chars {
                                out.push(std::mem::take(&mut chunk));
                            }
                        }
                        line = chunk;
                    }
                } else if line.chars().count() + 1 + word.chars().count() <= max_chars {
                    line.push(' ');
                    line.push_str(word);
                } else {
                    out.push(std::mem::take(&mut line));
                    if word.chars().count() <= max_chars {
                        line.push_str(word);
                    } else {
                        let mut chunk = String::new();
                        for ch in word.chars() {
                            chunk.push(ch);
                            if chunk.chars().count() >= max_chars {
                                out.push(std::mem::take(&mut chunk));
                            }
                        }
                        line = chunk;
                    }
                }
            }
            out.push(line);
        }
        out
    }

    /// Draws wrapped text; returns the y coordinate just below the last line.
    pub fn wrapped(&mut self, x: i32, y: i32, max_w: i32, s: &str, color: u32, scale: i32) -> i32 {
        let char_w = (6 * scale).max(1);
        let max_chars = (max_w / char_w).max(1) as usize;
        let lines = Self::wrap_text(s, max_chars);
        let line_h = 8 * scale + 2;
        let mut cy = y;
        for line in lines {
            self.text(x, cy, &line, color, scale);
            cy += line_h;
        }
        cy
    }

    /// Blits another canvas at integer scale with optional tint (colour, amount).
    pub fn blit(&mut self, src: &Canvas, dx: i32, dy: i32, scale: i32, tint_color: Option<(u32, f32)>) {
        if scale <= 0 {
            return;
        }
        for sy in 0..src.h {
            for sx in 0..src.w {
                let p = src.px[sy * src.w + sx];
                if alpha(p) == 0 {
                    continue;
                }
                let mut col = p;
                if let Some((tc, amt)) = tint_color {
                    let blended = mix(p, tc, amt);
                    col = (p & 0xFF00_0000) | (blended & 0x00FF_FFFF);
                }
                let px = dx + sx as i32 * scale;
                let py = dy + sy as i32 * scale;
                if scale == 1 {
                    self.blend(px, py, col);
                } else {
                    self.rect(px, py, scale, scale, col);
                }
            }
        }
    }

    /// Darkens every pixel toward a colour; alpha 0 leaves the image alone.
    pub fn overlay(&mut self, color: u32) {
        let a = alpha(color);
        if a == 0 {
            return;
        }
        if a == 255 {
            self.clear(color);
            return;
        }
        let tr = red(color) as u32;
        let tg = green(color) as u32;
        let tb = blue(color) as u32;
        let inv = 255 - a;
        for p in self.px.iter_mut() {
            let da = alpha(*p);
            if da == 0 {
                continue;
            }
            let r = (red(*p) * inv + tr * a) / 255;
            let g = (green(*p) * inv + tg * a) / 255;
            let b = (blue(*p) * inv + tb * a) / 255;
            *p = (da << 24) | (r << 16) | (g << 8) | b;
        }
    }

    /// Darkens the edges of the frame (for damage flashes and CRT focus).
    pub fn vignette(&mut self, color: u32, strength: f32) {
        if strength <= 0.0 {
            return;
        }
        let w = self.w as f32;
        let h = self.h as f32;
        let cx = w * 0.5;
        let cy = h * 0.5;
        let max_d = (cx * cx + cy * cy).sqrt();
        for y in 0..self.h {
            for x in 0..self.w {
                let dx = x as f32 - cx;
                let dy = y as f32 - cy;
                let d = (dx * dx + dy * dy).sqrt() / max_d;
                let t = ((d - 0.45) / 0.55).clamp(0.0, 1.0);
                let t = t * t * strength;
                if t > 0.004 {
                    let a = (t.clamp(0.0, 1.0) * 255.0) as u8;
                    self.blend(x as i32, y as i32, with_alpha(color, a));
                }
            }
        }
    }

    /// Horizontal CRT scanlines across the whole frame.
    pub fn scanlines(&mut self, color: u32, step: usize, offset: usize) {
        let mut y = offset;
        while y < self.h {
            self.hline(0, y as i32, self.w as i32, color);
            y += step.max(1);
        }
    }

    /// Converts to RGBA bytes for GPU upload.
    pub fn to_rgba_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.px.len() * 4);
        for p in &self.px {
            out.push(((p >> 16) & 0xFF) as u8);
            out.push(((p >> 8) & 0xFF) as u8);
            out.push((p & 0xFF) as u8);
            out.push(alpha(*p) as u8);
        }
        out
    }
}
