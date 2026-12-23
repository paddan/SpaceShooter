//! Costumes for what the levels stage themselves: the bosses and the scenery
//! that moves with them.
//!
//! Those pieces keep their places, their timing and their hitboxes. In the
//! modern style each one is drawn as a machine built to the same measures,
//! and in the classic one it gets its own mesh back.

mod city;
mod desert;
mod heights;
mod maze;
mod savanna;
mod sea;

use std::collections::HashMap;
use std::f32::consts::TAU;

use bevy::prelude::*;

use super::Plating;
use super::landscape::Piece;
use super::motion::{Motion, Moving};
use super::surface::{Kit, Stuff};
use super::units::{BLACK, HOT, RED, SLATE, STEEL, around, body, fin, railgun, slit};
use crate::render::graphics::GraphicsSettings;

macro_rules! props {
    ($($prop:ident => $build:expr,)*) => {
        /// A machine that stands in for one classic piece.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub(crate) enum Prop { $($prop,)* }

        impl Prop {
            #[cfg(test)]
            const ALL: &[Prop] = &[$(Prop::$prop,)*];

            fn build(self) -> Piece {
                let mut piece = Piece::default();
                match self { $(Prop::$prop => $build(&mut piece),)* }
                piece
            }
        }
    };
}

props! {
    SunEaterHead => desert::head,
    SunEaterSegment => desert::segment,
    SunEaterArmour => desert::armour,
    Chorus => savanna::chorus,
    ChorusCrown => savanna::crown,
    ChorusGun => savanna::gun,
    HouseA => city::house_a,
    HouseB => city::house_b,
    HouseC => city::house_c,
    WindowsA => city::windows_a,
    WindowsB => city::windows_b,
    WindowsC => city::windows_c,
    Lift => city::lift,
    Jet => city::jet,
    Pad => city::pad,
    Skyline => city::skyline,
    Quay => city::quay,
    Carriage => city::carriage,
    Ring => city::ring,
    Spire => city::spire,
    ShellA => city::shell_a,
    ShellB => city::shell_b,
    ShellC => city::shell_c,
    Eye => city::eye,
    Cue => city::cue,
    CueArc => city::cue_arc,
    PulseHeart => city::heart,
    PulseBlade => city::blade,
    Rail => maze::rail,
    Divider => maze::divider,
    Vault => maze::vault,
    Fan => maze::fan,
    Compass => maze::compass,
    Cartographer => maze::core,
    CartographerJaw => maze::jaw,
    SerpentLink => sea::link,
    LeviathanShell => sea::leviathan_shell,
    LeviathanHeart => sea::leviathan_heart,
    LeviathanLimb => sea::limb,
    Surge => sea::surge,
    Warship => sea::warship,
    Beacon => sea::beacon,
    GardenA => sea::garden_a,
    GardenB => sea::garden_b,
    GardenC => sea::garden_c,
    DrownedA => sea::drowned_a,
    DrownedB => sea::drowned_b,
    DrownedC => sea::drowned_c,
    Bubbles => sea::bubbles,
    Shoal => sea::shoal,
    Archive => sea::archive,
    ArchivistPearl => sea::pearl,
    ArchivistLid => sea::lid,
    ArchivistReader => sea::reader,
    TrailMark => sea::mark,
    TrailEcho => sea::echo,
    PillarA => heights::pillar_a,
    PillarB => heights::pillar_b,
    Ember => heights::ember,
    ForgePress => heights::press,
    VentMark => heights::vent_mark,
    SmithHeart => heights::smith_heart,
    SmithHammer => heights::hammer,
    SmithJaw => heights::smith_jaw,
    Streak => heights::streak,
    ScrapA => heights::scrap_a,
    ScrapB => heights::scrap_b,
    ScrapC => heights::scrap_c,
    OrreryCore => heights::orrery_core,
    OrreryShutter => heights::shutter,
    TrackA => heights::track_a,
    TrackB => heights::track_b,
    TrackC => heights::track_c,
    OrreryCarriage => heights::carriage,
    Sight => heights::sight,
    WreckA => heights::wreck_a,
    WreckB => heights::wreck_b,
    MoonRock => heights::moon_rock,
    Crust => heights::crust,
    Silo => heights::silo,
    SiloGuns => heights::silo_guns,
    IrisBlade => heights::blade,
    IrisRim => heights::iris_rim,
    MoonCore => heights::moon_core,
    RailDriver => heights::driver,
    Shock => heights::shock,
}

/// What a classic piece is drawn as in the modern style; `None` hides it.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct Costume(pub Option<Prop>);

/// A piece that has been in costume, with what it takes to change back.
#[derive(Component)]
struct Worn {
    classic: Handle<Mesh>,
    frame: Entity,
}

type Parts = Vec<(Stuff, Handle<Mesh>, Vec3, Motion)>;

/// The costumes sewn so far. Most levels are never seen in one sitting, so
/// each is made the first time it is needed.
#[derive(Resource, Default)]
struct Wardrobe(HashMap<Prop, Parts>);

fn dress_up(
    mut c: Commands,
    settings: Res<GraphicsSettings>,
    kit: Res<Kit>,
    mut wardrobe: ResMut<Wardrobe>,
    mut meshes: ResMut<Assets<Mesh>>,
    pieces: Query<(Entity, &Costume, Option<&Mesh3d>, Option<&Worn>)>,
    fresh: Query<Entity, Added<Costume>>,
) {
    if !settings.is_changed() && fresh.is_empty() {
        return;
    }
    let modern = settings.style.is_modern();
    for (entity, costume, mesh, worn) in &pieces {
        match (modern, worn, mesh) {
            (true, Some(worn), Some(_)) => {
                c.entity(entity).remove::<Mesh3d>();
                c.entity(worn.frame).insert(Visibility::Inherited);
            }
            (true, None, Some(mesh)) => {
                let frame = c.spawn((Transform::default(), Visibility::Inherited, ChildOf(entity))).id();
                c.entity(entity).remove::<Mesh3d>().insert(Worn { classic: mesh.0.clone(), frame });
                let Some(prop) = costume.0 else {
                    continue;
                };
                let parts = wardrobe.0.entry(prop).or_insert_with(|| {
                    let parts = prop.build().parts.into_iter();
                    parts.map(|p| (p.stuff, meshes.add(p.hull.mesh()), p.pivot, p.motion)).collect()
                });
                for (stuff, mesh, pivot, motion) in parts {
                    let rest = Transform::from_translation(*pivot);
                    let mut part = c.spawn((rest, Visibility::Inherited, ChildOf(frame)));
                    let fights = *stuff == Stuff::Unit;
                    kit.dress(&mut part, *stuff, mesh.clone(), fights);
                    if fights {
                        part.insert(Plating { root: entity });
                    }
                    if *motion != Motion::Still {
                        part.insert(Moving { motion: *motion, rest, seed: entity.index_u32() as f32 * 0.73 });
                    }
                }
            }
            (false, Some(worn), None) => {
                c.entity(entity).insert(Mesh3d(worn.classic.clone()));
                c.entity(worn.frame).insert(Visibility::Hidden);
            }
            _ => {}
        }
    }
}

pub fn register(app: &mut App) {
    app.init_resource::<Wardrobe>().add_systems(Update, dress_up);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::graphics::VisualStyle;

    #[test]
    fn every_costume_is_sewn() {
        for &prop in Prop::ALL {
            let piece = prop.build();
            assert!(!piece.parts.is_empty(), "{prop:?}");
            assert!(piece.parts.iter().all(|part| !part.hull.is_empty()), "{prop:?}");
        }
    }

    #[test]
    fn a_piece_changes_clothes_and_back() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .init_asset::<crate::machines::surface::MachineMaterial>()
            .init_asset::<crate::machines::surface::Vapour>()
            .init_resource::<GraphicsSettings>()
            .init_resource::<Wardrobe>()
            .add_systems(Startup, crate::machines::surface::setup)
            .add_systems(Update, dress_up);
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(Rectangle::new(1., 1.));
        let (seen, hidden) = [Some(Prop::SunEaterHead), None]
            .map(|prop| app.world_mut().spawn((Costume(prop), Mesh3d(mesh.clone()), Visibility::Inherited)).id())
            .into();
        let mut wear = |style| {
            app.world_mut().resource_mut::<GraphicsSettings>().style = style;
            app.update();
            let world = app.world_mut();
            let own = [seen, hidden].map(|e| world.get::<Mesh3d>(e).is_some());
            let plates = world.query::<&Plating>().iter(world).filter(|plate| plate.root == seen).count();
            (own, plates)
        };
        let plates = Prop::SunEaterHead.build().parts.len();
        assert_eq!(wear(VisualStyle::Modern), ([false; 2], plates));
        assert_eq!(wear(VisualStyle::Classic), ([true; 2], plates));
        assert_eq!(wear(VisualStyle::Modern), ([false; 2], plates), "the costume is kept, not sewn again");
    }
}
