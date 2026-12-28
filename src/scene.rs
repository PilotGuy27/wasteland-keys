//! Procedural 3D scene builder for the software polygon renderer.
//!
//! The island's collision map is still the source of truth, but the world the
//! player sees is real perspective geometry: a height-mapped shoreline, an
//! animated water plane, solid buildings with roofs and interior ceilings,
//! pier pilings, palms, lamps, a radio tower, wrecks and set dressing. Every
//! mesh is generated at startup from the same map, so there are no model files.

use crate::canvas::{mix, rgb, rgba, shade, Canvas};
use crate::sprites::{Spr, Sprites};
use crate::textures::{
    self, vnoise, Textures, FLOOR_ASPHALT, FLOOR_BOARDWALK, FLOOR_GRASS, FLOOR_METAL, FLOOR_SAND,
    FLOOR_TILE, FLOOR_WATER, TEX, WALL_BAMBOO, WALL_CLAPBOARD, WALL_CONCRETE, WALL_CORRUGATED,
    WALL_MOTEL_WINDOW, WALL_RELAY, WALL_STUCCO,
};
use crate::world::{World, MAP_H, MAP_W};

pub const EYE_HEIGHT: f32 = 1.68;
const SUN_AZ: f32 = -2.02;
const SUN_EL: f32 = 0.26;

#[derive(Clone, Copy, Debug)]
pub struct V3 {
    pub p: [f32; 3],
    pub uv: [f32; 2],
    pub c: [f32; 3],
}

impl V3 {
    pub fn new(x: f32, y: f32, z: f32, u: f32, v: f32) -> Self {
        V3 { p: [x, y, z], uv: [u, v], c: [1.0, 1.0, 1.0] }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Tri {
    pub v: [V3; 3],
    pub tex: u16,
    /// 0..1. Emissive surfaces ignore most of the sun/fog lighting.
    pub emissive: f32,
    /// 1 = water (animated UV + sun glitter), 2 = additive/special.
    pub anim: u8,
    /// Discard texels with alpha below half (leaves, grass cards).
    pub cutout: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ShadowQuad {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub rx: f32,
    pub ry: f32,
    pub strength: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Glow {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub radius: f32,
    pub color: u32,
    pub strength: f32,
}

pub struct Scene {
    pub tris: Vec<Tri>,
    pub texs: Vec<Canvas>,
    pub shadows: Vec<ShadowQuad>,
    pub glows: Vec<Glow>,
    pub water_tex: u16,
    pub shadow_tex: u16,
}

struct Mats {
    roof: u16,
    thatch: u16,
    wood: u16,
    wood_dark: u16,
    steel: u16,
    steel_dark: u16,
    rust: u16,
    trunk: u16,
    leaf: u16,
    grass_card: u16,
    foam: u16,
    red: u16,
    cream: u16,
    dark: u16,
    glass: u16,
    sandbag: u16,
    hazard: u16,
    neon_pink: u16,
    neon_amber: u16,
    neon_teal: u16,
    water: u16,
    shadow: u16,
    sign_pelican: u16,
    sign_motel: u16,
    sign_relay: u16,
}

struct Bank {
    texs: Vec<Canvas>,
    wall: [u16; 8],
    floor: [u16; 7],
    ceil: [u16; 2],
    mats: Mats,
}

impl Bank {
    fn build(tex: &Textures, sprites: &Sprites) -> Self {
        let mut texs: Vec<Canvas> = Vec::new();
        texs.push(Canvas::filled(2, 2, rgb(255, 0, 255))); // 0 unused
        let mut wall = [0u16; 8];
        for id in 1..8u8 {
            wall[id as usize] = push(&mut texs, tex.wall(id).clone());
        }
        let mut floor = [0u16; 7];
        for id in 0..7u8 {
            floor[id as usize] = push(&mut texs, tex.floor(id).clone());
        }
        let ceil = [
            push(&mut texs, tex.ceiling(false).clone()),
            push(&mut texs, tex.ceiling(true).clone()),
        ];

        let mats = Mats {
            roof: push(&mut texs, material(rgb(82, 70, 62), 7, 0)),
            thatch: push(&mut texs, material(rgb(142, 108, 64), 17, 1)),
            wood: push(&mut texs, material(rgb(128, 88, 52), 23, 2)),
            wood_dark: push(&mut texs, material(rgb(58, 40, 28), 29, 2)),
            steel: push(&mut texs, material(rgb(74, 94, 96), 31, 3)),
            steel_dark: push(&mut texs, material(rgb(34, 46, 50), 37, 3)),
            rust: push(&mut texs, material(rgb(132, 68, 38), 41, 4)),
            trunk: push(&mut texs, bark()),
            leaf: push(&mut texs, leaf_card()),
            grass_card: push(&mut texs, grass_card()),
            foam: push(&mut texs, material(rgb(188, 72, 52), 43, 5)),
            red: push(&mut texs, material(rgb(178, 54, 42), 47, 5)),
            cream: push(&mut texs, material(rgb(206, 190, 154), 53, 5)),
            dark: push(&mut texs, material(rgb(22, 28, 30), 59, 3)),
            glass: push(&mut texs, material(rgb(30, 62, 66), 61, 6)),
            sandbag: push(&mut texs, material(rgb(150, 128, 88), 67, 2)),
            hazard: push(&mut texs, hazard_stripes()),
            neon_pink: push(&mut texs, Canvas::filled(2, 2, rgb(255, 126, 158))),
            neon_amber: push(&mut texs, Canvas::filled(2, 2, rgb(255, 188, 86))),
            neon_teal: push(&mut texs, Canvas::filled(2, 2, rgb(118, 236, 210))),
            water: floor[FLOOR_WATER as usize],
            shadow: push(&mut texs, shadow_blob()),
            sign_pelican: push(&mut texs, sprites.get(Spr::SignPelican).clone()),
            sign_motel: push(&mut texs, sprites.get(Spr::SignMotel).clone()),
            sign_relay: push(&mut texs, sprites.get(Spr::SignRelay).clone()),
        };

        Bank { texs, wall, floor, ceil, mats }
    }
}

fn push(texs: &mut Vec<Canvas>, c: Canvas) -> u16 {
    let id = texs.len() as u16;
    texs.push(c);
    id
}

fn material(base: u32, seed: u32, kind: u32) -> Canvas {
    let mut c = Canvas::new(TEX, TEX);
    for y in 0..TEX {
        for x in 0..TEX {
            let m = vnoise(x as f32 * 0.19, y as f32 * 0.19, seed);
            let fine = vnoise(x as f32 * 0.8, y as f32 * 0.8, seed + 9);
            let mut col = shade(base, 0.80 + m * 0.30 + (fine - 0.5) * 0.16);
            match kind {
                0 => {
                    // Tar-and-gravel flat roof with seams and rust blooms.
                    if x % 32 == 0 || y % 32 == 0 {
                        col = shade(col, 0.56);
                    }
                    if vnoise(x as f32 * 0.09, y as f32 * 0.09, seed + 3) > 0.63 {
                        col = mix(col, rgb(146, 78, 42), 0.38);
                    }
                    if hash(x as i32, y as i32, seed + 5) > 0.985 {
                        col = rgb(194, 178, 138);
                    }
                }
                1 => {
                    // Thatched palm thatch: horizontal layers with ragged ends.
                    let layer = y / 6;
                    let off = (hash(layer as i32, 3, seed) * 9.0) as i32;
                    let lx = (x as i32 + off) % 9;
                    let edge = (hash((x as i32 + off) / 9, layer as i32, seed + 1) * 1.6) as i32;
                    col = shade(col, 0.72 + ((y % 6) as f32 / 6.0) * 0.44);
                    if lx == 0 || y % 6 == 0 {
                        col = shade(col, 0.52);
                    }
                    if edge == 1 && y % 6 > 3 {
                        col = shade(col, 0.7);
                    }
                }
                2 => {
                    // Planks and crates.
                    let plank = x / 16;
                    let lx = x % 16;
                    let tone = 0.86 + hash(plank as i32, 1, seed) * 0.26;
                    col = shade(col, tone);
                    if lx == 0 {
                        col = shade(col, 0.4);
                    } else if lx == 15 {
                        col = shade(col, 0.68);
                    } else if lx == 1 {
                        col = shade(col, 1.12);
                    }
                    if (y as i32 + (plank as i32 * 11)) % 32 == 0 {
                        col = shade(col, 0.48);
                    }
                }
                3 => {
                    // Riveted steel plates.
                    if x % 32 == 0 || y % 32 == 0 {
                        col = shade(col, 0.48);
                    } else if x % 32 == 1 || y % 32 == 1 {
                        col = shade(col, 1.16);
                    }
                    let rx = x % 32;
                    let ry = y % 32;
                    if (rx == 5 || rx == 27) && (ry == 5 || ry == 27) {
                        col = shade(col, 0.58);
                    }
                }
                4 => {
                    // Rust: scaly patches and dark pits.
                    let p = vnoise(x as f32 * 0.11, y as f32 * 0.11, seed + 2);
                    col = mix(col, rgb(188, 106, 54), (p * 0.55).clamp(0.0, 0.55));
                    if hash(x as i32, y as i32, seed + 8) > 0.972 {
                        col = shade(col, 0.5);
                    }
                }
                5 => {
                    // Painted metal with chipped primer.
                    if vnoise(x as f32 * 0.13, y as f32 * 0.13, seed + 6) > 0.68 {
                        col = mix(col, rgb(98, 76, 58), 0.55);
                    }
                }
                _ => {
                    // Dirty glass with diagonal reflected sky.
                    let streak = ((x + y * 2) % 37) < 4;
                    col = mix(col, rgb(128, 176, 166), if streak { 0.24 } else { 0.05 });
                }
            }
            c.put(x as i32, y as i32, col);
        }
    }
    c
}

#[inline]
fn hash(x: i32, y: i32, seed: u32) -> f32 {
    textures::hashf(x, y, seed)
}

fn bark() -> Canvas {
    let mut c = Canvas::new(TEX, TEX);
    for y in 0..TEX {
        for x in 0..TEX {
            let ring = ((x as f32 / TEX as f32) * std::f32::consts::TAU * 6.0).sin() * 0.5 + 0.5;
            let m = vnoise(x as f32 * 0.7, y as f32 * 0.15, 211);
            let base = mix(rgb(48, 34, 24), rgb(126, 88, 54), ring * 0.55 + m * 0.45);
            let mut col = shade(base, 0.8 + m * 0.25);
            if (y as i32 + (x as i32 / 9) * 13) % 29 == 0 {
                col = shade(col, 0.52);
            }
            c.put(x as i32, y as i32, col);
        }
    }
    c
}

fn leaf_card() -> Canvas {
    // A feathered palm frond with transparent edges, used on alpha-cutout cards.
    let mut c = Canvas::new(TEX, TEX);
    let dark = rgb(24, 68, 44);
    let mid = rgb(44, 112, 62);
    let hi = rgb(116, 156, 76);
    let dead = rgb(118, 86, 48);
    for y in 0..TEX {
        for x in 0..TEX {
            let u = x as f32 / (TEX - 1) as f32;
            let v = y as f32 / (TEX - 1) as f32;
            // Spine down the centre; leaflets fan out and droop toward the tip.
            let spine = (u - 0.5).abs();
            let leaflet = ((v * 15.0 - spine * 6.0).fract() - 0.5).abs();
            let width = (0.10 + 0.36 * (v * 3.0).sin().abs()) * (1.0 - v * 0.72);
            let edge = width * (0.72 + 0.28 * ((v * 30.0).sin() * 0.5 + 0.5));
            if spine <= edge && (leaflet < 0.42 || spine < 0.025) && v < 0.97 {
                let t = (1.0 - v * 0.6) * (1.0 - spine / edge.max(0.01) * 0.45);
                let mut col = mix(dark, mid, t.clamp(0.0, 1.0));
                if spine < 0.045 {
                    col = mix(col, dead, 0.42);
                } else if (v * 30.0 + u * 9.0).sin() > 0.55 {
                    col = mix(col, hi, 0.55);
                }
                c.put(x as i32, y as i32, col);
            }
        }
    }
    c
}

fn grass_card() -> Canvas {
    let mut c = Canvas::new(TEX, TEX);
    for (i, x) in [8i32, 16, 23, 31, 38, 46, 54].iter().enumerate() {
        let h = 28 + ((i * 13 + 7) % 28) as i32;
        let lean = ((i as i32 * 7) % 9) - 4;
        for k in 0..h {
            let t = k as f32 / h as f32;
            let px = *x + (lean as f32 * t * t) as i32;
            let py = 62 - k;
            let col = mix(rgb(38, 64, 38), rgb(132, 138, 76), t);
            c.put(px, py, col);
            if k < h - 8 && (k + i as i32) % 3 == 0 {
                c.put(px + 1, py, mix(col, rgb(178, 160, 96), 0.3));
            }
        }
    }
    c
}

fn hazard_stripes() -> Canvas {
    let mut c = Canvas::new(TEX, TEX);
    for y in 0..TEX {
        for x in 0..TEX {
            let stripe = ((x as i32 + y as i32) / 8) % 2 == 0;
            let mut col = if stripe { rgb(212, 154, 54) } else { rgb(26, 32, 34) };
            if vnoise(x as f32 * 0.3, y as f32 * 0.3, 233) > 0.58 {
                col = mix(col, rgb(86, 62, 44), 0.5);
            }
            c.put(x as i32, y as i32, col);
        }
    }
    c
}

fn shadow_blob() -> Canvas {
    let mut c = Canvas::new(TEX, TEX);
    for y in 0..TEX {
        for x in 0..TEX {
            let dx = (x as f32 + 0.5) / TEX as f32 - 0.5;
            let dy = (y as f32 + 0.5) / TEX as f32 - 0.5;
            let d = (dx * dx + dy * dy).sqrt() * 2.0;
            let a = ((1.0 - d).clamp(0.0, 1.0)).powf(1.6);
            c.put(x as i32, y as i32, rgba(4, 8, 10, (a * 210.0) as u8));
        }
    }
    c
}

fn wall_height(id: u8) -> f32 {
    match id {
        WALL_CLAPBOARD => 3.05,
        WALL_CORRUGATED => 2.55,
        WALL_STUCCO | WALL_MOTEL_WINDOW => 3.1,
        WALL_BAMBOO => 2.95,
        WALL_CONCRETE => 3.0,
        WALL_RELAY => 3.25,
        _ => 3.0,
    }
}

#[inline]
fn dune(x: f32, y: f32) -> f32 {
    let a = vnoise(x * 0.42, y * 0.42, 901) - 0.5;
    let b = vnoise(x * 1.35, y * 1.35, 902) - 0.5;
    (a * 0.12 + b * 0.035).clamp(-0.05, 0.075)
}

#[inline]
fn soft_base(f: u8) -> f32 {
    match f {
        FLOOR_SAND | FLOOR_GRASS => 0.14,
        FLOOR_ASPHALT => 0.10,
        FLOOR_WATER => 0.045,
        _ => 0.10,
    }
}

/// Height of the visible walking surface at a world point. Characters, the
/// camera and floating combat text all use this so nothing sinks or hovers.
pub fn surface_z(world: &World, x: f32, y: f32) -> f32 {
    let cx = x.floor() as i32;
    let cy = y.floor() as i32;
    match world.floor_at(cx, cy) {
        FLOOR_BOARDWALK => 0.34,
        FLOOR_TILE => 0.18,
        FLOOR_METAL => 0.18,
        FLOOR_WATER => 0.0,
        FLOOR_ASPHALT => 0.10,
        FLOOR_SAND | FLOOR_GRASS => 0.14 + dune(x, y),
        _ => 0.14 + dune(x, y),
    }
}

fn corner_height(world: &World, ix: i32, iy: i32) -> f32 {
    let mut sum = 0.0;
    let mut n = 0.0;
    for dy in -1..0 {
        for dx in -1..0 {
            let f = world.floor_at(ix + dx, iy + dy);
            sum += soft_base(f);
            n += 1.0;
        }
    }
    sum / n + dune(ix as f32, iy as f32)
}

#[inline]
fn is_interior(world: &World, x: f32, y: f32, z: f32) -> bool {
    if z > 2.9 {
        return false;
    }
    let f = world.floor_at(x.floor() as i32, y.floor() as i32);
    f == FLOOR_TILE || f == FLOOR_METAL
}

fn sun_dir() -> [f32; 3] {
    let ce = SUN_EL.cos();
    [SUN_AZ.cos() * ce, SUN_AZ.sin() * ce, SUN_EL.sin()]
}

/// Public copy of the sun azimuth/elevation for the sky renderer.
pub fn sun_vector() -> [f32; 3] {
    sun_dir()
}

fn lamp_sites() -> Vec<(f32, f32, f32)> {
    vec![
        // Pier and bar.
        (9.25, 39.2, 2.15),
        (11.75, 42.4, 2.15),
        (9.25, 45.0, 2.15),
        (8.1, 34.35, 2.45),
        (14.9, 34.35, 2.45),
        // Coral Court entrance and office.
        (21.0, 31.45, 2.55),
        (28.0, 31.45, 2.55),
        (24.5, 28.0, 2.62),
        // Relay yard and interior.
        (37.0, 15.55, 2.65),
        (40.2, 15.55, 2.65),
        (38.6, 12.0, 2.70),
    ]
}

fn light_vertex(world: &World, lamps: &[(f32, f32, f32)], p: [f32; 3], n: [f32; 3], base: [f32; 3]) -> [f32; 3] {
    let sun = sun_dir();
    let mut nd = (n[0] * sun[0] + n[1] * sun[1] + n[2] * sun[2]).abs();
    // Undersides and interior ceilings see only sky bounce.
    if n[2] < -0.25 {
        nd = 0.0;
    }
    let mut sun_scale = 1.0;
    if is_interior(world, p[0], p[1], p[2]) {
        sun_scale = 0.28;
    }
    // A little more sky light on upward faces, less on vertical walls.
    let sky = 0.34 + 0.10 * n[2].max(0.0);
    let mut r = sky * 0.98;
    let mut g = sky * 1.02;
    let mut b = sky * 1.14;
    let s = nd * 0.78 * sun_scale;
    r += s * 1.0;
    g += s * 0.78;
    b += s * 0.56;
    for &(lx, ly, lz) in lamps {
        let dx = lx - p[0];
        let dy = ly - p[1];
        let dz = lz - p[2];
        let d2 = dx * dx + dy * dy + dz * dz;
        if d2 < 70.0 {
            let d = d2.sqrt();
            let atten = (1.0 - d / 8.4).clamp(0.0, 1.0);
            let k = atten * atten * 0.86 / (1.0 + d2 * 0.18);
            r += k * 1.0;
            g += k * 0.66;
            b += k * 0.34;
        }
    }
    [base[0] * r, base[1] * g, base[2] * b]
}

struct Builder<'a> {
    world: &'a World,
    bank: Bank,
    tris: Vec<Tri>,
    shadows: Vec<ShadowQuad>,
    glows: Vec<Glow>,
    lamps: Vec<(f32, f32, f32)>,
}

impl<'a> Builder<'a> {
    fn new(world: &'a World, bank: Bank) -> Self {
        let lamps = lamp_sites();
        let mut b = Builder {
            world,
            bank,
            tris: Vec::with_capacity(9000),
            shadows: Vec::with_capacity(256),
            glows: Vec::with_capacity(48),
            lamps,
        };
        b.add_lamp_glows();
        b
    }

    fn add_lamp_glows(&mut self) {
        let lamps = self.lamps.clone();
        for &(x, y, z) in &lamps {
            self.glows.push(Glow { x, y, z, radius: 0.78, color: rgb(255, 188, 104), strength: 0.42 });
        }
        // Neon signs add a soft coloured bloom of their own.
        self.glows.push(Glow { x: 11.5, y: 32.0, z: 4.45, radius: 2.3, color: rgb(92, 226, 208), strength: 0.16 });
        self.glows.push(Glow { x: 25.5, y: 31.0, z: 3.55, radius: 2.2, color: rgb(255, 112, 152), strength: 0.16 });
    }

    #[inline]
    fn lit(&self, x: f32, y: f32, z: f32, n: [f32; 3], base: [f32; 3]) -> [f32; 3] {
        light_vertex(self.world, &self.lamps, [x, y, z], n, base)
    }

    #[inline]
    fn v(&self, x: f32, y: f32, z: f32, u: f32, v: f32, n: [f32; 3], base: [f32; 3]) -> V3 {
        V3 { p: [x, y, z], uv: [u, v], c: self.lit(x, y, z, n, base) }
    }

    #[inline]
    fn flat_v(x: f32, y: f32, z: f32, u: f32, v: f32, col: [f32; 3]) -> V3 {
        V3 { p: [x, y, z], uv: [u, v], c: col }
    }

    /// Adds a lit quad. `tint` multiplies the texture (1,1,1 = unchanged).
    fn quad(&mut self, p: [[f32; 3]; 4], uv: [[f32; 2]; 4], tex: u16, tint: [f32; 3]) {
        let n = normal_of(p[0], p[1], p[2]);
        let a = self.v(p[0][0], p[0][1], p[0][2], uv[0][0], uv[0][1], n, tint);
        let b = self.v(p[1][0], p[1][1], p[1][2], uv[1][0], uv[1][1], n, tint);
        let c = self.v(p[2][0], p[2][1], p[2][2], uv[2][0], uv[2][1], n, tint);
        let d = self.v(p[3][0], p[3][1], p[3][2], uv[3][0], uv[3][1], n, tint);
        self.tris.push(Tri { v: [a, b, c], tex, emissive: 0.0, anim: 0, cutout: false });
        self.tris.push(Tri { v: [a, c, d], tex, emissive: 0.0, anim: 0, cutout: false });
    }

    fn quad_emissive(&mut self, p: [[f32; 3]; 4], uv: [[f32; 2]; 4], tex: u16, col: [f32; 3]) {
        let a = Self::flat_v(p[0][0], p[0][1], p[0][2], uv[0][0], uv[0][1], col);
        let b = Self::flat_v(p[1][0], p[1][1], p[1][2], uv[1][0], uv[1][1], col);
        let c = Self::flat_v(p[2][0], p[2][1], p[2][2], uv[2][0], uv[2][1], col);
        let d = Self::flat_v(p[3][0], p[3][1], p[3][2], uv[3][0], uv[3][1], col);
        self.tris.push(Tri { v: [a, b, c], tex, emissive: 1.0, anim: 0, cutout: false });
        self.tris.push(Tri { v: [a, c, d], tex, emissive: 1.0, anim: 0, cutout: false });
    }

    fn cutout_quad(&mut self, p: [[f32; 3]; 4], uv: [[f32; 2]; 4], tex: u16, tint: [f32; 3]) {
        let n = normal_of(p[0], p[1], p[2]);
        let a = self.v(p[0][0], p[0][1], p[0][2], uv[0][0], uv[0][1], n, tint);
        let b = self.v(p[1][0], p[1][1], p[1][2], uv[1][0], uv[1][1], n, tint);
        let c = self.v(p[2][0], p[2][1], p[2][2], uv[2][0], uv[2][1], n, tint);
        let d = self.v(p[3][0], p[3][1], p[3][2], uv[3][0], uv[3][1], n, tint);
        self.tris.push(Tri { v: [a, b, c], tex, emissive: 0.0, anim: 0, cutout: true });
        self.tris.push(Tri { v: [a, c, d], tex, emissive: 0.0, anim: 0, cutout: true });
    }

    /// Axis-aligned box, optional yaw rotation around its centre.
    fn box3(&mut self, cx: f32, cy: f32, z0: f32, z1: f32, w: f32, d: f32, yaw: f32, tex: u16, tint: [f32; 3]) {
        let (s, c) = yaw.sin_cos();
        let hw = w * 0.5;
        let hd = d * 0.5;
        let rot = |lx: f32, ly: f32| -> (f32, f32) { (cx + lx * c - ly * s, cy + lx * s + ly * c) };
        let corners = [(-hw, -hd), (hw, -hd), (hw, hd), (-hw, hd)];
        let mut p = [(0.0f32, 0.0f32); 4];
        for i in 0..4 {
            p[i] = rot(corners[i].0, corners[i].1);
        }
        // Sides.
        for i in 0..4 {
            let j = (i + 1) % 4;
            let a = p[i];
            let b = p[j];
            self.quad(
                [[a.0, a.1, z0], [b.0, b.1, z0], [b.0, b.1, z1], [a.0, a.1, z1]],
                [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
                tex,
                tint,
            );
        }
        // Top and bottom.
        self.quad(
            [[p[0].0, p[0].1, z1], [p[1].0, p[1].1, z1], [p[2].0, p[2].1, z1], [p[3].0, p[3].1, z1]],
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            tex,
            tint,
        );
        self.quad(
            [[p[0].0, p[0].1, z0], [p[3].0, p[3].1, z0], [p[2].0, p[2].1, z0], [p[1].0, p[1].1, z0]],
            [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
            tex,
            tint,
        );
    }

    fn cylinder(&mut self, cx: f32, cy: f32, z0: f32, z1: f32, r0: f32, r1: f32, sides: usize, tex: u16, tint: [f32; 3]) {
        let mut ring0 = Vec::with_capacity(sides);
        let mut ring1 = Vec::with_capacity(sides);
        for i in 0..sides {
            let a = i as f32 / sides as f32 * std::f32::consts::TAU;
            ring0.push((cx + a.cos() * r0, cy + a.sin() * r0, a));
            ring1.push((cx + a.cos() * r1, cy + a.sin() * r1, a));
        }
        for i in 0..sides {
            let j = (i + 1) % sides;
            let a0 = ring0[i];
            let a1 = ring0[j];
            let b0 = ring1[i];
            let b1 = ring1[j];
            self.quad(
                [[a0.0, a0.1, z0], [a1.0, a1.1, z0], [b1.0, b1.1, z1], [b0.0, b0.1, z1]],
                [[a0.2 / std::f32::consts::TAU, 1.0], [a1.2 / std::f32::consts::TAU, 1.0], [a1.2 / std::f32::consts::TAU, 0.0], [a0.2 / std::f32::consts::TAU, 0.0]],
                tex,
                tint,
            );
        }
        // Top cap (fan around the centre).
        for i in 0..sides {
            let j = (i + 1) % sides;
            let a = ring1[i];
            let b = ring1[j];
            let n = [0.0, 0.0, 1.0];
            let v0 = self.v(cx, cy, z1, 0.5, 0.5, n, tint);
            let v1 = self.v(a.0, a.1, z1, 0.5 + (a.2.cos()) * 0.5, 0.5 + (a.2.sin()) * 0.5, n, tint);
            let v2 = self.v(b.0, b.1, z1, 0.5 + (b.2.cos()) * 0.5, 0.5 + (b.2.sin()) * 0.5, n, tint);
            self.tris.push(Tri { v: [v0, v1, v2], tex, emissive: 0.0, anim: 0, cutout: false });
        }
    }

    fn shadow_ellipse(&mut self, x: f32, y: f32, z: f32, rx: f32, ry: f32, strength: f32) {
        self.shadows.push(ShadowQuad { x, y, z, rx, ry, strength });
    }

    /// Shadow cast away from the sun, stretched low across the ground.
    fn sun_shadow(&mut self, x: f32, y: f32, z: f32, r: f32, length: f32, strength: f32) {
        let s = sun_dir();
        let l = (s[0] * s[0] + s[1] * s[1]).sqrt().max(0.01);
        let ox = -s[0] / l * length;
        let oy = -s[1] / l * length;
        let c = (x + ox * 0.5, y + oy * 0.5);
        let rx = (r * r + length * length * 0.25).sqrt();
        // Approximate the rotated footprint with an elongated ellipse.
        self.shadow_ellipse(c.0, c.1, z, rx, r, strength * 0.85);
    }
}

fn normal_of(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let ux = b[0] - a[0];
    let uy = b[1] - a[1];
    let uz = b[2] - a[2];
    let vx = c[0] - a[0];
    let vy = c[1] - a[1];
    let vz = c[2] - a[2];
    let nx = uy * vz - uz * vy;
    let ny = uz * vx - ux * vz;
    let nz = ux * vy - uy * vx;
    let l = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-6);
    [nx / l, ny / l, nz / l]
}


impl<'a> Builder<'a> {
    fn build_water(&mut self) {
        let tex = self.bank.mats.water;
        let tint = [0.90, 0.96, 1.0];
        let start = -40.0f32;
        let end = 88.0f32;
        let step = 4.0f32;
        let mut y = start;
        while y < end {
            let mut x = start;
            while x < end {
                let x1 = x + step;
                let y1 = y + step;
                let n = [0.0, 0.0, 1.0];
                let v0 = self.v(x, y, 0.02, x * 0.16, y * 0.16, n, tint);
                let v1 = self.v(x1, y, 0.02, x1 * 0.16, y * 0.16, n, tint);
                let v2 = self.v(x1, y1, 0.02, x1 * 0.16, y1 * 0.16, n, tint);
                let v3 = self.v(x, y1, 0.02, x * 0.16, y1 * 0.16, n, tint);
                self.tris.push(Tri { v: [v0, v1, v2], tex, emissive: 0.0, anim: 1, cutout: false });
                self.tris.push(Tri { v: [v0, v2, v3], tex, emissive: 0.0, anim: 1, cutout: false });
                x += step;
            }
            y += step;
        }
    }

    fn build_terrain(&mut self) {
        let sand_tint = [1.0, 0.96, 0.90];
        let grass_tint = [0.94, 1.0, 0.90];
        let road_tint = [0.96, 0.96, 0.98];
        for cy in 0..MAP_H as i32 {
            for cx in 0..MAP_W as i32 {
                let f = self.world.floor_at(cx, cy);
                let x0 = cx as f32;
                let y0 = cy as f32;
                let x1 = x0 + 1.0;
                let y1 = y0 + 1.0;
                match f {
                    FLOOR_SAND | FLOOR_GRASS | FLOOR_ASPHALT => {
                        let z00 = corner_height(self.world, cx, cy);
                        let z10 = corner_height(self.world, cx + 1, cy);
                        let z11 = corner_height(self.world, cx + 1, cy + 1);
                        let z01 = corner_height(self.world, cx, cy + 1);
                        let (tex, tint, scale) = if f == FLOOR_ASPHALT {
                            (self.bank.floor[FLOOR_ASPHALT as usize], road_tint, 0.62)
                        } else if f == FLOOR_GRASS {
                            (self.bank.floor[FLOOR_GRASS as usize], grass_tint, 0.52)
                        } else {
                            (self.bank.floor[FLOOR_SAND as usize], sand_tint, 0.46)
                        };
                        let p = [[x0, y0, z00], [x1, y0, z10], [x1, y1, z11], [x0, y1, z01]];
                        let uv = [
                            [x0 * scale, y0 * scale],
                            [x1 * scale, y0 * scale],
                            [x1 * scale, y1 * scale],
                            [x0 * scale, y1 * scale],
                        ];
                        self.quad(p, uv, tex, tint);
                    }
                    FLOOR_BOARDWALK => {
                        let top = 0.34;
                        let p = [[x0, y0, top], [x1, y0, top], [x1, y1, top], [x0, y1, top]];
                        let uv = [[x0 * 0.8, y0 * 0.8], [x1 * 0.8, y0 * 0.8], [x1 * 0.8, y1 * 0.8], [x0 * 0.8, y1 * 0.8]];
                        let deck_tex = self.bank.floor[FLOOR_BOARDWALK as usize];
                        self.quad(p, uv, deck_tex, [1.0, 0.94, 0.86]);
                        // Deck skirt on edges that do not touch another deck.
                        let wood = self.bank.mats.wood_dark;
                        let nbs = [
                            (cx, cy - 1, [[x0, y0, 0.06], [x1, y0, 0.06], [x1, y0, top], [x0, y0, top]]),
                            (cx, cy + 1, [[x1, y1, 0.06], [x0, y1, 0.06], [x0, y1, top], [x1, y1, top]]),
                            (cx - 1, cy, [[x0, y1, 0.06], [x0, y0, 0.06], [x0, y0, top], [x0, y1, top]]),
                            (cx + 1, cy, [[x1, y0, 0.06], [x1, y1, 0.06], [x1, y1, top], [x1, y0, top]]),
                        ];
                        for (nx, ny, q) in nbs {
                            if self.world.floor_at(nx, ny) != FLOOR_BOARDWALK {
                                self.quad(q, [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], wood, [0.78, 0.76, 0.74]);
                            }
                        }
                    }
                    FLOOR_TILE | FLOOR_METAL => {
                        let z = 0.18;
                        let tex = self.bank.floor[f as usize];
                        let tint = if f == FLOOR_METAL { [0.82, 0.92, 0.94] } else { [0.98, 0.94, 0.88] };
                        self.quad(
                            [[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]],
                            [[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
                            tex,
                            tint,
                        );
                    }
                    _ => {}
                }
            }
        }
    }

    fn build_walls(&mut self) {
        let roof = self.bank.mats.roof;
        for cy in 0..MAP_H as i32 {
            for cx in 0..MAP_W as i32 {
                let id = self.world.wall_at(cx, cy);
                if id == 0 {
                    continue;
                }
                let h = wall_height(id);
                let tex = self.bank.wall[(id as usize).min(7)];
                let x0 = cx as f32;
                let y0 = cy as f32;
                let x1 = x0 + 1.0;
                let y1 = y0 + 1.0;
                let base = 0.08;
                let tint = [1.0, 0.97, 0.92];
                let uv = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
                // Each exposed face gets its own textured quad. The map is y-down,
                // so "south" is the face at y1 that the player sees from the road.
                if self.world.wall_at(cx, cy - 1) == 0 {
                    self.quad([[x0, y0, base], [x1, y0, base], [x1, y0, h], [x0, y0, h]], uv, tex, tint);
                }
                if self.world.wall_at(cx, cy + 1) == 0 {
                    self.quad([[x1, y1, base], [x0, y1, base], [x0, y1, h], [x1, y1, h]], uv, tex, tint);
                }
                if self.world.wall_at(cx - 1, cy) == 0 {
                    self.quad([[x0, y1, base], [x0, y0, base], [x0, y0, h], [x0, y1, h]], uv, tex, tint);
                }
                if self.world.wall_at(cx + 1, cy) == 0 {
                    self.quad([[x1, y0, base], [x1, y1, base], [x1, y1, h], [x1, y0, h]], uv, tex, tint);
                }
                // Flat roof cap. Interior ceilings sit slightly lower below it.
                let rtint = if id == WALL_RELAY { [0.78, 0.86, 0.88] } else { [0.90, 0.86, 0.82] };
                self.quad(
                    [[x0, y0, h], [x1, y0, h], [x1, y1, h], [x0, y1, h]],
                    [[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
                    roof,
                    rtint,
                );
            }
        }
    }

    fn build_ceilings(&mut self) {
        for cy in 0..MAP_H as i32 {
            for cx in 0..MAP_W as i32 {
                let f = self.world.floor_at(cx, cy);
                if f != FLOOR_TILE && f != FLOOR_METAL {
                    continue;
                }
                let metal = f == FLOOR_METAL;
                let z = if metal { 2.98 } else { 2.84 };
                let tex = self.bank.ceil[if metal { 1 } else { 0 }];
                let tint = if metal { [0.62, 0.72, 0.78] } else { [0.70, 0.66, 0.60] };
                let x0 = cx as f32;
                let y0 = cy as f32;
                let x1 = x0 + 1.0;
                let y1 = y0 + 1.0;
                self.quad(
                    [[x0, y1, z], [x1, y1, z], [x1, y0, z], [x0, y0, z]],
                    [[x0, y1], [x1, y1], [x1, y0], [x0, y0]],
                    tex,
                    tint,
                );
            }
        }
    }

    fn build_building_details(&mut self) {
        let wood = self.bank.mats.wood;
        let wood_d = self.bank.mats.wood_dark;
        let thatch = self.bank.mats.thatch;
        let corr = self.bank.wall[WALL_CORRUGATED as usize];
        let steel = self.bank.mats.steel;
        let steel_d = self.bank.mats.steel_dark;
        let hazard = self.bank.mats.hazard;
        let rust = self.bank.mats.rust;

        // ---- Salty Pelican: sloped thatch canopy and bamboo frame.
        let bx0 = 6.85;
        let bx1 = 15.15;
        let by0 = 30.75;
        let by1 = 34.62;
        let back_z = 3.48;
        let front_z = 2.92;
        let thick = 0.14;
        // Top thatch.
        self.quad(
            [[bx0, by0, back_z], [bx1, by0, back_z], [bx1, by1, front_z], [bx0, by1, front_z]],
            [[0.0, 0.0], [2.8, 0.0], [2.8, 1.4], [0.0, 1.4]],
            thatch,
            [1.0, 0.92, 0.78],
        );
        // Dark underside.
        self.quad(
            [[bx0, by1, front_z - thick], [bx1, by1, front_z - thick], [bx1, by0, back_z - thick], [bx0, by0, back_z - thick]],
            [[0.0, 1.4], [2.8, 1.4], [2.8, 0.0], [0.0, 0.0]],
            thatch,
            [0.48, 0.40, 0.32],
        );
        // Front fascia.
        self.quad(
            [[bx0, by1, front_z - thick], [bx1, by1, front_z - thick], [bx1, by1, front_z], [bx0, by1, front_z]],
            [[0.0, 1.0], [2.8, 1.0], [2.8, 0.0], [0.0, 0.0]],
            wood_d,
            [0.9, 0.84, 0.76],
        );
        // Corner posts and crossbeam. The middle of the bar is left open so
        // Mama Marlin and the counter read clearly from the pier.
        for px in [7.12, 14.88] {
            self.box3(px, by1 - 0.12, 0.34, front_z - 0.08, 0.16, 0.16, 0.0, wood_d, [0.86, 0.82, 0.78]);
            self.shadow_ellipse(px, by1 - 0.1, 0.36, 0.22, 0.22, 0.35);
        }
        self.box3(11.0, by1 - 0.12, front_z - 0.26, front_z - 0.08, 8.1, 0.15, 0.0, wood, [0.9, 0.84, 0.76]);
        // A couple of bamboo rafters under the thatch.
        for px in [8.4, 10.1, 12.0, 13.8] {
            self.box3(px, 32.75, back_z - 0.38, back_z - 0.24, 0.09, 3.6, 0.0, wood_d, [0.8, 0.74, 0.68]);
        }
        // Bar counter under the canopy. Kept low enough that Mama Marlin is
        // clearly visible from the customer side of the bar.
        self.box3(11.2, 33.35, 0.34, 0.98, 4.8, 0.62, 0.0, wood, [0.88, 0.80, 0.72]);
        self.box3(11.2, 33.28, 0.98, 1.06, 5.05, 0.82, 0.0, wood_d, [0.96, 0.86, 0.74]);
        self.shadow_ellipse(11.2, 33.45, 0.36, 2.8, 0.72, 0.42);

        // ---- Coral Court Motel: flat awning with posts and a neon lip.
        let ax0 = 20.05;
        let ax1 = 28.95;
        let ay0 = 30.95;
        let ay1 = 31.58;
        let az = 2.66;
        self.quad(
            [[ax0, ay0, az], [ax1, ay0, az], [ax1, ay1, az - 0.10], [ax0, ay1, az - 0.10]],
            [[0.0, 0.0], [3.6, 0.0], [3.6, 0.34], [0.0, 0.34]],
            corr,
            [0.82, 0.80, 0.78],
        );
        self.quad(
            [[ax0, ay1, az - 0.22], [ax1, ay1, az - 0.22], [ax1, ay0, az - 0.12], [ax0, ay0, az - 0.12]],
            [[0.0, 0.34], [3.6, 0.34], [3.6, 0.0], [0.0, 0.0]],
            wood_d,
            [0.62, 0.58, 0.54],
        );
        for px in [20.35, 24.5, 28.65] {
            self.box3(px, ay1 - 0.08, 0.18, az - 0.16, 0.14, 0.14, 0.0, wood_d, [0.84, 0.80, 0.76]);
            self.shadow_ellipse(px, ay1 - 0.05, 0.20, 0.20, 0.20, 0.32);
        }
        // Neon strip along the awning lip.
        let neon_pink = self.bank.mats.neon_pink;
        self.quad_emissive(
            [[ax0 + 0.15, ay1 + 0.012, az - 0.20], [ax1 - 0.15, ay1 + 0.012, az - 0.20], [ax1 - 0.15, ay1 + 0.012, az - 0.16], [ax0 + 0.15, ay1 + 0.012, az - 0.16]],
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            neon_pink,
            [2.2, 0.72, 0.90],
        );

        // ---- Sugarloaf Relay: roof AC, mast and warning lamp.
        self.box3(39.75, 10.75, 3.25, 4.0, 1.15, 0.9, 0.0, steel, [0.82, 0.86, 0.86]);
        self.box3(39.75, 10.75, 4.0, 4.06, 0.75, 0.75, 0.0, steel_d, [0.7, 0.74, 0.76]);
        self.cylinder(37.45, 10.3, 3.25, 7.8, 0.055, 0.035, 6, steel_d, [0.86, 0.88, 0.86]);
        self.cylinder(37.45, 10.3, 7.75, 7.9, 0.16, 0.08, 8, steel_d, [0.8, 0.82, 0.8]);
        // A dish angled toward the old causeway.
        for i in 0..8 {
            let a0 = i as f32 / 8.0 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / 8.0 * std::f32::consts::TAU;
            let r = 0.52;
            let c = [37.45 + 0.12, 10.3 + 0.12, 5.4];
            let p0 = [c[0] + a0.cos() * r * 0.42, c[1] + 0.24, c[2] + a0.sin() * r];
            let p1 = [c[0] + a1.cos() * r * 0.42, c[1] + 0.24, c[2] + a1.sin() * r];
            let a = Self::flat_v(c[0] - 0.16, c[1], c[2], 0.5, 0.5, [0.82, 0.86, 0.86]);
            let b = Self::flat_v(p0[0], p0[1], p0[2], 0.5 + a0.cos() * 0.5, 0.5 + a0.sin() * 0.5, [0.68, 0.76, 0.78]);
            let cc = Self::flat_v(p1[0], p1[1], p1[2], 0.5 + a1.cos() * 0.5, 0.5 + a1.sin() * 0.5, [0.68, 0.76, 0.78]);
            self.tris.push(Tri { v: [a, b, cc], tex: steel, emissive: 0.0, anim: 0, cutout: false });
        }
        // Hazard-striped bollards outside the relay door.
        for (px, py) in [(36.75, 15.65), (40.25, 15.65)] {
            self.cylinder(px, py, 0.12, 1.02, 0.13, 0.11, 8, hazard, [0.96, 0.92, 0.84]);
            self.shadow_ellipse(px, py, 0.13, 0.26, 0.26, 0.36);
        }
        // Small red beacon on the mast.
        let red = self.bank.mats.red;
        self.box3(37.45, 10.3, 7.9, 8.05, 0.12, 0.12, 0.0, red, [1.0, 0.35, 0.28]);
        self.glows.push(Glow { x: 37.45, y: 10.3, z: 8.0, radius: 0.75, color: rgb(255, 82, 64), strength: 0.42 });

        // ---- Relay interior: operator console, equipment racks and conduit.
        let console = self.bank.mats.steel_dark;
        let panel = self.bank.mats.steel;
        let glass = self.bank.mats.glass;
        let teal = self.bank.mats.neon_teal;
        // Desk that carries the terminal sprite (its z is set in world.rs).
        self.box3(38.5, 10.56, 0.18, 0.84, 1.42, 0.54, 0.0, console, [0.86, 0.90, 0.92]);
        self.box3(38.5, 10.40, 0.84, 0.92, 1.56, 0.72, 0.0, panel, [0.90, 0.94, 0.94]);
        self.box3(38.5, 10.28, 0.92, 0.99, 0.86, 0.18, 0.0, console, [0.84, 0.88, 0.90]);
        // Equipment racks against the back wall either side of the operator.
        for rx in [37.05f32, 39.95] {
            self.box3(rx, 10.42, 0.18, 2.05, 0.68, 0.48, 0.0, console, [0.82, 0.88, 0.90]);
            self.box3(rx, 10.16, 1.20, 1.72, 0.50, 0.04, 0.0, glass, [0.60, 0.86, 0.80]);
            for k in 0..4 {
                let z = 0.42 + k as f32 * 0.16;
                self.box3(rx - 0.16, 10.15, z, z + 0.035, 0.14, 0.02, 0.0, teal, [0.90, 1.5, 1.3]);
            }
        }
        // Conduit runs across the ceiling and down the west wall.
        for (zz, yy) in [(2.78f32, 10.25f32), (2.78, 13.2)] {
            self.tube([37.0, yy, zz], [40.4, yy, zz], 0.035, 0.035, 4, rust, [0.82, 0.78, 0.74]);
        }
        self.tube([36.25, 10.2, 1.05], [36.25, 10.2, 2.78], 0.035, 0.035, 4, rust, [0.76, 0.74, 0.72]);
    }
}


impl<'a> Builder<'a> {
    /// Cylinder between two arbitrary points.
    fn tube(&mut self, p0: [f32; 3], p1: [f32; 3], r0: f32, r1: f32, sides: usize, tex: u16, tint: [f32; 3]) {
        let ax = p1[0] - p0[0];
        let ay = p1[1] - p0[1];
        let az = p1[2] - p0[2];
        let len = (ax * ax + ay * ay + az * az).sqrt().max(1e-5);
        let d = [ax / len, ay / len, az / len];
        // Pick a stable perpendicular.
        let up = if d[2].abs() < 0.92 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let u = normalize(cross(d, up));
        let v = normalize(cross(d, u));
        let mut ring0 = Vec::with_capacity(sides);
        let mut ring1 = Vec::with_capacity(sides);
        for i in 0..sides {
            let a = i as f32 / sides as f32 * std::f32::consts::TAU;
            let off = [u[0] * a.cos() + v[0] * a.sin(), u[1] * a.cos() + v[1] * a.sin(), u[2] * a.cos() + v[2] * a.sin()];
            ring0.push([p0[0] + off[0] * r0, p0[1] + off[1] * r0, p0[2] + off[2] * r0]);
            ring1.push([p1[0] + off[0] * r1, p1[1] + off[1] * r1, p1[2] + off[2] * r1]);
        }
        for i in 0..sides {
            let j = (i + 1) % sides;
            let a = ring0[i];
            let b = ring0[j];
            let c = ring1[j];
            let e = ring1[i];
            self.quad(
                [a, b, c, e],
                [[i as f32 / sides as f32, 1.0], [(i + 1) as f32 / sides as f32, 1.0], [(i + 1) as f32 / sides as f32, 0.0], [i as f32 / sides as f32, 0.0]],
                tex,
                tint,
            );
        }
    }

    /// Tapered palm trunk with a gentle bend.
    fn palm_trunk(&mut self, x: f32, y: f32, z: f32, height: f32, variant: u8, tex: u16) {
        let ang = variant as f32 * 1.73 + x * 0.31;
        let bend = 0.55 + (variant % 3) as f32 * 0.16;
        let lx = ang.cos() * bend;
        let ly = ang.sin() * bend;
        let mut prev = [x, y, z];
        let segs = 6;
        for i in 1..=segs {
            let t = i as f32 / segs as f32;
            let p = [x + lx * t * t, y + ly * t * t, z + height * t];
            let r0 = 0.22 - 0.10 * ((i - 1) as f32 / segs as f32);
            let r1 = 0.22 - 0.10 * t;
            self.tube(prev, p, r0, r1, 7, tex, [0.96, 0.92, 0.86]);
            prev = p;
        }
        // Crown ring.
        self.cylinder(prev[0], prev[1], prev[2] - 0.08, prev[2] + 0.16, 0.22, 0.16, 7, tex, [0.72, 0.68, 0.60]);
    }

    fn palm_fronds(&mut self, x: f32, y: f32, z: f32, variant: u8) {
        let tex = self.bank.mats.leaf;
        let count = 11;
        let base_ang = variant as f32 * 0.7 + x * 0.2;
        for i in 0..count {
            let a = base_ang + i as f32 / count as f32 * std::f32::consts::TAU + (hash(i, variant as i32, 71) - 0.5) * 0.22;
            let len = 2.15 + hash(i, variant as i32, 73) * 0.55;
            let lift = 0.55 + hash(i, variant as i32, 79) * 0.40;
            let droop = 0.75 + hash(i, variant as i32, 83) * 0.55;
            let (sa, ca) = a.sin_cos();
            // Radial and tangential directions.
            let radial = [ca, sa];
            let tang = [-sa, ca];
            let half_w0 = 0.17;
            let half_w1 = 0.36;
            let half_w2 = 0.30;
            let inner_l = [x + tang[0] * half_w0, y + tang[1] * half_w0, z];
            let inner_r = [x - tang[0] * half_w0, y - tang[1] * half_w0, z];
            let mid_c = [x + radial[0] * len * 0.52, y + radial[1] * len * 0.52, z + lift];
            let mid_l = [mid_c[0] + tang[0] * half_w1, mid_c[1] + tang[1] * half_w1, mid_c[2] - 0.06];
            let mid_r = [mid_c[0] - tang[0] * half_w1, mid_c[1] - tang[1] * half_w1, mid_c[2] - 0.06];
            let tip_c = [x + radial[0] * len, y + radial[1] * len, z + lift - droop];
            let tip_l = [tip_c[0] + tang[0] * half_w2, tip_c[1] + tang[1] * half_w2, tip_c[2] - 0.18];
            let tip_r = [tip_c[0] - tang[0] * half_w2, tip_c[1] - tang[1] * half_w2, tip_c[2] - 0.18];
            let tint = if i % 4 == 3 { [0.88, 0.78, 0.58] } else { [0.88, 1.0, 0.82] };
            self.cutout_quad([inner_l, inner_r, mid_r, mid_l], [[0.0, 1.0], [1.0, 1.0], [1.0, 0.48], [0.0, 0.48]], tex, tint);
            self.cutout_quad([mid_l, mid_r, tip_r, tip_l], [[0.0, 0.48], [1.0, 0.48], [1.0, 0.0], [0.0, 0.0]], tex, tint);
        }
    }

    fn add_palm(&mut self, x: f32, y: f32, variant: u8, old_h: f32) {
        let z = surface_z(self.world, x, y);
        let height = old_h * 1.72;
        let trunk = self.bank.mats.trunk;
        self.palm_trunk(x, y, z, height, variant, trunk);
        // The crown follows the same bend as the trunk.
        let ang = variant as f32 * 1.73 + x * 0.31;
        let bend = 0.55 + (variant % 3) as f32 * 0.16;
        let cx = x + ang.cos() * bend;
        let cy = y + ang.sin() * bend;
        self.palm_fronds(cx, cy, z + height + 0.12, variant);
        self.shadow_ellipse(x + 0.6, y + 0.5, z + 0.02, 1.4, 1.4, 0.34);
        self.sun_shadow(x, y, z + 0.02, 0.48, 2.6, 0.44);
    }

    fn sign_board(&mut self, x: f32, y: f32, z_bottom: f32, w: f32, h: f32, tex: u16, backing: u16) {
        // Frame box behind the artwork. The readable face sits just south of
        // the box so the player always sees the sign, never its back panel.
        self.box3(x, y + 0.07, z_bottom - 0.10, z_bottom + h + 0.10, w + 0.22, 0.12, 0.0, backing, [0.82, 0.80, 0.78]);
        let z0 = z_bottom - 1.25;
        for sx in [-w * 0.32, w * 0.32] {
            self.box3(x + sx, y + 0.13, z0, z_bottom + h - 0.05, 0.11, 0.11, 0.0, backing, [0.72, 0.74, 0.74]);
        }
        let ya = y + 0.145;
        let a = Self::flat_v(x - w * 0.5, ya, z_bottom, 0.0, 1.0, [1.0, 1.0, 1.0]);
        let b = Self::flat_v(x + w * 0.5, ya, z_bottom, 1.0, 1.0, [1.0, 1.0, 1.0]);
        let c = Self::flat_v(x + w * 0.5, ya, z_bottom + h, 1.0, 0.0, [1.0, 1.0, 1.0]);
        let d = Self::flat_v(x - w * 0.5, ya, z_bottom + h, 0.0, 0.0, [1.0, 1.0, 1.0]);
        self.tris.push(Tri { v: [a, b, c], tex, emissive: 0.58, anim: 0, cutout: false });
        self.tris.push(Tri { v: [a, c, d], tex, emissive: 0.58, anim: 0, cutout: false });
    }

    fn build_pier(&mut self) {
        let wood = self.bank.mats.wood_dark;
        let wood_l = self.bank.mats.wood;
        // Pilings on both sides of the pier.
        for &py in &[37.35f32, 39.75, 42.15, 44.55, 46.35] {
            for &px in &[9.10f32, 11.90] {
                self.cylinder(px, py, 0.0, 1.18, 0.14, 0.115, 8, wood, [0.90, 0.86, 0.80]);
                self.cylinder(px, py, 1.18, 1.24, 0.16, 0.15, 8, wood_l, [0.88, 0.84, 0.78]);
            }
        }
        // Rope rails between the posts, with a couple of broken spans.
        for (i, &py) in [37.35f32, 39.75, 42.15, 44.55].iter().enumerate() {
            let py1 = [39.75f32, 42.15, 44.55, 46.35][i];
            for &px in &[9.10f32, 11.90] {
                if (i == 1 && px < 10.0) || (i == 2 && px > 11.0) {
                    continue; // missing span tells a small story
                }
                self.tube([px, py + 0.12, 0.96], [px, py1 - 0.12, 0.92], 0.028, 0.028, 5, wood_l, [0.82, 0.78, 0.72]);
                self.tube([px, py + 0.12, 0.64], [px, py1 - 0.12, 0.60], 0.024, 0.024, 5, wood, [0.82, 0.78, 0.72]);
            }
        }
        // Support posts under the bar deck's outer edge.
        for &px in &[7.08f32, 14.92] {
            for &py in &[32.4f32, 34.8, 36.25] {
                self.cylinder(px, py, 0.0, 0.34, 0.12, 0.11, 7, wood, [0.78, 0.74, 0.70]);
            }
        }
    }

    fn build_lamps(&mut self) {
        let steel = self.bank.mats.steel_dark;
        let amber = self.bank.mats.neon_amber;
        let lamp_tint = [1.7, 1.25, 0.72];
        let lamps = self.lamps.clone();
        for &(x, y, z) in &lamps {
            let f = self.world.floor_at(x.floor() as i32, y.floor() as i32);
            if f == FLOOR_TILE || f == FLOOR_METAL {
                // Ceiling fixture.
                self.box3(x, y, z + 0.05, z + 0.16, 0.48, 0.20, 0.0, steel, [0.72, 0.74, 0.74]);
                self.quad_emissive(
                    [[x - 0.22, y + 0.105, z + 0.07], [x + 0.22, y + 0.105, z + 0.07], [x + 0.22, y + 0.105, z + 0.11], [x - 0.22, y + 0.105, z + 0.11]],
                    [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                    amber,
                    lamp_tint,
                );
                continue;
            }
            let base = surface_z(self.world, x, y);
            let top = z - 0.24;
            self.cylinder(x, y, base, top, 0.06, 0.05, 7, steel, [0.82, 0.86, 0.88]);
            self.cylinder(x, y, base, base + 0.16, 0.11, 0.08, 7, steel, [0.74, 0.78, 0.80]);
            // Arm reaching out toward the nearest path (toward the map centre).
            let dx = (11.0 - x) * 0.04 + (24.0 - x) * 0.01;
            let dy = (34.5 - y) * 0.04 + (30.0 - y) * 0.01;
            let dl = (dx * dx + dy * dy).sqrt().max(1e-4);
            let ax = x + dx / dl * 0.34;
            let ay = y + dy / dl * 0.34;
            self.tube([x, y, top], [ax, ay, z + 0.02], 0.032, 0.028, 5, steel, [0.82, 0.86, 0.88]);
            // Lantern cap and glowing globe.
            self.box3(ax, ay, z - 0.02, z + 0.12, 0.30, 0.30, 0.0, steel, [0.64, 0.68, 0.70]);
            self.box3(ax, ay, z - 0.20, z - 0.02, 0.22, 0.22, 0.0, amber, lamp_tint);
            self.shadow_ellipse(x, y, base + 0.01, 0.26, 0.26, 0.38);
        }
    }
}


impl<'a> Builder<'a> {
    fn build_radio_tower(&mut self, x: f32, y: f32) {
        let steel = self.bank.mats.steel;
        let steel_d = self.bank.mats.steel_dark;
        let rust = self.bank.mats.rust;
        let h = 18.5f32;
        let base_half = 1.25f32;
        let top_half = 0.28f32;
        let z0 = 0.0f32;
        // Concrete pad.
        let conc = self.bank.wall[WALL_CONCRETE as usize];
        self.cylinder(x, y, 0.0, 0.35, 1.75, 1.65, 12, conc, [0.86, 0.86, 0.84]);
        let corners = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let corner_at = |t: f32, c: (f32, f32)| -> [f32; 3] {
            let half = base_half + (top_half - base_half) * t;
            [x + c.0 * half, y + c.1 * half, z0 + 0.35 + (h - 0.35) * t]
        };
        for c in corners {
            self.tube(corner_at(0.0, c), corner_at(1.0, c), 0.085, 0.045, 6, steel, [0.86, 0.90, 0.90]);
        }
        let levels = 12;
        for i in 0..levels {
            let t0 = i as f32 / levels as f32;
            let t1 = (i + 1) as f32 / levels as f32;
            for s in 0..4 {
                let c0 = corners[s];
                let c1 = corners[(s + 1) % 4];
                let a = corner_at(t0, c0);
                let b = corner_at(t0, c1);
                let c = corner_at(t1, c1);
                let d = corner_at(t1, c0);
                let brace = if i % 4 == 2 { rust } else { steel_d };
                self.tube(a, c, 0.032, 0.032, 4, brace, [0.82, 0.86, 0.86]);
                self.tube(b, d, 0.030, 0.030, 4, steel, [0.78, 0.82, 0.82]);
                self.tube(a, b, 0.036, 0.036, 4, steel, [0.84, 0.88, 0.88]);
            }
        }
        // Mast, cross arms and the red beacon.
        let top = corner_at(1.0, corners[0]);
        let top_z = top[2];
        self.tube([x, y, top_z - 0.4], [x, y, top_z + 3.4], 0.07, 0.03, 6, steel_d, [0.86, 0.88, 0.88]);
        for (zz, w) in [(top_z + 0.8, 0.9f32), (top_z + 1.5, 0.65), (top_z + 2.2, 0.4)] {
            self.tube([x - w, y, zz], [x + w, y, zz], 0.03, 0.03, 4, steel, [0.84, 0.88, 0.88]);
            self.tube([x, y - w, zz], [x, y + w, zz], 0.03, 0.03, 4, steel, [0.84, 0.88, 0.88]);
        }
        // Two microwave drums on the tower.
        for (zz, off) in [(7.2f32, 0.5f32), (11.5, 0.36)] {
            self.cylinder(x + 0.7, y + 0.2, zz, zz + 0.42, off, off, 8, steel, [0.82, 0.86, 0.86]);
        }
        let red = self.bank.mats.red;
        self.box3(x, y, top_z + 3.4, top_z + 3.65, 0.18, 0.18, 0.0, red, [1.8, 0.34, 0.26]);
        self.glows.push(Glow { x, y, z: top_z + 3.55, radius: 1.05, color: rgb(255, 72, 58), strength: 0.65 });
        self.shadow_ellipse(x, y, 0.36, 2.4, 2.4, 0.36);
    }

    fn build_bridge_ruin(&mut self) {
        let conc = self.bank.wall[WALL_CONCRETE as usize];
        let asphalt = self.bank.floor[FLOOR_ASPHALT as usize];
        let steel = self.bank.mats.steel_dark;
        let rust = self.bank.mats.rust;
        // Three broken spans reaching in from the western horizon.
        let spans: [(f32, f32, f32); 3] = [(-36.0, -25.0, 1.20), (-23.0, -13.0, 1.10), (-10.0, 0.8, 0.96)];
        for &(x0, x1, z) in &spans {
            let len = x1 - x0;
            let cx = (x0 + x1) * 0.5;
            self.box3(cx, 20.0, z - 0.38, z, len, 4.2, 0.0, conc, [0.84, 0.86, 0.88]);
            self.box3(cx, 20.0, z, z + 0.035, len - 0.3, 2.45, 0.0, asphalt, [0.92, 0.90, 0.88]);
            // Guard rail on the near side.
            self.box3(cx, 18.0, z + 0.05, z + 0.62, len, 0.12, 0.0, conc, [0.80, 0.82, 0.84]);
            // Pillars down into the Gulf.
            let mut px = x0 + 2.5;
            while px < x1 - 1.0 {
                self.cylinder(px, 20.0, 0.0, z - 0.38, 0.52, 0.42, 8, conc, [0.78, 0.82, 0.84]);
                px += 5.5;
            }
        }
        // A tilted slab hanging off the broken east end.
        self.quad(
            [[0.8, 18.0, 0.96], [2.9, 18.6, 0.52], [2.9, 21.4, 0.38], [0.8, 22.0, 0.96]],
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            conc,
            [0.82, 0.84, 0.86],
        );
        // Rebar claws.
        for i in 0..5 {
            let yy = 18.5 + i as f32 * 0.75;
            let dz = 0.25 + (i % 2) as f32 * 0.2;
            self.tube([0.8, yy, 0.95], [2.0 + (i % 3) as f32 * 0.25, yy, 0.95 - dz], 0.025, 0.018, 4, rust, [0.88, 0.80, 0.72]);
        }
        let _ = steel;
    }

    fn build_car_wreck(&mut self, x: f32, y: f32) {
        let z = surface_z(self.world, x, y);
        let yaw = -0.42f32;
        let steel = self.bank.mats.steel;
        let glass = self.bank.mats.glass;
        let dark = self.bank.mats.dark;
        let chrome = self.bank.mats.cream;
        let paint = [0.60, 0.98, 0.90];
        let rust = [0.94, 0.70, 0.52];
        // Body and cabin. The boxes are deliberately a little battered.
        self.box3(x, y, z + 0.30, z + 0.88, 2.65, 1.36, yaw, steel, paint);
        self.box3(x - 0.12 * yaw.cos(), y - 0.12 * yaw.sin(), z + 0.88, z + 1.36, 1.38, 1.12, yaw, glass, [0.68, 0.80, 0.82]);
        self.box3(x - 0.12 * yaw.cos(), y - 0.12 * yaw.sin(), z + 1.36, z + 1.44, 1.50, 1.22, yaw, steel, paint);
        // Hood and trunk highlights, bumpers, tail fins.
        self.box3(x + 0.82 * yaw.cos(), y + 0.82 * yaw.sin(), z + 0.88, z + 0.93, 0.86, 1.26, yaw, steel, [0.72, 0.98, 0.90]);
        self.box3(x - 0.95 * yaw.cos(), y - 0.95 * yaw.sin(), z + 0.90, z + 0.96, 0.72, 1.22, yaw, steel, rust);
        self.box3(x + 1.36 * yaw.cos(), y + 1.36 * yaw.sin(), z + 0.42, z + 0.58, 0.12, 1.50, yaw, chrome, [0.82, 0.84, 0.82]);
        self.box3(x - 1.36 * yaw.cos(), y - 1.36 * yaw.sin(), z + 0.42, z + 0.58, 0.12, 1.50, yaw, chrome, [0.82, 0.84, 0.82]);
        // Wheels (one missing, so it sits crooked).
        let (sy, cy) = yaw.sin_cos();
        for (lx, ly, has) in [(0.78f32, 0.70f32, true), (0.78, -0.70, true), (-0.78, 0.70, true), (-0.78, -0.70, false)] {
            if !has {
                continue;
            }
            let wx = x + lx * cy - ly * sy;
            let wy = y + lx * sy + ly * cy;
            self.wheel(wx, wy, z + 0.34, 0.33, 0.20, yaw, dark);
        }
        self.shadow_ellipse(x, y, z + 0.02, 1.7, 1.1, 0.52);
        self.sun_shadow(x, y, z + 0.02, 0.85, 1.9, 0.48);
    }

    fn wheel(&mut self, cx: f32, cy: f32, cz: f32, radius: f32, width: f32, yaw: f32, tex: u16) {
        let (s, c) = yaw.sin_cos();
        let axis = [-s, c, 0.0f32];
        let px = [c, s, 0.0f32];
        let pz = [0.0, 0.0, 1.0];
        let sides = 10;
        let mut a_ring = Vec::with_capacity(sides);
        let mut b_ring = Vec::with_capacity(sides);
        for i in 0..sides {
            let ang = i as f32 / sides as f32 * std::f32::consts::TAU;
            let r0 = [cx + px[0] * ang.cos() * radius + pz[0] * ang.sin() * radius,
                cy + px[1] * ang.cos() * radius + pz[1] * ang.sin() * radius,
                cz + pz[2] * ang.sin() * radius];
            a_ring.push([r0[0] - axis[0] * width * 0.5, r0[1] - axis[1] * width * 0.5, r0[2]]);
            b_ring.push([r0[0] + axis[0] * width * 0.5, r0[1] + axis[1] * width * 0.5, r0[2]]);
        }
        for i in 0..sides {
            let j = (i + 1) % sides;
            self.quad(
                [a_ring[i], a_ring[j], b_ring[j], b_ring[i]],
                [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
                tex,
                [0.70, 0.70, 0.70],
            );
        }
        // Hub caps on both sides.
        for (side, ring) in [(-1.0f32, &a_ring), (1.0, &b_ring)] {
            let hc = [cx + axis[0] * width * 0.5 * side, cy + axis[1] * width * 0.5 * side, cz];
            for i in 0..sides {
                let j = (i + 1) % sides;
                let v0 = Self::flat_v(hc[0], hc[1], hc[2], 0.5, 0.5, [0.36, 0.34, 0.32]);
                let v1 = Self::flat_v(ring[i][0], ring[i][1], ring[i][2], 0.5, 0.5, [0.26, 0.24, 0.24]);
                let v2 = Self::flat_v(ring[j][0], ring[j][1], ring[j][2], 0.5, 0.5, [0.26, 0.24, 0.24]);
                self.tris.push(Tri { v: [v0, v1, v2], tex, emissive: 0.0, anim: 0, cutout: false });
            }
        }
    }

    fn build_wreck_boat(&mut self, x: f32, y: f32) {
        let z = surface_z(self.world, x, y);
        let yaw = -0.24f32;
        let roll = 0.13f32;
        let (ys, yc) = yaw.sin_cos();
        let (rs, rc) = roll.sin_cos();
        let tf = |lx: f32, ly: f32, lz: f32| -> [f32; 3] {
            let ry = ly * rc - lz * rs;
            let rz = ly * rs + lz * rc;
            [x + lx * yc - ry * ys, y + lx * ys + ry * yc, z + rz]
        };
        let hull = self.bank.mats.rust;
        let deck = self.bank.mats.wood;
        let wood_d = self.bank.mats.wood_dark;
        let steel = self.bank.mats.steel;
        let glass = self.bank.mats.glass;
        let cream = self.bank.mats.cream;

        // Hull bottom and top rings (bow points forward at +x).
        let b0 = tf(-2.25, -0.42, 0.08);
        let b1 = tf(2.15, -0.38, 0.08);
        let b2 = tf(2.15, 0.38, 0.08);
        let b3 = tf(-2.25, 0.42, 0.08);
        let t0 = tf(-2.55, -0.95, 1.08);
        let t1 = tf(2.42, -0.92, 1.08);
        let t2 = tf(2.42, 0.92, 1.08);
        let t3 = tf(-2.55, 0.95, 1.08);
        let bow_t = tf(3.15, 0.0, 1.34);
        let bow_b = tf(2.72, 0.0, 0.14);
        // Port, starboard, stern, deck.
        self.quad([b0, b1, t1, t0], [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], hull, [0.94, 0.84, 0.74]);
        self.quad([b2, b3, t3, t2], [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], hull, [0.88, 0.80, 0.72]);
        self.quad([b3, b0, t0, t3], [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], hull, [0.86, 0.80, 0.72]);
        self.quad([t0, t1, t2, t3], [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], deck, [0.92, 0.84, 0.76]);
        // Bow wedge.
        self.quad([b1, bow_b, bow_t, t1], [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], hull, [0.96, 0.82, 0.70]);
        self.quad([bow_b, b2, t2, bow_t], [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], hull, [0.88, 0.78, 0.68]);
        // White sheer stripe along both sides.
        let s0 = tf(-2.5, -0.955, 0.92);
        let s1 = tf(2.4, -0.925, 0.92);
        let s2 = tf(2.4, -0.925, 1.02);
        let s3 = tf(-2.5, -0.955, 1.02);
        self.quad([s0, s1, s2, s3], [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], cream, [0.84, 0.82, 0.78]);
        // Wheelhouse.
        self.obb(&tf, -1.55, -0.35, -0.46, 0.46, 1.08, 2.05, steel, [0.84, 0.88, 0.88]);
        self.obb(&tf, -1.68, -0.22, -0.55, 0.55, 2.05, 2.16, wood_d, [0.84, 0.80, 0.76]);
        // Wheelhouse window (front) and roof rail.
        let w0 = tf(-0.34, -0.32, 1.45);
        let w1 = tf(-0.34, 0.32, 1.45);
        let w2 = tf(-0.34, 0.32, 1.86);
        let w3 = tf(-0.34, -0.32, 1.86);
        self.quad([w0, w1, w2, w3], [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], glass, [0.62, 0.80, 0.84]);
        // Mast and boom.
        let m0 = tf(-0.95, 0.0, 1.1);
        let m1 = tf(-0.95, 0.0, 4.2);
        self.tube(m0, m1, 0.07, 0.045, 6, wood_d, [0.88, 0.84, 0.80]);
        self.tube(tf(-0.95, 0.0, 2.9), tf(1.35, 0.35, 2.25), 0.045, 0.035, 5, wood_d, [0.86, 0.82, 0.78]);
        self.tube(tf(-0.95, 0.0, 3.6), tf(-2.45, 0.0, 2.35), 0.04, 0.03, 5, wood_d, [0.84, 0.80, 0.76]);
        // A tattered net and some crates on deck.
        self.obb(&tf, 0.35, 1.05, -0.48, 0.48, 1.08, 1.52, deck, [0.88, 0.82, 0.76]);
        self.obb(&tf, 1.25, 1.75, -0.35, 0.35, 1.08, 1.38, wood_d, [0.82, 0.76, 0.70]);
        self.shadow_ellipse(x, y, z + 0.03, 3.0, 1.5, 0.46);
    }

    fn obb(&mut self, tf: &impl Fn(f32, f32, f32) -> [f32; 3], x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32, tex: u16, tint: [f32; 3]) {
        let c = |lx: f32, ly: f32, lz: f32| tf(lx, ly, lz);
        let uv = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
        self.quad([c(x0, y0, z0), c(x1, y0, z0), c(x1, y0, z1), c(x0, y0, z1)], uv, tex, tint);
        self.quad([c(x1, y1, z0), c(x0, y1, z0), c(x0, y1, z1), c(x1, y1, z1)], uv, tex, tint);
        self.quad([c(x0, y1, z0), c(x0, y0, z0), c(x0, y0, z1), c(x0, y1, z1)], uv, tex, tint);
        self.quad([c(x1, y0, z0), c(x1, y1, z0), c(x1, y1, z1), c(x1, y0, z1)], uv, tex, tint);
        self.quad([c(x0, y0, z1), c(x1, y0, z1), c(x1, y1, z1), c(x0, y1, z1)], [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], tex, tint);
        self.quad([c(x0, y0, z0), c(x0, y1, z0), c(x1, y1, z0), c(x1, y0, z0)], [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]], tex, tint);
    }

    fn build_static_props(&mut self) {
        let crate_tex = self.bank.mats.wood;
        let barrel_tex = self.bank.mats.steel;
        let wood = self.bank.mats.wood_dark;
        let rust = self.bank.mats.rust;
        let foam = self.bank.mats.foam;
        let cream = self.bank.mats.cream;
        let neon_amber = self.bank.mats.neon_amber;
        let sign_pelican = self.bank.mats.sign_pelican;
        let sign_motel = self.bank.mats.sign_motel;
        let sign_relay = self.bank.mats.sign_relay;
        let mut palm_i = 0u32;
        let statics = self.world.statics.clone();
        for s in &statics {
            match s.spr {
                Spr::Palm0 | Spr::Palm1 | Spr::Palm2 => {
                    let v = match s.spr {
                        Spr::Palm0 => 0,
                        Spr::Palm1 => 1,
                        _ => 2,
                    };
                    self.add_palm(s.x, s.y, v, s.h);
                    palm_i += 1;
                }
                Spr::SignPelican => {
                    self.sign_board(11.5, 31.99, 3.48, 4.4, 1.94, sign_pelican, wood);
                }
                Spr::SignMotel => {
                    self.sign_board(25.5, 31.40, 2.48, 4.6, 2.18, sign_motel, wood);
                }
                Spr::SignRelay => {
                    self.sign_board(38.5, 15.07, 2.28, 3.2, 0.78, sign_relay, wood);
                }
                Spr::RadioTower => {
                    self.build_radio_tower(39.2, 7.4);
                }
                Spr::BridgeRuin => {
                    self.build_bridge_ruin();
                }
                Spr::WreckBoat => {
                    self.build_wreck_boat(31.7, 37.4);
                }
                Spr::RustedCar => {
                    self.build_car_wreck(5.5, 34.5);
                }
                Spr::Crate => {
                    let z = surface_z(self.world, s.x, s.y);
                    self.box3(s.x, s.y, z, z + 0.78, 0.78, 0.78, 0.18, crate_tex, [0.92, 0.84, 0.76]);
                    self.box3(s.x, s.y, z + 0.78, z + 0.83, 0.82, 0.82, 0.18, wood, [0.80, 0.74, 0.68]);
                    self.shadow_ellipse(s.x, s.y, z + 0.01, 0.62, 0.62, 0.42);
                    self.sun_shadow(s.x, s.y, z + 0.01, 0.5, 0.9, 0.34);
                }
                Spr::Barrel => {
                    let z = surface_z(self.world, s.x, s.y);
                    self.cylinder(s.x, s.y, z, z + 0.96, 0.29, 0.27, 10, barrel_tex, [0.62, 0.92, 0.94]);
                    self.cylinder(s.x, s.y, z + 0.20, z + 0.27, 0.31, 0.31, 10, rust, [0.88, 0.80, 0.72]);
                    self.cylinder(s.x, s.y, z + 0.68, z + 0.75, 0.30, 0.30, 10, rust, [0.88, 0.80, 0.72]);
                    self.shadow_ellipse(s.x, s.y, z + 0.01, 0.46, 0.46, 0.44);
                    self.sun_shadow(s.x, s.y, z + 0.01, 0.34, 0.9, 0.34);
                }
                Spr::Buoy => {
                    let z = 0.04f32;
                    self.cylinder(s.x, s.y, z, z + 0.42, 0.34, 0.30, 9, foam, [0.98, 0.82, 0.72]);
                    self.cylinder(s.x, s.y, z + 0.42, z + 0.52, 0.31, 0.26, 9, cream, [0.92, 0.90, 0.84]);
                    self.tube([s.x, s.y, z + 0.5], [s.x, s.y, z + 1.55], 0.045, 0.03, 5, wood, [0.82, 0.78, 0.72]);
                    self.box3(s.x, s.y, z + 1.52, z + 1.70, 0.14, 0.14, 0.0, neon_amber, [1.7, 1.2, 0.7]);
                    self.glows.push(Glow { x: s.x, y: s.y, z: z + 1.62, radius: 0.55, color: rgb(255, 184, 92), strength: 0.46 });
                    self.shadow_ellipse(s.x, s.y, 0.05, 0.55, 0.55, 0.28);
                }
                _ => {}
            }
        }
        let _ = palm_i;
    }

    fn build_ground_cover(&mut self) {
        let grass_tex = self.bank.mats.grass_card;
        for cy in 0..MAP_H as i32 {
            for cx in 0..MAP_W as i32 {
                if self.world.floor_at(cx, cy) != FLOOR_GRASS || self.world.wall_at(cx, cy) != 0 {
                    continue;
                }
                for k in 0..2 {
                    let r1 = hash(cx, cy, 301 + k);
                    let r2 = hash(cx, cy, 311 + k);
                    let r3 = hash(cx, cy, 321 + k);
                    let x = cx as f32 + 0.15 + r1 * 0.7;
                    let y = cy as f32 + 0.15 + r2 * 0.7;
                    let z = surface_z(self.world, x, y);
                    let h = 0.36 + r3 * 0.38;
                    let w = h * 0.95;
                    let a = r1 * 3.1;
                    let (s, c) = a.sin_cos();
                    let dx = c * w * 0.5;
                    let dy = s * w * 0.5;
                    let tint = [0.86, 0.96, 0.78];
                    self.cutout_quad(
                        [[x - dx, y - dy, z], [x + dx, y + dy, z], [x + dx, y + dy, z + h], [x - dx, y - dy, z + h]],
                        [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
                        grass_tex,
                        tint,
                    );
                    let a2 = a + 1.57;
                    let (s2, c2) = a2.sin_cos();
                    let dx2 = c2 * w * 0.5;
                    let dy2 = s2 * w * 0.5;
                    self.cutout_quad(
                        [[x - dx2, y - dy2, z], [x + dx2, y + dy2, z], [x + dx2, y + dy2, z + h], [x - dx2, y - dy2, z + h]],
                        [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
                        grass_tex,
                        tint,
                    );
                }
            }
        }

        // Sandbag nest and road barriers around the relay approach.
        let bag = self.bank.mats.sandbag;
        let z = surface_z(self.world, 36.3, 16.2);
        for (i, &(lx, ly, lz)) in [(0.0f32, 0.0f32, 0.0f32), (0.72, 0.08, 0.0), (0.34, 0.02, 0.28), (-0.36, 0.16, 0.0), (0.1, 0.56, 0.0)].iter().enumerate() {
            let yy = 16.15 + ly;
            let zz = surface_z(self.world, 36.3 + lx, yy);
            self.box3(36.3 + lx, yy, zz + lz, zz + lz + 0.30, 0.72, 0.42, 0.12 * (i as f32 - 1.5), bag, [0.96, 0.90, 0.80]);
        }
        self.shadow_ellipse(36.5, 16.35, z + 0.01, 1.1, 0.65, 0.42);

        let hazard = self.bank.mats.hazard;
        let conc = self.bank.wall[WALL_CONCRETE as usize];
        for (bx, by, yaw) in [(28.6f32, 17.35f32, 0.18f32), (31.4, 14.65, -0.12), (35.0, 17.55, 0.05)] {
            let z = surface_z(self.world, bx, by);
            self.box3(bx, by, z, z + 0.72, 1.55, 0.34, yaw, conc, [0.86, 0.86, 0.84]);
            self.box3(bx, by, z + 0.72, z + 0.82, 1.58, 0.37, yaw, hazard, [0.96, 0.92, 0.84]);
            self.shadow_ellipse(bx, by, z + 0.01, 1.0, 0.42, 0.44);
            self.sun_shadow(bx, by, z + 0.01, 0.4, 1.1, 0.32);
        }
        // Driftwood and sea purslane along the beach.
        let drift = self.bank.mats.wood_dark;
        for (dx, dy, yaw, len) in [(15.2f32, 38.2f32, 0.7f32, 1.5f32), (27.8, 36.6, -0.3, 1.8), (7.4, 37.6, 1.1, 1.2)] {
            let z = surface_z(self.world, dx, dy);
            self.box3(dx, dy, z, z + 0.12, len, 0.16, yaw, drift, [0.82, 0.78, 0.72]);
            self.shadow_ellipse(dx, dy, z + 0.01, len * 0.6, 0.25, 0.34);
        }
    }
}

#[inline]
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[inline]
fn normalize(a: [f32; 3]) -> [f32; 3] {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-6);
    [a[0] / l, a[1] / l, a[2] / l]
}

pub fn build(world: &World, tex: &Textures, sprites: &Sprites) -> Scene {
    let bank = Bank::build(tex, sprites);
    let water_tex = bank.mats.water;
    let shadow_tex = bank.mats.shadow;
    let mut b = Builder::new(world, bank);
    b.build_water();
    b.build_terrain();
    b.build_walls();
    b.build_ceilings();
    b.build_building_details();
    b.build_pier();
    b.build_lamps();
    b.build_static_props();
    b.build_ground_cover();
    Scene {
        tris: b.tris,
        texs: b.bank.texs,
        shadows: b.shadows,
        glows: b.glows,
        water_tex,
        shadow_tex,
    }
}
