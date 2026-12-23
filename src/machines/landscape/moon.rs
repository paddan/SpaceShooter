//! Moon Attack: the yards and mirrors that feed the thing inside the moon.
//! They fall behind once the moon itself fills the picture.

use super::*;

pub const ROWS: [Row; 3] = [
    Row {
        z: (-20., -28.),
        spacing: 48.,
        parallax: 0.7,
        order: &["mirror", "tug", "relay", "ore_net", "tug", "array"],
        scale: (0.75, 1.),
        base: Base::Height(-9.5, 9.),
        turn: 0.45,
    },
    Row {
        z: (-42., -56.),
        spacing: 74.,
        parallax: 0.5,
        order: &["yard", "broken_ring", "refinery"],
        scale: (0.9, 1.1),
        base: Base::Height(-13., -5.),
        turn: 0.4,
    },
    Row {
        z: (-84., -104.),
        spacing: 80.,
        parallax: 0.25,
        order: &["refinery", "mirror", "yard"],
        scale: (1., 1.4),
        base: Base::Height(-22., 20.),
        turn: 0.4,
    },
];

pub fn piece(name: &str) -> Option<Piece> {
    let mut p = Piece::default();
    match name {
        "mirror" => {
            // It throws sunlight into the shafts on the dark side.
            p.moving(Works, [0.; 3], Motion::Scan { amp: 0.4, rate: 0.12 }, |h| {
                around_ring(h, 6, |h| {
                    h.prism(&[(1., -1.5), (4.2, -2.3), (4.2, 2.3), (1., 1.5)], 0.06, 0.05, 0.03, PANEL);
                });
                h.tube([0., 0., -0.8], [0., 0., 0.8], 0.9, 0.7, 12, WALL);
                h.lamp([0., 0., 0.82], (0.3, 0.3), CYAN);
            });
        }
        "tug" => {
            p.moving(Works, [0.; 3], Motion::Shuttle { travel: Vec3::new(1.4, 0.3, 0.), rate: 0.05 }, |h| {
                h.prism(&[(-2.2, 0.), (-1.6, 0.6), (1.2, 0.6), (1.6, 0.), (1.2, -0.6), (-1.6, -0.6)], 0.6, 0.14, 0.2, WALL);
                h.lamp([-1.2, 0.2, 0.61], (0.4, 0.05), WHITE);
                h.lamp([0.4, 0., 0.61], (0.6, 0.03), CYAN);
                h.tube([1.6, 0., 0.], [5., 0.3, 0.], 0.04, 0.04, 5, PANEL);
            });
            p.moving(Rock, [6.4, 0.4, 0.], Motion::Turn(0.09), |h| {
                h.tube([0., -1.2, 0.], [0., 0., 0.], 0.7, 1.5, 7, SHADE);
                h.tube([0., 0., 0.], [0., 1.3, 0.], 1.5, 0.5, 7, SHADE);
            });
        }
        "ore_net" => {
            p.moving(Rock, [0.; 3], Motion::Turn(0.06), |h| {
                for i in 0..9 {
                    let at = Vec3::new(5. * (chance(i, 1500) - 0.5), 3.4 * (chance(i, 1501) - 0.5), 3. * (chance(i, 1502) - 0.5));
                    let r = 0.35 + 0.6 * chance(i, 1503);
                    h.with(Transform::from_translation(at).with_rotation(Quat::from_rotation_z(i as f32)), |h| {
                        h.tube([0., -r, 0.], [0., 0., 0.], r * 0.5, r, 6, SHADE);
                        h.tube([0., 0., 0.], [0., r, 0.], r, r * 0.4, 6, SHADE);
                    });
                }
            });
            p.add(Works, |h| {
                for y in [-2.3, 2.3] {
                    h.plate([0., y, 0.], [3.6, 0.12, 0.12], 0.02, PANEL);
                    h.lamp([0., y, 0.13], (3., 0.03), CYAN);
                }
                for x in [-3.6, 3.6] {
                    h.plate([x, 0., 0.], [0.16, 2.4, 0.3], 0.04, WALL);
                }
            });
        }
        "refinery" => {
            p.add(Works, |h| {
                h.prism(&[(-9., -1.), (-7., 1.6), (7., 1.6), (9., -1.), (5., -2.4), (-5., -2.4)], 2.6, 0.4, 0.6, WALL);
                lights(h, (-6., -0.4), (17, 3), (0.72, 0.6), 2.61, 1510, CYAN);
                for (x, top) in [(-4.6, 6.4), (-1., 8.6), (3., 5.4)] {
                    h.tube([x, 1.4, 0.], [x, top, 0.], 1.2, 1.2, 14, PANEL);
                    h.tube([x, top, 0.], [x, top + 0.8, 0.], 1.2, 0.3, 14, WALL);
                    h.lamp([x, top - 1., 1.21], (0.5, 0.05), WHITE);
                }
                h.tube([0., -2.4, 0.], [0., -9., 0.], 0.3, 0.1, 8, PANEL);
                h.plate([0., -9.2, 0.], [0.14, 0.14, 0.14], 0.02, blink(WHITE, 0.2));
            });
        }
        _ => return orbit::piece(name),
    }
    Some(p)
}

/// The same shape turned to `count` places around the middle.
fn around_ring(h: &mut Hull, count: usize, build: impl Fn(&mut Hull)) {
    for i in 0..count {
        h.with(Transform::from_rotation(Quat::from_rotation_z(i as f32 * TAU / count as f32)), |h| build(h));
    }
}
