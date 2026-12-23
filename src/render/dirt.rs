//! Dust and earth thrown up where something goes through the ground or hits
//! it.
//!
//! What lives in the ground breaks it open on the way up and on the way down.
//! The machines that take its place are beamed in or use a gate, so they
//! leave the ground whole; a ship that crashes tears it up in both styles.

use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::SystemParam;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::time::Fixed;

use super::ground_dust::on_screen;
use super::vfx::{Burst, Fx, ParticleSprite, VfxAssets, spawn_burst};
use crate::core::{Collider, PLAY_HALF_H, PlanePos};
use crate::enemies::PopsUp;
use crate::hunters::{Locust, Lurk};
use crate::level::biome::{Biome, BiomeMap};
use crate::level::terrain::TerrainProfile;
use crate::level::timeline::{LevelClock, render_distance};
use crate::state::AppState;

/// Bodies at least this large throw up a large cloud.
const LARGE_RADIUS: f32 = 0.9;
/// Earth sprays from a hole this often while a body is on its way through it.
const SPRAY_EVERY: f32 = 0.11;
/// Holes closer than this, in radii of the body, are one hole: a swarm comes
/// up all at once.
const SAME_HOLE: f32 = 0.9;
/// The tall plume stands behind the play plane, so it never covers a bullet.
/// Only what stays low is in front: the spray, and the small plume, which the
/// long grass would hide.
const PLUME_DEPTH: [f32; 2] = [0.7, -0.6];
/// Seconds a heap of dug earth takes to rise, lies there and sinks away.
const HEAP_RISE: f32 = 0.18;
const HEAP_LIES: f32 = 5.0;
const HEAP_SINKS: f32 = 1.5;

/// Lives in the ground and comes and goes through it.
#[derive(Component, Debug, Clone, Copy)]
pub struct Burrows {
    /// Radius of the hole it needs.
    radius: f32,
    /// Follows another body through the hole that one broke open.
    follows: bool,
    /// Whether it was above ground when last seen.
    out: Option<bool>,
}

impl Burrows {
    pub fn new(radius: f32) -> Self {
        Self { radius, follows: false, out: None }
    }

    pub fn following(radius: f32) -> Self {
        Self { follows: true, ..Self::new(radius) }
    }
}

/// The effects for one landscape: a tall plume of dust, the low spray at its
/// foot and the clods flung out of it.
#[derive(Debug, Clone, Default)]
pub struct Dirt {
    plume: Option<Fx>,
    spray: Option<Fx>,
    clods: Option<Fx>,
}

/// Earth heaped up around a hole. It scrolls away with the ground.
#[derive(Component, Debug, Clone, Copy)]
struct Heap {
    level_x: f32,
    size: f32,
    age: f32,
}

#[derive(Resource)]
struct HeapLook {
    mesh: Handle<Mesh>,
    /// One per landscape in [`BIOMES`].
    earth: Vec<Handle<StandardMaterial>>,
}

/// Every landscape's [`Dirt`]: by style, then by [`BIOMES`], then small and
/// large.
pub type DirtBank = Vec<[Dirt; 2]>;

const BIOMES: [Biome; 9] = [
    Biome::Desert,
    Biome::Savanna,
    Biome::Suburbs,
    Biome::City,
    Biome::Maze,
    Biome::Abyss,
    Biome::Caldera,
    Biome::Orbit,
    Biome::Moon,
];

/// Colours of the dust and of the clods. `None` where there is only water.
fn soil(biome: Biome, machines: bool) -> Option<(Vec3, Vec3)> {
    let (dust, clods) = match (biome, machines) {
        (Biome::Ocean, _) => return None,
        (Biome::Desert, false) => ([0.66, 0.34, 0.30], [0.075, 0.014, 0.030]),
        (Biome::Desert, true) => ([0.36, 0.32, 0.26], [0.045, 0.040, 0.034]),
        (Biome::Savanna, false) => ([0.40, 0.29, 0.22], [0.050, 0.029, 0.022]),
        (Biome::Savanna, true) => ([0.23, 0.21, 0.15], [0.050, 0.046, 0.032]),
        (Biome::Suburbs | Biome::City | Biome::Maze, false) => ([0.15, 0.18, 0.30], [0.026, 0.034, 0.070]),
        (Biome::Suburbs | Biome::City | Biome::Maze, true) => ([0.13, 0.16, 0.21], [0.024, 0.032, 0.046]),
        (Biome::Abyss, false) => ([0.05, 0.16, 0.20], [0.010, 0.040, 0.052]),
        (Biome::Abyss, true) => ([0.05, 0.12, 0.13], [0.010, 0.030, 0.034]),
        (Biome::Caldera, false) => ([0.24, 0.13, 0.13], [0.050, 0.016, 0.018]),
        (Biome::Caldera, true) => ([0.17, 0.12, 0.10], [0.034, 0.020, 0.015]),
        (Biome::Orbit | Biome::Moon, false) => ([0.18, 0.19, 0.26], [0.030, 0.034, 0.055]),
        (Biome::Orbit | Biome::Moon, true) => ([0.16, 0.17, 0.21], [0.028, 0.031, 0.042]),
    };
    Some((dust.into(), clods.into()))
}

/// The tall cloud. A large one stands about as high as the worm's first coil.
fn plume(colour: Vec3, large: bool) -> Burst {
    let pick = |small, big| if large { big } else { small };
    Burst {
        name: "dirt_plume",
        count: pick(30.0, 64.0),
        speed: (pick(0.4, 0.8), pick(2.4, 5.4)),
        lifetime: (0.9, pick(1.7, 2.8)),
        size: pick(0.85, 1.5),
        size_end: 2.6,
        stretch: 1.0,
        colors: vec![
            (0.0, colour.extend(0.9)),
            (0.4, colour.extend(0.62)),
            (1.0, colour.extend(0.0)),
        ],
        gravity: -2.2,
        drag: 1.6,
        // Left behind as the ground scrolls away.
        bias: Vec3::new(-1.0, pick(5.4, 7.2), 0.0),
        sprite: ParticleSprite::Puff,
        additive: false,
    }
}

/// Dust rolling out along the ground around the hole.
fn spray(colour: Vec3, large: bool) -> Burst {
    let pick = |small, big| if large { big } else { small };
    Burst {
        name: "dirt_spray",
        count: pick(9.0, 16.0),
        speed: (pick(0.6, 1.2), pick(2.4, 5.0)),
        lifetime: (0.5, pick(1.0, 1.5)),
        size: pick(0.5, 1.0),
        size_end: 2.2,
        stretch: 1.0,
        colors: vec![(0.0, colour.extend(0.8)), (0.5, colour.extend(0.5)), (1.0, colour.extend(0.0))],
        gravity: -3.0,
        drag: 2.2,
        bias: Vec3::new(-0.8, pick(1.8, 2.4), 0.0),
        sprite: ParticleSprite::Puff,
        additive: false,
    }
}

/// Lumps of earth flung up, falling back around the hole.
fn clods(colour: Vec3, large: bool) -> Burst {
    let pick = |small, big| if large { big } else { small };
    Burst {
        name: "dirt_clods",
        count: pick(12.0, 24.0),
        speed: (pick(0.8, 1.4), pick(3.4, 6.0)),
        lifetime: (0.6, pick(1.0, 1.5)),
        size: pick(0.24, 0.42),
        size_end: 0.75,
        stretch: 1.0,
        colors: vec![(0.0, colour.extend(1.0)), (0.85, colour.extend(1.0)), (1.0, colour.extend(0.0))],
        gravity: -17.0,
        drag: 0.25,
        bias: Vec3::new(-0.6, pick(7.0, 10.5), 0.0),
        sprite: ParticleSprite::Puff,
        additive: false,
    }
}

/// Builds the effects of every landscape in both styles.
pub(super) fn bank(mut fx: impl FnMut(Burst) -> Option<Fx>) -> DirtBank {
    [false, true]
        .into_iter()
        .flat_map(|machines| BIOMES.map(|biome| (biome, machines)))
        .map(|(biome, machines)| {
            [false, true].map(|large| match soil(biome, machines) {
                Some((dusty, earthy)) => Dirt {
                    plume: fx(plume(dusty, large)),
                    spray: fx(spray(dusty, large)),
                    clods: fx(clods(earthy, large)),
                },
                None => Dirt::default(),
            })
        })
        .collect()
}

/// The ground of the current level, if there is one to hit.
#[derive(SystemParam)]
pub struct Ground<'w> {
    terrain: Option<Res<'w, TerrainProfile>>,
    clock: Option<Res<'w, LevelClock>>,
    biome: Option<Res<'w, BiomeMap>>,
}

impl Ground<'_> {
    /// Height of solid ground at screen x. `None` over water, in open space
    /// and where no level is loaded.
    pub fn height(&self, x: f32) -> Option<f32> {
        let (terrain, clock) = (self.terrain.as_ref()?, self.clock.as_ref()?);
        let y = terrain.ground_y(clock.distance + x);
        (terrain.ocean_origin.is_none() && y > -PLAY_HALF_H).then_some(y)
    }

    /// The landscape at screen x, as an index into [`BIOMES`].
    fn landscape(&self, x: f32) -> usize {
        let map = self.biome.as_deref().unwrap_or(BiomeMap::empty());
        let x = self.clock.as_ref().map_or(0.0, |clock| clock.distance) + x;
        let amount = |place: &usize| map.amount(x, BIOMES[*place]);
        (0..BIOMES.len()).max_by(|a, b| amount(a).total_cmp(&amount(b))).unwrap_or(0)
    }

    fn dirt(&self, vfx: &VfxAssets, x: f32, large: bool) -> Dirt {
        let place = self.landscape(x) + BIOMES.len() * usize::from(vfx.machines);
        vfx.dirt.get(place).map(|sizes| sizes[usize::from(large)].clone()).unwrap_or_default()
    }

    /// Throws up a cloud of dust and earth at `at`, which is `depth` away
    /// from the play plane.
    pub fn throw_up(&self, commands: &mut Commands, vfx: &VfxAssets, at: Vec2, depth: f32, large: bool) {
        if self.height(at.x).is_none() || !on_screen(at.x) {
            return;
        }
        spawn_burst(commands, &self.dirt(vfx, at.x, large).plume, at, depth + PLUME_DEPTH[usize::from(large)], 2.6);
        self.spray(commands, vfx, at, depth + 0.7, large);
    }

    /// Sprays earth out of a hole that something is on its way through.
    fn spray(&self, commands: &mut Commands, vfx: &VfxAssets, at: Vec2, depth: f32, large: bool) {
        let dirt = self.dirt(vfx, at.x, large);
        spawn_burst(commands, &dirt.spray, at, depth, 1.5);
        spawn_burst(commands, &dirt.clods, at, depth, 1.7);
    }

    /// Throws up the ground below `at` if that is no more than `reach` away.
    pub fn blast(&self, commands: &mut Commands, vfx: &VfxAssets, at: Vec2, reach: f32, large: bool) {
        if let Some(y) = self.height(at.x).filter(|y| at.y - y < reach) {
            self.throw_up(commands, vfx, Vec2::new(at.x, y), 0.0, large);
        }
    }
}

/// A place where something is on its way through the ground.
struct Hole {
    at: Vec2,
    depth: f32,
    radius: f32,
    /// The body's middle passed the surface just now.
    burst: bool,
}

/// Breaks the ground wherever a burrower passes through it: a plume when it
/// breaks through, and earth spraying as long as it is on its way.
fn break_ground(
    mut commands: Commands,
    time: Res<Time>,
    vfx: Option<Res<VfxAssets>>,
    look: Option<Res<HeapLook>>,
    ground: Ground,
    mut burrowers: Query<(&mut Burrows, &PlanePos, Option<&Locust>)>,
    risen: Query<(&Transform, &Collider), Added<PopsUp>>,
    mut heaps: Query<&mut Heap>,
    mut recent: Local<Vec<(Vec2, f32, bool)>>,
) {
    let now = time.elapsed_secs();
    recent.retain(|(_, at, _)| (0.0..SPRAY_EVERY).contains(&(now - at)));
    let Some(vfx) = vfx else {
        return;
    };
    let mut holes: Vec<Hole> = Vec::new();
    for (mut burrower, pos, locust) in &mut burrowers {
        let Some(surface) = ground.height(pos.curr.x) else {
            continue;
        };
        let height = pos.curr.y - surface;
        let (out, through) = match locust {
            Some(locust) => (locust.lurk == Lurk::Out, false),
            None => (height > 0.0, height.abs() < burrower.radius * 0.9),
        };
        let burst = burrower.out.replace(out).is_some_and(|before| before != out) && !burrower.follows;
        if burst || through {
            holes.push(Hole { at: Vec2::new(pos.curr.x, surface), depth: 0.0, radius: burrower.radius, burst });
        }
    }
    // These come up in the distance, where the level has no height of its own.
    for (place, collider) in &risen {
        let at = place.translation;
        let radius = collider.radius;
        holes.push(Hole { at: Vec2::new(at.x, at.y - radius), depth: at.z, radius, burst: true });
    }
    if vfx.machines {
        return;
    }
    // Plumes first, so a spray beside one does not take its place.
    holes.sort_by_key(|hole| !hole.burst);
    for Hole { at, depth, radius, burst } in holes {
        let large = radius >= LARGE_RADIUS;
        // Only another plume takes the place of a plume.
        let beside = recent
            .iter()
            .any(|(other, _, plume)| other.distance(at) < SAME_HOLE * radius && (*plume || !burst));
        if beside && !(burst && large) {
            continue;
        }
        recent.push((at, now, burst));
        if burst {
            ground.throw_up(&mut commands, &vfx, at, depth, large);
        }
        if depth != 0.0 {
            continue;
        }
        if !burst {
            // In front of the body, which would hide it.
            ground.spray(&mut commands, &vfx, at, radius, large);
        }
        let (Some(look), Some(clock)) = (&look, &ground.clock) else {
            continue;
        };
        let level_x = clock.distance + at.x;
        let size = radius * 1.7;
        if let Some(mut heap) = heaps.iter_mut().find(|heap| (heap.level_x - level_x).abs() < heap.size * 0.55) {
            heap.age = heap.age.min(HEAP_RISE);
            continue;
        }
        commands.spawn((
            Heap { level_x, size, age: 0.0 },
            Mesh3d(look.mesh.clone()),
            MeshMaterial3d(look.earth[ground.landscape(at.x)].clone()),
            Transform::from_xyz(at.x, at.y, 0.0)
                .with_rotation(Quat::from_rotation_y(level_x * 2.4))
                .with_scale(Vec3::splat(1e-3)),
            Visibility::Inherited,
        ));
    }
}

/// How much of its height a heap has after `age` seconds.
fn heap_height(age: f32) -> f32 {
    let up = (age / HEAP_RISE).clamp(0.0, 1.0);
    let down = ((age - HEAP_LIES) / HEAP_SINKS).clamp(0.0, 1.0);
    up * (2.0 - up) * (1.0 - down * down)
}

/// Scrolls the heaps with the ground, raises them and lets them sink away.
fn settle_heaps(
    mut commands: Commands,
    time: Res<Time>,
    clock: Option<Res<LevelClock>>,
    fixed: Res<Time<Fixed>>,
    mut heaps: Query<(Entity, &mut Heap, &mut Transform)>,
) {
    let distance = render_distance(clock.as_deref(), &fixed);
    for (entity, mut heap, mut place) in &mut heaps {
        heap.age += time.delta_secs();
        let x = heap.level_x - distance;
        // Too far off when the level was left or wound back.
        if heap.age >= HEAP_LIES + HEAP_SINKS || x.abs() > 40.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let tall = heap_height(heap.age).max(1e-3);
        place.translation.x = x;
        place.scale = Vec3::new(heap.size, heap.size * tall, heap.size);
    }
}

/// A ragged ring of loose earth, one unit in radius, around a dark hole.
fn heap_mesh() -> Mesh {
    const SPOKES: usize = 48;
    /// Distance from the middle, height and brightness of each ring: a hole
    /// with a low, rounded bank of loose earth around it.
    const RINGS: [(f32, f32, f32); 10] = [
        (0.0, 0.02, 0.10),
        (0.40, 0.04, 0.16),
        (0.52, 0.16, 0.42),
        (0.62, 0.25, 0.75),
        (0.72, 0.28, 0.95),
        (0.83, 0.25, 1.0),
        (0.95, 0.17, 0.95),
        (1.08, 0.08, 0.88),
        (1.20, 0.01, 0.82),
        (1.32, -0.08, 0.8),
    ];
    let point = |ring: usize, spoke: usize| {
        let (far, tall, light) = RINGS[ring];
        let spoke = spoke % SPOKES;
        let rough = |salt: usize| crate::hunters::unit_hash((ring * 97 + spoke * 13 + salt) as u32) - 0.5;
        let turn = std::f32::consts::TAU * (spoke as f32 + rough(1) * 0.6) / SPOKES as f32;
        // Broad swells around the bank, and small lumps on top of them.
        let swell = 1.0 + 0.22 * (turn * 3.0 + 0.7).sin() + 0.14 * (turn * 7.0).sin();
        let far = far * (1.0 + 0.06 * (turn * 5.0).sin() + rough(2) * 0.05);
        let tall = tall * swell + rough(3) * 0.09 * tall.max(0.0).sqrt();
        (Vec3::new(turn.cos() * far, tall, turn.sin() * far), light * (1.0 + rough(4) * 0.45))
    };
    let (mut positions, mut colours, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for ring in 0..RINGS.len() {
        for spoke in 0..SPOKES {
            let (at, light) = point(ring, spoke);
            positions.push(at.to_array());
            colours.push([light, light, light, 1.0]);
            if ring + 1 < RINGS.len() {
                let at = |ring: usize, spoke: usize| (ring * SPOKES + spoke % SPOKES) as u32;
                let [a, b, c, d] = [at(ring, spoke), at(ring, spoke + 1), at(ring + 1, spoke + 1), at(ring + 1, spoke)];
                indices.extend([a, b, c, a, c, d]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(Indices::U32(indices))
        .with_computed_smooth_normals()
}

fn setup_heaps(
    mut commands: Commands,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else {
        return;
    };
    let earth = BIOMES.map(|biome| {
        let (dust, clods) = soil(biome, false).unwrap_or_default();
        let colour = clods.lerp(dust, 0.14);
        materials.add(StandardMaterial {
            base_color: Color::linear_rgb(colour.x, colour.y, colour.z),
            perceptual_roughness: 1.0,
            reflectance: 0.1,
            cull_mode: None,
            ..default()
        })
    });
    commands.insert_resource(HeapLook { mesh: meshes.add(heap_mesh()), earth: earth.into() });
}

/// Wires up what breaks the ground.
pub struct DirtPlugin;

impl Plugin for DirtPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_heaps)
            .add_systems(Update, (break_ground, settle_heaps).chain().run_if(in_state(AppState::Playing)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use bevy_hanabi::ParticleEffect;

    fn world(machines: bool, ocean: bool) -> World {
        let mut world = World::new();
        let mut terrain = TerrainProfile::from_def(&crate::level::data::TerrainDef {
            ground: vec![(-100.0, -5.0), (100.0, -5.0)],
            ceiling: vec![],
        });
        terrain.ocean_origin = ocean.then_some(0.0);
        world.insert_resource(terrain);
        world.insert_resource(LevelClock::default());
        world.init_resource::<Time>();
        world.insert_resource(VfxAssets {
            machines,
            dirt: bank(|_| Some(Fx { effect: Handle::default(), image: Handle::default() })),
            ..default()
        });
        world
    }

    fn effects(world: &mut World) -> usize {
        world.query::<&ParticleEffect>().iter(world).count()
    }

    /// Moves a body through ground at -5, a step every `millis`, and counts
    /// the effects started at each height.
    fn pass(mut world: World, radius: f32, millis: u64, heights: &[f32]) -> Vec<usize> {
        let mole = world.spawn((Burrows::new(radius), PlanePos::new(Vec2::ZERO))).id();
        let step = world.register_system(break_ground);
        let mut before = 0;
        heights
            .iter()
            .map(|y| {
                world.resource_mut::<Time>().advance_by(std::time::Duration::from_millis(millis));
                world.get_mut::<PlanePos>(mole).unwrap().set(Vec2::new(3.0, *y));
                world.run_system(step).unwrap();
                let now = effects(&mut world);
                now - std::mem::replace(&mut before, now)
            })
            .collect()
    }

    #[test]
    fn a_burrower_breaks_the_ground_on_the_way_up_and_down() {
        let heights = [-7.0, -5.5, -4.5, 0.0, -4.5, -5.5, -8.0];
        // Spray, plume and spray, nothing in the air, and the same way down.
        assert_eq!(pass(world(false, false), 1.0, 200, &heights), [0, 2, 3, 0, 2, 3, 0]);
        // Machines are beamed in or use a gate, and water does not dust.
        assert_eq!(pass(world(true, false), 1.0, 200, &heights), [0; 7]);
        assert_eq!(pass(world(false, true), 1.0, 200, &heights), [0; 7]);
    }

    #[test]
    fn a_small_bodys_spray_does_not_take_the_place_of_its_plume() {
        assert_eq!(pass(world(false, false), 0.5, 40, &[-5.4, -5.2, -4.9, -4.8]), [2, 0, 3, 0]);
    }

    #[test]
    fn a_heap_rises_lies_and_sinks_away() {
        assert_eq!(heap_height(0.0), 0.0);
        assert_eq!(heap_height(HEAP_RISE), 1.0);
        assert_eq!(heap_height(HEAP_LIES), 1.0);
        assert!(heap_height(HEAP_LIES + HEAP_SINKS) < 1e-3);
    }

    #[test]
    fn a_blast_tears_up_only_ground_within_reach_in_both_styles() {
        for machines in [false, true] {
            let mut world = world(machines, false);
            let mut blast = |y: f32| {
                world
                    .run_system_once(move |mut commands: Commands, ground: Ground, vfx: Res<VfxAssets>| {
                        ground.blast(&mut commands, &vfx, Vec2::new(0.0, y), 1.5, true);
                    })
                    .unwrap();
                effects(&mut world)
            };
            assert_eq!([blast(0.0), blast(-4.0)], [0, 3]);
        }
    }

    #[test]
    fn dust_is_lighter_than_the_clods_everywhere() {
        for (biome, machines) in BIOMES.into_iter().flat_map(|biome| [(biome, false), (biome, true)]) {
            let (dust, clods) = soil(biome, machines).unwrap();
            assert!(dust.min_element() > clods.max_element() * 0.6 && dust.length() > 2.0 * clods.length(), "{biome:?}");
        }
        assert!(soil(Biome::Ocean, false).is_none());
    }
}
