# Wasteland Keys v0.2.0 - Windows 3D vertical slice

A Fallout-inspired first-person slice set on Pelican Cay in the Florida Keys, 2287. Version 0.2 rebuilds the world as a genuine 3D scene.

## Download and play

**Fastest:** download `WastelandKeys.exe` and double-click it. That single file is the whole game.

**Or:** download `WastelandKeys-win64.zip`, unzip it, and double-click `WastelandKeys.exe` (the ZIP also contains a README with controls and a walkthrough).

Windows 10 or 11 (64-bit) is required. No installer, no runtime, no game files needed. The EXE is self-contained and makes no network connections.

## What is new in v0.2

- **True 3D world:** the raycast corridor view is gone. The renderer now uses a real perspective camera, near-plane clipping, a depth buffer and perspective-correct textured triangles.
- **A 3D Pelican Cay:** height-mapped shoreline and road, an animated Gulf water plane, solid buildings with roofs and interior ceilings, a sloped thatch canopy over the Salty Pelican, a motel awning with neon, and a relay interior with an operator console and equipment racks.
- **3D set dressing:** palms with alpha-cutout fronds, pier pilings and rails, glowing lamp posts, channel buoys, crates, barrels, a rusted car, a grounded shrimp-boat wreck, a broken causeway with rebar and a full lattice radio tower.
- **Lighting and atmosphere:** golden-hour sun and sky bounce, lamp pools, contact and sun-stretched ground shadows, emissive signs and lamps, additive glow, bloom, distance haze, a warm/cool colour grade and 1.5x supersampling down to the 640x360 HUD framebuffer.
- **Reworked framing and interaction:** spawn moved back along the pier for the arrival shot, bar sightline opened so Mama Marlin is unobstructed, interaction priority favours what the player is facing, and the relay terminal now sits on a console at eye level.
- All 22 in-engine captures are rendered by the Windows CI self-test, including a new sunset-and-causeway vista.

## Controls

- W A S D - move
- Mouse or Arrow keys - look
- Left Shift - sprint
- Left click or Space - fire the Coral Carbine
- R - reload
- Q - T.I.D.E. targeting (A/D target, W/S body part, Space/click fire, Q exit)
- E - interact, talk, loot
- Tab - Pelican-Pad 3000 (STAT / INV / DATA / MAP)
- H - use Stimpak
- Esc - pause / back
- F11 - fullscreen

## What is in this slice

- One 48x48 island: the Salty Pelican tiki bar, the Coral Court Motel, Sugarloaf Relay and the old road between them.
- A branching conversation with Mama Marlin, including a Speech 45 check.
- Three lootable containers, a lockbox detour and optional lore that changes what the final choice means.
- Real-time gunplay plus T.I.D.E. - Tactical Intercept & Damage Evaluation - an AP-driven aimed-shot mode.
- Three enemy types (Drowned, Rustclaw, Rustclaw Matriarch) with line-of-sight, pathfinding and melee combat.
- Pelican-Pad 3000 wrist computer with stats, inventory, field archive and live map.
- Sugarloaf Relay terminal with a two-way final broadcast and two endings.
- Checkpoint retry after death.

## Notes

- All art, textures, sprites, signs, text and systems are original and generated in code. There are no external asset files and no network use.
- The 3D engine is a stylised software polygon renderer built for this slice; it borrows the design language of Fallout 3 and New Vegas, not their assets or source code.
- Wasteland Keys is an original fan-inspired work. It is not affiliated with or endorsed by Bethesda Softworks, Obsidian Entertainment, ZeniMax Media, or the authors of nv-rs. Fallout and Fallout: New Vegas are trademarks of their respective owners.
- The source is at https://github.com/PilotGuy27/wasteland-keys. Builds are produced by GitHub Actions on every push to `main`.
