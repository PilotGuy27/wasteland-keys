//! Game state, mode machine, simulation, dialogue, terminals and quest flow.
//! All player-facing text lives here; ui.rs handles drawing.

use std::collections::VecDeque;

use crate::canvas::{
    rgb, Canvas, AMBER, BONE, CORAL, DARK, GOLD, GREEN, MUTED, PINK, RED, SEAFOAM, SCREEN_H,
    SCREEN_W,
};
use crate::render::{horizon_y, CameraView};
use crate::scene::{self, Scene};
use crate::sprites::{gun_sprite, Spr, Sprites};
use crate::textures::Textures;
use crate::world::{
    cell_index, EnemyKind, InteractKind, LootKind, World, MAP_H, MAP_W, PLAYER_SPAWN,
    PLAYER_START_YAW,
};

pub const MAG_CAP: u32 = 12;
pub const AP_MAX: f32 = 10.0;
pub const PLAYER_RADIUS: f32 = 0.17;
pub const STIM_HEAL: f32 = 45.0;
pub const BASE_DAMAGE: f32 = 16.0;

// --------------------------------------------------------------- input

/// One frame of player input, filled in by the platform layer (macroquad in
/// main.rs) or directly by the headless selftest.
#[derive(Clone, Debug, Default)]
pub struct Input {
    pub down_w: bool,
    pub down_a: bool,
    pub down_s: bool,
    pub down_d: bool,
    pub down_left: bool,
    pub down_right: bool,
    pub down_up: bool,
    pub down_down: bool,
    pub down_shift: bool,
    pub pressed_w: bool,
    pub pressed_a: bool,
    pub pressed_s: bool,
    pub pressed_d: bool,
    pub pressed_left: bool,
    pub pressed_right: bool,
    pub pressed_up: bool,
    pub pressed_down: bool,
    pub pressed_enter: bool,
    pub pressed_space: bool,
    pub pressed_escape: bool,
    pub pressed_tab: bool,
    pub pressed_e: bool,
    pub pressed_q: bool,
    pub pressed_r: bool,
    pub pressed_h: bool,
    pub pressed_lmb: bool,
    pub pressed_f11: bool,
    pub pressed_1: bool,
    pub pressed_2: bool,
    pub pressed_3: bool,
    pub pressed_4: bool,
    pub pressed_5: bool,
    pub mouse_dx: f32,
    pub mouse_dy: f32,
}

impl Input {
    pub fn confirm(&self) -> bool {
        self.pressed_enter || self.pressed_space || self.pressed_lmb
    }

    pub fn number(&self) -> Option<usize> {
        if self.pressed_1 {
            Some(0)
        } else if self.pressed_2 {
            Some(1)
        } else if self.pressed_3 {
            Some(2)
        } else if self.pressed_4 {
            Some(3)
        } else if self.pressed_5 {
            Some(4)
        } else {
            None
        }
    }
}

// ------------------------------------------------------------- data types

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    TalkToMama,
    FindTube,
    GoToRelay,
    DefendRelay,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BroadcastKind {
    Evac,
    AllClear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TermPage {
    Main,
    Log,
    Manifest,
    Diag,
    ConfirmEvac,
    ConfirmAllClear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TermAction {
    Install,
    GoEvac,
    GoAllClear,
    ReadLog,
    ReadManifest,
    ReadDiag,
    Disconnect,
    Back,
    TransmitEvac,
    TransmitAllClear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialAct {
    Goto(u8),
    Speech,
    Accept,
    Exit,
}

#[derive(Clone, Debug)]
pub struct DialOption {
    pub text: String,
    pub act: DialAct,
    pub speech: bool,
}

#[derive(Clone, Debug)]
pub enum Mode {
    Title { sel: usize },
    Help { from_title: bool },
    Intro { card: usize },
    Playing,
    Tide { target: usize, part: usize },
    Dialogue { node: u8, sel: usize },
    Loot { c: usize },
    Terminal { page: TermPage, sel: usize },
    Pad { tab: usize, sel: usize },
    Pause { sel: usize },
    Dead,
    Ending { slide: usize },
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub text: String,
    pub ttl: f32,
    pub total: f32,
    pub color: u32,
}

#[derive(Clone, Debug)]
pub struct Floater {
    pub wx: f32,
    pub wy: f32,
    pub z: f32,
    pub text: String,
    pub color: u32,
    pub ttl: f32,
    pub total: f32,
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub x: f32,
    pub y: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub alive: bool,
    pub active: bool,
    pub aggro: bool,
    pub attack_cd: f32,
    pub attack_cd_max: f32,
    pub hit_flash: f32,
    pub dead_timer: f32,
    pub anim: f32,
    pub moving: bool,
    pub speed: f32,
    pub damage: f32,
    pub attack_range: f32,
    pub sight: f32,
    pub radius: f32,
    pub path: Vec<(f32, f32)>,
    pub path_cd: f32,
}

impl Enemy {
    pub fn new(kind: EnemyKind, x: f32, y: f32) -> Self {
        let (hp, speed, damage, range, sight, radius, cd) = match kind {
            EnemyKind::Drowned => (45.0, 1.22, 8.0, 0.96, 9.5, 0.22, 1.35),
            EnemyKind::Rustclaw => (70.0, 1.42, 13.0, 1.18, 10.5, 0.28, 1.45),
            EnemyKind::Matriarch => (160.0, 1.52, 17.0, 1.42, 80.0, 0.34, 1.5),
        };
        Enemy {
            kind,
            x,
            y,
            hp,
            max_hp: hp,
            alive: true,
            active: true,
            aggro: false,
            attack_cd: 0.0,
            attack_cd_max: cd,
            hit_flash: 0.0,
            dead_timer: 0.0,
            anim: 0.0,
            moving: false,
            speed,
            damage,
            attack_range: range,
            sight,
            radius,
            path: Vec::new(),
            path_cd: 0.0,
        }
    }

    pub fn name(&self) -> &'static str {
        match self.kind {
            EnemyKind::Drowned => "DROWNED",
            EnemyKind::Rustclaw => "RUSTCLAW",
            EnemyKind::Matriarch => "RUSTCLAW MATRIARCH",
        }
    }

    pub fn sprite(&self) -> Spr {
        match self.kind {
            EnemyKind::Drowned => {
                if self.moving && (self.anim as i32) % 2 == 1 {
                    Spr::Drowned1
                } else {
                    Spr::Drowned0
                }
            }
            EnemyKind::Rustclaw | EnemyKind::Matriarch => {
                if self.moving && (self.anim as i32) % 2 == 1 {
                    Spr::Rustclaw1
                } else {
                    Spr::Rustclaw0
                }
            }
        }
    }

    pub fn dims(&self) -> (f32, f32) {
        match self.kind {
            EnemyKind::Drowned => (1.24, 1.90),
            EnemyKind::Rustclaw => (1.62, 1.23),
            EnemyKind::Matriarch => (3.05, 2.32),
        }
    }

    pub fn hit_half_width(&self) -> f32 {
        match self.kind {
            EnemyKind::Drowned => 0.42,
            EnemyKind::Rustclaw => 0.62,
            EnemyKind::Matriarch => 1.05,
        }
    }

    pub fn kill_reward(&self) -> (u32, u32) {
        match self.kind {
            EnemyKind::Drowned => (6, 4),
            EnemyKind::Rustclaw => (14, 6),
            EnemyKind::Matriarch => (50, 12),
        }
    }

    pub fn float_height(&self) -> f32 {
        match self.kind {
            EnemyKind::Drowned => 1.95,
            EnemyKind::Rustclaw => 1.20,
            EnemyKind::Matriarch => 2.35,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Checkpoint {
    pub px: f32,
    pub py: f32,
    pub yaw: f32,
    pub look_up: f32,
    pub hp: f32,
    pub ap: f32,
    pub stims: u32,
    pub mag: u32,
    pub ammo: u32,
    pub caps: u32,
    pub tube: bool,
    pub tube_installed: bool,
    pub has_manifest: bool,
    pub knows_manifest: bool,
    pub speech_done: bool,
    pub mama_met: bool,
    pub stage: Stage,
    pub broadcast: Option<BroadcastKind>,
    pub enemies: Vec<Enemy>,
    pub containers_opened: Vec<bool>,
    pub kills: u32,
    pub shots: u32,
    pub elapsed: f32,
    pub rng: u64,
}

// ----------------------------------------------------------------- game

pub struct Game {
    pub world: World,
    pub tex: Textures,
    pub sprites: Sprites,
    pub scene: Scene,
    pub gun: Canvas,
    pub canvas: Canvas,
    pub mode: Mode,
    /// Monotonic animation clock (keeps water and attract camera moving in menus).
    pub time: f32,
    /// Time spent actually playing, for the ending stats.
    pub elapsed: f32,

    pub px: f32,
    pub py: f32,
    pub yaw: f32,
    pub look_up: f32,

    pub hp: f32,
    pub ap: f32,
    pub stims: u32,
    pub mag: u32,
    pub ammo: u32,
    pub caps: u32,

    pub tube: bool,
    pub tube_installed: bool,
    pub has_manifest: bool,
    pub knows_manifest: bool,
    pub speech_done: bool,
    pub mama_met: bool,
    pub stage: Stage,
    pub broadcast: Option<BroadcastKind>,

    pub enemies: Vec<Enemy>,
    pub containers_opened: Vec<bool>,

    pub toasts: Vec<Toast>,
    pub floaters: Vec<Floater>,
    pub area_banner: Option<(String, f32, f32)>,
    pub zone: String,

    pub damage_flash: f32,
    pub muzzle: f32,
    pub gun_kick: f32,
    pub reload_timer: f32,
    pub shot_cd: f32,
    pub stim_cd: f32,
    pub step_phase: f32,
    pub bob_move: f32,
    pub kills: u32,
    pub shots: u32,
    pub victory_delay: f32,

    pub rng: u64,
    pub checkpoint: Option<Checkpoint>,
    pub quit_requested: bool,
}

impl Game {
    pub fn new() -> Self {
        let world = World::new();
        let tex = Textures::build();
        let sprites = Sprites::build();
        let scene = scene::build(&world, &tex, &sprites);
        let gun = gun_sprite();
        let canvas = Canvas::new(SCREEN_W, SCREEN_H);
        let mut g = Game {
            world,
            tex,
            sprites,
            scene,
            gun,
            canvas,
            mode: Mode::Title { sel: 0 },
            time: 0.0,
            elapsed: 0.0,
            px: PLAYER_SPAWN.0,
            py: PLAYER_SPAWN.1,
            yaw: PLAYER_START_YAW,
            look_up: 0.0,
            hp: 100.0,
            ap: AP_MAX,
            stims: 2,
            mag: MAG_CAP,
            ammo: 48,
            caps: 37,
            tube: false,
            tube_installed: false,
            has_manifest: false,
            knows_manifest: false,
            speech_done: false,
            mama_met: false,
            stage: Stage::TalkToMama,
            broadcast: None,
            enemies: Vec::new(),
            containers_opened: Vec::new(),
            toasts: Vec::new(),
            floaters: Vec::new(),
            area_banner: None,
            zone: "PELICAN CAY".to_string(),
            damage_flash: 0.0,
            muzzle: 0.0,
            gun_kick: 0.0,
            reload_timer: 0.0,
            shot_cd: 0.0,
            stim_cd: 0.0,
            step_phase: 0.0,
            bob_move: 0.0,
            kills: 0,
            shots: 0,
            victory_delay: 0.0,
            rng: 0x9E37_79B9_7F4A_7C15,
            checkpoint: None,
            quit_requested: false,
        };
        g.reset_sim();
        g.mode = Mode::Title { sel: 0 };
        g
    }

    // ------------------------------------------------------------- utility

    pub fn rand(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        ((x >> 11) as f64 / (1u64 << 53) as f64) as f32
    }

    pub fn toast(&mut self, text: impl Into<String>, color: u32) {
        self.toasts.push(Toast { text: text.into(), ttl: 4.2, total: 4.2, color });
        let n = self.toasts.len();
        if n > 5 {
            self.toasts.drain(0..n - 5);
        }
    }

    pub fn banner(&mut self, text: &str, duration: f32) {
        self.area_banner = Some((text.to_string(), duration, duration));
    }

    pub fn push_floater(&mut self, wx: f32, wy: f32, z: f32, text: String, color: u32) {
        self.floaters.push(Floater { wx, wy, z, text, color, ttl: 1.15, total: 1.15 });
        if self.floaters.len() > 14 {
            self.floaters.remove(0);
        }
    }

    pub fn wants_pointer_lock(&self) -> bool {
        matches!(self.mode, Mode::Playing | Mode::Tide { .. })
    }

    fn tick_overlays(&mut self, dt: f32) {
        for t in self.toasts.iter_mut() {
            t.ttl -= dt;
        }
        self.toasts.retain(|t| t.ttl > 0.0);
        if let Some((_, ttl, _)) = self.area_banner.as_mut() {
            *ttl -= dt;
            if *ttl <= 0.0 {
                self.area_banner = None;
            }
        }
    }

    // ------------------------------------------------------------- lifecycle

    fn reset_sim(&mut self) {
        self.px = PLAYER_SPAWN.0;
        self.py = PLAYER_SPAWN.1;
        self.yaw = PLAYER_START_YAW;
        self.look_up = 0.0;
        self.hp = 100.0;
        self.ap = AP_MAX;
        self.stims = 2;
        self.mag = MAG_CAP;
        self.ammo = 48;
        self.caps = 37;
        self.tube = false;
        self.tube_installed = false;
        self.has_manifest = false;
        self.knows_manifest = false;
        self.speech_done = false;
        self.mama_met = false;
        self.stage = Stage::TalkToMama;
        self.broadcast = None;
        self.enemies.clear();
        for def in &self.world.enemies {
            self.enemies.push(Enemy::new(def.kind, def.x, def.y));
        }
        let mut boss = Enemy::new(EnemyKind::Matriarch, 38.5, 21.2);
        boss.active = false;
        boss.alive = false;
        self.enemies.push(boss);
        self.containers_opened = vec![false; self.world.containers.len()];
        self.toasts.clear();
        self.floaters.clear();
        self.area_banner = None;
        self.zone = "PELICAN CAY".to_string();
        self.damage_flash = 0.0;
        self.muzzle = 0.0;
        self.gun_kick = 0.0;
        self.reload_timer = 0.0;
        self.shot_cd = 0.0;
        self.stim_cd = 0.0;
        self.step_phase = 0.0;
        self.bob_move = 0.0;
        self.kills = 0;
        self.shots = 0;
        self.victory_delay = 0.0;
        self.elapsed = 0.0;
        self.rng = 0x9E37_79B9_7F4A_7C15;
        self.checkpoint = None;
    }

    fn start_new_game(&mut self) {
        self.reset_sim();
        self.mode = Mode::Intro { card: 0 };
    }

    fn begin_play(&mut self) {
        self.mode = Mode::Playing;
        self.save_checkpoint();
        self.zone = "PELICAN CAY".to_string();
        self.banner("PELICAN CAY", 3.4);
        self.toast("NEW OBJECTIVE: TALK TO MAMA MARLIN", AMBER);
    }

    fn save_checkpoint(&mut self) {
        self.checkpoint = Some(Checkpoint {
            px: self.px,
            py: self.py,
            yaw: self.yaw,
            look_up: self.look_up,
            hp: self.hp,
            ap: self.ap,
            stims: self.stims,
            mag: self.mag,
            ammo: self.ammo,
            caps: self.caps,
            tube: self.tube,
            tube_installed: self.tube_installed,
            has_manifest: self.has_manifest,
            knows_manifest: self.knows_manifest,
            speech_done: self.speech_done,
            mama_met: self.mama_met,
            stage: self.stage,
            broadcast: self.broadcast,
            enemies: self.enemies.clone(),
            containers_opened: self.containers_opened.clone(),
            kills: self.kills,
            shots: self.shots,
            elapsed: self.elapsed,
            rng: self.rng,
        });
    }

    fn restore_checkpoint(&mut self) {
        let cp = self.checkpoint.clone();
        if let Some(cp) = cp {
            self.px = cp.px;
            self.py = cp.py;
            self.yaw = cp.yaw;
            self.look_up = cp.look_up;
            self.hp = cp.hp.max(35.0);
            self.ap = cp.ap;
            self.stims = cp.stims.max(1);
            self.mag = cp.mag.max(4);
            self.ammo = cp.ammo;
            self.caps = cp.caps;
            self.tube = cp.tube;
            self.tube_installed = cp.tube_installed;
            self.has_manifest = cp.has_manifest;
            self.knows_manifest = cp.knows_manifest;
            self.speech_done = cp.speech_done;
            self.mama_met = cp.mama_met;
            self.stage = cp.stage;
            self.broadcast = cp.broadcast;
            self.enemies = cp.enemies;
            self.containers_opened = cp.containers_opened;
            self.kills = cp.kills;
            self.shots = cp.shots;
            self.elapsed = cp.elapsed;
            self.rng = cp.rng;
            self.toasts.clear();
            self.floaters.clear();
            self.damage_flash = 0.0;
            self.muzzle = 0.0;
            self.gun_kick = 0.0;
            self.reload_timer = 0.0;
            self.shot_cd = 0.0;
            self.stim_cd = 0.0;
            self.victory_delay = 0.0;
            self.mode = Mode::Playing;
            self.zone = self.world.area_name(self.px, self.py).unwrap_or("PELICAN CAY").to_string();
            self.toast("CHECKPOINT RESTORED", SEAFOAM);
            self.banner("BACK ON THE CAY", 2.4);
        } else {
            self.start_new_game();
        }
    }

    fn die(&mut self) {
        self.hp = 0.0;
        self.reload_timer = 0.0;
        self.mode = Mode::Dead;
        self.floaters.clear();
    }

    fn finish_game(&mut self) {
        if self.broadcast.is_some() {
            self.stage = Stage::Done;
            self.mode = Mode::Ending { slide: 0 };
        }
    }

    // ------------------------------------------------------------ objectives

    pub fn objective(&self) -> (String, Option<(f32, f32)>) {
        match self.stage {
            Stage::TalkToMama => (
                "TALK TO MAMA MARLIN AT THE SALTY PELICAN.".to_string(),
                Some((11.0, 32.6)),
            ),
            Stage::FindTube => (
                "SEARCH THE CORAL COURT LOCKBOX FOR THE VACUUM TUBE.".to_string(),
                Some((26.5, 26.5)),
            ),
            Stage::GoToRelay => {
                if self.tube_installed {
                    (
                        "BROADCAST THE SIGNAL FROM THE RELAY TERMINAL.".to_string(),
                        Some((38.5, 11.0)),
                    )
                } else {
                    (
                        "REACH SUGARLOAF RELAY AND INSTALL THE TUBE.".to_string(),
                        Some((38.5, 11.0)),
                    )
                }
            }
            Stage::DefendRelay => (
                "DEFEND THE RELAY: DESTROY THE RUSTCLAW MATRIARCH.".to_string(),
                self.boss_position(),
            ),
            Stage::Done => ("SIGNAL SENT. THE KEYS WILL REMEMBER.".to_string(), None),
        }
    }

    pub fn boss_position(&self) -> Option<(f32, f32)> {
        if let Some(e) = self.enemies.iter().find(|e| e.kind == EnemyKind::Matriarch) {
            if e.active && e.alive {
                return Some((e.x, e.y));
            }
        }
        if self.stage == Stage::DefendRelay {
            Some((38.5, 21.2))
        } else {
            None
        }
    }

    pub fn compass_heading_deg(&self) -> f32 {
        // yaw = -PI/2 is north; increasing yaw turns right (clockwise).
        (self.yaw + std::f32::consts::FRAC_PI_2).to_degrees().rem_euclid(360.0)
    }

    // ------------------------------------------------------------- input loop

    /// Advances the whole game by one frame. Drawing happens separately in
    /// `ui::render` so tests can render any state without running the clock.
    pub fn update(&mut self, input: &Input, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        self.time += dt;
        self.tick_overlays(dt);

        let mode = self.mode.clone();
        match mode {
            Mode::Title { sel } => self.update_title(input, sel),
            Mode::Help { from_title } => {
                if input.pressed_escape || input.confirm() {
                    self.mode = if from_title {
                        Mode::Title { sel: 1 }
                    } else {
                        Mode::Pause { sel: 1 }
                    };
                }
            }
            Mode::Intro { card } => {
                if input.pressed_escape {
                    self.begin_play();
                } else if input.confirm() {
                    if card + 1 >= 3 {
                        self.begin_play();
                    } else {
                        self.mode = Mode::Intro { card: card + 1 };
                    }
                }
            }
            Mode::Playing => self.update_playing(input, dt),
            Mode::Tide { target, part } => self.update_tide(input, target, part),
            Mode::Dialogue { node, sel } => self.update_dialogue(input, node, sel),
            Mode::Loot { c } => {
                if input.pressed_escape {
                    self.mode = Mode::Playing;
                } else if input.confirm() || input.pressed_e {
                    self.take_loot(c);
                }
            }
            Mode::Terminal { page, sel } => self.update_terminal(input, page, sel),
            Mode::Pad { tab, sel } => self.update_pad(input, tab, sel),
            Mode::Pause { sel } => self.update_pause(input, sel),
            Mode::Dead => {
                if input.pressed_escape {
                    self.mode = Mode::Title { sel: 0 };
                } else if input.confirm() {
                    self.restore_checkpoint();
                }
            }
            Mode::Ending { slide } => {
                if input.pressed_escape {
                    self.mode = Mode::Title { sel: 0 };
                } else if input.confirm() {
                    if slide == 0 {
                        self.mode = Mode::Ending { slide: 1 };
                    } else {
                        self.mode = Mode::Title { sel: 0 };
                    }
                }
            }
        }
    }

    fn update_title(&mut self, input: &Input, sel: usize) {
        let mut sel = sel.min(2);
        if input.pressed_w || input.pressed_up {
            sel = if sel == 0 { 2 } else { sel - 1 };
        }
        if input.pressed_s || input.pressed_down {
            sel = (sel + 1) % 3;
        }
        if let Some(n) = input.number() {
            if n < 3 {
                sel = n;
                self.activate_title(sel);
                return;
            }
        }
        if input.pressed_enter || input.pressed_space || input.pressed_lmb {
            self.activate_title(sel);
            return;
        }
        self.mode = Mode::Title { sel };
    }

    fn activate_title(&mut self, sel: usize) {
        match sel {
            0 => self.start_new_game(),
            1 => self.mode = Mode::Help { from_title: true },
            _ => self.quit_requested = true,
        }
    }

    fn update_pause(&mut self, input: &Input, sel: usize) {
        if input.pressed_escape {
            self.mode = Mode::Playing;
            return;
        }
        let mut sel = sel.min(3);
        if input.pressed_w || input.pressed_up {
            sel = if sel == 0 { 3 } else { sel - 1 };
        }
        if input.pressed_s || input.pressed_down {
            sel = (sel + 1) % 4;
        }
        if let Some(n) = input.number() {
            if n < 4 {
                sel = n;
                self.activate_pause(sel);
                return;
            }
        }
        if input.confirm() {
            self.activate_pause(sel);
            return;
        }
        self.mode = Mode::Pause { sel };
    }

    fn activate_pause(&mut self, sel: usize) {
        match sel {
            0 => self.mode = Mode::Playing,
            1 => self.mode = Mode::Help { from_title: false },
            2 => self.mode = Mode::Title { sel: 0 },
            _ => self.quit_requested = true,
        }
    }

    // ---------------------------------------------------------------- playing

    fn update_playing(&mut self, input: &Input, dt: f32) {
        self.muzzle = (self.muzzle - dt).max(0.0);
        self.shot_cd = (self.shot_cd - dt).max(0.0);
        self.stim_cd = (self.stim_cd - dt).max(0.0);
        self.damage_flash = (self.damage_flash - dt * 2.4).max(0.0);
        self.gun_kick = (self.gun_kick - dt * 7.5).max(0.0);
        self.bob_move = (self.bob_move - dt * 6.0).max(0.0);
        self.ap = (self.ap + dt * 0.55).min(AP_MAX);
        for f in self.floaters.iter_mut() {
            f.ttl -= dt;
        }
        self.floaters.retain(|f| f.ttl > 0.0);

        // Reload completion.
        if self.reload_timer > 0.0 {
            self.reload_timer -= dt;
            if self.reload_timer <= 0.0 {
                self.reload_timer = 0.0;
                let need = MAG_CAP.saturating_sub(self.mag);
                let take = need.min(self.ammo);
                self.mag += take;
                self.ammo -= take;
                if take > 0 {
                    self.toast(format!("RELOADED  +{}", take), AMBER);
                }
            }
        }

        if input.pressed_escape {
            self.mode = Mode::Pause { sel: 0 };
            return;
        }
        if input.pressed_tab {
            self.mode = Mode::Pad { tab: 0, sel: 0 };
            return;
        }
        if input.pressed_h {
            self.use_stimpak();
        }
        if input.pressed_r {
            self.start_reload();
        }
        if input.pressed_q {
            self.enter_tide();
            if matches!(self.mode, Mode::Tide { .. }) {
                return;
            }
        }

        self.elapsed += dt;

        if self.victory_delay > 0.0 {
            self.victory_delay -= dt;
            if self.victory_delay <= 0.0 {
                self.victory_delay = 0.0;
                self.finish_game();
                return;
            }
        }

        if input.pressed_e {
            if let Some(idx) = self.nearest_interactable() {
                self.interact(idx);
                if !matches!(self.mode, Mode::Playing) {
                    return;
                }
            }
        }

        if input.pressed_lmb || input.pressed_space {
            self.fire_weapon();
        }

        // Look: mouse plus arrow keys.
        let turn = 2.35 * dt;
        if input.down_left {
            self.yaw -= turn;
        }
        if input.down_right {
            self.yaw += turn;
        }
        let pitch_speed = 1.55 * dt;
        if input.down_up {
            self.look_up += pitch_speed;
        }
        if input.down_down {
            self.look_up -= pitch_speed;
        }
        self.yaw += input.mouse_dx * 0.0032;
        self.look_up -= input.mouse_dy * 0.0024;
        self.look_up = self.look_up.clamp(-0.62, 0.62);
        // Keep yaw in a sane range to avoid float drift on very long sessions.
        if self.yaw > std::f32::consts::TAU {
            self.yaw -= std::f32::consts::TAU;
        } else if self.yaw < -std::f32::consts::TAU {
            self.yaw += std::f32::consts::TAU;
        }

        // Move.
        let mut fwd = 0.0f32;
        let mut strafe = 0.0f32;
        if input.down_w {
            fwd += 1.0;
        }
        if input.down_s {
            fwd -= 1.0;
        }
        if input.down_d {
            strafe += 1.0;
        }
        if input.down_a {
            strafe -= 1.0;
        }
        if fwd != 0.0 || strafe != 0.0 {
            let len = (fwd * fwd + strafe * strafe).sqrt();
            fwd /= len;
            strafe /= len;
            let speed = if input.down_shift { 4.1 } else { 2.75 };
            let fx = self.yaw.cos();
            let fy = self.yaw.sin();
            let rx = -self.yaw.sin();
            let ry = self.yaw.cos();
            let vx = (fx * fwd + rx * strafe) * speed * dt;
            let vy = (fy * fwd + ry * strafe) * speed * dt;
            self.try_move(vx, vy);
            self.step_phase += speed * dt * 2.7;
            self.bob_move = (self.bob_move + dt * 5.0).min(1.0);
        }

        // Zone banners.
        if let Some(area) = self.world.area_name(self.px, self.py) {
            if area != self.zone {
                self.zone = area.to_string();
                self.banner(area, 3.0);
            }
        }

        self.update_enemies(dt);
        if self.hp <= 0.0 {
            self.die();
        }
    }

    fn try_move(&mut self, dx: f32, dy: f32) {
        let r = PLAYER_RADIUS;
        // X axis, with a tiny doorway nudge.
        let nx = self.px + dx;
        if self.world.can_stand(nx, self.py, r) {
            self.px = nx;
        } else if dx.abs() > 0.0001 {
            for off in [0.035f32, -0.035, 0.07, -0.07, 0.11, -0.11] {
                if self.world.can_stand(nx, self.py + off, r) && self.world.can_stand(self.px, self.py + off, r) {
                    self.px = nx;
                    self.py += off * 0.4;
                    break;
                }
            }
        }
        // Y axis.
        let ny = self.py + dy;
        if self.world.can_stand(self.px, ny, r) {
            self.py = ny;
        } else if dy.abs() > 0.0001 {
            for off in [0.035f32, -0.035, 0.07, -0.07, 0.11, -0.11] {
                if self.world.can_stand(self.px + off, ny, r) && self.world.can_stand(self.px + off, self.py, r) {
                    self.py = ny;
                    self.px += off * 0.4;
                    break;
                }
            }
        }
    }

    fn nearest_interactable(&self) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        let fx = self.yaw.cos();
        let fy = self.yaw.sin();
        for (i, it) in self.world.interactables.iter().enumerate() {
            if let InteractKind::Container(c) = it.kind {
                if self.containers_opened.get(c).copied().unwrap_or(false) {
                    continue;
                }
            }
            let dx = it.x - self.px;
            let dy = it.y - self.py;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > 4.8 {
                continue;
            }
            let dot = if dist > 0.85 {
                let d = (dx * fx + dy * fy) / dist;
                if d < 0.12 {
                    continue;
                }
                d
            } else {
                1.0
            };
            // Prefer what the player is looking at, not merely the nearest thing.
            let score = dist + (1.0 - dot.max(0.0)) * 3.6;
            if best.map(|(_, s)| score < s).unwrap_or(true) {
                best = Some((i, score));
            }
        }
        best.map(|(i, _)| i)
    }

    pub fn prompt_text(&self) -> Option<&'static str> {
        if !matches!(self.mode, Mode::Playing) {
            return None;
        }
        self.nearest_interactable().map(|i| self.world.interactables[i].prompt)
    }

    fn interact(&mut self, idx: usize) {
        if idx >= self.world.interactables.len() {
            return;
        }
        let kind = self.world.interactables[idx].kind;
        match kind {
            InteractKind::Mama => {
                let root = if self.stage == Stage::TalkToMama {
                    if self.mama_met {
                        1
                    } else {
                        0
                    }
                } else {
                    100
                };
                self.mama_met = true;
                self.mode = Mode::Dialogue { node: root, sel: 0 };
            }
            InteractKind::Terminal => {
                self.mode = Mode::Terminal { page: TermPage::Main, sel: 0 };
            }
            InteractKind::Container(c) => {
                if !self.containers_opened.get(c).copied().unwrap_or(false) {
                    self.mode = Mode::Loot { c };
                }
            }
        }
    }

    // ------------------------------------------------------------- combat

    fn start_reload(&mut self) {
        if self.reload_timer > 0.0 {
            return;
        }
        if self.mag >= MAG_CAP {
            self.toast("MAGAZINE FULL", MUTED);
        } else if self.ammo == 0 {
            self.toast("NO RESERVE AMMO", CORAL);
        } else {
            self.reload_timer = 1.15;
        }
    }

    fn use_stimpak(&mut self) {
        if self.stim_cd > 0.0 {
            return;
        }
        if self.stims == 0 {
            self.toast("NO STIMPAKS", CORAL);
            return;
        }
        if self.hp >= 99.5 {
            self.toast("HEALTH ALREADY FULL", MUTED);
            return;
        }
        self.stims -= 1;
        self.hp = (self.hp + STIM_HEAL).min(100.0);
        self.stim_cd = 0.8;
        self.toast("STIMPAK USED  +45 HP", SEAFOAM);
        self.push_floater(self.px, self.py, 1.2, "HEAL".to_string(), SEAFOAM);
    }

    fn manual_target(&self) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (i, e) in self.enemies.iter().enumerate() {
            if !e.active || !e.alive {
                continue;
            }
            let rx = e.x - self.px;
            let ry = e.y - self.py;
            let dist = (rx * rx + ry * ry).sqrt();
            if dist > 18.0 || dist < 0.05 {
                continue;
            }
            if !self.world.has_los(self.px, self.py, e.x, e.y) {
                continue;
            }
            let ang = (ry.atan2(rx) - self.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            let half = (e.hit_half_width() / dist).atan() + 0.012;
            if ang.abs() <= half {
                if best.map(|(_, a)| ang.abs() < a).unwrap_or(true) {
                    best = Some((i, ang.abs()));
                }
            }
        }
        best.map(|(i, _)| i)
    }

    pub fn crosshair_on_enemy(&self) -> bool {
        self.manual_target().is_some()
    }

    fn fire_weapon(&mut self) {
        if self.shot_cd > 0.0 || self.reload_timer > 0.0 {
            return;
        }
        if self.mag == 0 {
            if self.ammo > 0 {
                self.start_reload();
            } else {
                self.toast("OUT OF AMMO", CORAL);
            }
            return;
        }
        let target = self.manual_target();
        self.mag -= 1;
        self.shots += 1;
        self.shot_cd = 0.25;
        self.muzzle = 0.085;
        self.gun_kick = 1.0;
        if let Some(idx) = target {
            let crit = self.rand() < 0.14;
            let mut dmg = 15.0 + self.rand() * 9.0;
            if crit {
                dmg *= 1.55;
            }
            self.apply_damage(idx, dmg, crit);
        }
        if self.mag == 0 && self.ammo > 0 {
            self.toast("MAGAZINE EMPTY  -  [R] RELOAD", AMBER);
        }
    }

    fn apply_damage(&mut self, idx: usize, amount: f32, crit: bool) {
        if idx >= self.enemies.len() {
            return;
        }
        let (alive, wx, wy, fz, kind, name, reward) = {
            let e = &self.enemies[idx];
            (e.alive, e.x, e.y, e.float_height(), e.kind, e.name(), e.kill_reward())
        };
        if !alive {
            return;
        }
        let before_alive = true;
        let (now_alive, overkill) = {
            let e = &mut self.enemies[idx];
            e.hp -= amount;
            e.hit_flash = 1.0;
            e.aggro = true;
            e.path_cd = 0.0;
            let dead = e.hp <= 0.0;
            if dead {
                e.hp = 0.0;
                e.alive = false;
                e.moving = false;
                e.dead_timer = 0.9;
                e.path.clear();
            }
            (!dead, dead)
        };
        let dmg_text = format!("-{}", amount.round() as i32);
        self.push_floater(
            wx,
            wy,
            fz,
            dmg_text,
            if crit { GOLD } else { AMBER },
        );
        if crit && now_alive {
            self.push_floater(wx, wy, fz + 0.25, "CRIT!".to_string(), PINK);
        }
        if before_alive && overkill {
            self.kills += 1;
            self.caps += reward.0;
            self.ammo += reward.1;
            self.push_floater(wx, wy, fz + 0.2, "DOWN".to_string(), CORAL);
            self.toast(
                format!("{} DOWN  +{} CAPS  +{} RDS", name, reward.0, reward.1),
                AMBER,
            );
            if kind == EnemyKind::Matriarch && self.stage == Stage::DefendRelay {
                self.stage = Stage::Done;
                self.victory_delay = 2.3;
                self.toast("SIGNAL CLEAR  -  TRANSMISSION COMPLETE", SEAFOAM);
            }
        }
    }

    // ---------------------------------------------------------------- T.I.D.E.

    pub fn tide_targets(&self) -> Vec<usize> {
        let mut out: Vec<(usize, f32)> = Vec::new();
        for (i, e) in self.enemies.iter().enumerate() {
            if !e.active || !e.alive {
                continue;
            }
            let dx = e.x - self.px;
            let dy = e.y - self.py;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > 15.0 {
                continue;
            }
            if !self.world.has_los(self.px, self.py, e.x, e.y) {
                continue;
            }
            out.push((i, dist));
        }
        out.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        out.into_iter().map(|(i, _)| i).collect()
    }

    pub fn ap_cost(part: usize) -> f32 {
        match part {
            0 => 3.0,
            _ => 2.0,
        }
    }

    pub fn part_name(part: usize) -> &'static str {
        match part {
            0 => "HEAD",
            1 => "TORSO",
            _ => "LEGS",
        }
    }

    pub fn tide_chance(&self, idx: usize, part: usize) -> f32 {
        let e = match self.enemies.get(idx) {
            Some(e) if e.active && e.alive => e,
            _ => return 0.0,
        };
        let dist = ((e.x - self.px).powi(2) + (e.y - self.py).powi(2)).sqrt();
        let mut base = 0.96 - dist * 0.024;
        if !e.aggro {
            base -= 0.04;
        }
        let mult = match part {
            0 => 0.62,
            1 => 1.0,
            _ => 0.78,
        };
        (base * mult).clamp(0.05, 0.95)
    }

    fn tide_damage(&mut self, idx: usize, part: usize) -> f32 {
        let mult = match part {
            0 => 1.9,
            1 => 1.0,
            _ => 0.78,
        };
        let mut base = BASE_DAMAGE + self.rand() * 9.0;
        if let Some(e) = self.enemies.get(idx) {
            if e.kind == EnemyKind::Matriarch {
                base *= 0.82;
            }
        }
        base * mult
    }

    fn enter_tide(&mut self) {
        let targets = self.tide_targets();
        if targets.is_empty() {
            self.toast("T.I.D.E.: NO TARGETS IN SIGHT", MUTED);
            return;
        }
        self.muzzle = 0.0;
        self.gun_kick = 0.0;
        self.mode = Mode::Tide { target: targets[0], part: 1 };
    }

    fn update_tide(&mut self, input: &Input, target: usize, part: usize) {
        let valid = self.tide_targets();
        if valid.is_empty() {
            self.mode = Mode::Playing;
            return;
        }
        let mut target = target;
        let mut part = part % 3;
        if !valid.contains(&target) {
            target = valid[0];
        }
        if input.pressed_q || input.pressed_escape || input.pressed_tab {
            self.mode = Mode::Playing;
            return;
        }
        if input.pressed_a || input.pressed_left {
            let pos = valid.iter().position(|&v| v == target).unwrap_or(0);
            target = valid[(pos + valid.len() - 1) % valid.len()];
        }
        if input.pressed_d || input.pressed_right {
            let pos = valid.iter().position(|&v| v == target).unwrap_or(0);
            target = valid[(pos + 1) % valid.len()];
        }
        if input.pressed_w || input.pressed_up {
            part = (part + 2) % 3;
        }
        if input.pressed_s || input.pressed_down {
            part = (part + 1) % 3;
        }
        if input.pressed_1 {
            part = 0;
        }
        if input.pressed_2 {
            part = 1;
        }
        if input.pressed_3 {
            part = 2;
        }
        if input.pressed_space || input.pressed_lmb {
            self.tide_fire(target, part);
            if !matches!(self.mode, Mode::Tide { .. }) {
                return;
            }
        }
        self.mode = Mode::Tide { target, part };
    }

    fn tide_fire(&mut self, target: usize, part: usize) {
        let cost = Self::ap_cost(part);
        if self.ap + 1e-4 < cost {
            self.toast("NOT ENOUGH AP  -  [Q] EXIT T.I.D.E.", AMBER);
            return;
        }
        if target >= self.enemies.len() || !self.enemies[target].active || !self.enemies[target].alive {
            self.mode = Mode::Playing;
            return;
        }
        self.ap = (self.ap - cost).max(0.0);
        self.shots += 1;
        self.muzzle = 0.07;
        let chance = self.tide_chance(target, part);
        let roll = self.rand();
        if roll <= chance {
            let dmg = self.tide_damage(target, part);
            let (wx, wy, fz) = {
                let e = &self.enemies[target];
                (e.x, e.y, e.float_height())
            };
            if part == 0 {
                self.push_floater(wx, wy, fz + 0.32, "HEAD SHOT".to_string(), GOLD);
            }
            self.apply_damage(target, dmg, part == 0);
            if !self.enemies[target].alive {
                self.mode = Mode::Playing;
            }
        } else {
            let (wx, wy, fz) = {
                let e = &self.enemies[target];
                (e.x, e.y, e.float_height())
            };
            self.push_floater(wx, wy, fz + 0.15, "MISS".to_string(), MUTED);
        }
    }

    // --------------------------------------------------------------- enemies

    fn update_enemies(&mut self, dt: f32) {
        let px = self.px;
        let py = self.py;
        let mut pending_damage = 0.0f32;

        for i in 0..self.enemies.len() {
            if !self.enemies[i].active {
                continue;
            }
            if !self.enemies[i].alive {
                if self.enemies[i].dead_timer > 0.0 {
                    self.enemies[i].dead_timer = (self.enemies[i].dead_timer - dt).max(0.0);
                }
                continue;
            }
            self.enemies[i].hit_flash = (self.enemies[i].hit_flash - dt * 4.0).max(0.0);
            self.enemies[i].attack_cd = (self.enemies[i].attack_cd - dt).max(0.0);
            self.enemies[i].path_cd -= dt;

            let (ex, ey, kind, sight, speed, range, radius, damage, cd_max) = {
                let e = &self.enemies[i];
                (e.x, e.y, e.kind, e.sight, e.speed, e.attack_range, e.radius, e.damage, e.attack_cd_max)
            };
            let dx = px - ex;
            let dy = py - ey;
            let dist = (dx * dx + dy * dy).sqrt();

            if !self.enemies[i].aggro {
                if dist <= sight && self.world.has_los(ex, ey, px, py) {
                    self.enemies[i].aggro = true;
                    self.enemies[i].path_cd = 0.0;
                } else {
                    self.enemies[i].moving = false;
                    continue;
                }
            }

            // Close enough to strike.
            if dist <= range {
                self.enemies[i].moving = false;
                if self.enemies[i].attack_cd <= 0.0 {
                    pending_damage += damage;
                    self.enemies[i].attack_cd = cd_max;
                    self.enemies[i].anim += 1.0;
                }
                continue;
            }

            // Choose a steering target: direct if close with line of sight, else BFS waypoints.
            let direct = dist < 3.0 && self.world.has_los(ex, ey, px, py);
            let mut target = (px, py);
            if !direct {
                if self.enemies[i].path_cd <= 0.0 || self.enemies[i].path.is_empty() {
                    let sx = ex.floor() as i32;
                    let sy = ey.floor() as i32;
                    let tx = px.floor() as i32;
                    let ty = py.floor() as i32;
                    let path = find_path(&self.world, sx, sy, tx, ty);
                    self.enemies[i].path = path;
                    self.enemies[i].path_cd = 0.45 + (i as f32) * 0.035;
                }
                while let Some(&wp) = self.enemies[i].path.first() {
                    let wdx = wp.0 - ex;
                    let wdy = wp.1 - ey;
                    if wdx * wdx + wdy * wdy < 0.13 * 0.13 {
                        self.enemies[i].path.remove(0);
                    } else {
                        break;
                    }
                }
                if let Some(&wp) = self.enemies[i].path.first() {
                    // Aim for the waypoint, but if we are in the target cell go straight for the player.
                    if wp.0.floor() as i32 == px.floor() as i32 && wp.1.floor() as i32 == py.floor() as i32 {
                        target = (px, py);
                    } else {
                        target = wp;
                    }
                }
            }
            let mdx = target.0 - ex;
            let mdy = target.1 - ey;
            let ml = (mdx * mdx + mdy * mdy).sqrt();
            if ml < 0.001 {
                continue;
            }
            let step_len = (speed * dt).min(ml);
            let mut nx = ex + (mdx / ml) * step_len;
            let mut ny = ey + (mdy / ml) * step_len;
            let mut moved = false;
            if self.world.can_stand(nx, ny, radius) {
                self.enemies[i].x = nx;
                self.enemies[i].y = ny;
                moved = true;
            } else {
                // Try each axis separately.
                let mut ax = ex;
                let mut ay = ey;
                if self.world.can_stand(ex + (mdx / ml) * step_len, ey, radius) {
                    ax = ex + (mdx / ml) * step_len;
                }
                if self.world.can_stand(ax, ey + (mdy / ml) * step_len, radius) {
                    ay = ey + (mdy / ml) * step_len;
                }
                if (ax - ex).abs() + (ay - ey).abs() > 0.0001 {
                    self.enemies[i].x = ax;
                    self.enemies[i].y = ay;
                    moved = true;
                } else {
                    // Stuck on a doorway or corner; force a fresh path next tick.
                    self.enemies[i].path_cd = 0.0;
                    self.enemies[i].path.clear();
                }
                nx = ax;
                ny = ay;
                let _ = (nx, ny);
            }
            if moved {
                self.enemies[i].moving = true;
                self.enemies[i].anim += dt * 6.5;
            } else {
                self.enemies[i].moving = false;
            }
            // Face check for oversized boss against thin players: nothing to do.
            let _ = kind;
        }

        if pending_damage > 0.0 {
            self.hp -= pending_damage;
            self.damage_flash = (self.damage_flash + 0.62).min(1.0);
            self.push_floater(self.px, self.py, 1.35, format!("-{}", pending_damage.round() as i32), RED);
            if self.hp <= 0.0 {
                self.hp = 0.0;
            }
        }
    }

    // -------------------------------------------------------------- dialogue

    pub fn dialogue_view(&self, node: u8) -> (String, Vec<DialOption>) {
        let opt = |text: &str, act: DialAct, speech: bool| DialOption { text: text.to_string(), act, speech };
        match node {
            0 => (
                "Well, look what the tide dragged in. You're not from the Cay. You smell like diesel and bad luck.".to_string(),
                vec![
                    opt("I'm looking for work. Or a boat - whichever leaves first.", DialAct::Goto(1), false),
                    opt("Nice place. Does the sign still light up?", DialAct::Goto(2), false),
                    opt("Just passing through.", DialAct::Exit, false),
                ],
            ),
            1 => {
                let mut opts = vec![opt(
                    "I'll fix your relay. Point me at the road.",
                    DialAct::Accept,
                    false,
                )];
                if !self.knows_manifest {
                    opts.push(opt(
                        "[SPEECH 45] You look like someone hiding a spare tube and a secret.",
                        DialAct::Speech,
                        true,
                    ));
                }
                opts.push(opt("What in the Keys is a rustclaw?", DialAct::Goto(4), false));
                opts.push(opt("Not my storm, not my problem.", DialAct::Exit, false));
                (
                    "The Red Tide hits at sundown tomorrow. The relief barge Old Salt answers on the emergency band, but our relay at Sugarloaf Shoal is dead. A rustclaw nest moved in, and the amplifier tube is gone. I've got a spare hid at the Coral Court.".to_string(),
                    opts,
                )
            }
            2 => (
                "Sign's older than me. Still lights up when the generator feels like it. You want work, or you want to swap stories?".to_string(),
                vec![
                    opt("About that job...", DialAct::Goto(1), false),
                    opt("Just passing through.", DialAct::Exit, false),
                ],
            ),
            3 => (
                "Mama squints. 'Sharp eyes. Fine. Old Salt moves people off the islands and bills them for the salvage. But the Red Tide won't send a receipt. The tube's in the office lockbox at the Coral Court. Here - two Stimpaks, and don't tell the others I went soft.'".to_string(),
                vec![
                    opt("I'll fix your relay. Point me at the road.", DialAct::Accept, false),
                    opt("I need to think.", DialAct::Exit, false),
                ],
            ),
            4 => (
                "Big as a dog, claws like bolt cutters, and they hide in the surf. Aim for the eyes, or stay out of reach.".to_string(),
                vec![opt("Go on.", DialAct::Goto(1), false)],
            ),
            5 => (
                "Were us, once. The storm surge drowned them, and something else pulled them back. They don't stay in the water.".to_string(),
                vec![opt("Back.", DialAct::Goto(100), false)],
            ),
            6 => (
                "Rustclaws. Big ones. Aim for the eyes, watch the claws, and don't let the big one pin you in the open.".to_string(),
                vec![opt("On my way.", DialAct::Goto(100), false)],
            ),
            _ => {
                let mut opts: Vec<DialOption> = Vec::new();
                let text = match self.stage {
                    Stage::FindTube => {
                        opts.push(opt("I'll be back before the tide.", DialAct::Exit, false));
                        opts.push(opt("Who are the Drowned?", DialAct::Goto(5), false));
                        opts.push(opt("What's waiting at the relay?", DialAct::Goto(6), false));
                        "The lockbox is in the office at the Coral Court, just east along the old road. Take the tube, get to Sugarloaf, and call the Old Salt. Watch the road - the Drowned don't stay in the water.".to_string()
                    }
                    Stage::GoToRelay if !self.tube_installed => {
                        opts.push(opt("On my way.", DialAct::Exit, false));
                        opts.push(opt("What's waiting at the relay?", DialAct::Goto(6), false));
                        opts.push(opt("Who are the Drowned?", DialAct::Goto(5), false));
                        "You found it. Sugarloaf's north-east past the motel, up the old road. Plug that tube into the relay and send the signal. And Wreckrunner - read what's on that terminal before you send anything.".to_string()
                    }
                    Stage::GoToRelay => {
                        opts.push(opt("I'll handle it.", DialAct::Exit, false));
                        opts.push(opt("What's waiting at the relay?", DialAct::Goto(6), false));
                        "The carrier wave is warm - I can feel it in my fillings. Choose your signal, Wreckrunner. And keep that thing off my relay.".to_string()
                    }
                    Stage::DefendRelay => {
                        opts.push(opt("I'm on it.", DialAct::Exit, false));
                        "I can hear it from here! Keep that thing off the relay!".to_string()
                    }
                    _ => {
                        opts.push(opt("The Keys will remember.", DialAct::Exit, false));
                        "The signal's clear. Whatever comes next, Pelican Cay will meet it standing. Get some rest, Wreckrunner.".to_string()
                    }
                };
                (text, opts)
            }
        }
    }

    fn update_dialogue(&mut self, input: &Input, node: u8, sel: usize) {
        let (_, opts) = self.dialogue_view(node);
        if opts.is_empty() {
            self.mode = Mode::Playing;
            return;
        }
        if input.pressed_escape {
            self.mode = Mode::Playing;
            return;
        }
        let mut sel = sel.min(opts.len() - 1);
        if input.pressed_w || input.pressed_up {
            sel = if sel == 0 { opts.len() - 1 } else { sel - 1 };
        }
        if input.pressed_s || input.pressed_down {
            sel = (sel + 1) % opts.len();
        }
        if let Some(n) = input.number() {
            if n < opts.len() {
                self.choose_dialogue(node, n);
                return;
            }
        }
        if input.confirm() {
            self.choose_dialogue(node, sel);
            return;
        }
        self.mode = Mode::Dialogue { node, sel };
    }

    fn choose_dialogue(&mut self, node: u8, sel: usize) {
        let (_, opts) = self.dialogue_view(node);
        let chosen = match opts.get(sel) {
            Some(o) => o.clone(),
            None => return,
        };
        match chosen.act {
            DialAct::Exit => self.mode = Mode::Playing,
            DialAct::Goto(n) => self.mode = Mode::Dialogue { node: n, sel: 0 },
            DialAct::Speech => {
                self.knows_manifest = true;
                if !self.speech_done {
                    self.speech_done = true;
                    self.stims += 2;
                    self.toast("SPEECH CHECK PASSED [45]  +2 STIMPAKS", SEAFOAM);
                }
                self.mode = Mode::Dialogue { node: 3, sel: 0 };
            }
            DialAct::Accept => {
                if self.stage == Stage::TalkToMama {
                    self.stage = Stage::FindTube;
                    self.toast("QUEST UPDATED: DEAD AIR", AMBER);
                    self.save_checkpoint();
                }
                self.mode = Mode::Playing;
            }
        }
    }

    // ------------------------------------------------------------------ loot

    fn take_loot(&mut self, c: usize) {
        if c >= self.world.containers.len() || self.containers_opened.get(c).copied().unwrap_or(false) {
            self.mode = Mode::Playing;
            return;
        }
        let items = self.world.containers[c].items.clone();
        let mut got_tube = false;
        let mut got_manifest = false;
        let mut lines: Vec<String> = Vec::new();
        for item in &items {
            match item.kind {
                LootKind::Tube => {
                    self.tube = true;
                    got_tube = true;
                }
                LootKind::Ammo => self.ammo += item.qty,
                LootKind::Caps => self.caps += item.qty,
                LootKind::Stimpak => self.stims += item.qty,
                LootKind::Manifest => {
                    self.has_manifest = true;
                    got_manifest = true;
                }
            }
            lines.push(format!("{} x{}", item.name, item.qty));
        }
        if c < self.containers_opened.len() {
            self.containers_opened[c] = true;
        }
        if got_tube && self.stage == Stage::FindTube {
            self.stage = Stage::GoToRelay;
            self.toast("QUEST UPDATED: DEAD AIR", AMBER);
            self.toast("VACUUM TUBE ACQUIRED - HEAD FOR SUGARLOAF RELAY", SEAFOAM);
            self.save_checkpoint();
        }
        if got_manifest {
            self.toast("DATA ADDED: OLD SALT MANIFEST", SEAFOAM);
        } else if !lines.is_empty() {
            self.toast(format!("LOOTED: {}", lines.join("  ")), AMBER);
        }
        self.mode = Mode::Playing;
    }

    // -------------------------------------------------------------- terminal

    pub fn terminal_options(&self, page: TermPage) -> Vec<(String, TermAction)> {
        let mut out: Vec<(String, TermAction)> = Vec::new();
        match page {
            TermPage::Main => {
                if !self.tube_installed {
                    if self.tube {
                        out.push(("INSTALL VACUUM TUBE".to_string(), TermAction::Install));
                    }
                    out.push(("DIAGNOSTICS".to_string(), TermAction::ReadDiag));
                    out.push(("PLAY CIVIL DEFENSE LOG".to_string(), TermAction::ReadLog));
                    if self.has_manifest {
                        out.push(("READ OLD SALT MANIFEST".to_string(), TermAction::ReadManifest));
                    }
                    out.push(("DISCONNECT".to_string(), TermAction::Disconnect));
                } else {
                    out.push((
                        "BROADCAST: EVACUATION - CALL OLD SALT TO PELICAN CAY".to_string(),
                        TermAction::GoEvac,
                    ));
                    out.push((
                        "BROADCAST: ALL-CLEAR - TELL OLD SALT TO PASS BY".to_string(),
                        TermAction::GoAllClear,
                    ));
                    out.push(("PLAY CIVIL DEFENSE LOG".to_string(), TermAction::ReadLog));
                    if self.has_manifest {
                        out.push(("READ OLD SALT MANIFEST".to_string(), TermAction::ReadManifest));
                    }
                    out.push(("DISCONNECT".to_string(), TermAction::Disconnect));
                }
            }
            TermPage::Log | TermPage::Manifest | TermPage::Diag => {
                out.push(("BACK TO MAIN MENU".to_string(), TermAction::Back));
            }
            TermPage::ConfirmEvac => {
                out.push(("TRANSMIT EVACUATION SIGNAL".to_string(), TermAction::TransmitEvac));
                out.push(("BACK".to_string(), TermAction::Back));
            }
            TermPage::ConfirmAllClear => {
                out.push(("TRANSMIT ALL-CLEAR SIGNAL".to_string(), TermAction::TransmitAllClear));
                out.push(("BACK".to_string(), TermAction::Back));
            }
        }
        out
    }

    pub fn terminal_lines(&self, page: TermPage) -> Vec<String> {
        match page {
            TermPage::Log => vec![
                "CIVIL DEFENSE LOG #47 - 23 OCT 2077".to_string(),
                "The barges never came. The mainland stopped answering at 09:14. We kept the relay on solar and tide-cell power, but the amplifier tube went bad over the winter.".to_string(),
                "If you are reading this, Sugarloaf still works. Keep the tube dry. Keep the band open. God help the Keys.".to_string(),
            ],
            TermPage::Manifest => vec![
                "OLD SALT - GULF SALVAGE & RECOVERY - BARGE MANIFEST 12-C".to_string(),
                "Standing order: answer all 'evacuation' calls. Remove residents to barge. Process settlement salvage. Bill survivors for passage.".to_string(),
                "Handwritten note: 'They ain't rescuers. They're a tow truck with a manifest. - M.M.'".to_string(),
            ],
            TermPage::Diag => vec![
                "POWER: 62% (SOLAR ARRAY + TIDE CELL)".to_string(),
                "TRANSMITTER: STANDBY".to_string(),
                "CARRIER WAVE: OFFLINE".to_string(),
                format!(
                    "TUBE SOCKET: {}",
                    if self.tube_installed { "LOADED" } else { "EMPTY" }
                ),
                "EMERGENCY BAND 47.2 MC: LISTENING".to_string(),
                "WIND NE 18 KTS - RED TIDE ETA 14 HRS".to_string(),
                "OLD SALT STATUS: HOLDING 12 MILES SOUTHWEST".to_string(),
            ],
            TermPage::ConfirmEvac => vec![
                "BAND: EMERGENCY 47.2 MC".to_string(),
                "TO: OLD SALT (GULF SALVAGE & RECOVERY)".to_string(),
                "MESSAGE: 'EVACUATION REQUIRED - PELICAN CAY - ALL RESIDENTS'".to_string(),
                "Standing order on file: remove residents. Process settlement salvage. Bill survivors for passage.".to_string(),
            ],
            TermPage::ConfirmAllClear => vec![
                "BAND: EMERGENCY 47.2 MC".to_string(),
                "TO: OLD SALT (GULF SALVAGE & RECOVERY)".to_string(),
                "MESSAGE: 'ALL CLEAR - NO EVACUATION REQUIRED - PELICAN CAY'".to_string(),
                "Old Salt will pass Pelican Cay by. No evacuation will be provided.".to_string(),
            ],
            TermPage::Main => Vec::new(),
        }
    }

    fn update_terminal(&mut self, input: &Input, page: TermPage, sel: usize) {
        if input.pressed_escape {
            self.mode = Mode::Playing;
            return;
        }
        let opts = self.terminal_options(page);
        if opts.is_empty() {
            self.mode = Mode::Playing;
            return;
        }
        let mut sel = sel.min(opts.len() - 1);
        if input.pressed_w || input.pressed_up {
            sel = if sel == 0 { opts.len() - 1 } else { sel - 1 };
        }
        if input.pressed_s || input.pressed_down {
            sel = (sel + 1) % opts.len();
        }
        if let Some(n) = input.number() {
            if n < opts.len() {
                self.terminal_do(opts[n].1);
                return;
            }
        }
        if input.confirm() || input.pressed_e {
            self.terminal_do(opts[sel].1);
            return;
        }
        self.mode = Mode::Terminal { page, sel };
    }

    fn terminal_do(&mut self, action: TermAction) {
        match action {
            TermAction::Install => {
                if self.tube {
                    self.tube = false;
                    self.tube_installed = true;
                    self.toast("VACUUM TUBE INSTALLED. CARRIER WAVE READY.", GREEN);
                    self.save_checkpoint();
                }
                self.mode = Mode::Terminal { page: TermPage::Main, sel: 0 };
            }
            TermAction::GoEvac => self.mode = Mode::Terminal { page: TermPage::ConfirmEvac, sel: 0 },
            TermAction::GoAllClear => self.mode = Mode::Terminal { page: TermPage::ConfirmAllClear, sel: 0 },
            TermAction::ReadLog => self.mode = Mode::Terminal { page: TermPage::Log, sel: 0 },
            TermAction::ReadManifest => self.mode = Mode::Terminal { page: TermPage::Manifest, sel: 0 },
            TermAction::ReadDiag => self.mode = Mode::Terminal { page: TermPage::Diag, sel: 0 },
            TermAction::Disconnect => self.mode = Mode::Playing,
            TermAction::Back => self.mode = Mode::Terminal { page: TermPage::Main, sel: 0 },
            TermAction::TransmitEvac => self.begin_broadcast(BroadcastKind::Evac),
            TermAction::TransmitAllClear => self.begin_broadcast(BroadcastKind::AllClear),
        }
    }

    fn begin_broadcast(&mut self, kind: BroadcastKind) {
        self.broadcast = Some(kind);
        self.stage = Stage::DefendRelay;
        self.tube_installed = true;
        if let Some(boss) = self.enemies.iter_mut().find(|e| e.kind == EnemyKind::Matriarch) {
            boss.active = true;
            boss.alive = true;
            boss.aggro = true;
            boss.x = 38.5;
            boss.y = 21.2;
            boss.hp = boss.max_hp;
            boss.dead_timer = 0.0;
            boss.attack_cd = 1.2;
            boss.path_cd = 0.0;
            boss.path.clear();
            boss.hit_flash = 0.0;
            boss.moving = false;
        }
        self.victory_delay = 0.0;
        self.mode = Mode::Playing;
        self.toast("SIGNAL TRANSMITTING - DEFEND THE RELAY", AMBER);
        self.toast("SOMETHING HUGE IS COMING OUT OF THE SURF...", CORAL);
        self.banner("THE RED TIDE", 4.2);
    }

    // ----------------------------------------------------------- pelican-pad

    pub fn pad_data_entries(&self) -> Vec<(&'static str, String)> {
        let mut entries: Vec<(&'static str, String)> = Vec::new();
        let (obj_text, _) = self.objective();
        entries.push((
            "ACTIVE QUEST: DEAD AIR",
            format!(
                "Objective: {}\n\nMama Marlin needs the Sugarloaf Relay back on the air before the Red Tide makes landfall. The relay's amplifier tube is hidden in the Coral Court Motel office. Reach Sugarloaf Shoal, restore the transmitter, and decide which signal Pelican Cay deserves.",
                obj_text
            ),
        ));
        entries.push((
            "MAMA MARLIN",
            "Proprietor of the Salty Pelican. She has kept the tiki bar standing through storms, shortages and worse. She knows more about the Old Salt than she tells strangers, and she keeps two Stimpaks behind the bar for people she likes.".to_string(),
        ));
        entries.push((
            "THE RED TIDE",
            "A storm surge born in the Gulf and bred in the ruins of the mainland. It hits Pelican Cay at sundown tomorrow. The old timers say it doesn't just drown the island; it leaves things behind that used to be people.".to_string(),
        ));
        entries.push((
            "THE DROWNED",
            "Irradiated survivors of the first surge, or what is left of them. They shamble, they don't swim, and they are drawn to noise and body heat. A clean shot to the head puts them down for good.".to_string(),
        ));
        entries.push((
            "RUSTCLAW",
            "Armoured land crabs mutated by pre-war runoff. They nest near radio towers and ruins. Their shells turn bullets; their eyes do not. Aim for the head in T.I.D.E. targeting.".to_string(),
        ));
        if self.has_manifest {
            entries.push((
                "OLD SALT MANIFEST",
                "Old Salt - Gulf Salvage & Recovery - Barge Manifest 12-C. Standing order: answer all 'evacuation' calls. Remove residents to barge. Process settlement salvage. Bill survivors for passage. Handwritten note: 'They ain't rescuers. They're a tow truck with a manifest. - M.M.'".to_string(),
            ));
        }
        entries
    }

    fn update_pad(&mut self, input: &Input, tab: usize, sel: usize) {
        if input.pressed_tab || input.pressed_escape {
            self.mode = Mode::Playing;
            return;
        }
        let mut tab = tab.min(3);
        let mut sel = sel;
        if input.pressed_left || input.pressed_a {
            tab = (tab + 3) % 4;
            sel = 0;
        }
        if input.pressed_right || input.pressed_d {
            tab = (tab + 1) % 4;
            sel = 0;
        }
        if input.pressed_1 {
            tab = 0;
            sel = 0;
        }
        if input.pressed_2 {
            tab = 1;
            sel = 0;
        }
        if input.pressed_3 {
            tab = 2;
            sel = 0;
        }
        if input.pressed_4 {
            tab = 3;
            sel = 0;
        }
        match tab {
            1 => {
                let rows = if self.has_manifest { 6 } else { 5 };
                if input.pressed_w || input.pressed_up {
                    sel = if sel == 0 { rows - 1 } else { sel - 1 };
                }
                if input.pressed_s || input.pressed_down {
                    sel = (sel + 1) % rows;
                }
                if input.confirm() && sel == 1 {
                    self.use_stimpak();
                }
            }
            2 => {
                let rows = self.pad_data_entries().len();
                if input.pressed_w || input.pressed_up {
                    sel = if sel == 0 { rows - 1 } else { sel - 1 };
                }
                if input.pressed_s || input.pressed_down {
                    sel = (sel + 1) % rows;
                }
            }
            _ => sel = 0,
        }
        self.mode = Mode::Pad { tab, sel };
    }

    // ------------------------------------------------------------- attract cam

    pub fn attract_camera(&self) -> CameraView {
        // A slow push-pull along the pier. The yaw keeps the Salty Pelican and
        // its sign in the right half of the frame, clear of the title panel.
        let sway = (self.time * 0.06).sin();
        let drift = (self.time * 0.07).cos();
        CameraView::new(
            10.5 + drift * 0.3,
            42.4 + sway * 0.7,
            -1.82 + (self.time * 0.05).sin() * 0.03,
            0.035,
        )
    }

    pub fn player_camera(&self) -> CameraView {
        CameraView::new(self.px, self.py, self.yaw, self.look_up)
    }

    pub fn horizon_pixels(&self) -> f32 {
        horizon_y(self.look_up)
    }

    // ----------------------------------------------------------- ending text

    pub fn ending_epilogue(&self) -> (&'static str, &'static str) {
        match self.broadcast {
            Some(BroadcastKind::Evac) => (
                "THE OLD SALT CAME AT DAWN",
                "By noon, Pelican Cay was empty: doors open, lights still burning, every last soul aboard the barge. Mama Marlin left the sign on. Where the Old Salt takes people, nobody on the Cay could say. The relay kept humming long after you left.",
            ),
            _ => (
                "THE OLD SALT PASSED IN THE NIGHT",
                "It never slowed. At dawn the Red Tide hit Pelican Cay, and the Salty Pelican held on by its pilings and its stubbornness. Half the roof is gone. Mama Marlin has not spoken your name since. The relay kept humming, all the same.",
            ),
        }
    }

    pub fn ending_choice_label(&self) -> &'static str {
        match self.broadcast {
            Some(BroadcastKind::Evac) => "EVACUATION",
            _ => "ALL-CLEAR",
        }
    }
}

// ------------------------------------------------------------ pathfinding

fn find_path(world: &World, sx: i32, sy: i32, tx: i32, ty: i32) -> Vec<(f32, f32)> {
    let start = match cell_index(sx, sy) {
        Some(i) => i,
        None => return Vec::new(),
    };
    let target = match cell_index(tx, ty) {
        Some(i) => i,
        None => return Vec::new(),
    };
    if start == target {
        return Vec::new();
    }
    const N: usize = MAP_W * MAP_H;
    let mut prev = vec![usize::MAX; N];
    let mut seen = vec![false; N];
    let mut q: VecDeque<usize> = VecDeque::new();
    seen[start] = true;
    q.push_back(start);
    let mut found = start == target;
    while let Some(cur) = q.pop_front() {
        if cur == target {
            found = true;
            break;
        }
        let cx = (cur % MAP_W) as i32;
        let cy = (cur / MAP_W) as i32;
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let nx = cx + dx;
            let ny = cy + dy;
            if !world.walkable_cell(nx, ny) {
                continue;
            }
            if let Some(ni) = cell_index(nx, ny) {
                if !seen[ni] {
                    seen[ni] = true;
                    prev[ni] = cur;
                    q.push_back(ni);
                }
            }
        }
    }
    if !found {
        return Vec::new();
    }
    let mut cells = Vec::new();
    let mut cur = target;
    let mut guard = 0;
    while cur != start && cur != usize::MAX && guard < N + 4 {
        cells.push(cur);
        cur = prev[cur];
        guard += 1;
    }
    cells.reverse();
    cells
        .into_iter()
        .map(|i| ((i % MAP_W) as f32 + 0.5, (i / MAP_W) as f32 + 0.5))
        .collect()
}

pub fn fmt_time(secs: f32) -> String {
    let s = secs.max(0.0) as u32;
    format!("{:02}:{:02}", s / 60, s % 60)
}

#[allow(dead_code)]
fn _palette_keepalive() -> [u32; 6] {
    [BONE, DARK, MUTED, PINK, RED, rgb(0, 0, 0)]
}
