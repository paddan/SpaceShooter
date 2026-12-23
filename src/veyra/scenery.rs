//! A fixed pool of scenery. All poses are functions of level time, so a
//! checkpoint jump needs no simulation of earlier evacuations.
use super::{Attack, Guardian, Warning, forms};
use crate::machines::{Costume, Prop};
use crate::level::{biome::Biome, data::LevelData, timeline::LevelClock};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::PI;

#[derive(Clone, Copy)]
enum HousePart {
    Body,
    Windows,
    Bell,
    Root(i32),
    Basin,
}
#[derive(Component)]
enum Piece {
    Spire(usize),
    Blade(usize),
    Heart,
    Ring(usize),
    Skyline(usize),
    Pier(usize),
    Dock(usize),
    House(usize, HousePart),
    Train(usize),
    Shell(usize),
    Eye,
    Cue(Attack, usize),
    Lock(usize),
}
impl Piece {
    /// What this piece is drawn as in the modern style.
    fn costume(&self) -> Costume {
        const HOUSES: [(Prop, Prop); 3] =
            [(Prop::HouseA, Prop::WindowsA), (Prop::HouseB, Prop::WindowsB), (Prop::HouseC, Prop::WindowsC)];
        Costume(Some(match *self {
            Self::Spire(_) => Prop::Spire,
            Self::Blade(_) => Prop::PulseBlade,
            Self::Heart => Prop::PulseHeart,
            Self::Ring(_) => Prop::Ring,
            Self::Skyline(_) => Prop::Skyline,
            Self::Pier(_) => Prop::Quay,
            Self::Dock(i) => HOUSES[i % 3].0,
            Self::House(i, HousePart::Body) => HOUSES[i % 3].0,
            Self::House(i, HousePart::Windows) => HOUSES[i % 3].1,
            Self::House(_, HousePart::Bell) => Prop::Lift,
            Self::House(_, HousePart::Root(_)) => Prop::Jet,
            Self::House(_, HousePart::Basin) => Prop::Pad,
            Self::Train(_) => Prop::Carriage,
            Self::Shell(i) => [Prop::ShellA, Prop::ShellB, Prop::ShellC][i],
            Self::Eye => Prop::Eye,
            Self::Cue(Attack::Wings, _) => Prop::CueArc,
            Self::Cue(..) | Self::Lock(_) => Prop::Cue,
        }))
    }
}
#[derive(Resource)]
struct CityKit {
    opaque: Handle<StandardMaterial>,
    glass: Handle<StandardMaterial>,
    distant: Handle<StandardMaterial>,
    middle: Handle<StandardMaterial>,
    pieces: Vec<(Handle<Mesh>, Piece)>,
}

fn setup(
    mut c: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let opaque = materials.add(StandardMaterial {
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    c.insert_resource(super::DefenderModels::bake(&mut meshes, opaque.clone()));
    let glass = materials.add(StandardMaterial {
        unlit: true,
        base_color: Color::srgba(0.7, 1., 1., 0.24),
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    let mut subdued = |amount: f32| {
        materials.add(StandardMaterial {
            base_color: Color::linear_rgb(amount * 0.68, amount * 0.84, amount),
            unlit: true,
            fog_enabled: false,
            ..default()
        })
    };
    let distant = subdued(0.18);
    let middle = subdued(0.54);
    let mut pieces = Vec::new();
    let mut bake = |form: forms::Form| meshes.add(form.mesh());
    let spire = bake(forms::spire());
    for i in 0..36 {
        pieces.push((spire.clone(), Piece::Spire(i)));
    }
    let blade = bake(forms::pulse(true));
    for i in 0..8 {
        pieces.push((blade.clone(), Piece::Blade(i)));
    }
    pieces.push((bake(forms::pulse(false)), Piece::Heart));
    let ring = bake(forms::ring());
    for i in 0..4 {
        pieces.push((ring.clone(), Piece::Ring(i)));
    }
    let bodies: Vec<_> = (0..3)
        .map(|i| {
            (
                bake(forms::habitat(i, false)),
                bake(forms::habitat(i, true)),
            )
        })
        .collect();
    let bell = bake(forms::bell());
    let root = bake(forms::root());
    let basin = bake(forms::basin());
    for i in 0..54 {
        let (body, windows) = &bodies[i % 3];
        let mut add =
            |mesh: &Handle<Mesh>, part| pieces.push((mesh.clone(), Piece::House(i, part)));
        add(body, HousePart::Body);
        add(windows, HousePart::Windows);
        add(&bell, HousePart::Bell);
        if i < 18 {
            add(&basin, HousePart::Basin);
            for j in -2..=2 {
                add(&root, HousePart::Root(j));
            }
        }
    }
    let skyline = bake(forms::skyline());
    let pier = bake(forms::quay());
    for i in 0..4 {
        pieces.push((skyline.clone(), Piece::Skyline(i)));
    }
    for i in 0..9 {
        pieces.push((pier.clone(), Piece::Pier(i)));
    }
    for i in 0..27 {
        pieces.push((bodies[i % 3].0.clone(), Piece::Dock(i)));
    }
    let train = bake(forms::carriage());
    for i in 0..13 {
        pieces.push((train.clone(), Piece::Train(i)));
    }
    for i in 0..3 {
        pieces.push((bake(forms::shell(i)), Piece::Shell(i)));
    }
    pieces.push((bake(forms::pupil()), Piece::Eye));
    let thread = bake(forms::signal(false));
    let arc = bake(forms::signal(true));
    for i in 0..3 {
        pieces.push((thread.clone(), Piece::Cue(Attack::Roots, i)));
    }
    for i in 0..2 {
        pieces.push((thread.clone(), Piece::Cue(Attack::Portcullis, i)));
        pieces.push((arc.clone(), Piece::Cue(Attack::Wings, i)));
    }
    for i in 0..9 {
        pieces.push((thread.clone(), Piece::Cue(Attack::Divers, i)));
    }
    for i in 0..12 {
        pieces.push((thread.clone(), Piece::Lock(i)));
    }
    c.insert_resource(CityKit {
        opaque,
        distant,
        middle,
        glass,
        pieces,
    });
}

fn mount(
    mut c: Commands,
    level: Res<LevelData>,
    mut kit: ResMut<CityKit>,
    mut parts: Query<&mut Visibility, With<Piece>>,
) {
    if !level.is_changed() {
        return;
    }
    let active = level.biome.is_veyra();
    if !active {
        for mut v in &mut parts {
            *v = Visibility::Hidden;
        }
        return;
    }
    let mut count = 0;
    let CityKit {
        opaque,
        distant,
        middle,
        glass,
        pieces,
    } = &mut *kit;
    for (mesh, part) in pieces.drain(..) {
        let mat = match part {
            Piece::House(_, HousePart::Bell) => glass.clone(),
            Piece::Spire(24..) | Piece::House(18.., _) => distant.clone(),
            Piece::Spire(_) | Piece::Train(_) | Piece::House(2.., _) | Piece::Dock(_) => {
                middle.clone()
            }
            _ => opaque.clone(),
        };
        c.spawn((
            part.costume(),
            part,
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
        ));
        count += 1;
    }
    debug!("Mounted {count} parts of Veyra");
}

fn ease(x: f32) -> f32 {
    let u = x.clamp(0., 1.);
    u * u * (3. - 2. * u)
}
fn pose(p: Vec3, s: f32, a: f32) -> Transform {
    Transform::from_translation(p)
        .with_scale(Vec3::splat(s))
        .with_rotation(Quat::from_rotation_z(a))
}
// Front-row houses have a shared launch clock in simulation and rendering.
fn front_x(i: usize, t: f32) -> f32 {
    (i as f32 * 7.9 - 4.6 * t + 35.55).rem_euclid(71.1) - 35.55
}
pub(super) fn front_age(i: usize, t: f32) -> f32 {
    (15. - front_x(i, t)) / 4.6
}
pub(super) fn front_active(i: usize, t: f32) -> bool {
    t < 165. || (i % 3 == 2 && t < 232.)
}
pub(super) fn socket(i: usize, port: i32, t: f32, d: f32) -> Option<Vec2> {
    let body = house(i, HousePart::Body, t, 0.)?;
    let p = body.transform_point(Vec3::new(port as f32 * 1.48, 0.17, 1.52));
    Some(p.truncate() * d / (d - p.z))
}
fn house(i: usize, part: HousePart, t: f32, exit: f32) -> Option<Transform> {
    let n = i as f32;
    let far = i >= 18;
    let row = if far { (i - 18) / 12 } else { i / 9 };
    let z = if far {
        -34. - row as f32 * 9.
    } else {
        -6. - row as f32 * 12.
    };
    let speed = if far {
        0.65 + 0.22 * row as f32
    } else {
        4.6 - row as f32 * 2.35
    };
    let gap = if far { 7.2 } else { 7.9 };
    let span = gap * if far { 12. } else { 9. };
    let special = i == 0;
    let x = if special {
        12. - (t - 18.) * 2.2
    } else if i < 9 {
        front_x(i, t)
    } else {
        (n * gap + row as f32 * 3.1 - speed * t + span * 0.5).rem_euclid(span) - span * 0.5
    };
    let mut scale = if far {
        0.78 + 0.18 * (n * 45.).sin()
    } else {
        1. + 0.26 * (n * 3.41).cos()
    };
    let mut ground = Vec3::new(
        x,
        -5.1 + if far {
            -0.7 + 0.6 * (n * 7.).sin()
        } else {
            0.3 * (n * 2.).cos()
        },
        z,
    );
    if i == 0 && exit == 0. {
        scale = 1.38;
    }
    let mut lift_time = if special {
        t - 18.
    } else if far {
        let start = 46. + (n * 8.55).rem_euclid(21.);
        if t < start {
            t - start
        } else {
            (t - start).rem_euclid(27.)
        }
    } else {
        // At each pass the wave spreads across the row from the right.
        if t < 45. {
            -10.
        } else if i < 9 {
            front_age(i, t).min(t - 45.)
        } else {
            ((15. - x) / speed).min(t - 45.)
        }
    };
    if i == 1 && t > 201. {
        // The final broadside crosses close behind the play plane.
        ground = Vec3::new(1. - (t - 210.) * 5., -2. + (t - 210.) * 0.72, -5.);
        scale = 3.45;
        lift_time = t - 209.;
    }
    if special && exit > 0. {
        ground = Vec3::new(23. - exit * 10., 2. + (exit * 1.6).sin(), -4.);
        lift_time = 0.;
        scale = 1.65;
    } else if t > 165.
        && i > 1
        && (i >= 9 || !front_active(i, t))
        && !matches!(part, HousePart::Basin)
    {
        // Vacate the last gardens in a wave, leaving the sockets behind.
        lift_time = lift_time.max(t - 165. - (n * 8.15).rem_euclid(9.));
    } else if t > 235. && !matches!(part, HousePart::Basin) {
        return None;
    }
    if matches!(part, HousePart::Basin) {
        if special || i == 1 && t > 201. {
            return None;
        }
        return Some(pose(ground + Vec3::Y * 0.26, scale, 0.));
    }
    let age = lift_time.max(0.);
    let u = ease(age / 3.);
    let mut p = ground
        + Vec3::new(
            u * (age * 1.4 + n).sin(),
            age * (1.9 + 0.34 * (n * 4.).sin()) * u,
            -age * 1.5,
        );
    if far {
        p.x += 0.7 * age;
        scale *= ease((t - 45.).max(0.) / 3.).max(0.88);
        if age > 6. {
            let a = (n * 1.62).rem_euclid(PI);
            let dock =
                ring_pose(t, 0., 0.).transform_point((Vec2::from_angle(a) * 0.88).extend(0.));
            let progress = ease((age - 6.) / 7.);
            p = p.lerp(dock, progress);
            scale *= 1. - 0.999 * progress;
            if progress >= 1. {
                return None;
            }
        }
    }
    if p.y > 25. || p.x.abs() > 49. {
        return None;
    }
    let tilt = u * 0.16 * (age * 1.65 + n).sin();
    // The last garden banks to show its underside and illuminated bays.
    let bank = if i == 1 && t > 201. {
        0.28 * (t - 210.).cos()
    } else {
        0.
    };
    let mut tr = pose(p, scale, tilt);
    tr.rotate_local_x(bank);
    match part {
        HousePart::Body => {}
        HousePart::Windows => {
            if (-0.8..1.6).contains(&lift_time) && exit == 0. && !(i == 1 && t > 201.) {
                return None;
            }
        }
        HousePart::Bell => {
            if age <= 0. && exit == 0. {
                return None;
            }
            tr.scale *= Vec3::new(1., (0.74 + 0.15 * (age * 3.6).sin()) * ease(age + exit), 1.);
            tr.translation.y += 1.24 * scale;
        }
        HousePart::Root(j) => {
            let a = j as f32;
            tr.translation.x += a * 0.91 * scale;
            tr.rotation = Quat::from_rotation_z(0.16 * a + 0.28 * (t * 2.4 + a + n).sin());
            tr.scale.y *= 0.68 + 0.26 * (age * 3.6 + a).cos();
        }
        HousePart::Basin => unreachable!(),
    }
    Some(tr)
}

pub(super) fn train_position(x: f32, s: f32) -> Vec3 {
    let arc = x * 0.085 + s * 0.42;
    let y = 6.9 + 2.55 * arc.sin() + ease((s - 43.) / 12.) * 2.;
    Vec3::new(x, y, -15. - 4. * arc.cos())
}

fn train(i: usize, t: f32) -> Option<Transform> {
    if !(101.0..236.0).contains(&t) {
        return None;
    }
    let s = t - 105.;
    let x = (i as f32 * 5.6 - s * 6. + 36.).rem_euclid(72.8) - 36.;
    let arc = x * 0.085 + s * 0.42;
    let p = train_position(x, s);
    Some(pose(
        p,
        ease((t - 101.) / 4.) * ease((236. - t) / 6.),
        0.22 * arc.cos(),
    ))
}

fn signal(attack: Attack, i: usize, u: f32, height: f32, end: f32) -> Transform {
    let k = i as f32;
    match attack {
        Attack::Portcullis => {
            let sign = if i == 0 { 1. } else { -1. };
            pose(
                Vec3::new(13. - 2. * u, height + sign * 1.1, -0.3),
                0.65 + u,
                PI / 2.,
            )
        }
        Attack::Roots => {
            let h = 0.25 + u * 1.65;
            let mut tr = pose(
                Vec3::new(9.5 + (k - 1.) * 0.8, -5.1 + h, -0.6),
                1.,
                (1. - k) * 0.22,
            );
            tr.scale.y = h;
            tr
        }
        Attack::Wings => {
            let sign = if i == 0 { 1. } else { -1. };
            pose(
                Vec3::new(14., height + sign * u * 1.45, -0.6),
                1.05,
                if i == 0 { 0. } else { PI },
            )
        }
        Attack::Divers => {
            let mut tr = pose(
                (super::launch_point(end) + Vec2::new(k - 8., 0.22 * ((k - 8.) * 0.7).sin()))
                    .extend(-0.8),
                0.4 + 0.55 * (1. - (k - 8. * u).abs()).max(0.),
                0.,
            );
            tr.scale.y *= 0.77;
            tr
        }
    }
}

fn ring_pose(t: f32, exit: f32, rotation: f32) -> Transform {
    let u = ease(t / 235.);
    pose(
        Vec3::new(17. - 11. * u, 7. - 4. * u, -57. + 12. * u),
        7.2 + 11.5 * u + exit * 6.,
        0.006 * t + rotation,
    )
}

fn animate(
    terrain: Res<crate::level::terrain::TerrainProfile>,
    clock: Res<LevelClock>,
    current: Res<crate::level::timeline::CurrentLevel>,
    level: Res<LevelData>,
    eyes: Query<(&Guardian, &crate::core::PlanePos)>,
    warnings: Query<&Warning>,
    divers: Query<(&crate::enemies::Enemy, &crate::enemies::EnemyBehaviour)>,
    mut parts: Query<(&Piece, &mut Transform, &mut Visibility)>,
) {
    if !level.biome.is_veyra() {
        return;
    }
    let maze = level.biome == Biome::Maze;
    let city = level.biome == Biome::City || maze;
    let t = clock.t;
    // When arriving in flight the first homes come in from the right.
    // Direct start and checkpoint previews begin inside the district.
    let entry = if current.origin > 0. && !maze {
        1. - ease(t / 6.)
    } else {
        0.
    };
    let eye = eyes.iter().next();
    let exit = eye.map_or(0., |(g, _)| g.dying);
    let rotation = eye.map_or(0., |(g, _)| {
        if g.phase == 2 {
            PI * ease(g.elapsed / 3.)
        } else {
            0.
        }
    });
    let lock = divers.iter().find_map(|(e, b)| {
        if e.def_id == "diver"
            && e.age < 0.72
            && let crate::enemies::PathDef::FromDepth { then, .. } = &b.path
            && let crate::enemies::PathDef::Curve { to, .. } = **then
        {
            return Some(e.spawn.y + to.y);
        }
        None
    });
    for (piece, mut tr, mut vis) in &mut parts {
        let next = match *piece {
            _ if maze && t > 14. => None,
            Piece::Spire(i) if city => {
                let row = i / 12;
                let side = if row == 1 { -1. } else { 1. };
                let n = i as f32;
                let spacing = [6., 7., 9.][row];
                let speed = [3.7, 2.6, 1.3][row];
                let x = (n * spacing - speed * t).rem_euclid(12. * spacing) - 6. * spacing;
                let rise = if row == 1 {
                    ease((t - 40.) / 10.)
                } else {
                    1. - entry
                };
                let retreat = ease((t - 162.) / 20.);
                let y =
                    if row == 1 { 18. } else { -10. } - side * (14. * (1. - rise) + 6. * retreat);
                let mut tower = pose(
                    Vec3::new(x, y, [-17., -24., -42.][row]),
                    1.,
                    if row == 1 { PI } else { 0. },
                );
                tower.scale.y = 0.65 + 0.53 * (n * 4.7).sin().abs() + 0.42 * row as f32;
                Some(tower)
            }
            Piece::Ring(i) if city => {
                let n = i as f32;
                let inward = ease((t - 155.) / 75.);
                let x = (n - 1.5) * 21. * (1. - inward);
                let r = 8. + n * 3. + inward * (4. + n) + exit * 6.;
                Some(pose(
                    Vec3::new(x, 3. + 5. * (n * 3.).cos() * (1. - inward), -66. + n * 5.),
                    r,
                    t * (0.03 + n * 0.012),
                ))
            }
            Piece::Heart if city => eye.and_then(|(g, p)| {
                g.open
                    .then(|| pose(p.curr.extend(-0.75), 1. + 0.06 * (t * 12.).sin(), t * 1.6))
            }),
            Piece::Blade(i) if city => eye.map(|(g, p)| {
                let a = i as f32 * PI / 4. + t * 0.85;
                let d = if g.open { 1.5 } else { 0. };
                let offset = Vec2::from_angle(a).perp() * (d + exit * 6.);
                pose((p.curr + offset).extend(-0.65), 1. - ease(exit / 3.), a)
            }),
            Piece::Spire(_) | Piece::Heart | Piece::Blade(_) => None,
            Piece::House(..) | Piece::Dock(_) | Piece::Eye | Piece::Shell(_) if city => None,
            Piece::Ring(i) => {
                if i == 0 {
                    Some(ring_pose(t, exit, rotation))
                } else if exit > 0. {
                    Some(pose(
                        Vec3::new(-34. + i as f32 * 16., (i as f32 * 4.).cos() * 9., -76.),
                        (5. + i as f32 * 2.) * ease(exit / 2.),
                        -t * 0.06,
                    ))
                } else {
                    None
                }
            }
            Piece::Dock(i) => {
                let a = i as f32 * 2.4;
                let scale = ease((t - 57. - i as f32 * 6.) / 4.);
                let ring = ring_pose(t, exit, rotation);
                let center = ring.transform_point((Vec2::from_angle(a) * 0.931).extend(0.05));
                (scale > 0.).then(|| {
                    pose(
                        center,
                        scale * ring.scale.x * 0.032,
                        a + PI * 0.5 + 0.006 * t + rotation,
                    )
                })
            }
            Piece::Skyline(i) => {
                let x = (48. * i as f32 - 0.41 * t + 96.).rem_euclid(192.) - 96.;
                let orbit = Quat::from_rotation_z(rotation);
                let mut tr = pose(
                    orbit * Vec3::new(x, -7.3 - 11. * ease(rotation / PI), -70.),
                    1.,
                    rotation,
                );
                tr.scale.y = 1.25 + ease(t / 160.) * 0.58;
                Some(tr)
            }
            Piece::Pier(i) => {
                let x = (8. * i as f32 - clock.distance + 36.).rem_euclid(72.) - 36.;
                let y = terrain.ground_y(clock.distance + x);
                Some(pose(Vec3::new(x, y, -0.46), 1., 0.))
            }
            Piece::House(i, part) => house(i, part, t, exit),
            Piece::Train(i) => train(i, t),
            Piece::Cue(a, i) => warnings.iter().find(|w| w.attack == a).map(|w| {
                signal(
                    a,
                    i,
                    ((t - w.start) / a.windup()).clamp(0., 1.),
                    w.height,
                    w.start + a.windup(),
                )
            }),
            Piece::Lock(i) => {
                lock.map(|y| pose(Vec3::new(-14. + i as f32 * 2.4, y, -0.3), 0.32, PI / 2.))
            }
            Piece::Shell(i) => eye.and_then(|(g, p)| {
                let phase = 2 - i;
                if g.phase > phase + 1 {
                    return None;
                }
                let away = if exit > 0. {
                    ease(exit / 2.)
                } else if g.phase > phase {
                    ease(g.elapsed / 2.)
                } else {
                    0.
                };
                if away >= 1. {
                    return None;
                }
                let center = p
                    .curr
                    .extend(-1.6 - i as f32 * 0.68)
                    .lerp(Vec3::new(6., 15., -42.), away);
                Some(pose(
                    center,
                    1. - 0.81 * away,
                    t * if i == 1 { -0.24 } else { 0.16 } + away * PI,
                ))
            }),
            Piece::Eye => eye.map(|(g, p)| {
                let mut tr = pose(p.curr.extend(-0.88), 1. - ease(exit / 2.) * 0.999, 0.);
                tr.scale.y *= if g.open { 1. } else { 0.105 };
                tr
            }),
        };
        if let Some(mut next) = next {
            match piece {
                Piece::House(..) | Piece::Pier(_) => next.translation.x += entry * 69.,
                Piece::Skyline(_) => next.translation.y -= entry * 16.,
                Piece::Ring(0) if !city => next.translation.y -= entry * 25.,
                _ => {}
            }
            *tr = next;
            if *vis != Visibility::Inherited {
                *vis = Visibility::Inherited;
            }
        } else if *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
    }
}

pub(super) fn build(app: &mut App) {
    if app.get_sub_app(bevy::render::RenderApp).is_none() {
        return;
    }
    super::frontier::build(app);
    forms::ocean::build(app);
    forms::abyss::build(app);
    forms::caldera::build(app);
    forms::orbit::build(app);
    forms::moon::build(app);
    app.add_systems(Startup, setup).add_systems(
        Update,
        (mount, animate, forms::animate_fins)
            .chain()
            .run_if(resource_exists::<LevelData>),
    );
}
