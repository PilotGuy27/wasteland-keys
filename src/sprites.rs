//! Every billboard sprite, sign, container and the first-person weapon is
//! painted here at startup using simple pixel-art primitives. No image assets.

use crate::canvas::{rgb, rgba, shade, Canvas};

pub const INK: u32 = 0xFF0B1416;

/// A billboard queued for the 3D renderer.
#[derive(Clone, Debug)]
pub struct SpriteDraw {
    pub spr: Spr,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub z: f32,
    /// 0..1 white-hot hit flash.
    pub flash: f32,
    /// 0..1 opacity (used for fading corpses and spawning enemies).
    pub alpha: f32,
}

impl SpriteDraw {
    pub fn world(spr: Spr, x: f32, y: f32, w: f32, h: f32, z: f32) -> Self {
        SpriteDraw { spr, x, y, w, h, z, flash: 0.0, alpha: 1.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spr {
    Mama,
    Drowned0,
    Drowned1,
    Rustclaw0,
    Rustclaw1,
    Palm0,
    Palm1,
    Palm2,
    SignPelican,
    SignMotel,
    SignRelay,
    Terminal,
    Lockbox,
    Cooler,
    Footlocker,
    RadioTower,
    RustedCar,
    WreckBoat,
    BridgeRuin,
    Crate,
    Barrel,
    Buoy,
}

impl Spr {
    pub const ALL: [Spr; 22] = [
        Spr::Mama,
        Spr::Drowned0,
        Spr::Drowned1,
        Spr::Rustclaw0,
        Spr::Rustclaw1,
        Spr::Palm0,
        Spr::Palm1,
        Spr::Palm2,
        Spr::SignPelican,
        Spr::SignMotel,
        Spr::SignRelay,
        Spr::Terminal,
        Spr::Lockbox,
        Spr::Cooler,
        Spr::Footlocker,
        Spr::RadioTower,
        Spr::RustedCar,
        Spr::WreckBoat,
        Spr::BridgeRuin,
        Spr::Crate,
        Spr::Barrel,
        Spr::Buoy,
    ];

    pub fn index(self) -> usize {
        match self {
            Spr::Mama => 0,
            Spr::Drowned0 => 1,
            Spr::Drowned1 => 2,
            Spr::Rustclaw0 => 3,
            Spr::Rustclaw1 => 4,
            Spr::Palm0 => 5,
            Spr::Palm1 => 6,
            Spr::Palm2 => 7,
            Spr::SignPelican => 8,
            Spr::SignMotel => 9,
            Spr::SignRelay => 10,
            Spr::Terminal => 11,
            Spr::Lockbox => 12,
            Spr::Cooler => 13,
            Spr::Footlocker => 14,
            Spr::RadioTower => 15,
            Spr::RustedCar => 16,
            Spr::WreckBoat => 17,
            Spr::BridgeRuin => 18,
            Spr::Crate => 19,
            Spr::Barrel => 20,
            Spr::Buoy => 21,
        }
    }
}

pub struct Sprites {
    items: Vec<Canvas>,
}

impl Sprites {
    pub fn build() -> Self {
        let mut items = Vec::with_capacity(Spr::ALL.len());
        for id in Spr::ALL {
            items.push(make(id));
        }
        Sprites { items }
    }

    #[inline]
    pub fn get(&self, id: Spr) -> &Canvas {
        &self.items[id.index()]
    }
}

fn make(id: Spr) -> Canvas {
    match id {
        Spr::Mama => mama(),
        Spr::Drowned0 => drowned(false),
        Spr::Drowned1 => drowned(true),
        Spr::Rustclaw0 => rustclaw(false),
        Spr::Rustclaw1 => rustclaw(true),
        Spr::Palm0 => palm(0),
        Spr::Palm1 => palm(1),
        Spr::Palm2 => palm(2),
        Spr::SignPelican => sign_pelican(),
        Spr::SignMotel => sign_motel(),
        Spr::SignRelay => sign_relay(),
        Spr::Terminal => terminal(),
        Spr::Lockbox => lockbox(),
        Spr::Cooler => cooler(),
        Spr::Footlocker => footlocker(),
        Spr::RadioTower => radio_tower(),
        Spr::RustedCar => rusted_car(),
        Spr::WreckBoat => wreck_boat(),
        Spr::BridgeRuin => bridge_ruin(),
        Spr::Crate => crate_box(),
        Spr::Barrel => barrel(),
        Spr::Buoy => buoy(),
    }
}

fn stroke(c: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, w: f32, color: u32) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let steps = (dx.abs().max(dy.abs()) * 2.0).ceil().max(1.0) as i32;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        c.circle(x0 + dx * t, y0 + dy * t, w * 0.5, color);
    }
}

fn limb(c: &mut Canvas, pts: &[(f32, f32)], w: f32, color: u32) {
    for seg in pts.windows(2) {
        stroke(c, seg[0].0, seg[0].1, seg[1].0, seg[1].1, w, color);
    }
}

fn fill_poly(c: &mut Canvas, pts: &[(f32, f32)], color: u32) {
    if pts.len() < 3 {
        return;
    }
    let min_y = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor() as i32;
    let max_y = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() as i32;
    for y in min_y.max(0)..=max_y.min(c.h as i32 - 1) {
        let sy = y as f32 + 0.5;
        let mut xs: Vec<f32> = Vec::new();
        for i in 0..pts.len() {
            let (x1, y1) = pts[i];
            let (x2, y2) = pts[(i + 1) % pts.len()];
            if (y1 <= sy && y2 > sy) || (y2 <= sy && y1 > sy) {
                let t = (sy - y1) / (y2 - y1);
                xs.push(x1 + (x2 - x1) * t);
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mut k = 0;
        while k + 1 < xs.len() {
            let a = xs[k].round() as i32;
            let b = xs[k + 1].round() as i32;
            for x in a.min(b)..=a.max(b) {
                c.blend(x, y, color);
            }
            k += 2;
        }
    }
}

fn bezier(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    (
        u * u * p0.0 + 2.0 * u * t * p1.0 + t * t * p2.0,
        u * u * p0.1 + 2.0 * u * t * p1.1 + t * t * p2.1,
    )
}

// ---------------------------------------------------------------- characters

fn mama() -> Canvas {
    let mut c = Canvas::new(64, 96);
    let dark = rgb(14, 24, 25);
    let teal = rgb(47, 127, 120);
    let teal_d = rgb(25, 80, 76);
    let teal_l = rgb(94, 168, 154);
    let skin = rgb(146, 100, 70);
    let skin_d = rgb(118, 78, 54);
    let skin_l = rgb(170, 122, 88);

    // Boots and legs behind the dress.
    c.rect(22, 80, 10, 14, dark);
    c.rect(35, 80, 10, 14, dark);
    c.rect(23, 82, 7, 10, rgb(62, 48, 40));
    c.rect(36, 82, 7, 10, rgb(62, 48, 40));
    c.rect(21, 91, 12, 5, rgb(24, 22, 21));
    c.rect(35, 91, 12, 5, rgb(24, 22, 21));

    // Torso and skirt silhouette.
    c.ellipse(32.0, 55.0, 21.0, 23.0, dark);
    c.ellipse(32.0, 69.0, 24.0, 19.0, dark);
    c.ellipse(32.0, 55.0, 19.0, 22.0, teal);
    c.ellipse(32.0, 69.0, 22.0, 17.0, teal);
    c.ellipse(22.0, 61.0, 7.0, 18.0, teal_d);
    c.ellipse(42.0, 54.0, 6.0, 14.0, teal_l);
    // Hem stitching and frayed edge.
    for x in (14..=50).step_by(4) {
        c.rect(x, 82, 2, 2, rgb(214, 198, 160));
    }

    // Apron.
    c.ellipse(32.0, 66.0, 11.0, 19.0, rgb(210, 193, 154));
    c.rect(22, 52, 20, 5, rgb(228, 212, 174));
    c.rect(24, 56, 16, 2, rgb(166, 146, 110));
    for (sx, sy, r) in [(36, 58, 2.2f32), (30, 72, 1.8), (38, 76, 2.0), (27, 63, 1.4)] {
        c.circle(sx as f32, sy as f32, r, rgba(84, 116, 102, 170));
    }
    c.rect(28, 74, 8, 6, rgb(190, 170, 130));
    c.rect(28, 74, 8, 1, rgb(146, 126, 96));

    // Left arm, hand on hip.
    stroke(&mut c, 16.0, 47.0, 10.0, 61.0, 9.5, dark);
    stroke(&mut c, 16.0, 47.0, 10.0, 61.0, 7.5, teal_d);
    stroke(&mut c, 10.0, 61.0, 16.0, 74.0, 7.5, dark);
    stroke(&mut c, 10.0, 61.0, 16.0, 74.0, 5.6, skin);
    c.circle(16.0, 75.0, 4.4, skin_d);
    c.circle(16.0, 74.6, 3.2, skin_l);

    // Right arm holding a bottle of home-brewed something.
    stroke(&mut c, 48.0, 47.0, 56.0, 58.0, 9.5, dark);
    stroke(&mut c, 48.0, 47.0, 56.0, 58.0, 7.5, teal);
    stroke(&mut c, 56.0, 58.0, 50.0, 67.0, 7.5, dark);
    stroke(&mut c, 56.0, 58.0, 50.0, 67.0, 5.6, skin);
    c.rect(46, 56, 7, 19, dark);
    c.rect(47, 59, 5, 15, rgb(170, 106, 50));
    c.rect(48, 55, 3, 5, rgb(110, 66, 34));
    c.rect(48, 61, 1, 8, rgba(255, 222, 152, 180));
    c.circle(50.0, 68.0, 3.8, skin_d);
    c.circle(50.0, 67.6, 2.7, skin_l);

    // Neck and face.
    c.ellipse(32.0, 35.0, 9.0, 8.0, dark);
    c.ellipse(32.0, 28.0, 12.0, 13.0, dark);
    c.ellipse(32.0, 28.5, 10.5, 11.5, skin);
    c.ellipse(33.0, 27.0, 8.5, 9.5, skin_l);
    // Grey curls poking out beneath the hat.
    for (hx, hy, hr) in [(20.5, 29.5, 4.4f32), (43.5, 29.5, 4.4), (21.5, 35.0, 3.4), (42.5, 35.0, 3.4), (24.0, 39.0, 2.6), (40.0, 39.0, 2.6)] {
        c.circle(hx, hy, hr, rgb(166, 166, 156));
        c.circle(hx - 0.8, hy - 0.8, hr * 0.55, rgb(204, 202, 188));
    }
    // Face.
    c.rect(26, 26, 4, 2, rgb(34, 26, 22));
    c.rect(34, 26, 4, 2, rgb(34, 26, 22));
    c.rect(25, 24, 5, 1, rgb(56, 40, 32));
    c.rect(34, 24, 5, 1, rgb(56, 40, 32));
    c.rect(31, 27, 2, 4, skin_d);
    c.rect(28, 33, 8, 1, rgb(76, 38, 34));
    c.rect(29, 34, 6, 1, rgb(190, 150, 128));
    c.rect(24, 31, 2, 1, rgba(170, 86, 70, 150));
    c.rect(38, 31, 2, 1, rgba(170, 86, 70, 150));

    // Shell necklace.
    for sx in [26i32, 31, 36] {
        c.circle(sx as f32, 45.0, 2.2, rgb(42, 38, 32));
        c.circle(sx as f32, 44.6, 1.5, rgb(238, 226, 196));
    }

    // Straw sun hat.
    c.ellipse(32.0, 18.5, 28.0, 8.2, dark);
    c.ellipse(32.0, 18.0, 26.5, 6.8, rgb(202, 164, 96));
    c.ellipse(32.0, 17.0, 25.0, 5.6, rgb(224, 190, 122));
    c.ellipse(32.0, 11.5, 14.5, 10.0, dark);
    c.ellipse(32.0, 11.5, 13.0, 8.5, rgb(204, 166, 98));
    c.ellipse(31.0, 10.0, 10.5, 6.5, rgb(230, 200, 132));
    c.rect(20, 15, 24, 3, rgb(246, 118, 150));
    c.rect(21, 15, 22, 1, rgb(255, 166, 186));
    c.ellipse(32.0, 21.5, 22.0, 2.0, rgba(84, 58, 32, 130));
    // A flower tucked into the band.
    c.circle(44.0, 14.0, 3.2, rgb(14, 24, 25));
    c.circle(44.0, 14.0, 2.2, rgb(255, 208, 120));
    c.circle(44.0, 14.0, 0.9, rgb(226, 101, 74));
    c
}

fn drowned(phase: bool) -> Canvas {
    let mut c = Canvas::new(64, 96);
    let dark = rgb(12, 24, 24);
    let skin = rgb(112, 136, 112);
    let skin_d = rgb(68, 88, 72);
    let skin_l = rgb(144, 166, 136);
    let vest = rgb(190, 86, 52);
    let vest_l = rgb(226, 122, 74);
    let vest_d = rgb(120, 52, 34);

    // Ragged trousers and bare feet.
    let (l_leg, r_leg): ((f32, f32), (f32, f32)) = if phase { ((24.0, 92.0), (42.0, 92.0)) } else { ((29.0, 92.0), (35.0, 92.0)) };
    limb(&mut c, &[(27.0, 66.0), (l_leg.0, l_leg.1)], 10.0, dark);
    limb(&mut c, &[(38.0, 66.0), (r_leg.0, r_leg.1)], 10.0, dark);
    limb(&mut c, &[(27.0, 67.0), (l_leg.0, l_leg.1 - 1.0)], 7.4, rgb(40, 68, 68));
    limb(&mut c, &[(38.0, 67.0), (r_leg.0, r_leg.1 - 1.0)], 7.4, rgb(40, 68, 68));
    c.ellipse(l_leg.0 + 1.0, l_leg.1 + 1.0, 6.0, 3.2, dark);
    c.ellipse(r_leg.0 + 1.0, r_leg.1 + 1.0, 6.0, 3.2, dark);
    c.ellipse(l_leg.0 + 1.0, l_leg.1 + 0.6, 4.4, 2.2, skin_d);
    c.ellipse(r_leg.0 + 1.0, r_leg.1 + 0.6, 4.4, 2.2, skin_d);
    // Torn cuffs.
    c.rect(24, 78, 8, 2, rgba(112, 136, 112, 150));
    c.rect(34, 78, 8, 2, rgba(112, 136, 112, 150));

    // Hunched torso.
    c.ellipse(33.0, 52.0, 17.0, 21.0, dark);
    c.ellipse(33.0, 52.0, 14.0, 18.5, skin);
    c.ellipse(29.0, 49.0, 6.0, 12.0, skin_l);
    c.ellipse(39.0, 56.0, 6.0, 11.0, skin_d);
    // Ribs.
    c.rect(26, 55, 10, 1, rgba(40, 58, 48, 170));
    c.rect(27, 58, 9, 1, rgba(40, 58, 48, 170));
    // Tattered orange life vest.
    fill_poly(&mut c, &[(20.0, 40.0), (31.0, 39.0), (31.0, 64.0), (22.0, 62.0), (17.0, 52.0)], dark);
    fill_poly(&mut c, &[(21.5, 41.5), (30.0, 40.5), (30.0, 62.0), (23.0, 60.0), (19.0, 52.0)], vest);
    fill_poly(&mut c, &[(35.0, 40.0), (46.0, 42.0), (48.0, 52.0), (44.0, 63.0), (35.0, 64.0)], dark);
    fill_poly(&mut c, &[(36.0, 41.5), (45.0, 43.2), (46.4, 52.0), (43.0, 61.5), (36.0, 62.0)], vest);
    c.rect(22, 45, 8, 2, vest_l);
    c.rect(37, 45, 8, 2, vest_l);
    c.rect(22, 55, 7, 2, vest_d);
    c.rect(38, 56, 7, 2, vest_d);
    // Buckle and rips.
    c.rect(31, 48, 4, 4, rgb(40, 42, 38));
    c.rect(32, 49, 2, 2, rgb(210, 178, 96));
    fill_poly(&mut c, &[(28.0, 58.0), (34.0, 56.0), (33.0, 64.0), (29.0, 62.0)], skin_d);

    // Arms and claws.
    if phase {
        limb(&mut c, &[(21.0, 44.0), (8.0, 58.0), (13.0, 72.0)], 8.4, dark);
        limb(&mut c, &[(21.0, 44.0), (8.0, 58.0), (13.0, 72.0)], 6.0, skin);
        limb(&mut c, &[(45.0, 44.0), (56.0, 60.0), (49.0, 73.0)], 8.4, dark);
        limb(&mut c, &[(45.0, 44.0), (56.0, 60.0), (49.0, 73.0)], 6.0, skin);
        for (hx, hy) in [(13.0f32, 73.0f32), (49.0, 74.0)] {
            c.circle(hx, hy, 4.2, dark);
            c.circle(hx, hy, 3.0, skin_d);
            stroke(&mut c, hx - 2.0, hy + 2.0, hx - 3.5, hy + 6.0, 1.8, rgb(30, 46, 38));
            stroke(&mut c, hx + 1.0, hy + 2.0, hx + 1.5, hy + 6.0, 1.8, rgb(30, 46, 38));
        }
    } else {
        limb(&mut c, &[(21.0, 44.0), (9.0, 54.0), (3.0, 62.0)], 8.4, dark);
        limb(&mut c, &[(21.0, 44.0), (9.0, 54.0), (3.0, 62.0)], 6.0, skin);
        limb(&mut c, &[(45.0, 44.0), (56.0, 53.0), (61.0, 63.0)], 8.4, dark);
        limb(&mut c, &[(45.0, 44.0), (56.0, 53.0), (61.0, 63.0)], 6.0, skin);
        for (hx, hy) in [(3.0f32, 63.0f32), (61.0, 64.0)] {
            c.circle(hx, hy, 4.2, dark);
            c.circle(hx, hy, 3.0, skin_d);
            stroke(&mut c, hx, hy, hx - 3.0, hy + 5.0, 1.8, rgb(30, 46, 38));
            stroke(&mut c, hx + 1.0, hy, hx + 3.0, hy + 5.0, 1.8, rgb(30, 46, 38));
        }
    }
    // Ragged sleeve stubs.
    c.ellipse(20.0, 45.0, 4.4, 5.2, dark);
    c.ellipse(20.0, 45.0, 3.2, 4.0, vest_d);
    c.ellipse(46.0, 45.0, 4.4, 5.2, dark);
    c.ellipse(46.0, 45.0, 3.2, 4.0, vest_d);

    // Head, tilted slightly toward the player.
    let hx = if phase { 33.0 } else { 35.0 };
    c.ellipse(hx, 29.0, 12.5, 14.0, dark);
    c.ellipse(hx, 29.5, 10.5, 12.0, skin);
    c.ellipse(hx - 2.0, 26.0, 6.0, 7.0, skin_l);
    // Sunken cheeks and brow.
    c.ellipse(hx - 5.0, 32.0, 4.0, 5.0, skin_d);
    c.ellipse(hx + 5.0, 32.0, 4.0, 5.0, skin_d);
    c.rect((hx - 7.5) as i32, 25, 6, 2, rgb(34, 48, 40));
    c.rect((hx + 2.5) as i32, 25, 6, 2, rgb(34, 48, 40));
    // Glowing eyes.
    c.rect((hx - 6.0) as i32, 27, 4, 3, rgb(70, 62, 26));
    c.rect((hx + 2.0) as i32, 27, 4, 3, rgb(70, 62, 26));
    c.rect((hx - 5.0) as i32, 28, 2, 2, rgb(255, 226, 96));
    c.rect((hx + 3.0) as i32, 28, 2, 2, rgb(255, 226, 96));
    // Mouth.
    c.ellipse(hx, 38.0, 4.5, 2.8, rgb(24, 26, 22));
    c.rect((hx - 3.0) as i32, 36, 2, 1, rgb(210, 200, 170));
    c.rect((hx + 1.0) as i32, 36, 2, 1, rgb(210, 200, 170));
    // Hair: wet seaweed strands.
    let weed = rgb(28, 74, 52);
    let weed_l = rgb(46, 104, 74);
    stroke(&mut c, hx - 6.0, 19.0, hx - 12.0, 36.0, 2.8, dark);
    stroke(&mut c, hx - 6.0, 19.0, hx - 12.0, 36.0, 1.6, weed);
    stroke(&mut c, hx - 2.0, 17.0, hx - 7.0, 40.0, 3.0, dark);
    stroke(&mut c, hx - 2.0, 17.0, hx - 7.0, 40.0, 1.8, weed_l);
    stroke(&mut c, hx + 3.0, 16.0, hx + 10.0, 37.0, 2.8, dark);
    stroke(&mut c, hx + 3.0, 16.0, hx + 10.0, 37.0, 1.6, weed);
    stroke(&mut c, hx + 6.0, 18.0, hx + 13.0, 30.0, 2.4, dark);
    c.ellipse(hx, 18.0, 10.5, 4.0, dark);
    c.ellipse(hx, 18.0, 9.0, 2.8, rgb(38, 86, 60));
    // Kelp draped on the shoulder.
    stroke(&mut c, 45.0, 39.0, 51.0, 57.0, 2.6, dark);
    stroke(&mut c, 45.0, 39.0, 51.0, 57.0, 1.5, weed_l);
    c
}

fn rustclaw(phase: bool) -> Canvas {
    let mut c = Canvas::new(100, 76);
    let dark = rgb(34, 14, 11);
    let leg_d = rgb(82, 34, 22);
    let leg = rgb(142, 62, 36);
    let shell = rgb(184, 76, 44);
    let shell_hi = rgb(226, 118, 66);
    let shell_lt = rgb(246, 158, 96);
    let cream = rgb(238, 224, 192);

    // Six armoured legs.
    let leg_sets: [&[(f32, f32)]; 6] = if phase {
        [
            &[(32.0, 44.0), (8.0, 52.0), (6.0, 70.0)],
            &[(35.0, 49.0), (14.0, 60.0), (2.0, 72.0)],
            &[(40.0, 53.0), (22.0, 64.0), (18.0, 73.0)],
            &[(68.0, 44.0), (92.0, 52.0), (94.0, 70.0)],
            &[(65.0, 49.0), (86.0, 60.0), (98.0, 72.0)],
            &[(60.0, 53.0), (78.0, 64.0), (82.0, 73.0)],
        ]
    } else {
        [
            &[(32.0, 44.0), (10.0, 46.0), (4.0, 64.0)],
            &[(35.0, 49.0), (16.0, 56.0), (10.0, 72.0)],
            &[(40.0, 53.0), (26.0, 62.0), (24.0, 73.0)],
            &[(68.0, 44.0), (90.0, 46.0), (96.0, 64.0)],
            &[(65.0, 49.0), (84.0, 56.0), (90.0, 72.0)],
            &[(60.0, 53.0), (74.0, 62.0), (76.0, 73.0)],
        ]
    };
    for pts in leg_sets.iter() {
        limb(&mut c, pts, 7.4, dark);
    }
    for pts in leg_sets.iter() {
        limb(&mut c, pts, 4.8, leg_d);
    }
    for pts in leg_sets.iter() {
        let a = pts[0];
        let b = pts[1];
        stroke(&mut c, a.0, a.1, (a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5, 2.0, leg);
        let e = pts[2];
        c.circle(e.0, e.1, 2.2, dark);
    }

    // Claws on jointed arms.
    let (lc, rc): ((f32, f32), (f32, f32)) = if phase { ((15.0, 34.0), (85.0, 32.0)) } else { ((12.0, 24.0), (88.0, 23.0)) };
    limb(&mut c, &[(36.0, 40.0), (lc.0 + 5.0, lc.1 + 7.0)], 11.0, dark);
    limb(&mut c, &[(36.0, 40.0), (lc.0 + 5.0, lc.1 + 7.0)], 7.4, leg_d);
    limb(&mut c, &[(64.0, 40.0), (rc.0 - 5.0, rc.1 + 7.0)], 11.0, dark);
    limb(&mut c, &[(64.0, 40.0), (rc.0 - 5.0, rc.1 + 7.0)], 7.4, leg_d);
    crab_claw(&mut c, lc.0, lc.1, -1.0, shell, shell_hi, shell_lt, dark);
    crab_claw(&mut c, rc.0, rc.1, 1.0, shell, shell_hi, shell_lt, dark);

    // Carapace with shadow underneath.
    c.ellipse(50.0, 47.0, 28.0, 7.0, rgba(16, 8, 8, 190));
    c.ellipse(50.0, 38.0, 31.0, 17.0, dark);
    c.ellipse(50.0, 37.0, 29.0, 15.0, shell);
    c.ellipse(46.0, 31.0, 21.0, 8.0, shell_hi);
    c.ellipse(44.0, 29.0, 12.0, 4.0, shell_lt);
    // Segmented ridges.
    for off in [-12.0f32, 0.0, 12.0] {
        stroke(&mut c, 50.0 + off - 8.0, 32.0, 50.0 + off, 47.0, 2.6, rgba(102, 40, 24, 150));
    }
    stroke(&mut c, 28.0, 39.0, 72.0, 39.0, 1.6, rgba(102, 40, 24, 120));

    // Spikes on the shell ridge.
    for (x0, x1, x2, yb, yt) in [(36.0f32, 32.0, 44.0, 26.0f32, 15.0f32), (50.0, 46.0, 58.0, 22.0, 10.0), (64.0, 66.0, 72.0, 26.0, 15.0)] {
        fill_poly(&mut c, &[(x0, yb), (x1, yt), (x2, yb + 1.0)], dark);
        fill_poly(&mut c, &[(x0 + 2.0, yb - 2.0), (x1 + 2.0, yt + 4.0), (x2 - 2.0, yb - 1.0)], shell_hi);
    }

    // Eyes on little stalks.
    for ex in [41.0f32, 59.0] {
        c.rect((ex - 2.0) as i32, 23, 4, 5, dark);
        c.circle(ex, 22.5, 3.2, dark);
        c.circle(ex, 22.5, 2.0, rgb(255, 216, 88));
        c.circle(ex + 0.5, 22.7, 0.9, rgb(36, 20, 14));
    }
    // Barnacles.
    for (bx, by, br) in [(33.0f32, 43.0f32, 2.6f32), (41.0, 50.0, 2.0), (59.0, 45.0, 3.0), (67.0, 41.0, 2.2), (50.0, 42.0, 1.6), (46.0, 35.0, 1.8)] {
        c.circle(bx, by, br + 0.8, rgba(70, 28, 18, 200));
        c.circle(bx, by, br, cream);
        c.circle(bx - 0.6, by - 0.6, br * 0.4, rgb(255, 246, 222));
    }
    // Mouth foam.
    for (fx, fy, fr) in [(47.0f32, 51.0f32, 2.2f32), (52.0, 53.0, 2.6), (56.0, 50.0, 1.8), (50.0, 55.5, 1.5)] {
        c.circle(fx, fy, fr, rgba(232, 232, 210, 200));
    }
    c
}

fn crab_claw(c: &mut Canvas, cx: f32, cy: f32, dir: f32, shell: u32, hi: u32, lt: u32, dark: u32) {
    // Palm.
    c.ellipse(cx, cy, 11.5, 8.8, dark);
    c.ellipse(cx, cy, 9.8, 7.2, shell);
    c.ellipse(cx - dir * 2.0, cy - 2.0, 5.0, 3.2, hi);
    // Upper pincer.
    let ux = cx + dir * 9.0;
    let uy = cy - 5.0;
    c.ellipse(ux, uy, 9.8, 4.8, dark);
    c.ellipse(ux, uy, 8.2, 3.4, shell);
    c.ellipse(ux + dir * 1.0, uy - 1.0, 4.2, 1.3, hi);
    // Lower pincer.
    let lx = cx + dir * 8.0;
    let ly = cy + 4.6;
    c.ellipse(lx, ly, 8.6, 4.0, dark);
    c.ellipse(lx, ly, 7.0, 2.7, shell);
    c.ellipse(lx + dir * 1.0, ly + 0.6, 3.2, 1.0, lt);
    // Gap between the pincers.
    stroke(c, cx + dir * 3.0, cy, cx + dir * 18.0, cy - 0.4, 1.8, dark);
    // Barnacle.
    c.circle(cx - dir * 2.0, cy + 1.0, 1.6, rgb(238, 224, 192));
}

// -------------------------------------------------------------------- foliage

fn frond(c: &mut Canvas, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), leaf: u32, rib: u32) {
    let mut prev = p0;
    for i in 1..=16 {
        let t = i as f32 / 16.0;
        let p = bezier(p0, p1, p2, t);
        let w = 2.8 * (1.0 - t * 0.6);
        stroke(c, prev.0, prev.1, p.0, p.1, w, rib);
        if i % 2 == 0 && i < 16 {
            let dx = p.0 - prev.0;
            let dy = p.1 - prev.1;
            let len = (dx * dx + dy * dy).sqrt().max(0.001);
            let tx = dx / len;
            let ty = dy / len;
            let nx = -ty;
            let ny = tx;
            let leaf_len = 11.5 * (1.0 - t * 0.5);
            let side = if (i / 2) % 2 == 0 { 1.0 } else { -1.0 };
            let tip = (p.0 + nx * side * leaf_len + tx * leaf_len * 0.45, p.1 + ny * side * leaf_len + ty * leaf_len * 0.45);
            stroke(c, p.0, p.1, tip.0, tip.1, 2.5, leaf);
            stroke(c, tip.0, tip.1, tip.0 + tx * 4.0, tip.1 + ty * 4.0 + 2.6, 1.8, leaf);
            // A second, shorter leaflet hanging off the rib on the other side.
            let tip2 = (p.0 - nx * side * leaf_len * 0.55 - tx * 2.0, p.1 - ny * side * leaf_len * 0.55 + 2.0);
            stroke(c, p.0, p.1, tip2.0, tip2.1, 2.0, leaf);
        }
        prev = p;
    }
    // Tip.
    c.circle(p2.0, p2.1, 1.5, rib);
}

fn palm(variant: u8) -> Canvas {
    let mut c = Canvas::new(110, 150);
    let dark = rgb(10, 22, 18);
    let trunk_d = rgb(34, 28, 22);
    let trunk = rgb(62, 48, 34);
    let trunk_l = rgb(96, 76, 52);
    let leaf_dark = rgb(12, 38, 30);
    let leaf = rgb(22, 64, 48);
    let leaf_l = rgb(36, 88, 64);
    let dead = rgb(112, 78, 44);

    let (top, ctrl): ((f32, f32), (f32, f32)) = match variant {
        0 => ((46.0, 40.0), (60.0, 96.0)),
        1 => ((64.0, 38.0), (50.0, 94.0)),
        _ => ((56.0, 54.0), (64.0, 102.0)),
    };
    let base = (56.0, 148.0);

    // Trunk: dark silhouette, then bark with pale rings.
    let steps = 28;
    let mut prev = base;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let p = bezier(base, ctrl, top, t);
        stroke(&mut c, prev.0, prev.1, p.0, p.1, 10.5 - 4.2 * t, dark);
        prev = p;
    }
    prev = base;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let p = bezier(base, ctrl, top, t);
        let w = 8.0 - 3.2 * t;
        let col = if i % 3 == 0 { trunk_l } else if i % 3 == 1 { trunk } else { trunk_d };
        stroke(&mut c, prev.0, prev.1, p.0, p.1, w, col);
        prev = p;
    }
    // Coconuts and crown.
    let (tx, ty) = top;
    c.circle(tx, ty, 7.0, dark);
    c.circle(tx, ty, 5.2, rgb(38, 34, 26));
    c.circle(tx - 5.5, ty + 4.0, 3.8, dark);
    c.circle(tx - 5.5, ty + 4.0, 2.8, rgb(72, 52, 32));
    c.circle(tx + 5.5, ty + 5.0, 3.4, dark);
    c.circle(tx + 5.5, ty + 5.0, 2.4, rgb(58, 42, 28));

    // Fronds. A couple of dead brown ones hang below the crown.
    frond(&mut c, (tx, ty), (tx + 26.0, ty + 16.0), (tx + 24.0, ty + 42.0), dead, shade(dead, 0.7));
    frond(&mut c, (tx, ty), (tx - 26.0, ty + 14.0), (tx - 20.0, ty + 38.0), shade(dead, 0.82), shade(dead, 0.6));
    frond(&mut c, (tx, ty), (tx + 26.0, ty - 28.0), (tx + 48.0, ty - 10.0), leaf_dark, leaf);
    frond(&mut c, (tx, ty), (tx + 36.0, ty - 6.0), (tx + 48.0, ty + 22.0), leaf, leaf_dark);
    frond(&mut c, (tx, ty), (tx - 26.0, ty - 30.0), (tx - 48.0, ty - 14.0), leaf_dark, leaf);
    frond(&mut c, (tx, ty), (tx - 36.0, ty - 4.0), (tx - 46.0, ty + 24.0), leaf, leaf_dark);
    frond(&mut c, (tx, ty), (tx - 8.0, ty - 34.0), (tx - 20.0, ty - 46.0), leaf_l, leaf);
    frond(&mut c, (tx, ty), (tx + 10.0, ty - 34.0), (tx + 22.0, ty - 44.0), leaf, leaf_dark);
    frond(&mut c, (tx, ty), (tx + 2.0, ty - 34.0), (tx + 6.0, ty - 50.0), leaf_l, leaf_dark);
    c
}

// ---------------------------------------------------------------------- signs

fn sign_pelican() -> Canvas {
    let mut c = Canvas::new(200, 88);
    let bg = rgb(7, 19, 21);
    let teal = rgb(52, 148, 136);
    let hi = rgb(158, 232, 214);
    let amber = rgb(255, 179, 71);
    c.rect(0, 0, 200, 88, rgb(8, 16, 18));
    c.rect_outline(0, 0, 200, 88, 3, teal);
    c.rect_outline(5, 5, 190, 78, 1, rgba(52, 148, 136, 150));
    // Glow layers behind the neon letters.
    c.text_center(100, 14, "SALTY PELICAN", shade(teal, 0.66), 2);
    c.text_center(99, 12, "SALTY PELICAN", rgba(158, 232, 214, 70), 2);
    c.text_center(100, 12, "SALTY PELICAN", hi, 2);
    // A tired "closed" strip of tape over one letter, a little story detail.
    c.rect(146, 8, 14, 5, rgba(226, 212, 178, 170));
    c.rect(148, 10, 10, 1, rgba(120, 106, 80, 190));
    c.text_center(100, 34, "COLD BEER - BAIT - RAD-X", amber, 1);
    c.text_center(100, 46, "EST. 2077 * PELICAN CAY * MILE 47", rgb(142, 190, 178), 1);
    c.text_center(100, 58, "OPEN LATE IF THE TIDE ALLOWS", rgb(126, 138, 132), 1);
    // Marlin silhouette under the text.
    let fish = rgb(226, 101, 74);
    c.ellipse(86.0, 74.0, 12.0, 4.0, fish);
    fill_poly(&mut c, &[(74.0, 74.0), (64.0, 69.0), (66.0, 74.0), (64.0, 79.0), (74.0, 76.0)], fish);
    fill_poly(&mut c, &[(88.0, 71.0), (94.0, 65.0), (98.0, 72.0)], fish);
    fill_poly(&mut c, &[(96.0, 74.0), (116.0, 74.0), (100.0, 77.0)], fish);
    c.circle(81.0, 73.0, 1.0, bg);
    // String of little bulbs along the bottom.
    for i in 0..16 {
        let x = 16 + i * 11;
        c.circle(x as f32, 82.0, 1.8, rgb(110, 84, 40));
        c.circle(x as f32, 82.0, 1.1, amber);
    }
    c
}

fn sign_motel() -> Canvas {
    let mut c = Canvas::new(186, 88);
    let pink = rgb(255, 118, 150);
    let pink_d = rgb(160, 62, 84);
    c.rect(0, 0, 186, 88, rgb(10, 15, 18));
    c.rect_outline(0, 0, 186, 88, 3, pink_d);
    c.rect_outline(5, 5, 176, 78, 1, rgba(255, 118, 150, 120));
    // Broken arrow accent.
    stroke(&mut c, 26.0, 16.0, 34.0, 24.0, 3.0, pink_d);
    stroke(&mut c, 26.0, 24.0, 34.0, 16.0, 3.0, pink_d);
    c.text_center(97, 14, "CORAL COURT", shade(pink, 0.56), 2);
    c.text_center(96, 12, "CORAL COURT", rgba(255, 158, 180, 80), 2);
    c.text_center(97, 12, "CORAL COURT", pink, 2);
    // Two dead letters, because the sign has seen better decades.
    c.rect(144, 12, 7, 14, rgba(10, 15, 18, 120));
    c.text_center(97, 34, "VACANCY * COLOR TV * ICE", rgb(255, 207, 122), 1);
    c.text_center(97, 46, "ROOMS BY NIGHT - NO REFUNDS", rgb(148, 176, 168), 1);
    c.text_center(97, 58, "LOW TIDE RATES * CASH ONLY", rgb(122, 134, 130), 1);
    // Sunburst and a little coral branch.
    let amber = rgb(223, 154, 62);
    for a in 0..7 {
        let ang = -1.25 + a as f32 * 0.42;
        let x1 = 30.0 + ang.cos() * 10.0;
        let y1 = 73.0 + ang.sin() * 10.0;
        stroke(&mut c, 30.0, 73.0, x1, y1, 1.8, amber);
    }
    c.circle(30.0, 73.0, 3.4, amber);
    stroke(&mut c, 150.0, 82.0, 150.0, 68.0, 2.4, pink_d);
    stroke(&mut c, 150.0, 74.0, 142.0, 68.0, 2.2, pink_d);
    stroke(&mut c, 150.0, 72.0, 158.0, 67.0, 2.2, pink_d);
    c
}

fn sign_relay() -> Canvas {
    let mut c = Canvas::new(204, 50);
    c.rect(0, 0, 204, 50, rgb(20, 35, 37));
    c.rect_outline(0, 0, 204, 50, 2, rgb(74, 104, 102));
    // Hazard chevrons at both ends.
    for side in 0..2 {
        let x0 = if side == 0 { 4 } else { 180 };
        for i in 0..12 {
            let x = x0 + i * 2;
            let col = if i % 2 == 0 { rgb(202, 150, 56) } else { rgb(20, 28, 30) };
            c.rect(x, 6, 2, 38, col);
        }
    }
    c.rect(30, 4, 144, 42, rgb(14, 25, 27));
    c.rect_outline(30, 4, 144, 42, 1, rgba(134, 214, 197, 110));
    c.text_center(102, 9, "SUGARLOAF RELAY", rgb(232, 214, 170), 2);
    c.text_center(102, 30, "CIVIL DEFENSE NODE 47", rgb(255, 179, 71), 1);
    c
}

// ----------------------------------------------------------------- objects

fn terminal() -> Canvas {
    let mut c = Canvas::new(64, 84);
    let dark = rgb(8, 20, 20);
    let steel = rgb(34, 60, 62);
    let steel_l = rgb(64, 96, 94);
    let green = rgb(94, 246, 150);
    // CRT halo.
    c.rect(6, 4, 52, 38, rgba(60, 200, 128, 26));
    c.rect(10, 8, 44, 38, dark);
    c.rect(12, 10, 40, 34, rgb(22, 46, 44));
    c.rect(15, 12, 34, 28, rgb(4, 18, 14));
    c.rect(17, 14, 30, 24, rgb(8, 30, 22));
    // Screen text.
    for (i, w) in [22i32, 16, 26, 12, 20].iter().enumerate() {
        c.rect(19, 17 + i as i32 * 4, *w, 1, rgba(110, 255, 160, (200 - i as i32 * 18) as u8));
    }
    c.rect(21, 33, 5, 3, rgba(255, 196, 92, 220));
    c.rect(17, 14, 30, 1, rgba(255, 255, 255, 26));
    // Cabinet.
    c.rect(16, 42, 32, 40, dark);
    c.rect(18, 42, 28, 37, steel);
    c.rect(18, 42, 28, 3, steel_l);
    c.rect(20, 48, 24, 2, rgb(14, 26, 28));
    c.rect(20, 53, 24, 11, rgb(18, 34, 36));
    for row in 0..2 {
        for col in 0..8 {
            let key = if (row + col) % 3 == 0 { rgb(210, 170, 90) } else { rgb(84, 108, 104) };
            c.rect(21 + col * 3, 54 + row * 4, 2, 3, key);
        }
    }
    c.rect(22, 67, 20, 1, steel_l);
    c.rect(22, 70, 16, 1, rgba(64, 96, 94, 180));
    c.circle(42.0, 70.0, 1.8, rgb(255, 104, 86));
    c.circle(36.0, 70.0, 1.6, rgb(255, 200, 96));
    // Rust and cabling.
    c.rect(18, 74, 3, 6, rgba(128, 66, 38, 170));
    c.rect(43, 58, 2, 8, rgba(128, 66, 38, 120));
    stroke(&mut c, 46.0, 78.0, 58.0, 82.0, 2.0, rgb(12, 18, 18));
    stroke(&mut c, 18.0, 78.0, 8.0, 82.0, 2.0, rgb(12, 18, 18));
    c
}

fn lockbox() -> Canvas {
    let mut c = Canvas::new(64, 48);
    let dark = rgb(10, 16, 16);
    let body = rgb(72, 94, 82);
    let body_l = rgb(110, 134, 116);
    c.rect(8, 12, 48, 32, dark);
    c.rect(10, 22, 44, 20, body);
    c.rect(10, 12, 44, 11, dark);
    c.rect(12, 14, 40, 8, body_l);
    c.rect(12, 14, 40, 2, shade(body_l, 1.2));
    c.rect(10, 22, 44, 2, shade(body, 0.5));
    // Hinges, lock plate, keypad.
    c.rect(14, 20, 5, 4, dark);
    c.rect(45, 20, 5, 4, dark);
    c.rect(38, 26, 12, 13, dark);
    c.rect(40, 28, 8, 9, rgb(30, 44, 42));
    for r in 0..3 {
        for k in 0..3 {
            c.rect(41 + k * 2, 29 + r * 3, 1, 1, rgb(255, 200, 96));
        }
    }
    c.rect(16, 30, 16, 3, dark);
    c.rect(17, 30, 14, 1, body_l);
    c.text(12, 35, "CC-07", rgb(222, 208, 174), 1);
    // Dents and rust.
    c.rect(30, 24, 4, 2, shade(body, 0.7));
    c.rect(50, 38, 3, 4, rgba(128, 66, 38, 180));
    c.rect(12, 40, 2, 4, rgba(128, 66, 38, 160));
    c
}

fn cooler() -> Canvas {
    let mut c = Canvas::new(64, 48);
    let dark = rgb(12, 18, 20);
    let body = rgb(218, 214, 202);
    let body_d = rgb(170, 168, 158);
    let lid = rgb(202, 86, 62);
    let lid_l = rgb(238, 122, 92);
    c.rect(10, 16, 44, 26, dark);
    c.rect(12, 24, 40, 16, body);
    c.rect(12, 24, 6, 16, body_d);
    c.rect(50, 24, 2, 16, body_d);
    c.rect(10, 10, 44, 12, dark);
    c.rect(12, 11, 40, 9, lid);
    c.rect(12, 11, 40, 3, lid_l);
    c.rect(12, 21, 40, 2, shade(lid, 0.6));
    // Handle and latch.
    c.rect(22, 7, 20, 3, dark);
    c.rect(24, 7, 16, 1, rgb(120, 100, 82));
    c.rect(28, 24, 8, 6, dark);
    c.rect(30, 25, 4, 4, rgb(190, 174, 118));
    // Salt and rust.
    c.rect(15, 34, 3, 4, rgba(128, 66, 38, 150));
    c.rect(46, 30, 2, 6, rgba(128, 66, 38, 130));
    c.rect(20, 36, 6, 1, rgba(120, 120, 110, 150));
    c
}

fn footlocker() -> Canvas {
    let mut c = Canvas::new(64, 48);
    let dark = rgb(10, 16, 14);
    let body = rgb(78, 92, 62);
    let body_l = rgb(112, 128, 86);
    c.rect(8, 14, 48, 30, dark);
    fill_poly(&mut c, &[(10.0, 14.0), (54.0, 14.0), (50.0, 24.0), (14.0, 24.0)], body_l);
    c.rect(10, 24, 44, 18, body);
    c.rect(10, 24, 44, 2, shade(body, 0.55));
    // Metal bands.
    for bx in [16, 42] {
        c.rect(bx, 14, 6, 28, dark);
        c.rect(bx + 1, 15, 4, 26, rgb(96, 110, 106));
        c.rect(bx + 1, 15, 1, 26, rgb(144, 160, 152));
    }
    c.rect(27, 23, 10, 10, dark);
    c.rect(29, 25, 6, 6, rgb(188, 158, 96));
    c.rect(31, 27, 2, 3, dark);
    c.rect(20, 36, 4, 2, rgba(128, 66, 38, 160));
    c.rect(46, 30, 2, 5, rgba(128, 66, 38, 150));
    c
}

fn crate_box() -> Canvas {
    let mut c = Canvas::new(48, 44);
    let dark = rgb(16, 16, 14);
    let wood = rgb(122, 88, 54);
    let wood_l = rgb(166, 124, 78);
    c.rect(4, 8, 40, 34, dark);
    c.rect(6, 10, 36, 30, wood);
    for y in [18, 28] {
        c.rect(6, y, 36, 2, shade(wood, 0.55));
    }
    for x in [6, 22, 38] {
        c.rect(x, 10, 3, 30, wood_l);
    }
    c.line(8, 38, 40, 12, dark);
    c.line(8, 37, 40, 11, wood_l);
    c.rect(38, 34, 3, 5, rgba(128, 66, 38, 170));
    c.text(11, 20, "PELICAN", rgb(56, 42, 28), 1);
    c
}

fn barrel() -> Canvas {
    let mut c = Canvas::new(40, 56);
    let dark = rgb(10, 14, 16);
    let body = rgb(42, 88, 96);
    let body_l = rgb(82, 132, 132);
    c.rect(7, 8, 26, 46, dark);
    c.ellipse(20.0, 10.0, 12.0, 4.5, dark);
    c.ellipse(20.0, 10.0, 10.5, 3.4, rgb(20, 40, 44));
    c.rect(9, 12, 22, 40, body);
    c.rect(9, 12, 5, 40, body_l);
    c.rect(28, 12, 3, 40, shade(body, 0.6));
    c.rect(8, 21, 24, 3, dark);
    c.rect(8, 38, 24, 3, dark);
    c.rect(9, 22, 22, 1, rgb(122, 156, 150));
    c.rect(9, 39, 22, 1, rgb(122, 156, 150));
    c.ellipse(20.0, 52.0, 11.0, 3.0, rgb(10, 16, 18));
    for (rx, ry, rw, rh) in [(22, 26, 6, 4), (12, 42, 5, 6), (25, 45, 3, 5)] {
        c.rect(rx, ry, rw, rh, rgba(132, 68, 38, 170));
    }
    c
}

fn buoy() -> Canvas {
    let mut c = Canvas::new(40, 56);
    let dark = rgb(10, 14, 16);
    c.rect(16, 6, 8, 40, dark);
    c.rect(18, 8, 4, 36, rgb(184, 72, 52));
    c.rect(18, 20, 4, 9, rgb(226, 214, 186));
    c.ellipse(20.0, 44.0, 14.0, 8.0, dark);
    c.ellipse(20.0, 44.0, 12.0, 6.2, rgb(184, 72, 52));
    c.ellipse(16.0, 42.0, 5.0, 2.2, rgb(226, 112, 82));
    c.rect(10, 43, 20, 2, rgb(226, 214, 186));
    c.circle(20.0, 6.0, 4.2, dark);
    c.circle(20.0, 6.0, 2.8, rgb(255, 196, 96));
    c.rect(12, 49, 16, 2, rgba(20, 40, 46, 170));
    c
}

fn radio_tower() -> Canvas {
    let mut c = Canvas::new(72, 240);
    let dark = rgb(12, 24, 26);
    let steel = rgb(38, 62, 66);
    let steel_l = rgb(74, 104, 104);
    let rust = rgb(146, 78, 44);
    // Outer legs.
    stroke(&mut c, 20.0, 236.0, 33.0, 24.0, 5.0, dark);
    stroke(&mut c, 52.0, 236.0, 39.0, 24.0, 5.0, dark);
    stroke(&mut c, 20.0, 236.0, 33.0, 24.0, 3.0, steel);
    stroke(&mut c, 52.0, 236.0, 39.0, 24.0, 3.0, steel);
    // Inner legs.
    stroke(&mut c, 28.0, 236.0, 35.0, 24.0, 2.0, steel_l);
    stroke(&mut c, 44.0, 236.0, 37.0, 24.0, 2.0, steel_l);
    // Cross braces.
    let levels = 10;
    for i in 0..levels {
        let t0 = i as f32 / levels as f32;
        let t1 = (i + 1) as f32 / levels as f32;
        let y0 = 230.0 - t0 * 204.0;
        let y1 = 230.0 - t1 * 204.0;
        let l0 = 20.0 + (33.0 - 20.0) * t0;
        let r0 = 52.0 + (39.0 - 52.0) * t0;
        let l1 = 20.0 + (33.0 - 20.0) * t1;
        let r1 = 52.0 + (39.0 - 52.0) * t1;
        stroke(&mut c, l0, y0, r0, y0, 2.2, steel);
        if i < levels - 1 {
            stroke(&mut c, l0, y0, r1, y1, 1.6, rgba(38, 62, 66, 220));
            stroke(&mut c, r0, y0, l1, y1, 1.6, rgba(38, 62, 66, 220));
        }
        if i == 2 || i == 6 {
            stroke(&mut c, l0, y0, r0, y0, 2.6, rust);
        }
    }
    // Antenna mast, dishes, beacon.
    stroke(&mut c, 36.0, 24.0, 36.0, 4.0, 3.0, dark);
    stroke(&mut c, 36.0, 24.0, 36.0, 4.0, 1.5, steel_l);
    stroke(&mut c, 28.0, 10.0, 44.0, 10.0, 1.8, steel);
    stroke(&mut c, 31.0, 16.0, 41.0, 16.0, 1.8, steel);
    c.ring(47.0, 62.0, 9.0, 6.8, steel);
    stroke(&mut c, 39.0, 68.0, 47.0, 62.0, 2.0, steel_l);
    c.ring(24.0, 104.0, 7.0, 5.2, steel);
    stroke(&mut c, 24.0, 104.0, 31.0, 100.0, 2.0, steel_l);
    c.circle(36.0, 4.0, 7.0, rgba(255, 86, 70, 48));
    c.circle(36.0, 4.0, 4.0, rgb(255, 86, 70));
    c.circle(35.0, 3.0, 1.5, rgb(255, 196, 160));
    // Ladder hints and base.
    for y in (60..220).step_by(14) {
        let t = (236.0 - y as f32) / 212.0;
        let x = 26.0 + 7.0 * t;
        c.rect(x as i32, y, 11, 1, rgba(74, 104, 104, 170));
    }
    stroke(&mut c, 12.0, 236.0, 60.0, 236.0, 6.0, dark);
    stroke(&mut c, 20.0, 232.0, 52.0, 232.0, 3.0, steel);
    // Rust drip.
    for (rx, len) in [(24i32, 20i32), (49, 14)] {
        for k in 0..len {
            c.blend(rx, 150 + k, rgba(146, 78, 44, (110 - k * 4).max(0) as u8));
        }
    }
    c
}

fn rusted_car() -> Canvas {
    let mut c = Canvas::new(130, 74);
    let dark = rgb(12, 18, 18);
    let paint = rgb(52, 104, 98);
    let paint_l = rgb(84, 140, 128);
    let rust = rgb(134, 70, 40);
    let rust_l = rgb(176, 100, 58);
    // Ground shadow.
    c.ellipse(66.0, 68.0, 58.0, 5.0, rgba(8, 12, 12, 170));
    // Wheels (one is mostly gone).
    for (wx, wy) in [(32.0f32, 58.0f32), (98.0, 58.0)] {
        c.circle(wx, wy, 13.0, dark);
        c.circle(wx, wy, 9.2, rgb(44, 42, 40));
        c.circle(wx, wy, 5.2, rgb(94, 82, 64));
        c.circle(wx, wy, 2.2, dark);
    }
    // Body with a 1950s tail fin.
    let body = [
        (6.0, 52.0), (10.0, 42.0), (24.0, 40.0), (36.0, 38.0), (50.0, 22.0), (84.0, 22.0),
        (98.0, 34.0), (116.0, 32.0), (128.0, 24.0), (130.0, 36.0), (124.0, 48.0), (116.0, 56.0),
        (18.0, 58.0), (8.0, 56.0),
    ];
    fill_poly(&mut c, &body, dark);
    let inner = [
        (9.0, 51.0), (12.5, 43.0), (26.0, 41.5), (38.5, 39.0), (52.0, 25.0), (82.0, 25.0),
        (96.0, 36.5), (117.0, 34.5), (126.0, 28.0), (126.0, 37.0), (120.0, 47.0), (113.0, 53.0),
        (20.0, 55.0), (10.0, 53.5),
    ];
    fill_poly(&mut c, &inner, paint);
    // Two-tone faded side flash.
    fill_poly(&mut c, &[(14.0, 44.0), (36.0, 40.0), (38.0, 44.0), (14.0, 48.0)], rgb(214, 198, 160));
    fill_poly(&mut c, &[(76.0, 37.0), (124.0, 34.0), (124.0, 38.0), (78.0, 41.0)], paint_l);
    // Windows.
    fill_poly(&mut c, &[(55.0, 27.0), (70.0, 27.0), (70.0, 38.0), (45.0, 38.0)], dark);
    fill_poly(&mut c, &[(57.0, 28.5), (68.0, 28.5), (68.0, 36.5), (48.0, 36.5)], rgb(14, 38, 42));
    fill_poly(&mut c, &[(73.0, 27.0), (82.0, 27.0), (90.0, 36.5), (73.0, 36.5)], rgb(18, 44, 48));
    c.line(50, 29, 62, 36, rgba(122, 160, 150, 150));
    c.line(75, 29, 83, 35, rgba(122, 160, 150, 130));
    // Rust eating the panels.
    for (rx, ry, rw, rh) in [(24, 44, 14, 5), (86, 43, 18, 6), (110, 38, 10, 7), (44, 48, 16, 4), (60, 46, 20, 3)] {
        c.ellipse(rx as f32 + rw as f32 * 0.5, ry as f32 + rh as f32 * 0.5, rw as f32 * 0.6, rh as f32 * 0.7, rgba(144, 74, 40, 190));
        c.ellipse(rx as f32 + rw as f32 * 0.4, ry as f32 + rh as f32 * 0.35, rw as f32 * 0.28, rh as f32 * 0.35, rgba(190, 112, 64, 180));
    }
    // Chrome bumpers and lights.
    c.rect(2, 51, 12, 4, dark);
    c.rect(3, 51, 10, 2, rgb(164, 164, 148));
    c.rect(122, 44, 7, 3, dark);
    c.rect(123, 44, 6, 2, rgb(164, 164, 148));
    c.ellipse(122.0, 41.0, 3.0, 3.6, rgb(255, 208, 122));
    c.ellipse(12.0, 44.0, 2.2, 3.0, rgb(170, 62, 48));
    // Door handle and seam.
    c.line(72, 39, 72, 54, rgba(12, 18, 18, 170));
    c.rect(68, 43, 5, 2, rgb(218, 198, 142));
    // Sea purslane growing through the wheel arches.
    let weed = rgb(30, 72, 48);
    for (gx, gy) in [(22.0f32, 66.0f32), (42.0, 66.0), (92.0, 66.0), (110.0, 64.0)] {
        stroke(&mut c, gx, gy, gx - 4.0, gy - 12.0, 2.2, weed);
        stroke(&mut c, gx, gy, gx + 5.0, gy - 10.0, 2.0, weed);
        stroke(&mut c, gx, gy, gx + 1.0, gy - 15.0, 2.0, rgb(46, 94, 62));
    }
    c
}

fn wreck_boat() -> Canvas {
    let mut c = Canvas::new(164, 100);
    let dark = rgb(10, 20, 20);
    let hull = rgb(46, 104, 100);
    let hull_l = rgb(86, 144, 132);
    let rust = rgb(130, 66, 38);
    let cream = rgb(216, 202, 166);
    // Shadow and sand mound.
    c.ellipse(84.0, 90.0, 70.0, 8.0, rgba(8, 14, 14, 160));
    c.ellipse(86.0, 90.0, 52.0, 5.0, rgba(168, 142, 98, 160));
    // Tilted mast and rigging.
    stroke(&mut c, 86.0, 42.0, 66.0, 6.0, 4.0, dark);
    stroke(&mut c, 86.0, 42.0, 66.0, 6.0, 2.2, rgb(66, 56, 44));
    stroke(&mut c, 56.0, 16.0, 82.0, 28.0, 2.4, dark);
    stroke(&mut c, 56.0, 16.0, 82.0, 28.0, 1.2, rgb(84, 70, 52));
    stroke(&mut c, 66.0, 6.0, 112.0, 40.0, 1.6, rgba(20, 28, 28, 200));
    stroke(&mut c, 66.0, 6.0, 32.0, 50.0, 1.6, rgba(20, 28, 28, 200));
    // Tattered net.
    for i in 0..5 {
        let x = 28.0 + i as f32 * 7.0;
        stroke(&mut c, x, 52.0, x + 14.0, 72.0, 1.4, rgba(34, 52, 42, 180));
        stroke(&mut c, x + 14.0, 52.0, x, 72.0, 1.4, rgba(34, 52, 42, 180));
    }
    // Cabin.
    fill_poly(&mut c, &[(58.0, 34.0), (104.0, 32.0), (112.0, 60.0), (52.0, 62.0)], dark);
    fill_poly(&mut c, &[(61.0, 36.0), (102.0, 34.5), (108.5, 57.5), (55.5, 59.5)], cream);
    fill_poly(&mut c, &[(60.0, 43.0), (105.0, 41.0), (106.0, 46.0), (58.0, 48.0)], rgb(206, 94, 64));
    fill_poly(&mut c, &[(66.0, 39.0), (82.0, 38.0), (82.0, 53.0), (62.0, 54.0)], dark);
    fill_poly(&mut c, &[(68.0, 40.5), (80.0, 40.0), (80.0, 51.5), (64.0, 52.0)], rgb(18, 44, 48));
    fill_poly(&mut c, &[(87.0, 37.5), (99.0, 37.0), (101.0, 50.0), (87.0, 51.0)], dark);
    fill_poly(&mut c, &[(89.0, 39.0), (97.0, 38.7), (99.0, 48.5), (89.0, 49.3)], rgb(18, 44, 48));
    // Roof lip.
    stroke(&mut c, 56.0, 33.0, 107.0, 31.0, 4.0, dark);
    stroke(&mut c, 57.0, 33.0, 106.0, 31.5, 2.0, hull_l);
    // Hull.
    let hull_pts = [
        (6.0, 70.0), (22.0, 62.0), (56.0, 60.0), (112.0, 58.0), (146.0, 62.0), (158.0, 58.0),
        (150.0, 78.0), (128.0, 86.0), (72.0, 90.0), (32.0, 84.0), (12.0, 78.0),
    ];
    fill_poly(&mut c, &hull_pts, dark);
    let hull_in = [
        (11.0, 70.0), (25.0, 64.0), (57.0, 62.0), (112.0, 60.0), (144.0, 63.5), (152.5, 61.0),
        (146.0, 76.0), (126.0, 82.8), (72.0, 86.6), (34.0, 81.4), (15.0, 76.5),
    ];
    fill_poly(&mut c, &hull_in, hull);
    fill_poly(&mut c, &[(22.0, 65.5), (145.0, 61.5), (141.0, 69.0), (22.0, 72.0)], hull_l);
    fill_poly(&mut c, &[(16.0, 74.0), (148.0, 69.0), (146.0, 74.0), (20.0, 79.0)], rgb(196, 86, 58));
    // Name plate.
    c.rect(60, 75, 46, 10, dark);
    c.text_center(83, 77, "PELICAN", rgb(222, 208, 174), 1);
    // Rust streaks, broken planks, seaweed.
    for (rx, ry, rw, rh) in [(30, 68, 18, 6), (100, 69, 24, 5), (128, 65, 8, 12), (52, 80, 16, 5), (74, 82, 20, 4)] {
        c.ellipse(rx as f32 + rw as f32 * 0.5, ry as f32 + rh as f32 * 0.5, rw as f32 * 0.55, rh as f32 * 0.6, rgba(136, 68, 38, 190));
    }
    for (wx, wy) in [(14.0f32, 88.0f32), (44.0, 90.0), (118.0, 90.0), (150.0, 86.0)] {
        stroke(&mut c, wx, wy, wx - 5.0, wy - 14.0, 2.6, rgb(30, 72, 48));
        stroke(&mut c, wx, wy, wx + 6.0, wy - 12.0, 2.2, rgb(42, 88, 58));
    }
    // Broken cabin window glow.
    c.rect(72, 44, 2, 4, rgba(255, 196, 100, 160));
    c
}

fn bridge_ruin() -> Canvas {
    let mut c = Canvas::new(320, 76);
    let silhouette = rgb(18, 42, 50);
    let deep = rgb(10, 24, 30);
    let warm = rgb(196, 108, 68);
    // Left span, still standing.
    fill_poly(&mut c, &[(0.0, 22.0), (86.0, 22.0), (86.0, 32.0), (0.0, 32.0)], deep);
    fill_poly(&mut c, &[(0.0, 22.0), (86.0, 22.0), (86.0, 25.0), (0.0, 25.0)], silhouette);
    for x in [8.0f32, 24.0, 40.0, 56.0, 72.0] {
        stroke(&mut c, x, 22.0, x, 38.0, 3.0, deep);
        c.rect(x as i32, 32, 6, 44, deep);
        c.rect((x + 1.0) as i32, 32, 2, 44, silhouette);
    }
    // Broken, drooping middle piece.
    fill_poly(&mut c, &[(86.0, 22.0), (122.0, 34.0), (118.0, 42.0), (86.0, 32.0)], silhouette);
    fill_poly(&mut c, &[(86.0, 44.0), (98.0, 50.0), (102.0, 76.0), (94.0, 76.0)], deep);
    // Rebar / snapped rail ends.
    stroke(&mut c, 86.0, 22.0, 94.0, 14.0, 2.0, silhouette);
    stroke(&mut c, 120.0, 36.0, 130.0, 42.0, 2.0, silhouette);
    // Second span, leaning into the sea.
    fill_poly(&mut c, &[(158.0, 42.0), (246.0, 26.0), (246.0, 36.0), (158.0, 52.0)], deep);
    fill_poly(&mut c, &[(158.0, 42.0), (246.0, 26.0), (246.0, 29.0), (158.0, 45.0)], silhouette);
    for i in 0..4 {
        let x = 172.0 + i as f32 * 20.0;
        let y = 42.0 - i as f32 * 3.4;
        c.rect(x as i32, y as i32, 6, 32, deep);
        stroke(&mut c, x, y, x, 68.0, 3.0, deep);
    }
    fill_poly(&mut c, &[(246.0, 26.0), (320.0, 16.0), (320.0, 26.0), (246.0, 36.0)], deep);
    for x in [262.0f32, 284.0, 304.0] {
        c.rect(x as i32, 30, 6, 46, deep);
        c.rect((x + 1.0) as i32, 30, 2, 46, silhouette);
    }
    // Rail posts catching the sunset.
    for x in [2.0f32, 18.0, 34.0, 50.0, 66.0, 160.0, 180.0, 200.0, 220.0, 240.0, 266.0, 288.0, 310.0] {
        let base_y = if x < 90.0 { 22.0 } else if x < 250.0 { 44.0 - (x - 158.0) * 0.18 } else { 20.0 };
        c.rect(x as i32, (base_y - 8.0) as i32, 2, 8, warm);
    }
    // A lonely old sign frame.
    c.rect(48, 12, 22, 10, deep);
    c.rect(50, 14, 18, 2, rgba(196, 108, 68, 140));
    c.rect(50, 18, 12, 1, rgba(196, 108, 68, 110));
    c
}

// ----------------------------------------------------------- first-person gun

/// 200x130 first-person weapon overlay, drawn at 1:1 in screen space.
pub fn gun_sprite() -> Canvas {
    let mut c = Canvas::new(200, 130);
    let dark = rgb(14, 16, 16);
    let steel = rgb(54, 58, 56);
    let steel_l = rgb(104, 108, 96);
    let wood = rgb(128, 82, 46);
    let wood_l = rgb(166, 110, 62);
    let glove = rgb(72, 52, 38);
    let glove_l = rgb(104, 78, 56);
    let sleeve = rgb(104, 60, 38);
    let sleeve_d = rgb(62, 38, 28);

    // Sleeve and forearm coming in from the lower-left corner.
    stroke(&mut c, -6.0, 132.0, 74.0, 92.0, 28.0, dark);
    stroke(&mut c, 2.0, 128.0, 72.0, 93.0, 23.0, sleeve);
    stroke(&mut c, 2.0, 124.0, 66.0, 91.0, 10.0, sleeve_d);
    stroke(&mut c, 14.0, 118.0, 58.0, 97.0, 4.0, rgba(190, 126, 72, 150));

    // Stock behind the receiver.
    stroke(&mut c, 170.0, 92.0, 204.0, 114.0, 26.0, dark);
    stroke(&mut c, 170.0, 92.0, 204.0, 114.0, 21.0, wood);
    stroke(&mut c, 176.0, 91.0, 204.0, 108.0, 8.0, wood_l);
    // Receiver body.
    stroke(&mut c, 104.0, 68.0, 166.0, 90.0, 22.0, dark);
    stroke(&mut c, 104.0, 68.0, 166.0, 90.0, 17.0, steel);
    stroke(&mut c, 108.0, 64.0, 162.0, 82.0, 5.0, steel_l);
    // Magazine.
    fill_poly(&mut c, &[(118.0, 80.0), (140.0, 88.0), (132.0, 124.0), (108.0, 116.0)], dark);
    fill_poly(&mut c, &[(121.0, 83.0), (136.0, 88.5), (129.0, 118.0), (112.5, 112.0)], steel);
    fill_poly(&mut c, &[(123.0, 86.0), (128.0, 88.0), (121.0, 112.0), (116.0, 110.0)], steel_l);
    // Trigger guard and grip.
    c.ring(136.0, 98.0, 12.0, 8.5, dark);
    stroke(&mut c, 94.0, 82.0, 112.0, 104.0, 14.0, dark);
    // Barrel and wooden foregrip.
    stroke(&mut c, 26.0, 38.0, 116.0, 72.0, 12.0, dark);
    stroke(&mut c, 26.0, 38.0, 116.0, 72.0, 8.0, steel);
    stroke(&mut c, 27.0, 35.0, 110.0, 66.0, 2.5, steel_l);
    stroke(&mut c, 58.0, 52.0, 112.0, 71.0, 16.0, dark);
    stroke(&mut c, 60.0, 52.0, 108.0, 68.5, 12.5, wood);
    stroke(&mut c, 62.0, 49.0, 106.0, 63.0, 4.0, wood_l);
    // Duct-tape wrap and sight.
    stroke(&mut c, 46.0, 45.0, 46.0, 51.0, 8.0, dark);
    stroke(&mut c, 45.0, 45.0, 45.0, 51.0, 5.5, rgb(188, 178, 150));
    stroke(&mut c, 74.0, 55.0, 74.0, 61.0, 8.0, rgb(160, 150, 124));
    c.rect(26, 25, 5, 12, dark);
    c.rect(28, 27, 2, 9, steel_l);
    // Muzzle brake.
    stroke(&mut c, 16.0, 34.0, 34.0, 41.0, 13.0, dark);
    stroke(&mut c, 18.0, 35.0, 32.0, 40.5, 9.0, steel);
    c.rect(20, 32, 3, 4, dark);
    c.rect(26, 34, 3, 4, dark);
    // Gloved hand wrapped around the grip.
    c.ellipse(96.0, 94.0, 20.0, 15.0, dark);
    c.ellipse(96.0, 93.0, 17.0, 12.5, glove);
    c.ellipse(92.0, 88.0, 10.0, 6.0, glove_l);
    for i in 0..3 {
        let x = 88.0 + i as f32 * 7.0;
        stroke(&mut c, x, 82.0, x + 5.0, 98.0, 5.0, rgb(48, 34, 26));
        stroke(&mut c, x + 0.5, 83.0, x + 5.0, 96.0, 2.6, glove_l);
    }
    // A strip of red rag tied near the muzzle as a keepsake.
    fill_poly(&mut c, &[(44.0, 44.0), (52.0, 48.0), (48.0, 66.0), (40.0, 58.0)], dark);
    fill_poly(&mut c, &[(44.0, 47.0), (50.0, 49.5), (47.0, 62.0), (42.0, 57.0)], rgb(190, 74, 56));
    // Small highlights.
    c.circle(40.0, 44.0, 1.6, rgb(190, 204, 186));
    c.circle(132.0, 84.0, 1.8, rgb(84, 150, 140));
    c
}
