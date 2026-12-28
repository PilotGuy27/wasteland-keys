//! Presentation layer. Every screen is drawn into the 640x360 software canvas
//! and scaled by the window layer, so what the selftest renders is exactly
//! what the player sees.

use crate::canvas::{
    mix, rgb, rgba, with_alpha, Canvas, AMBER, BONE, CORAL, GOLD, GREEN, MUTED, RED, SEAFOAM,
    SCREEN_H, SCREEN_W,
};
use crate::game::{fmt_time, Game, Mode, Stage, TermPage, AP_MAX, MAG_CAP};
use crate::render::{horizon_y, project_point, render_scene, CameraView, FOG_COLOR};
use crate::sprites::{SpriteDraw, Spr};
use crate::textures::{
    FLOOR_ASPHALT, FLOOR_BOARDWALK, FLOOR_GRASS, FLOOR_METAL, FLOOR_SAND, FLOOR_TILE, FLOOR_WATER,
};
use crate::world::{InteractKind, MAP_H, MAP_W};

const DIM_BONE: u32 = rgb(186, 174, 148);
const DIM_AMBER: u32 = rgb(150, 104, 46);
const PANEL_BG: u32 = rgba(7, 16, 20, 218);
const DEEP_BG: u32 = rgba(4, 9, 12, 232);

fn cw(s: &str, scale: i32) -> i32 {
    Canvas::text_width(s, scale)
}

fn dim(color: u32, amount: f32) -> u32 {
    let base = mix(color, rgb(10, 18, 20), amount.clamp(0.0, 1.0));
    (color & 0xFF00_0000) | (base & 0x00FF_FFFF)
}

fn panel(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, border: u32) {
    c.rect(x, y, w, h, PANEL_BG);
    c.rect_outline(x, y, w, h, 1, border);
}

fn panel_accent(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, accent: u32) {
    c.rect(x, y, w, h, PANEL_BG);
    c.rect_outline(x, y, w, h, 1, with_alpha(accent, 150));
    c.rect(x, y, 3, h, accent);
}

fn draw_bar(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, frac: f32, fg: u32, bg: u32) {
    c.rect(x, y, w, h, bg);
    let fw = ((w as f32) * frac.clamp(0.0, 1.0)).round() as i32;
    if fw > 0 {
        c.rect(x, y, fw, h, fg);
        if h >= 4 {
            c.rect(x, y, fw, 1, with_alpha(BONE, 70));
        }
    }
    c.rect_outline(x, y, w, h, 1, with_alpha(fg, 150));
}

fn bracket(c: &mut Canvas, left: f32, top: f32, right: f32, bottom: f32, color: u32, len: f32, th: i32) {
    let l = left.max(2.0) as i32;
    let t = top.max(2.0) as i32;
    let r = right.min((SCREEN_W - 2) as f32) as i32;
    let b = bottom.min((SCREEN_H - 2) as f32) as i32;
    if r - l < 12 || b - t < 12 {
        return;
    }
    let n = len.max(6.0) as i32;
    c.rect(l, t, n, th, color);
    c.rect(l, t, th, n, color);
    c.rect(r - n, t, n, th, color);
    c.rect(r - th, t, th, n, color);
    c.rect(l, b - th, n, th, color);
    c.rect(l, b - n, th, n, color);
    c.rect(r - n, b - th, n, th, color);
    c.rect(r - th, b - n, th, n, color);
}

fn diamond(c: &mut Canvas, cx: i32, cy: i32, r: i32, color: u32) {
    for dy in -r..=r {
        let half = r - dy.abs();
        c.rect(cx - half, cy + dy, half * 2 + 1, 1, color);
    }
}

fn wrap_deg(d: f32) -> f32 {
    (d + 180.0).rem_euclid(360.0) - 180.0
}

fn cardinal(deg: f32) -> &'static str {
    let idx = (((deg + 22.5).rem_euclid(360.0)) / 45.0).floor() as usize % 8;
    ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][idx]
}

// ------------------------------------------------------------ scene drawing

fn build_scene_draws(game: &Game) -> Vec<SpriteDraw> {
    let mut draws: Vec<SpriteDraw> = Vec::with_capacity(game.world.statics.len() + 12);
    for s in &game.world.statics {
        draws.push(SpriteDraw::world(s.spr, s.x, s.y, s.w, s.h, s.z));
    }
    for it in &game.world.interactables {
        match it.kind {
            InteractKind::Container(c) => {
                let opened = game.containers_opened.get(c).copied().unwrap_or(false);
                let mut d = SpriteDraw::world(it.spr, it.x, it.y, it.w, it.h, it.z);
                if opened {
                    d.alpha = 0.92;
                }
                draws.push(d);
            }
            _ => draws.push(SpriteDraw::world(it.spr, it.x, it.y, it.w, it.h, it.z)),
        }
    }
    for e in &game.enemies {
        if !e.active {
            continue;
        }
        let (ew, eh) = e.dims();
        if e.alive {
            let mut d = SpriteDraw::world(e.sprite(), e.x, e.y, ew, eh, 0.0);
            d.flash = e.hit_flash;
            draws.push(d);
        } else if e.dead_timer > 0.0 {
            let t = (e.dead_timer / 0.9).clamp(0.0, 1.0);
            let mut d = SpriteDraw::world(e.sprite(), e.x, e.y, ew, eh * (0.35 + 0.55 * t), 0.0);
            d.alpha = t * 0.85;
            draws.push(d);
        }
    }
    draws
}

fn render_world(canvas: &mut Canvas, game: &Game, cam: &CameraView) {
    let draws = build_scene_draws(game);
    render_scene(canvas, &game.world, &game.tex, &game.sprites, cam, &draws, game.time);
}

// ------------------------------------------------------------ public render

pub fn render(game: &mut Game) {
    // Move the framebuffer out for the duration of drawing so every screen can
    // borrow the game state immutably while it paints. The empty canvas is
    // swapped back at the end.
    let mut canvas = std::mem::replace(&mut game.canvas, Canvas::new(1, 1));
    canvas.clear(rgb(5, 10, 12));
    let mode = game.mode.clone();
    match mode {
        Mode::Title { sel } => {
            let cam = game.attract_camera();
            render_world(&mut canvas, game, &cam);
            draw_title(&mut canvas, game, sel);
        }
        Mode::Help { from_title } => {
            let cam = if from_title { game.attract_camera() } else { game.player_camera() };
            render_world(&mut canvas, game, &cam);
            draw_help(&mut canvas);
        }
        Mode::Intro { card } => {
            let cam = game.attract_camera();
            render_world(&mut canvas, game, &cam);
            draw_intro(&mut canvas, card, game.time);
        }
        Mode::Playing => {
            let cam = game.player_camera();
            render_world(&mut canvas, game, &cam);
            draw_playing_hud(&mut canvas, game, &cam);
        }
        Mode::Tide { target, part } => {
            let cam = game.player_camera();
            render_world(&mut canvas, game, &cam);
            draw_tide(&mut canvas, game, &cam, target, part);
        }
        Mode::Dialogue { node, sel } => {
            let cam = game.player_camera();
            render_world(&mut canvas, game, &cam);
            draw_dialogue(&mut canvas, game, node, sel);
        }
        Mode::Loot { c } => {
            let cam = game.player_camera();
            render_world(&mut canvas, game, &cam);
            draw_loot(&mut canvas, game, c);
        }
        Mode::Terminal { page, sel } => {
            draw_terminal(&mut canvas, game, page, sel);
        }
        Mode::Pad { tab, sel } => {
            draw_pad(&mut canvas, game, tab, sel);
        }
        Mode::Pause { sel } => {
            let cam = game.player_camera();
            render_world(&mut canvas, game, &cam);
            draw_pause(&mut canvas, sel);
        }
        Mode::Dead => {
            let cam = game.player_camera();
            render_world(&mut canvas, game, &cam);
            draw_dead(&mut canvas, game);
        }
        Mode::Ending { slide } => {
            draw_ending(&mut canvas, game, slide);
        }
    }
    game.canvas = canvas;
}

// ------------------------------------------------------------------ title

fn draw_title(c: &mut Canvas, game: &Game, sel: usize) {
    c.rect(0, 0, 640, 360, rgba(4, 9, 14, 54));
    // Title block.
    c.rect(14, 22, 436, 150, rgba(5, 13, 17, 166));
    c.rect(14, 22, 3, 150, AMBER);
    c.rect(14, 22, 436, 1, with_alpha(AMBER, 120));
    c.text(30, 32, "A FALLOUT-INSPIRED VERTICAL SLICE", SEAFOAM, 1);
    c.text_right(436, 32, "PELICAN CAY * 2287", MUTED, 1);
    c.text_shadow(30, 48, "WASTELAND", GOLD, rgb(58, 26, 16), 4);
    c.text_shadow(30, 82, "KEYS", AMBER, rgb(58, 26, 16), 6);
    // Retro sun / radio emblem next to the title.
    c.ring(372.0, 92.0, 31.0, 28.0, with_alpha(AMBER, 210));
    c.ring(372.0, 92.0, 18.0, 16.5, with_alpha(SEAFOAM, 170));
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4 + 0.2;
        c.line(
            (372.0 + a.cos() * 20.0) as i32,
            (92.0 + a.sin() * 20.0) as i32,
            (372.0 + a.cos() * 26.0) as i32,
            (92.0 + a.sin() * 26.0) as i32,
            AMBER,
        );
    }
    c.rect(356, 91, 32, 2, AMBER);
    c.line(372, 72, 372, 112, with_alpha(SEAFOAM, 160));
    c.text(30, 130, "\"THE MAINLAND FORGOT US. THE TIDE NEVER DID.\"", SEAFOAM, 1);
    c.text(30, 146, "FLORIDA KEYS * POST-APOCALYPTIC ACTION RPG * RUST", MUTED, 1);
    c.text(30, 158, "FEATURING THE ORIGINAL PELICAN-PAD 3000", DIM_AMBER, 1);

    // Menu.
    panel(&mut *c, 34, 192, 238, 108, with_alpha(AMBER, 150));
    c.rect(34, 192, 238, 2, AMBER);
    let items = ["NEW GAME", "HOW TO PLAY", "QUIT"];
    for (i, item) in items.iter().enumerate() {
        let y = 204 + i as i32 * 29;
        if i == sel {
            c.rect(40, y - 4, 226, 20, rgba(255, 179, 71, 38));
            c.rect(40, y - 4, 3, 20, AMBER);
            c.text(50, y + 1, ">", GOLD, 2);
            c.text(68, y, &format!("{}. {}", i + 1, item), GOLD, 2);
        } else {
            c.text(68, y, &format!("{}. {}", i + 1, item), dim(BONE, 0.32), 2);
        }
    }
    // Footer strip.
    c.rect(0, 334, 640, 26, rgba(3, 8, 11, 182));
    c.rect(0, 334, 640, 1, with_alpha(AMBER, 80));
    c.text(14, 343, "[W/S] SELECT   [ENTER] CONFIRM", AMBER, 1);
    c.text_right(626, 343, "BUILD 0.1 * WINDOWS", MUTED, 1);
    // Blinking attract note.
    if (game.time * 1.6).sin() > -0.2 {
        c.text_right(270, 256, "SIGNAL ACQUIRED", with_alpha(SEAFOAM, 180), 1);
    }
}

fn draw_help(c: &mut Canvas) {
    c.rect(0, 0, 640, 360, rgba(4, 9, 12, 214));
    panel(c, 36, 22, 568, 316, with_alpha(AMBER, 190));
    c.rect(36, 22, 568, 2, AMBER);
    c.text_center(320, 34, "HOW TO PLAY", GOLD, 3);
    c.text_center(320, 62, "A WRECKRUNNER'S FIELD GUIDE TO PELICAN CAY", SEAFOAM, 1);
    c.hline(56, 76, 528, with_alpha(AMBER, 80));

    let controls: [(&str, &str); 11] = [
        ("MOVE", "W A S D"),
        ("LOOK", "MOUSE / ARROW KEYS"),
        ("SPRINT", "LEFT SHIFT"),
        ("FIRE", "LEFT CLICK / SPACE"),
        ("RELOAD", "R"),
        ("T.I.D.E. TARGETING", "Q"),
        ("INTERACT / LOOT", "E"),
        ("PELICAN-PAD 3000", "TAB"),
        ("USE STIMPAK", "H"),
        ("PAUSE", "ESC"),
        ("FULLSCREEN", "F11"),
    ];
    c.text(56, 88, "CONTROLS", AMBER, 1);
    for (i, (name, keys)) in controls.iter().enumerate() {
        let y = 104 + i as i32 * 16;
        c.text(56, y, name, DIM_BONE, 1);
        c.text_right(284, y, keys, GOLD, 1);
        c.hline(56, y + 10, 228, rgba(255, 210, 122, 24));
    }
    let tips: [(&str, &str); 4] = [
        ("DEAD AIR", "Talk to Mama Marlin at the Salty Pelican. Find the vacuum tube at the Coral Court Motel. Reach Sugarloaf Relay, pick a signal, and survive what answers."),
        ("T.I.D.E.", "Freezes the world and spends Action Points on aimed shots. A/D cycles targets, W/S picks a body part, SPACE or CLICK fires, Q exits. Head shots deal heavy damage but cost 3 AP and are less accurate."),
        ("LOOT & STIMPAKS", "Press E at coolers and lockboxes to take everything. TAB opens the Pelican-Pad: inventory, stats, lore and a map. Stimpaks heal 45 HP (H or from the Pad)."),
        ("DEATH", "You wake at the last checkpoint. AP regenerates over time. Read terminals and datalogs - what you learn changes what the final broadcast means."),
    ];
    c.text(322, 88, "SURVIVAL NOTES", AMBER, 1);
    let mut y = 104;
    for (head, body) in tips.iter() {
        c.text(322, y, head, SEAFOAM, 1);
        let next = c.wrapped(322, y + 12, 262, body, DIM_BONE, 1);
        y = next + 9;
    }
    c.hline(56, 306, 528, with_alpha(AMBER, 80));
    c.text_center(320, 318, "[ENTER / ESC] BACK", AMBER, 1);
}

fn draw_intro(c: &mut Canvas, card: usize, time: f32) {
    const CARDS: [(&str, &str); 3] = [
        (
            "PELICAN CAY, FLORIDA KEYS * 2287",
            "October 23, 2077. The bombs fell. The sea rose. Florida drowned, and then it got back up.",
        ),
        (
            "THE KEYS REMEMBER",
            "Two hundred and ten years later, the Keys are a chain of rust, reef and stubborn people. The mainland forgot us. The tide never did.",
        ),
        (
            "THE RED TIDE",
            "They say the storm hits at sundown. The relief barge Old Salt answers on the emergency band, but the relay at Sugarloaf Shoal is dead. Mama Marlin is the only one still fixing to call.",
        ),
    ];
    let card = card.min(CARDS.len() - 1);
    c.rect(0, 0, 640, 360, rgba(4, 8, 12, 200));
    // Letterbox bars for a cinematic feel.
    c.rect(0, 0, 640, 42, rgb(2, 5, 7));
    c.rect(0, 318, 640, 42, rgb(2, 5, 7));
    c.rect(0, 42, 640, 1, with_alpha(AMBER, 90));
    c.rect(0, 318, 640, 1, with_alpha(AMBER, 90));
    c.text(26, 16, "EMERGENCY BROADCAST * RECORDED 2287", with_alpha(AMBER, 200), 1);
    c.text_right(614, 16, &format!("TRANSCRIPT {}/{}", card + 1, CARDS.len()), MUTED, 1);

    let (title, body) = CARDS[card];
    c.text(64, 92, title, SEAFOAM, 1);
    c.hline(64, 106, 512, with_alpha(SEAFOAM, 80));
    let lines = Canvas::wrap_text(body, 48);
    let mut y = 132;
    for line in lines {
        c.text(64, y, &line, BONE, 2);
        y += 24;
    }
    // Progress dots.
    for i in 0..CARDS.len() {
        let x = 64 + i as i32 * 18;
        if i == card {
            c.rect(x, 286, 12, 5, AMBER);
        } else {
            c.rect(x, 286, 12, 5, rgba(255, 179, 71, 70));
        }
    }
    if (time * 2.0).sin() > -0.3 {
        c.text_right(614, 284, "PRESS ENTER", with_alpha(GOLD, 200), 1);
    }
    c.text(26, 338, "[ENTER / CLICK] CONTINUE", AMBER, 1);
    c.text_right(614, 338, "[ESC] SKIP PROLOGUE", MUTED, 1);
}

// ------------------------------------------------------------- playing HUD

fn draw_compass(c: &mut Canvas, game: &Game) {
    let heading = game.compass_heading_deg();
    let cx = 320;
    c.rect(194, 6, 252, 21, rgba(7, 15, 19, 196));
    c.rect(194, 26, 252, 1, with_alpha(AMBER, 110));
    // Ticks every 15 degrees.
    let mut d = -60;
    while d <= 60 {
        let x = cx + (d as f32 / 65.0 * 114.0) as i32;
        let tall = d % 45 == 0;
        c.vline(x, if tall { 19 } else { 21 }, if tall { 5 } else { 3 }, with_alpha(AMBER, if tall { 170 } else { 90 }));
        d += 15;
    }
    let labels = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    for (k, label) in labels.iter().enumerate() {
        let diff = wrap_deg(k as f32 * 45.0 - heading);
        if diff.abs() <= 62.0 {
            let x = cx + (diff / 65.0 * 112.0) as i32;
            let col = if k % 2 == 0 { GOLD } else { MUTED };
            c.text_center(x, 9, label, col, 1);
        }
    }
    // Centre notch.
    c.rect(cx - 1, 5, 2, 4, GOLD);
    // Objective marker.
    if let (_, Some((ox, oy))) = game.objective() {
        let dx = ox - game.px;
        let dy = oy - game.py;
        let bearing = dy.atan2(dx).to_degrees();
        let diff = wrap_deg(bearing - game.yaw.to_degrees());
        let clamped = diff.clamp(-64.0, 64.0);
        let x = cx + (clamped / 65.0 * 114.0) as i32;
        let pulse = ((game.time * 4.0).sin() * 0.5 + 0.5) as f32;
        diamond(c, x, 32, 4, GOLD);
        c.ring(x as f32, 32.0, 7.0 + pulse * 3.0, 6.0 + pulse * 3.0, with_alpha(GOLD, (150.0 * (1.0 - pulse)) as u8));
    }
}

fn draw_objective(c: &mut Canvas, game: &Game) {
    let (obj, _) = game.objective();
    let lines = Canvas::wrap_text(&obj, 33);
    let h = 22 + lines.len() as i32 * 9 + 4;
    panel_accent(c, 10, 36, 218, h, AMBER);
    c.text(20, 42, "DEAD AIR", AMBER, 1);
    c.text_right(220, 42, &format!("STAGE {}/4", stage_number(game.stage)), DIM_AMBER, 1);
    let mut y = 54;
    for line in lines {
        c.text(20, y, &line, BONE, 1);
        y += 9;
    }
    // Small caps readout, top right.
    c.rect(540, 36, 90, 18, rgba(7, 15, 19, 200));
    c.rect_outline(540, 36, 90, 18, 1, with_alpha(GOLD, 100));
    c.text(548, 41, "CAPS", MUTED, 1);
    c.text_right(622, 41, &format!("{}", game.caps), GOLD, 1);
}

fn stage_number(stage: Stage) -> u8 {
    match stage {
        Stage::TalkToMama => 0,
        Stage::FindTube => 1,
        Stage::GoToRelay => 2,
        Stage::DefendRelay => 3,
        Stage::Done => 4,
    }
}

fn draw_stats_panel(c: &mut Canvas, game: &Game) {
    panel(c, 10, 286, 212, 66, with_alpha(AMBER, 110));
    // HP.
    c.text(20, 294, "HP", MUTED, 1);
    c.text_right(212, 294, &format!("{:.0} / 100", game.hp.ceil()), if game.hp > 30.0 { AMBER } else { RED }, 1);
    let hp_frac = game.hp / 100.0;
    draw_bar(c, 20, 305, 192, 8, hp_frac, if game.hp > 30.0 { AMBER } else { CORAL }, rgba(120, 72, 34, 90));
    // AP pips.
    c.text(20, 319, "AP", MUTED, 1);
    let ap = game.ap.clamp(0.0, AP_MAX);
    for i in 0..10 {
        let x = 46 + i * 16;
        let fill = (ap - i as f32).clamp(0.0, 1.0);
        c.rect(x, 318, 12, 10, rgba(90, 66, 36, 110));
        if fill > 0.0 {
            let w = (12.0 * fill).round() as i32;
            c.rect(x, 318, w.max(1), 10, GOLD);
        }
        c.rect_outline(x, 318, 12, 10, 1, with_alpha(GOLD, 90));
    }
    c.hline(20, 333, 192, with_alpha(AMBER, 60));
    c.text(20, 339, &format!("STIMPAK x{}", game.stims), if game.stims > 0 { SEAFOAM } else { CORAL }, 1);
    c.text_right(212, 339, &format!("LVL 3  RAD 12"), MUTED, 1);
}

fn draw_weapon_panel(c: &mut Canvas, game: &Game) {
    panel(c, 452, 294, 178, 58, with_alpha(AMBER, 110));
    c.text(462, 300, "CORAL CARBINE", SEAFOAM, 1);
    c.text_right(620, 300, "10MM SEMI-AUTO", DIM_AMBER, 1);
    if game.reload_timer > 0.0 {
        c.text(462, 316, "RELOADING", GOLD, 2);
        let frac = 1.0 - (game.reload_timer / 1.15).clamp(0.0, 1.0);
        draw_bar(c, 462, 336, 158, 5, frac, GOLD, rgba(90, 66, 36, 110));
    } else {
        let mag_col = if game.mag == 0 { RED } else if game.mag <= 3 { GOLD } else { AMBER };
        let mag_s = format!("{}", game.mag);
        let res_s = format!("/ {}", game.ammo);
        let res_w = cw(&res_s, 1);
        c.text_right(628, 325, &res_s, MUTED, 1);
        c.text_right(628 - res_w - 6, 312, &mag_s, mag_col, 2);
        c.text(462, 339, &format!("MAG x{}", MAG_CAP), DIM_AMBER, 1);
        c.text_right(620, 339, "[R] RELOAD", MUTED, 1);
    }
}

fn draw_weapon(c: &mut Canvas, game: &Game) {
    let bob_x = game.step_phase.sin() * 3.6 * game.bob_move;
    let bob_y = (game.step_phase * 2.0).cos().abs() * 3.0 * game.bob_move;
    let kick = game.gun_kick;
    let ox = bob_x.round() as i32 + (9.0 * kick).round() as i32;
    let oy = bob_y.round() as i32 - (5.0 * kick).round() as i32;
    let gx = 378 + ox;
    let gy = 194 + oy;
    c.blit(&game.gun, gx, gy, 1, None);
    if game.muzzle > 0.0 {
        let mx = gx + 23;
        let my = gy + 38;
        let k = (game.muzzle / 0.085).clamp(0.0, 1.0);
        let r = (10.0 + 18.0 * k) as i32;
        c.circle(mx as f32, my as f32, r as f32, rgba(255, 160, 70, 90));
        c.circle(mx as f32, my as f32, r as f32 * 0.62, rgba(255, 208, 120, 170));
        for i in 0..6 {
            let a = i as f32 * std::f32::consts::FRAC_PI_3 + 0.35;
            let len = (r as f32) * (0.8 + 0.5 * k);
            c.line(
                mx,
                my,
                mx + (a.cos() * len) as i32,
                my + (a.sin() * len * 0.7) as i32,
                with_alpha(rgb(255, 240, 196), (220.0 * k) as u8),
            );
        }
        c.circle(mx as f32, my as f32, 5.0, rgb(255, 248, 220));
    }
}

fn draw_floaters(c: &mut Canvas, game: &Game, cam: &CameraView) {
    let horizon = horizon_y(cam.look_up);
    let hf = SCREEN_H as f32;
    for f in &game.floaters {
        let a = (f.ttl / f.total).clamp(0.0, 1.0);
        if a <= 0.02 {
            continue;
        }
        if let Some((sx, depth)) = project_point(cam, f.wx, f.wy) {
            let rise = (f.total - f.ttl) * 0.55;
            let floor_y = horizon + 0.5 * hf / depth;
            let sy = floor_y - (f.z + rise) * hf / depth;
            let x = sx.round() as i32;
            let y = sy.round() as i32;
            if x > -40 && x < SCREEN_W as i32 + 40 && y > 0 && y < SCREEN_H as i32 + 10 {
                let s = &f.text;
                let w = cw(s, 1);
                c.text(x - w / 2 + 1, y + 1, s, rgba(4, 8, 10, (190.0 * a) as u8), 1);
                c.text(x - w / 2, y, s, with_alpha(f.color, (255.0 * a) as u8), 1);
            }
        }
    }
}

fn draw_toasts(c: &mut Canvas, game: &Game) {
    let mut y = 40;
    for t in game.toasts.iter().rev().take(4) {
        let a = (t.ttl / 0.5).clamp(0.0, 1.0).min((t.total - t.ttl) / 0.15 + 0.2).clamp(0.0, 1.0);
        let w = cw(&t.text, 1) + 18;
        let x = 320 - w / 2;
        c.rect(x, y, w, 15, rgba(5, 12, 15, (190.0 * a) as u8));
        c.rect(x, y, 2, 15, with_alpha(t.color, (220.0 * a) as u8));
        c.text(x + 9, y + 4, &t.text, with_alpha(t.color, (255.0 * a) as u8), 1);
        y += 17;
    }
}

fn draw_banner(c: &mut Canvas, game: &Game) {
    if let Some((text, ttl, total)) = &game.area_banner {
        let elapsed = total - ttl;
        let a_in = (elapsed / 0.35).clamp(0.0, 1.0);
        let a_out = (ttl / 0.6).clamp(0.0, 1.0);
        let a = a_in.min(a_out);
        let col = with_alpha(GOLD, (255.0 * a) as u8);
        let sh = rgba(20, 8, 6, (200.0 * a) as u8);
        let w = cw(text, 2);
        c.text_center_shadow(320, 86, text, col, sh, 2);
        let lx0 = 320 - w / 2 - 44;
        let lx1 = 320 + w / 2 + 44;
        c.hline(lx0, 93, 32, with_alpha(AMBER, (190.0 * a) as u8));
        c.hline(lx1 - 32, 93, 32, with_alpha(AMBER, (190.0 * a) as u8));
        diamond(c, lx0 - 8, 93, 3, with_alpha(AMBER, (200.0 * a) as u8));
        diamond(c, lx1 + 8, 93, 3, with_alpha(AMBER, (200.0 * a) as u8));
    }
}

fn draw_playing_hud(c: &mut Canvas, game: &Game, cam: &CameraView) {
    // Floating damage numbers live in the world.
    draw_floaters(c, game, cam);

    // Low health and incoming damage wash the screen edges red.
    let low = if game.hp < 32.0 { 0.28 + 0.12 * ((game.time * 5.0).sin() * 0.5 + 0.5) } else { 0.0 };
    let strength = (game.damage_flash * 0.95 + low).clamp(0.0, 1.0);
    if strength > 0.02 {
        c.vignette(rgb(150, 24, 18), strength);
    }

    draw_weapon(c, game);

    // Crosshair (red-ish when it is on an enemy).
    let cx = 320;
    let cy = 180;
    let cc = if game.crosshair_on_enemy() { CORAL } else { with_alpha(GOLD, 220) };
    c.hline(cx - 9, cy, 5, cc);
    c.hline(cx + 5, cy, 5, cc);
    c.vline(cx, cy - 9, 5, cc);
    c.vline(cx, cy + 5, 5, cc);
    c.rect(cx, cy, 1, 1, cc);
    // Reload ring around the crosshair.
    if game.reload_timer > 0.0 {
        let frac = 1.0 - (game.reload_timer / 1.15).clamp(0.0, 1.0);
        c.ring(cx as f32, cy as f32, 17.0, 15.0, rgba(255, 210, 122, 60));
        for i in 0..24 {
            if i as f32 / 24.0 <= frac {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 / 24.0 * std::f32::consts::TAU;
                c.rect(cx + (a.cos() * 16.0) as i32, cy + (a.sin() * 16.0) as i32, 2, 2, GOLD);
            }
        }
    }

    draw_compass(c, game);
    draw_objective(c, game);
    draw_stats_panel(c, game);
    draw_weapon_panel(c, game);

    if let Some(prompt) = game.prompt_text() {
        let text = format!("[E]  {}", prompt);
        let tw = cw(&text, 1);
        let w = (tw + 30).max(220);
        let x = 320 - w / 2;
        c.rect(x, 250, w, 26, rgba(6, 14, 17, 226));
        c.rect_outline(x, 250, w, 26, 1, with_alpha(AMBER, 170));
        c.rect(x, 250, 3, 26, AMBER);
        c.text_center(320, 259, &text, GOLD, 1);
    }

    draw_banner(c, game);
    draw_toasts(c, game);
}

// ------------------------------------------------------------------ T.I.D.E.

fn draw_tide(c: &mut Canvas, game: &Game, cam: &CameraView, target: usize, part: usize) {
    // Cool blue tint over the frozen world.
    c.rect(0, 0, 640, 360, rgba(10, 40, 58, 130));
    c.rect(0, 0, 640, 360, rgba(4, 14, 22, 50));
    c.vignette(rgb(4, 12, 18), 0.85);
    draw_floaters(c, game, cam);

    let valid = game.tide_targets();
    let horizon = horizon_y(cam.look_up);
    let hf = SCREEN_H as f32;
    // Brackets around every visible target.
    for &idx in &valid {
        if idx >= game.enemies.len() {
            continue;
        }
        let e = &game.enemies[idx];
        if let Some((sx, depth)) = project_point(cam, e.x, e.y) {
            let (ew, eh) = e.dims();
            let hp = eh * hf / depth;
            let wp = ew.max(0.9) * hf / depth;
            let floor_y = horizon + 0.5 * hf / depth;
            let top = floor_y - hp;
            let left = sx - wp * 0.5;
            let right = sx + wp * 0.5;
            let selected = idx == target;
            let color = if selected { GOLD } else { with_alpha(SEAFOAM, 150) };
            bracket(c, left, top, right, floor_y, color, if selected { 20.0 } else { 13.0 }, if selected { 3 } else { 2 });
            let label = if selected {
                format!("{}  {}%", crate::game::Game::part_name(part), (game.tide_chance(idx, part) * 100.0).round() as i32)
            } else {
                format!("{}%", (game.tide_chance(idx, part) * 100.0).round() as i32)
            };
            let lw = cw(&label, 1) + 12;
            let lx = sx.round() as i32 - lw / 2;
            let ly = top.round() as i32 - 20;
            c.rect(lx, ly, lw, 15, rgba(5, 18, 24, 228));
            c.rect_outline(lx, ly, lw, 15, 1, with_alpha(color, 190));
            c.text(lx + 6, ly + 4, &label, if selected { GOLD } else { SEAFOAM }, 1);
        }
    }

    // Top banner.
    c.rect(0, 0, 640, 36, rgba(4, 16, 22, 232));
    c.rect(0, 36, 640, 1, with_alpha(SEAFOAM, 120));
    c.text(16, 8, "T.I.D.E. TARGETING", SEAFOAM, 2);
    c.text(16, 25, "TACTICAL INTERCEPT & DAMAGE EVALUATION", MUTED, 1);
    let target_num = valid.iter().position(|&v| v == target).map(|p| p + 1).unwrap_or(1);
    c.text_right(624, 9, &format!("TARGET {} / {}", target_num, valid.len().max(1)), GOLD, 1);
    c.text_right(624, 24, "TIME FROZEN", with_alpha(SEAFOAM, 180), 1);

    // Target info panel.
    if let Some(e) = game.enemies.get(target) {
        panel(c, 208, 266, 420, 68, with_alpha(SEAFOAM, 150));
        c.rect(208, 266, 420, 2, SEAFOAM);
        c.text(220, 274, &format!("TARGET: {}", e.name()), GOLD, 1);
        c.text_right(616, 274, &format!("HP {:.0} / {:.0}", e.hp.ceil(), e.max_hp), BONE, 1);
        draw_bar(c, 220, 286, 396, 6, e.hp / e.max_hp, CORAL, rgba(90, 30, 24, 120));
        // Body part columns.
        for p in 0..3 {
            let x = 214 + p as i32 * 138;
            let selected = p == part;
            let cost = Game::ap_cost(p);
            let chance = game.tide_chance(target, p);
            let enough = game.ap + 1e-3 >= cost;
            if selected {
                c.rect(x, 298, 134, 30, rgba(255, 179, 71, 42));
                c.rect_outline(x, 298, 134, 30, 1, GOLD);
                c.text(x + 6, 303, &format!("> {}", Game::part_name(p)), GOLD, 1);
                c.text_right(x + 128, 303, &format!("{}%  {:.0} AP", (chance * 100.0).round() as i32, cost), GOLD, 1);
            } else {
                c.rect_outline(x, 298, 134, 30, 1, with_alpha(SEAFOAM, 60));
                c.text(x + 6, 303, Game::part_name(p), MUTED, 1);
                c.text_right(x + 128, 303, &format!("{}%  {:.0} AP", (chance * 100.0).round() as i32, cost), if enough { DIM_BONE } else { CORAL }, 1);
            }
            let dmg = match p {
                0 => "DMG x1.9",
                1 => "DMG x1.0",
                _ => "DMG x0.78",
            };
            c.text(x + 10, 315, dmg, if selected { BONE } else { MUTED }, 1);
        }
    }

    // Action point panel.
    panel(c, 12, 286, 184, 60, with_alpha(SEAFOAM, 140));
    c.text(22, 293, "ACTION POINTS", SEAFOAM, 1);
    c.text_right(186, 293, &format!("{:.1} / {:.0}", game.ap, AP_MAX), GOLD, 1);
    let ap = game.ap.clamp(0.0, AP_MAX);
    for i in 0..10 {
        let x = 22 + i * 16;
        let fill = (ap - i as f32).clamp(0.0, 1.0);
        c.rect(x, 306, 12, 12, rgba(30, 64, 68, 150));
        if fill > 0.0 {
            c.rect(x, 306, ((12.0 * fill).round() as i32).max(1), 12, GOLD);
        }
        c.rect_outline(x, 306, 12, 12, 1, with_alpha(GOLD, 100));
    }
    if game.ap < 2.0 {
        c.text(22, 326, "LOW AP - [Q] EXIT", CORAL, 1);
    } else {
        c.text(22, 326, "STIMPACKS PAUSED", with_alpha(SEAFOAM, 150), 1);
    }

    // Hints.
    let hint = if game.ap < Game::ap_cost(part) {
        "[SPACE/CLICK] FIRE   [A/D] TARGET   [W/S] PART   [Q] EXIT"
    } else {
        "[SPACE/CLICK] FIRE   [A/D] TARGET   [W/S] PART   [Q] EXIT"
    };
    c.rect(0, 342, 640, 18, rgba(4, 12, 16, 222));
    c.text_center(320, 347, hint, if game.ap < 2.0 { GOLD } else { BONE }, 1);
    // Subtle scanlines.
    c.scanlines(rgba(2, 10, 14, 46), 2, 0);
}

// ---------------------------------------------------------------- dialogue

fn draw_dialogue(c: &mut Canvas, game: &Game, node: u8, sel: usize) {
    c.rect(0, 0, 640, 360, rgba(3, 8, 11, 100));
    let (text, opts) = game.dialogue_view(node);
    // Main panel.
    let px = 14;
    let py = 184;
    let pw = 612;
    let ph = 168;
    c.rect(px, py, pw, ph, DEEP_BG);
    c.rect_outline(px, py, pw, ph, 1, with_alpha(AMBER, 190));
    c.rect(px, py, pw, 2, AMBER);
    c.text(px + 14, py + 10, "MAMA MARLIN", AMBER, 1);
    c.text_right(px + pw - 84, py + 10, "PROPRIETOR * SALTY PELICAN", DIM_AMBER, 1);
    c.hline(px + 14, py + 22, pw - 98, with_alpha(AMBER, 60));

    // Portrait panel on the right.
    let art = game.sprites.get(Spr::Mama);
    c.rect(px + pw - 76, py + 12, 68, 100, rgb(18, 46, 48));
    c.rect(px + pw - 76, py + 12, 68, 100, rgba(134, 214, 197, 18));
    c.rect_outline(px + pw - 76, py + 12, 68, 100, 1, with_alpha(SEAFOAM, 140));
    c.blit(art, px + pw - 74, py + 14, 1, None);

    // Dialogue text.
    let text_x = px + 14;
    let max_chars = 82usize;
    let lines = Canvas::wrap_text(&text, max_chars);
    let mut y = py + 30;
    for line in &lines {
        c.text(text_x, y, line, BONE, 1);
        y += 10;
    }
    y += 3;

    // Options.
    let selected = sel.min(opts.len().saturating_sub(1));
    for (i, o) in opts.iter().enumerate() {
        let prefix = format!("{}. {}", i + 1, o.text);
        let olines = Canvas::wrap_text(&prefix, 80);
        let rh = olines.len() as i32 * 10 + 4;
        if y + rh > py + ph - 16 {
            break;
        }
        let is_sel = i == selected;
        if is_sel {
            c.rect(px + 8, y - 1, px + pw - 16 - 8, rh, rgba(255, 179, 71, 34));
            c.rect(px + 8, y - 1, 2, rh, AMBER);
            c.text(px + 16, y + 1, ">", GOLD, 1);
        }
        let col = if is_sel {
            if o.speech { SEAFOAM } else { GOLD }
        } else if o.speech {
            with_alpha(SEAFOAM, 200)
        } else {
            dim(BONE, 0.28)
        };
        for (li, line) in olines.iter().enumerate() {
            c.text(px + 26, y + 1 + li as i32 * 10, line, col, 1);
        }
        y += rh + 1;
    }
    // Footer hint (only if it fits).
    if y < py + ph - 9 {
        c.text(px + 14, py + ph - 11, "[W/S] CHOOSE   [ENTER] CONFIRM   [1-4] QUICK PICK   [ESC] LEAVE", with_alpha(AMBER, 170), 1);
    }
}

// -------------------------------------------------------------------- loot

fn draw_loot(c: &mut Canvas, game: &Game, container: usize) {
    c.rect(0, 0, 640, 360, rgba(3, 8, 11, 118));
    let def = match game.world.containers.get(container) {
        Some(d) => d,
        None => return,
    };
    let px = 140;
    let py = 84;
    let pw = 360;
    let ph = 196;
    c.rect(px, py, pw, ph, DEEP_BG);
    c.rect_outline(px, py, pw, ph, 1, with_alpha(AMBER, 190));
    c.rect(px, py, pw, 2, AMBER);
    c.text(px + 14, py + 10, "SEARCHING", SEAFOAM, 1);
    c.text(px + 14, py + 22, def.label, GOLD, 2);
    c.hline(px + 14, py + 42, pw - 28, with_alpha(AMBER, 70));

    let mut y = py + 54;
    for item in &def.items {
        let highlight = item.kind == crate::world::LootKind::Manifest || item.kind == crate::world::LootKind::Tube;
        c.rect(px + 16, y + 2, 6, 6, if highlight { SEAFOAM } else { AMBER });
        c.text(px + 30, y, item.name, if highlight { SEAFOAM } else { BONE }, 1);
        c.text_right(px + pw - 18, y, &format!("x{}", item.qty), GOLD, 1);
        y += 18;
    }
    c.hline(px + 14, py + ph - 34, pw - 28, with_alpha(AMBER, 70));
    c.text(px + 16, py + ph - 24, "[E / ENTER]  TAKE ALL", AMBER, 1);
    c.text_right(px + pw - 16, py + ph - 24, "[ESC]  LEAVE", MUTED, 1);
    c.text_center(320, py + ph + 10, "THE WORLD HOLDS ITS BREATH", with_alpha(SEAFOAM, 160), 1);
}

// ------------------------------------------------------------------- pause

fn draw_pause(c: &mut Canvas, sel: usize) {
    c.rect(0, 0, 640, 360, rgba(3, 8, 11, 168));
    c.vignette(rgb(3, 6, 8), 0.8);
    let px = 170;
    let py = 58;
    let pw = 300;
    let ph = 244;
    c.rect(px, py, pw, ph, DEEP_BG);
    c.rect_outline(px, py, pw, ph, 1, with_alpha(AMBER, 190));
    c.rect(px, py, pw, 2, AMBER);
    c.text_center(320, py + 16, "PAUSED", GOLD, 3);
    c.text_center(320, py + 44, "PELICAN CAY HOLDS ITS BREATH", SEAFOAM, 1);
    c.hline(px + 22, py + 58, pw - 44, with_alpha(AMBER, 70));
    let items = ["RESUME", "HOW TO PLAY", "RETURN TO TITLE", "QUIT TO DESKTOP"];
    for (i, item) in items.iter().enumerate() {
        let y = py + 74 + i as i32 * 34;
        if i == sel.min(3) {
            c.rect(px + 20, y - 4, pw - 40, 26, rgba(255, 179, 71, 36));
            c.rect(px + 20, y - 4, 3, 26, AMBER);
            c.text(px + 34, y + 2, ">", GOLD, 2);
            c.text(px + 52, y, &format!("{}. {}", i + 1, item), GOLD, 2);
        } else {
            c.text(px + 52, y, &format!("{}. {}", i + 1, item), dim(BONE, 0.34), 2);
        }
    }
    c.hline(px + 22, py + ph - 26, pw - 44, with_alpha(AMBER, 60));
    c.text_center(320, py + ph - 17, "[W/S] SELECT   [ENTER] CONFIRM   [ESC] RESUME", with_alpha(AMBER, 180), 1);
}

// -------------------------------------------------------------------- dead

fn draw_dead(c: &mut Canvas, game: &Game) {
    c.rect(0, 0, 640, 360, rgba(26, 5, 5, 142));
    c.vignette(rgb(70, 8, 8), 0.95);
    let px = 120;
    let py = 70;
    let pw = 400;
    let ph = 224;
    c.rect(px, py, pw, ph, rgba(10, 6, 7, 232));
    c.rect_outline(px, py, pw, ph, 1, with_alpha(CORAL, 190));
    c.rect(px, py, pw, 2, CORAL);
    c.text_center(320, py + 20, "YOU DIED IN THE KEYS", CORAL, 3);
    c.text_center(320, py + 52, "THE RED TIDE KEEPS WHAT IT TAKES.", BONE, 1);
    c.hline(px + 30, py + 68, pw - 60, with_alpha(CORAL, 80));
    let lines = [
        format!("LEVEL 3 WRECKRUNNER  *  TIME {}", fmt_time(game.elapsed)),
        format!("ENEMIES DOWN {}  *  CAPS {}", game.kills, game.caps),
        "YOUR LAST CHECKPOINT IS STILL WARM.".to_string(),
    ];
    let mut y = py + 82;
    for line in lines {
        c.text_center(320, y, &line, DIM_BONE, 1);
        y += 16;
    }
    if (game.time * 2.6).sin() > -0.4 {
        c.text_center(320, py + 156, "[ENTER] RETRY FROM CHECKPOINT", GOLD, 1);
    }
    c.text_center(320, py + 180, "[ESC] RETURN TO TITLE", MUTED, 1);
    c.text_center(320, py + 202, "STIMPAKS, AMMO AND AMMO RESERVES ARE TOPPED UP ON RETRY.", DIM_AMBER, 1);
}

// ------------------------------------------------------------------ ending

fn draw_ending_backdrop(c: &mut Canvas, time: f32) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    let horizon: i32 = 226;
    // Sky and sea bands.
    for y in 0..h {
        let yi = y as i32;
        let col = if yi < horizon {
            let t = yi as f32 / horizon as f32;
            let top = rgb(9, 13, 34);
            let mid = rgb(72, 44, 88);
            let low = rgb(204, 102, 84);
            if t < 0.55 {
                mix(top, mid, t / 0.55)
            } else {
                mix(mid, low, (t - 0.55) / 0.30)
            }
        } else {
            let t = (yi - horizon) as f32 / (h as i32 - horizon) as f32;
            if t < 0.16 {
                mix(FOG_COLOR, rgb(44, 72, 86), t / 0.16)
            } else {
                mix(rgb(44, 72, 86), rgb(7, 22, 28), (t - 0.16) / 0.84)
            }
        };
        c.hline(0, yi, w as i32, col);
    }
    // Low sun.
    c.circle(492.0, 190.0, 74.0, rgba(255, 168, 100, 26));
    c.circle(492.0, 190.0, 52.0, rgba(255, 186, 112, 46));
    c.circle(492.0, 190.0, 34.0, rgb(255, 230, 166));
    // Reflection on the water.
    for i in 0..9i32 {
        let y = horizon + 8 + i * 12;
        let half = 40 - i * 3;
        let x = 492 - half + ((time * 1.7 + i as f32).sin() * 9.0) as i32;
        c.rect(x, y, half * 2, 3, rgba(255, 196, 118, (110 - i * 8).max(20) as u8));
    }
    // Far cloud bars.
    for (cy, cx, cw_, alpha_) in [(104i32, 70i32, 190i32, 70u8), (132, 360, 240, 56), (158, 60, 150, 48), (88, 420, 130, 42)] {
        c.rect(cx, cy, cw_, 5, rgba(32, 26, 62, alpha_));
        c.rect(cx + 22, cy + 7, cw_ - 60, 3, rgba(226, 124, 96, alpha_ / 2));
    }
    // Old radio tower silhouette on the right.
    let tx = 586;
    let base_y = 254;
    let top_y = 112;
    let tower_col = rgb(8, 15, 18);
    for step in 0..24 {
        let t = step as f32 / 24.0;
        let y0 = base_y - (t * (base_y - top_y) as f32) as i32;
        let y1 = base_y - ((t + 1.0 / 24.0).min(1.0) * (base_y - top_y) as f32) as i32;
        let l0 = tx - 17 + (t * 11.0) as i32;
        let r0 = tx + 17 - (t * 11.0) as i32;
        let l1 = tx - 17 + ((t + 1.0 / 24.0).min(1.0) * 11.0) as i32;
        let r1 = tx + 17 - ((t + 1.0 / 24.0).min(1.0) * 11.0) as i32;
        c.line(l0, y0, r0, y0, tower_col);
        if step % 3 == 0 {
            c.line(l0, y0, r1, y1, rgba(10, 20, 24, 200));
            c.line(r0, y0, l1, y1, rgba(10, 20, 24, 200));
        }
    }
    c.line(tx - 17, base_y, tx - 6, top_y, tower_col);
    c.line(tx + 17, base_y, tx + 6, top_y, tower_col);
    c.line(tx - 6, top_y, tx - 6, top_y - 20, tower_col);
    c.line(tx - 12, top_y - 10, tx, top_y - 10, tower_col);
    let pulse = (time * 3.0).sin() * 0.5 + 0.5;
    c.circle((tx - 6) as f32, (top_y - 21) as f32, 8.0 + pulse as f32 * 4.0, rgba(255, 96, 80, (60.0 * (1.0 - pulse)) as u8));
    c.circle((tx - 6) as f32, (top_y - 21) as f32, 3.5, rgb(255, 120, 96));
    // Foreground silhouette strip.
    c.hline(0, base_y, w as i32, with_alpha(rgb(4, 10, 13), 180));
    c.vignette(rgb(2, 4, 8), 0.85);
    c.scanlines(rgba(0, 0, 0, 34), 3, 0);
}

fn centered_wrapped(c: &mut Canvas, cx: i32, y: i32, max_chars: usize, text: &str, color: u32, line_h: i32) -> i32 {
    let mut cy = y;
    for line in Canvas::wrap_text(text, max_chars) {
        c.text_center(cx, cy, &line, color, 1);
        cy += line_h;
    }
    cy
}

fn draw_ending(c: &mut Canvas, game: &Game, slide: usize) {
    draw_ending_backdrop(c, game.time);
    if slide == 0 {
        let (title, body) = game.ending_epilogue();
        c.rect(26, 24, 588, 312, rgba(4, 10, 14, 186));
        c.rect_outline(26, 24, 588, 312, 1, with_alpha(AMBER, 170));
        c.rect(26, 24, 588, 2, AMBER);
        c.text_center(320, 34, "SIGNAL SENT // EPILOGUE", SEAFOAM, 1);
        c.text_center_shadow(320, 50, title, GOLD, rgb(54, 24, 14), 3);
        c.hline(56, 80, 528, with_alpha(AMBER, 70));
        let lines = Canvas::wrap_text(body, 84);
        let mut y = 92;
        for line in lines {
            c.text(68, y, &line, BONE, 1);
            y += 11;
        }
        // Outcome stats in three columns.
        let stats: [(&str, String); 6] = [
            ("TIME IN THE KEYS", fmt_time(game.elapsed)),
            ("ENEMIES DOWN", format!("{}", game.kills)),
            ("SIGNAL SENT", game.ending_choice_label().to_string()),
            ("SHOTS FIRED", format!("{}", game.shots)),
            ("CAPS ON HAND", format!("{}", game.caps)),
            ("STIMPAKS LEFT", format!("{}", game.stims)),
        ];
        let y_stats = 180;
        c.hline(56, y_stats - 12, 528, with_alpha(AMBER, 60));
        for (i, (label, value)) in stats.iter().enumerate() {
            let col = i % 3;
            let row = i / 3;
            let cx = 136 + col as i32 * 184;
            let yy = y_stats + row as i32 * 46;
            c.text_center(cx, yy, label, MUTED, 1);
            c.text_center(cx, yy + 13, value, GOLD, 2);
        }
        c.hline(56, 274, 528, with_alpha(AMBER, 60));
        let closing = match game.broadcast {
            Some(crate::game::BroadcastKind::Evac) => "THE CAY IS QUIET. THE RELAY IS NOT.",
            _ => "THE STORM CAME. THE SIGN STILL BURNS.",
        };
        c.text_center(320, 285, closing, SEAFOAM, 1);
        if (game.time * 2.4).sin() > -0.4 {
            c.text_center(320, 310, "[ENTER] CONTINUE", AMBER, 1);
        }
    } else {
        c.rect(84, 44, 472, 272, rgba(4, 10, 14, 186));
        c.rect_outline(84, 44, 472, 272, 1, with_alpha(AMBER, 170));
        c.rect(84, 44, 472, 2, AMBER);
        c.text_center_shadow(320, 62, "WASTELAND KEYS", GOLD, rgb(54, 24, 14), 4);
        c.text_center(320, 98, "A FALLOUT-INSPIRED VERTICAL SLICE", SEAFOAM, 1);
        c.hline(112, 112, 416, with_alpha(AMBER, 70));
        c.text_center(320, 126, "THANK YOU FOR PLAYING", AMBER, 2);
        let disclaimer = "Wasteland Keys is an original fan-inspired work. Not affiliated with or endorsed by Bethesda Softworks, Obsidian Entertainment, ZeniMax Media, or the authors of nv-rs. Every texture, sprite, line of dialogue and system in this slice was made for it in Rust.";
        let mut y = centered_wrapped(c, 320, 154, 64, disclaimer, DIM_BONE, 10);
        y += 8;
        c.text_center(320, y, "BUILT IN RUST * 640X360 SOFTWARE RAYCASTER", SEAFOAM, 1);
        c.text_center(320, y + 14, "PELICAN-PAD 3000 * CORAL CARBINE * T.I.D.E. TARGETING", MUTED, 1);
        c.text_center(320, y + 28, "WASTELAND KEYS V0.1 * PELICAN CAY, 2287", DIM_AMBER, 1);
        if (game.time * 2.4).sin() > -0.4 {
            c.text_center(320, 294, "[ENTER] RETURN TO TITLE", AMBER, 1);
        }
    }
}

// ---------------------------------------------------------------- terminal

fn draw_terminal(c: &mut Canvas, game: &Game, page: TermPage, sel: usize) {
    let bg = rgb(3, 9, 6);
    let bright = GREEN;
    let mid = mix(GREEN, bg, 0.32);
    let dimc = mix(GREEN, bg, 0.58);
    c.clear(bg);
    c.rect_outline(10, 8, 620, 344, 2, dimc);
    c.rect_outline(16, 14, 608, 332, 1, rgba(54, 146, 92, 96));
    c.text(30, 24, "SUGARLOAF RELAY // CIVIL DEFENSE NODE 47", bright, 2);
    c.text_right(610, 26, "2287", mid, 1);
    c.hline(30, 46, 580, mid);

    let mut y: i32 = 56;
    let options_start: i32;

    if page == TermPage::Main {
        let (s1, s2, body): (String, String, Vec<String>) = if game.tube_installed {
            (
                "AMPLIFIER TUBE: INSTALLED  *  CARRIER WAVE: READY".to_string(),
                "EMERGENCY BAND 47.2 MC  *  WIND NE 18 KTS  *  RED TIDE ETA 14 HRS".to_string(),
                {
                    let mut v = vec![
                        "EMERGENCY BROADCAST READY. SELECT A SIGNAL. TRANSMISSION CANNOT BE RECALLED.".to_string(),
                    ];
                    if game.has_manifest {
                        v.push("STANDING ORDER ON FILE - OLD SALT: REMOVE RESIDENTS. PROCESS SALVAGE. BILL SURVIVORS.".to_string());
                    }
                    v
                },
            )
        } else if game.tube {
            (
                "AMPLIFIER TUBE: IN PACK  *  CARRIER WAVE: OFFLINE".to_string(),
                "EMERGENCY BAND 47.2 MC  *  WIND NE 18 KTS  *  RED TIDE ETA 14 HRS".to_string(),
                vec!["SPARE VACUUM TUBE DETECTED IN PACK. INSTALL IT TO RESTORE THE CARRIER WAVE.".to_string()],
            )
        } else {
            (
                "AMPLIFIER TUBE: MISSING  *  CARRIER WAVE: OFFLINE".to_string(),
                "EMERGENCY BAND 47.2 MC  *  WIND NE 18 KTS  *  RED TIDE ETA 14 HRS".to_string(),
                vec!["NO SPARE AMPLIFIER TUBE IN PACK. DIAGNOSTICS AND ARCHIVES ARE AVAILABLE.".to_string()],
            )
        };
        c.text(30, y, &s1, bright, 1);
        y += 12;
        c.text(30, y, &s2, dimc, 1);
        y += 16;
        c.hline(30, y, 580, with_alpha(GREEN, 60));
        y += 10;
        for para in body {
            for line in Canvas::wrap_text(&para, 92) {
                c.text(30, y, &line, mid, 1);
                y += 10;
            }
            y += 4;
        }
        options_start = (y + 10).max(150);
    } else {
        let lines = game.terminal_lines(page);
        if let Some((first, rest)) = lines.split_first() {
            let hs = if cw(first, 2) <= 560 { 2 } else { 1 };
            c.text(30, y, first, bright, hs);
            y += if hs == 2 { 22 } else { 14 };
            c.hline(30, y, 580, with_alpha(GREEN, 70));
            y += 10;
            for para in rest {
                let is_note = para.to_lowercase().contains("message:");
                for line in Canvas::wrap_text(para, 92) {
                    c.text(30, y, &line, if is_note { bright } else { mid }, 1);
                    y += 10;
                }
                y += 5;
            }
        }
        options_start = (y + 12).max(160);
    }

    // Options.
    let opts = game.terminal_options(page);
    let selected = sel.min(opts.len().saturating_sub(1));
    let mut oy = options_start;
    for (i, (label, _)) in opts.iter().enumerate() {
        if i == selected {
            c.rect(22, oy - 3, 596, 16, rgba(118, 250, 162, 34));
            c.rect(22, oy - 3, 2, 16, bright);
            c.text(30, oy, &format!(">{}. {}", i + 1, label), bright, 1);
        } else {
            c.text(36, oy, &format!("{}. {}", i + 1, label), mid, 1);
        }
        oy += 18;
    }

    c.hline(30, 326, 580, with_alpha(GREEN, 60));
    c.text_center(320, 332, "[W/S] SELECT   [ENTER] CONFIRM   [1-5] QUICK PICK   [ESC] DISCONNECT", dimc, 1);
    c.scanlines(rgba(0, 0, 0, 48), 2, 0);
    c.vignette(rgb(1, 5, 3), 0.8);
}

// ------------------------------------------------------------- pelican-pad

fn draw_pad_frame(c: &mut Canvas, game: &Game, tab: usize, sel: usize) {
    c.clear(rgb(7, 5, 3));
    c.rect(10, 8, 620, 344, rgb(19, 13, 6));
    c.rect_outline(10, 8, 620, 344, 2, rgb(92, 62, 26));
    c.rect_outline(15, 13, 610, 334, 1, with_alpha(AMBER, 70));
    c.text(28, 21, "PELICAN-PAD 3000 // PERSONAL INFORMATION PROCESSOR", with_alpha(AMBER, 205), 1);
    c.text_right(612, 21, "ROBCO-STYLE OS 2.1 * 2287", with_alpha(AMBER, 130), 1);
    let tabs = ["STAT", "INV", "DATA", "MAP"];
    for (i, t) in tabs.iter().enumerate() {
        let x = 30 + i as i32 * 88;
        let y = 36;
        if i == tab.min(3) {
            c.rect(x - 6, y - 3, 80, 20, rgba(255, 179, 71, 34));
            c.rect(x - 6, y + 15, 80, 2, AMBER);
            c.text(x, y, t, GOLD, 2);
        } else {
            c.text(x, y, t, rgb(136, 94, 42), 2);
        }
    }
    c.hline(28, 56, 584, with_alpha(AMBER, 90));
    let _ = (game, sel);
}

fn draw_pad_footer(c: &mut Canvas, hint: &str) {
    c.hline(28, 322, 584, with_alpha(AMBER, 80));
    c.text_center(320, 328, hint, rgb(152, 106, 50), 1);
    c.scanlines(rgba(0, 0, 0, 56), 2, 0);
    c.vignette(rgb(4, 2, 0), 0.72);
}

fn draw_pad(c: &mut Canvas, game: &Game, tab: usize, sel: usize) {
    let tab = tab.min(3);
    draw_pad_frame(c, game, tab, sel);
    match tab {
        0 => draw_pad_stat(c, game),
        1 => draw_pad_inv(c, game, sel),
        2 => draw_pad_data(c, game, sel),
        _ => draw_pad_map(c, game),
    }
    let hint = match tab {
        1 | 2 => "[A/D] TABS   [W/S] SELECT   [ENTER] USE / READ   [TAB/ESC] CLOSE",
        _ => "[A/D] TABS   [TAB/ESC] CLOSE",
    };
    draw_pad_footer(c, hint);
}

fn draw_pad_stat(c: &mut Canvas, game: &Game) {
    let bright = AMBER;
    let mid = rgb(208, 148, 66);
    let dimc = rgb(132, 92, 42);
    c.text(30, 64, "WRECKRUNNER * LEVEL 3 * PELICAN CAY", bright, 1);
    c.hline(30, 76, 580, with_alpha(AMBER, 70));

    // Left column: vitals.
    let lx = 34;
    let rx = 300;
    c.text(lx, 86, "HP", mid, 1);
    c.text_right(rx, 86, &format!("{:.0} / 100", game.hp.ceil()), if game.hp > 30.0 { bright } else { RED }, 1);
    draw_bar(c, lx, 97, rx - lx, 10, game.hp / 100.0, if game.hp > 30.0 { bright } else { RED }, rgb(64, 42, 18));
    c.text(lx, 118, "AP", mid, 1);
    c.text_right(rx, 118, &format!("{:.1} / {:.0}", game.ap, AP_MAX), bright, 1);
    draw_bar(c, lx, 129, rx - lx, 10, game.ap / AP_MAX, bright, rgb(64, 42, 18));
    c.text(lx, 150, "RADIATION", mid, 1);
    c.text_right(rx, 150, "12 RAD", bright, 1);
    draw_bar(c, lx, 161, rx - lx, 6, 0.12, rgb(206, 122, 56), rgb(64, 42, 18));
    c.text(lx, 180, "CAPS", mid, 1);
    c.text_right(rx, 180, &format!("{}", game.caps), bright, 1);
    c.text(lx, 196, "STIMPAKS", mid, 1);
    c.text_right(rx, 196, &format!("{}", game.stims), bright, 1);
    c.hline(lx, 210, rx - lx, with_alpha(AMBER, 60));
    c.text(lx, 218, "S.P.E.C.I.A.L.", dimc, 1);
    let labels = ["S", "P", "E", "C", "I", "A", "L"];
    let vals = ["5", "6", "5", "4", "6", "6", "5"];
    for i in 0..7 {
        let x = 38 + i as i32 * 38;
        c.text_center(x + 6, 232, labels[i], mid, 1);
        c.text_center(x + 6, 244, vals[i], bright, 2);
    }
    c.text(lx, 270, "SPEECH 45 * LOCKPICK 20 * SCIENCE 35", mid, 1);
    c.text(lx, 284, "CONDITION: WET, SUNBURNED, DETERMINED", dimc, 1);
    c.text(lx, 298, "WOUNDS: " , dimc, 1);
    c.text(lx + 54, 298, if game.hp > 60.0 { "MINOR" } else if game.hp > 30.0 { "MODERATE" } else { "CRITICAL" }, if game.hp > 30.0 { mid } else { RED }, 1);

    // Right column: objective and run stats.
    c.rect(336, 86, 276, 222, rgba(52, 34, 14, 90));
    c.rect_outline(336, 86, 276, 222, 1, with_alpha(AMBER, 80));
    c.text(348, 94, "ACTIVE OBJECTIVE", bright, 1);
    c.hline(348, 106, 252, with_alpha(AMBER, 60));
    let (obj, _) = game.objective();
    let mut y = c.wrapped(348, 114, 252, &obj, BONE, 1);
    y += 6;
    c.text(348, y, "DEAD AIR", mid, 1);
    y += 14;
    c.hline(348, y, 252, with_alpha(AMBER, 50));
    y += 8;
    let rows = [
        ("TIME IN THE KEYS", fmt_time(game.elapsed)),
        ("ENEMIES DOWN", format!("{}", game.kills)),
        ("SHOTS FIRED", format!("{}", game.shots)),
        ("SIGNAL", match game.broadcast {
            Some(crate::game::BroadcastKind::Evac) => "EVACUATION".to_string(),
            Some(crate::game::BroadcastKind::AllClear) => "ALL-CLEAR".to_string(),
            None => "UNDECIDED".to_string(),
        }),
    ];
    for (label, value) in rows.iter() {
        c.text(348, y, label, dimc, 1);
        c.text_right(600, y, value, mid, 1);
        y += 13;
    }
    y += 4;
    c.hline(348, y, 252, with_alpha(AMBER, 50));
    y += 8;
    let tip = "TAB pauses the world. Use Stimpaks here or press H in the field. T.I.D.E. spends AP for aimed shots; AP refills over time.";
    c.wrapped(348, y, 252, tip, dimc, 1);
}

fn draw_pad_inv(c: &mut Canvas, game: &Game, sel: usize) {
    let bright = AMBER;
    let mid = rgb(208, 148, 66);
    let dimc = rgb(132, 92, 42);
    c.text(30, 64, "INVENTORY * WHAT THE TIDE LEFT YOU", bright, 1);
    c.hline(30, 76, 580, with_alpha(AMBER, 70));

    let mut rows: Vec<(String, String, bool)> = Vec::new();
    rows.push(("CORAL CARBINE".to_string(), "10MM SEMI-AUTO * EQUIPPED".to_string(), false));
    rows.push((
        format!("STIMPAK x{}", game.stims),
        if game.stims > 0 && game.hp < 99.5 { "[ENTER] USE  +45 HP".to_string() } else { "HEALS 45 HP".to_string() },
        game.stims > 0 && game.hp < 99.5,
    ));
    rows.push((format!("10MM ROUNDS x{}", game.ammo), "RESERVE AMMO".to_string(), false));
    let tube_info = if game.tube_installed {
        "INSTALLED IN SUGARLOAF RELAY".to_string()
    } else if game.tube {
        "QUEST ITEM * READY TO INSTALL".to_string()
    } else {
        "NOT FOUND".to_string()
    };
    rows.push(("VACUUM TUBE".to_string(), tube_info, game.tube && !game.tube_installed));
    rows.push((format!("CAPS x{}", game.caps), "PRE-WAR BOTTLE CAPS".to_string(), false));
    if game.has_manifest {
        rows.push(("OLD SALT MANIFEST".to_string(), "DATA ITEM * READ IN DATA".to_string(), false));
    }
    let selected = sel.min(rows.len() - 1);
    let mut y = 94;
    for (i, (left, right, active)) in rows.iter().enumerate() {
        let is_sel = i == selected;
        if is_sel {
            c.rect(24, y - 4, 588, 20, rgba(255, 179, 71, 32));
            c.rect(24, y - 4, 3, 20, AMBER);
            c.text(34, y, ">", GOLD, 1);
        }
        let lcol = if is_sel { GOLD } else if *active || i == 0 || i == 1 || i == 2 || i == 4 { mid } else { rgb(98, 70, 34) };
        let rcol = if is_sel { BONE } else { dimc };
        c.text(46, y, left, lcol, 1);
        c.text_right(602, y, right, rcol, 1);
        y += 24;
    }
    // Detail panel.
    let note = match selected {
        0 => "The Coral Carbine: a pre-war varmint rifle rebuilt around a 10mm receiver. Twelve rounds, semi-auto. Reload with R; aimed shots are handled by T.I.D.E.",
        1 => "Stimpaks close wounds in seconds and restore 45 HP. Using one from this screen takes no game time. You can also press H while exploring.",
        2 => "10mm rounds in reserve. The magazine holds 12. Reloading takes a moment - find cover before you top up.",
        3 => "The missing amplifier tube for Sugarloaf Relay. It was hidden in the Coral Court Motel lockbox. Install it at the relay terminal to restore the carrier wave.",
        4 => "Bottle caps. The only currency the Keys still trust. You can spend them in your dreams, or on the next slice.",
        _ => "The Old Salt's manifest, recovered with the tube. Open the DATA tab to read it. What it says might change which signal you send.",
    };
    c.rect(28, 242, 584, 72, rgba(52, 34, 14, 90));
    c.rect_outline(28, 242, 584, 72, 1, with_alpha(AMBER, 80));
    c.text(40, 250, "FIELD NOTES", mid, 1);
    c.wrapped(40, 264, 560, note, DIM_BONE, 1);
}

fn draw_pad_data(c: &mut Canvas, game: &Game, sel: usize) {
    let bright = AMBER;
    let mid = rgb(208, 148, 66);
    let dimc = rgb(132, 92, 42);
    c.text(30, 64, "DATA * FIELD ARCHIVE", bright, 1);
    c.hline(30, 76, 580, with_alpha(AMBER, 70));
    let entries = game.pad_data_entries();
    let selected = sel.min(entries.len().saturating_sub(1));

    c.rect(26, 86, 222, 228, rgba(52, 34, 14, 70));
    c.rect_outline(26, 86, 222, 228, 1, with_alpha(AMBER, 80));
    let mut y = 94;
    for (i, (title, _)) in entries.iter().enumerate() {
        let is_sel = i == selected;
        let lines = Canvas::wrap_text(title, 32);
        let rh = lines.len() as i32 * 10 + 8;
        if is_sel {
            c.rect(32, y - 2, 210, rh, rgba(255, 179, 71, 32));
            c.rect(32, y - 2, 2, rh, AMBER);
            c.text(38, y, ">", GOLD, 1);
        }
        for (li, line) in lines.iter().enumerate() {
            c.text(48, y + li as i32 * 10, line, if is_sel { GOLD } else { mid }, 1);
        }
        y += rh + 4;
    }

    c.rect(256, 86, 358, 228, rgba(52, 34, 14, 70));
    c.rect_outline(256, 86, 358, 228, 1, with_alpha(AMBER, 80));
    if let Some((title, body)) = entries.get(selected) {
        let ty = c.wrapped(268, 96, 334, title, GOLD, 1);
        c.hline(268, ty + 2, 334, with_alpha(AMBER, 60));
        c.wrapped(268, ty + 10, 334, body, DIM_BONE, 1);
        let _ = dimc;
    }
}

fn draw_pad_map(c: &mut Canvas, game: &Game) {
    let bright = AMBER;
    let mid = rgb(208, 148, 66);
    let dimc = rgb(132, 92, 42);
    c.text(30, 64, "MAP * PELICAN CAY SURVEY", bright, 1);
    c.hline(30, 76, 580, with_alpha(AMBER, 70));

    // --- Left panel: heading, position, legend.
    c.rect(26, 86, 188, 228, rgba(52, 34, 14, 70));
    c.rect_outline(26, 86, 188, 228, 1, with_alpha(AMBER, 80));
    c.text(36, 94, "HEADING", mid, 1);
    let heading = game.compass_heading_deg();
    c.text(36, 108, &format!("{}  {:03}", cardinal(heading), heading.round() as i32 % 360), bright, 2);
    c.text(36, 136, "POSITION", mid, 1);
    c.text(36, 148, &format!("X {:02.0}  Y {:02.0}", game.px, game.py), bright, 1);
    c.text(36, 164, "ZONE", mid, 1);
    let zlines = Canvas::wrap_text(&game.zone, 27);
    let mut zy = 176;
    for line in zlines.iter().take(2) {
        c.text(36, zy, line, bright, 1);
        zy += 10;
    }
    c.hline(36, 202, 168, with_alpha(AMBER, 60));
    c.text(36, 210, "LEGEND", mid, 1);
    let legend: [(&str, u32); 7] = [
        ("WATER", rgb(9, 31, 39)),
        ("LAND", rgb(66, 48, 26)),
        ("ROAD", rgb(152, 108, 52)),
        ("BOARDWALK", rgb(130, 86, 46)),
        ("STRUCTURE", AMBER),
        ("YOU", GOLD),
        ("OBJECTIVE", GLOW_MARKER),
    ];
    for (i, (label, col)) in legend.iter().enumerate() {
        let y = 224 + i as i32 * 12;
        c.rect(36, y, 8, 8, *col);
        c.rect_outline(36, y, 8, 8, 1, with_alpha(AMBER, 80));
        c.text(50, y, label, if *label == "YOU" || *label == "OBJECTIVE" { mid } else { dimc }, 1);
    }

    // --- Map.
    let map_x = 226;
    let map_y = 86;
    let cell = 4;
    let mw = MAP_W as i32 * cell;
    let mh = MAP_H as i32 * cell;
    c.rect(map_x - 2, map_y - 2, mw + 4, mh + 4, rgb(8, 28, 36));
    c.rect_outline(map_x - 2, map_y - 2, mw + 4, mh + 4, 1, with_alpha(AMBER, 150));
    for cy in 0..MAP_H {
        for cx in 0..MAP_W {
            let i = cy * MAP_W + cx;
            let col = if game.world.walls[i] != 0 {
                AMBER
            } else {
                match game.world.floors[i] {
                    FLOOR_WATER => continue,
                    FLOOR_SAND => rgb(60, 44, 25),
                    FLOOR_GRASS => rgb(38, 56, 34),
                    FLOOR_ASPHALT => rgb(150, 106, 50),
                    FLOOR_BOARDWALK => rgb(130, 86, 46),
                    FLOOR_TILE => rgb(110, 94, 70),
                    FLOOR_METAL => rgb(86, 120, 112),
                    _ => rgb(60, 44, 25),
                }
            };
            c.rect(map_x + cx as i32 * cell, map_y + cy as i32 * cell, cell, cell, col);
        }
    }
    // Water texture hint: a few scanline strokes.
    for row in (0..mh).step_by(12) {
        c.hline(map_x, map_y + row, mw, rgba(20, 58, 66, 44));
    }
    // Landmark labels (small, boxed).
    let labels = [("PELICAN", 228, 230), ("MOTEL", 284, 190), ("RELAY", 330, 118)];
    for (text, lx, ly) in labels {
        let w = cw(text, 1) + 6;
        c.rect(lx, ly, w, 11, rgba(5, 14, 17, 205));
        c.text(lx + 3, ly + 2, text, SEAFOAM, 1);
    }
    // Player marker.
    let px = map_x + (game.px * cell as f32) as i32;
    let py = map_y + (game.py * cell as f32) as i32;
    let blink = if (game.time * 2.5).sin() > -0.3 { GOLD } else { with_alpha(GOLD, 130) };
    diamond(c, px, py, 3, blink);
    c.rect(px - 1, py - 1, 2, 2, rgb(12, 8, 4));
    // Objective marker.
    if let (_, Some((ox, oy))) = game.objective() {
        let mx = map_x + (ox * cell as f32) as i32;
        let my = map_y + (oy * cell as f32) as i32;
        let pulse = ((game.time * 4.0).sin() * 0.5 + 0.5) as f32;
        c.ring(mx as f32, my as f32, 6.0 + pulse * 3.0, 5.0 + pulse * 3.0, with_alpha(AMBER, (200.0 * (1.0 - pulse * 0.6)) as u8));
        diamond(c, mx, my, 4, GLOW_MARKER);
    }

    // --- Right panel: landmarks and objective.
    c.rect(426, 86, 188, 228, rgba(52, 34, 14, 70));
    c.rect_outline(426, 86, 188, 228, 1, with_alpha(AMBER, 80));
    c.text(436, 94, "LANDMARKS", mid, 1);
    let places = [("SALTY PELICAN", 11.0f32, 33.0f32), ("CORAL COURT", 24.5, 27.5), ("SUGARLOAF RELAY", 38.5, 12.0)];
    let mut y = 108;
    for (name, wx, wy) in places {
        let dist = ((wx - game.px).powi(2) + (wy - game.py).powi(2)).sqrt() * 1.5;
        c.text(436, y, name, bright, 1);
        c.text_right(604, y, &format!("{:.0} M", dist), dimc, 1);
        y += 12;
    }
    c.hline(436, y + 4, 168, with_alpha(AMBER, 60));
    y += 14;
    c.text(436, y, "CURRENT OBJECTIVE", mid, 1);
    y += 12;
    let (obj, _) = game.objective();
    c.wrapped(436, y, 168, &obj, DIM_BONE, 1);
}

const GLOW_MARKER: u32 = rgb(255, 214, 130);
