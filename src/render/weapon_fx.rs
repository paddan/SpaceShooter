//! Muzzle flashes and impacts, each weapon style with its own.
//!
//! Every style gets a small muzzle flash and an impact burst in its own
//! colour, shaped by its [`ImpactKind`]: flame embers rise, rail sparks fall,
//! foam swells, shrapnel flies, glints hang. Impacts are capped per frame so a
//! piercing, chaining LV 6 volley never floods the particle system.

use std::collections::HashMap;

use bevy::prelude::*;
use bevy_hanabi::prelude::*;

use super::projectiles::ShotStyle;
use super::vfx::{Burst, Fx, ParticleSprite, VfxAssets, VfxLifetime, burst_effect, setup_vfx};
use crate::combat::damage::Dealt;
use crate::combat::hits::{Bounced, ShotFired, ShotHit};
use crate::combat::fleet::Crested;
use crate::combat::modules::arc::{ARC_LINK_SECS, ArcLink};
use crate::combat::modules::singularity::{WELL_COLLAPSE_RADIUS, WELL_PULL_RADIUS, Well, WellCollapsed};
use super::laser::arc_pose;
use bevy::light::NotShadowCaster;

/// Most impact effects started in one frame.
pub const MAX_IMPACTS_PER_FRAME: usize = 16;

/// Shortest time between two muzzle flashes of one style.
const MUZZLE_GAP: f32 = 0.05;

/// The shape of a style's impact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImpactKind {
    /// Bright streaks that fall.
    Sparks,
    /// Short, jagged electric flicks.
    Crackle,
    /// Slow, soft flakes that drift out.
    Petals,
    /// Glowing embers that rise.
    Embers,
    /// Round bubbles that swell and fade.
    Foam,
    /// Fast, heavy fragments thrown forward.
    Shrapnel,
    /// A few tiny points that hang in the air.
    Glints,
    /// One soft, swelling flash.
    Pulse,
}

/// How a hit of `style` bursts.
pub fn impact_kind(style: ShotStyle) -> ImpactKind {
    match style {
        ShotStyle::Feather => ImpactKind::Embers,
        ShotStyle::Rail => ImpactKind::Sparks,
        ShotStyle::Crescent => ImpactKind::Foam,
        ShotStyle::Slug => ImpactKind::Shrapnel,
        ShotStyle::Firefly => ImpactKind::Glints,
        ShotStyle::StarDisc | ShotStyle::Seeker | ShotStyle::Shrapnel => ImpactKind::Sparks,
        ShotStyle::ArcBolt => ImpactKind::Crackle,
        ShotStyle::BloomSeed => ImpactKind::Petals,
        ShotStyle::WellCore | ShotStyle::AuroraRibbon => ImpactKind::Pulse,
    }
}

/// Marks a live impact effect.
#[derive(Component, Debug, Clone, Copy)]
pub struct WeaponImpact;

/// Muzzle and impact effects per style. Empty without the effect stores.
#[derive(Resource, Debug, Default)]
pub struct WeaponFxAssets {
    muzzles: HashMap<ShotStyle, Fx>,
    impacts: HashMap<ShotStyle, Fx>,
}

/// The colour ramp of a burst in `color`: white-hot, then the colour, then gone.
fn ramp(color: LinearRgba) -> Vec<(f32, Vec4)> {
    let c = Vec4::new(color.red, color.green, color.blue, 1.0);
    vec![
        (0.0, c * 1.6 + Vec4::new(2.5, 2.5, 2.5, 0.0)),
        (0.35, c),
        (1.0, Vec4::new(c.x * 0.3, c.y * 0.3, c.z * 0.3, 0.0)),
    ]
}

fn impact_burst(kind: ImpactKind, color: LinearRgba) -> Burst {
    let base = Burst {
        name: "weapon_impact",
        count: 16.0,
        speed: (4.0, 12.0),
        lifetime: (0.2, 0.45),
        size: 0.07,
        size_end: 0.4,
        stretch: 6.0,
        colors: ramp(color),
        gravity: -10.0,
        drag: 3.0,
        bias: Vec3::ZERO,
        sprite: ParticleSprite::Spark,
        additive: true,
    };
    match kind {
        ImpactKind::Sparks => base,
        ImpactKind::Crackle => Burst {
            count: 12.0,
            speed: (8.0, 18.0),
            lifetime: (0.06, 0.16),
            stretch: 9.0,
            gravity: 0.0,
            drag: 10.0,
            ..base
        },
        ImpactKind::Petals => Burst {
            count: 12.0,
            speed: (1.5, 4.0),
            lifetime: (0.4, 0.8),
            size: 0.13,
            size_end: 0.6,
            stretch: 1.6,
            gravity: -2.0,
            drag: 2.5,
            ..base
        },
        ImpactKind::Embers => Burst {
            count: 14.0,
            speed: (1.5, 5.0),
            lifetime: (0.4, 0.9),
            size: 0.08,
            size_end: 0.3,
            stretch: 2.0,
            gravity: 3.5,
            drag: 2.0,
            ..base
        },
        ImpactKind::Foam => Burst {
            count: 10.0,
            speed: (1.5, 4.5),
            lifetime: (0.25, 0.5),
            size: 0.12,
            size_end: 1.8,
            stretch: 1.0,
            gravity: 0.0,
            drag: 5.0,
            ..base
        },
        ImpactKind::Shrapnel => Burst {
            count: 22.0,
            speed: (9.0, 22.0),
            lifetime: (0.18, 0.38),
            size: 0.08,
            stretch: 8.0,
            gravity: -18.0,
            drag: 1.5,
            bias: Vec3::new(4.0, 0.0, 0.0),
            ..base
        },
        ImpactKind::Glints => Burst {
            count: 9.0,
            speed: (0.4, 2.0),
            lifetime: (0.3, 0.6),
            size: 0.07,
            size_end: 0.6,
            stretch: 1.0,
            gravity: 0.0,
            drag: 2.0,
            ..base
        },
        ImpactKind::Pulse => Burst {
            count: 3.0,
            speed: (0.0, 0.4),
            lifetime: (0.12, 0.2),
            size: 1.0,
            size_end: 1.8,
            stretch: 1.0,
            gravity: 0.0,
            drag: 0.0,
            ..base
        },
    }
}

fn muzzle_burst(color: LinearRgba) -> Burst {
    Burst {
        name: "weapon_muzzle",
        count: 3.0,
        speed: (0.0, 1.5),
        lifetime: (0.04, 0.08),
        size: 0.45,
        size_end: 1.4,
        stretch: 1.6,
        colors: ramp(color),
        gravity: 0.0,
        drag: 0.0,
        bias: Vec3::new(2.0, 0.0, 0.0),
        sprite: ParticleSprite::Spark,
        additive: true,
    }
}

fn setup_weapon_fx(
    vfx: Res<VfxAssets>,
    mut assets: ResMut<WeaponFxAssets>,
    effects: Option<ResMut<Assets<EffectAsset>>>,
) {
    let (Some(mut effects), Some(image)) = (effects, vfx.spark_sprite.clone()) else {
        return;
    };
    for style in ShotStyle::ALL {
        let mut fx = |burst: Burst| Fx { effect: effects.add(burst_effect(&burst)), image: image.clone() };
        assets.impacts.insert(style, fx(impact_burst(impact_kind(style), style.color())));
        assets.muzzles.insert(style, fx(muzzle_burst(style.color())));
    }
}

fn spawn_fx(commands: &mut Commands, fx: Option<&Fx>, pos: Vec2, scale: f32, secs: f32) -> Entity {
    let mut entity = commands.spawn((
        Transform::from_translation(pos.extend(0.3)).with_scale(Vec3::splat(scale)),
        VfxLifetime(secs),
    ));
    if let Some(fx) = fx {
        entity.insert((ParticleEffect::new(fx.effect.clone()), EffectMaterial { images: vec![fx.image.clone()] }));
    }
    entity.id()
}

fn muzzle_flashes(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<WeaponFxAssets>,
    rings: Res<WellFxAssets>,
    mut fired: MessageReader<ShotFired>,
    mut last: Local<HashMap<ShotStyle, f32>>,
) {
    let now = time.elapsed_secs();
    for shot in fired.read() {
        if shot.strong && shot.style == ShotStyle::Rail {
            spawn_ring(&mut commands, rings.foam.clone(), shot.pos, CRACK_RING.0, CRACK_RING.1);
        }
        if !shot.strong && last.get(&shot.style).is_some_and(|at| now - at < MUZZLE_GAP) {
            continue;
        }
        last.insert(shot.style, now);
        let Some(fx) = assets.muzzles.get(&shot.style) else {
            continue;
        };
        spawn_fx(&mut commands, Some(fx), shot.pos, if shot.strong { 1.6 } else { 1.0 }, 0.3);
    }
}

fn impacts(
    mut commands: Commands,
    assets: Res<WeaponFxAssets>,
    mut hits: MessageReader<ShotHit>,
    mut bounces: MessageReader<Bounced>,
) {
    let struck = hits
        .read()
        .filter(|hit| hit.dealt != Dealt::Ignored)
        .filter_map(|hit| hit.style.map(|style| (style, hit.pos)));
    let bounced = bounces.read().map(|bounce| (bounce.style, bounce.pos));
    for (style, pos) in struck.chain(bounced).take(MAX_IMPACTS_PER_FRAME) {
        let entity = spawn_fx(&mut commands, assets.impacts.get(&style), pos, 1.0, 0.9);
        commands.entity(entity).insert(WeaponImpact);
    }
}

/// Straight pieces in one drawn jump of lightning.
pub const LINK_SEGMENTS: usize = 5;
/// Furthest a lightning bend strays from the straight line.
pub const LINK_JITTER: f32 = 0.35;

/// The bends of a jump from `from` to `to` at `time`: the ends stay put, the
/// points between flicker side to side.
pub fn link_points(from: Vec2, to: Vec2, time: f32) -> [Vec2; LINK_SEGMENTS + 1] {
    let span = to - from;
    let side = span.perp().normalize_or_zero();
    std::array::from_fn(|k| {
        let along = from + span * (k as f32 / LINK_SEGMENTS as f32);
        if k == 0 || k == LINK_SEGMENTS {
            return along;
        }
        let (bend, _, _) = arc_pose(k, time, span.length(), LINK_JITTER / 1.7);
        along + side * bend.y.clamp(-LINK_JITTER, LINK_JITTER)
    })
}

/// The shared look of ARC's lightning.
#[derive(Resource, Debug, Default)]
struct LinkAssets {
    bar: Option<Handle<Mesh>>,
    light: Option<Handle<StandardMaterial>>,
}

fn setup_link_assets(
    mut assets: ResMut<LinkAssets>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else {
        return;
    };
    assets.bar = Some(meshes.add(Cuboid::new(1.0, 1.0, 1.0)));
    assets.light = Some(materials.add(link_material()));
}

/// The lime light of a lightning jump.
fn link_material() -> StandardMaterial {
    const GAIN: f32 = 1.6;
    let lime = ShotStyle::ArcBolt.color();
    StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba::new(lime.red * GAIN, lime.green * GAIN, lime.blue * GAIN, 1.0)),
        unlit: true,
        alpha_mode: bevy::prelude::AlphaMode::Add,
        fog_enabled: false,
        ..default()
    }
}

/// The bars of one drawn jump.
#[derive(Component, Debug)]
struct LinkBars([Entity; LINK_SEGMENTS]);

/// Gives each new jump its bars and bends them every frame as it fades.
fn draw_links(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<LinkAssets>,
    links: Query<(Entity, &ArcLink, Option<&LinkBars>)>,
    mut bars: Query<&mut Transform>,
) {
    let (Some(bar), Some(light)) = (assets.bar.clone(), assets.light.clone()) else {
        return;
    };
    let t = time.elapsed_secs();
    for (entity, link, drawn) in &links {
        let Some(drawn) = drawn else {
            let parts = std::array::from_fn(|_| {
                commands
                    .spawn((Mesh3d(bar.clone()), MeshMaterial3d(light.clone()), Transform::default(), NotShadowCaster, ChildOf(entity)))
                    .id()
            });
            commands.entity(entity).insert((LinkBars(parts), Transform::default(), Visibility::default()));
            continue;
        };
        let fade = (link.secs / ARC_LINK_SECS).clamp(0.0, 1.0);
        let points = link_points(link.from, link.to, t);
        for (k, &part) in drawn.0.iter().enumerate() {
            let (a, b) = (points[k], points[k + 1]);
            if let Ok(mut transform) = bars.get_mut(part) {
                *transform = Transform::from_translation(((a + b) / 2.0).extend(0.3))
                    .with_rotation(Quat::from_rotation_z((b - a).to_angle()))
                    .with_scale(Vec3::new(a.distance(b) + 0.06, 0.07 * fade + 0.02, 0.07));
            }
        }
    }
}

/// SINGULARITY's looks: motes spiralling in and the collapse ring.
#[derive(Resource, Debug, Default)]
struct WellFxAssets {
    spiral: Option<Fx>,
    ring: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
    /// Pale foam: wave crests and a rail's sound barrier.
    foam: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
}

/// Motes that start on a ring and spiral into the well.
fn spiral_effect(color: LinearRgba) -> EffectAsset {
    let writer = ExprWriter::new();
    let init_pos = SetPositionCircleModifier {
        center: writer.lit(Vec3::ZERO).expr(),
        axis: writer.lit(Vec3::Z).expr(),
        radius: writer.lit(WELL_PULL_RADIUS).expr(),
        dimension: ShapeDimension::Surface,
    };
    let init_vel = SetVelocityCircleModifier {
        center: writer.lit(Vec3::ZERO).expr(),
        axis: writer.lit(Vec3::Z).expr(),
        speed: writer.lit(-2.5).expr(),
    };
    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0).expr());
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, writer.lit(0.6).uniform(writer.lit(0.9)).expr());
    let swirl = TangentAccelModifier::new(writer.lit(Vec3::ZERO).expr(), writer.lit(Vec3::Z).expr(), writer.lit(9.0).expr());
    let pull = RadialAccelModifier::new(writer.lit(Vec3::ZERO).expr(), writer.lit(-6.0).expr());
    let c = Vec4::new(color.red, color.green, color.blue, 1.0);
    let mut colors = bevy_hanabi::Gradient::new();
    colors.add_key(0.0, Vec4::new(c.x * 0.3, c.y * 0.3, c.z * 0.3, 0.0));
    colors.add_key(0.6, c);
    colors.add_key(1.0, c * 1.8 + Vec4::new(1.0, 1.0, 1.0, 0.0));
    let mut size = bevy_hanabi::Gradient::new();
    size.add_key(0.0, Vec3::new(0.18, 0.05, 1.0));
    size.add_key(1.0, Vec3::new(0.32, 0.04, 1.0));
    let mut module = writer.finish();
    module.add_texture_slot("sprite", SlotDimension::D2);
    EffectAsset::new(96, SpawnerSettings::rate(70.0.into()), module)
        .with_name("well_spiral")
        .with_simulation_space(SimulationSpace::Local)
        .with_alpha_mode(bevy_hanabi::AlphaMode::Add)
        .init(init_pos)
        .init(init_vel)
        .init(init_age)
        .init(init_lifetime)
        .update(swirl)
        .update(pull)
        .render(OrientModifier::new(OrientMode::AlongVelocity))
        .render(ParticleTextureModifier::new(0))
        .render(ColorOverLifetimeModifier::new(colors))
        .render(SizeOverLifetimeModifier { gradient: size, screen_space_size: false })
}

fn setup_well_fx(
    vfx: Res<VfxAssets>,
    mut assets: ResMut<WellFxAssets>,
    effects: Option<ResMut<Assets<EffectAsset>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let amber = ShotStyle::WellCore.color();
    if let (Some(mut effects), Some(image)) = (effects, vfx.spark_sprite.clone()) {
        assets.spiral = Some(Fx { effect: effects.add(spiral_effect(amber)), image });
    }
    if let (Some(mut materials), Some(mesh)) = (materials, vfx.ring_mesh.clone()) {
        let light = materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::new(amber.red * 2.0, amber.green * 2.0, amber.blue * 2.0, 1.0)),
            unlit: true,
            alpha_mode: bevy::prelude::AlphaMode::Add,
            fog_enabled: false,
            ..default()
        });
        let foam = materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::new(1.6, 2.4, 2.4, 1.0)),
            unlit: true,
            alpha_mode: bevy::prelude::AlphaMode::Add,
            fog_enabled: false,
            ..default()
        });
        assets.foam = Some((mesh.clone(), foam));
        assets.ring = Some((mesh, light));
    }
}

/// Gives each new well its spiralling motes, undoing the well's own scale.
fn attach_well_fx(
    mut commands: Commands,
    assets: Res<WellFxAssets>,
    wells: Query<(Entity, &Transform), Added<Well>>,
) {
    let Some(fx) = assets.spiral.as_ref() else {
        return;
    };
    for (entity, transform) in &wells {
        commands.spawn((
            ParticleEffect::new(fx.effect.clone()),
            EffectMaterial { images: vec![fx.image.clone()] },
            Transform::from_xyz(0.0, 0.0, 0.1).with_scale(transform.scale.recip()),
            ChildOf(entity),
        ));
    }
}

/// A ring that sweeps out to `radius` over `secs`: a well's collapse, a
/// rail's sound barrier.
#[derive(Component, Debug)]
struct ExpandingRing {
    age: f32,
    radius: f32,
    secs: f32,
}

const COLLAPSE_RING_SECS: f32 = 0.25;
const CREST_RING_SECS: f32 = 0.2;
/// The ring a cracking rail throws off at the muzzle.
const CRACK_RING: (f32, f32) = (1.4, 0.18);

fn spawn_ring(
    commands: &mut Commands,
    look: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
    pos: Vec2,
    radius: f32,
    secs: f32,
) {
    let mut ring = commands.spawn((
        ExpandingRing { age: 0.0, radius, secs },
        Transform::from_translation(pos.extend(0.1))
            .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
            .with_scale(Vec3::splat(1e-3)),
        Visibility::default(),
    ));
    if let Some((mesh, material)) = look {
        ring.insert((Mesh3d(mesh), MeshMaterial3d(material), NotShadowCaster));
    }
}

fn collapse_rings(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<WellFxAssets>,
    impacts: Res<WeaponFxAssets>,
    mut collapsed: MessageReader<WellCollapsed>,
    mut crests: MessageReader<Crested>,
    mut rings: Query<(Entity, &mut ExpandingRing, &mut Transform)>,
) {
    for collapse in collapsed.read() {
        spawn_fx(&mut commands, impacts.impacts.get(&ShotStyle::WellCore), collapse.pos, 2.5, 0.6);
        spawn_ring(&mut commands, assets.ring.clone(), collapse.pos, WELL_COLLAPSE_RADIUS, COLLAPSE_RING_SECS);
    }
    for crest in crests.read() {
        spawn_fx(&mut commands, impacts.impacts.get(&ShotStyle::Crescent), crest.pos, 1.2, 0.4);
        spawn_ring(&mut commands, assets.foam.clone(), crest.pos, crest.radius, CREST_RING_SECS);
    }
    for (entity, mut ring, mut transform) in &mut rings {
        ring.age += time.delta_secs();
        if ring.age >= ring.secs {
            commands.entity(entity).despawn();
            continue;
        }
        let k = ring.age / ring.secs;
        transform.scale = Vec3::splat((ring.radius * k.sqrt()).max(1e-3));
    }
}

/// Muzzle flashes and impacts for the player's weapons.
pub struct WeaponFxPlugin;

impl Plugin for WeaponFxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WeaponFxAssets>()
            .add_message::<ShotHit>()
            .add_message::<ShotFired>()
            .add_message::<Bounced>()
            .init_resource::<LinkAssets>()
            .init_resource::<WellFxAssets>()
            .add_message::<WellCollapsed>()
            .add_message::<Crested>()
            .add_systems(
                Startup,
                (setup_weapon_fx.after(setup_vfx), setup_well_fx.after(setup_vfx), setup_link_assets),
            )
            .add_systems(Update, (muzzle_flashes, impacts, draw_links, attach_well_fx, collapse_rings));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn arc_links_stay_well_under_threat_brightness() {
        use crate::render::projectiles::{THREAT_CORES, core_material};
        let dimmest = THREAT_CORES
            .map(|kind| {
                let c = core_material(kind).base_color.to_linear();
                c.red + c.green + c.blue
            })
            .into_iter()
            .fold(f32::MAX, f32::min);
        let c = link_material().base_color.to_linear();
        let sum = c.red + c.green + c.blue;
        // Links are additive: even two overlapping bar ends stay under a threat.
        assert!(2.0 * sum < dimmest, "{sum} vs {dimmest}");
    }

    use super::*;
    use crate::combat::hits::OnHit;
    use crate::combat::testkit;

    fn rings(app: &mut App) -> usize {
        let world = app.world_mut();
        world.query::<&ExpandingRing>().iter(world).count()
    }

    #[test]
    fn a_crest_throws_up_a_ring_of_foam() {
        let mut app = testkit::app();
        app.world_mut().write_message(crate::combat::fleet::Crested { pos: Vec2::ZERO, radius: 0.8 });
        app.update();
        assert_eq!(rings(&mut app), 1);
    }

    #[test]
    fn a_cracking_rail_rings_out_at_the_muzzle() {
        let mut app = testkit::app();
        app.world_mut().write_message(ShotFired { style: ShotStyle::Rail, pos: Vec2::ZERO, dir: Vec2::X, strong: false });
        app.update();
        assert_eq!(rings(&mut app), 0);
        app.world_mut().write_message(ShotFired { style: ShotStyle::Rail, pos: Vec2::ZERO, dir: Vec2::X, strong: true });
        app.update();
        assert_eq!(rings(&mut app), 1, "a strong flash is never swallowed by the flash gap");
    }

    #[test]
    fn ship_styles_have_distinct_impacts() {
        use std::collections::HashSet;
        let kinds: HashSet<_> = crate::fleet::Ship::ALL.map(ShotStyle::for_ship).map(impact_kind).into_iter().collect();
        assert_eq!(kinds.len(), 5);
    }

    #[test]
    fn lightning_zigzags_between_its_ends() {
        let (from, to) = (Vec2::new(1.0, 2.0), Vec2::new(5.0, 2.0));
        let points = link_points(from, to, 0.37);
        assert_eq!(points[0], from);
        assert_eq!(points[LINK_SEGMENTS], to);
        assert!(points.iter().all(|p| (p.y - 2.0).abs() <= LINK_JITTER));
        assert!(points[1..LINK_SEGMENTS].iter().any(|p| (p.y - 2.0).abs() > 0.01));
    }

    #[test]
    fn impacts_are_capped_per_frame() {
        // `GamePlugin` already adds `WeaponFxPlugin`.
        let mut app = testkit::app();
        assert!(app.is_plugin_added::<WeaponFxPlugin>());
        let target = testkit::hostile(&mut app, Vec2::new(5., 0.), 3, 0.5);
        let hit = ShotHit {
            pos: Vec2::new(5., 0.),
            dir: Vec2::X,
            target,
            style: Some(ShotStyle::Feather),
            dealt: Dealt::Wounded { left: 1 },
            damage: 1,
            on_hit: OnHit::default(),
            radius: 0.12,
        };
        for _ in 0..40 {
            app.world_mut().write_message(hit);
        }
        app.update();
        let n = app.world_mut().query::<&WeaponImpact>().iter(app.world()).count();
        assert_eq!(n, MAX_IMPACTS_PER_FRAME);
    }
}
