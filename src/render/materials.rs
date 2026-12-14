//! Shared materials for gameplay entities.
//!
//! Everything that can appear in the gameplay plane (`z = 0`) is built with
//! `fog_enabled: false`, so distance fog never dims a bullet, ship or pickup;
//! the scenery behind the plane keeps fog on. The constructors are pure and
//! independent of any asset server, which keeps them usable in tests and in
//! the lane 12b model work.

use bevy::prelude::*;

use crate::combat::BulletKind;
use crate::mechanics::powerups::PowerupKind;
use crate::mechanics::wingmen::WingmanKind;

/// Radius of the glowing hitbox dot shown while focus mode is held.
pub const HITBOX_DOT_RADIUS: f32 = 0.15;

/// The player ship placeholder (until lane 12b supplies the real model).
pub fn player_material() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgb(0.86, 0.88, 0.92),
        metallic: 0.55,
        perceptual_roughness: 0.3,
        emissive: LinearRgba::rgb(0.05, 0.12, 0.22),
        fog_enabled: false,
        ..default()
    }
}

/// The white, glowing focus-mode hitbox dot.
pub fn hitbox_material() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::WHITE,
        emissive: LinearRgba::rgb(14.0, 14.0, 14.0),
        unlit: true,
        fog_enabled: false,
        ..default()
    }
}

/// The enemy placeholder (until lane 12b supplies the real models).
pub fn enemy_material() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgb(0.55, 0.16, 0.12),
        emissive: LinearRgba::rgb(0.6, 0.08, 0.05),
        metallic: 0.6,
        perceptual_roughness: 0.4,
        fog_enabled: false,
        ..default()
    }
}

/// A pickup material per powerup kind.
pub fn powerup_material(kind: PowerupKind) -> StandardMaterial {
    let (base_color, emissive) = match kind {
        PowerupKind::Weapon => (Color::srgb(1.0, 0.82, 0.25), LinearRgba::rgb(8.0, 5.0, 0.6)),
        PowerupKind::Graze => (Color::srgb(0.16, 0.9, 1.0), LinearRgba::rgb(0.7, 6.5, 9.0)),
        PowerupKind::ExtraLife => (Color::srgb(0.35, 1.0, 0.45), LinearRgba::rgb(0.8, 7.0, 1.2)),
    };
    StandardMaterial {
        base_color,
        emissive,
        unlit: true,
        fog_enabled: false,
        ..default()
    }
}

/// A wingman material per wingman kind. Wingmen share the player silhouette
/// with their own colour (lane 12b scales a copy of the ship model).
pub fn wingman_material(kind: WingmanKind) -> StandardMaterial {
    let (base_color, emissive) = match kind {
        WingmanKind::Spread => (Color::srgb(0.35, 0.7, 1.0), LinearRgba::rgb(0.4, 2.4, 6.0)),
        WingmanKind::Missile => (Color::srgb(1.0, 0.6, 0.2), LinearRgba::rgb(6.0, 2.0, 0.2)),
    };
    StandardMaterial {
        base_color,
        emissive,
        metallic: 0.3,
        perceptual_roughness: 0.4,
        fog_enabled: false,
        ..default()
    }
}

/// A bullet material per kind.
///
/// Enemy kinds are unlit and strongly emissive so they read against both sand
/// and sky; the bullet's white core is added by the bullet mesh in lane 12b.
pub fn bullet_material(kind: BulletKind) -> StandardMaterial {
    match kind {
        BulletKind::Player => StandardMaterial {
            base_color: Color::srgb(1.0, 0.94, 0.78),
            emissive: LinearRgba::rgb(6.0, 4.5, 2.2),
            metallic: 0.0,
            perceptual_roughness: 0.3,
            fog_enabled: false,
            ..default()
        },
        BulletKind::Fork | BulletKind::Echo | BulletKind::Comet | BulletKind::Prism | BulletKind::Drill => {
            crate::render::projectiles::core_material(kind)
        }
        BulletKind::Orb => StandardMaterial {
            base_color: Color::srgb(1.0, 0.17, 0.84),
            emissive: LinearRgba::rgb(9.0, 0.5, 5.5),
            unlit: true,
            fog_enabled: false,
            ..default()
        },
        BulletKind::Dart => StandardMaterial {
            base_color: Color::srgb(0.16, 0.9, 1.0),
            emissive: LinearRgba::rgb(0.7, 6.5, 9.0),
            unlit: true,
            fog_enabled: false,
            ..default()
        },
        BulletKind::Missile => StandardMaterial {
            base_color: Color::srgb(0.72, 0.42, 1.0),
            emissive: LinearRgba::rgb(3.2, 0.9, 8.0),
            unlit: true,
            fog_enabled: false,
            ..default()
        },
        BulletKind::Shell => StandardMaterial {
            base_color: Color::srgb(0.55, 0.85, 1.0),
            emissive: LinearRgba::rgb(1.2, 5.0, 8.5),
            unlit: true,
            fog_enabled: false,
            ..default()
        },
    }
}

/// The shared gameplay material handles.
///
/// The default holds empty handles so headless tests can insert the resource
/// without asset plugins; [`setup_gameplay_materials`] fills it at startup.
#[derive(Resource, Debug, Clone, Default)]
pub struct GameplayMaterials {
    pub player: Handle<StandardMaterial>,
    pub hitbox: Handle<StandardMaterial>,
    pub graze_ring: Handle<StandardMaterial>,
    pub enemy: Handle<StandardMaterial>,
    pub powerup_weapon: Handle<StandardMaterial>,
    pub powerup_graze: Handle<StandardMaterial>,
    pub powerup_life: Handle<StandardMaterial>,
    pub wingman_spread: Handle<StandardMaterial>,
    pub wingman_missile: Handle<StandardMaterial>,
    pub bullet_player: Handle<StandardMaterial>,
    pub bullet_orb: Handle<StandardMaterial>,
    pub bullet_dart: Handle<StandardMaterial>,
    pub bullet_missile: Handle<StandardMaterial>,
    pub bullet_shell: Handle<StandardMaterial>,
}

impl GameplayMaterials {
    /// Creates and registers every gameplay material.
    pub fn new(materials: &mut Assets<StandardMaterial>) -> Self {
        Self {
            player: materials.add(player_material()),
            hitbox: materials.add(hitbox_material()),
            graze_ring: materials.add(StandardMaterial {
                base_color: Color::srgba(0.45, 0.92, 1.0, 0.66),
                emissive: LinearRgba::rgb(0.10, 0.35, 0.45),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                fog_enabled: false,
                ..default()
            }),
            enemy: materials.add(enemy_material()),
            powerup_weapon: materials.add(powerup_material(PowerupKind::Weapon)),
            powerup_graze: materials.add(powerup_material(PowerupKind::Graze)),
            powerup_life: materials.add(powerup_material(PowerupKind::ExtraLife)),
            wingman_spread: materials.add(wingman_material(WingmanKind::Spread)),
            wingman_missile: materials.add(wingman_material(WingmanKind::Missile)),
            bullet_player: materials.add(bullet_material(BulletKind::Player)),
            bullet_orb: materials.add(bullet_material(BulletKind::Orb)),
            bullet_dart: materials.add(bullet_material(BulletKind::Dart)),
            bullet_missile: materials.add(bullet_material(BulletKind::Missile)),
            bullet_shell: materials.add(bullet_material(BulletKind::Shell)),
        }
    }

    /// Every handle in this resource, for validation and lane 12b wiring.
    pub fn handles(&self) -> [Handle<StandardMaterial>; 14] {
        [
            self.player.clone(),
            self.hitbox.clone(),
            self.graze_ring.clone(),
            self.enemy.clone(),
            self.powerup_weapon.clone(),
            self.powerup_graze.clone(),
            self.powerup_life.clone(),
            self.wingman_spread.clone(),
            self.wingman_missile.clone(),
            self.bullet_player.clone(),
            self.bullet_orb.clone(),
            self.bullet_dart.clone(),
            self.bullet_missile.clone(),
            self.bullet_shell.clone(),
        ]
    }
}

/// Fills [`GameplayMaterials`] once `Assets<StandardMaterial>` exists.
pub fn setup_gameplay_materials(
    mut commands: Commands,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let Some(materials) = materials.as_mut() else {
        return;
    };
    commands.insert_resource(GameplayMaterials::new(materials));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gameplay_materials_ignore_fog() {
        let mut assets = Assets::<StandardMaterial>::default();
        let materials = GameplayMaterials::new(&mut assets);

        for (index, handle) in materials.handles().iter().enumerate() {
            let material = assets
                .get(handle)
                .unwrap_or_else(|| panic!("gameplay material {index} is missing"));
            assert!(
                !material.fog_enabled,
                "gameplay material {index} must not be affected by distance fog"
            );
        }
    }

    #[test]
    fn enemy_bullets_are_unlit_and_bright() {
        for kind in [
            BulletKind::Orb,
            BulletKind::Dart,
            BulletKind::Missile,
            BulletKind::Shell,
        ] {
            let material = bullet_material(kind);
            assert!(material.unlit, "{kind:?} must be unlit");
            let emissive = material.emissive;
            let peak = emissive.red.max(emissive.green).max(emissive.blue);
            assert!(peak >= 8.0, "{kind:?} emissive {peak} is too dim");
        }
    }
}
