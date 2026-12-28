//! Wasteland Keys - a Fallout-inspired vertical slice set in a post-apocalyptic
//! Florida Keys. The crate is split so the whole game can run headlessly in
//! tests: `game` owns the simulation, `ui` draws every screen into a software
//! canvas, `scene` builds the procedural 3D world, and `render` rasterises it.

pub mod canvas;
pub mod font;
pub mod game;
pub mod render;
pub mod scene;
pub mod sprites;
pub mod textures;
pub mod ui;
pub mod world;
