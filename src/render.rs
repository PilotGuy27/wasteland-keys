//! Software first-person renderer: textured DDA walls, cast floors and
//! ceilings, an animated procedural sunset sky, z-buffered billboards and fog.

use crate::canvas::{mix, rgb, shade, with_alpha, Canvas, SCREEN_H, SCREEN_W};
use crate::sprites::{SpriteDraw, Sprites};
use crate::textures::{
    Textures, FLOOR_METAL, FLOOR_TILE, FLOOR_WATER, TEX,
};
use crate::world::World;

pub const FOV: f32 = 0.68;
pub const FOG_COLOR: u32 = rgb(238, 160, 106);
const SUN_AZ: f32 = -2.02;
const SUN_EL: f32 = 0.115;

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
pub fn horizon_y(look_up: f32) -> f32 {
    SCREEN_H as f32 * 0.5 + look_up.clamp(-0.65, 0.65) * 100.0
}

#[inline]
fn direction(yaw: f32) -> (f32, f32) {
    (yaw.cos(), yaw.sin())
}

#[inline]
fn plane_vec(yaw: f32) -> (f32, f32) {
    // Camera right is (-sin, cos) in this y-down tile space.
    (-yaw.sin() * FOV, yaw.cos() * FOV)
}

#[inline]
fn wrap_pi(mut a: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    a = (a + std::f32::consts::PI).rem_euclid(tau) - std::f32::consts::PI;
    a
}

fn sky_gradient(e: f32) -> u32 {
    const STOPS: [(f32, u32); 6] = [
        (0.00, rgb(238, 160, 106)),
        (0.08, rgb(252, 186, 112)),
        (0.20, rgb(212, 104, 114)),
        (0.42, rgb(92, 62, 118)),
        (0.72, rgb(24, 32, 74)),
        (1.00, rgb(12, 18, 46)),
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
    // Layered stratus clouds; continuous across the azimuth wrap.
    if e > 0.03 && e < 0.52 {
        let u = az.cos();
        let v = az.sin();
        let wob = (u * 5.0 + v * 3.0).sin() * 0.9
            + (v * 7.0 - u * 2.0).sin() * 0.45
            + (u * 11.0 + v * 13.0).sin() * 0.2;
        let s = (e * 31.0 + wob * 2.1 + 0.7).sin();
        let lift = ((e - 0.03) / 0.06).clamp(0.0, 1.0);
        let fade = ((0.52 - e) / 0.16).clamp(0.0, 1.0);
        let cov = ((s - 0.16) / 0.55).clamp(0.0, 1.0) * lift * fade;
        if cov > 0.01 {
            let warm = (1.0 - e / 0.44).clamp(0.0, 1.0);
            let cloud_col = mix(rgb(58, 44, 86), rgb(252, 148, 102), warm * 0.85);
            col = mix(col, cloud_col, cov * 0.58);
        }
    }
    // Sun disc and warm haze.
    let daz = wrap_pi(az - SUN_AZ);
    let de = (e - SUN_EL) * 1.9;
    let d = (daz * daz + de * de).sqrt();
    if d < 0.36 {
        let glow = (0.12 / (d + 0.03)).min(0.78) * (1.0 - d / 0.36).max(0.0);
        col = mix(col, rgb(255, 206, 132), glow);
        if d < 0.058 {
            let t = (d / 0.058).clamp(0.0, 1.0);
            col = mix(rgb(255, 247, 216), col, t * t);
        }
    }
    col
}

/// Projects a world point into screen space. Returns (screen_x, depth) when in front.
pub fn project_point(cam: &CameraView, wx: f32, wy: f32) -> Option<(f32, f32)> {
    let (dx, dy) = direction(cam.yaw);
    let (px, py) = plane_vec(cam.yaw);
    let det = px * dy - dx * py;
    if det.abs() < 1e-6 {
        return None;
    }
    let inv = 1.0 / det;
    let rx = wx - cam.x;
    let ry = wy - cam.y;
    let tx = inv * (dy * rx - dx * ry);
    let ty = inv * (-py * rx + px * ry);
    if ty <= 0.06 {
        return None;
    }
    let sx = SCREEN_W as f32 * 0.5 * (1.0 + tx / ty);
    Some((sx, ty))
}

/// Renders the full 3D view into `canvas`. `statics` supplies non-dynamic billboards.
pub fn render_scene(
    canvas: &mut Canvas,
    world: &World,
    tex: &Textures,
    sprites: &Sprites,
    cam: &CameraView,
    statics: &[SpriteDraw],
    time: f32,
) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    if canvas.w != w || canvas.h != h || canvas.px.len() != w * h {
        *canvas = Canvas::new(w, h);
    }
    let wf = w as f32;
    let hf = h as f32;
    let horizon = horizon_y(cam.look_up);
    let horizon_i = (horizon.round() as i32).clamp(1, h as i32 - 1) as usize;
    let (dx, dy) = direction(cam.yaw);
    let (px, py) = plane_vec(cam.yaw);

    // Precompute one ray per column.
    let mut rays_x = vec![0.0f32; w];
    let mut rays_y = vec![0.0f32; w];
    let mut angles = vec![0.0f32; w];
    for x in 0..w {
        let cam_x = 2.0 * (x as f32 + 0.5) / wf - 1.0;
        rays_x[x] = dx + px * cam_x;
        rays_y[x] = dy + py * cam_x;
        angles[x] = cam.yaw + (cam_x * FOV).atan();
    }

    // ------------------------------------------------------------ base pass
    // Rows above the horizon: ceiling planes for interior tiles, otherwise sky.
    for y in 0..horizon_i {
        let q = (horizon - (y as f32 + 0.5)).max(0.75);
        let dist = 0.5 * hf / q;
        let elev = (q / hf).clamp(0.0, 1.0);
        let fog = ((dist - 4.0) / 26.0).clamp(0.0, 1.0);
        let row = y * w;
        for x in 0..w {
            let wx = cam.x + rays_x[x] * dist;
            let wy = cam.y + rays_y[x] * dist;
            let cx = wx.floor() as i32;
            let cy = wy.floor() as i32;
            let mut done = false;
            if let Some(i) = crate::world::cell_index(cx, cy) {
                let f = world.floors[i];
                if f == FLOOR_TILE || f == FLOOR_METAL {
                    let ct = tex.ceiling(f == FLOOR_METAL);
                    let tx = ((wx * TEX as f32) as i32) & 63;
                    let ty = ((wy * TEX as f32) as i32) & 63;
                    let c = ct.px[ty as usize * TEX + tx as usize] & 0x00FF_FFFF;
                    let lit = shade(0xFF00_0000 | c, 0.86);
                    let col = mix(lit, FOG_COLOR, fog * 0.8);
                    canvas.px[row + x] = 0xFF00_0000 | (col & 0x00FF_FFFF);
                    done = true;
                }
            }
            if !done {
                let base = sky_color(angles[x], elev);
                // Bring the local horizon toward the fog colour so far water blends in.
                let col = mix(base, FOG_COLOR, fog * 0.55 * (1.0 - elev).clamp(0.0, 1.0));
                canvas.px[row + x] = 0xFF00_0000 | (col & 0x00FF_FFFF);
            }
        }
    }
    // Rows below the horizon: cast floor.
    for y in horizon_i..h {
        let p = ((y as f32 + 0.5) - horizon).max(0.75);
        let dist = 0.5 * hf / p;
        let fog = ((dist - 3.0) / 24.0).clamp(0.0, 1.0);
        let light = (1.04 - dist * 0.02).clamp(0.64, 1.0);
        let row = y * w;
        let water_tex = tex.floor(FLOOR_WATER);
        for x in 0..w {
            let wx = cam.x + rays_x[x] * dist;
            let wy = cam.y + rays_y[x] * dist;
            let cx = wx.floor() as i32;
            let cy = wy.floor() as i32;
            let mut col;
            match crate::world::cell_index(cx, cy) {
                Some(i) if world.floors[i] != FLOOR_WATER => {
                    let f = world.floors[i];
                    let ft = tex.floor(f);
                    let tx = (((wx * TEX as f32) as i32) & 63) as usize;
                    let ty = (((wy * TEX as f32) as i32) & 63) as usize;
                    let c = ft.px[ty * TEX + tx] & 0x00FF_FFFF;
                    col = shade(0xFF00_0000 | c, light);
                }
                _ => {
                    // Animated sea. The texture is gently scrolled and warped so
                    // the swell moves even while the player stands still.
                    let u = wx * 36.0 + time * 3.2 + (wy * 5.0 + time * 0.6).sin() * 2.2;
                    let v = wy * 36.0 + time * 2.0 + (wx * 4.0 - time * 0.5).sin() * 1.8;
                    let tx = (u as i32) & 63;
                    let ty = (v as i32) & 63;
                    let c = water_tex.px[ty as usize * TEX + tx as usize] & 0x00FF_FFFF;
                    col = shade(0xFF00_0000 | c, light.min(0.94));
                }
            }
            col = mix(col, FOG_COLOR, fog);
            canvas.px[row + x] = 0xFF00_0000 | (col & 0x00FF_FFFF);
        }
    }

    // ------------------------------------------------------------ wall pass
    let mut zbuf = vec![f32::INFINITY; w];
    for x in 0..w {
        let ray_x = rays_x[x];
        let ray_y = rays_y[x];
        let mut map_x = cam.x.floor() as i32;
        let mut map_y = cam.y.floor() as i32;
        let delta_x = if ray_x.abs() < 1e-6 { 1e30 } else { (1.0 / ray_x).abs() };
        let delta_y = if ray_y.abs() < 1e-6 { 1e30 } else { (1.0 / ray_y).abs() };
        let step_x: i32;
        let mut side_dist_x: f32;
        if ray_x < 0.0 {
            step_x = -1;
            side_dist_x = (cam.x - map_x as f32) * delta_x;
        } else {
            step_x = 1;
            side_dist_x = (map_x as f32 + 1.0 - cam.x) * delta_x;
        }
        let step_y: i32;
        let mut side_dist_y: f32;
        if ray_y < 0.0 {
            step_y = -1;
            side_dist_y = (cam.y - map_y as f32) * delta_y;
        } else {
            step_y = 1;
            side_dist_y = (map_y as f32 + 1.0 - cam.y) * delta_y;
        }
        let mut hit = false;
        let mut side = 0i32;
        let mut wall_id = 0u8;
        let mut steps = 0;
        while steps < 128 {
            if side_dist_x < side_dist_y {
                side_dist_x += delta_x;
                map_x += step_x;
                side = 0;
            } else {
                side_dist_y += delta_y;
                map_y += step_y;
                side = 1;
            }
            if map_x < -2 || map_y < -2 || map_x > crate::world::MAP_W as i32 + 2 || map_y > crate::world::MAP_H as i32 + 2 {
                break;
            }
            let wid = world.wall_at(map_x, map_y);
            if wid != 0 {
                wall_id = wid;
                hit = true;
                break;
            }
            steps += 1;
        }
        if !hit {
            continue;
        }
        let perp = if side == 0 { side_dist_x - delta_x } else { side_dist_y - delta_y };
        if perp <= 0.02 || perp > 80.0 {
            continue;
        }
        let line_h = hf / perp;
        let draw_start = horizon - line_h * 0.5;
        let draw_end = horizon + line_h * 0.5;
        let y0 = draw_start.floor().max(0.0) as i32;
        let y1 = draw_end.ceil().min(hf) as i32;
        if y0 >= y1 {
            zbuf[x] = perp;
            continue;
        }
        let mut wall_x = if side == 0 {
            cam.y + perp * ray_y
        } else {
            cam.x + perp * ray_x
        };
        wall_x -= wall_x.floor();
        let mut tex_x = (wall_x * TEX as f32) as i32;
        if side == 0 && ray_x > 0.0 {
            tex_x = TEX as i32 - 1 - tex_x;
        }
        if side == 1 && ray_y < 0.0 {
            tex_x = TEX as i32 - 1 - tex_x;
        }
        let tex_x = tex_x.clamp(0, TEX as i32 - 1) as usize;
        let wt = tex.wall(wall_id);
        let step = TEX as f32 / line_h;
        let mut tex_pos = (y0 as f32 - draw_start) * step;
        let side_mul = if side == 1 { 0.76 } else { 1.0 };
        let fog = ((perp - 2.0) / 26.0).clamp(0.0, 1.0);
        let light = (1.06 - perp * 0.022).clamp(0.62, 1.0) * side_mul;
        for y in y0..y1 {
            let ty = ((tex_pos as i32) & 63) as usize;
            let c = wt.px[ty * TEX + tex_x] & 0x00FF_FFFF;
            let lit = shade(0xFF00_0000 | c, light);
            let col = mix(lit, FOG_COLOR, fog);
            canvas.px[y as usize * w + x] = 0xFF00_0000 | (col & 0x00FF_FFFF);
            tex_pos += step;
        }
        zbuf[x] = perp;
    }

    // ------------------------------------------------------------ sprite pass
    let det = px * dy - dx * py;
    if det.abs() < 1e-6 {
        return;
    }
    let inv_det = 1.0 / det;
    let mut order: Vec<(usize, f32, f32, f32, f32, f32, f32)> = Vec::with_capacity(statics.len());
    for (i, s) in statics.iter().enumerate() {
        let rx = s.x - cam.x;
        let ry = s.y - cam.y;
        let t_x = inv_det * (dy * rx - dx * ry);
        let t_y = inv_det * (-py * rx + px * ry);
        if t_y <= 0.12 {
            continue;
        }
        let sx = wf * 0.5 * (1.0 + t_x / t_y);
        let hp = s.h * hf / t_y;
        let wp = s.w * hf / t_y;
        let floor_screen = horizon + 0.5 * hf / t_y;
        let bottom = floor_screen - s.z * hf / t_y;
        let top = bottom - hp;
        let left = sx - wp * 0.5;
        if sx + wp * 0.5 < 0.0 || sx - wp * 0.5 > wf || bottom < 0.0 || top > hf {
            continue;
        }
        order.push((i, t_y, left, wp, top, hp, bottom - top));
    }
    // Draw far to near.
    order.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    for (idx, depth, left, wp, top, hp, _vis_h) in order {
        let s = &statics[idx];
        let art = sprites.get(s.spr);
        let aw = art.w as f32;
        let ah = art.h as f32;
        let x0 = left.floor().max(0.0) as i32;
        let x1 = (left + wp).ceil().min(wf) as i32;
        let y0 = top.floor().max(0.0) as i32;
        let y1 = (top + hp).ceil().min(hf) as i32;
        if x0 >= x1 || y0 >= y1 || wp < 0.35 || hp < 0.35 {
            continue;
        }
        let fog = ((depth - 4.0) / 30.0).clamp(0.0, 0.84);
        let light = (1.08 - depth * 0.018).clamp(0.72, 1.0);
        for x in x0..x1 {
            if depth >= zbuf[x as usize] {
                continue;
            }
            let u = (((x as f32 + 0.5 - left) / wp) * aw) as i32;
            if u < 0 || u >= art.w as i32 {
                continue;
            }
            for y in y0..y1 {
                let v = (((y as f32 + 0.5 - top) / hp) * ah) as i32;
                if v < 0 || v >= art.h as i32 {
                    continue;
                }
                let p = art.px[v as usize * art.w + u as usize];
                let a = p >> 24;
                if a == 0 {
                    continue;
                }
                let mut col = 0xFF00_0000 | (p & 0x00FF_FFFF);
                if s.flash > 0.001 {
                    col = mix(col, rgb(255, 244, 218), s.flash.clamp(0.0, 1.0) * 0.72);
                }
                col = shade(col, light);
                col = mix(col, FOG_COLOR, fog);
                let out_a = ((a as f32 * s.alpha.clamp(0.0, 1.0)) as u32).min(255) as u8;
                if out_a >= 252 {
                    canvas.px[y as usize * w + x as usize] = 0xFF00_0000 | (col & 0x00FF_FFFF);
                } else if out_a > 0 {
                    canvas.blend(x, y, with_alpha(col, out_a));
                }
            }
        }
    }
}
