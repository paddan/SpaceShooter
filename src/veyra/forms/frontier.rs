//! Life on the outer two rings. All small forms are in collider units.
use super::*;
use crate::level::{
    biome::{Biome, BiomeMap},
    timeline::LevelClock,
};

const OPAL: Pigment = [0.12, 0.96, 0.83];
const SUN: Pigment = [2.4, 0.62, 0.11];
const IRIS: Pigment = [0.60, 0.22, 0.91];
const WINE: Pigment = [0.25, 0.03, 0.13];
const DEEP: Pigment = [0.018, 0.045, 0.12];

pub(crate) const NAMES: [&str; 16] = [
    "sun_mote",
    "dune_censer",
    "amber_sail",
    "shard_nest",
    "resonator",
    "glass_barge",
    "ember_cyst",
    "orbit_wheel",
    "veil_fry",
    "choir_mother",
    "thorn_oracle",
    "tide_strider",
    "crown_strider",
    "quill_cloud",
    "vortex_kite",
    "seed_ferry",
];

impl Form {
    fn ray(&mut self, angle: f32, r: f32, z: f32, length: f32, width: f32, color: Pigment) {
        self.pod(
            (Vec2::from_angle(angle) * r).extend(z),
            Vec3::new(length, width, width),
            angle,
            color,
            10,
        );
    }

    fn filament(&mut self, from: Vec3, to: Vec3, width: f32, color: Pigment) {
        let v = to - from;
        self.pod(
            (from + to) * 0.5,
            Vec3::new(v.length() * 0.55, width, width),
            v.truncate().to_angle(),
            color,
            8,
        );
    }
}

pub(super) fn creature(name: &str) -> (Form, Form) {
    let (mut shell, mut sails) = (Form::default(), Form::default());
    let desert = NAMES[..8].contains(&name);
    let (skin, light, trim) = if desert {
        (WINE, SUN, PEARL)
    } else {
        (DEEP, OPAL, IRIS)
    };
    for s in [-1., 1.] {
        match name {
            "sun_mote" | "amber_sail" => {
                let broad = name == "amber_sail";
                for j in 0..3 {
                    let k = j as f32;
                    let a = s * (0.43 + k * 0.46);
                    sails.ray(
                        a,
                        0.82,
                        0.,
                        if broad {
                            1.03 - k * 0.17
                        } else {
                            0.64 - k * 0.085
                        },
                        0.24,
                        if j == 1 { GOLD } else { CORAL },
                    );
                    sails.ray(a, 0.96, 0.22, 0.5, 0.055, trim);
                }
                if broad {
                    shell.arc(0.9, 0.082, 0.1, s * 1.35, 1.3, light);
                }
            }
            "orbit_wheel" | "resonator" => {
                let a = s * PI * 0.5;
                sails.arc(0.95, 0.14, 0., a, 2.4, trim);
                for i in 0..5 {
                    let b = a + i as f32 * 0.48;
                    sails.ray(
                        b,
                        1.07,
                        0.,
                        if name == "resonator" { 0.45 } else { 0.16 },
                        0.13,
                        light,
                    );
                }
                shell.oval([0., s * 0.43, 0.], [0.76, 0.22, 0.31], skin);
            }
            "shard_nest" | "ember_cyst" => {
                shell.oval([0., -0.44, 0.], [1.08, 0.48, 0.62], skin);
                for j in 0..3 {
                    let a = PI * 0.5 + s * (0.34 + j as f32 * 0.53);
                    sails.ray(
                        a,
                        0.72,
                        0.,
                        0.60,
                        0.24,
                        if name == "shard_nest" { IRIS } else { CORAL },
                    );
                    sails.bead((Vec2::from_angle(a) * 1.12).extend(0.18), 0.14, light);
                }
            }
            "dune_censer" | "glass_barge" => {
                let barge = name == "glass_barge";
                shell.oval(
                    [0., s * 0.55, 0.],
                    [if barge { 1.42 } else { 1.08 }, 0.31, 0.46],
                    skin,
                );
                for j in -2..=2 {
                    let x = j as f32 * 0.39;
                    shell.bead(Vec3::new(x, s * 0.53, 0.41), 0.094, light);
                    sails.pod(
                        Vec3::new(x + 0.22, s * 0.88, 0.),
                        Vec3::new(0.12, if barge { 0.32 } else { 0.62 }, 0.17),
                        -s * 0.67,
                        if barge { PEARL } else { GOLD },
                        8,
                    );
                }
            }
            "veil_fry" | "choir_mother" | "vortex_kite" => {
                let count = match name {
                    "veil_fry" => 3,
                    "vortex_kite" => 5,
                    _ => 7,
                };
                for i in 0..count {
                    let k = i as f32 / count as f32;
                    let a = s * (0.2 + 1.66 * k);
                    let r = 0.76 + 0.31 * (k * PI).sin();
                    sails.ray(
                        a,
                        r,
                        0.,
                        0.88 - k * 0.49,
                        0.18,
                        if i % 2 == 0 { IRIS } else { JADE },
                    );
                    sails.bead(
                        (Vec2::from_angle(a) * (r + 0.75 - k * 0.49)).extend(0.12),
                        0.095,
                        if name == "vortex_kite" { PLASMA } else { ICE },
                    );
                }
                if name == "choir_mother" {
                    shell.arc(0.94, 0.1, 0.22, s * 1.57, 2.55, PEARL);
                }
            }
            "thorn_oracle" => {
                shell.oval([0., -0.59, 0.], [1.04, 0.36, 0.48], MAUVE);
                sails.pod(
                    Vec3::new(s * 0.7, 0.19, 0.),
                    Vec3::new(0.17, 0.98, 0.16),
                    s * 0.32,
                    PLASMA,
                    12,
                );
                shell.oval([0., 0., 0.], [0.44, 0.97, 0.44], JADE);
            }
            "tide_strider" | "crown_strider" => {
                shell.oval([0., 0., 0.], [1.24, 0.52, 0.57], JADE);
                for i in 0..3 {
                    let x = (0.22 + i as f32 * 0.31) * s;
                    sails.pod(
                        Vec3::new(x, -0.51, 0.),
                        Vec3::new(0.125, 0.59, 0.13),
                        s * 0.44,
                        IRIS,
                        10,
                    );
                    shell.pod(
                        Vec3::new(x, 0.54, 0.),
                        Vec3::new(
                            0.16,
                            if name == "crown_strider" { 0.84 } else { 0.36 },
                            0.12,
                        ),
                        -0.41,
                        OPAL,
                        10,
                    );
                }
            }
            "quill_cloud" => {
                sails.ray(s * 0.92, 0.86, 0., 0.77, 0.2, ICE);
                sails.ray(s * 0.35, 0.91, 0., 0.82, 0.14, PLASMA);
            }
            "seed_ferry" => {
                shell.oval([0., s * 0.43, 0.], [0.98, 0.42, 0.54], MAUVE);
                sails.arc(1., 0.1, 0.1, s * PI * 0.5, 2.83, OPAL);
                for j in -1..=1 {
                    sails.bead(Vec3::new(j as f32 * 0.6, s * 0.81, 0.24), 0.22, IRIS);
                }
            }
            _ => unreachable!("unknown frontier form"),
        }
    }
    shell.oval([-0.16, 0., 0.26], [0.76, 0.56, 0.45], skin);
    shell.oval([-0.32, 0., 0.6], [0.47, 0.36, 0.26], light);
    shell.oval([-0.44, 0., 0.83], [0.12, 0.26, 0.09], INK);
    shell.bead(Vec3::new(-0.49, 0.11, 0.91), 0.079, [3.; 3]);
    (shell, sails)
}

/// Ground growths and the larger colonies drifting behind the flight plane.
#[derive(Component, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Shape {
    Shards,
    Orrery,
    Bloom,
    Reef,
    Lantern,
    Halo,
    Maw,
    Scale,
    Plate,
    Chorus,
    Tendril,
    Crown,
}

impl Shape {
    /// What this piece is drawn as in the modern style.
    fn costume(self) -> Costume {
        Costume(match self {
            Self::Maw => Some(Prop::SunEaterHead),
            Self::Scale => Some(Prop::SunEaterSegment),
            Self::Plate => Some(Prop::SunEaterArmour),
            Self::Chorus => Some(Prop::Chorus),
            Self::Crown => Some(Prop::ChorusCrown),
            Self::Tendril => Some(Prop::ChorusGun),
            _ => None,
        })
    }

    fn form(self) -> Form {
        let mut f = Form::default();
        match self {
            Self::Shards => {
                for j in -2..=2 {
                    let k = j as f32;
                    let h = 1.48 - 0.42 * k.abs();
                    let p = Vec3::new(k * 0.49, h * 0.7, 0.12 * k);
                    f.pod(
                        p,
                        Vec3::new(0.35, h, 0.38),
                        -k * 0.21,
                        if j % 2 == 0 { MAUVE } else { BLUE },
                        8,
                    );
                    f.pod(
                        p + Vec3::Z * 0.33,
                        Vec3::new(0.045, h * 0.66, 0.06),
                        -k * 0.21,
                        GOLD,
                        8,
                    );
                    f.bead(Vec3::new(k * 0.65, h * 1.82, 0.), 0.106, OPAL);
                }
            }
            Self::Orrery => {
                f.oval([0., 0., 0.], [2.5, 2.4, 2.2], DEEP);
                for i in -3..=3 {
                    let k = i as f32;
                    let h = 5.1 - 0.45 * k.abs();
                    f.pod(
                        Vec3::new(k * 1.02, h * 0.68, 0.),
                        Vec3::new(0.97, h, 0.97),
                        k * 0.13,
                        if i % 2 == 0 { BLUE } else { MAUVE },
                        10,
                    );
                    let axis = Vec2::from_angle(k * 0.13).perp();
                    let mid = Vec2::new(k * 1.02, h * 0.68);
                    let tip = mid + axis * h;
                    f.pod(
                        tip.extend(0.),
                        Vec3::new(0.105, 0.97, 0.12),
                        k * 0.13,
                        GOLD,
                        8,
                    );
                    f.bead((tip + axis * 1.12).extend(0.), 0.161, OPAL);
                    // Lit seams follow the taper of each crystal.
                    for j in -5..=6 {
                        let u = j as f32 * 0.14;
                        let p = (mid + axis * (u * h)).extend((1. - u * u).sqrt() * 0.97);
                        f.pod(
                            p,
                            Vec3::new(0.062, 0.24, 0.07),
                            k * 0.13,
                            if j % 3 == 0 { SUN } else { JADE },
                            8,
                        );
                    }
                }
            }
            Self::Halo => {
                for i in 0..9 {
                    let a = i as f32 * TAU / 9.;
                    f.arc(1., 0.082, 0., a, 0.60, MAUVE);
                    f.arc(0.91, 0.014, 0.08, a, 0.60, GOLD);
                    for j in 0..6 {
                        let b = a + 0.1 * j as f32;
                        let length = 0.09 + 0.14 * (b * 13.).cos().abs();
                        f.ray(b, 1.06, 0., length, 0.04, BLUE);
                        f.bead(
                            (Vec2::from_angle(b) * (1.06 + length)).extend(0.),
                            0.021,
                            OPAL,
                        );
                    }
                }
                f.oval([0.; 3], [0.29, 0.29, 0.29], WINE);
                f.arc(0.33, 0.018, 0., 0., TAU, GOLD);
                f.arc(0.57, 0.009, 0., 0., TAU, JADE);
                f.bead(Vec3::X * 0.57, 0.06, GOLD);
            }
            Self::Bloom | Self::Reef => {
                for j in -3..=3 {
                    let k = j as f32;
                    let h = 1.1 + 0.31 * (k * 2.7).cos();
                    let tip = Vec3::new(k * 0.32, h, 0.15 * (k * 3.).sin());
                    f.filament(Vec3::new(k * 0.1, -0.1, tip.z), tip, 0.083, JADE);
                    f.pod(
                        tip,
                        Vec3::new(0.15, 0.37, 0.15),
                        -k * 0.22,
                        if j % 2 == 0 { IRIS } else { BLUE },
                        10,
                    );
                    f.bead(tip + Vec3::Y * 0.28, 0.089, OPAL);
                }
                if self == Self::Bloom {
                    f.oval([0., -0.52, 0.], [0.69, 2.1, 0.69], DEEP);
                    for i in 0..15 {
                        let a = i as f32 * TAU / 15.;
                        let p = Vec3::new(2.4 * a.cos(), 6.48, 2.4 * a.sin());
                        f.filament(p, p - Vec3::Y * (0.8 + 0.58 * (3. * a).cos()), 0.036, JADE);
                        f.bead(
                            p - Vec3::Y * (0.8 + 0.58 * (3. * a).cos()),
                            0.115,
                            if i % 3 == 0 { SUN } else { ICE },
                        );
                    }
                    for j in 0..5 {
                        let k = j as f32;
                        f.oval(
                            [0., 1.4 + k * 0.82, 0.],
                            [0.65 - 0.07 * k, 1.35, 0.56],
                            DEEP,
                        );
                        f.oval(
                            [0., 1.5 + k * 0.82, 0.],
                            [0.76 - 0.07 * k, 0.16, 0.68],
                            JADE,
                        );
                    }
                    for j in 0..11 {
                        let a = j as f32 * TAU / 11.;
                        let p = Vec3::new(1.7 * a.cos(), 6. + 0.42 * (a * 3.).sin(), 1.7 * a.sin());
                        f.pod(
                            p,
                            Vec3::new(0.63, 1.9, 0.61),
                            -a.cos() * 1.14,
                            if j % 2 == 0 { MAUVE } else { JADE },
                            12,
                        );
                        f.bead(p + Vec3::Y * 0.67, 0.2, OPAL);
                    }
                    f.oval([0., 6.5, 0.], [1.6, 1.45, 1.6], BLUE);
                    f.oval([0., 7.53, 0.], [1.12, 0.51, 1.12], JADE);
                }
            }
            Self::Lantern => {
                for j in -5..=5 {
                    let k = j as f32;
                    let len = 1.6 + 0.83 * (k * 4.8).cos();
                    let mut p = Vec3::new(k * 0.3, 0., 0.);
                    for i in 1..=12 {
                        let t = i as f32 / 12.;
                        let q = Vec3::new(k * 0.3 + 0.37 * (t * 6. + k).sin() * t, -t * len, 0.);
                        f.filament(p, q, 0.042, JADE);
                        p = q;
                    }
                    f.bead(p, 0.084, if j % 3 == 0 { GOLD } else { OPAL });
                }
                f.oval([0., 0.42, 0.], [2., 1.04, 1.51], BLUE);
                for i in 0..16 {
                    let a = TAU * i as f32 / 16.;
                    let p = Vec3::new(1.5 * a.cos(), 0.55, 1.1 * a.sin());
                    f.pod(
                        p,
                        Vec3::new(0.48, 1.06, 0.41),
                        a.cos() * 0.43,
                        if i % 2 == 0 { MAUVE } else { JADE },
                        12,
                    );
                    for j in 0..3 {
                        let q = p + Vec3::new(0., 0.24 * j as f32, 0.50);
                        f.bead(q, 0.089, if j == 0 { HONEY } else { ICE });
                    }
                }
                f.oval([0., 0., 0.], [2.34, 0.18, 1.76], JADE);
                f.oval([0., 0., 0.], [2.39, 0.034, 1.79], OPAL);
                f.oval([0., 1.32, 0.], [1.21, 0.62, 1.03], MAUVE);
                f.oval([0., 1.71, 0.], [0.85, 0.26, 0.84], OPAL);
            }
            Self::Maw => {
                f.oval([0.; 3], [1.3, 1.13, 0.98], WINE);
                for j in 0..12 {
                    let a = j as f32 * TAU / 12.;
                    f.ray(a, 1.08, 0., 0.52, 0.18, GOLD);
                    f.ray(a, 0.77, 0.74, 0.31, 0.16, PEARL);
                }
                f.arc(0.65, 0.12, 0.89, 0., TAU, SUN);
                f.bead(Vec3::Z * 0.98, 0.52, INK);
                f.oval([0., 0., 1.44], [0.18, 0.35, 0.12], PLASMA);
            }
            Self::Scale => {
                f.oval([0.; 3], [0.82, 0.68, 0.66], WINE);
                f.oval([0.; 3], [0.125, 0.76, 0.71], GOLD);
                for s in [-1., 1.] {
                    f.pod(
                        Vec3::new(0.24, s * 0.67, 0.),
                        Vec3::new(0.14, 0.48, 0.13),
                        -s * 0.7,
                        MAUVE,
                        8,
                    );
                }
            }
            Self::Plate => {
                f.oval([0.; 3], [0.62, 0.22, 0.57], BLUE);
                f.oval([0., -0.15, 0.], [0.15, 0.15, 0.52], OPAL);
            }
            Self::Chorus => {
                f.oval([0.; 3], [2.42, 1.88, 1.31], DEEP);
                for j in -3..=3 {
                    let k = j as f32;
                    f.pod(
                        Vec3::new(k * 0.6, -1.13, 0.),
                        Vec3::new(0.23, 1.18, 0.23),
                        0.35,
                        JADE,
                        12,
                    );
                    f.oval(
                        [k * 0.57, 0., 1.13],
                        [0.26, 1.44 - k.abs() * 0.22, 0.3],
                        if j % 2 == 0 { IRIS } else { JADE },
                    );
                }
                f.oval([-1.9, 0.45, 0.], [1.03, 1.21, 1.26], MAUVE);
                f.bead(Vec3::new(-2.01, 0.61, 1.18), 0.54, ICE);
                f.oval([-2.14, 0.61, 1.67], [0.18, 0.35, 0.18], INK);
            }
            Self::Crown => {
                for i in 0..16 {
                    let a = i as f32 * TAU / 16.;
                    f.ray(
                        a,
                        1.88,
                        0.,
                        if i % 2 == 0 { 1.14 } else { 0.72 },
                        0.24,
                        if i % 2 == 0 { IRIS } else { PEARL },
                    );
                    f.bead((Vec2::from_angle(a) * 2.56).extend(0.25), 0.135, OPAL);
                }
                f.arc(2.45, 0.073, 0., 0., TAU, JADE);
            }
            Self::Tendril => {
                let tip = crate::boss::trunk_laser::TRUNK_REST.extend(0.);
                f.filament(Vec3::ZERO, tip, 0.16, JADE);
                for i in 0..7 {
                    f.bead(tip * (i as f32 / 7.), 0.28 - i as f32 * 0.018, IRIS);
                }
                f.bead(tip, 0.32, PLASMA);
            }
        }
        f
    }
}

#[derive(Resource)]
struct Bank {
    shapes: std::collections::HashMap<Shape, Handle<Mesh>>,
    materials: [Handle<StandardMaterial>; 3],
}

#[derive(Component)]
struct Drift {
    index: usize,
    layer: usize,
    home: Biome,
}

fn setup(
    mut c: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    use Shape::*;
    let shapes = [
        Shards, Orrery, Bloom, Reef, Lantern, Halo, Maw, Scale, Plate, Chorus, Tendril, Crown,
    ]
    .into_iter()
    .map(|shape| (shape, meshes.add(shape.form().mesh())))
    .collect();
    let materials = [1., 0.46, 0.22].map(|v| {
        materials.add(StandardMaterial {
            base_color: Color::linear_rgb(v, v, v),
            unlit: true,
            fog_enabled: false,
            ..default()
        })
    });
    c.insert_resource(Bank { shapes, materials });
    for home in [Biome::Desert, Biome::Savanna] {
        for layer in 0..3 {
            for index in 0..[14, 10, 7][layer] {
                let shape = match (home, layer) {
                    (Biome::Desert, 0) => Shards,
                    (Biome::Desert, 1) => Orrery,
                    (Biome::Desert, _) => Halo,
                    (_, 0) => Reef,
                    (_, 1) => Lantern,
                    _ => Bloom,
                };
                c.spawn((
                    shape,
                    Drift { index, layer, home },
                    Transform::default(),
                    Visibility::Hidden,
                ));
            }
        }
    }
}

fn mount(
    mut c: Commands,
    bank: Res<Bank>,
    added: Query<
        (
            Entity,
            &Shape,
            Option<&Drift>,
            Has<crate::render::models::EnvironmentScenery>,
        ),
        Added<Shape>,
    >,
) {
    for (entity, shape, drift, prop) in &added {
        let shade = drift.map_or(usize::from(prop), |d| if d.layer == 0 { 1 } else { 2 });
        c.entity(entity).insert((
            shape.costume(),
            Mesh3d(bank.shapes[shape].clone()),
            MeshMaterial3d(bank.materials[shade].clone()),
            bevy::light::NotShadowCaster,
        ));
    }
}

fn drift(
    clock: Res<LevelClock>,
    map: Res<BiomeMap>,
    fixed: Res<Time<Fixed>>,
    terrain: Res<crate::level::terrain::TerrainProfile>,
    settings: Option<Res<crate::render::graphics::GraphicsSettings>>,
    mut pieces: Query<(&Drift, &mut Transform, &mut Visibility)>,
) {
    let distance = crate::level::timeline::render_distance(Some(&clock), &fixed);
    for (d, mut tr, mut vis) in &mut pieces {
        let layer = d.layer;
        let n = d.index as f32;
        let phase = n * 4.135 + layer as f32 * 2.7;
        let spacing = [6.4, 15., 32.][layer];
        let width = spacing * [14., 10., 7.][layer];
        let x = (spacing * n + phase.sin() * spacing * 0.31 - distance * [0.94, 0.62, 0.25][layer]
            + width * 0.5)
            .rem_euclid(width)
            - width * 0.5;
        let replaced = settings.as_ref().is_some_and(|settings| settings.style.is_modern());
        let amount = if replaced { 0. } else { map.amount(distance + x, d.home) };
        *vis = if amount > 0.01 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if amount <= 0.01 {
            continue;
        }
        let z = [-8., -30., -64.][layer] + phase.cos() * [3., 7., 9.][layer];
        let scale = 0.86 + 0.29 * (phase * 1.72).sin();
        let ground = terrain.ground_y(distance + x);
        let t = distance * 0.19;
        let (y, size, angle) = match (d.home, layer) {
            (Biome::Desert, 2) => (
                7. + 6. * phase.cos() + 1.2 * (phase + t * 0.41).sin(),
                8.7 * scale,
                phase + 0.085 * t,
            ),
            (Biome::Desert, 1) => (ground - 1.6, 1.52 * scale, 0.11 * phase.sin()),
            (Biome::Savanna, 2) => (ground - 2.1, 2.36 * scale, 0.13 * (phase + t * 0.28).sin()),
            (Biome::Savanna, 1) => (
                6.1 + 4.2 * phase.sin() + 1.45 * (phase + t * 0.8).cos(),
                1.86 * scale,
                0.18 * (phase + t * 0.67).sin(),
            ),
            _ => (ground - 0.64, scale * 1.11, 0.12 * (phase + t).sin()),
        };
        *tr = Transform::from_xyz(x, y, z)
            .with_scale(Vec3::splat(size * amount))
            .with_rotation(Quat::from_rotation_z(angle));
        if layer == 1 && d.home == Biome::Savanna {
            let breath = 0.09 * (phase + t * 1.8).sin();
            tr.scale *= Vec3::new(1. - breath, 1. + breath, 1. - breath);
        }
        if layer == 2 && d.home == Biome::Desert {
            tr.rotation = Quat::from_rotation_y(0.65 * phase.sin()) * tr.rotation;
        }
    }
}

fn animate_boss(
    clock: Res<LevelClock>,
    leaders: Query<&crate::boss::herd_leader::HerdLeader>,
    settings: Option<Res<crate::render::graphics::GraphicsSettings>>,
    mut parts: Query<(&Shape, &ChildOf, &mut Transform), Without<Drift>>,
) {
    let modern = settings.is_some_and(|settings| settings.style.is_modern());
    for (shape, parent, mut tr) in &mut parts {
        let angle = match shape {
            Shape::Crown => clock.t * 0.52,
            // The machine's jaws snap instead of turning.
            Shape::Maw if modern => 0.,
            Shape::Maw => clock.t * 0.81,
            Shape::Tendril => match leaders.get(parent.parent()) {
                Ok(leader) => leader.trunk.angle,
                Err(_) => continue,
            },
            _ => continue,
        };
        tr.rotation = Quat::from_rotation_z(angle);
    }
}

pub(crate) fn build(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        Update,
        (mount, animate_boss, drift)
            .chain()
            .run_if(resource_exists::<LevelClock>)
            .run_if(resource_exists::<BiomeMap>)
            .run_if(resource_exists::<crate::level::terrain::TerrainProfile>),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::data::parse_level;

    #[test]
    fn both_outer_rings_have_exclusive_animated_creatures() {
        let levels = [
            include_str!("../../../assets/levels/desert.ron"),
            include_str!("../../../assets/levels/savanna.ron"),
        ];
        for (text, models) in levels.into_iter().zip(NAMES.as_chunks::<8>().0) {
            let data = parse_level(text).unwrap();
            for enemy in data.enemies.values() {
                assert!(models.contains(&enemy.model.as_str()), "{}", enemy.model);
            }
            for &name in models {
                assert!(data.enemies.values().any(|e| e.model == name));
                assert!(!super::super::DEFENDERS.contains(&name));
                let (body, fins) = creature(name);
                for part in [body, fins] {
                    assert!(!part.indices.is_empty());
                    assert!(part.positions.iter().flatten().all(|v| v.is_finite()));
                    assert!(
                        part.indices
                            .iter()
                            .all(|&i| (i as usize) < part.positions.len())
                    );
                }
            }
        }
    }
}
