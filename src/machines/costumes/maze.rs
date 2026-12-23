//! The inside of the machine: the walls of the Labyrinth and the mind that
//! draws them.

use super::*;
use crate::machines::parts::{CYAN, PANEL, WALL, WHITE, lights};

const DEEP: crate::machines::hull::Tone = crate::machines::hull::paint(0.022, 0.026, 0.032);

/// One unit of wall. The lit edge is where it begins to hurt.
pub fn rail(p: &mut Piece) {
    p.add(Stuff::Works, |h| {
        h.plate([0., -9., -0.2], [0.5, 8.98, 0.2], 0., DEEP);
        for (top, low, z, tone) in [(-0.2, -1.05, 0.2, WALL), (-1.15, -3.6, 0.12, PANEL), (-3.72, -6.4, 0.2, WALL), (-6.5, -12., 0.1, PANEL), (-12.1, -17.9, 0.2, WALL)] {
            h.plate([0., (top + low) * 0.5, z * 0.5], [0.482, (top - low) * 0.5, z * 0.5 + 0.04], 0.03, tone);
        }
        // Vents, and the pipe behind them.
        for i in 0..3 {
            h.plate([0., -1.6 - i as f32 * 0.42, 0.165], [0.34, 0.06, 0.02], 0., DEEP);
        }
        h.plate([0., -3.66, 0.2], [0.5, 0.05, 0.12], 0., DEEP);
        h.lamp([0.32, -5., 0.245], (0.03, 0.3), CYAN.map(|c| c * 0.45));
        h.plate([0., -0.1, 0.16], [0.5, 0.1, 0.18], 0.02, PANEL);
        h.plate([0., -0.035, 0.2], [0.5, 0.035, 0.17], 0., CYAN);
    });
}

/// One unit of the islands that split a corridor. Its height is stretched.
pub fn divider(p: &mut Piece) {
    p.add(Stuff::Works, |h| {
        h.plate([0., -0.5, 0.], [0.5, 0.5, 0.2], 0., DEEP);
        h.plate([0., -0.54, 0.16], [0.47, 0.4, 0.1], 0.02, WALL);
        h.plate([0., -0.6, 0.27], [0.12, 0.26, 0.01], 0., PANEL);
        h.plate([0., -0.04, 0.2], [0.5, 0.04, 0.17], 0., WHITE);
    });
}

/// 12 units of the back wall: memory from floor to roof.
pub fn vault(p: &mut Piece) {
    p.add(Stuff::Works, |h| {
        h.plate([0., 0., -0.4], [6.05, 17., 0.3], 0., DEEP);
        for (i, x) in [-4.55, -1.52, 1.52, 4.55].into_iter().enumerate() {
            for k in 0..7 {
                let y = k as f32 * 4.8 - 14.4;
                h.plate([x, y, 0.], [1.36, 2.2, 0.16], 0.08, if (i + k) % 3 == 0 { PANEL } else { WALL });
                if (i + k * 2) % 5 != 0 {
                    lights(h, (x - 1., y - 1.7), (6, 8), (0.4, 0.46), 0.17, (970 + i * 13 + k) as u32, CYAN.map(|c| c * 0.42));
                } else {
                    h.lamp([x, y, 0.17], (0.03, 1.6), WHITE.map(|c| c * 0.4));
                }
            }
        }
        // Coolant mains between the shafts.
        for x in [-6., 6.] {
            h.tube([x, -17., 0.3], [x, 17., 0.3], 0.34, 0.34, 12, PANEL);
            for k in 0..9 {
                let y = k as f32 * 4. - 16.;
                h.tube([x, y, 0.3], [x, y + 0.4, 0.3], 0.44, 0.44, 12, WALL);
            }
        }
        for y in [-6.6, 6.6] {
            h.tube([-6.05, y, 0.45], [6.05, y, 0.45], 0.2, 0.2, 10, PANEL);
            h.lamp([0., y + 0.5, 0.2], (6., 0.02), CYAN.map(|c| c * 0.6));
        }
    });
}

/// A fan that has turned for longer than anyone was alive to hear it.
pub fn fan(p: &mut Piece) {
    p.add(Stuff::Works, |h| {
        h.ring(3.5, 0.3, 0.4, 0., TAU, WALL);
        h.with(Transform::from_xyz(0., 0., 0.38), |h| {
            h.ring(3.16, 0.014, 0.02, 0., TAU, CYAN.map(|c| c * 0.4));
        });
        around(h, 12, |h, _| {
            h.plate([3.76, 0., 0.], [0.16, 0.3, 0.34], 0.05, PANEL);
        });
        around(h, 9, |h, _| {
            h.with(Transform::from_rotation(Quat::from_rotation_x(0.5)), |h| {
                h.prism(&[(0.5, -0.12), (1.6, -0.5), (3.02, -0.56), (3.02, 0.1), (1.7, 0.24), (0.5, 0.18)], 0.05, 0.03, 0.03, PANEL);
            });
        });
        h.tube([0., 0., -0.3], [0., 0., 0.5], 0.72, 0.5, 12, WALL);
        h.with(Transform::from_xyz(0., 0., 0.51), |h| {
            h.ring(0.34, 0.02, 0.02, 0., TAU, CYAN.map(|c| c * 0.5));
        });
    });
}

/// The Cartographer's instrument: every tooth is a bearing it has taken.
pub fn compass(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.ring(2.36, 0.2, 0.3, 0., TAU, BLACK);
        h.with(Transform::from_xyz(0., 0., 0.31), |h| {
            h.ring(2.36, 0.03, 0.02, 0., TAU, RED);
        });
        h.ring(3.04, 0.1, 0.16, 0., TAU, SLATE);
        around(h, 12, |h, i| {
            let long = i % 3 == 0;
            let reach = if long { 4.2 } else { 3.62 };
            h.prism(&[(2.5, -0.26), (3.1, -0.34), (reach, 0.12), (3.2, 0.24), (2.5, 0.22)], 0.2, 0.08, 0.12, if long { STEEL } else { BLACK });
            if long {
                slit(h, (2.8, -0.08), (3.74, 0.06), 0.205, 0.03, RED);
            }
        });
    });
}

/// The core of it, while the jaws are open.
pub fn core(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.tube([0., 0., -0.5], [0., 0., 0.4], 1.55, 1.36, 12, BLACK);
        h.with(Transform::from_xyz(0., 0., 0.42), |h| {
            h.ring(1.2, 0.045, 0.03, 0., TAU, RED);
        });
        around(h, 6, |h, _| {
            h.with(Transform::from_xyz(0., 0., 0.46), |h| {
                h.prism(&[(0.34, -0.12), (1.0, -0.26), (1.06, 0.08), (0.4, 0.14)], 0.1, 0.04, 0.06, HOT);
            });
        });
        h.tube([0., 0., 0.4], [0., 0., 0.82], 0.36, 0.2, 6, SLATE);
    });
}

/// Half of the shutter over the core: 1.35 to each side, up from 0.
pub fn jaw(p: &mut Piece) {
    p.add(Stuff::Unit, |h| {
        h.prism(&[(-1.62, 0.02), (-1.5, 0.7), (-0.86, 1.46), (0.86, 1.46), (1.5, 0.7), (1.62, 0.02)], 0.3, 0.14, 0.2, BLACK);
        for x in [-0.96, 0., 0.96] {
            h.with(Transform::from_xyz(0., 0., 0.28), |h| {
                h.prism(&[(x - 0.34, 0.1), (x - 0.24, 0.94), (x + 0.24, 0.94), (x + 0.34, 0.1)], 0.08, 0.05, 0.06, SLATE);
            });
            slit(h, (x, 0.24), (x, 0.74), 0.365, 0.026, RED);
        }
        slit(h, (-1.44, 0.05), (1.44, 0.05), 0.31, 0.03, RED);
    });
}
