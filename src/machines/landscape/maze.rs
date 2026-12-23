//! Labyrinth: the cooling shafts inside the AI. What hangs here hangs between
//! the corridor and the wall of memory behind it.

use super::*;

pub const ROWS: [Row; 2] = [
    Row {
        z: (-3.6, -4.6),
        spacing: 17.,
        order: &["riser", "blades", "riser", "arms"],
        scale: (0.9, 1.1),
        base: Base::Height(0., 2.),
        turn: 0.,
        ..GROUND
    },
    Row {
        z: (-6., -7.),
        spacing: 11.,
        order: &["loom", "riser", "loom", "bus"],
        scale: (1., 1.15),
        base: Base::Height(-1., 3.),
        turn: 0.,
        ..GROUND
    },
];

pub fn piece(name: &str) -> Option<Piece> {
    let mut p = Piece::default();
    match name {
        "riser" => {
            p.add(Works, |h| {
                for (x, r) in [(-0.5, 0.28), (0.2, 0.2)] {
                    h.tube([x, -16., 0.], [x, 16., 0.], r, r, 12, if x < 0. { PANEL } else { WALL });
                    for k in 0..8 {
                        let y = k as f32 * 4.1 - 14.6;
                        h.tube([x, y, 0.], [x, y + 0.3, 0.], r * 1.35, r * 1.35, 12, WALL);
                    }
                }
                h.lamp([-0.5, 1.3, 0.285], (0.03, 0.8), CYAN.map(|c| c * 0.7));
            });
        }
        "blades" => {
            // Processors, lowered into the draught.
            p.add(Works, |h| {
                h.plate([0., 8., 0.], [2., 0.4, 0.5], 0.08, WALL);
                for i in 0..5 {
                    let x = i as f32 * 0.8 - 1.6;
                    let low = 4.6 - 1.5 * chance(i, 800);
                    h.plate([x, (8. + low) * 0.5, 0.], [0.07, (8. - low) * 0.5, 0.5], 0.02, PANEL);
                    h.lamp([x, low + 0.5, 0.51], (0.03, 0.4), CYAN);
                }
                for x in [-1.8, 1.8] {
                    h.tube([x, 8., 0.], [x, 20., 0.], 0.06, 0.06, 6, WALL);
                }
            });
        }
        "arms" => {
            p.add(Works, |h| {
                h.plate([0., -9., 0.], [0.8, 3., 0.5], 0.08, WALL);
            });
            for (y, amp, rate) in [(-6., 0.5, 0.7), (-6., -0.42, 0.9)] {
                p.moving(Works, [0., y, 0.3], Motion::Swing { amp, rate }, |h| {
                    h.prism(&[(-0.24, 0.), (-0.12, 3.4), (0.12, 3.4), (0.24, 0.)], 0.14, 0.04, 0.06, PANEL);
                    h.prism(&[(-0.1, 3.3), (0.9, 4.7), (1.06, 4.6), (0.14, 3.2)], 0.1, 0.03, 0.04, WALL);
                    h.lamp([0.96, 4.62, 0.11], (0.05, 0.05), WHITE);
                });
            }
        }
        "loom" => {
            // Cables thick as arms, all of them carrying a thought.
            p.add(Works, |h| {
                for i in 0..5 {
                    let k = i as f32;
                    let sag = 1.4 + 0.5 * k;
                    cable(h, &[(-5.6, 5. + 0.3 * k), (-2.4, 5. - sag), (1.6, 4.8 - sag), (5.6, 5.2 + 0.2 * k)], 0.1 * k, 0.07 + 0.02 * (i % 3) as f32);
                }
            });
        }
        "bus" => {
            p.add(Works, |h| {
                h.plate([0., -4.4, 0.], [4.8, 0.3, 0.4], 0.08, WALL);
                h.lamp([0., -4.4, 0.41], (4.4, 0.03), CYAN);
                for i in 0..4 {
                    h.plate([i as f32 * 2.4 - 3.6, -4.4, 0.], [0.3, 0.5, 0.5], 0.06, PANEL);
                }
            });
            for i in 0..3 {
                p.moving(Works, [0., -4.4, 0.44], Motion::Belt { length: 8.6, speed: 5.5, at: i as f32 / 3. }, |h| {
                    h.lamp([0., 0., 0.], (0.24, 0.07), WHITE);
                });
            }
        }
        _ => return desert::piece(name),
    }
    Some(p)
}
