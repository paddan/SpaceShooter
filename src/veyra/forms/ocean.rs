use super::*;
use crate::{
    core::PlanePos,
    level::{biome::Biome, data::LevelData, timeline::LevelClock},
    render::{terrain_blend::TerrainMaterial, terrain_mesh::TerrainMaterials},
    veyra::Guardian,
};

pub(in crate::veyra) const NAMES: [&str; 7] = [
    "serpent",
    "submarine",
    "cutter",
    "flying_fish",
    "tern",
    "medusa",
    "urchin",
];
const FOAM: Pigment = [0.35, 1.3, 1.45];
const HOT: Pigment = [2.4, 0.07, 0.29];

pub(super) fn creature(name: &str) -> (Form, Form) {
    let (mut body, mut fins) = (Form::default(), Form::default());
    match name {
        "submarine" => {
            body.oval([0., -0.1, 0.], [2.28, 0.59, 0.64], INK);
            body.oval([-0.16, 0.06, 0.], [2.06, 0.43, 0.65], BLUE);
            body.oval([0.24, 0.47, 0.], [0.44, 0.59, 0.37], INK);
            body.oval([0.18, 0.89, 0.27], [0.35, 0.105, 0.16], HOT);
            body.oval([0.29, 1.12, 0.], [0.075, 0.36, 0.09], PEARL);
            body.oval([0.19, 1.46, 0.], [0.19, 0.075, 0.09], GOLD);
            for k in -3..=3 {
                body.bead(
                    Vec3::new(k as f32 * 0.49, 0.09, 0.65),
                    0.105,
                    if k % 2 == 0 { HOT } else { GOLD },
                );
            }
            for s in [-1., 1.] {
                body.pod(
                    Vec3::new(1.86, s * 0.31, 0.),
                    Vec3::new(0.25, 0.53, 0.19),
                    -s * 0.48,
                    CORAL,
                    8,
                );
                fins.oval([2.24, s * 0.32, 0.], [0.12, 0.48, 0.11], PEARL);
            }
        }
        "serpent" => {
            body.oval([0., 0., 0.], [1.12, 0.92, 0.69], INK);
            body.oval([-0.42, 0.34, 0.], [1.16, 0.48, 0.67], JADE);
            body.pod(
                Vec3::new(-0.49, -0.53, 0.),
                Vec3::new(1.04, 0.24, 0.48),
                0.28,
                CORAL,
                12,
            );
            for k in 0..5 {
                let x = -1.27 + k as f32 * 0.25;
                body.oval([x, -0.11, 0.38], [0.072, 0.26, 0.085], PEARL);
            }
            for s in [-1., 1.] {
                fins.pod(
                    Vec3::new(0.64, 0.78 * s, 0.),
                    Vec3::new(0.99, 0.24, 0.18),
                    0.68 * s,
                    GOLD,
                    8,
                );
            }
            body.oval([-0.28, 0.43, 0.65], [0.33, 0.25, 0.15], HOT);
            body.bead(Vec3::new(-0.35, 0.44, 0.81), 0.115, GOLD);
        }
        "cutter" => {
            body.oval([0., -0.42, 0.], [1.68, 0.48, 0.6], INK);
            body.oval([-0.08, -0.27, 0.], [1.77, 0.22, 0.63], CORAL);
            body.oval([0.16, 0., 0.], [0.84, 0.54, 0.49], BLUE);
            body.oval([0.22, 0.51, 0.], [0.12, 0.7, 0.1], PEARL);
            body.bead(Vec3::new(0.22, 1.2, 0.), 0.17, HOT);
            body.oval([0.1, 0.28, 0.36], [0.58, 0.12, 0.17], GOLD);
            body.pod(
                Vec3::new(-1., 0.16, 0.),
                Vec3::new(0.65, 0.11, 0.12),
                -0.42,
                PEARL,
                10,
            );
            for i in 0..8 {
                let x = i as f32 * 0.32;
                fins.oval(
                    [1.3 + x, -0.68, 0.22 * x],
                    [0.53, 0.15 - 0.05 * x, 0.19],
                    FOAM,
                );
            }
        }
        "flying_fish" => {
            body.oval([0.; 3], [1.21, 0.61, 0.47], GOLD);
            for s in [-1., 1.] {
                fins.pod(
                    Vec3::new(1.09, s * 0.36, 0.),
                    Vec3::new(0.64, 0.2, 0.19),
                    s * 0.85,
                    CORAL,
                    8,
                );
                fins.pod(
                    Vec3::new(0.24, s * 0.62, 0.23),
                    Vec3::new(0.87, 0.2, 0.17),
                    s * 0.63,
                    FOAM,
                    8,
                );
            }
        }
        "tern" => {
            body.oval([0.; 3], [1.13, 0.43, 0.4], INK);
            body.oval([-1., 0., 0.], [0.67, 0.14, 0.14], GOLD);
            for s in [-1., 1.] {
                fins.pod(
                    Vec3::new(0., s * 0.68, 0.),
                    Vec3::new(0.31, 0.95, 0.18),
                    s * 0.51,
                    PEARL,
                    8,
                );
                fins.pod(
                    Vec3::new(0.21, s * 1.35, 0.),
                    Vec3::new(0.93, 0.17, 0.11),
                    s * 0.28,
                    HOT,
                    8,
                );
            }
        }
        "medusa" => {
            body.oval([0., 0.28, 0.], [1.06, 0.79, 0.67], MAUVE);
            body.arc(0.97, 0.11, 0.23, 0., PI, HOT);
            for j in -2..=2 {
                let x = j as f32 * 0.34;
                for k in 0..9 {
                    let y = k as f32 * 0.19;
                    fins.bead(
                        Vec3::new(x + 0.15 * (y * 4. + x * 3.).sin(), -0.24 - y, 0.),
                        0.14 - y * 0.045,
                        if k == 8 { FOAM } else { HOT },
                    );
                }
            }
        }
        "urchin" => {
            body.oval([0.; 3], [0.82, 0.82, 0.65], BLUE);
            for i in 0..10 {
                let a = TAU * i as f32 / 10.;
                fins.pod(
                    (Vec2::from_angle(a) * 0.89).extend(0.),
                    Vec3::new(0.54, 0.14, 0.13),
                    a,
                    GOLD,
                    8,
                );
            }
        }
        _ => unreachable!(),
    }
    if !matches!(name, "cutter" | "submarine" | "serpent") {
        body.oval([-0.32, 0., 0.51], [0.41, 0.4, 0.19], HOT);
        body.bead(Vec3::new(-0.4, 0.06, 0.71), 0.17, PEARL);
    }
    (body, fins)
}

#[derive(Component)]
enum Part {
    Shell(f32),
    Heart,
    Arm(f32),
    /// A distant ship, or the wake it leaves.
    Fleet(usize, bool),
    Beacon(usize),
    Rain(usize),
    Spray(usize),
    Surge(usize),
}

impl Part {
    /// What this piece is drawn as in the modern style. The rain falls on
    /// both.
    fn costume(&self) -> Option<Costume> {
        Some(Costume(match self {
            Self::Rain(_) => return None,
            Self::Shell(_) => Some(Prop::LeviathanShell),
            Self::Heart => Some(Prop::LeviathanHeart),
            Self::Arm(_) => Some(Prop::LeviathanLimb),
            Self::Surge(_) => Some(Prop::Surge),
            Self::Fleet(_, false) => Some(Prop::Warship),
            Self::Beacon(_) => Some(Prop::Beacon),
            Self::Fleet(_, true) | Self::Spray(_) => None,
        }))
    }
}

fn setup(
    mut c: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let bright = materials.add(StandardMaterial {
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    let distant = materials.add(StandardMaterial {
        unlit: true,
        base_color: Color::linear_rgb(0.13, 0.28, 0.4),
        ..default()
    });
    let rain_mat = materials.add(StandardMaterial {
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        base_color: Color::srgba(0.73, 0.9, 1., 0.26),
        ..default()
    });
    let mut scale = Form::default();
    scale.oval([0.; 3], [1.13, 1., 0.81], BLUE);
    scale.arc(0.81, 0.13, 0.49, -1.34, 2.68, JADE);
    scale.pod(
        Vec3::new(0.28, 1., 0.),
        Vec3::new(0.28, 0.63, 0.18),
        -0.43,
        CORAL,
        8,
    );
    scale.bead(Vec3::Z * 0.8, 0.24, GOLD);
    c.insert_resource(ScaleMesh(meshes.add(scale.mesh()), bright.clone()));
    let mut add = |part: Part, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>| {
        let costume = part.costume();
        let mut piece = c.spawn((
            part,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Visibility::Hidden,
            Transform::default(),
            bevy::light::NotShadowCaster,
        ));
        if let Some(costume) = costume {
            piece.insert(costume);
        }
    };
    // Tile one rain mesh diagonally, with the seam outside the view.
    let mut rain = Form::default();
    for i in 0..830 {
        let n = i as f32;
        let x = (n * 17.84 + 3. * n.sin()).rem_euclid(80.) - 40.;
        let y = (n * 7.37 + 3. * (n * 8.6).cos()).rem_euclid(30.) - 15.;
        rain.pod(
            Vec3::new(x, y, -1. - n % 7.),
            Vec3::new(0.013, 0.34 + 0.12 * n.sin(), 0.012),
            -0.48,
            PEARL,
            4,
        );
    }
    let rain = meshes.add(rain.mesh());
    for i in 0..2 {
        add(Part::Rain(i), &rain, &rain_mat);
    }
    let mut foam = Form::default();
    for k in 0..24 {
        let v = k as f32 / 24.;
        foam.pod(
            Vec3::new(1.5 * v, 0.23 * (v * 17.).sin() + v * 0.63, 0.),
            Vec3::new(0.26 - 0.18 * v, 0.088, 0.11),
            0.43,
            FOAM,
            6,
        );
    }
    let foam = meshes.add(foam.mesh());
    for i in 0..22 {
        add(Part::Spray(i), &foam, &bright);
    }
    for i in 0..5 {
        add(Part::Surge(i), &foam, &bright);
    }
    let mut heart = Form::default();
    heart.oval([0.; 3], [1.7, 1.64, 0.79], INK);
    heart.arc(1.28, 0.14, 0.67, 0., TAU, HOT);
    heart.oval([0., 0., 0.8], [1., 1., 0.44], GOLD);
    heart.oval([-0.19, 0., 1.22], [0.21, 0.86, 0.12], INK);
    add(Part::Heart, &meshes.add(heart.mesh()), &bright);
    let mut shell = Form::default();
    for i in 0..8 {
        let x = i as f32 * 0.56;
        shell.oval(
            [x - 1.6, 0.24, 0.],
            [0.57, 1.28 - (x - 2.).abs() * 0.32, 0.56],
            if i % 2 == 0 { JADE } else { BLUE },
        );
        shell.oval([x - 1.6, -0.42, 0.38], [0.19, 0.45, 0.18], PEARL);
        shell.bead(Vec3::new(x - 1.6, 0.4, 0.53), 0.13, GOLD);
    }
    let shell = meshes.add(shell.mesh());
    for side in [-1., 1.] {
        add(Part::Shell(side), &shell, &bright);
    }
    let mut arm = Form::default();
    for i in 0..15 {
        let x = i as f32 * 0.31;
        let y = 0.46 * (x * 1.6).sin();
        arm.oval([x, y, 0.], [0.57 - x * 0.07, 0.54 - x * 0.08, 0.36], JADE);
        arm.bead(Vec3::new(x, y, 0.37), 0.15 - x * 0.019, CORAL);
    }
    let arm = meshes.add(arm.mesh());
    for i in -3..=3 {
        add(Part::Arm(i as f32), &arm, &bright);
    }
    let (mut ship, wake) = creature("cutter");
    let mut beacon = Form::default();
    beacon.oval([0., 0., 0.], [1.7, 0.62, 1.4], INK);
    beacon.oval([0., 2., 0.], [0.46, 2.4, 0.46], PEARL);
    beacon.oval([0., 3.9, 0.], [0.76, 0.29, 0.76], CORAL);
    beacon.bead(Vec3::new(0., 4.4, 0.), 0.39, GOLD);
    ship.oval([0.75, 0.58, 0.], [0.1, 1.43, 0.14], BLUE);
    ship.oval([0.75, 1.61, 0.], [0.64, 0.12, 0.15], PEARL);
    let ship = meshes.add(ship.mesh());
    let wake = meshes.add(wake.mesh());
    let beacon = meshes.add(beacon.mesh());
    for i in 0..4 {
        add(Part::Fleet(i, false), &ship, &distant);
        add(Part::Fleet(i, true), &wake, &distant);
        if i < 3 {
            add(Part::Beacon(i), &beacon, &distant);
        }
    }
}

fn animate(
    level: Res<LevelData>,
    clock: Res<LevelClock>,
    eyes: Query<(&Guardian, &PlanePos)>,
    terrain: Res<crate::level::terrain::TerrainProfile>,
    ground: Res<TerrainMaterials>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility)>,
) {
    let ocean = level.biome == Biome::Ocean;
    let eye = eyes.iter().next();
    let blend = if ocean {
        1.
    } else if level.biome == Biome::Maze {
        eye.map_or(0., |(g, _)| (g.dying * 0.65).min(1.))
    } else {
        0.
    };
    let t = clock.t;
    let surface = -5.5;
    let sea = if level.biome == Biome::Caldera {
        Vec4::new(0., t, 0., -1.)
    } else if level.biome == Biome::Abyss {
        Vec4::new(0., t, 0., 1.)
    } else if blend > 0. {
        Vec4::new(
            blend,
            clock.distance * 0.17,
            if ocean {
                0.35 + 0.65 * (t / 4.).clamp(0., 1.) - 0.65 * ((t - 150.) / 90.).clamp(0., 1.)
            } else {
                0.35
            },
            0.,
        )
    } else {
        Vec4::ZERO
    };
    if materials
        .get(&ground.sand)
        .is_some_and(|m| m.extension.sea != sea)
    {
        materials.get_mut(&ground.sand).unwrap().extension.sea = sea;
    }
    for (part, mut tr, mut vis) in &mut parts {
        if !ocean || terrain.dive > 0.08 {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        }
        *tr = match *part {
            Part::Rain(i) => {
                let dy = i as f32 * 30. - (t * 23.).rem_euclid(30.);
                Transform::from_xyz(dy * 0.52, dy, 0.)
            }
            Part::Spray(i) => {
                let d = clock.distance;
                let x = (i as f32 * 1.8 - d).rem_euclid(39.6) - 19.8;
                let y = terrain.ground_y(x + d);
                let scale = ((y + 5.1) * 0.46).clamp(0.01, 1.15);
                Transform::from_xyz(x, y + 0.07, 0.15).with_scale(Vec3::new(
                    -scale,
                    scale * (1. + 0.45 * (t * 12. + x).sin()),
                    scale,
                ))
            }
            Part::Surge(i) => {
                let Some((g, _)) = eye else {
                    *vis = Visibility::Hidden;
                    continue;
                };
                let remaining = 0.96 + i as f32 * 0.68 - g.cycle;
                if !g.turns.is_multiple_of(2)
                    || i >= 3 + g.phase
                    || !(-0.22..0.85).contains(&remaining)
                    || g.dying > 0.
                {
                    *vis = Visibility::Hidden;
                    continue;
                }
                let x = 7. - 5.1 * i as f32;
                Transform::from_xyz(x - 0.7, terrain.ground_y(clock.distance + x) + 0.23, 0.27)
                    .with_scale(Vec3::new(1., (1. - remaining) * 2.7, 1.))
            }
            Part::Fleet(i, _) => {
                let row = (i / 2) as f32;
                let x = (i as f32 * 42. + row * 17. - t * (3.3 - row)).rem_euclid(84.) - 42.;
                Transform::from_xyz(
                    x,
                    surface + 0.59 + 0.09 * (t * 2. + i as f32).sin(),
                    -25. - row * 13.,
                )
                .with_scale(Vec3::splat(0.94 + row * 0.15))
            }
            Part::Beacon(i) => Transform::from_xyz(
                (i as f32 * 36. - t * 3.).rem_euclid(108.) - 54.,
                surface,
                -29.,
            ),
            _ => {
                let Some((g, p)) = eye else {
                    *vis = Visibility::Hidden;
                    continue;
                };
                let scale = (1. - g.dying * 0.28).max(0.001);
                let (offset, angle) = match *part {
                    Part::Arm(i) => (
                        Vec3::new(0.9, i * 0.26, -0.89),
                        i * 0.49 + 0.19 * (t * 3. + i).sin(),
                    ),
                    Part::Shell(s) => (
                        Vec3::new(0., s * if g.open { 2.1 } else { 0.52 }, 1.88),
                        if s > 0. { 0. } else { PI },
                    ),
                    _ => (Vec3::ZERO, 0.),
                };
                Transform::from_translation(p.curr.extend(0.) + offset * scale)
                    .with_rotation(Quat::from_rotation_z(angle))
                    .with_scale(Vec3::splat(scale))
            }
        };
        *vis = Visibility::Inherited;
    }
}

#[derive(Resource)]
struct ScaleMesh(Handle<Mesh>, Handle<StandardMaterial>);
#[derive(Component)]
struct Link(usize);

fn attach_spines(
    mut c: Commands,
    kit: Res<ScaleMesh>,
    heads: Query<(Entity, &crate::veyra::ocean::Spine), Added<crate::veyra::ocean::Spine>>,
) {
    for (id, spine) in &heads {
        for i in 0..spine.0.len() {
            c.spawn((
                ChildOf(id),
                Link(i),
                Costume(Some(Prop::SerpentLink)),
                Mesh3d(kit.0.clone()),
                MeshMaterial3d(kit.1.clone()),
                Transform::default(),
                bevy::light::NotShadowCaster,
            ));
        }
    }
}

fn pose_spines(
    heads: Query<(&crate::veyra::ocean::Spine, &PlanePos, &Transform), Without<Link>>,
    mut links: Query<(&ChildOf, &Link, &mut Transform)>,
) {
    for (parent, link, mut tr) in &mut links {
        let Ok((spine, pos, head)) = heads.get(parent.parent()) else {
            continue;
        };
        let i = link.0;
        let p = spine.0[i];
        let prev = if i == 0 { pos.curr } else { spine.0[i - 1] };
        let inverse = head.rotation.inverse();
        tr.translation = inverse * (p - pos.curr).extend(-0.15 - i as f32 * 0.015);
        tr.rotation = inverse * Quat::from_rotation_z((p - prev).to_angle());
        tr.scale = Vec3::splat(crate::veyra::ocean::segment_size(i));
    }
}

pub(in crate::veyra) fn build(app: &mut App) {
    app.add_systems(Update, (attach_spines, pose_spines).chain());
    app.add_systems(Startup, setup).add_systems(
        Update,
        animate
            .run_if(resource_exists::<LevelData>)
            .run_if(resource_exists::<LevelClock>),
    );
}
