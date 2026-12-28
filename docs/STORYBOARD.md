# Wasteland Keys - Storyboard & Design

> "The mainland forgot us. The tide never did."
> Pelican Cay, Florida Keys - 2287

This is the written companion to the visual storyboard in [../index.html](../index.html).

## Logline

A washed-up courier reaches the drowned edge of America. A red storm is coming, a settlement's radio tower is dead, and the only barge that answers the emergency band may not be a rescue ship at all.

## Setting

**Pelican Cay** is a small, half-drowned island in the Florida Keys, two hundred and ten years after the bombs. The Gulf has swallowed the Overseas Highway, leaving broken causeway spans out in the water. The people who stayed live on stilts, salvage and stubbornness. They call the storm that comes every few seasons the **Red Tide**; they say it doesn't just drown the island, it leaves things behind that used to be people.

Three landmarks define the slice:

- **The Salty Pelican** - an open-air tiki bar built from a wrecked shrimp boat, run by Mama Marlin. Neon still flickers on the sign when the generator feels like it.
- **The Coral Court Motel** - a turquoise, L-shaped motor lodge with a cracked pink sign. Its office lockbox holds the relay's missing vacuum tube, extra rounds, and the Old Salt manifest.
- **Sugarloaf Relay** - a Civil Defense bunker and radio tower at the north-east tip of the island. The terminal inside still works. The carrier wave does not, until the tube is installed.

## Art direction

- **Fallout 3's ruin and quiet:** salt-bleached timber, rusty corrugated metal, long empty stretches, a lonely radio tower, a small interior with one door and one thing worth taking.
- **New Vegas's neon and argument:** warm amber HUD, speech checks, a local with an agenda, a document that quietly changes the meaning of the quest, epilogue slides.
- **Florida Keys as the new texture:** tangerine-and-violet sunsets, petrol-teal water, turquoise and coral paint, seafoam, palms, pelicans, a sunken causeway. Nothing is grey-brown.

**Palette:** petrol sea `#0E3B41` - sea glass `#2A8C82` - seafoam `#86D6C5` - Pip amber `#FFB347` - coral `#E2654A` - neon pink `#FF7D9C` - dusk violet `#6C5A8F` - bone `#F1E4C6`.

**Presentation rules:** a real 3D world rasterised in software at 960x540, supersampled down to a 640x360 framebuffer and scaled crisply to a 1280x720 window; 5x7 bitmap font, upper-case terminal typography; amber-on-smoked-glass HUD; green phosphor terminal; scanlines and vignette on computer screens rather than on the 3D view; every texture, mesh, sprite and sign generated in code at startup.

## Beat sheet

| # | Beat | Location | Player does | Systems proved |
| --- | --- | --- | --- | --- |
| 1 | Title / attract | Pier | Watches the camera drift toward the bar; picks New Game. | Title loop, attract camera. |
| 2 | Broadcast prologue | Text cards | Reads three cards, then steps into the world. | Intro sequence, skippable. |
| 3 | Arrival | Pier -> Salty Pelican | Walks off the pier; sees the sign, Mama, palms and the sun; finds the tracked objective. | Movement, collision, look, HUD, compass, prompts. |
| 4 | Mama Marlin | Salty Pelican | Asks about work; can use Speech 45 for two Stimpaks and a warning about Old Salt; accepts the quest. | Dialogue tree, skill check, flags, quest start, checkpoint. |
| 5 | Coral Court | Old road -> Motel | Fights or sneaks past the Drowned; opens the office lockbox; reads the manifest. | Loot window, inventory, lore, enemy aggro, pathfinding. |
| 6 | Old road / T.I.D.E. | Road to relay | Fires in real time, reloads, uses Stimpaks, freezes combat with T.I.D.E. to aim at body parts with AP. | Hitscan, AP, hit chances, AI melee, floating damage, death/retry. |
| 7 | Sugarloaf Relay | Relay bunker | Installs the vacuum tube, reads the log and manifest, picks EVACUATION or ALL-CLEAR and confirms it. | Item-gated terminal, irreversible choice, boss spawn. |
| 8 | The Red Tide | Relay yard | Kills the Rustclaw Matriarch, then reads the epilogue and stats for the signal sent. | Boss fight, victory delay, two endings, credits. |

## The choice

Mama Marlin wants you to call *Old Salt* for evacuation. The manifest in the motel lockbox - and on the relay terminal - says:

> Old Salt, Gulf Salvage & Recovery. Standing order: answer all "evacuation" calls. Remove residents to barge. Process settlement salvage. Bill survivors for passage.

- **BROADCAST: EVACUATION** - *Old Salt* comes at dawn and takes everyone. Pelican Cay is empty by noon, doors open and lights still burning. Where the barge takes people, nobody can say.
- **BROADCAST: ALL-CLEAR** - *Old Salt* passes in the night. The Red Tide hits at dawn and the Salty Pelican barely holds. Mama Marlin stops speaking to you.

Either broadcast wakes the Rustclaw Matriarch. Kill it and the transmission completes.

## Characters and creatures

- **Mama Marlin** - proprietor of the Salty Pelican. Older than the storm, sharp as a fillet knife. Knows the Old Salt's reputation; keeps two Stimpaks behind the bar for people she likes. Speech check: 45.
- **The Drowned** - 45 HP, shambling melee. Irradiated survivors of earlier surges. Three are encountered around the motel and old road.
- **Rustclaw** - 70 HP, armoured crab. Two guard the road to Sugarloaf. Fast enough to close distance; aim for the head in T.I.D.E.
- **Rustclaw Matriarch** - 160 HP boss that rises out of the surf when the broadcast begins. Wide, heavy melee; head shots deal extra damage.

## Systems at a glance

- **HUD:** compass with cardinal marks and an objective diamond; tracked objective; HP bar; 10-pip AP bar; Stimpak count; level/RAD readout; caps; magazine and reserve ammo; reload ring; interaction prompt; area banners; toast feed.
- **Combat:** Coral Carbine (12-round magazine, semi-auto, 15-24 damage, 14% critical hits at x1.55), R reload (1.15 s), H Stimpak (+45 HP, 0.8 s cooldown), caps and ammo drops from kills.
- **T.I.D.E.:** 10 AP, regenerates 0.55 AP/s outside targeting; torso/legs 2 AP, head 3 AP; hit chance falls with distance and part difficulty; damage multipliers x1.0 / x0.78 / x1.9 (x0.82 against the Matriarch); target cycling and part selection.
- **Pelican-Pad 3000:** STAT (vitals, SPECIAL, condition, objective, run stats), INV (weapon, Stimpaks with enter-to-use, rounds, tube, caps, manifest), DATA (active quest, Mama, Red Tide, Drowned, Rustclaw, manifest), MAP (tile survey, heading, player, pulsing objective marker, landmark distances, legend).
- **Checkpoints:** saved when play begins, when the quest is accepted, when the tube is looted, and when the tube is installed. Retry tops up Stimpaks, magazine and partially heals.

## On "the new Fallout: New Vegas Rust build" and ripping assets

Research note: the project referred to is [slaterain/nv-rs](https://github.com/slaterain/nv-rs), a GPL-3.0 reimplementation of the Fallout: New Vegas engine in Rust. At the time of writing its README says it is playable end-to-end on Windows, Linux and macOS using the player's own copy of Fallout: New Vegas 1.4.0.525; roughly 11,000 of the game's ~47,800 functions have been rewritten in native Rust so far, and the rest run from translated code. It ships **no game files** - its graphics and sound are still Bethesda/Obsidian's, read from the player's installation.

Why this slice does not literally rip it:

1. **Licence:** copying nv-rs source into this project would make the whole slice GPL-3.0 and require its notices.
2. **Assets:** nv-rs contains no assets to take; ripping `.bsa` archives from a Fallout: New Vegas install and shipping them would redistribute another company's game art, sound and music.
3. **Scope:** nv-rs is a general-purpose engine for one specific game's data; Wasteland Keys is a self-contained, original vertical slice with its own simulation and procedural art.

So the slice copies the *feel*: first-person exploration, branching speech-check dialogue, special stats, AP-driven assisted targeting, a wrist computer with STAT/INV/DATA/MAP tabs, terminal lore, a binary broadcast choice, and epilogue slides - implemented from scratch in Rust.

## Technical summary

- Rust 2021, one dependency (`macroquad`) solely for the window, input and presenting the framebuffer.
- Custom software 3D renderer at 960x540: perspective camera with real pitch, near-plane clipping, depth buffer, perspective-correct texture mapping with bilinear filtering, per-vertex sun and lamp lighting, an animated procedural sunset sky, a moving Gulf water plane with sun-path glitter, contact and sun-cast ground shadows, depth-tested billboard characters, additive lamp and sign glow, bloom, distance haze, a warm/cool grade, and a 1.5x supersample downsample into the 640x360 UI framebuffer.
- Procedural 3D scene generated at startup from the collision map: height-mapped shoreline and road, solid wall blocks with roof caps, interior ceilings, sloped thatch bar canopy, motel awning and neon lip, relay console and equipment racks, 3D palms with alpha-cutout fronds, pier pilings and rails, crates, barrels, buoys, lamps, a rusted car, a shrimp-boat wreck, a broken causeway with rebar and a lattice radio tower.
- All art procedural: 7 wall textures, 7 floor textures, 2 ceilings, extra material maps, 22 billboard sprites, signs with bitmap text, and the first-person weapon.
- The headless self-test covers map reachability, the quest flow, prompt priority, 3D scene generation, all combat paths, checkpoint restore and 22 real in-engine captures, including a sunset-and-causeway vista.
- All audio is intentionally absent in v0.2; the slice is designed to be complete and readable without it.
- GitHub Actions builds `wasteland-keys.exe`, runs the headless self-test, renders 22 real screenshots, packages `WastelandKeys-win64.zip`, and publishes it to the `v0.2.0` release.

*Wasteland Keys is an original fan-inspired work. Fallout and Fallout: New Vegas are trademarks of their respective owners. Not affiliated with or endorsed by Bethesda Softworks, Obsidian Entertainment, ZeniMax Media, or the nv-rs authors.*
