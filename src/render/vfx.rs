//! Visual effects: particles, parry shockwave, screen shake and hit flash.
//!
//! Particles are GPU effects from `bevy_hanabi`. One-shot bursts (graze
//! sparks, explosions, sand splashes) are short-lived effect entities spawned
//! at the event position; engine flames are continuous effects parented to
//! the player and wingmen; the sandstorm is one continuous emitter whose spawn
//! volume lies entirely behind the gameplay plane ([`sandstorm_emitter`]), so
//! dust never covers bullets or ships.
//!
//! Everything degrades gracefully headless: without the particle, mesh or
//! material asset stores, the gameplay-facing state (screen shake, flash and
//! shockwave timers) still runs, so it can be tested with `MinimalPlugins`.

use bevy::prelude::*;
use bevy_hanabi::{
    AccelModifier, AlphaMode as FxAlpha, Attribute, ColorOverLifetimeModifier, EffectAsset,
    EffectMaterial, EffectSpawner, ExprWriter, Gradient as ParticleGradient, HanabiPlugin,
    LinearDragModifier, OrientMode, OrientModifier, ParticleEffect, ParticleTextureModifier,
    ScalarType, SetAttributeModifier, SimulationSpace, SizeOverLifetimeModifier, SlotDimension,
    SpawnerSettings, VectorType,
};

use super::particle_textures::{SPRITE_SIZE, puff_pixels, spark_pixels, sprite_image};

use crate::combat::{BulletKind, BulletVisual, Damaged, EnemyKilled, PlayerHit};
use crate::core::{Collider, PlanePos};
use crate::level::terrain::TerrainProfile;
use crate::level::timeline::LevelClock;
use crate::mechanics::graze::GrazeEvent;
use crate::mechanics::parry::{PARRY_RADIUS, ParryFired};
use crate::mechanics::wingmen::{WINGMAN_MODEL_SCALE, Wingman, WingmanLost, WingmanRescued};
use crate::player::Player;

use super::scene::SceneLighting;

/// Duration of the parry shockwave ring.
pub const SHOCKWAVE_SECS: f32 = 0.3;
/// Largest camera offset a shake may produce, in world units.
pub const MAX_SHAKE_AMPLITUDE: f32 = 0.15;
/// Shake length when the player is hit.
pub const PLAYER_HIT_SHAKE_SECS: f32 = 0.15;
/// Shake length for a boss phase change (triggered by the boss, Task 14).
pub const BOSS_PHASE_SHAKE_SECS: f32 = 0.25;
/// How long the white hit flash stays on an enemy.
pub const HIT_FLASH_SECS: f32 = 0.07;
/// Kills of enemies at least this large get the big explosion.
pub const LARGE_EXPLOSION_RADIUS: f32 = 0.9;
/// Kills and crashes this close above the ground throw up sand.
pub const SAND_SPLASH_HEIGHT: f32 = 1.5;
/// At most one graze spark burst per this many seconds.
const GRAZE_SPARK_INTERVAL: f32 = 0.03;
/// Where the engine flame sits on the player ship, relative to its origin.
const ENGINE_OFFSET: Vec3 = Vec3::new(-0.85, 0.0, 0.0);
/// The flame is simulated in the ship's own space: it is rigidly attached and
/// always points backwards, whichever way the ship moves.
pub const ENGINE_FLAME_SPACE: SimulationSpace = SimulationSpace::Local;
/// Base exhaust velocity and per-axis jitter (±half) of the flame particles.
const FLAME_VELOCITY: Vec3 = Vec3::new(-6.0, 0.0, 0.0);
const FLAME_JITTER: Vec3 = Vec3::new(1.0, 0.8, 0.8);
/// Extra camera shake for a large kill.
/// Missile exhaust rides with the missile, so it always trails its nozzle.
pub const MISSILE_EXHAUST_SPACE: SimulationSpace = SimulationSpace::Local;
/// Missile smoke is left behind in the world, drawing the flight path.
pub const MISSILE_TRAIL_SPACE: SimulationSpace = SimulationSpace::Global;
const MISSILE_EXHAUST_VELOCITY: Vec3 = Vec3::new(-5.0, 0.0, 0.0);
const MISSILE_EXHAUST_JITTER: Vec3 = Vec3::new(1.0, 0.6, 0.6);
/// Nozzle position along the missile, in collider-radius units.
const MISSILE_NOZZLE_X: f32 = -1.9;

const LARGE_KILL_SHAKE_SECS: f32 = 0.15;
const LARGE_KILL_SHAKE_AMPLITUDE: f32 = 0.08;

/// Ship-local velocity range of the flame particles.
pub fn engine_flame_velocity_bounds() -> (Vec3, Vec3) {
    (FLAME_VELOCITY - FLAME_JITTER * 0.5, FLAME_VELOCITY + FLAME_JITTER * 0.5)
}

/// Flame placement on a ship. Wingmen fly a copy of the player model scaled
/// by [`WINGMAN_MODEL_SCALE`], so their flame is scaled and moved in with it.
pub fn engine_mount(is_wingman: bool) -> Transform {
    let scale = if is_wingman { WINGMAN_MODEL_SCALE } else { 1.0 };
    Transform::from_translation(ENGINE_OFFSET * scale).with_scale(Vec3::splat(scale))
}

/// The sandstorm dust emitter: an axis-aligned spawn box, a base velocity
/// and a particle lifetime.
#[derive(Debug, Clone, Copy)]
pub struct SandstormEmitter {
    pub min: Vec3,
    pub max: Vec3,
    pub velocity: Vec3,
    /// Random extra velocity, `±spread` per axis. Its z component is zero.
    pub spread: Vec3,
    pub lifetime: f32,
}

/// The sandstorm dust volume. It stays entirely behind the plane (`z < -1`):
/// dust may hide the world and enemies still arriving from depth, never
/// anything that can be shot or can hit the player.
pub fn sandstorm_emitter() -> SandstormEmitter {
    SandstormEmitter {
        min: Vec3::new(-48.0, -14.0, -45.0),
        max: Vec3::new(48.0, 18.0, -2.5),
        velocity: Vec3::new(-20.0, -0.6, 0.0),
        spread: Vec3::new(5.0, 1.2, 0.0),
        lifetime: 3.0,
    }
}

/// Radius of the parry shockwave `t` seconds after the parry: an ease-out
/// from 0 to [`PARRY_RADIUS`], so the ring visibly reaches the reflect range.
pub fn shockwave_radius(t: f32) -> f32 {
    let x = (t / SHOCKWAVE_SECS).clamp(0.0, 1.0);
    PARRY_RADIUS * (1.0 - (1.0 - x) * (1.0 - x))
}

/// Camera shake state. Boss phase changes call [`ScreenShake::trigger`] too.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct ScreenShake {
    /// Length of the current shake.
    pub duration: f32,
    /// Seconds left of the current shake.
    pub remaining: f32,
    /// Peak offset of the current shake, at most [`MAX_SHAKE_AMPLITUDE`].
    pub amplitude: f32,
}

impl ScreenShake {
    /// Starts a shake. A weaker shake never cuts a stronger one short.
    pub fn trigger(&mut self, duration: f32, amplitude: f32) {
        let amplitude = amplitude.clamp(0.0, MAX_SHAKE_AMPLITUDE);
        let active = self.remaining > 0.0;
        if active && self.remaining > duration && self.amplitude >= amplitude {
            return;
        }
        self.amplitude = if active { amplitude.max(self.amplitude) } else { amplitude };
        self.duration = duration.max(1e-3);
        self.remaining = self.duration;
    }

    /// Counts the shake down.
    pub fn tick(&mut self, dt: f32) {
        self.remaining = (self.remaining - dt).max(0.0);
    }

    /// Camera offset at time `t`: a fast wobble whose size falls off linearly
    /// and never exceeds [`ScreenShake::amplitude`].
    pub fn offset(&self, t: f32) -> Vec2 {
        if self.remaining <= 0.0 {
            return Vec2::ZERO;
        }
        let decay = self.remaining / self.duration;
        Vec2::from_angle(t * 97.0) * (t * 61.0).sin() * self.amplitude * decay
    }
}

/// A short white flash on a damaged enemy.
#[derive(Component, Debug, Clone, Copy)]
pub struct HitFlash {
    pub remaining: f32,
}

/// The expanding parry ring.
#[derive(Component, Debug, Clone)]
pub struct Shockwave {
    pub age: f32,
    material: Option<Handle<StandardMaterial>>,
}

/// One-shot effect entities despawn after this many seconds.
#[derive(Component, Debug, Clone, Copy)]
pub struct VfxLifetime(pub f32);

/// Marker for the continuous sandstorm emitter.
#[derive(Component, Debug, Clone, Copy)]
pub struct SandstormParticles;

/// Marker for an engine flame effect attached to a ship.
#[derive(Component, Debug, Clone, Copy)]
pub struct EngineFlame;

/// Where a missile's exhaust and smoke attach: at the nozzle, with the
/// bullet's radius scale undone so the effects are designed in world units.
pub fn missile_trail_mount(radius: f32) -> Transform {
    Transform::from_xyz(MISSILE_NOZZLE_X, 0.0, 0.0).with_scale(Vec3::splat(1.0 / radius.max(1e-3)))
}

/// Marker for the exhaust and smoke attached to a missile.
#[derive(Component, Debug, Clone, Copy)]
pub struct MissileTrail;

/// Shared effect and mesh handles. Empty when the asset stores are missing.
#[derive(Resource, Debug, Clone, Default)]
pub struct VfxAssets {
    pub graze_spark: Option<Fx>,
    pub fire_small: Option<Fx>,
    pub fire_large: Option<Fx>,
    pub flash_small: Option<Fx>,
    pub flash_large: Option<Fx>,
    pub smoke_small: Option<Fx>,
    pub smoke_large: Option<Fx>,
    pub sparks_small: Option<Fx>,
    pub sparks_large: Option<Fx>,
    pub sand_splash: Option<Fx>,
    pub engine_flame: Option<Fx>,
    pub sandstorm: Option<Fx>,
    pub missile_exhaust: Option<Fx>,
    pub missile_trail: Option<Fx>,
    pub ring_mesh: Option<Handle<Mesh>>,
    pub flash_mesh: Option<Handle<Mesh>>,
    pub flash_material: Option<Handle<StandardMaterial>>,
}

/// Which procedural sprite a particle is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleSprite {
    /// Billowy noise cloud: fire and smoke.
    Puff,
    /// Soft glow; stretched along velocity it is a spark streak.
    Spark,
}

/// The layers every explosion is built from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Flash,
    Fire,
    Smoke,
    Sparks,
}

/// Layers of an explosion, back to front.
pub fn explosion_layers(_large: bool) -> [Layer; 4] {
    [Layer::Smoke, Layer::Fire, Layer::Sparks, Layer::Flash]
}

/// An effect asset together with the sprite it samples.
#[derive(Debug, Clone)]
pub struct Fx {
    pub effect: Handle<EffectAsset>,
    pub image: Handle<Image>,
}

/// Parameters of a one-shot spherical burst.
#[derive(Debug, Clone)]
struct Burst {
    name: &'static str,
    count: f32,
    speed: (f32, f32),
    lifetime: (f32, f32),
    size: f32,
    /// Size at death, as a multiple of `size`.
    size_end: f32,
    /// Length-to-width ratio; > 1 orients the sprite along its velocity.
    stretch: f32,
    colors: Vec<(f32, Vec4)>,
    gravity: f32,
    drag: f32,
    /// Initial velocity bias, added to the random direction.
    bias: Vec3,
    sprite: ParticleSprite,
    additive: bool,
}

impl Burst {
    /// How far the fastest particle travels before it dies, plus its size:
    /// the visible radius of the burst.
    fn reach(&self) -> f32 {
        let (speed, life) = (self.speed.1, self.lifetime.1);
        let travel = if self.drag > 0.0 {
            speed / self.drag * (1.0 - (-self.drag * life).exp())
        } else {
            speed * life
        };
        travel + self.size * self.size_end.max(1.0) * 0.5
    }
}

/// The fireball of an explosion; `large` for big enemies.
fn fire_burst(large: bool) -> Burst {
    let colors = vec![
        (0.0, Vec4::new(6.0, 4.2, 1.8, 1.0)),
        (0.12, Vec4::new(5.0, 1.9, 0.35, 0.9)),
        (0.45, Vec4::new(1.8, 0.4, 0.05, 0.6)),
        (1.0, Vec4::new(0.25, 0.04, 0.0, 0.0)),
    ];
    if large {
        Burst {
            name: "fire_large",
            count: 110.0,
            speed: (3.0, 13.0),
            lifetime: (0.55, 1.3),
            size: 2.2,
            size_end: 1.6,
            stretch: 1.0,
            colors,
            gravity: 2.5,
            drag: 2.6,
            bias: Vec3::ZERO,
            sprite: ParticleSprite::Puff,
            additive: false,
        }
    } else {
        Burst {
            name: "fire_small",
            count: 45.0,
            speed: (1.5, 7.0),
            lifetime: (0.4, 0.95),
            size: 1.2,
            size_end: 1.6,
            stretch: 1.0,
            colors,
            gravity: 2.0,
            drag: 3.0,
            bias: Vec3::ZERO,
            sprite: ParticleSprite::Puff,
            additive: false,
        }
    }
}

/// Dark smoke left behind by an explosion.
fn smoke_burst(large: bool) -> Burst {
    Burst {
        name: if large { "smoke_large" } else { "smoke_small" },
        count: if large { 40.0 } else { 16.0 },
        speed: if large { (0.5, 4.0) } else { (0.3, 2.5) },
        lifetime: if large { (1.6, 2.8) } else { (1.1, 1.9) },
        size: if large { 2.4 } else { 1.4 },
        size_end: 2.4,
        stretch: 1.0,
        colors: vec![
            (0.0, Vec4::new(0.10, 0.08, 0.07, 0.0)),
            (0.12, Vec4::new(0.12, 0.10, 0.09, 0.8)),
            (0.6, Vec4::new(0.20, 0.18, 0.16, 0.5)),
            (1.0, Vec4::new(0.30, 0.27, 0.24, 0.0)),
        ],
        gravity: 1.2,
        drag: 1.6,
        bias: Vec3::new(0.0, 0.6, 0.0),
        sprite: ParticleSprite::Puff,
        additive: false,
    }
}

/// Glowing sparks thrown out of an explosion; they streak and fall.
fn spark_burst(large: bool) -> Burst {
    Burst {
        name: if large { "sparks_large" } else { "sparks_small" },
        count: if large { 110.0 } else { 45.0 },
        speed: if large { (8.0, 28.0) } else { (6.0, 20.0) },
        lifetime: if large { (0.4, 0.95) } else { (0.3, 0.7) },
        size: if large { 0.1 } else { 0.08 },
        size_end: 0.4,
        stretch: 7.0,
        colors: vec![
            (0.0, Vec4::new(14.0, 11.0, 6.0, 1.0)),
            (0.4, Vec4::new(9.0, 3.2, 0.6, 1.0)),
            (1.0, Vec4::new(2.0, 0.4, 0.05, 0.0)),
        ],
        gravity: -12.0,
        drag: 2.0,
        bias: Vec3::new(0.0, 1.5, 0.0),
        sprite: ParticleSprite::Spark,
        additive: true,
    }
}

/// A short white-hot flash at the centre of an explosion.
fn flash_burst(large: bool) -> Burst {
    let scale = if large { 2.0 } else { 1.0 };
    Burst {
        name: if large { "flash_large" } else { "flash_small" },
        count: 3.0,
        speed: (0.0, 0.5),
        lifetime: (0.08, 0.16),
        size: 3.2 * scale,
        size_end: 1.3,
        stretch: 1.0,
        colors: vec![
            (0.0, Vec4::new(16.0, 14.0, 11.0, 1.0)),
            (0.5, Vec4::new(8.0, 5.0, 2.0, 0.6)),
            (1.0, Vec4::new(2.0, 0.8, 0.2, 0.0)),
        ],
        gravity: 0.0,
        drag: 0.0,
        bias: Vec3::ZERO,
        sprite: ParticleSprite::Spark,
        additive: true,
    }
}

fn graze_spark_burst() -> Burst {
    Burst {
        name: "graze_spark",
        count: 10.0,
        speed: (3.0, 7.0),
        lifetime: (0.12, 0.25),
        size: 0.06,
        size_end: 0.4,
        stretch: 5.0,
        colors: vec![
            (0.0, Vec4::new(8.0, 8.0, 10.0, 1.0)),
            (0.4, Vec4::new(2.0, 5.0, 8.0, 1.0)),
            (1.0, Vec4::new(0.5, 1.0, 2.0, 0.0)),
        ],
        gravity: 0.0,
        drag: 6.0,
        bias: Vec3::ZERO,
        sprite: ParticleSprite::Spark,
        additive: true,
    }
}

fn sand_splash_burst() -> Burst {
    Burst {
        name: "sand_splash",
        count: 24.0,
        speed: (1.5, 4.0),
        lifetime: (0.6, 1.1),
        size: 0.45,
        size_end: 2.0,
        stretch: 1.0,
        colors: vec![
            (0.0, Vec4::new(0.85, 0.66, 0.42, 0.85)),
            (0.6, Vec4::new(0.78, 0.58, 0.36, 0.5)),
            (1.0, Vec4::new(0.70, 0.52, 0.32, 0.0)),
        ],
        gravity: -12.0,
        drag: 1.0,
        bias: Vec3::new(0.0, 4.5, 0.0),
        sprite: ParticleSprite::Puff,
        additive: false,
    }
}

/// Visible radius of an explosion's fireball.
pub fn explosion_radius(large: bool) -> f32 {
    fire_burst(large).reach()
}

fn alpha_mode(additive: bool) -> FxAlpha {
    if additive { FxAlpha::Add } else { FxAlpha::Blend }
}

/// Random start angle and spin, so overlapping puffs never look tiled.
fn puff_rotation(writer: &ExprWriter) -> (SetAttributeModifier, SetAttributeModifier, OrientModifier) {
    let init_angle = SetAttributeModifier::new(
        Attribute::F32_0,
        (writer.rand(ScalarType::Float) * writer.lit(std::f32::consts::TAU)).expr(),
    );
    let init_spin = SetAttributeModifier::new(
        Attribute::F32_1,
        (writer.rand(ScalarType::Float) * writer.lit(3.0) - writer.lit(1.5)).expr(),
    );
    let angle = writer.attr(Attribute::F32_0) + writer.attr(Attribute::F32_1) * writer.attr(Attribute::AGE);
    let orient = OrientModifier::new(OrientMode::ParallelCameraDepthPlane).with_rotation(angle.expr());
    (init_angle, init_spin, orient)
}

fn burst_effect(burst: &Burst) -> EffectAsset {
    let writer = ExprWriter::new();
    let init_pos = SetAttributeModifier::new(
        Attribute::POSITION,
        (writer.rand(VectorType::VEC3F) * writer.lit(0.2) - writer.lit(Vec3::splat(0.1))).expr(),
    );
    let direction = (writer.rand(VectorType::VEC3F) * writer.lit(2.0) - writer.lit(Vec3::ONE))
        .normalized();
    let speed = writer.lit(burst.speed.0).uniform(writer.lit(burst.speed.1));
    let velocity = direction * speed + writer.lit(burst.bias);
    let init_vel = SetAttributeModifier::new(Attribute::VELOCITY, velocity.expr());
    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0).expr());
    let init_lifetime = SetAttributeModifier::new(
        Attribute::LIFETIME,
        writer.lit(burst.lifetime.0).uniform(writer.lit(burst.lifetime.1)).expr(),
    );
    let accel = AccelModifier::new(writer.lit(Vec3::Y * burst.gravity).expr());
    let drag = LinearDragModifier::new(writer.lit(burst.drag).expr());
    let streak = burst.stretch > 1.0;
    let (init_angle, init_spin, puff_orient) = puff_rotation(&writer);
    let orient = if streak {
        OrientModifier::new(OrientMode::AlongVelocity)
    } else {
        puff_orient
    };

    let mut color = ParticleGradient::new();
    for &(ratio, value) in &burst.colors {
        color.add_key(ratio, value);
    }
    let start = Vec3::new(burst.size * burst.stretch, burst.size, 1.0);
    let mut size = ParticleGradient::new();
    size.add_key(0.0, start);
    size.add_key(1.0, start * burst.size_end);

    let mut module = writer.finish();
    module.add_texture_slot("sprite", SlotDimension::D2);
    let mut effect = EffectAsset::new(
        (burst.count.ceil() as u32).max(1) * 2,
        SpawnerSettings::once(burst.count.into()),
        module,
    )
    .with_name(burst.name)
    .with_simulation_space(SimulationSpace::Global)
    .with_alpha_mode(alpha_mode(burst.additive))
    .init(init_pos)
    .init(init_vel)
    .init(init_age)
    .init(init_lifetime);
    if !streak {
        effect = effect.init(init_angle).init(init_spin);
    }
    effect
        .update(accel)
        .update(drag)
        .render(orient)
        .render(ParticleTextureModifier::new(0))
        .render(ColorOverLifetimeModifier::new(color))
        .render(SizeOverLifetimeModifier {
            gradient: size,
            screen_space_size: false,
        })
}

fn engine_flame_effect() -> EffectAsset {
    let writer = ExprWriter::new();
    let init_pos = SetAttributeModifier::new(
        Attribute::POSITION,
        (writer.rand(VectorType::VEC3F) * writer.lit(0.12) - writer.lit(Vec3::splat(0.06))).expr(),
    );
    let jitter =
        writer.rand(VectorType::VEC3F) * writer.lit(FLAME_JITTER) - writer.lit(FLAME_JITTER * 0.5);
    let velocity = writer.lit(FLAME_VELOCITY) + jitter;
    let init_vel = SetAttributeModifier::new(Attribute::VELOCITY, velocity.expr());
    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0).expr());
    let init_lifetime = SetAttributeModifier::new(
        Attribute::LIFETIME,
        writer.lit(0.10).uniform(writer.lit(0.18)).expr(),
    );
    let (init_angle, init_spin, orient) = puff_rotation(&writer);

    let mut color = ParticleGradient::new();
    color.add_key(0.0, Vec4::new(4.0, 4.0, 7.0, 1.0));
    color.add_key(0.3, Vec4::new(5.0, 2.0, 0.5, 0.9));
    color.add_key(1.0, Vec4::new(1.0, 0.2, 0.05, 0.0));
    let mut size = ParticleGradient::new();
    size.add_key(0.0, Vec3::splat(0.32));
    size.add_key(1.0, Vec3::splat(0.08));

    let mut module = writer.finish();
    module.add_texture_slot("sprite", SlotDimension::D2);
    EffectAsset::new(512, SpawnerSettings::rate(220.0.into()), module)
        .with_name("engine_flame")
        .with_simulation_space(ENGINE_FLAME_SPACE)
        .with_alpha_mode(FxAlpha::Add)
        .init(init_pos)
        .init(init_vel)
        .init(init_age)
        .init(init_lifetime)
        .init(init_angle)
        .init(init_spin)
        .render(orient)
        .render(ParticleTextureModifier::new(0))
        .render(ColorOverLifetimeModifier::new(color))
        .render(SizeOverLifetimeModifier {
            gradient: size,
            screen_space_size: false,
        })
}

fn missile_exhaust_effect() -> EffectAsset {
    let writer = ExprWriter::new();
    let init_pos = SetAttributeModifier::new(
        Attribute::POSITION,
        (writer.rand(VectorType::VEC3F) * writer.lit(0.06) - writer.lit(Vec3::splat(0.03))).expr(),
    );
    let jitter = writer.rand(VectorType::VEC3F) * writer.lit(MISSILE_EXHAUST_JITTER)
        - writer.lit(MISSILE_EXHAUST_JITTER * 0.5);
    let init_vel = SetAttributeModifier::new(
        Attribute::VELOCITY,
        (writer.lit(MISSILE_EXHAUST_VELOCITY) + jitter).expr(),
    );
    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0).expr());
    let init_lifetime = SetAttributeModifier::new(
        Attribute::LIFETIME,
        writer.lit(0.06).uniform(writer.lit(0.12)).expr(),
    );
    let (init_angle, init_spin, orient) = puff_rotation(&writer);

    let mut color = ParticleGradient::new();
    color.add_key(0.0, Vec4::new(9.0, 7.0, 4.0, 1.0));
    color.add_key(0.4, Vec4::new(7.0, 2.4, 0.5, 0.8));
    color.add_key(1.0, Vec4::new(1.0, 0.2, 0.05, 0.0));
    let mut size = ParticleGradient::new();
    size.add_key(0.0, Vec3::splat(0.3));
    size.add_key(1.0, Vec3::splat(0.08));

    let mut module = writer.finish();
    module.add_texture_slot("sprite", SlotDimension::D2);
    EffectAsset::new(256, SpawnerSettings::rate(140.0.into()), module)
        .with_name("missile_exhaust")
        .with_simulation_space(MISSILE_EXHAUST_SPACE)
        .with_alpha_mode(FxAlpha::Add)
        .init(init_pos)
        .init(init_vel)
        .init(init_age)
        .init(init_lifetime)
        .init(init_angle)
        .init(init_spin)
        .render(orient)
        .render(ParticleTextureModifier::new(0))
        .render(ColorOverLifetimeModifier::new(color))
        .render(SizeOverLifetimeModifier {
            gradient: size,
            screen_space_size: false,
        })
}

fn missile_trail_effect() -> EffectAsset {
    let writer = ExprWriter::new();
    let init_pos = SetAttributeModifier::new(
        Attribute::POSITION,
        (writer.rand(VectorType::VEC3F) * writer.lit(0.08) - writer.lit(Vec3::splat(0.04))).expr(),
    );
    let drift = writer.rand(VectorType::VEC3F) * writer.lit(0.5) - writer.lit(Vec3::splat(0.25));
    let init_vel = SetAttributeModifier::new(
        Attribute::VELOCITY,
        (drift + writer.lit(Vec3::new(0.0, 0.35, 0.0))).expr(),
    );
    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0).expr());
    let init_lifetime = SetAttributeModifier::new(
        Attribute::LIFETIME,
        writer.lit(0.6).uniform(writer.lit(1.0)).expr(),
    );
    let (init_angle, init_spin, orient) = puff_rotation(&writer);

    let mut color = ParticleGradient::new();
    color.add_key(0.0, Vec4::new(0.75, 0.72, 0.70, 0.0));
    color.add_key(0.1, Vec4::new(0.70, 0.68, 0.66, 0.5));
    color.add_key(1.0, Vec4::new(0.60, 0.58, 0.56, 0.0));
    let mut size = ParticleGradient::new();
    size.add_key(0.0, Vec3::splat(0.22));
    size.add_key(1.0, Vec3::splat(0.75));

    let mut module = writer.finish();
    module.add_texture_slot("sprite", SlotDimension::D2);
    EffectAsset::new(512, SpawnerSettings::rate(70.0.into()), module)
        .with_name("missile_trail")
        .with_simulation_space(MISSILE_TRAIL_SPACE)
        .init(init_pos)
        .init(init_vel)
        .init(init_age)
        .init(init_lifetime)
        .init(init_angle)
        .init(init_spin)
        .render(orient)
        .render(ParticleTextureModifier::new(0))
        .render(ColorOverLifetimeModifier::new(color))
        .render(SizeOverLifetimeModifier {
            gradient: size,
            screen_space_size: false,
        })
}

fn sandstorm_effect(emitter: SandstormEmitter) -> EffectAsset {
    let writer = ExprWriter::new();
    let extent = emitter.max - emitter.min;
    let init_pos = SetAttributeModifier::new(
        Attribute::POSITION,
        (writer.lit(emitter.min) + writer.rand(VectorType::VEC3F) * writer.lit(extent)).expr(),
    );
    let jitter = (writer.rand(VectorType::VEC3F) * writer.lit(2.0) - writer.lit(Vec3::ONE))
        * writer.lit(emitter.spread);
    let init_vel = SetAttributeModifier::new(
        Attribute::VELOCITY,
        (writer.lit(emitter.velocity) + jitter).expr(),
    );
    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0).expr());
    let init_lifetime =
        SetAttributeModifier::new(Attribute::LIFETIME, writer.lit(emitter.lifetime).expr());

    let mut color = ParticleGradient::new();
    // Warm, sun-lit dust above 1.0 so it reads orange through the tonemapper
    // instead of grey; long thin streaks along the wind.
    color.add_key(0.0, Vec4::new(1.6, 0.95, 0.45, 0.0));
    color.add_key(0.15, Vec4::new(1.6, 0.95, 0.45, 0.35));
    color.add_key(0.85, Vec4::new(1.4, 0.85, 0.40, 0.35));
    color.add_key(1.0, Vec4::new(1.4, 0.85, 0.40, 0.0));
    let mut size = ParticleGradient::new();
    size.add_key(0.0, Vec3::new(0.6, 0.05, 0.05));
    size.add_key(1.0, Vec3::new(0.6, 0.05, 0.05));

    let mut module = writer.finish();
    module.add_texture_slot("sprite", SlotDimension::D2);
    EffectAsset::new(16_384, SpawnerSettings::rate(2_400.0.into()), module)
        .with_name("sandstorm")
        .with_simulation_space(SimulationSpace::Global)
        .init(init_pos)
        .init(init_vel)
        .init(init_age)
        .init(init_lifetime)
        .render(ParticleTextureModifier::new(0))
        .render(ColorOverLifetimeModifier::new(color))
        .render(SizeOverLifetimeModifier {
            gradient: size,
            screen_space_size: false,
        })
}

/// Builds the effect assets, sprites and shared meshes when the stores exist.
fn setup_vfx(
    mut commands: Commands,
    mut vfx: ResMut<VfxAssets>,
    effects: Option<ResMut<Assets<EffectAsset>>>,
    images: Option<ResMut<Assets<Image>>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    if let Some(mut meshes) = meshes {
        vfx.ring_mesh = Some(meshes.add(Torus {
            minor_radius: 0.035,
            major_radius: 1.0,
        }));
        vfx.flash_mesh = Some(meshes.add(Sphere::new(1.0)));
    }
    if let Some(mut materials) = materials {
        vfx.flash_material = Some(materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 1.0, 1.0, 0.55),
            emissive: LinearRgba::rgb(6.0, 6.0, 6.0),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            fog_enabled: false,
            ..default()
        }));
    }

    let (Some(mut effects), Some(mut images)) = (effects, images) else {
        return;
    };
    let fire_puff = images.add(sprite_image(puff_pixels(SPRITE_SIZE, 7)));
    let smoke_puff = images.add(sprite_image(puff_pixels(SPRITE_SIZE, 21)));
    let spark = images.add(sprite_image(spark_pixels(SPRITE_SIZE)));
    // Glowing (HDR) puffs and dark puffs use different noise, so fire and smoke
    // never share a silhouette.
    let mut fx = |burst: Burst| {
        let image = match (burst.sprite, burst.additive) {
            (ParticleSprite::Spark, _) => &spark,
            (ParticleSprite::Puff, _) if burst.colors[0].1.x > 1.0 => &fire_puff,
            (ParticleSprite::Puff, _) => &smoke_puff,
        };
        Some(Fx {
            image: image.clone(),
            effect: effects.add(burst_effect(&burst)),
        })
    };
    vfx.graze_spark = fx(graze_spark_burst());
    vfx.fire_small = fx(fire_burst(false));
    vfx.fire_large = fx(fire_burst(true));
    vfx.flash_small = fx(flash_burst(false));
    vfx.flash_large = fx(flash_burst(true));
    vfx.smoke_small = fx(smoke_burst(false));
    vfx.smoke_large = fx(smoke_burst(true));
    vfx.sparks_small = fx(spark_burst(false));
    vfx.sparks_large = fx(spark_burst(true));
    vfx.sand_splash = fx(sand_splash_burst());
    vfx.engine_flame = Some(Fx {
        effect: effects.add(engine_flame_effect()),
        image: fire_puff.clone(),
    });
    vfx.missile_exhaust = Some(Fx {
        effect: effects.add(missile_exhaust_effect()),
        image: fire_puff.clone(),
    });
    vfx.missile_trail = Some(Fx {
        effect: effects.add(missile_trail_effect()),
        image: smoke_puff.clone(),
    });
    let sandstorm = effects.add(sandstorm_effect(sandstorm_emitter()));
    vfx.sandstorm = Some(Fx {
        effect: sandstorm.clone(),
        image: spark.clone(),
    });

    commands.spawn((
        Name::new("sandstorm_particles"),
        SandstormParticles,
        ParticleEffect::new(sandstorm),
        EffectMaterial {
            images: vec![spark],
        },
        Transform::IDENTITY,
    ));
}

/// Spawns a one-shot effect; `depth` pushes it back (negative) or forward so
/// smoke sorts behind fire.
fn spawn_burst(commands: &mut Commands, fx: &Option<Fx>, pos: Vec2, depth: f32, secs: f32) {
    if let Some(fx) = fx {
        commands.spawn((
            ParticleEffect::new(fx.effect.clone()),
            EffectMaterial {
                images: vec![fx.image.clone()],
            },
            Transform::from_translation(pos.extend(0.2 + depth)),
            VfxLifetime(secs),
        ));
    }
}

/// Spawns every layer of an explosion at `pos`.
pub(crate) fn spawn_explosion(commands: &mut Commands, vfx: &VfxAssets, pos: Vec2, large: bool) {
    for layer in explosion_layers(large) {
        let (fx, depth, secs) = match (layer, large) {
            (Layer::Smoke, false) => (&vfx.smoke_small, -0.3, 2.1),
            (Layer::Smoke, true) => (&vfx.smoke_large, -0.3, 3.0),
            (Layer::Fire, false) => (&vfx.fire_small, 0.0, 1.1),
            (Layer::Fire, true) => (&vfx.fire_large, 0.0, 1.5),
            (Layer::Sparks, false) => (&vfx.sparks_small, 0.1, 0.9),
            (Layer::Sparks, true) => (&vfx.sparks_large, 0.1, 1.1),
            (Layer::Flash, false) => (&vfx.flash_small, 0.2, 0.3),
            (Layer::Flash, true) => (&vfx.flash_large, 0.2, 0.3),
        };
        spawn_burst(commands, fx, pos, depth, secs);
    }
}

pub(crate) fn spawn_sand_splash(commands: &mut Commands, vfx: &VfxAssets, pos: Vec2) {
    spawn_burst(commands, &vfx.sand_splash, pos, 0.0, 1.2);
}

fn near_ground(terrain: Option<&TerrainProfile>, clock: Option<&LevelClock>, pos: Vec2) -> bool {
    let (Some(terrain), Some(clock)) = (terrain, clock) else {
        return false;
    };
    pos.y - terrain.ground_y(clock.distance + pos.x) < SAND_SPLASH_HEIGHT
}

/// Spawns particle bursts and shockwaves for this frame's gameplay messages.
fn spawn_event_effects(
    mut commands: Commands,
    vfx: Res<VfxAssets>,
    time: Res<Time>,
    terrain: Option<Res<TerrainProfile>>,
    clock: Option<Res<LevelClock>>,
    players: Query<&PlanePos, With<Player>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut grazes: MessageReader<GrazeEvent>,
    mut parries: MessageReader<ParryFired>,
    mut kills: MessageReader<EnemyKilled>,
    mut hits: MessageReader<PlayerHit>,
    mut rescued: MessageReader<WingmanRescued>,
    mut lost: MessageReader<WingmanLost>,
    mut shake: ResMut<ScreenShake>,
    mut last_spark: Local<f32>,
) {
    let terrain = terrain.as_deref();
    let clock = clock.as_deref();
    let now = time.elapsed_secs();

    for graze in grazes.read() {
        if now - *last_spark >= GRAZE_SPARK_INTERVAL || now < *last_spark {
            *last_spark = now;
            spawn_burst(&mut commands, &vfx.graze_spark, graze.pos, 0.0, 0.4);
        }
    }

    for parry in parries.read() {
        let material = materials.as_mut().map(|materials| {
            materials.add(StandardMaterial {
                base_color: Color::srgba(0.7, 0.95, 1.0, 1.0),
                emissive: LinearRgba::rgb(4.0, 9.0, 12.0),
                unlit: true,
                alpha_mode: AlphaMode::Add,
                fog_enabled: false,
                ..default()
            })
        });
        let mut ring = commands.spawn((
            Shockwave {
                age: 0.0,
                material: material.clone(),
            },
            Transform::from_translation(parry.pos.extend(0.05))
                .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
                .with_scale(Vec3::splat(1e-3)),
        ));
        if let (Some(mesh), Some(material)) = (vfx.ring_mesh.clone(), material) {
            ring.insert((Mesh3d(mesh), MeshMaterial3d(material)));
        }
    }

    for kill in kills.read() {
        let large = kill.radius >= LARGE_EXPLOSION_RADIUS;
        spawn_explosion(&mut commands, &vfx, kill.pos, large);
        if large {
            shake.trigger(LARGE_KILL_SHAKE_SECS, LARGE_KILL_SHAKE_AMPLITUDE);
        }
        if near_ground(terrain, clock, kill.pos) {
            spawn_sand_splash(&mut commands, &vfx, kill.pos);
        }
    }

    for hit in hits.read() {
        spawn_burst(&mut commands, &vfx.fire_small, hit.pos, 0.0, 1.1);
        spawn_burst(&mut commands, &vfx.sparks_small, hit.pos, 0.1, 0.9);
        if near_ground(terrain, clock, hit.pos) {
            spawn_sand_splash(&mut commands, &vfx, hit.pos);
        }
    }

    for _ in rescued.read() {
        if let Some(player) = players.iter().next() {
            spawn_burst(&mut commands, &vfx.graze_spark, player.curr, 0.0, 0.4);
        }
    }

    for wingman in lost.read() {
        spawn_explosion(&mut commands, &vfx, wingman.pos, false);
    }
}

/// Starts a short shake when the player is hit.
fn shake_on_player_hit(mut hits: MessageReader<PlayerHit>, mut shake: ResMut<ScreenShake>) {
    if hits.read().count() > 0 {
        shake.trigger(PLAYER_HIT_SHAKE_SECS, MAX_SHAKE_AMPLITUDE);
    }
}

fn tick_shake(time: Res<Time>, mut shake: ResMut<ScreenShake>) {
    shake.tick(time.delta_secs());
}

/// Puts a white flash on each damaged entity that still exists.
fn flash_on_damage(
    mut commands: Commands,
    vfx: Res<VfxAssets>,
    mut damaged: MessageReader<Damaged>,
    targets: Query<Option<&Collider>, With<Transform>>,
    mut flashes: Query<(&mut HitFlash, &ChildOf)>,
) {
    for damage in damaged.read() {
        let Ok(collider) = targets.get(damage.entity) else {
            continue;
        };
        if let Some((mut flash, _)) = flashes
            .iter_mut()
            .find(|(_, parent)| parent.parent() == damage.entity)
        {
            flash.remaining = HIT_FLASH_SECS;
            continue;
        }
        let radius = collider.map_or(0.6, |collider| collider.radius * 1.15);
        // Visibility must propagate from the parent, which may not have it yet.
        commands
            .entity(damage.entity)
            .insert_if_new(Visibility::default());
        let mut flash = commands.spawn((
            HitFlash {
                remaining: HIT_FLASH_SECS,
            },
            Transform::from_scale(Vec3::splat(radius)),
            ChildOf(damage.entity),
        ));
        if let (Some(mesh), Some(material)) = (vfx.flash_mesh.clone(), vfx.flash_material.clone()) {
            flash.insert((Mesh3d(mesh), MeshMaterial3d(material)));
        }
    }
}

fn tick_hit_flashes(
    mut commands: Commands,
    time: Res<Time>,
    mut flashes: Query<(Entity, &mut HitFlash)>,
) {
    for (entity, mut flash) in &mut flashes {
        flash.remaining -= time.delta_secs();
        if flash.remaining <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

fn tick_shockwaves(
    mut commands: Commands,
    time: Res<Time>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut rings: Query<(Entity, &mut Shockwave, &mut Transform)>,
) {
    for (entity, mut ring, mut transform) in &mut rings {
        ring.age += time.delta_secs();
        if ring.age >= SHOCKWAVE_SECS {
            if let (Some(materials), Some(handle)) = (materials.as_mut(), ring.material.as_ref()) {
                materials.remove(handle);
            }
            commands.entity(entity).despawn();
            continue;
        }
        transform.scale = Vec3::splat(shockwave_radius(ring.age).max(1e-3));
        if let (Some(materials), Some(handle)) = (materials.as_mut(), ring.material.as_ref())
            && let Some(mut material) = materials.get_mut(handle)
        {
            let fade = 1.0 - ring.age / SHOCKWAVE_SECS;
            material.emissive = LinearRgba::rgb(4.0, 9.0, 12.0) * fade;
            material.base_color = Color::srgba(0.7 * fade, 0.95 * fade, fade, fade);
        }
    }
}

fn tick_lifetimes(
    mut commands: Commands,
    time: Res<Time>,
    mut effects: Query<(Entity, &mut VfxLifetime)>,
) {
    for (entity, mut lifetime) in &mut effects {
        lifetime.0 -= time.delta_secs();
        if lifetime.0 <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

/// Gives every new player ship and wingman an engine flame.
fn attach_engine_flames(
    mut commands: Commands,
    vfx: Res<VfxAssets>,
    ships: Query<(Entity, Has<Wingman>), Or<(Added<Player>, Added<Wingman>)>>,
) {
    let Some(flame) = vfx.engine_flame.as_ref() else {
        return;
    };
    for (ship, is_wingman) in &ships {
        commands.entity(ship).insert_if_new(Visibility::default());
        commands.spawn((
            EngineFlame,
            ParticleEffect::new(flame.effect.clone()),
            EffectMaterial {
                images: vec![flame.image.clone()],
            },
            engine_mount(is_wingman),
            ChildOf(ship),
        ));
    }
}

/// Gives every new missile a nozzle flame and a smoke trail.
fn attach_missile_trails(
    mut commands: Commands,
    vfx: Res<VfxAssets>,
    missiles: Query<(Entity, &BulletVisual, &Collider), Added<BulletVisual>>,
) {
    for (missile, visual, collider) in &missiles {
        if visual.0 != BulletKind::Missile {
            continue;
        }
        for fx in [&vfx.missile_exhaust, &vfx.missile_trail].into_iter().flatten() {
            commands.spawn((
                MissileTrail,
                ParticleEffect::new(fx.effect.clone()),
                EffectMaterial {
                    images: vec![fx.image.clone()],
                },
                missile_trail_mount(collider.radius),
                ChildOf(missile),
            ));
        }
    }
}

/// Emits sandstorm dust only while the current lighting is a sandstorm.
fn toggle_sandstorm(
    lighting: Res<SceneLighting>,
    mut spawners: Query<&mut EffectSpawner, With<SandstormParticles>>,
) {
    let active = lighting.current().sandstorm;
    for mut spawner in &mut spawners {
        if spawner.active != active {
            spawner.active = active;
        }
    }
}

/// Particles, shockwave, screen shake and hit flash.
pub struct VfxPlugin;

impl Plugin for VfxPlugin {
    fn build(&self, app: &mut App) {
        if app.get_sub_app(bevy::render::RenderApp).is_some()
            && !app.is_plugin_added::<HanabiPlugin>()
        {
            app.add_plugins(HanabiPlugin);
        }

        app.init_resource::<VfxAssets>()
            .init_resource::<ScreenShake>()
            .init_resource::<SceneLighting>()
            .add_message::<GrazeEvent>()
            .add_message::<ParryFired>()
            .add_message::<EnemyKilled>()
            .add_message::<PlayerHit>()
            .add_message::<WingmanRescued>()
            .add_message::<WingmanLost>()
            .add_message::<Damaged>()
            .add_systems(Startup, setup_vfx)
            .add_systems(
                Update,
                (
                    spawn_event_effects,
                    (shake_on_player_hit, tick_shake).chain(),
                    (tick_hit_flashes, flash_on_damage).chain(),
                    tick_shockwaves,
                    tick_lifetimes,
                    attach_engine_flames,
                    attach_missile_trails,
                    toggle_sandstorm,
                ),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sandstorm_particles_behind_plane() {
        let emitter = sandstorm_emitter();
        // The spawn box itself is behind the plane...
        assert!(emitter.max.z < -1.0, "spawn volume max z = {}", emitter.max.z);
        // ...and no particle drifts forward into it during its lifetime.
        let drift = (emitter.velocity.z + emitter.spread.z.abs()).max(0.0) * emitter.lifetime;
        assert!(emitter.max.z + drift < -1.0);
    }

    #[test]
    fn engine_flame_always_points_backwards() {
        // Simulated in the ship's own space, so steering backwards can never
        // make the flame overtake the ship.
        assert_eq!(ENGINE_FLAME_SPACE, SimulationSpace::Local);
        let (min, max) = engine_flame_velocity_bounds();
        assert!(max.x < 0.0, "flame particles must always move backwards, max.x = {}", max.x);
        assert!(min.x <= max.x);
    }

    #[test]
    fn wingman_flame_matches_scaled_hull() {
        use crate::mechanics::wingmen::WINGMAN_MODEL_SCALE;
        let player = engine_mount(false);
        let wingman = engine_mount(true);
        assert!((wingman.translation - player.translation * WINGMAN_MODEL_SCALE).length() < 1e-6);
        assert!((wingman.scale - player.scale * WINGMAN_MODEL_SCALE).length() < 1e-6);
    }

    #[test]
    fn explosions_scale_with_size() {
        let small = explosion_radius(false);
        let large = explosion_radius(true);
        // Enemy hulls are ~0.5-1.2 units; the fireball must dwarf them.
        assert!(small >= 2.5, "small explosions must read clearly, reach {small}");
        assert!(large >= 1.8 * small, "large {large} vs small {small}");
    }

    #[test]
    fn fire_is_glowing_billowy_puffs_that_expand() {
        for large in [false, true] {
            let fire = fire_burst(large);
            assert_eq!(fire.sprite, ParticleSprite::Puff);
            assert!(fire.colors[0].1.x > 1.0, "fire glows (HDR colour)");
            assert!(!fire.additive, "blended, so fire stays orange over the bright sky");
            assert!(fire.size_end > 1.0, "fireball expands, end {}", fire.size_end);
        }
    }

    #[test]
    fn smoke_is_blended_puffs_that_billow_out() {
        let smoke = smoke_burst(true);
        assert_eq!(smoke.sprite, ParticleSprite::Puff);
        assert!(!smoke.additive, "smoke darkens what is behind it");
        assert!(smoke.size_end >= 1.8, "smoke billows, end {}", smoke.size_end);
        assert!(smoke.lifetime.1 > fire_burst(true).lifetime.1, "smoke outlives fire");
    }

    #[test]
    fn sparks_are_streaks_along_their_velocity() {
        for large in [false, true] {
            let sparks = spark_burst(large);
            assert_eq!(sparks.sprite, ParticleSprite::Spark);
            assert!(sparks.additive);
            assert!(sparks.stretch >= 4.0, "streak length ratio {}", sparks.stretch);
            assert!(sparks.gravity < 0.0, "sparks fall");
            assert!(sparks.speed.1 > fire_burst(large).speed.1, "sparks outrun the fire");
        }
    }

    #[test]
    fn every_explosion_has_fire_smoke_and_sparks() {
        for large in [false, true] {
            let layers = explosion_layers(large);
            for layer in [Layer::Flash, Layer::Fire, Layer::Smoke, Layer::Sparks] {
                assert!(layers.contains(&layer), "large={large} missing {layer:?}");
            }
        }
    }

    #[test]
    fn missile_exhaust_points_backwards_and_smoke_stays_behind() {
        // The exhaust rides with the missile; the smoke is left in the world.
        assert_eq!(MISSILE_EXHAUST_SPACE, SimulationSpace::Local);
        let fastest_forward = MISSILE_EXHAUST_VELOCITY.x + MISSILE_EXHAUST_JITTER.x * 0.5;
        assert!(fastest_forward < 0.0, "exhaust max x velocity {fastest_forward}");
        assert_eq!(MISSILE_TRAIL_SPACE, SimulationSpace::Global);
    }

    #[test]
    fn missile_trail_mount_cancels_the_bullet_scale() {
        // Bullets are scaled by their radius; the trail is designed in world
        // units, so its mount undoes that scale and sits at the nozzle.
        let radius = 0.2;
        let mount = missile_trail_mount(radius);
        assert!((mount.scale * radius - Vec3::ONE).length() < 1e-5);
        assert!(mount.translation.x < -1.5, "at the tail, x = {}", mount.translation.x);
    }

    #[test]
    fn shockwave_grows_to_parry_radius() {
        assert_eq!(shockwave_radius(0.0), 0.0);
        assert!((shockwave_radius(SHOCKWAVE_SECS) - PARRY_RADIUS).abs() < 1e-5);
        assert!(shockwave_radius(SHOCKWAVE_SECS * 0.5) > 0.0);
        assert!(shockwave_radius(SHOCKWAVE_SECS * 0.5) < PARRY_RADIUS);
        assert!((shockwave_radius(SHOCKWAVE_SECS * 2.0) - PARRY_RADIUS).abs() < 1e-5);
    }

    #[test]
    fn screen_shake_is_bounded_and_decays() {
        let mut shake = ScreenShake::default();
        shake.trigger(0.25, 10.0);
        let mut max_offset = 0.0_f32;
        let mut t = 0.0;
        while t < 0.25 {
            max_offset = max_offset.max(shake.offset(t).length());
            shake.tick(1.0 / 120.0);
            t += 1.0 / 120.0;
        }
        assert!(max_offset > 0.0, "shake should move the camera");
        assert!(max_offset <= MAX_SHAKE_AMPLITUDE + 1e-5, "offset {max_offset}");
        shake.tick(0.1);
        assert_eq!(shake.offset(t), Vec2::ZERO);
    }

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, VfxPlugin));
        app
    }

    #[test]
    fn player_hit_starts_short_shake() {
        let mut app = test_app();
        app.world_mut()
            .resource_mut::<Messages<PlayerHit>>()
            .write(PlayerHit { pos: Vec2::ZERO });
        app.update();
        let shake = app.world().resource::<ScreenShake>();
        assert!((shake.duration - PLAYER_HIT_SHAKE_SECS).abs() < 1e-6);
        assert!(shake.remaining > 0.0);
    }

    #[test]
    fn damaged_enemy_gets_white_flash() {
        let mut app = test_app();
        let enemy = app.world_mut().spawn(Transform::default()).id();
        app.world_mut()
            .resource_mut::<Messages<Damaged>>()
            .write(Damaged { entity: enemy, amount: 1 });
        app.update();
        let flashes: Vec<_> = app
            .world_mut()
            .query::<(&HitFlash, &ChildOf)>()
            .iter(app.world())
            .map(|(_, parent)| parent.parent())
            .collect();
        assert_eq!(flashes, vec![enemy]);
    }

    #[test]
    fn damaged_despawned_entity_is_ignored() {
        let mut app = test_app();
        let gone = app.world_mut().spawn(Transform::default()).id();
        app.world_mut().despawn(gone);
        app.world_mut()
            .resource_mut::<Messages<Damaged>>()
            .write(Damaged { entity: gone, amount: 1 });
        app.update();
        let count = app.world_mut().query::<&HitFlash>().iter(app.world()).count();
        assert_eq!(count, 0);
    }
}
