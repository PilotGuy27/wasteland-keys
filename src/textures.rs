//! Procedurally generated 64x64 textures for walls, floors and ceilings.
//! No image files are shipped: every surface in the game is painted in code.

use crate::canvas::{mix, rgb, rgba, shade, Canvas};

pub const TEX: usize = 64;

pub const WALL_CLAPBOARD: u8 = 1;
pub const WALL_CORRUGATED: u8 = 2;
pub const WALL_STUCCO: u8 = 3;
pub const WALL_MOTEL_WINDOW: u8 = 4;
pub const WALL_BAMBOO: u8 = 5;
pub const WALL_CONCRETE: u8 = 6;
pub const WALL_RELAY: u8 = 7;

pub const FLOOR_SAND: u8 = 0;
pub const FLOOR_BOARDWALK: u8 = 1;
pub const FLOOR_ASPHALT: u8 = 2;
pub const FLOOR_WATER: u8 = 3;
pub const FLOOR_TILE: u8 = 4;
pub const FLOOR_GRASS: u8 = 5;
pub const FLOOR_METAL: u8 = 6;

#[inline]
pub fn hash_u32(x: u32, y: u32, seed: u32) -> u32 {
    let mut h = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(1_442_695_041));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

#[inline]
pub fn hashf(x: i32, y: i32, seed: u32) -> f32 {
    (hash_u32(x as u32, y as u32, seed) & 0xFFFF) as f32 / 65535.0
}

/// Smooth-ish value noise on an integer lattice.
#[inline]
pub fn vnoise(x: f32, y: f32, seed: u32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let fx = x - xi as f32;
    let fy = y - yi as f32;
    let a = hashf(xi, yi, seed);
    let b = hashf(xi + 1, yi, seed);
    let c = hashf(xi, yi + 1, seed);
    let d = hashf(xi + 1, yi + 1, seed);
    let u = fx * fx * (3.0 - 2.0 * fx);
    let v = fy * fy * (3.0 - 2.0 * fy);
    let top = a + (b - a) * u;
    let bot = c + (d - c) * u;
    top + (bot - top) * v
}

pub struct Textures {
    walls: Vec<Canvas>,
    floors: Vec<Canvas>,
    ceil_tile: Canvas,
    ceil_metal: Canvas,
}

impl Textures {
    pub fn build() -> Self {
        let mut walls = Vec::new();
        walls.push(Canvas::new(TEX, TEX)); // 0 unused
        walls.push(clapboard());
        walls.push(corrugated());
        walls.push(stucco());
        walls.push(motel_window());
        walls.push(bamboo());
        walls.push(concrete());
        walls.push(relay_hull());

        let mut floors = Vec::new();
        floors.push(sand());
        floors.push(boardwalk());
        floors.push(asphalt());
        floors.push(water());
        floors.push(interior_tile());
        floors.push(grass());
        floors.push(metal_grate());

        Textures {
            walls,
            floors,
            ceil_tile: ceiling(false),
            ceil_metal: ceiling(true),
        }
    }

    #[inline]
    pub fn wall(&self, id: u8) -> &Canvas {
        let idx = (id as usize).min(self.walls.len() - 1).max(1);
        &self.walls[idx]
    }

    #[inline]
    pub fn floor(&self, id: u8) -> &Canvas {
        let idx = (id as usize).min(self.floors.len() - 1);
        &self.floors[idx]
    }

    #[inline]
    pub fn ceiling(&self, metal: bool) -> &Canvas {
        if metal {
            &self.ceil_metal
        } else {
            &self.ceil_tile
        }
    }
}

fn clapboard() -> Canvas {
    let mut c = Canvas::new(TEX, TEX);
    for y in 0..TEX {
        let plank = (y / 8) as u32;
        let ly = y % 8;
        let plank_tone = hashf(plank as i32, 3, 11);
        for x in 0..TEX {
            let base = mix(rgb(34, 104, 100), rgb(132, 181, 167), plank_tone * 0.85);
            let grain = vnoise(x as f32 * 0.55, y as f32 * 1.7 + plank as f32 * 9.0, 23);
            let mut col = shade(base, 0.78 + grain * 0.32);
            // Peeling paint exposing grey timber.
            let peel = vnoise(x as f32 * 0.12, y as f32 * 0.35, 41 + plank);
            if peel > 0.62 {
                let k = ((peel - 0.62) * 3.6).clamp(0.0, 0.85);
                col = mix(col, rgb(112, 98, 80), k);
            }
            // Paint sun-bleach near the top, dark grime near the bottom.
            if ly == 0 {
                col = shade(col, 0.52);
            } else if ly == 7 {
                col = shade(col, 0.7);
            }
            if y > 50 {
                col = mix(col, rgb(42, 52, 46), 0.35);
            }
            if hashf(x as i32, y as i32, 7 + plank) > 0.992 {
                col = shade(col, 0.5);
            }
            c.put(x as i32, y as i32, col);
        }
    }
    // Rust drips and a chalky pelican scrawl suggestion.
    for i in 0..5 {
        let rx = 6 + i * 13;
        let len = 10 + (hash_u32(i as u32, 2, 5) % 22) as i32;
        for ry in 0..len {
            c.blend(rx, ry + 2, rgba(140, 72, 40, (70 - ry * 2).max(0) as u8));
            c.blend(rx + 1, ry + 2, rgba(120, 60, 36, (50 - ry).max(0) as u8));
        }
    }
    c
}

fn corrugated() -> Canvas {
    let mut c = Canvas::new(TEX, TEX);
    for y in 0..TEX {
        for x in 0..TEX {
            let ridge = ((x as f32 / TEX as f32) * std::f32::consts::TAU * 8.0).sin() * 0.5 + 0.5;
            let patina = vnoise(x as f32 * 0.12, y as f32 * 0.12, 71);
            let streak = vnoise(x as f32 * 0.9, y as f32 * 0.08, 73);
            let base = mix(rgb(94, 47, 28), rgb(178, 96, 48), patina);
            let mut col = shade(base, 0.6 + ridge * 0.52);
            col = mix(col, rgb(56, 48, 43), (streak * 0.5).clamp(0.0, 0.5));
            if ridge > 0.93 {
                col = mix(col, rgb(220, 140, 76), 0.25);
            }
            if y % 23 == 0 && x % 8 < 3 {
                col = shade(col, 0.48);
            }
            c.put(x as i32, y as i32, col);
        }
    }
    c
}

fn stucco() -> Canvas {
    let mut c = Canvas::new(TEX, TEX);
    for y in 0..TEX {
        for x in 0..TEX {
            let m = vnoise(x as f32 * 0.16, y as f32 * 0.16, 5) * 0.65
                + vnoise(x as f32 * 0.6, y as f32 * 0.6, 9) * 0.35;
            let base = mix(rgb(74, 143, 133), rgb(190, 178, 146), m * 0.85);
            let mut col = shade(base, 0.9 + (hashf(x as i32, y as i32, 3) - 0.5) * 0.12);
            // Faded coral paint patch.
            let patch = vnoise(x as f32 * 0.07, y as f32 * 0.07, 77);
            if patch > 0.62 {
                col = mix(col, rgb(190, 116, 98), 0.33);
            }
            // Rising damp.
            let damp = (y as f32 / TEX as f32 - 0.72).max(0.0) * 3.2;
            col = mix(col, rgb(44, 72, 64), (damp + vnoise(x as f32 * 0.3, y as f32 * 0.3, 14) * 0.2 * damp).min(0.65));
            if y < 3 {
                col = shade(col, 0.75);
            }
            c.put(x as i32, y as i32, col);
        }
    }
    let crack = rgba(36, 54, 48, 150);
    c.line(6, 2, 13, 20, crack);
    c.line(13, 20, 9, 36, crack);
    c.line(9, 36, 16, 52, crack);
    c.line(40, 30, 52, 37, crack);
    c.line(52, 37, 57, 55, crack);
    c.line(24, 56, 31, 63, crack);
    c
}

fn motel_window() -> Canvas {
    let mut c = stucco();
    // Shutters
    for sx in [4i32, 51i32] {
        c.rect(sx, 11, 9, 36, rgb(36, 78, 74));
        for yy in 0..6 {
            c.rect(sx + 1, 14 + yy * 6, 7, 2, rgb(74, 124, 114));
        }
    }
    // Frame
    c.rect(13, 10, 38, 38, rgb(28, 42, 40));
    c.rect(15, 12, 34, 34, rgb(64, 84, 76));
    // Glass
    for y in 12..46 {
        for x in 15..49 {
            let t = (x - 15) as f32 / 34.0 + (y - 12) as f32 / 34.0 * 0.5;
            let mut col = mix(rgb(13, 38, 44), rgb(42, 92, 92), (t * 0.6).min(1.0));
            // dirty reflected light
            if ((x + y) % 23) < 4 {
                col = mix(col, rgb(116, 164, 148), 0.25);
            }
            c.put(x, y, col);
        }
    }
    // Broken panes / dark holes
    c.rect(34, 16, 11, 12, rgb(5, 12, 14));
    c.rect(17, 34, 9, 9, rgb(6, 12, 14));
    // Cracked glass shards
    c.line(33, 16, 27, 28, rgba(170, 210, 196, 170));
    c.line(27, 28, 34, 28, rgba(170, 210, 196, 170));
    c.line(17, 34, 26, 43, rgba(170, 210, 196, 140));
    // Mullions
    c.rect(31, 12, 2, 34, rgb(34, 46, 42));
    c.rect(15, 28, 34, 2, rgb(34, 46, 42));
    // Sill & stains
    c.rect(11, 47, 42, 4, rgb(152, 134, 104));
    c.rect(11, 51, 42, 2, rgb(42, 48, 42));
    for i in 0..4 {
        let x = 18 + i * 8;
        c.rect(x, 53, 2, 7, rgba(128, 64, 38, 110));
    }
    c
}

fn bamboo() -> Canvas {
    let mut c = Canvas::new(TEX, TEX);
    for y in 0..TEX {
        for x in 0..TEX {
            let slat = (x / 8) as u32;
            let lx = x % 8;
            let tone = hashf(slat as i32, 9, 31);
            let base = mix(rgb(58, 37, 24), rgb(108, 70, 40), tone);
            let mut col = shade(base, 0.86 + vnoise(x as f32 * 1.4, y as f32 * 0.15, 19) * 0.28);
            if lx == 0 {
                col = shade(col, 0.38);
            } else if lx == 7 {
                col = shade(col, 0.68);
            } else if lx == 2 {
                col = shade(col, 1.14);
            }
            // Bamboo nodes.
            let node = (slat as i32 * 13 + 17) % 29;
            if y as i32 % 29 == node || y as i32 % 29 == node + 1 {
                col = shade(col, 0.62);
            }
            // Warm lantern glow from above.
            let glow = 1.0 - (y as f32 / TEX as f32);
            col = mix(col, rgb(190, 120, 58), glow * 0.15);
            c.put(x as i32, y as i32, col);
        }
    }
    c
}

fn concrete() -> Canvas {
    let mut c = Canvas::new(TEX, TEX);
    for y in 0..TEX {
        for x in 0..TEX {
            let m = vnoise(x as f32 * 0.2, y as f32 * 0.2, 61) * 0.7 + vnoise(x as f32 * 0.8, y as f32 * 0.8, 63) * 0.3;
            let base = mix(rgb(74, 82, 78), rgb(128, 130, 116), m);
            let mut col = shade(base, 0.92 + (hashf(x as i32, y as i32, 65) - 0.5) * 0.14);
            // Coral flecks in the aggregate.
            if hashf(x as i32, y as i32, 67) > 0.978 {
                col = rgb(196, 126, 108);
            }
            if hashf(x as i32, y as i32, 68) > 0.988 {
                col = rgb(100, 146, 130);
            }
            if y > 54 {
                col = mix(col, rgb(48, 72, 54), 0.4);
            }
            c.put(x as i32, y as i32, col);
        }
    }
    let crack = rgba(26, 38, 36, 170);
    c.line(10, 0, 22, 28, crack);
    c.line(22, 28, 14, 48, crack);
    c.line(14, 48, 30, 64, crack);
    c.line(44, 8, 56, 24, crack);
    c
}

fn relay_hull() -> Canvas {
    let mut c = Canvas::new(TEX, TEX);
    for y in 0..TEX {
        for x in 0..TEX {
            let plate = ((y / 32) * 2 + (x / 32)) as u32;
            let tone = hashf(plate as i32, 4, 83);
            let base = mix(rgb(44, 72, 74), rgb(86, 112, 108), tone);
            let mut col = shade(base, 0.88 + vnoise(x as f32 * 0.35, y as f32 * 0.35, 85) * 0.22);
            // Seams
            if x % 32 == 0 || y % 32 == 0 {
                col = shade(col, 0.48);
            }
            // Panel bevel
            if x % 32 == 1 || y % 32 == 1 {
                col = shade(col, 1.16);
            }
            // Hazard stripe along the base.
            if y >= 52 && y <= 62 {
                let stripe = ((x + y) / 8) % 2 == 0;
                col = if stripe { rgb(210, 153, 56) } else { rgb(24, 32, 34) };
                if vnoise(x as f32 * 0.4, y as f32 * 0.4, 87) > 0.58 {
                    col = mix(col, rgb(86, 58, 40), 0.55);
                }
            }
            c.put(x as i32, y as i32, col);
        }
    }
    // Rivets.
    for &(rx, ry) in &[(4, 4), (28, 4), (4, 28), (28, 28), (36, 4), (60, 4), (36, 28), (60, 28), (4, 36), (28, 36), (36, 36), (60, 36)] {
        c.circle(rx as f32, ry as f32, 1.8, rgb(22, 34, 36));
        c.circle(rx as f32 - 0.5, ry as f32 - 0.5, 0.8, rgb(126, 152, 146));
    }
    // Leak streaks.
    for &(sx, len) in &[(12i32, 18i32), (24, 10), (46, 22), (54, 14)] {
        for yy in 0..len {
            c.blend(sx, 33 + yy, rgba(128, 68, 38, (90 - yy * 3).max(0) as u8));
        }
    }
    c
}

fn sand() -> Canvas {
    let mut c = Canvas::new(TEX, TEX);
    for y in 0..TEX {
        for x in 0..TEX {
            let m = vnoise(x as f32 * 0.12, y as f32 * 0.12, 101) * 0.6
                + vnoise(x as f32 * 0.55, y as f32 * 0.55, 103) * 0.4;
            let ripple = ((x as f32 * 0.13 + y as f32 * 0.31 + m * 3.0).sin() * 0.5 + 0.5) * 0.16;
            let base = mix(rgb(128, 106, 76), rgb(198, 170, 126), m + ripple);
            let mut col = shade(base, 0.9 + (hashf(x as i32, y as i32, 107) - 0.5) * 0.22);
            let speck = hashf(x as i32, y as i32, 109);
            if speck > 0.986 {
                col = rgb(224, 198, 172);
            } else if speck < 0.014 {
                col = rgb(142, 94, 82);
            }
            c.put(x as i32, y as i32, col);
        }
    }
    c
}

fn boardwalk() -> Canvas {
    let mut c = Canvas::new(TEX, TEX);
    for y in 0..TEX {
        for x in 0..TEX {
            let plank = (x / 16) as u32;
            let lx = x % 16;
            let tone = hashf(plank as i32, 13, 111);
            let base = mix(rgb(92, 58, 36), rgb(148, 100, 62), tone);
            let grain = vnoise(x as f32 * 1.8, y as f32 * 0.16, 113 + plank);
            let mut col = shade(base, 0.82 + grain * 0.36);
            if lx == 0 {
                col = shade(col, 0.32);
            } else if lx == 15 {
                col = shade(col, 0.62);
            } else if lx == 1 {
                col = shade(col, 1.12);
            }
            // Butt joints and nails.
            let joint = (plank as i32 * 19 + 11) % 64;
            if (y as i32 - joint).abs() <= 1 {
                col = shade(col, 0.5);
            }
            if (lx == 3 || lx == 12) && ((y as i32 - joint).rem_euclid(64) < 3 || (y as i32 - joint).rem_euclid(64) > 60) {
                col = rgb(38, 34, 32);
            }
            // Salt bleach and worn traffic.
            if vnoise(x as f32 * 0.12, y as f32 * 0.12, 115) > 0.64 {
                col = mix(col, rgb(176, 156, 124), 0.25);
            }
            c.put(x as i32, y as i32, col);
        }
    }
    c
}

fn asphalt() -> Canvas {
    let mut c = Canvas::new(TEX, TEX);
    for y in 0..TEX {
        for x in 0..TEX {
            let m = vnoise(x as f32 * 0.25, y as f32 * 0.25, 121);
            let base = mix(rgb(38, 42, 44), rgb(74, 72, 68), m);
            let mut col = shade(base, 0.88 + (hashf(x as i32, y as i32, 123) - 0.5) * 0.3);
            // Sand blown over the road surface.
            let patch = vnoise(x as f32 * 0.1, y as f32 * 0.1, 125);
            if patch > 0.64 {
                col = mix(col, rgb(150, 128, 92), (patch - 0.64) * 1.6);
            }
            c.put(x as i32, y as i32, col);
        }
    }
    let crack = rgba(16, 20, 22, 190);
    c.line(0, 18, 16, 26, crack);
    c.line(16, 26, 32, 22, crack);
    c.line(32, 22, 48, 34, crack);
    c.line(48, 34, 64, 30, crack);
    c.line(22, 22, 28, 48, crack);
    c.line(28, 48, 20, 64, crack);
    c.line(50, 2, 54, 18, crack);
    // Faded paint scuff.
    for x in 8..24 {
        for y in 48..53 {
            if hashf(x, y, 127) > 0.35 {
                c.blend(x as i32, y as i32, rgba(206, 164, 62, 110));
            }
        }
    }
    c
}

fn water() -> Canvas {
    let mut c = Canvas::new(TEX, TEX);
    let tau = std::f32::consts::TAU;
    for y in 0..TEX {
        for x in 0..TEX {
            let u = x as f32 / TEX as f32;
            let v = y as f32 / TEX as f32;
            let w1 = (tau * (2.0 * u + v)).sin();
            let w2 = (tau * (-u + 3.0 * v + 0.25)).sin();
            let w3 = (tau * (3.0 * u - 2.0 * v + 0.6)).sin();
            let wave = (w1 * 0.5 + w2 * 0.3 + w3 * 0.2) * 0.5 + 0.5;
            let base = mix(rgb(9, 40, 47), rgb(31, 92, 94), wave);
            let mut col = base;
            if wave > 0.72 {
                col = mix(col, rgb(102, 164, 154), (wave - 0.72) * 1.8);
            }
            if hashf(x as i32, y as i32, 131) > 0.992 {
                col = rgb(208, 216, 184);
            }
            // Subtle horizon warmth caught in the swell.
            col = mix(col, rgb(190, 112, 74), (v * 0.10).min(0.12));
            c.put(x as i32, y as i32, col);
        }
    }
    c
}

fn interior_tile() -> Canvas {
    let mut c = Canvas::new(TEX, TEX);
    for y in 0..TEX {
        for x in 0..TEX {
            let tile_x = x / 32;
            let tile_y = y / 32;
            let lx = x % 32;
            let ly = y % 32;
            let checker = (tile_x + tile_y) % 2 == 0;
            let base = if checker { rgb(156, 138, 108) } else { rgb(128, 86, 72) };
            let m = vnoise(x as f32 * 0.3, y as f32 * 0.3, 141);
            let mut col = shade(base, 0.82 + m * 0.3);
            if lx == 0 || ly == 0 {
                col = rgb(34, 38, 36);
            } else if lx == 1 || ly == 1 {
                col = shade(col, 1.15);
            }
            // Grime in the corners of tiles.
            let edge = (lx.min(31 - lx).min(ly).min(31 - ly)) as f32;
            if edge < 5.0 {
                col = mix(col, rgb(38, 44, 38), (5.0 - edge) / 5.0 * 0.4);
            }
            c.put(x as i32, y as i32, col);
        }
    }
    let crack = rgba(20, 26, 26, 170);
    c.line(36, 4, 46, 16, crack);
    c.line(46, 16, 40, 28, crack);
    c.line(8, 40, 22, 52, crack);
    c
}

fn grass() -> Canvas {
    let mut c = Canvas::new(TEX, TEX);
    for y in 0..TEX {
        for x in 0..TEX {
            let m = vnoise(x as f32 * 0.16, y as f32 * 0.16, 151);
            let base = mix(rgb(46, 62, 38), rgb(96, 108, 58), m);
            let blade = vnoise(x as f32 * 1.6, y as f32 * 0.3, 153);
            let mut col = shade(base, 0.82 + blade * 0.34);
            let sand_patch = vnoise(x as f32 * 0.09, y as f32 * 0.09, 155);
            if sand_patch > 0.66 {
                col = mix(col, rgb(150, 126, 88), (sand_patch - 0.66) * 1.5);
            }
            c.put(x as i32, y as i32, col);
        }
    }
    c
}

fn metal_grate() -> Canvas {
    let mut c = Canvas::new(TEX, TEX);
    for y in 0..TEX {
        for x in 0..TEX {
            let gx = x % 16;
            let gy = y % 16;
            let plate = ((x / 16) + (y / 16)) % 2 == 0;
            let base = if plate { rgb(46, 58, 60) } else { rgb(36, 48, 50) };
            let mut col = shade(base, 0.9 + vnoise(x as f32 * 0.5, y as f32 * 0.5, 161) * 0.2);
            if gx == 0 || gy == 0 {
                col = rgb(16, 24, 26);
            } else if gx == 1 || gy == 1 {
                col = shade(col, 1.22);
            }
            // Diamond plate studs.
            if gx >= 5 && gx <= 10 && gy >= 5 && gy <= 10 && ((gx + gy) % 3 == 0) {
                col = shade(col, 1.3);
            }
            if hashf(x as i32, y as i32, 163) > 0.985 {
                col = mix(col, rgb(144, 86, 48), 0.7);
            }
            c.put(x as i32, y as i32, col);
        }
    }
    // One hazard corner.
    for y in 52..64 {
        for x in 44..64 {
            let stripe = ((x + y) / 5) % 2 == 0;
            let mut col = if stripe { rgb(202, 150, 56) } else { rgb(24, 30, 32) };
            if vnoise(x as f32 * 0.45, y as f32 * 0.45, 165) > 0.55 {
                col = mix(col, rgb(58, 58, 52), 0.5);
            }
            c.put(x as i32, y as i32, col);
        }
    }
    c
}

fn ceiling(metal: bool) -> Canvas {
    let mut c = Canvas::new(TEX, TEX);
    for y in 0..TEX {
        for x in 0..TEX {
            let m = vnoise(x as f32 * 0.22, y as f32 * 0.22, 171);
            let base = if metal { mix(rgb(18, 30, 32), rgb(40, 54, 56), m) } else { mix(rgb(34, 34, 32), rgb(72, 68, 60), m) };
            let mut col = base;
            if metal {
                if x % 16 == 0 || y % 16 == 0 {
                    col = rgb(8, 14, 16);
                } else if x % 16 == 1 || y % 16 == 1 {
                    col = shade(col, 1.25);
                }
            } else if (x / 32 + y / 32) % 2 == 0 {
                col = shade(col, 0.82);
            }
            if (x % 32 == 0) || (y % 32 == 0) {
                col = shade(col, 0.55);
            }
            c.put(x as i32, y as i32, col);
        }
    }
    c
}
