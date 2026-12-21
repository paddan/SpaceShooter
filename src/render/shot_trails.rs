//! Glowing tails that player shots leave in the world, so their paths show:
//! SOLAR FLARE's braid reads as a twisted rope of flame.

use bevy::prelude::*;
use bevy_hanabi::prelude::*;

use super::projectiles::ShotStyle;
use super::vfx::{Fx, VfxAssets, setup_vfx};
use crate::combat::hits::{Overdriven, ShotLook};

/// The firefly light dims to this share of its full glow and back.
pub const FIREFLY_PULSE_LOW: f32 = 0.65;
/// Radians per second of the pulse.
const FIREFLY_PULSE_RATE: f32 = 11.;

/// How bright the shared firefly glow is at `t` seconds, as a share of its
/// full (never exceeded) glow.
pub fn firefly_pulse(t: f32) -> f32 {
    FIREFLY_PULSE_LOW + (1.0 - FIREFLY_PULSE_LOW) * (0.5 + 0.5 * (t * FIREFLY_PULSE_RATE).sin())
}

/// Pulses the one material every firefly shares.
fn pulse_fireflies(
    time: Res<Time>,
    assets: Option<Res<crate::combat::BulletAssets>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(assets), Some(mut materials)) = (assets, materials) else {
        return;
    };
    let handle = &assets.style(ShotStyle::Firefly).core_material;
    let Some(mut material) = materials.get_mut(handle) else {
        return;
    };
    let full = ShotStyle::Firefly.core_material().base_color.to_linear();
    let k = firefly_pulse(time.elapsed_secs());
    let lit = LinearRgba::new(full.red * k, full.green * k, full.blue * k, full.alpha);
    material.base_color = Color::LinearRgba(lit);
    material.emissive = lit;
}

/// Which tail a shot leaves.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShotTrail {
    /// A tapering ember glow.
    Glow,
    /// Overdrive: longer and warmer, still dimmer than any enemy core.
    Hot,
    /// A rail's long, thin afterimage.
    Streak,
    /// A seeker's warm exhaust, the enemy missiles' own trail.
    Exhaust,
}

impl ShotTrail {
    /// Seconds a tail particle lives, which sets the tail's length.
    fn life(self) -> f32 {
        match self {
            Self::Glow => 0.16,
            Self::Hot => 0.28,
            Self::Streak => 0.09,
            Self::Exhaust => 0.3,
        }
    }

    /// The tail's brightest colour (HDR, before alpha).
    fn color(self) -> Vec4 {
        match self {
            Self::Glow => Vec4::new(2.2, 1.0, 0.18, 0.55),
            Self::Hot => Vec4::new(2.8, 1.5, 0.3, 0.65),
            Self::Streak => Vec4::new(0.5, 2.2, 2.0, 0.5),
            Self::Exhaust => Vec4::new(2.0, 1.0, 0.3, 0.5),
        }
    }

    /// Starting size of a tail particle.
    fn size(self) -> f32 {
        match self {
            Self::Glow | Self::Hot => 0.2,
            Self::Streak => 0.09,
            Self::Exhaust => 0.15,
        }
    }
}

fn trail_effect(trail: ShotTrail) -> EffectAsset {
    let writer = ExprWriter::new();
    let init_pos = SetAttributeModifier::new(Attribute::POSITION, writer.lit(Vec3::ZERO).expr());
    let init_vel = SetAttributeModifier::new(Attribute::VELOCITY, writer.lit(Vec3::ZERO).expr());
    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0).expr());
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, writer.lit(trail.life()).expr());
    let c = trail.color();
    let mut colors = bevy_hanabi::Gradient::new();
    colors.add_key(0.0, c);
    colors.add_key(1.0, Vec4::new(c.x * 0.4, c.y * 0.2, c.z * 0.1, 0.0));
    let mut size = bevy_hanabi::Gradient::new();
    size.add_key(0.0, Vec3::splat(trail.size()).with_z(1.0));
    size.add_key(1.0, Vec3::new(0.03, 0.03, 1.0));
    let mut module = writer.finish();
    module.add_texture_slot("sprite", SlotDimension::D2);
    let capacity = (trail.life() * 240.0).ceil() as u32 + 8;
    EffectAsset::new(capacity, SpawnerSettings::rate(200.0.into()), module)
        .with_name("shot_trail")
        .with_simulation_space(SimulationSpace::Global)
        .with_alpha_mode(bevy_hanabi::AlphaMode::Add)
        .init(init_pos)
        .init(init_vel)
        .init(init_age)
        .init(init_lifetime)
        .render(ParticleTextureModifier::new(0))
        .render(ColorOverLifetimeModifier::new(colors))
        .render(SizeOverLifetimeModifier { gradient: size, screen_space_size: false })
}

#[derive(Resource, Debug, Default)]
struct TrailAssets {
    glow: Option<Fx>,
    hot: Option<Fx>,
    streak: Option<Fx>,
}

fn setup_trails(vfx: Res<VfxAssets>, mut assets: ResMut<TrailAssets>, effects: Option<ResMut<Assets<EffectAsset>>>) {
    let (Some(mut effects), Some(image)) = (effects, vfx.spark_sprite.clone()) else {
        return;
    };
    assets.glow = Some(Fx { effect: effects.add(trail_effect(ShotTrail::Glow)), image: image.clone() });
    assets.hot = Some(Fx { effect: effects.add(trail_effect(ShotTrail::Hot)), image: image.clone() });
    assets.streak = Some(Fx { effect: effects.add(trail_effect(ShotTrail::Streak)), image });
}

/// Gives each new flame plume its tail.
fn attach_trails(
    mut commands: Commands,
    assets: Res<TrailAssets>,
    vfx: Res<VfxAssets>,
    shots: Query<(Entity, &ShotLook, &Transform, Has<Overdriven>), Added<ShotLook>>,
) {
    for (entity, look, transform, overdriven) in &shots {
        let trail = match look.0 {
            ShotStyle::Feather if overdriven => ShotTrail::Hot,
            ShotStyle::Feather => ShotTrail::Glow,
            ShotStyle::Rail => ShotTrail::Streak,
            ShotStyle::Seeker => ShotTrail::Exhaust,
            _ => continue,
        };
        let mut tail = commands.spawn((
            trail,
            Transform::from_scale(transform.scale.recip()),
            Visibility::default(),
            ChildOf(entity),
        ));
        let fx = match trail {
            ShotTrail::Glow => assets.glow.as_ref(),
            ShotTrail::Hot => assets.hot.as_ref(),
            ShotTrail::Streak => assets.streak.as_ref(),
            ShotTrail::Exhaust => vfx.missile_trail.as_ref(),
        };
        if let Some(fx) = fx {
            tail.insert((ParticleEffect::new(fx.effect.clone()), EffectMaterial { images: vec![fx.image.clone()] }));
        }
    }
}

/// Draws shot tails.
pub struct ShotTrailsPlugin;

impl Plugin for ShotTrailsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TrailAssets>()
            .add_systems(Startup, setup_trails.after(setup_vfx))
            .add_systems(Update, (attach_trails, pulse_fireflies));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::testkit;
    use crate::fleet::Ship;

    fn trails(app: &mut App) -> Vec<ShotTrail> {
        let world = app.world_mut();
        world.query::<&ShotTrail>().iter(world).copied().collect()
    }

    #[test]
    fn flare_plumes_leave_a_glow_tail_that_runs_hotter_in_overdrive() {
        for (overdrive, expected) in [(false, ShotTrail::Glow), (true, ShotTrail::Hot)] {
            let mut app = testkit::app();
            testkit::fire_ship(&mut app, Ship::Phoenix, overdrive);
            app.update();
            assert_eq!(trails(&mut app), [expected, expected], "overdrive {overdrive}");
        }
    }

    #[test]
    fn other_shots_leave_no_flare_tail() {
        let mut app = testkit::app();
        testkit::fire_ship(&mut app, Ship::Manta, false);
        app.update();
        assert!(trails(&mut app).is_empty());
    }

    #[test]
    fn rails_leave_a_long_streak() {
        let mut app = testkit::app();
        testkit::fire_ship(&mut app, Ship::Peregrine, false);
        app.update();
        assert_eq!(trails(&mut app), [ShotTrail::Streak]);
    }

    #[test]
    fn firefly_light_pulses_but_never_brightens() {
        let samples: Vec<f32> = (0..200).map(|i| firefly_pulse(i as f32 * 0.01)).collect();
        assert!(samples.iter().all(|k| (FIREFLY_PULSE_LOW..=1.0).contains(k)));
        let (lo, hi) = samples.iter().fold((1.0f32, 0.0f32), |(lo, hi), k| (lo.min(*k), hi.max(*k)));
        assert!(hi - lo > 0.2, "{lo}..{hi}");
    }

    #[test]
    fn seekers_trail_exhaust() {
        let mut app = testkit::app();
        let mut shot = crate::combat::weapons::primary_shot(Vec2::ZERO);
        shot.damage = 1;
        let assets = app.world().resource::<crate::combat::BulletAssets>().clone();
        let mut commands = app.world_mut().commands();
        crate::combat::hits::spawn_styled_shot(&mut commands, &shot, &assets, ShotStyle::Seeker, default());
        app.world_mut().flush();
        app.update();
        assert_eq!(trails(&mut app), [ShotTrail::Exhaust]);
    }
}
