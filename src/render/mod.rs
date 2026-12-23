//! 3D rendering: the scene camera and lighting, the shared gameplay
//! materials and the procedural terrain mesh.
//!
//! Everything in this module is headless-safe: the real work runs in startup
//! systems that no-op when the window, asset server or render assets are
//! missing, which is the case in the `MinimalPlugins` test apps.

pub mod aurora_beam;
pub mod ship_shadow;
pub mod shot_trails;
pub mod status_fx;
pub mod capture;
pub mod enemy_motion;
pub mod graphics;
pub mod dirt;
pub mod ground_dust;
mod desert_sky;
pub mod heat_haze;
pub mod laser;
pub mod materials;
pub mod models;
pub mod particle_textures;
pub mod projectiles;
pub mod scene;
pub mod tall_grass;
pub mod terrain_blend;
pub mod terrain_mesh;
pub mod vfx;
pub mod weapon_fx;
pub mod wildlife;
pub mod weather;

pub use materials::GameplayMaterials;
pub use models::{ModelLibrary, ModelsPlugin, NoFogScene, PlaceholderModel};
pub use scene::{CameraRig, CameraTilt, SceneLighting, ScenePlugin};
pub use terrain_mesh::CHUNK_WIDTH;
