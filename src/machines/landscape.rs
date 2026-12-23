//! Streams the scenery of the machine planet past the camera.
//!
//! Each row has numbered slots along the level. A slot always holds the same
//! piece in the same place, so a restart or a rewind shows the same world,
//! and a piece only comes and goes outside the picture.

mod abyss;
mod caldera;
mod city;
mod desert;
mod maze;
mod moon;
mod ocean;
mod orbit;
mod savanna;
mod suburbs;

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::ops::RangeInclusive;

use bevy::prelude::*;

use super::amount;
use super::hull::{Hull, Tone, blink, glow, paint};
use super::motion::{Motion, Moving};
use super::parts::*;
use super::surface::Stuff::{self, Beam, Rock, Stone, Works};
use super::surface::Kit;
use crate::level::biome::{Biome, BiomeMap};
use crate::level::data::LevelData;
use crate::level::terrain::TerrainProfile;
use crate::level::timeline::{LevelClock, render_distance};
use crate::render::graphics::GraphicsSettings;
use crate::render::terrain_mesh::{HANDOFF_LEAD, TERRAIN_DEPTH, terrain_height};
use crate::veyra::moon::MoonSky;

/// Half the view's width per unit of distance on the widest screens.
const VIEW_SPREAD: f32 = 0.268 * 2.4;
/// Distance from the camera to the play plane at its farthest.
const CAMERA_FAR: f32 = 46.;

/// One rigid part of a scenery piece.
pub struct Part {
    pub stuff: Stuff,
    pub hull: Hull,
    pub pivot: Vec3,
    pub motion: Motion,
}

/// A piece of scenery standing on the ground at y = 0.
#[derive(Default)]
pub struct Piece {
    pub parts: Vec<Part>,
    /// Stacks that smoke: the mouth and the plume's height.
    pub stacks: Vec<(Vec3, f32)>,
}

impl Piece {
    pub fn add(&mut self, stuff: Stuff, build: impl FnOnce(&mut Hull)) -> &mut Self {
        self.moving(stuff, Vec3::ZERO, Motion::Still, build)
    }

    pub fn moving(&mut self, stuff: Stuff, pivot: impl Into<Vec3>, motion: Motion, build: impl FnOnce(&mut Hull)) -> &mut Self {
        let mut hull = Hull::default();
        build(&mut hull);
        self.parts.push(Part { stuff, hull, pivot: pivot.into(), motion });
        self
    }
}

/// A band of scenery at one depth.
pub struct Row {
    /// Nearest and farthest z.
    pub z: (f32, f32),
    pub spacing: f32,
    /// Share of the scroll speed. Everything on the ground follows it exactly.
    pub parallax: f32,
    /// What stands in slot after slot, over and over.
    pub order: &'static [&'static str],
    /// Smallest and largest scale.
    pub scale: (f32, f32),
    pub base: Base,
    /// How far a piece may be turned away from the camera, in radians.
    pub turn: f32,
}

/// What a row of scenery rests on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Base {
    Ground,
    /// Between two heights in the world: afloat, or hanging in space.
    Height(f32, f32),
}

/// A row that stands on the ground and scrolls with it.
const GROUND: Row = Row {
    z: (0., 0.),
    spacing: 1.,
    parallax: 1.,
    order: &[],
    scale: (1., 1.),
    base: Base::Ground,
    turn: 0.25,
};

/// The landscape of one level.
pub struct Scene {
    pub biome: Biome,
    pub rows: &'static [Row],
    pub piece: fn(&str) -> Option<Piece>,
}

pub const SCENES: [Scene; 10] = [
    Scene { biome: Biome::Desert, rows: &desert::ROWS, piece: desert::piece },
    Scene { biome: Biome::Savanna, rows: &savanna::ROWS, piece: savanna::piece },
    Scene { biome: Biome::Suburbs, rows: &suburbs::ROWS, piece: suburbs::piece },
    Scene { biome: Biome::City, rows: &city::ROWS, piece: city::piece },
    Scene { biome: Biome::Maze, rows: &maze::ROWS, piece: maze::piece },
    Scene { biome: Biome::Ocean, rows: &ocean::ROWS, piece: ocean::piece },
    Scene { biome: Biome::Abyss, rows: &abyss::ROWS, piece: abyss::piece },
    Scene { biome: Biome::Caldera, rows: &caldera::ROWS, piece: caldera::piece },
    Scene { biome: Biome::Orbit, rows: &orbit::ROWS, piece: orbit::piece },
    Scene { biome: Biome::Moon, rows: &moon::ROWS, piece: moon::piece },
];

/// A steady random number for a slot, 0 to 1.
pub fn chance(slot: i64, salt: u32) -> f32 {
    let mut h = (slot as u32).wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xFF_FFFF) as f32 / 0xFF_FFFF as f32
}

impl Row {
    /// Half the width the row must cover, with room for its widest piece.
    fn half_width(&self) -> f32 {
        (CAMERA_FAR - self.z.1) * VIEW_SPREAD + 16.
    }

    /// The slots in or near the picture at `distance`.
    pub fn slots(&self, distance: f32) -> RangeInclusive<i64> {
        let centre = distance * self.parallax;
        let half = self.half_width();
        ((centre - half) / self.spacing).floor() as i64..=((centre + half) / self.spacing).ceil() as i64
    }

    pub fn kind(&self, slot: i64) -> &'static str {
        self.order[slot.rem_euclid(self.order.len() as i64) as usize]
    }

    /// Where the slot's piece stands along the row, and how deep.
    pub fn place(&self, slot: i64) -> (f32, f32) {
        let x = (slot as f32 + 0.44 * (chance(slot, 1) - 0.5)) * self.spacing;
        (x, self.z.0 + (self.z.1 - self.z.0) * chance(slot, 2))
    }

    fn size(&self, slot: i64) -> f32 {
        self.scale.0 + (self.scale.1 - self.scale.0) * chance(slot, 3)
    }
}

struct Baked {
    parts: Vec<(Stuff, Handle<Mesh>, Vec3, Motion)>,
    stacks: Vec<(Vec3, f32)>,
}

#[derive(Resource)]
struct Quarry {
    /// By scene and name.
    pieces: HashMap<(usize, &'static str), Baked>,
    plume: Handle<Mesh>,
}

#[derive(Component)]
struct Standing {
    scene: usize,
    row: usize,
    slot: i64,
    x: f32,
    /// Level x of the ground it was put on.
    ground: f32,
}

fn bake(mut c: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mut pieces = HashMap::new();
    for (index, scene) in SCENES.iter().enumerate() {
        for name in scene.rows.iter().flat_map(|row| row.order) {
            pieces.entry((index, *name)).or_insert_with(|| {
                let piece = (scene.piece)(name).unwrap_or_default();
                let parts = piece
                    .parts
                    .into_iter()
                    .map(|p| (p.stuff, meshes.add(p.hull.mesh()), p.pivot, p.motion))
                    .collect();
                Baked { parts, stacks: piece.stacks }
            });
        }
    }
    c.insert_resource(Quarry { pieces, plume: meshes.add(Rectangle::new(1., 1.)) });
}

/// Fills slots that come near the picture and clears those that have left it.
fn stream(
    mut c: Commands,
    settings: Res<GraphicsSettings>,
    clock: Option<Res<LevelClock>>,
    fixed: Res<Time<Fixed>>,
    level: Option<Res<LevelData>>,
    map: Option<Res<BiomeMap>>,
    terrain: Option<Res<TerrainProfile>>,
    moon: Option<Res<MoonSky>>,
    quarry: Res<Quarry>,
    kit: Res<Kit>,
    mut standing: Query<(Entity, &Standing, &mut Transform)>,
) {
    let distance = render_distance(clock.as_deref(), &fixed);
    let shown = settings.style.is_modern();
    // The yards around the moon fall behind as it comes up to fill the picture.
    let arrive = moon.map_or(0., |moon| moon.arrive);
    let passed = |scene: &Scene, row: &Row| {
        if scene.biome == Biome::Moon { arrive * (2. * row.half_width() + row.spacing) } else { 0. }
    };
    let mut filled = Vec::new();
    for (entity, piece, mut transform) in &mut standing {
        let row = &SCENES[piece.scene].rows[piece.row];
        // A new level brings new ground, so its pieces are set out afresh. A
        // handoff only changes what lies well ahead of the picture.
        let moved = terrain.as_ref().is_some_and(|terrain| terrain.is_added())
            || map.as_ref().is_some_and(|map| {
                let home = SCENES[piece.scene].biome;
                (map.is_changed() || level.as_ref().is_some_and(|level| level.is_changed()))
                    && (transform.translation.x > HANDOFF_LEAD
                        || amount(level.as_deref(), map, piece.ground, home) < 0.5)
            });
        if !shown || moved || !row.slots(distance).contains(&piece.slot) {
            c.entity(entity).despawn();
            continue;
        }
        transform.translation.x = piece.x - distance * row.parallax - passed(&SCENES[piece.scene], row);
        filled.push((piece.scene, piece.row, piece.slot));
    }
    let (true, Some(terrain)) = (shown, terrain) else {
        return;
    };
    let map = map.as_deref().unwrap_or(BiomeMap::empty());
    for (scene_index, scene) in SCENES.iter().enumerate() {
        for (index, row) in scene.rows.iter().enumerate() {
            for slot in row.slots(distance) {
                let (x, z) = row.place(slot);
                let at = x - distance * row.parallax - passed(scene, row);
                if amount(level.as_deref(), map, distance + at, scene.biome) < 0.5 || filled.contains(&(scene_index, index, slot)) {
                    continue;
                }
                let y = match row.base {
                    Base::Ground => terrain_height(&terrain, map, distance + at, z.max(-TERRAIN_DEPTH)),
                    Base::Height(low, high) => low + (high - low) * chance(slot, 6),
                };
                let standing = Standing { scene: scene_index, row: index, slot, x, ground: distance + at };
                raise(&mut c, &quarry, &kit, row.kind(slot), standing, Transform {
                    translation: Vec3::new(at, y, z),
                    rotation: Quat::from_rotation_y((chance(slot, 4) - 0.5) * 2. * row.turn),
                    scale: Vec3::splat(row.size(slot)),
                });
            }
        }
    }
}

fn raise(c: &mut Commands, quarry: &Quarry, kit: &Kit, name: &'static str, standing: Standing, at: Transform) {
    let Some(piece) = quarry.pieces.get(&(standing.scene, name)) else {
        return;
    };
    let seed = chance(standing.slot, 5) * 40.;
    let near = at.translation.z > -28.;
    // Smoke hangs level and faces the camera even where its stack is turned.
    let unturned = at.rotation.inverse();
    let root = c.spawn((standing, at, Visibility::Inherited)).id();
    for (stuff, mesh, pivot, motion) in &piece.parts {
        let rest = Transform::from_translation(*pivot);
        let mut part = c.spawn((rest, Visibility::Inherited, ChildOf(root)));
        kit.dress(&mut part, *stuff, mesh.clone(), near && *stuff != Stuff::Beam);
        if *motion != Motion::Still {
            part.insert(Moving { motion: *motion, rest, seed });
        }
    }
    for &(mouth, height) in &piece.stacks {
        let mut plume = c.spawn((
            Transform::from_translation(mouth + Vec3::Y * height * 0.5)
                .with_rotation(unturned)
                .with_scale(Vec3::new(height * 1.5, height, 1.)),
            Visibility::Inherited,
            ChildOf(root),
        ));
        kit.dress(&mut plume, Stuff::Smoke, quarry.plume.clone(), false);
    }
}

pub fn register(app: &mut App) {
    app.add_systems(Startup, bake).add_systems(Update, stream);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The title screen shows the desert while the player picks a style.
    #[test]
    fn changing_style_swaps_the_scenery_both_ways() {
        use crate::render::graphics::VisualStyle;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .init_asset::<crate::machines::surface::MachineMaterial>()
            .init_asset::<crate::machines::surface::Vapour>()
            .insert_resource(TerrainProfile::default())
            .init_resource::<GraphicsSettings>()
            .add_systems(Startup, (bake, crate::machines::surface::setup))
            .add_systems(Update, stream);
        let mut pieces = |style| {
            app.world_mut().resource_mut::<GraphicsSettings>().style = style;
            app.update();
            app.update();
            app.world_mut().query::<&Standing>().iter(app.world()).count()
        };
        let modern = pieces(VisualStyle::Modern);
        assert!(modern > 10, "{modern} pieces");
        assert_eq!(pieces(VisualStyle::Classic), 0);
        assert_eq!(pieces(VisualStyle::Modern), modern);
    }

    fn rows() -> impl Iterator<Item = (&'static Scene, &'static Row)> {
        SCENES.iter().flat_map(|scene| scene.rows.iter().map(move |row| (scene, row)))
    }

    #[test]
    fn every_level_has_a_landscape() {
        use crate::level::data::parse_level;
        for text in crate::machines::LEVELS {
            let level = parse_level(text).unwrap();
            assert!(SCENES.iter().any(|scene| scene.biome == level.biome), "{} is empty", level.name);
        }
    }

    #[test]
    fn a_level_that_takes_over_leaves_nothing_standing() {
        use crate::level::data::parse_level;
        let mut map = BiomeMap::default();
        map.push(-1000., Biome::Abyss);
        map.push(500., Biome::Caldera);
        let level = |biome| {
            let texts = crate::machines::LEVELS.iter();
            texts.map(|text| parse_level(text).unwrap()).find(|level| level.biome == biome).unwrap()
        };
        let (before, after) = (level(Biome::Abyss), level(Biome::Caldera));
        assert_eq!(amount(Some(&before), &map, 100., Biome::Abyss), 1.);
        assert_eq!(amount(Some(&after), &map, 100., Biome::Abyss), 0.);
        assert_eq!(amount(Some(&after), &map, 100., Biome::Caldera), 1.);
        // Dry land scrolls in from the right.
        assert_eq!(amount(Some(&level(Biome::City)), &map, 100., Biome::Abyss), 1.);
    }

    #[test]
    fn slots_cover_the_picture_and_change_off_screen() {
        for (_, row) in rows() {
            for distance in [0., 137., 901.] {
                let slots = row.slots(distance);
                let left = row.place(*slots.start()).0 - distance * row.parallax;
                let right = row.place(*slots.end()).0 - distance * row.parallax;
                let seen = (CAMERA_FAR - row.z.1) * VIEW_SPREAD;
                assert!(left < -seen - 6. && right > seen + 6., "{left}..{right} for {seen}");
            }
        }
    }

    #[test]
    fn a_slot_never_changes() {
        let row = &desert::ROWS[0];
        assert_eq!(row.place(12), row.place(12));
        assert_eq!(row.kind(-3), row.kind(-3));
        assert!((0..500).all(|slot| (0. ..=1.).contains(&chance(slot, 9))));
    }

    #[test]
    fn every_piece_is_built() {
        for (scene, row) in rows() {
            for name in row.order {
                let piece = (scene.piece)(name).unwrap_or_else(|| panic!("{:?} has no {name}", scene.biome));
                assert!(!piece.parts.is_empty(), "{name}");
                assert!(piece.parts.iter().all(|part| !part.hull.is_empty()), "{name}");
            }
        }
    }

    #[test]
    fn neighbours_are_never_the_same() {
        for (scene, row) in rows() {
            for (i, name) in row.order.iter().enumerate() {
                assert_ne!(*name, row.order[(i + 1) % row.order.len()], "{:?}", scene.biome);
            }
        }
    }

    #[test]
    fn everything_stands_behind_the_play_plane() {
        for (scene, row) in rows() {
            for name in row.order {
                for part in (scene.piece)(name).unwrap().parts {
                    // Turned as far as `stream` ever turns a piece.
                    let (_, front) = part.hull.depth_range();
                    let front = (part.pivot.z + front + part.hull.reach_x() * row.turn.sin()) * row.scale.1;
                    assert!(row.z.0 + front < -1.5, "{:?} {name} reaches z {}", scene.biome, row.z.0 + front);
                }
            }
        }
    }
}
