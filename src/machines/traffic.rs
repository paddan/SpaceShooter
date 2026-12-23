//! What still moves on the planet without caring about you: freighters in
//! their lanes, swarms of service drones, patrols on the horizon, striders
//! crossing the dunes, the last flocks of birds and the fish that learned to
//! live between the servers. Every level has its own.
//!
//! All of it is behind the play plane, dimmed by the air and lit in white or
//! cyan, so it is never mistaken for something to dodge.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::hull::{Hull, Tone, blink, glow, paint};
use super::landscape::chance;
use super::motion::{Motion, Moving};
use super::surface::{Kit, Stuff};
use super::Presence;
use crate::level::biome::{Biome, BiomeMap};
use crate::level::data::LevelData;
use crate::level::terrain::TerrainProfile;
use crate::level::timeline::{LevelClock, render_distance};
use crate::render::terrain_mesh::terrain_height;

const HULL: Tone = paint(0.10, 0.112, 0.130);
const CARGO: Tone = paint(0.200, 0.215, 0.235);
const DRIVE: Tone = glow(1.6, 3.6, 5.6);
const LAMP: Tone = glow(3.2, 3.7, 4.2);
const FEATHER: Tone = paint(0.03, 0.032, 0.038);
const SCALE: Tone = paint(0.30, 0.42, 0.46);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Craft {
    Freighter,
    Tug,
    Patrol,
    Drone,
    Strider,
    Bird,
    /// A truck on the ground.
    Hauler,
    /// Fish of the drowned city.
    Fish,
    /// A diver that services the sea floor.
    Tender,
    /// Scrap in orbit.
    Junk,
}

impl Craft {
    const ALL: [Craft; 10] = [
        Craft::Freighter,
        Craft::Tug,
        Craft::Patrol,
        Craft::Drone,
        Craft::Strider,
        Craft::Bird,
        Craft::Hauler,
        Craft::Fish,
        Craft::Tender,
        Craft::Junk,
    ];

    fn walks(self) -> bool {
        matches!(self, Craft::Strider | Craft::Hauler)
    }
}

/// One traveller. Its place is a function of time and distance.
#[derive(Component, Debug, Clone, Copy)]
struct Traveller {
    home: Biome,
    craft: Craft,
    /// Where it is on its lane at the start.
    at: f32,
    /// Speed over the ground; positive flies the player's way.
    speed: f32,
    z: f32,
    height: f32,
    /// Length of the lane before it starts over, always wider than the view.
    lane: f32,
    phase: f32,
}

impl Traveller {
    /// Position on screen, and the height above the ground or the horizon.
    fn place(&self, t: f32, distance: f32) -> Vec2 {
        // Far lanes pass more slowly than the ground they are drawn over.
        let parallax = if self.z < -60. { 0.55 } else { 1. };
        let x = (self.at + t * self.speed - distance * parallax).rem_euclid(self.lane) - self.lane * 0.5;
        let y = match self.craft {
            Craft::Freighter | Craft::Tug => self.height + 0.4 * (t * 0.21 + self.phase).sin(),
            Craft::Patrol => self.height + 0.8 * (t * 0.4 + self.phase).sin(),
            Craft::Drone => self.height + 1.1 * (t * 0.9 + self.phase * 3.).sin() + 0.5 * (t * 2.3 + self.phase).sin(),
            Craft::Strider => 0.12 * (t * 2.2 + self.phase).sin().abs(),
            Craft::Hauler => 0.,
            Craft::Fish => self.height + 0.9 * (t * 0.26 + self.phase * 0.5).sin() + 0.22 * (t * 0.8 + self.phase * 7.).sin(),
            Craft::Tender => self.height + 0.5 * (t * 0.3 + self.phase).sin(),
            Craft::Junk => self.height + 0.3 * (t * 0.13 + self.phase).sin(),
            Craft::Bird => self.height + 1.4 * (t * 0.33 + self.phase * 0.4).sin() + 0.3 * (t * 1.1 + self.phase * 9.).sin(),
        };
        let x = if self.craft == Craft::Drone { x + 1.8 * (t * 0.7 + self.phase * 2.).sin() } else { x };
        Vec2::new(x, y)
    }
}

/// Travellers spread evenly along lanes of their own.
struct Lane {
    home: Biome,
    craft: Craft,
    count: usize,
    z: (f32, f32),
    height: (f32, f32),
    speed: (f32, f32),
}

const fn lane(home: Biome, craft: Craft, count: usize, z: (f32, f32), height: (f32, f32), speed: (f32, f32)) -> Lane {
    Lane { home, craft, count, z, height, speed }
}

const LANES: [Lane; 33] = [
    lane(Biome::Desert, Craft::Freighter, 5, (-58., -72.), (9., 17.), (6.5, 7.5)),
    lane(Biome::Desert, Craft::Freighter, 3, (-30., -36.), (8., 11.), (1., 1.6)),
    lane(Biome::Desert, Craft::Tug, 7, (-40., -56.), (3., 9.), (-3.5, -1.5)),
    lane(Biome::Desert, Craft::Drone, 14, (-13., -28.), (3., 9.), (3.2, 4.6)),
    lane(Biome::Desert, Craft::Strider, 3, (-28., -33.), (0., 0.), (-1.4, -0.8)),
    // Over the fields: sprayers, and what lives on the insects they miss.
    lane(Biome::Savanna, Craft::Drone, 16, (-11., -24.), (-1., 4.), (2.4, 3.8)),
    lane(Biome::Savanna, Craft::Tug, 5, (-50., -62.), (7., 13.), (3.5, 5.)),
    lane(Biome::Savanna, Craft::Strider, 3, (-28., -33.), (0., 0.), (-1.2, -0.7)),
    lane(Biome::Savanna, Craft::Freighter, 3, (-60., -74.), (15., 20.), (5., 6.)),
    // The evacuation: everything flies the same way.
    lane(Biome::Suburbs, Craft::Hauler, 6, (-15.5, -17.), (0., 0.), (1.4, 2.)),
    lane(Biome::Suburbs, Craft::Tug, 12, (-36., -48.), (4., 13.), (4.5, 6.5)),
    lane(Biome::Suburbs, Craft::Drone, 14, (-12., -24.), (0., 7.), (2.6, 4.8)),
    lane(Biome::Suburbs, Craft::Freighter, 3, (-62., -74.), (13., 20.), (6.5, 7.5)),
    // Rush hour in both directions.
    lane(Biome::City, Craft::Tug, 14, (-26., -30.), (7., 9.), (9., 9.6)),
    lane(Biome::City, Craft::Tug, 14, (-37., -40.), (11., 13.5), (-8., -7.4)),
    lane(Biome::City, Craft::Drone, 20, (-9., -26.), (-2., 8.), (2.6, 5.)),
    lane(Biome::City, Craft::Hauler, 7, (-11.5, -12.5), (0., 0.), (-2.6, -1.8)),
    lane(Biome::City, Craft::Freighter, 4, (-62., -74.), (16., 22.), (6., 7.)),
    lane(Biome::Maze, Craft::Drone, 14, (-3., -6.), (-4., 6.), (1.6, 5.)),
    lane(Biome::Ocean, Craft::Freighter, 3, (-48., -60.), (12., 17.), (5., 6.4)),
    lane(Biome::Ocean, Craft::Drone, 12, (-11., -26.), (1., 8.), (3., 4.8)),
    lane(Biome::Abyss, Craft::Tender, 8, (-8., -26.), (-2., 7.), (2.4, 4.4)),
    lane(Biome::Caldera, Craft::Tug, 9, (-30., -46.), (5., 13.), (-4.5, -2.5)),
    lane(Biome::Caldera, Craft::Drone, 14, (-11., -26.), (0., 8.), (2.6, 4.6)),
    lane(Biome::Caldera, Craft::Freighter, 3, (-58., -70.), (14., 19.), (5., 6.)),
    lane(Biome::Orbit, Craft::Junk, 16, (-14., -48.), (-9., 11.), (0.6, 2.6)),
    lane(Biome::Orbit, Craft::Freighter, 4, (-34., -62.), (-6., 14.), (6., 8.)),
    lane(Biome::Orbit, Craft::Tug, 6, (-34., -58.), (-8., 11.), (-3., -1.)),
    lane(Biome::Orbit, Craft::Drone, 10, (-10., -20.), (-5., 7.), (2.8, 4.4)),
    lane(Biome::Moon, Craft::Freighter, 4, (-34., -60.), (-4., 14.), (5.6, 7.6)),
    lane(Biome::Moon, Craft::Tug, 7, (-38., -62.), (-8., 11.), (-3.4, -1.2)),
    lane(Biome::Moon, Craft::Junk, 9, (-16., -44.), (-9., 10.), (1., 2.6)),
    lane(Biome::Moon, Craft::Drone, 9, (-12., -26.), (-6., 8.), (2.6, 4.8)),
];

/// Groups that keep together: home, craft, how many, z, height and speed.
const GROUPS: [(Biome, Craft, usize, f32, f32, f32); 23] = [
    (Biome::Desert, Craft::Patrol, 5, -78., 19., 15.),
    (Biome::Desert, Craft::Patrol, 3, -66., 13., -9.),
    (Biome::Desert, Craft::Bird, 9, -19., 7., 2.4),
    (Biome::Desert, Craft::Bird, 6, -24., 9.5, 5.2),
    (Biome::Savanna, Craft::Bird, 13, -18., 6.5, 2.8),
    (Biome::Savanna, Craft::Bird, 9, -26., 9., 5.4),
    (Biome::Savanna, Craft::Bird, 7, -14., 3.5, 4.2),
    (Biome::Savanna, Craft::Patrol, 5, -74., 18., 14.),
    (Biome::Suburbs, Craft::Patrol, 5, -70., 17., 14.),
    (Biome::Suburbs, Craft::Bird, 7, -20., 6., 3.6),
    (Biome::City, Craft::Patrol, 5, -76., 20., 15.),
    (Biome::City, Craft::Patrol, 3, -48., 15., -10.),
    (Biome::Ocean, Craft::Bird, 11, -17., 5., 3.),
    (Biome::Ocean, Craft::Bird, 7, -27., 8., 5.),
    (Biome::Ocean, Craft::Patrol, 5, -72., 17., 14.),
    (Biome::Abyss, Craft::Fish, 17, -11., 4., 2.6),
    (Biome::Abyss, Craft::Fish, 21, -18., -1., 8.6),
    (Biome::Abyss, Craft::Fish, 13, -8., 7., 3.4),
    (Biome::Abyss, Craft::Fish, 19, -25., 8., 5.),
    (Biome::Caldera, Craft::Patrol, 5, -70., 18., 14.),
    (Biome::Orbit, Craft::Patrol, 5, -58., 12., 15.),
    (Biome::Orbit, Craft::Patrol, 3, -40., -5., -8.),
    (Biome::Moon, Craft::Patrol, 5, -56., 11., 14.),
];

fn travellers() -> Vec<Traveller> {
    let mut all = Vec::new();
    let length = |z: f32| 80. - 2.2 * z;
    for (salt, row) in LANES.iter().enumerate() {
        for i in 0..row.count {
            let r = |k: u32| chance(i as i64, 300 + 20 * salt as u32 + k);
            let within = |(a, b): (f32, f32), k| a + (b - a) * r(k);
            let z = within(row.z, 0);
            all.push(Traveller {
                home: row.home,
                craft: row.craft,
                at: length(z) * (i as f32 + 0.6 * r(1)) / row.count as f32,
                speed: within(row.speed, 2),
                z,
                height: within(row.height, 3),
                lane: length(z),
                phase: r(4) * TAU,
            });
        }
    }
    for (group, &(home, craft, count, z, height, speed)) in GROUPS.iter().enumerate() {
        // Patrols fly in formation; anything alive only tries to.
        let alive = craft != Craft::Patrol;
        for i in 0..count {
            let (rank, side) = (i.div_ceil(2) as f32, if i % 2 == 0 { 1. } else { -1. });
            let gap = if alive { 1.05 } else { 3. };
            let loose = |k: u32| if alive { chance(i as i64, 1200 + 9 * group as u32 + k) - 0.5 } else { 0. };
            all.push(Traveller {
                home,
                craft,
                at: length(z) * (0.2 + 0.23 * (group % 4) as f32) - rank * gap * speed.signum() + 1.4 * loose(0),
                speed,
                z: z - rank * if alive { 0.25 } else { 0.7 },
                height: height + rank * side * gap * if alive { 0.24 } else { 0.4 } + 1.6 * loose(1),
                lane: length(z),
                phase: if alive { i as f32 * 0.31 } else { group as f32 },
            });
        }
    }
    all
}

impl Craft {
    /// The parts with the nose along +x: mesh, joint and motion.
    fn parts(self) -> Vec<(Hull, Vec3, Motion)> {
        let mut parts = Vec::new();
        let mut part = |at: [f32; 3], motion: Motion, build: &dyn Fn(&mut Hull)| {
            let mut hull = Hull::default();
            build(&mut hull);
            parts.push((hull, Vec3::from(at), motion));
        };
        match self {
            Craft::Freighter => {
                part([0.; 3], Motion::Still, &|h| {
                    h.prism(&[(-7., -0.5), (-6.4, 0.7), (4.2, 0.62), (6.4, 0.1), (7., -0.3), (5.4, -0.8), (-6.2, -0.9)], 1.1, 0.3, 0.5, HULL);
                    for i in 0..5 {
                        h.plate([-4.6 + i as f32 * 1.86, 0.86, 0.], [0.88, 0.32, 0.95], 0.08, CARGO);
                    }
                    h.prism(&[(-6.6, 0.5), (-6.2, 2.1), (-5.5, 2.2), (-5.2, 0.5)], 0.6, 0.1, 0.2, HULL);
                    h.lamp([0., -0.2, 1.11], (5., 0.022), LAMP);
                    h.lamp([6., -0.22, 0.95], (0.2, 0.035), blink(LAMP, 0.4));
                    h.lamp([-5.8, 2., 0.61], (0.14, 0.03), blink(LAMP, 0.7));
                    h.plate([-7.05, -0.1, 0.], [0.1, 0.32, 0.8], 0., DRIVE);
                });
                part([-7.1, -0.1, 0.], Motion::Flame, &|h| {
                    h.prism(&[(0., 0.16), (-1.9, 0.), (0., -0.16)], 0.08, 0., 0., DRIVE);
                });
            }
            Craft::Tug => {
                part([0.; 3], Motion::Still, &|h| {
                    h.prism(&[(-1.7, 0.), (-1.3, 0.5), (0.6, 0.45), (1.8, -0.1), (1., -0.45), (-1.3, -0.4)], 0.5, 0.16, 0.26, HULL);
                    h.plate([-0.2, -0.95, 0.], [0.95, 0.42, 0.6], 0.08, CARGO);
                    h.lamp([0.5, 0.06, 0.51], (0.5, 0.04), LAMP);
                    h.plate([-1.72, 0.05, 0.], [0.06, 0.18, 0.3], 0., DRIVE);
                });
            }
            Craft::Patrol => {
                part([0.; 3], Motion::Still, &|h| {
                    h.prism(&[(1.9, 0.), (-0.8, 0.3), (-1.5, 0.95), (-1.8, 0.95), (-1.4, 0.), (-1.6, -0.5), (-0.8, -0.2)], 0.3, 0.1, 0.2, HULL);
                    h.plate([-1.42, 0., 0.], [0.08, 0.12, 0.2], 0., DRIVE);
                });
                part([-1.45, 0., 0.], Motion::Flame, &|h| {
                    h.prism(&[(0., 0.1), (-2.2, 0.), (0., -0.1)], 0.05, 0., 0., DRIVE);
                });
            }
            Craft::Drone => {
                part([0.; 3], Motion::Still, &|h| {
                    h.prism(&[(-0.42, 0.), (-0.16, 0.16), (0.22, 0.13), (0.42, -0.02), (0.1, -0.15), (-0.2, -0.13)], 0.18, 0.06, 0.1, HULL);
                    h.lamp([0.12, 0., 0.185], (0.1, 0.018), LAMP);
                    // Work lamp.
                    h.lamp([-0.1, -0.2, 0.1], (0.05, 0.05), blink(DRIVE, 0.9));
                });
                part([0., 0.17, 0.], Motion::Turn(31.), &|h| {
                    h.plate([0.; 3], [0.62, 0.012, 0.04], 0., CARGO);
                });
            }
            Craft::Strider => {
                // Tall, thin and patient. It only counts what is left.
                part([0., 6.4, 0.], Motion::Swing { amp: 0.03, rate: 2.2 }, &|h| {
                    h.prism(&[(-1.9, 0.1), (-1.2, 0.75), (0.9, 0.7), (2.2, 0.1), (1.1, -0.4), (-1.4, -0.36)], 0.62, 0.24, 0.36, HULL);
                    h.lamp([0.7, 0.2, 0.63], (0.7, 0.04), LAMP);
                });
                for (i, (x, z)) in [(-1.2, 0.5), (1.1, 0.5), (-1.1, -0.5), (1.2, -0.5)].into_iter().enumerate() {
                    let s = if i % 2 == 0 { 1. } else { -1. };
                    part([x, 6.3, z], Motion::Swing { amp: 0.24 * s, rate: 1.1 }, &|h| {
                        h.prism(&[(-0.2, 0.2), (0.2, 0.2), (0.5 * s + 0.12, -2.9), (0.5 * s - 0.12, -2.9)], 0.12, 0.03, 0.05, CARGO);
                        h.prism(&[(0.5 * s - 0.12, -2.8), (0.5 * s + 0.12, -2.8), (0.05, -6.5), (-0.05, -6.5)], 0.08, 0.02, 0.03, HULL);
                    });
                }
            }
            Craft::Hauler => {
                part([0.; 3], Motion::Still, &|h| {
                    h.prism(&[(-2.6, 0.3), (-2.4, 0.62), (1.5, 0.62), (1.7, 1.3), (2.3, 1.1), (2.7, 0.3)], 0.8, 0.12, 0.2, HULL);
                    h.plate([-0.5, 1.2, 0.], [1.7, 0.56, 0.76], 0.05, CARGO);
                    h.lamp([-0.4, 0.46, 0.81], (1.8, 0.02), LAMP);
                    h.lamp([2.4, 0.6, 0.72], (0.12, 0.05), LAMP);
                });
                for x in [-1.8, -0.9, 1.7] {
                    part([x, 0.3, 0.6], Motion::Spin(-5.), &|h| {
                        h.tube([0., 0., -0.1], [0., 0., 0.2], 0.36, 0.36, 12, HULL);
                        h.plate([0., 0., 0.21], [0.2, 0.05, 0.01], 0., CARGO);
                    });
                }
            }
            Craft::Fish => {
                part([0.; 3], Motion::Still, &|h| {
                    h.prism(&[(0.46, 0.), (0.2, 0.11), (-0.12, 0.09), (-0.36, 0.), (-0.12, -0.09), (0.2, -0.11)], 0.06, 0.04, 0.05, SCALE);
                });
                part([-0.32, 0., 0.], Motion::Scan { amp: 0.7, rate: 9. }, &|h| {
                    h.prism(&[(0.02, 0.), (-0.26, 0.14), (-0.18, 0.), (-0.26, -0.14)], 0.012, 0., 0., SCALE);
                });
            }
            Craft::Tender => {
                part([0.; 3], Motion::Still, &|h| {
                    h.prism(&[(-1.1, 0.), (-0.8, 0.4), (0.7, 0.42), (1.1, 0.1), (0.8, -0.3), (-0.8, -0.32)], 0.42, 0.16, 0.24, HULL);
                    h.plate([-0.1, 0.52, 0.], [0.4, 0.14, 0.2], 0.05, CARGO);
                    h.lamp([0.2, 0.1, 0.425], (0.5, 0.025), LAMP);
                    h.plate([1.06, -0.02, 0.], [0.05, 0.1, 0.2], 0., LAMP);
                    // The arms it mends the servers with.
                    h.prism(&[(0.5, -0.24), (0.9, -0.84), (0.8, -0.9), (0.3, -0.26)], 0.06, 0.02, 0.03, CARGO);
                    h.prism(&[(0.1, -0.24), (0.3, -0.92), (0.2, -0.96), (-0.1, -0.26)], 0.06, 0.02, 0.03, CARGO);
                });
                part([-1.16, 0.04, 0.], Motion::Spin(9.), &|h| {
                    h.plate([0.; 3], [0.05, 0.42, 0.03], 0., CARGO);
                    h.plate([0.; 3], [0.42, 0.05, 0.03], 0., CARGO);
                });
            }
            Craft::Junk => {
                part([0.; 3], Motion::Gyro { rate: 0.32, tilt: 0.9 }, &|h| {
                    h.prism(&[(-0.8, -0.3), (-0.5, 0.36), (0.1, 0.28), (0.3, 0.5), (0.62, 0.1), (0.4, -0.4)], 0.3, 0.06, 0.1, CARGO);
                    h.prism(&[(0.3, 0.), (1.5, 0.22), (1.6, -0.16), (0.4, -0.24)], 0.03, 0.01, 0.01, HULL);
                    h.tube([-0.7, 0.1, 0.], [-1.4, 0.44, 0.1], 0.05, 0.03, 6, HULL);
                });
            }
            Craft::Bird => {
                part([0.; 3], Motion::Still, &|h| {
                    h.prism(&[(0.24, 0.), (0., 0.045), (-0.28, 0.), (0., -0.04)], 0.04, 0.01, 0.02, FEATHER);
                });
                for s in [1., -1.] {
                    part([0., 0., 0.], Motion::Swing { amp: 0.55 * s, rate: 7. }, &|h| {
                        h.prism(&[(0.08, 0.), (-0.14 + 0.05 * s, 0.4), (-0.3, 0.46), (-0.1, 0.)], 0.012, 0., 0., FEATHER);
                    });
                }
            }
        }
        parts
    }
}

fn setup(mut c: Commands, mut meshes: ResMut<Assets<Mesh>>, kit: Res<Kit>) {
    let models: Vec<_> = Craft::ALL
        .into_iter()
        .map(|craft| {
            let parts: Vec<_> =
                craft.parts().into_iter().map(|(hull, at, motion)| (meshes.add(hull.mesh()), at, motion)).collect();
            (craft, parts)
        })
        .collect();
    for traveller in travellers() {
        let root = c.spawn((traveller, Transform::default(), Visibility::Hidden)).id();
        let Some((_, parts)) = models.iter().find(|(craft, _)| *craft == traveller.craft) else {
            continue;
        };
        for (mesh, at, motion) in parts {
            let rest = Transform::from_translation(*at);
            let mut part = c.spawn((rest, Visibility::Inherited, ChildOf(root)));
            kit.dress(&mut part, Stuff::Works, mesh.clone(), false);
            if *motion != Motion::Still {
                part.insert(Moving { motion: *motion, rest, seed: traveller.phase });
            }
        }
    }
}

fn travel(
    time: Res<Time>,
    presence: Res<Presence>,
    clock: Option<Res<LevelClock>>,
    fixed: Res<Time<Fixed>>,
    level: Option<Res<LevelData>>,
    map: Option<Res<BiomeMap>>,
    terrain: Option<Res<TerrainProfile>>,
    mut travellers: Query<(&Traveller, &mut Transform, &mut Visibility)>,
) {
    let distance = render_distance(clock.as_deref(), &fixed);
    let map = map.as_deref().unwrap_or(BiomeMap::empty());
    let t = time.elapsed_secs();
    for (traveller, mut transform, mut visibility) in &mut travellers {
        let at = traveller.place(t, distance);
        let wanted = if presence.0 > 0. && super::amount(level.as_deref(), map, distance + at.x, traveller.home) > 0.5 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != wanted {
            *visibility = wanted;
        }
        if wanted == Visibility::Hidden {
            continue;
        }
        let y = match (&terrain, traveller.craft) {
            (Some(terrain), craft) if craft.walks() => at.y + terrain_height(terrain, map, distance + at.x, traveller.z),
            _ => at.y,
        };
        transform.translation = Vec3::new(at.x, y, traveller.z);
        // Models point along +x.
        transform.rotation = Quat::from_rotation_y(if traveller.speed < 0. { std::f32::consts::PI } else { 0. });
    }
}

pub fn register(app: &mut App) {
    app.add_systems(Startup, setup.after(super::surface::setup))
        .add_systems(Update, travel.after(super::measure));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Half the view's width at depth `z` on a 21:9 screen, zoomed out.
    fn seen(z: f32) -> f32 {
        (44. - z) * 0.268 * 2.4
    }

    #[test]
    fn traffic_stays_behind_the_play_plane() {
        for traveller in travellers() {
            let front = traveller
                .craft
                .parts()
                .iter()
                .map(|(hull, at, _)| at.z.abs() + hull.depth_range().1.max(-hull.depth_range().0) + hull.reach_x())
                .fold(0., f32::max);
            assert!(traveller.z + front < -1.5, "{traveller:?}");
        }
    }

    #[test]
    fn lanes_start_over_outside_the_picture() {
        for traveller in travellers() {
            let half = traveller.lane * 0.5;
            assert!(half > seen(traveller.z) + 7., "{traveller:?} turns back at {half}, seen {}", seen(traveller.z));
            for i in 0..400 {
                let x = traveller.place(i as f32 * 1.7, i as f32 * 6.8).x;
                assert!(x.abs() <= half + 2.);
            }
        }
    }

    #[test]
    fn every_level_has_traffic() {
        let all = travellers();
        for text in crate::machines::LEVELS {
            let level = crate::level::data::parse_level(text).unwrap();
            assert!(all.iter().filter(|traveller| traveller.home == level.biome).count() >= 8, "{} is quiet", level.name);
        }
    }

    #[test]
    fn nothing_in_the_traffic_glows_like_an_enemy() {
        for light in [DRIVE, LAMP] {
            assert!(light[0] <= light[1] && light[1] <= light[2]);
        }
    }
}
