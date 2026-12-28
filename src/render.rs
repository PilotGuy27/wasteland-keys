//! Software 3D renderer for Wasteland Keys.
//!
//! Geometry is transformed by a real perspective camera, clipped against the
//! near plane and rasterised with a depth buffer, perspective-correct texture
//! mapping, per-vertex sun/lamp lighting, distance haze, ground decals, glowing
//! lamps, depth-tested billboards, bloom and a 1.5x supersampled downsample.
//! The result still lands in the 640x360 framebuffer so every UI screen and the
//! headless self-test remain pixel-identical to the game window.

use crate::canvas::{
    alpha, blue, green, mix, red, rgb, Canvas, SCREEN_H, SCREEN_W,
};
use crate::scene::{self, Scene, Tri, EYE_HEIGHT};
use crate::sprites::{SpriteDraw, Sprites};
use crate::world::World;

pub const FOV: f32 = 0.68; // legacy horizontal half-plane, kept for layout math
pub const FOG_COLOR: u32 = rgb(232, 154, 104);
/// Horizontal field of view (75 degrees), close to the modern Fallout games.
pub const FOV_H: f32 = 1.309;
/// How much of `CameraView::look_up` becomes real camera pitch.
pub const PITCH_SCALE: f32 = 0.42;

const RW: usize = 960;
const RH: usize = 540;
const SUN_AZ: f32 = -2.02;
const SUN_EL: f32 = 0.26;
const NEAR: f32 = 0.09;

#[derive(Clone, Copy, Debug)]
pub struct CameraView {
    pub x: f32,
    pub y: f32,
    pub yaw: f32,
    /// -0.65 (looking down) .. 0.65 (looking up)
    pub look_up: f32,
}

impl CameraView {
    pub fn new(x: f32, y: f32, yaw: f32, look_up: f32) -> Self {
        CameraView { x, y, yaw, look_up: look_up.clamp(-0.65, 0.65) }
    }
}

#[inline]
pub fn focal_px() -> f32 {
    (SCREEN_W as f32 * 0.5) / (FOV_H * 0.5).tan()
}

#[inline]
pub fn horizon_y(look_up: f32) -> f32 {
    let pitch = look_up.clamp(-0.65, 0.65) * PITCH_SCALE;
    SCREEN_H as f32 * 0.5 + focal_px() * pitch.tan()
}

#[derive(Clone, Copy)]
struct Basis {
    right: [f32; 3],
    up: [f32; 3],
    fwd: [f32; 3],
    eye: [f32; 3],
    focal: f32,
    cx: f32,
    cy: f32,
}

fn basis_for(cam: &CameraView, world: &World, rw: f32, rh: f32) -> Basis {
    let pitch = cam.look_up.clamp(-0.65, 0.65) * PITCH_SCALE;
    let (sp, cp) = pitch.sin_cos();
    let (sy, cy) = cam.yaw.sin_cos();
    let hf = [cy, sy, 0.0];
    let right = [-sy, cy, 0.0];
    let up0 = [0.0, 0.0, 1.0];
    let fwd = [hf[0] * cp + up0[0] * sp, hf[1] * cp + up0[1] * sp, up0[2] * cp + up0[2] * sp];
    let up = [up0[0] * cp - hf[0] * sp, up0[1] * cp - hf[1] * sp, up0[2] * cp - hf[2] * sp];
    let eye_z = scene::surface_z(world, cam.x, cam.y) + EYE_HEIGHT;
    Basis {
        right,
        up,
        fwd,
        eye: [cam.x, cam.y, eye_z],
        focal: focal_px() * (rw / SCREEN_W as f32),
        cx: rw * 0.5,
        cy: rh * 0.5,
    }
}

#[inline]
fn project_basis(b: &Basis, wx: f32, wy: f32, wz: f32) -> Option<(f32, f32, f32)> {
    let dx = wx - b.eye[0];
    let dy = wy - b.eye[1];
    let dz = wz - b.eye[2];
    let depth = dx * b.fwd[0] + dy * b.fwd[1] + dz * b.fwd[2];
    if depth <= 0.05 {
        return None;
    }
    let lateral = dx * b.right[0] + dy * b.right[1] + dz * b.right[2];
    let vertical = dx * b.up[0] + dy * b.up[1] + dz * b.up[2];
    Some((b.cx + b.focal * lateral / depth, b.cy - b.focal * vertical / depth, depth))
}

/// Projects a world point into the 640x360 UI coordinate space.
pub fn project_point(cam: &CameraView, world: &World, wx: f32, wy: f32) -> Option<(f32, f32)> {
    let wz = scene::surface_z(world, wx, wy);
    let b = basis_for(cam, world, SCREEN_W as f32, SCREEN_H as f32);
    project_basis(&b, wx, wy, wz).map(|(sx, _, depth)| (sx, depth))
}

/// Full 3D projection used for floating combat text, target brackets and glows.
pub fn project_world(cam: &CameraView, world: &World, wx: f32, wy: f32, wz: f32) -> Option<(f32, f32, f32)> {
    let b = basis_for(cam, world, SCREEN_W as f32, SCREEN_H as f32);
    project_basis(&b, wx, wy, wz)
}

#[inline]
fn wrap_pi(mut a: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    a = (a + std::f32::consts::PI).rem_euclid(tau) - std::f32::consts::PI;
    a
}

fn sky_gradient(e: f32) -> u32 {
    const STOPS: [(f32, u32); 7] = [
        (0.00, rgb(240, 158, 102)),
        (0.055, rgb(250, 182, 112)),
        (0.14, rgb(226, 118, 112)),
        (0.28, rgb(136, 74, 122)),
        (0.48, rgb(62, 48, 104)),
        (0.74, rgb(24, 32, 78)),
        (1.00, rgb(10, 18, 48)),
    ];
    if e <= STOPS[0].0 {
        return STOPS[0].1;
    }
    for w in STOPS.windows(2) {
        if e <= w[1].0 {
            let t = ((e - w[0].0) / (w[1].0 - w[0].0)).clamp(0.0, 1.0);
            return mix(w[0].1, w[1].1, t * t * (3.0 - 2.0 * t));
        }
    }
    STOPS[STOPS.len() - 1].1
}

/// Sunset sky for an azimuth and elevation (0 = horizon, 1 = overhead).
pub fn sky_color(az: f32, e: f32) -> u32 {
    let mut col = sky_gradient(e);
    // Layered stratus bands with two octaves of continuous wobble.
    if e > 0.025 && e < 0.60 {
        let u = az.cos();
        let v = az.sin();
        let wob = (u * 5.0 + v * 3.0).sin() * 0.9
            + (v * 7.0 - u * 2.0).sin() * 0.45
            + (u * 11.0 + v * 13.0).sin() * 0.2
            + (u * 19.0 - v * 17.0).sin() * 0.08;
        let s = (e * 27.0 + wob * 2.3 + 0.7).sin();
        let lift = ((e - 0.025) / 0.05).clamp(0.0, 1.0);
        let fade = ((0.60 - e) / 0.18).clamp(0.0, 1.0);
        let cov = ((s - 0.10) / 0.52).clamp(0.0, 1.0) * lift * fade;
        if cov > 0.01 {
            let warm = (1.0 - e / 0.48).clamp(0.0, 1.0);
            let cloud_col = mix(rgb(54, 40, 84), rgb(252, 146, 104), warm * 0.90);
            col = mix(col, cloud_col, cov * 0.62);
            if s > 0.62 && e < 0.17 {
                col = mix(col, rgb(255, 194, 130), (s - 0.62) * 0.9);
            }
        }
    }
    // Sun disc and warm haze.
    let daz = wrap_pi(az - SUN_AZ);
    let de = (e - SUN_EL) * 1.9;
    let d = (daz * daz + de * de).sqrt();
    if d < 0.44 {
        let glow = (0.15 / (d + 0.025)).min(0.86) * (1.0 - d / 0.44).max(0.0);
        col = mix(col, rgb(255, 202, 132), glow);
        if d < 0.060 {
            let t = (d / 0.060).clamp(0.0, 1.0);
            col = mix(rgb(255, 248, 218), col, t * t);
        }
    }
    col
}

struct Frame {
    w: usize,
    h: usize,
    col: Vec<u32>,
    z: Vec<f32>,
}

impl Frame {
    fn new(w: usize, h: usize) -> Self {
        Frame { w, h, col: vec![0xFF00_0000; w * h], z: vec![f32::INFINITY; w * h] }
    }
}

#[derive(Clone, Copy)]
struct CV {
    x: f32,
    y: f32,
    z: f32,
    u: f32,
    v: f32,
    r: f32,
    g: f32,
    b: f32,
}

impl CV {
    fn lerp(&self, o: &CV, t: f32) -> CV {
        CV {
            x: self.x + (o.x - self.x) * t,
            y: self.y + (o.y - self.y) * t,
            z: self.z + (o.z - self.z) * t,
            u: self.u + (o.u - self.u) * t,
            v: self.v + (o.v - self.v) * t,
            r: self.r + (o.r - self.r) * t,
            g: self.g + (o.g - self.g) * t,
            b: self.b + (o.b - self.b) * t,
        }
    }
}

#[derive(Clone, Copy)]
struct SV {
    x: f32,
    y: f32,
    iz: f32,
    uiz: f32,
    viz: f32,
    riz: f32,
    giz: f32,
    biz: f32,
}

fn to_view(b: &Basis, p: [f32; 3], uv: [f32; 2], c: [f32; 3]) -> CV {
    let dx = p[0] - b.eye[0];
    let dy = p[1] - b.eye[1];
    let dz = p[2] - b.eye[2];
    CV {
        x: dx * b.right[0] + dy * b.right[1] + dz * b.right[2],
        y: dx * b.up[0] + dy * b.up[1] + dz * b.up[2],
        z: dx * b.fwd[0] + dy * b.fwd[1] + dz * b.fwd[2],
        u: uv[0],
        v: uv[1],
        r: c[0],
        g: c[1],
        b: c[2],
    }
}

fn clip_near(poly: &[CV]) -> Vec<CV> {
    let mut out: Vec<CV> = Vec::with_capacity(5);
    for i in 0..poly.len() {
        let a = &poly[i];
        let b = &poly[(i + 1) % poly.len()];
        let ain = a.z >= NEAR;
        let bin = b.z >= NEAR;
        if ain {
            out.push(*a);
        }
        if ain != bin {
            let t = (NEAR - a.z) / (b.z - a.z);
            out.push(a.lerp(b, t));
        }
    }
    out
}

fn project_view(b: &Basis, v: &CV) -> SV {
    let iz = 1.0 / v.z;
    SV {
        x: b.cx + b.focal * v.x * iz,
        y: b.cy - b.focal * v.y * iz,
        iz,
        uiz: v.u * iz,
        viz: v.v * iz,
        riz: v.r * iz,
        giz: v.g * iz,
        biz: v.b * iz,
    }
}

#[inline]
fn edge(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
    (px - ax) * (by - ay) - (py - ay) * (bx - ax)
}

fn sample_tex(tex: &Canvas, u: f32, v: f32, cutout: bool) -> Option<[f32; 3]> {
    let tw = tex.w as f32;
    let th = tex.h as f32;
    let uu = u - u.floor();
    let vv = v - v.floor();
    if cutout {
        let x = ((uu * tw) as i32).clamp(0, tex.w as i32 - 1) as usize;
        let y = ((vv * th) as i32).clamp(0, tex.h as i32 - 1) as usize;
        let p = tex.px[y * tex.w + x];
        if alpha(p) < 128 {
            return None;
        }
        return Some([red(p) as f32 / 255.0, green(p) as f32 / 255.0, blue(p) as f32 / 255.0]);
    }
    let fx = uu * tw - 0.5;
    let fy = vv * th - 0.5;
    let x0 = fx.floor() as i32;
    let y0 = fy.floor() as i32;
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let xa = x0.rem_euclid(tex.w as i32) as usize;
    let xb = (x0 + 1).rem_euclid(tex.w as i32) as usize;
    let ya = y0.rem_euclid(tex.h as i32) as usize;
    let yb = (y0 + 1).rem_euclid(tex.h as i32) as usize;
    let p00 = tex.px[ya * tex.w + xa];
    let p10 = tex.px[ya * tex.w + xb];
    let p01 = tex.px[yb * tex.w + xa];
    let p11 = tex.px[yb * tex.w + xb];
    let r0 = red(p00) as f32 + (red(p10) as f32 - red(p00) as f32) * tx;
    let r1 = red(p01) as f32 + (red(p11) as f32 - red(p01) as f32) * tx;
    let g0 = green(p00) as f32 + (green(p10) as f32 - green(p00) as f32) * tx;
    let g1 = green(p01) as f32 + (green(p11) as f32 - green(p01) as f32) * tx;
    let b0 = blue(p00) as f32 + (blue(p10) as f32 - blue(p00) as f32) * tx;
    let b1 = blue(p01) as f32 + (blue(p11) as f32 - blue(p01) as f32) * tx;
    Some([
        (r0 + (r1 - r0) * ty) / 255.0,
        (g0 + (g1 - g0) * ty) / 255.0,
        (b0 + (b1 - b0) * ty) / 255.0,
    ])
}

fn draw_triangle(
    frame: &mut Frame,
    b: &Basis,
    scene: &Scene,
    tri: &Tri,
    time: f32,
    sun_sx: Option<f32>,
) {
    let pts = [
        to_view(b, tri.v[0].p, tri.v[0].uv, tri.v[0].c),
        to_view(b, tri.v[1].p, tri.v[1].uv, tri.v[1].c),
        to_view(b, tri.v[2].p, tri.v[2].uv, tri.v[2].c),
    ];
    let clipped = clip_near(&pts);
    if clipped.len() < 3 {
        return;
    }
    let tex = &scene.texs[tri.tex as usize];
    let fog_c = [red(FOG_COLOR) as f32 / 255.0, green(FOG_COLOR) as f32 / 255.0, blue(FOG_COLOR) as f32 / 255.0];
    for k in 1..clipped.len() - 1 {
        let a = project_view(b, &clipped[0]);
        let mut bb = project_view(b, &clipped[k]);
        let mut cc = project_view(b, &clipped[k + 1]);
        let area = (bb.x - a.x) * (cc.y - a.y) - (bb.y - a.y) * (cc.x - a.x);
        if area.abs() < 1e-4 {
            continue;
        }
        if area < 0.0 {
            std::mem::swap(&mut bb, &mut cc);
        }
        let area = area.abs();
        let min_x = a.x.min(bb.x).min(cc.x).floor().max(0.0) as i32;
        let max_x = a.x.max(bb.x).max(cc.x).ceil().min((frame.w - 1) as f32) as i32;
        let min_y = a.y.min(bb.y).min(cc.y).floor().max(0.0) as i32;
        let max_y = a.y.max(bb.y).max(cc.y).ceil().min((frame.h - 1) as f32) as i32;
        if min_x > max_x || min_y > max_y {
            continue;
        }
        let inv_area = 1.0 / area;
        let w = frame.w;
        for py in min_y..=max_y {
            let fy = py as f32 + 0.5;
            let row = py as usize * w;
            for px in min_x..=max_x {
                let fx = px as f32 + 0.5;
                let w0 = edge(bb.x, bb.y, cc.x, cc.y, fx, fy) * inv_area;
                if w0 < -1e-4 {
                    continue;
                }
                let w1 = edge(cc.x, cc.y, a.x, a.y, fx, fy) * inv_area;
                if w1 < -1e-4 {
                    continue;
                }
                let w2 = edge(a.x, a.y, bb.x, bb.y, fx, fy) * inv_area;
                if w2 < -1e-4 {
                    continue;
                }
                let iz = w0 * a.iz + w1 * bb.iz + w2 * cc.iz;
                if iz <= 1e-6 {
                    continue;
                }
                let depth = 1.0 / iz;
                let idx = row + px as usize;
                if depth >= frame.z[idx] {
                    continue;
                }
                let mut u = (w0 * a.uiz + w1 * bb.uiz + w2 * cc.uiz) * depth;
                let mut v = (w0 * a.viz + w1 * bb.viz + w2 * cc.viz) * depth;
                let r = (w0 * a.riz + w1 * bb.riz + w2 * cc.riz) * depth;
                let g = (w0 * a.giz + w1 * bb.giz + w2 * cc.giz) * depth;
                let bl = (w0 * a.biz + w1 * bb.biz + w2 * cc.biz) * depth;
                if tri.anim == 1 {
                    u += time * 0.020;
                    v += time * 0.011;
                }
                let tcol = match sample_tex(tex, u, v, tri.cutout) {
                    Some(c) => c,
                    None => continue,
                };
                let mut cr = tcol[0] * r;
                let mut cg = tcol[1] * g;
                let mut cb = tcol[2] * bl;
                if tri.anim == 1 {
                    // Warm sun path glittering across the moving swell.
                    if let Some(sx) = sun_sx {
                        let dx = (px as f32 - sx) / (frame.w as f32 * 0.17);
                        let shimmer = ((u * 37.0 + v * 53.0 + time * 2.6).sin() * 0.5 + 0.5).powf(3.0);
                        let glint = (-dx * dx * 2.4).exp() * (0.28 + 0.72 * shimmer);
                        cr += glint * 0.82;
                        cg += glint * 0.52;
                        cb += glint * 0.26;
                    }
                }
                let mut fog = (1.0 - (-(depth - 8.0).max(0.0) * 0.026).exp()).clamp(0.0, 0.86);
                fog *= 1.0 - tri.emissive * 0.86;
                cr = cr + (fog_c[0] - cr) * fog;
                cg = cg + (fog_c[1] - cg) * fog;
                cb = cb + (fog_c[2] - cb) * fog;
                frame.col[idx] = rgb(
                    (cr.clamp(0.0, 1.0) * 255.0) as u8,
                    (cg.clamp(0.0, 1.0) * 255.0) as u8,
                    (cb.clamp(0.0, 1.0) * 255.0) as u8,
                );
                frame.z[idx] = depth;
            }
        }
    }
}

fn fill_sky(frame: &mut Frame, b: &Basis, time: f32) {
    let sw = RW / 2;
    let sh = RH / 2;
    let sb = Basis { focal: b.focal * 0.5, cx: sw as f32 * 0.5, cy: sh as f32 * 0.5, ..*b };
    let mut small = vec![0u32; sw * sh];
    for y in 0..sh {
        let ndc_y = (sb.cy - (y as f32 + 0.5)) / sb.focal;
        for x in 0..sw {
            let ndc_x = (x as f32 + 0.5 - sb.cx) / sb.focal;
            let rx = sb.fwd[0] + sb.right[0] * ndc_x + sb.up[0] * ndc_y;
            let ry = sb.fwd[1] + sb.right[1] * ndc_x + sb.up[1] * ndc_y;
            let rz = sb.fwd[2] + sb.right[2] * ndc_x + sb.up[2] * ndc_y;
            let l = (rx * rx + ry * ry + rz * rz).sqrt().max(1e-6);
            let ez = (rz / l).clamp(-1.0, 1.0);
            let col = if ez >= 0.0 {
                let az = ry.atan2(rx);
                let e = ez.asin();
                let mut c = sky_color(az, e);
                // Warm haze right on the horizon.
                let haze = (1.0 - e / 0.10).clamp(0.0, 1.0);
                c = mix(c, FOG_COLOR, haze * 0.38);
                c
            } else {
                let t = (-ez * 5.0).clamp(0.0, 1.0);
                mix(rgb(24, 52, 58), rgb(12, 34, 42), t)
            };
            small[y * sw + x] = col;
        }
    }
    let _ = time;
    for y in 0..frame.h {
        let sy = (y / 2).min(sh - 1);
        let row = y * frame.w;
        for x in 0..frame.w {
            let sx = (x / 2).min(sw - 1);
            frame.col[row + x] = small[sy * sw + sx];
        }
    }
}

fn draw_shadow_decals(frame: &mut Frame, b: &Basis, scene: &Scene) {
    let tex = &scene.texs[scene.shadow_tex as usize];
    let mut list: Vec<(f32, usize)> = scene
        .shadows
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let dx = s.x - b.eye[0];
            let dy = s.y - b.eye[1];
            let depth = dx * b.fwd[0] + dy * b.fwd[1];
            if depth > 0.3 && depth < 55.0 {
                Some((depth, i))
            } else {
                None
            }
        })
        .collect();
    list.sort_by(|a, c| c.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    for (_, si) in list {
        let s = scene.shadows[si];
        let corners = [
            [s.x - s.rx, s.y - s.ry, s.z],
            [s.x + s.rx, s.y - s.ry, s.z],
            [s.x + s.rx, s.y + s.ry, s.z],
            [s.x - s.rx, s.y + s.ry, s.z],
        ];
        let uvs = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let mut poly: Vec<CV> = Vec::with_capacity(4);
        for i in 0..4 {
            poly.push(to_view(b, corners[i], uvs[i], [1.0, 1.0, 1.0]));
        }
        let clipped = clip_near(&poly);
        if clipped.len() < 3 {
            continue;
        }
        for k in 1..clipped.len() - 1 {
            let a = project_view(b, &clipped[0]);
            let mut bb = project_view(b, &clipped[k]);
            let mut cc = project_view(b, &clipped[k + 1]);
            let mut area = (bb.x - a.x) * (cc.y - a.y) - (bb.y - a.y) * (cc.x - a.x);
            if area.abs() < 1e-4 {
                continue;
            }
            if area < 0.0 {
                std::mem::swap(&mut bb, &mut cc);
                area = -area;
            }
            let inv_area = 1.0 / area;
            let min_x = a.x.min(bb.x).min(cc.x).floor().max(0.0) as i32;
            let max_x = a.x.max(bb.x).max(cc.x).ceil().min((frame.w - 1) as f32) as i32;
            let min_y = a.y.min(bb.y).min(cc.y).floor().max(0.0) as i32;
            let max_y = a.y.max(bb.y).max(cc.y).ceil().min((frame.h - 1) as f32) as i32;
            for py in min_y..=max_y {
                let fy = py as f32 + 0.5;
                for px in min_x..=max_x {
                    let fx = px as f32 + 0.5;
                    let w0 = edge(bb.x, bb.y, cc.x, cc.y, fx, fy) * inv_area;
                    if w0 < 0.0 {
                        continue;
                    }
                    let w1 = edge(cc.x, cc.y, a.x, a.y, fx, fy) * inv_area;
                    if w1 < 0.0 {
                        continue;
                    }
                    let w2 = 1.0 - w0 - w1;
                    if w2 < 0.0 {
                        continue;
                    }
                    let iz = w0 * a.iz + w1 * bb.iz + w2 * cc.iz;
                    if iz <= 1e-6 {
                        continue;
                    }
                    let depth = 1.0 / iz;
                    let idx = py as usize * frame.w + px as usize;
                    if depth >= frame.z[idx] + 0.03 {
                        continue;
                    }
                    let u = (w0 * a.uiz + w1 * bb.uiz + w2 * cc.uiz) * depth;
                    let v = (w0 * a.viz + w1 * bb.viz + w2 * cc.viz) * depth;
                    let t = match sample_tex(tex, u, v, false) {
                        Some(c) => c,
                        None => continue,
                    };
                    let a_mul = t[0] * s.strength;
                    if a_mul <= 0.004 {
                        continue;
                    }
                    frame.col[idx] = blend_col(frame.col[idx], rgb(5, 10, 14), a_mul);
                }
            }
        }
    }
}

#[inline]
fn blend_col(dst: u32, src: u32, a: f32) -> u32 {
    let a = a.clamp(0.0, 1.0);
    let inv = 1.0 - a;
    rgb(
        (red(src) as f32 * a + red(dst) as f32 * inv) as u8,
        (green(src) as f32 * a + green(dst) as f32 * inv) as u8,
        (blue(src) as f32 * a + blue(dst) as f32 * inv) as u8,
    )
}

#[inline]
fn add_col(dst: u32, r: f32, g: f32, b: f32) -> u32 {
    rgb(
        (red(dst) as f32 + r * 255.0).clamp(0.0, 255.0) as u8,
        (green(dst) as f32 + g * 255.0).clamp(0.0, 255.0) as u8,
        (blue(dst) as f32 + b * 255.0).clamp(0.0, 255.0) as u8,
    )
}

fn draw_glows(frame: &mut Frame, b: &Basis, scene: &Scene) {
    for gl in &scene.glows {
        let (sx, sy, depth) = match project_basis(b, gl.x, gl.y, gl.z) {
            Some(v) => v,
            None => continue,
        };
        if depth < 0.25 || depth > 90.0 {
            continue;
        }
        let rp = gl.radius * b.focal / depth;
        if rp < 1.0 {
            continue;
        }
        let x0 = (sx - rp).floor().max(0.0) as i32;
        let x1 = (sx + rp).ceil().min((frame.w - 1) as f32) as i32;
        let y0 = (sy - rp).floor().max(0.0) as i32;
        let y1 = (sy + rp).ceil().min((frame.h - 1) as f32) as i32;
        if x0 > x1 || y0 > y1 {
            continue;
        }
        let cr = red(gl.color) as f32 / 255.0;
        let cg = green(gl.color) as f32 / 255.0;
        let cb = blue(gl.color) as f32 / 255.0;
        let fog = (1.0 - (-(depth - 10.0).max(0.0) * 0.02).exp()).clamp(0.0, 0.7);
        for py in y0..=y1 {
            let dy = (py as f32 + 0.5 - sy) / rp;
            for px in x0..=x1 {
                let dx = (px as f32 + 0.5 - sx) / rp;
                let d2 = dx * dx + dy * dy;
                if d2 >= 1.0 {
                    continue;
                }
                let idx = py as usize * frame.w + px as usize;
                if frame.z[idx] + 0.35 < depth {
                    continue;
                }
                let k = (1.0 - d2).powf(2.2) * gl.strength * (1.0 - fog);
                if k > 0.003 {
                    frame.col[idx] = add_col(frame.col[idx], cr * k, cg * k, cb * k);
                }
            }
        }
    }
}

fn draw_sprites(frame: &mut Frame, b: &Basis, world: &World, sprites: &Sprites, draws: &[SpriteDraw]) {
    let mut order: Vec<(usize, f32)> = Vec::with_capacity(draws.len());
    for (i, s) in draws.iter().enumerate() {
        let dx = s.x - b.eye[0];
        let dy = s.y - b.eye[1];
        let depth = dx * b.fwd[0] + dy * b.fwd[1];
        if depth > 0.2 {
            order.push((i, depth));
        }
    }
    order.sort_by(|a, c| c.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let fc = [red(FOG_COLOR) as f32 / 255.0, green(FOG_COLOR) as f32 / 255.0, blue(FOG_COLOR) as f32 / 255.0];
    for (si, _) in order {
        let s = &draws[si];
        let art = sprites.get(s.spr);
        let ground = scene::surface_z(world, s.x, s.y) + s.z;
        let (sx, sy_b, depth) = match project_basis(b, s.x, s.y, ground) {
            Some(v) => v,
            None => continue,
        };
        let (_, sy_t, _) = match project_basis(b, s.x, s.y, ground + s.h) {
            Some(v) => v,
            None => continue,
        };
        let hp = sy_b - sy_t;
        if hp <= 0.5 {
            continue;
        }
        let wp = s.w * b.focal / depth;
        if wp <= 0.5 {
            continue;
        }
        let left = sx - wp * 0.5;
        let x0 = left.floor().max(0.0) as i32;
        let x1 = (left + wp).ceil().min((frame.w - 1) as f32) as i32;
        let y0 = sy_t.floor().max(0.0) as i32;
        let y1 = sy_b.ceil().min((frame.h - 1) as f32) as i32;
        if x0 > x1 || y0 > y1 {
            continue;
        }
        // Ground contact shadow, depth-tested against the scene.
        let sh_rx = (wp * 0.38).max(2.0);
        let sh_ry = (sh_rx * 0.30).max(1.0);
        let scx = sx;
        let scy = sy_b - 1.0;
        for py in (scy - sh_ry).floor().max(0.0) as i32..=(scy + sh_ry).ceil().min((frame.h - 1) as f32) as i32 {
            for px in (scx - sh_rx).floor().max(0.0) as i32..=(scx + sh_rx).ceil().min((frame.w - 1) as f32) as i32 {
                let dx = (px as f32 + 0.5 - scx) / sh_rx;
                let dy = (py as f32 + 0.5 - scy) / sh_ry;
                let d2 = dx * dx + dy * dy;
                if d2 < 1.0 {
                    let idx = py as usize * frame.w + px as usize;
                    if depth < frame.z[idx] + 0.35 {
                        let a = (1.0 - d2).powf(1.6) * 0.46 * s.alpha;
                        frame.col[idx] = blend_col(frame.col[idx], rgb(5, 9, 12), a);
                    }
                }
            }
        }
        let aw = art.w as f32;
        let ah = art.h as f32;
        let fog = (1.0 - (-(depth - 8.0).max(0.0) * 0.026).exp()).clamp(0.0, 0.84);
        let light = [1.02, 0.93, 0.82];
        let lamp = lamp_warmth(s.x, s.y, ground + s.h * 0.5);
        for px in x0..=x1 {
            let u = (((px as f32 + 0.5 - left) / wp) * aw) as i32;
            if u < 0 || u >= art.w as i32 {
                continue;
            }
            for py in y0..=y1 {
                let v = (((py as f32 + 0.5 - sy_t) / hp) * ah) as i32;
                if v < 0 || v >= art.h as i32 {
                    continue;
                }
                let idx = py as usize * frame.w + px as usize;
                if depth >= frame.z[idx] + 0.25 {
                    continue;
                }
                let p = art.px[v as usize * art.w + u as usize];
                let a = alpha(p) as f32 / 255.0;
                if a <= 0.01 {
                    continue;
                }
                let mut r = red(p) as f32 / 255.0 * light[0];
                let mut g = green(p) as f32 / 255.0 * light[1];
                let mut bl = blue(p) as f32 / 255.0 * light[2];
                if s.flash > 0.001 {
                    let f = s.flash.clamp(0.0, 1.0) * 0.72;
                    r += (1.0 - r) * f;
                    g += (0.95 - g) * f;
                    bl += (0.82 - bl) * f;
                }
                r += lamp * 0.26;
                g += lamp * 0.15;
                bl += lamp * 0.06;
                r += (fc[0] - r) * fog;
                g += (fc[1] - g) * fog;
                bl += (fc[2] - bl) * fog;
                let src = rgb(
                    (r.clamp(0.0, 1.0) * 255.0) as u8,
                    (g.clamp(0.0, 1.0) * 255.0) as u8,
                    (bl.clamp(0.0, 1.0) * 255.0) as u8,
                );
                frame.col[idx] = blend_col(frame.col[idx], src, a * s.alpha);
            }
        }
    }
}

fn lamp_warmth(x: f32, y: f32, z: f32) -> f32 {
    let sites = [(11.0f32, 33.5f32), (24.5, 30.5), (38.5, 13.0), (10.5, 41.0)];
    let mut k: f32 = 0.0;
    for (sx, sy) in sites {
        let dx = x - sx;
        let dy = y - sy;
        let d = (dx * dx + dy * dy + (z - 1.8).powi(2)).sqrt();
        if d < 7.0 {
            let t = 1.0 - d / 7.0;
            k = k.max(t * t);
        }
    }
    k
}

fn bloom(frame: &mut Frame) {
    let bw = frame.w / 4;
    let bh = frame.h / 4;
    if bw == 0 || bh == 0 {
        return;
    }
    let mut bright = vec![[0.0f32; 3]; bw * bh];
    let mut tmp = vec![[0.0f32; 3]; bw * bh];
    for by in 0..bh {
        for bx in 0..bw {
            let mut acc = [0.0f32; 3];
            for oy in 0..4 {
                for ox in 0..4 {
                    let p = frame.col[(by * 4 + oy) * frame.w + bx * 4 + ox];
                    let r = red(p) as f32 / 255.0;
                    let g = green(p) as f32 / 255.0;
                    let b = blue(p) as f32 / 255.0;
                    let m = r.max(g).max(b);
                    if m > 0.72 {
                        let k = (m - 0.72) / 0.28;
                        acc[0] += r * k;
                        acc[1] += g * k;
                        acc[2] += b * k;
                    }
                }
            }
            bright[by * bw + bx] = [acc[0] / 16.0, acc[1] / 16.0, acc[2] / 16.0];
        }
    }
    for _ in 0..2 {
        for y in 0..bh {
            for x in 0..bw {
                let mut acc = [0.0f32; 3];
                for k in -3i32..=3 {
                    let xx = (x as i32 + k).clamp(0, bw as i32 - 1) as usize;
                    let s = bright[y * bw + xx];
                    acc[0] += s[0];
                    acc[1] += s[1];
                    acc[2] += s[2];
                }
                tmp[y * bw + x] = [acc[0] / 7.0, acc[1] / 7.0, acc[2] / 7.0];
            }
        }
        for y in 0..bh {
            for x in 0..bw {
                let mut acc = [0.0f32; 3];
                for k in -3i32..=3 {
                    let yy = (y as i32 + k).clamp(0, bh as i32 - 1) as usize;
                    let s = tmp[yy * bw + x];
                    acc[0] += s[0];
                    acc[1] += s[1];
                    acc[2] += s[2];
                }
                bright[y * bw + x] = [acc[0] / 7.0, acc[1] / 7.0, acc[2] / 7.0];
            }
        }
    }
    for y in 0..frame.h {
        let by = (y / 4).min(bh - 1);
        for x in 0..frame.w {
            let bx = (x / 4).min(bw - 1);
            let s = bright[by * bw + bx];
            let idx = y * frame.w + x;
            frame.col[idx] = add_col(frame.col[idx], s[0] * 0.62, s[1] * 0.54, s[2] * 0.44);
        }
    }
}

#[inline]
fn bilinear_px(frame: &Frame, x: f32, y: f32) -> [f32; 3] {
    let x = x.clamp(0.0, (frame.w - 1) as f32);
    let y = y.clamp(0.0, (frame.h - 1) as f32);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(frame.w - 1);
    let y1 = (y0 + 1).min(frame.h - 1);
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let p00 = frame.col[y0 * frame.w + x0];
    let p10 = frame.col[y0 * frame.w + x1];
    let p01 = frame.col[y1 * frame.w + x0];
    let p11 = frame.col[y1 * frame.w + x1];
    let r0 = red(p00) as f32 + (red(p10) as f32 - red(p00) as f32) * tx;
    let r1 = red(p01) as f32 + (red(p11) as f32 - red(p01) as f32) * tx;
    let g0 = green(p00) as f32 + (green(p10) as f32 - green(p00) as f32) * tx;
    let g1 = green(p01) as f32 + (green(p11) as f32 - green(p01) as f32) * tx;
    let b0 = blue(p00) as f32 + (blue(p10) as f32 - blue(p00) as f32) * tx;
    let b1 = blue(p01) as f32 + (blue(p11) as f32 - blue(p01) as f32) * tx;
    [
        (r0 + (r1 - r0) * ty) / 255.0,
        (g0 + (g1 - g0) * ty) / 255.0,
        (b0 + (b1 - b0) * ty) / 255.0,
    ]
}

fn downsample_grade(frame: &Frame, canvas: &mut Canvas) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    if canvas.w != w || canvas.h != h || canvas.px.len() != w * h {
        *canvas = Canvas::new(w, h);
    }
    let sx = frame.w as f32 / w as f32;
    let sy = frame.h as f32 / h as f32;
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let maxd = (cx * cx + cy * cy).sqrt();
    for y in 0..h {
        for x in 0..w {
            let fx = (x as f32 + 0.5) * sx - 0.5;
            let fy = (y as f32 + 0.5) * sy - 0.5;
            let mut acc = [0.0f32; 3];
            for (ox, oy) in [(-0.375f32, -0.375f32), (0.375, -0.375), (-0.375, 0.375), (0.375, 0.375)] {
                let s = bilinear_px(frame, fx + ox * sx, fy + oy * sy);
                acc[0] += s[0];
                acc[1] += s[1];
                acc[2] += s[2];
            }
            let mut r = acc[0] * 0.25;
            let mut g = acc[1] * 0.25;
            let mut b = acc[2] * 0.25;
            let luma = r * 0.2126 + g * 0.7152 + b * 0.0722;
            let contrast = 1.075;
            r = (r - 0.5) * contrast + 0.5;
            g = (g - 0.5) * contrast + 0.5;
            b = (b - 0.5) * contrast + 0.5;
            let warm = (luma * 1.2).clamp(0.0, 1.0);
            let cool = 1.0 - warm;
            r += warm * 0.035 - cool * 0.020;
            g += warm * 0.012 + cool * 0.006;
            b -= warm * 0.028 - cool * 0.028;
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            let d = (dx * dx + dy * dy).sqrt() / maxd;
            let vig = 1.0 - 0.14 * (d * d);
            r *= vig;
            g *= vig;
            b *= vig;
            canvas.px[y * w + x] = rgb(
                (r.clamp(0.0, 1.0) * 255.0) as u8,
                (g.clamp(0.0, 1.0) * 255.0) as u8,
                (b.clamp(0.0, 1.0) * 255.0) as u8,
            );
        }
    }
}

/// Renders the full 3D view into `canvas`.
pub fn render_scene(
    canvas: &mut Canvas,
    world: &World,
    scene: &Scene,
    sprites: &Sprites,
    cam: &CameraView,
    statics: &[SpriteDraw],
    time: f32,
) {
    let b = basis_for(cam, world, RW as f32, RH as f32);
    let mut frame = Frame::new(RW, RH);
    fill_sky(&mut frame, &b, time);
    let sun = scene::sun_vector();
    let sun_view = to_view(
        &b,
        [b.eye[0] + sun[0] * 100.0, b.eye[1] + sun[1] * 100.0, b.eye[2] + sun[2] * 100.0],
        [0.0, 0.0],
        [1.0, 1.0, 1.0],
    );
    let sun_sx = if sun_view.z > 0.5 { Some(b.cx + b.focal * sun_view.x / sun_view.z) } else { None };
    for tri in &scene.tris {
        draw_triangle(&mut frame, &b, scene, tri, time, sun_sx);
    }
    draw_shadow_decals(&mut frame, &b, scene);
    draw_sprites(&mut frame, &b, world, sprites, statics);
    draw_glows(&mut frame, &b, scene);
    bloom(&mut frame);
    downsample_grade(&frame, canvas);
}
