//! The island of Pelican Cay: a 48x48 tile map of the old road, the Salty
//! Pelican, the Coral Court Motel and the Sugarloaf Relay, plus every fixed
//! prop and the definitions of containers and enemies.

use crate::sprites::Spr;
use crate::textures::{
    self, vnoise, FLOOR_ASPHALT, FLOOR_BOARDWALK, FLOOR_GRASS, FLOOR_METAL, FLOOR_SAND, FLOOR_TILE,
    FLOOR_WATER, WALL_BAMBOO, WALL_CLAPBOARD, WALL_CONCRETE, WALL_CORRUGATED, WALL_MOTEL_WINDOW,
    WALL_RELAY, WALL_STUCCO,
};

pub const MAP_W: usize = 48;
pub const MAP_H: usize = 48;

pub const PLAYER_SPAWN: (f32, f32) = (10.5, 41.6);
pub const PLAYER_START_YAW: f32 = -std::f32::consts::FRAC_PI_2;

#[derive(Clone)]
pub struct StaticSprite {
    pub spr: Spr,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub z: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    Drowned,
    Rustclaw,
    Matriarch,
}

#[derive(Clone)]
pub struct EnemyDef {
    pub kind: EnemyKind,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LootKind {
    Tube,
    Ammo,
    Caps,
    Stimpak,
    Manifest,
}

#[derive(Clone, Debug)]
pub struct LootItem {
    pub name: &'static str,
    pub kind: LootKind,
    pub qty: u32,
}

#[derive(Clone)]
pub struct ContainerDef {
    pub label: &'static str,
    pub items: Vec<LootItem>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InteractKind {
    Mama,
    Terminal,
    Container(usize),
}

#[derive(Clone)]
pub struct InteractDef {
    pub kind: InteractKind,
    pub spr: Spr,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub z: f32,
    pub prompt: &'static str,
}

#[derive(Clone)]
pub struct World {
    pub walls: Vec<u8>,
    pub floors: Vec<u8>,
    pub props_blocked: Vec<bool>,
    pub statics: Vec<StaticSprite>,
    pub interactables: Vec<InteractDef>,
    pub containers: Vec<ContainerDef>,
    pub enemies: Vec<EnemyDef>,
}

#[inline]
pub fn cell_index(x: i32, y: i32) -> Option<usize> {
    if x >= 0 && y >= 0 && (x as usize) < MAP_W && (y as usize) < MAP_H {
        Some(y as usize * MAP_W + x as usize)
    } else {
        None
    }
}

fn fill_floor(floors: &mut [u8], x0: i32, y0: i32, x1: i32, y1: i32, id: u8) {
    let (ax, bx) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
    let (ay, by) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
    for y in ay..=by {
        for x in ax..=bx {
            if let Some(i) = cell_index(x, y) {
                floors[i] = id;
            }
        }
    }
}

fn fill_wall(walls: &mut [u8], x0: i32, y0: i32, x1: i32, y1: i32, id: u8) {
    let (ax, bx) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
    let (ay, by) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
    for y in ay..=by {
        for x in ax..=bx {
            if let Some(i) = cell_index(x, y) {
                walls[i] = id;
            }
        }
    }
}

fn set_wall(walls: &mut [u8], x: i32, y: i32, id: u8) {
    if let Some(i) = cell_index(x, y) {
        walls[i] = id;
    }
}

fn set_block(blocked: &mut [bool], x: i32, y: i32) {
    if let Some(i) = cell_index(x, y) {
        blocked[i] = true;
    }
}

fn add_palm(statics: &mut Vec<StaticSprite>, x: f32, y: f32, variant: u8, h: f32) {
    let spr = match variant % 3 {
        0 => Spr::Palm0,
        1 => Spr::Palm1,
        _ => Spr::Palm2,
    };
    statics.push(StaticSprite { spr, x, y, w: h * (110.0 / 150.0), h, z: 0.0 });
}

impl World {
    pub fn new() -> Self {
        let mut floors = vec![FLOOR_WATER; MAP_W * MAP_H];
        let mut walls = vec![0u8; MAP_W * MAP_H];
        let mut props_blocked = vec![false; MAP_W * MAP_H];

        // --- Island shape: an ellipse for the body, plus three land pads.
        for y in 0..MAP_H as i32 {
            for x in 0..MAP_W as i32 {
                let fx = (x as f32 + 0.5 - 24.0) / 19.5;
                let fy = (y as f32 + 0.5 - 24.5) / 15.0;
                let ellipse = fx * fx + fy * fy <= 1.0;
                let relay_pad = (33..=43).contains(&x) && (8..=18).contains(&y);
                let bar_pad = (4..=17).contains(&x) && (27..=40).contains(&y);
                let motel_pad = (18..=30).contains(&x) && (23..=36).contains(&y);
                if ellipse || relay_pad || bar_pad || motel_pad {
                    if let Some(i) = cell_index(x, y) {
                        floors[i] = FLOOR_SAND;
                    }
                }
            }
        }
        // Wild grass and scrub patches.
        for y in 0..MAP_H as i32 {
            for x in 0..MAP_W as i32 {
                if let Some(i) = cell_index(x, y) {
                    if floors[i] == FLOOR_SAND {
                        let n = vnoise(x as f32 * 0.24, y as f32 * 0.24, 901);
                        if n > 0.63 {
                            floors[i] = FLOOR_GRASS;
                        }
                    }
                }
            }
        }

        // --- The pier and the Salty Pelican deck.
        fill_floor(&mut floors, 8, 37, 12, 46, FLOOR_WATER);
        fill_floor(&mut floors, 9, 37, 11, 45, FLOOR_BOARDWALK);
        fill_floor(&mut floors, 7, 32, 15, 36, FLOOR_BOARDWALK);
        // Pier posts are rendered as barrels/crates nearby, not as walls.
        // Bar back wall and side wings.
        fill_wall(&mut walls, 8, 31, 14, 31, WALL_CLAPBOARD);
        set_wall(&mut walls, 7, 31, WALL_BAMBOO);
        set_wall(&mut walls, 7, 32, WALL_BAMBOO);
        set_wall(&mut walls, 15, 31, WALL_BAMBOO);
        set_wall(&mut walls, 15, 32, WALL_BAMBOO);

        // --- The old road.
        fill_floor(&mut floors, 12, 34, 26, 35, FLOOR_ASPHALT); // east-west front road
        fill_floor(&mut floors, 18, 14, 19, 33, FLOOR_ASPHALT); // north-south road
        fill_floor(&mut floors, 18, 15, 38, 16, FLOOR_ASPHALT); // road to the relay
        fill_floor(&mut floors, 21, 31, 23, 33, FLOOR_ASPHALT); // spur to the motel

        // --- Coral Court Motel.
        fill_floor(&mut floors, 21, 26, 27, 29, FLOOR_TILE);
        if let Some(i) = cell_index(22, 30) {
            floors[i] = FLOOR_TILE;
        }
        // Outer walls with a door gap at (22, 30).
        fill_wall(&mut walls, 20, 25, 28, 25, WALL_STUCCO);
        fill_wall(&mut walls, 20, 30, 28, 30, WALL_STUCCO);
        set_wall(&mut walls, 22, 30, 0);
        for x in 24..=27 {
            set_wall(&mut walls, x, 30, WALL_MOTEL_WINDOW);
        }
        fill_wall(&mut walls, 20, 26, 20, 29, WALL_STUCCO);
        fill_wall(&mut walls, 28, 26, 28, 29, WALL_MOTEL_WINDOW);
        // Interior office partition with a doorway at (24, 28).
        for y in [26, 27, 29] {
            set_wall(&mut walls, 24, y, WALL_BAMBOO);
        }
        // Broken AC unit / concrete planter beside the motel front (solid).
        set_wall(&mut walls, 27, 32, WALL_CORRUGATED);

        // --- Sugarloaf Relay.
        fill_floor(&mut floors, 37, 10, 40, 13, FLOOR_METAL);
        if let Some(i) = cell_index(38, 14) {
            floors[i] = FLOOR_METAL;
        }
        fill_wall(&mut walls, 36, 9, 41, 9, WALL_RELAY);
        fill_wall(&mut walls, 36, 14, 41, 14, WALL_RELAY);
        set_wall(&mut walls, 38, 14, 0); // door
        fill_wall(&mut walls, 36, 10, 36, 13, WALL_RELAY);
        fill_wall(&mut walls, 41, 10, 41, 13, WALL_RELAY);
        // A rusty shipping container behind the relay pad for silhouette interest.
        fill_wall(&mut walls, 34, 11, 34, 12, WALL_CORRUGATED);

        // --- Decorative solid props: the rusted car and the wrecked shrimp boat.
        set_block(&mut props_blocked, 5, 34);
        set_block(&mut props_blocked, 31, 37);
        set_block(&mut props_blocked, 32, 37);

        // --- Static billboards and scenery.
        let mut statics: Vec<StaticSprite> = Vec::new();
        // Signs.
        statics.push(StaticSprite { spr: Spr::SignPelican, x: 11.5, y: 32.07, w: 1.86, h: 0.82, z: 0.66 });
        statics.push(StaticSprite { spr: Spr::SignMotel, x: 25.5, y: 31.18, w: 1.76, h: 0.83, z: 0.44 });
        statics.push(StaticSprite { spr: Spr::SignRelay, x: 38.5, y: 15.07, w: 2.04, h: 0.50, z: 0.52 });
        // Radio tower behind the relay, the distant causeway, the wrecked shrimp boat.
        statics.push(StaticSprite { spr: Spr::RadioTower, x: 39.2, y: 7.4, w: 2.4, h: 8.2, z: 0.0 });
        statics.push(StaticSprite { spr: Spr::BridgeRuin, x: 0.5, y: 20.0, w: 9.2, h: 2.2, z: 0.35 });
        statics.push(StaticSprite { spr: Spr::WreckBoat, x: 31.7, y: 37.4, w: 3.35, h: 2.0, z: 0.0 });
        statics.push(StaticSprite { spr: Spr::RustedCar, x: 5.5, y: 34.6, w: 1.7, h: 0.96, z: 0.0 });
        // Bar clutter.
        statics.push(StaticSprite { spr: Spr::Crate, x: 8.6, y: 35.3, w: 0.55, h: 0.5, z: 0.0 });
        statics.push(StaticSprite { spr: Spr::Barrel, x: 14.1, y: 35.1, w: 0.46, h: 0.62, z: 0.0 });
        statics.push(StaticSprite { spr: Spr::Barrel, x: 8.2, y: 32.8, w: 0.46, h: 0.62, z: 0.0 });
        statics.push(StaticSprite { spr: Spr::Crate, x: 14.1, y: 32.6, w: 0.55, h: 0.5, z: 0.0 });
        // Relay yard clutter.
        statics.push(StaticSprite { spr: Spr::Crate, x: 34.8, y: 17.2, w: 0.55, h: 0.5, z: 0.0 });
        statics.push(StaticSprite { spr: Spr::Barrel, x: 32.2, y: 17.3, w: 0.46, h: 0.62, z: 0.0 });
        statics.push(StaticSprite { spr: Spr::Barrel, x: 29.4, y: 33.0, w: 0.46, h: 0.62, z: 0.0 });
        statics.push(StaticSprite { spr: Spr::Crate, x: 19.1, y: 32.4, w: 0.55, h: 0.5, z: 0.0 });
        // Channel buoys in the water.
        statics.push(StaticSprite { spr: Spr::Buoy, x: 7.5, y: 40.4, w: 0.5, h: 0.72, z: 0.0 });
        statics.push(StaticSprite { spr: Spr::Buoy, x: 14.6, y: 45.0, w: 0.5, h: 0.72, z: 0.0 });

        // Palms scattered over the island and along the beaches.
        let palms: &[(f32, f32, u8, f32)] = &[
            (5.4, 29.4, 0, 3.1), (15.6, 28.0, 1, 2.9), (5.2, 37.6, 2, 2.7), (14.6, 37.4, 1, 3.2),
            (13.5, 39.2, 0, 3.0), (6.9, 39.2, 1, 2.6), (17.0, 36.5, 2, 2.8), (27.5, 37.0, 0, 3.2),
            (30.5, 33.5, 1, 2.9), (24.5, 38.2, 2, 2.7), (33.0, 36.0, 0, 3.0), (37.0, 30.0, 1, 3.2),
            (41.0, 22.0, 2, 2.8), (14.0, 24.0, 1, 3.1), (16.5, 18.0, 0, 2.9), (25.0, 19.0, 2, 3.0),
            (28.0, 11.5, 1, 2.8), (22.0, 10.5, 0, 3.0), (33.5, 22.5, 2, 2.7), (41.5, 20.0, 1, 2.9),
            (31.5, 28.0, 0, 3.1), (36.0, 27.0, 2, 2.8), (12.0, 22.0, 1, 3.0), (8.0, 22.0, 0, 2.8),
            (9.5, 16.0, 2, 2.7), (21.0, 22.0, 1, 2.9),
        ];
        for (i, &(x, y, v, h)) in palms.iter().enumerate() {
            add_palm(&mut statics, x, y, v.wrapping_add(i as u8), h);
        }

        // --- Containers and their loot.
        let containers = vec![
            ContainerDef {
                label: "BEACH COOLER",
                items: vec![
                    LootItem { name: "10MM ROUNDS", kind: LootKind::Ammo, qty: 12 },
                    LootItem { name: "CAPS", kind: LootKind::Caps, qty: 8 },
                ],
            },
            ContainerDef {
                label: "MOTEL LOCKBOX",
                items: vec![
                    LootItem { name: "VACUUM TUBE", kind: LootKind::Tube, qty: 1 },
                    LootItem { name: "10MM ROUNDS", kind: LootKind::Ammo, qty: 24 },
                    LootItem { name: "CAPS", kind: LootKind::Caps, qty: 18 },
                    LootItem { name: "OLD SALT MANIFEST (DATA)", kind: LootKind::Manifest, qty: 1 },
                ],
            },
            ContainerDef {
                label: "RELAY FOOTLOCKER",
                items: vec![
                    LootItem { name: "STIMPAK", kind: LootKind::Stimpak, qty: 2 },
                    LootItem { name: "10MM ROUNDS", kind: LootKind::Ammo, qty: 18 },
                    LootItem { name: "CAPS", kind: LootKind::Caps, qty: 22 },
                ],
            },
        ];

        let interactables = vec![
            InteractDef {
                kind: InteractKind::Mama,
                spr: Spr::Mama,
                x: 11.0,
                y: 32.62,
                w: 1.24,
                h: 1.86,
                z: 0.0,
                prompt: "TALK TO MAMA MARLIN",
            },
            InteractDef {
                kind: InteractKind::Container(0),
                spr: Spr::Cooler,
                x: 8.8,
                y: 36.45,
                w: 0.74,
                h: 0.55,
                z: 0.0,
                prompt: "SEARCH BEACH COOLER",
            },
            InteractDef {
                kind: InteractKind::Container(1),
                spr: Spr::Lockbox,
                x: 26.5,
                y: 26.36,
                w: 0.74,
                h: 0.55,
                z: 0.0,
                prompt: "SEARCH MOTEL LOCKBOX",
            },
            InteractDef {
                kind: InteractKind::Terminal,
                spr: Spr::Terminal,
                x: 38.5,
                y: 10.34,
                w: 0.68,
                h: 0.90,
                z: 0.0,
                prompt: "USE SUGARLOAF TERMINAL",
            },
            InteractDef {
                kind: InteractKind::Container(2),
                spr: Spr::Footlocker,
                x: 40.2,
                y: 12.7,
                w: 0.74,
                h: 0.55,
                z: 0.0,
                prompt: "SEARCH RELAY FOOTLOCKER",
            },
        ];

        let enemies = vec![
            EnemyDef { kind: EnemyKind::Drowned, x: 22.0, y: 27.2 },
            EnemyDef { kind: EnemyKind::Drowned, x: 25.0, y: 32.6 },
            EnemyDef { kind: EnemyKind::Drowned, x: 19.5, y: 23.6 },
            EnemyDef { kind: EnemyKind::Rustclaw, x: 33.0, y: 16.2 },
            EnemyDef { kind: EnemyKind::Rustclaw, x: 39.4, y: 18.4 },
        ];

        World { walls, floors, props_blocked, statics, interactables, containers, enemies }
    }

    #[inline]
    pub fn wall_at(&self, cx: i32, cy: i32) -> u8 {
        cell_index(cx, cy).map(|i| self.walls[i]).unwrap_or(0)
    }

    #[inline]
    pub fn floor_at(&self, cx: i32, cy: i32) -> u8 {
        cell_index(cx, cy).map(|i| self.floors[i]).unwrap_or(FLOOR_WATER)
    }

    #[inline]
    pub fn is_interior(&self, cx: i32, cy: i32) -> bool {
        let f = self.floor_at(cx, cy);
        f == FLOOR_TILE || f == FLOOR_METAL
    }

    /// True when a point cannot be occupied: outside the map, inside a wall,
    /// in the sea, or inside a large solid prop.
    #[inline]
    pub fn solid_at(&self, x: f32, y: f32) -> bool {
        let cx = x.floor() as i32;
        let cy = y.floor() as i32;
        match cell_index(cx, cy) {
            None => true,
            Some(i) => {
                self.walls[i] != 0
                    || self.floors[i] == FLOOR_WATER
                    || self.props_blocked[i]
            }
        }
    }

    /// Can a body of radius `r` stand centred at (x, y)?
    pub fn can_stand(&self, x: f32, y: f32, r: f32) -> bool {
        if self.solid_at(x, y) {
            return false;
        }
        let d = r * 0.92;
        !(self.solid_at(x - d, y - d)
            || self.solid_at(x + d, y - d)
            || self.solid_at(x - d, y + d)
            || self.solid_at(x + d, y + d)
            || self.solid_at(x - r, y)
            || self.solid_at(x + r, y)
            || self.solid_at(x, y - r)
            || self.solid_at(x, y + r))
    }

    /// Walkable cells for BFS pathfinding (same rules as can_stand, without radius).
    pub fn walkable_cell(&self, cx: i32, cy: i32) -> bool {
        match cell_index(cx, cy) {
            None => false,
            Some(i) => {
                self.walls[i] == 0
                    && self.floors[i] != FLOOR_WATER
                    && !self.props_blocked[i]
            }
        }
    }

    /// Line of sight between two points; walls block it, water and props do not.
    pub fn has_los(&self, ax: f32, ay: f32, bx: f32, by: f32) -> bool {
        let dx = bx - ax;
        let dy = by - ay;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist < 0.001 {
            return true;
        }
        let steps = (dist / 0.12).ceil() as i32;
        for i in 1..steps {
            let t = i as f32 / steps as f32;
            let x = ax + dx * t;
            let y = ay + dy * t;
            if self.wall_at(x.floor() as i32, y.floor() as i32) != 0 {
                return false;
            }
        }
        true
    }

    /// Name of the landmark zone at a point, for the area banner.
    pub fn area_name(&self, x: f32, y: f32) -> Option<&'static str> {
        let hit = |cx: f32, cy: f32, rx: f32, ry: f32| {
            let dx = (x - cx) / rx;
            let dy = (y - cy) / ry;
            dx * dx + dy * dy <= 1.0
        };
        if hit(11.0, 33.5, 6.5, 6.0) {
            Some("SALTY PELICAN")
        } else if hit(24.5, 27.5, 8.0, 7.0) {
            Some("CORAL COURT")
        } else if hit(38.5, 13.0, 8.0, 8.0) {
            Some("SUGARLOAF RELAY")
        } else if hit(18.5, 24.0, 3.0, 12.0) || hit(28.0, 15.5, 11.0, 3.0) {
            Some("THE OLD ROAD")
        } else {
            None
        }
    }

    pub fn landmark_marker(&self, x: f32, y: f32) -> Option<&'static str> {
        let hit = |cx: f32, cy: f32, r: f32| {
            let dx = x - cx;
            let dy = y - cy;
            dx * dx + dy * dy <= r * r
        };
        if hit(11.0, 33.0, 3.0) {
            Some("PELICAN")
        } else if hit(24.5, 28.5, 3.0) {
            Some("MOTEL")
        } else if hit(38.5, 12.5, 3.2) {
            Some("RELAY")
        } else {
            None
        }
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

// Keep the texture constants referenced so future edits notice if names change.
#[allow(dead_code)]
fn _texture_ids_used() -> [u8; 7] {
    [
        WALL_CLAPBOARD,
        WALL_BAMBOO,
        WALL_STUCCO,
        WALL_MOTEL_WINDOW,
        WALL_RELAY,
        WALL_CONCRETE,
        WALL_CORRUGATED,
    ]
}

#[allow(dead_code)]
fn _noise_ref() -> f32 {
    textures::vnoise(0.0, 0.0, 1)
}
