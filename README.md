# Wasteland Keys

A Fallout-inspired, first-person 3D vertical slice built in Rust, set on Pelican Cay in the Florida Keys, 2287.

**Download for Windows:** [WastelandKeys.exe](https://github.com/PilotGuy27/wasteland-keys/releases/latest/download/WastelandKeys.exe) (single self-contained file) or [WastelandKeys-win64.zip](https://github.com/PilotGuy27/wasteland-keys/releases/latest) (EXE + README). Unzip if needed, then double-click `WastelandKeys.exe`.

**Storyboard and pitch:** open [index.html](index.html) in a browser (or preview this repository) for the illustrated storyboard and real in-engine frames. The text version lives in [docs/STORYBOARD.md](docs/STORYBOARD.md).

## Real in-engine frames

These are actual 640x360 captures rendered by the game build in CI (more in `docs/screens/` and on the release page):

| Arrival at the Salty Pelican | Sunset over the causeway | Coral Court |
| --- | --- | --- |
| ![Arrival on the pier](docs/screens/03_arrival.png) | ![Sunset and the broken causeway](docs/screens/03b_sunset_causeway.png) | ![Coral Court Motel](docs/screens/06_coral_court.png) |
| **T.I.D.E. targeting** | **Pelican-Pad MAP** | **The Red Tide** |
| ![TIDE targeting a Rustclaw](docs/screens/08_tide.png) | ![Pelican-Pad map](docs/screens/12_pad_map.png) | ![Rustclaw Matriarch boss](docs/screens/17_boss.png) |

## What this is

One island. One storm coming. One relay that decides who gets to leave.

You are a Wreckrunner who steps off the pier at Pelican Cay. Mama Marlin needs the dead Sugarloaf Relay back on the air before the Red Tide arrives, so she can call the relief barge *Old Salt*. The spare amplifier tube is locked in the Coral Court Motel office. Along the way you will meet the Drowned, disturb some Rustclaws, loot what the tide left behind, and discover that *Old Salt* may not be a rescue ship at all.

The slice is designed to be finished in 15-20 minutes and includes:

- **First-person 3D exploration** through a 48x48 tile island: the Salty Pelican tiki bar, the old road, the Coral Court Motel, Sugarloaf Relay and the pier.
- **A real 3D world in software:** a perspective camera with near-plane clipping, depth buffer and perspective-correct textured triangles; height-mapped shoreline and road, an animated Gulf water plane, solid buildings with roofs and ceilings, a sloped thatch canopy, motel awning and relay console, plus palms, pier pilings, lamps, buoys, a rusted car, a wrecked shrimp boat, a broken causeway and a full radio tower.
- **Golden-hour atmosphere:** sun and sky bounce lighting, lamp pools, contact and sun-stretched shadows, emissive neon signs, additive glows, bloom, distance haze, a warm/cool grade and 1.5x supersampling down to the 640x360 HUD framebuffer.
- **Branching dialogue** with Mama Marlin, including a Speech 45 check worth two Stimpaks and an early warning about the barge.
- **Loot containers** (beach cooler, motel lockbox, relay footlocker) with a take-all/loot window, ammo, caps, Stimpaks, the vacuum tube and the Old Salt manifest.
- **Real-time gunplay** with the Coral Carbine: 12-round magazines, reloads, hitscan aiming, recoil, damage floaters, kills and drops.
- **T.I.D.E. targeting** - Tactical Intercept & Damage Evaluation - freezes the fight and spends Action Points on aimed shots: cycle targets, choose head / torso / legs, each with its own hit chance, AP cost and damage multiplier.
- **Enemies with line-of-sight, BFS pathfinding and melee attacks**: Drowned, Rustclaws, and a Rustclaw Matriarch boss.
- **The Pelican-Pad 3000**: an amber wrist computer with STAT, INV (usable Stimpaks), DATA (quest, lore and manifest) and a live MAP with landmarks, heading and objective.
- **A green-phosphor terminal** where the vacuum tube is installed and the final choice is made: broadcast **EVACUATION** or **ALL-CLEAR**. Both lead to a boss fight and a different epilogue.
- **Checkpoints** saved at key beats; death lets you retry with topped-up supplies.

## Controls

| Action | Input |
| --- | --- |
| Move | W A S D |
| Look | Mouse / Arrow keys |
| Sprint | Left Shift |
| Fire | Left click / Space |
| Reload | R |
| T.I.D.E. targeting | Q (A/D target, W/S body part, Space/click fire, Q exit) |
| Interact / talk / loot | E |
| Pelican-Pad 3000 | Tab |
| Use Stimpak | H |
| Pause / back | Esc |
| Fullscreen | F11 |

## Run and build

From source (Windows, Linux, macOS with Rust installed):

```sh
cargo run --release
```

Headless self-test and screenshot renderer:

```sh
cargo run --release --bin selftest -- screenshots
```

The self-test drives the real game state machine and checks map reachability, the dialogue/Speech/quest flow, prompt priority, lockbox loot, terminal install + broadcast, T.I.D.E. boss kill and ending, enemy aggro/attacks, manual shooting, checkpoint restore and the generated 3D scene mesh. It also writes 22 BMP previews rendered by the actual game.

Windows builds, previews and the GitHub release are produced by GitHub Actions on every push to `main` (see `.github/workflows/windows.yml`). The only Rust dependency is `macroquad`, used for the window, input, and presenting the framebuffer; the 3D scene builder, polygon renderer, UI, font, textures, sprites and game logic are original code in this repository.

## Project layout

| Path | Purpose |
| --- | --- |
| `src/main.rs` | Desktop window loop: macroquad input mapping, pointer capture, framebuffer upload. |
| `src/game.rs` | All simulation: modes, player, combat, T.I.D.E., AI/pathfinding, dialogue, loot, terminal, Pad, checkpoints, endings. |
| `src/render.rs` | Software 3D polygon renderer: camera, clipping, z-buffered textured triangles, sky, water glitter, shadows, sprites, glow, bloom and grade. |
| `src/scene.rs` | Procedural 3D scene builder: terrain, water, buildings, ceilings, canopy, props, palms, tower, wrecks and lighting. |
| `src/ui.rs` | Every screen: title, intro, HUD, T.I.D.E., dialogue, loot, terminal, Pelican-Pad, pause, death, endings. |
| `src/world.rs` | Island map, textures layout, props, interactables, containers, enemy spawns, map queries. |
| `src/textures.rs` | Procedural 64x64 wall/floor/ceiling textures. |
| `src/sprites.rs` | Procedural billboard sprites, signs, props and the first-person Coral Carbine. |
| `src/canvas.rs`, `src/font.rs` | Software framebuffer, drawing helpers, 5x7 bitmap font. |
| `src/bin/selftest.rs` | Headless tests and BMP preview generator. |
| `index.html` | Visual storyboard and pitch (self-contained page). |
| `docs/STORYBOARD.md` | Written storyboard, beat sheet, systems and licensing notes. |

## On Fallout: New Vegas, Rust, and assets

The "Fallout: New Vegas in Rust" project is [slaterain/nv-rs](https://github.com/slaterain/nv-rs), a GPL-3.0 reimplementation of the New Vegas engine in Rust. It ships no game files: it reads assets from a legally installed copy of Fallout: New Vegas 1.4.0.525 and translates the original engine function by function.

Wasteland Keys does not copy nv-rs code or redistribute any Bethesda/Obsidian assets. It borrows the *design language* - first-person exploration, speech checks, an AP-driven aimed targeting mode, a wrist computer, terminal choices, epilogue slides - and builds original systems and procedurally generated art in Rust, so the release ZIP is self-contained and legally clean to share.

Wasteland Keys is an original fan-inspired work, not affiliated with or endorsed by Bethesda Softworks, Obsidian Entertainment, ZeniMax Media, or the authors of nv-rs. Fallout and Fallout: New Vegas are trademarks of their respective owners.
