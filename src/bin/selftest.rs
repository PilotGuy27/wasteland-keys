//! Headless self-test and screenshot generator.
//!
//! `cargo run --release --bin selftest -- screenshots`
//!
//! It drives the real game state machine (no window needed), renders key
//! screens into 24-bit BMP files and checks the map, quest flow, T.I.D.E.
//! combat, checkpoint restore and the final boss-to-ending transition.

use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;

use wasteland_keys::canvas::{Canvas, SCREEN_H, SCREEN_W};
use wasteland_keys::game::{
    BroadcastKind, Game, Input, Mode, Stage, TermPage,
};
use wasteland_keys::ui;
use wasteland_keys::world::{cell_index, EnemyKind, MAP_H, MAP_W};

fn key_enter() -> Input {
    Input { pressed_enter: true, ..Default::default() }
}
fn key_e() -> Input {
    Input { pressed_e: true, ..Default::default() }
}
fn one_key(which: u8) -> Input {
    let mut i = Input::default();
    match which {
        1 => i.pressed_1 = true,
        2 => i.pressed_2 = true,
        3 => i.pressed_3 = true,
        4 => i.pressed_4 = true,
        _ => i.pressed_5 = true,
    }
    i
}

fn tick(game: &mut Game, input: &Input, dt: f32) {
    game.update(input, dt);
}

fn start_playing(game: &mut Game) {
    // Title (NEW GAME is selected) -> Intro card 0.
    tick(game, &key_enter(), 1.0 / 60.0);
    // Intro: three Enter presses -> Playing.
    for _ in 0..3 {
        tick(game, &key_enter(), 1.0 / 60.0);
    }
    tick(game, &Input::default(), 1.0 / 60.0);
}

fn write_bmp(path: &PathBuf, canvas: &Canvas) {
    let w = canvas.w;
    let h = canvas.h;
    let row_bytes = (w * 3 + 3) & !3;
    let pixel_bytes = row_bytes * h;
    let file_size = 54 + pixel_bytes;
    let mut out: Vec<u8> = Vec::with_capacity(file_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(file_size as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(pixel_bytes as u32).to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    let mut row_buf = vec![0u8; row_bytes];
    for y in (0..h).rev() {
        for x in 0..w {
            let p = canvas.px[y * w + x];
            row_buf[x * 3] = (p & 0xFF) as u8;
            row_buf[x * 3 + 1] = ((p >> 8) & 0xFF) as u8;
            row_buf[x * 3 + 2] = ((p >> 16) & 0xFF) as u8;
        }
        out.extend_from_slice(&row_buf);
    }
    let mut f = File::create(path).expect("create bmp");
    f.write_all(&out).expect("write bmp");
}

fn shot(game: &mut Game, dir: &PathBuf, name: &str) {
    ui::render(game);
    let path = dir.join(name);
    write_bmp(&path, &game.canvas);
    println!("WROTE {}", path.display());
}

fn reachable(world: &wasteland_keys::world::World, start: (i32, i32), goal: (i32, i32)) -> bool {
    if !world.walkable_cell(start.0, start.1) || !world.walkable_cell(goal.0, goal.1) {
        return false;
    }
    let mut seen = vec![false; MAP_W * MAP_H];
    let mut q = VecDeque::new();
    let si = cell_index(start.0, start.1).unwrap();
    let gi = cell_index(goal.0, goal.1).unwrap();
    seen[si] = true;
    q.push_back(si);
    while let Some(cur) = q.pop_front() {
        if cur == gi {
            return true;
        }
        let cx = (cur % MAP_W) as i32;
        let cy = (cur / MAP_W) as i32;
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let nx = cx + dx;
            let ny = cy + dy;
            if let Some(ni) = cell_index(nx, ny) {
                if !seen[ni] && world.walkable_cell(nx, ny) {
                    seen[ni] = true;
                    q.push_back(ni);
                }
            }
        }
    }
    false
}

struct Checks {
    passed: u32,
    failed: u32,
}

impl Checks {
    fn check(&mut self, cond: bool, label: &str) {
        if cond {
            self.passed += 1;
            println!("PASS  {}", label);
        } else {
            self.failed += 1;
            println!("FAIL  {}", label);
        }
    }
}

fn logic_tests(checks: &mut Checks) {
    // ---------------------------------------------------------- map checks
    let probe = Game::new();
    let world = &probe.world;
    checks.check(probe.scene.tris.len() > 4000, "3D scene: procedural world has a substantial triangle mesh");
    checks.check(probe.scene.texs.len() > 20, "3D scene: material and texture bank is populated");
    checks.check(probe.scene.shadows.len() > 20, "3D scene: contact and sun shadows are generated");
    checks.check(probe.scene.glows.len() >= 10, "3D scene: lamps, buoys and signs emit glow points");
    let spawn_cell = (
        wasteland_keys::world::PLAYER_SPAWN.0.floor() as i32,
        wasteland_keys::world::PLAYER_SPAWN.1.floor() as i32,
    );
    checks.check(world.can_stand(wasteland_keys::world::PLAYER_SPAWN.0, wasteland_keys::world::PLAYER_SPAWN.1, 0.17), "player spawn is standable");
    checks.check(reachable(world, spawn_cell, (11, 33)), "map: spawn -> Salty Pelican");
    checks.check(reachable(world, spawn_cell, (22, 31)), "map: spawn -> motel path");
    checks.check(reachable(world, spawn_cell, (22, 28)), "map: motel lobby reachable");
    checks.check(reachable(world, spawn_cell, (24, 28)), "map: office doorway walkable");
    checks.check(reachable(world, spawn_cell, (26, 27)), "map: motel office reachable");
    checks.check(reachable(world, spawn_cell, (38, 13)), "map: relay interior reachable");
    checks.check(reachable(world, spawn_cell, (38, 16)), "map: relay road reachable");
    checks.check(reachable(world, spawn_cell, (40, 12)), "map: relay footlocker reachable");
    checks.check(reachable(world, spawn_cell, (9, 36)), "map: beach cooler reachable");
    let mut enemies_ok = true;
    for (i, e) in probe.enemies.iter().enumerate() {
        if e.active {
            if !world.can_stand(e.x, e.y, e.radius) {
                enemies_ok = false;
                println!("      enemy {} ({}) cannot stand at ({:.1},{:.1})", i, e.name(), e.x, e.y);
            }
        }
    }
    checks.check(enemies_ok, "map: all initial enemies stand on walkable ground");
    let boss = probe.enemies.iter().find(|e| e.kind == EnemyKind::Matriarch).unwrap();
    checks.check(world.can_stand(boss.x, boss.y, boss.radius), "map: Matriarch spawn point is walkable");
    checks.check(world.can_stand(26.5, 27.5, 0.17), "map: lockbox interaction spot is standable");
    checks.check(world.can_stand(38.5, 11.6, 0.17), "map: relay terminal interaction spot is standable");
    checks.check(world.can_stand(11.0, 34.2, 0.17), "map: Mama Marlin interaction spot is standable");

    // ------------------------------------------------- dialogue + quest flow
    let mut g = Game::new();
    start_playing(&mut g);
    checks.check(matches!(g.mode, Mode::Playing), "new game reaches Playing after intro");
    checks.check(g.stage == Stage::TalkToMama, "quest starts at TalkToMama");

    // Talk to Mama: greeting -> pitch -> Speech check -> accept.
    g.px = 11.8;
    g.py = 36.9;
    g.yaw = (32.62f32 - 36.9).atan2(11.0 - 11.8);
    checks.check(g.prompt_text() == Some("TALK TO MAMA MARLIN"), "prompt priority prefers the NPC the player is facing");
    g.px = 11.0;
    g.py = 34.2;
    g.yaw = -std::f32::consts::FRAC_PI_2;
    tick(&mut g, &key_e(), 1.0 / 60.0);
    checks.check(matches!(g.mode, Mode::Dialogue { node: 0, .. }), "interacting with Mama opens dialogue");
    tick(&mut g, &one_key(1), 1.0 / 60.0); // "looking for work" -> pitch
    checks.check(matches!(g.mode, Mode::Dialogue { node: 1, .. }), "dialogue advances to the job pitch");
    let stims_before = g.stims;
    tick(&mut g, &one_key(2), 1.0 / 60.0); // Speech 45
    checks.check(g.knows_manifest && g.stims == stims_before + 2, "Speech 45 check grants 2 Stimpaks and the manifest hint");
    checks.check(matches!(g.mode, Mode::Dialogue { node: 3, .. }), "Speech option leads to Mama's explanation");
    tick(&mut g, &one_key(1), 1.0 / 60.0); // accept
    checks.check(g.stage == Stage::FindTube && matches!(g.mode, Mode::Playing), "accepting quest sets FindTube and returns to play");
    checks.check(g.checkpoint.is_some(), "checkpoint saved after accepting the quest");

    // Checkpoint restore after death.
    let cp_x = g.px;
    let cp_y = g.py;
    g.px = 12.0;
    g.py = 39.0;
    g.mode = Mode::Dead;
    tick(&mut g, &key_enter(), 1.0 / 60.0);
    checks.check(matches!(g.mode, Mode::Playing) && (g.px - cp_x).abs() < 0.01 && (g.py - cp_y).abs() < 0.01, "Enter on death screen restores the last checkpoint");

    // Loot the motel lockbox.
    g.px = 26.5;
    g.py = 27.5;
    g.yaw = -std::f32::consts::FRAC_PI_2;
    tick(&mut g, &key_e(), 1.0 / 60.0);
    checks.check(matches!(g.mode, Mode::Loot { c: 1 }), "interacting with the lockbox opens its loot window");
    let ammo_before = g.ammo;
    tick(&mut g, &key_enter(), 1.0 / 60.0);
    checks.check(g.tube && g.has_manifest && g.stage == Stage::GoToRelay, "taking the lockbox loot gives tube + manifest and advances the quest");
    checks.check(g.ammo == ammo_before + 24 && g.containers_opened[1], "lockbox ammo and opened state applied");

    // Terminal: install tube, confirm evacuation, spawn boss.
    g.px = 38.5;
    g.py = 11.6;
    g.yaw = -std::f32::consts::FRAC_PI_2;
    tick(&mut g, &Input::default(), 1.0 / 60.0);
    tick(&mut g, &key_e(), 1.0 / 60.0);
    checks.check(matches!(g.mode, Mode::Terminal { page: TermPage::Main, .. }), "terminal opens at Sugarloaf Relay");
    tick(&mut g, &one_key(1), 1.0 / 60.0); // install tube
    checks.check(g.tube_installed && !g.tube, "installing the tube flips power state");
    let opts = g.terminal_options(TermPage::Main);
    checks.check(opts.len() == 5, "post-install terminal offers both broadcasts, log, manifest and disconnect");
    tick(&mut g, &one_key(1), 1.0 / 60.0); // go evac
    checks.check(matches!(g.mode, Mode::Terminal { page: TermPage::ConfirmEvac, .. }), "choosing evacuation opens a confirmation page");
    tick(&mut g, &one_key(1), 1.0 / 60.0); // transmit
    checks.check(matches!(g.mode, Mode::Playing) && g.stage == Stage::DefendRelay, "confirming the broadcast starts the relay defence");
    let boss_idx = g.enemies.iter().position(|e| e.kind == EnemyKind::Matriarch).unwrap();
    checks.check(g.enemies[boss_idx].active && g.enemies[boss_idx].alive && g.broadcast == Some(BroadcastKind::Evac), "broadcast spawns the Rustclaw Matriarch");

    // Finish the boss with T.I.D.E. Make it deterministic: only the boss remains.
    for (i, e) in g.enemies.iter_mut().enumerate() {
        if i != boss_idx {
            e.alive = false;
            e.active = false;
        }
    }
    g.enemies[boss_idx].x = 38.5;
    g.enemies[boss_idx].y = 16.6;
    g.enemies[boss_idx].hp = 10.0;
    g.enemies[boss_idx].aggro = true;
    g.hp = 100.0;
    tick(&mut g, &Input::default(), 1.0 / 60.0);
    let mut killed = false;
    for _attempt in 0..40 {
        if !g.enemies[boss_idx].alive {
            killed = true;
            break;
        }
        g.ap = 10.0;
        if !matches!(g.mode, Mode::Tide { .. }) {
            let mut q = Input::default();
            q.pressed_q = true;
            if matches!(g.mode, Mode::Playing) {
                tick(&mut g, &q, 1.0 / 60.0);
            }
        }
        if matches!(g.mode, Mode::Tide { .. }) {
            let mut fire = Input::default();
            fire.pressed_space = true;
            tick(&mut g, &fire, 1.0 / 60.0);
        }
        tick(&mut g, &Input::default(), 1.0 / 60.0);
    }
    checks.check(killed, "T.I.D.E. aimed shots can kill the Matriarch");
    checks.check(g.stage == Stage::Done && g.victory_delay > 0.0, "boss death marks the quest done and starts the victory delay");
    let mut reached_ending = false;
    for _ in 0..120 {
        tick(&mut g, &Input::default(), 0.05);
        if matches!(g.mode, Mode::Ending { .. }) {
            reached_ending = true;
            break;
        }
    }
    checks.check(reached_ending, "victory delay transitions to the ending");
    if matches!(g.mode, Mode::Ending { slide: 0 }) {
        tick(&mut g, &key_enter(), 1.0 / 60.0);
        checks.check(matches!(g.mode, Mode::Ending { slide: 1 }), "ending advances to the credits slide");
        tick(&mut g, &key_enter(), 1.0 / 60.0);
        checks.check(matches!(g.mode, Mode::Title { .. }), "credits return to the title screen");
    }

    // ------------------------------------------------------- enemy AI check
    let mut ai = Game::new();
    start_playing(&mut ai);
    ai.px = 22.0;
    ai.py = 28.6;
    ai.yaw = -std::f32::consts::FRAC_PI_2;
    let hp_before = ai.hp;
    for _ in 0..200 {
        tick(&mut ai, &Input::default(), 1.0 / 60.0);
    }
    checks.check(ai.enemies[0].aggro, "motel Drowned notices the player in line of sight");
    checks.check(ai.hp < hp_before, "motel Drowned reaches and attacks the player");
    checks.check(ai.enemies[0].x.is_finite() && ai.enemies[0].y.is_finite(), "enemy positions stay finite");

    // --------------------------------------------------- manual combat check
    let mut fight = Game::new();
    start_playing(&mut fight);
    fight.px = 30.0;
    fight.py = 16.8;
    fight.yaw = (16.2f32 - 16.8).atan2(33.0 - 30.0);
    let rust_hp = fight.enemies[3].hp;
    let mut fire = Input::default();
    fire.pressed_lmb = true;
    tick(&mut fight, &fire, 1.0 / 60.0);
    checks.check(fight.enemies[3].hp < rust_hp && fight.mag == 11 && fight.shots == 1, "manual fire hits a target under the crosshair");
    let mut q = Input::default();
    q.pressed_q = true;
    tick(&mut fight, &Input::default(), 1.0 / 60.0);
    tick(&mut fight, &q, 1.0 / 60.0);
    checks.check(matches!(fight.mode, Mode::Tide { .. }), "Q enters T.I.D.E. when enemies are in sight");

    // -------------------------------------------------------------- dead screen
    let mut dead = Game::new();
    start_playing(&mut dead);
    dead.hp = 0.0;
    dead.mode = Mode::Dead;
    tick(&mut dead, &Input::default(), 1.0 / 60.0);
    checks.check(matches!(dead.mode, Mode::Dead), "death screen waits for input");
    checks.check(dead.enemies.iter().all(|e| e.x.is_finite() && e.y.is_finite()), "enemy positions valid after a fresh game");
}

fn setup_midgame_visual(g: &mut Game) {
    g.mode = Mode::Playing;
    g.stage = Stage::GoToRelay;
    g.tube = true;
    g.has_manifest = true;
    g.knows_manifest = true;
    g.speech_done = true;
    g.mama_met = true;
    g.hp = 86.0;
    g.ap = 7.6;
    g.stims = 3;
    g.mag = 9;
    g.ammo = 60;
    g.caps = 55;
    g.elapsed = 442.0;
    g.kills = 3;
    g.shots = 21;
    if let Some(e) = g.enemies.get_mut(0) {
        e.alive = false;
        e.active = false;
        e.dead_timer = 0.0;
    }
    if let Some(e) = g.enemies.get_mut(1) {
        e.alive = false;
        e.active = false;
        e.dead_timer = 0.0;
    }
}

fn screenshots(dir: &PathBuf) {
    fs::create_dir_all(dir).expect("create screenshot dir");

    // 1. Title.
    let mut g = Game::new();
    g.time = 4.2;
    shot(&mut g, dir, "01_title.bmp");

    // 2. Intro card.
    g.mode = Mode::Intro { card: 2 };
    shot(&mut g, dir, "02_intro.bmp");

    // 3. Spawn view / arrival (no prompt yet).
    let mut g = Game::new();
    g.mode = Mode::Playing;
    g.time = 12.0;
    g.zone = "PELICAN CAY".to_string();
    g.toast("NEW OBJECTIVE: TALK TO MAMA MARLIN", wasteland_keys::canvas::AMBER);
    shot(&mut g, dir, "03_arrival.bmp");

    // 3b. Sunset over the Gulf, the broken causeway and the open water.
    let mut g = Game::new();
    g.mode = Mode::Playing;
    g.px = 7.4;
    g.py = 23.2;
    g.yaw = -2.02;
    g.look_up = 0.045;
    g.time = 8.0;
    g.hp = 100.0;
    g.ap = 10.0;
    g.zone = "PELICAN CAY".to_string();
    g.area_banner = None;
    shot(&mut g, dir, "03b_sunset_causeway.bmp");

    // 4. Salty Pelican with Mama and prompt.
    let mut g = Game::new();
    setup_midgame_visual(&mut g);
    g.stage = Stage::TalkToMama;
    g.tube = false;
    g.has_manifest = false;
    g.knows_manifest = false;
    g.kills = 0;
    g.shots = 0;
    g.px = 11.8;
    g.py = 36.9;
    g.yaw = (32.62f32 - 36.9).atan2(11.0 - 11.8);
    g.look_up = -0.03;
    g.zone = "SALTY PELICAN".to_string();
    g.toasts.clear();
    shot(&mut g, dir, "04_salty_pelican.bmp");

    // 5. Dialogue: Mama's pitch with the Speech option selected.
    let mut g = Game::new();
    g.mode = Mode::Playing;
    g.px = 11.0;
    g.py = 34.4;
    g.yaw = -std::f32::consts::FRAC_PI_2;
    g.mode = Mode::Dialogue { node: 1, sel: 1 };
    shot(&mut g, dir, "05_dialogue.bmp");

    // 6. Coral Court exterior, seen from the front road while searching for the tube.
    let mut g = Game::new();
    setup_midgame_visual(&mut g);
    g.stage = Stage::FindTube;
    g.tube = false;
    g.tube_installed = false;
    g.has_manifest = false;
    g.knows_manifest = true;
    g.speech_done = true;
    g.mama_met = true;
    g.mode = Mode::Playing;
    g.px = 25.5;
    g.py = 37.0;
    g.yaw = -std::f32::consts::FRAC_PI_2;
    g.look_up = 0.05;
    g.zone = "CORAL COURT".to_string();
    g.toasts.clear();
    g.toast("NEW AREA: CORAL COURT", wasteland_keys::canvas::SEAFOAM);
    if let Some(e) = g.enemies.get_mut(1) {
        e.alive = true;
        e.active = true;
        e.aggro = false;
        e.dead_timer = 0.0;
        e.hp = e.max_hp;
        e.x = 22.8;
        e.y = 32.4;
    }
    shot(&mut g, dir, "06_coral_court.bmp");

    // 7. Loot window in the motel office.
    let mut g = Game::new();
    g.mode = Mode::Playing;
    g.px = 26.5;
    g.py = 27.6;
    g.yaw = -std::f32::consts::FRAC_PI_2;
    if let Some(e) = g.enemies.get_mut(0) {
        e.alive = false;
        e.active = false;
        e.dead_timer = 0.0;
    }
    g.mode = Mode::Loot { c: 1 };
    shot(&mut g, dir, "07_loot.bmp");

    // 8. T.I.D.E. targeting on the old road.
    let mut g = Game::new();
    g.mode = Mode::Playing;
    g.px = 30.2;
    g.py = 16.9;
    g.yaw = (16.2f32 - 16.9).atan2(33.0 - 30.2);
    g.look_up = 0.0;
    g.ap = 7.6;
    g.mag = 8;
    g.zone = "THE OLD ROAD".to_string();
    g.enemies[3].aggro = true;
    g.enemies[3].hp = 41.0;
    g.mode = Mode::Tide { target: 3, part: 0 };
    shot(&mut g, dir, "08_tide.bmp");

    // 9. Pelican-Pad: STAT, INV, DATA and MAP.
    for (tab, name) in [(0, "09_pad_stat.bmp"), (1, "10_pad_inv.bmp"), (2, "11_pad_data.bmp"), (3, "12_pad_map.bmp")] {
        let mut g = Game::new();
        setup_midgame_visual(&mut g);
        g.px = 29.0;
        g.py = 34.2;
        g.zone = "THE OLD ROAD".to_string();
        g.mode = Mode::Pad { tab, sel: 3 };
        g.time = 2.0;
        shot(&mut g, dir, name);
    }

    // 10. Terminal main menu and confirmation.
    let mut g = Game::new();
    setup_midgame_visual(&mut g);
    g.tube = false;
    g.tube_installed = true;
    g.px = 38.5;
    g.py = 11.6;
    g.yaw = -std::f32::consts::FRAC_PI_2;
    g.mode = Mode::Terminal { page: TermPage::Main, sel: 0 };
    shot(&mut g, dir, "13_terminal_main.bmp");

    g.mode = Mode::Terminal { page: TermPage::Manifest, sel: 0 };
    shot(&mut g, dir, "14_terminal_manifest.bmp");

    g.mode = Mode::Terminal { page: TermPage::ConfirmEvac, sel: 0 };
    shot(&mut g, dir, "15_terminal_confirm.bmp");

    // 11. Relay interior before the broadcast.
    let mut g = Game::new();
    setup_midgame_visual(&mut g);
    g.tube = false;
    g.tube_installed = true;
    g.px = 38.5;
    g.py = 12.8;
    g.yaw = -std::f32::consts::FRAC_PI_2;
    g.look_up = -0.17;
    g.zone = "SUGARLOAF RELAY".to_string();
    g.toasts.clear();
    shot(&mut g, dir, "16_relay_interior.bmp");

    // 12. Boss fight.
    let mut g = Game::new();
    setup_midgame_visual(&mut g);
    g.stage = Stage::DefendRelay;
    g.broadcast = Some(BroadcastKind::Evac);
    g.tube = false;
    g.tube_installed = true;
    g.px = 38.5;
    g.py = 28.4;
    g.yaw = -std::f32::consts::FRAC_PI_2;
    g.look_up = 0.035;
    g.zone = "THE RED TIDE".to_string();
    g.elapsed = 712.0;
    g.kills = 5;
    g.shots = 36;
    g.hp = 64.0;
    g.ap = 5.6;
    g.mag = 7;
    g.ammo = 38;
    for e in g.enemies.iter_mut() {
        if e.kind == EnemyKind::Matriarch {
            e.active = true;
            e.alive = true;
            e.aggro = true;
            e.x = 38.5;
            e.y = 21.2;
            e.hp = 118.0;
            e.dead_timer = 0.0;
        } else if e.kind == EnemyKind::Rustclaw {
            e.alive = true;
            e.active = true;
            e.aggro = true;
        }
    }
    g.area_banner = Some(("THE RED TIDE".to_string(), 2.6, 4.2));
    g.toasts.clear();
    g.toast("SIGNAL TRANSMITTING - DEFEND THE RELAY", wasteland_keys::canvas::AMBER);
    shot(&mut g, dir, "17_boss.bmp");

    // 13. Ending slides.
    let mut g = Game::new();
    setup_midgame_visual(&mut g);
    g.stage = Stage::Done;
    g.broadcast = Some(BroadcastKind::Evac);
    g.tube = false;
    g.tube_installed = true;
    g.kills = 6;
    g.shots = 31;
    g.caps = 97;
    g.stims = 1;
    g.elapsed = 462.0;
    g.hp = 58.0;
    g.time = 3.0;
    g.mode = Mode::Ending { slide: 0 };
    shot(&mut g, dir, "18_ending_evac.bmp");

    g.mode = Mode::Ending { slide: 1 };
    shot(&mut g, dir, "19_ending_credits.bmp");

    // 14. Pause and help.
    let mut g = Game::new();
    setup_midgame_visual(&mut g);
    g.px = 29.0;
    g.py = 34.2;
    g.mode = Mode::Pause { sel: 0 };
    shot(&mut g, dir, "20_pause.bmp");
    g.mode = Mode::Help { from_title: false };
    shot(&mut g, dir, "21_help.bmp");
}

fn main() {
    let dir = std::env::args().nth(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("screenshots"));
    println!("Wasteland Keys self-test; screenshot directory: {}", dir.display());
    let mut checks = Checks { passed: 0, failed: 0 };
    logic_tests(&mut checks);
    screenshots(&dir);
    println!("RESULT: {} passed, {} failed", checks.passed, checks.failed);
    if checks.failed > 0 {
        std::process::exit(1);
    }
    let _ = (SCREEN_W, SCREEN_H);
}
