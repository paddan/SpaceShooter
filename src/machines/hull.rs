//! Builds hard-surface meshes: chamfered plates, extruded profiles, tubes and
//! ring sections.
//!
//! Faces are flat and every edge is chamfered, because the thin chamfers are
//! what catch the light on real machinery. Texture coordinates and tangents
//! come from box mapping, so one tiling metal fits every part at one scale.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::math::Affine3A;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// Linear RGB and what the surface shader does with it: 1 is paint on the
/// surface, 0 a steady light, and values between blink with that phase.
pub type Tone = [f32; 4];

pub const fn paint(r: f32, g: f32, b: f32) -> Tone {
    [r, g, b, 1.]
}

pub const fn glow(r: f32, g: f32, b: f32) -> Tone {
    [r, g, b, 0.]
}

/// A light that blinks out of step with others; `phase` runs from 0 to 1.
pub fn blink(light: Tone, phase: f32) -> Tone {
    [light[0], light[1], light[2], 0.05 + 0.85 * phase.rem_euclid(1.)]
}

/// Tiles of the surface texture per unit.
const UV_SCALE: f32 = 0.42;
/// Chamfers are brighter than the faces, like paint worn down to metal.
const WEAR: f32 = 1.5;

/// A mesh under construction. Parts go through the current [`Hull::with`]
/// transform.
#[derive(Default, Clone)]
pub struct Hull {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    tangents: Vec<[f32; 4]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
    frame: Affine3A,
}

fn worn(tone: Tone) -> Tone {
    if tone[3] < 1. {
        return tone;
    }
    [tone[0] * WEAR, tone[1] * WEAR, tone[2] * WEAR, 1.]
}

impl Hull {
    /// Runs `build` with every part placed by `at`, on top of the transforms
    /// already in effect.
    pub fn with(&mut self, at: Transform, build: impl FnOnce(&mut Self)) -> &mut Self {
        let outer = self.frame;
        self.frame = outer * at.compute_affine();
        build(self);
        self.frame = outer;
        self
    }

    /// Runs `build` twice: as it is and mirrored in y.
    pub fn mirrored(&mut self, build: impl Fn(&mut Self)) -> &mut Self {
        build(self);
        self.with(Transform::from_scale(Vec3::new(1., -1., 1.)), build)
    }

    fn vertex(&mut self, p: Vec3, normal: Vec3, tone: Tone) {
        // Box mapping: project along the axis the face points along most.
        let a = normal.abs();
        let (u, v) = if a.z >= a.x && a.z >= a.y {
            (Vec3::X, Vec3::Y)
        } else if a.x >= a.y {
            (Vec3::Z, Vec3::Y)
        } else {
            (Vec3::X, Vec3::Z)
        };
        let tangent = (u - normal * normal.dot(u)).normalize_or(u);
        let sign = if normal.cross(tangent).dot(v) >= 0. { 1. } else { -1. };
        self.positions.push(p.to_array());
        self.normals.push(normal.to_array());
        self.uvs.push([p.dot(u) * UV_SCALE, -p.dot(v) * UV_SCALE]);
        self.tangents.push([tangent.x, tangent.y, tangent.z, sign]);
        self.colors.push(tone);
    }

    /// A flat convex face that points along `out` (both in local space).
    fn face(&mut self, points: &[Vec3], out: Vec3, tone: Tone) {
        let mut around = Vec3::ZERO;
        for (i, p) in points.iter().enumerate() {
            around += p.cross(points[(i + 1) % points.len()]);
        }
        let flip = around.dot(out) < 0.;
        let points: Vec<Vec3> = points.iter().map(|p| self.frame.transform_point3(*p)).collect();
        // The frame may mirror, which turns the winding round.
        let flip = flip != (self.frame.matrix3.determinant() < 0.);
        let mut normal = Vec3::ZERO;
        for (i, p) in points.iter().enumerate() {
            normal += (*p - points[0]).cross(points[(i + 1) % points.len()] - points[0]);
        }
        let normal = if flip { -normal } else { normal }.normalize_or_zero();
        if normal == Vec3::ZERO {
            return;
        }
        let first = self.positions.len() as u32;
        for p in &points {
            self.vertex(*p, normal, tone);
        }
        for i in 1..points.len() as u32 - 1 {
            let (b, c) = if flip { (i + 1, i) } else { (i, i + 1) };
            self.indices.extend([first, first + b, first + c]);
        }
    }

    /// A box with chamfered edges.
    pub fn plate(&mut self, center: impl Into<Vec3>, half: impl Into<Vec3>, bevel: f32, tone: Tone) -> &mut Self {
        let (center, half) = (center.into(), half.into());
        let bevel = bevel.clamp(0., half.min_element() * 0.9);
        // The corner `sign` as the face along `axis` sees it.
        let corner = |axis: usize, sign: Vec3| {
            let mut p = (half - bevel) * sign;
            p[axis] = half[axis] * sign[axis];
            center + p
        };
        let signs = [-1., 1.];
        for axis in 0..3 {
            let (b, c) = ((axis + 1) % 3, (axis + 2) % 3);
            for s in signs {
                let at = |sb: f32, sc: f32| {
                    let mut sign = Vec3::ZERO;
                    (sign[axis], sign[b], sign[c]) = (s, sb, sc);
                    sign
                };
                let mut out = Vec3::ZERO;
                out[axis] = s;
                let loop_ = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(|(sb, sc)| corner(axis, at(sb, sc)));
                self.face(&loop_, out, tone);
                if bevel <= 0. {
                    continue;
                }
                for sb in signs {
                    // The chamfer between this face and its neighbour along b.
                    let edge = [
                        corner(axis, at(sb, -1.)),
                        corner(axis, at(sb, 1.)),
                        corner(b, at(sb, 1.)),
                        corner(b, at(sb, -1.)),
                    ];
                    out[b] = sb;
                    self.face(&edge, out, worn(tone));
                }
            }
        }
        if bevel > 0. {
            for x in signs {
                for y in signs {
                    for z in signs {
                        let s = Vec3::new(x, y, z);
                        self.face(&[corner(0, s), corner(1, s), corner(2, s)], s, worn(tone));
                    }
                }
            }
        }
        self
    }

    /// Extrudes an outline in the xy plane to `depth` on both sides. The front
    /// and back are drawn in by `inset` over the outermost `rise`, which turns
    /// a flat outline into a faceted hull.
    pub fn prism(&mut self, outline: &[(f32, f32)], depth: f32, inset: f32, rise: f32, tone: Tone) -> &mut Self {
        let mut ring: Vec<Vec2> = outline.iter().map(|&(x, y)| Vec2::new(x, y)).collect();
        let n = ring.len();
        let area: f32 = (0..n).map(|i| ring[i].perp_dot(ring[(i + 1) % n])).sum();
        if area < 0. {
            ring.reverse();
        }
        let inner: Vec<Vec2> = (0..n)
            .map(|i| {
                let (a, p, b) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
                let inward = |d: Vec2| d.normalize_or_zero().perp();
                let (u, v) = (inward(p - a), inward(b - p));
                let miter = (u + v).normalize_or(u);
                // Sharp corners would shoot far in; hold them back.
                p + miter * inset / miter.dot(u).max(0.55)
            })
            .collect();
        let side = depth - rise.clamp(0., depth);
        for i in 0..n {
            let j = (i + 1) % n;
            let (a, b) = (ring[i], ring[j]);
            let out = -(b - a).perp().extend(0.);
            if side > 0. {
                self.face(&[a.extend(-side), b.extend(-side), b.extend(side), a.extend(side)], out, tone);
            }
            for z in [-1., 1.] {
                let slope = [a.extend(side * z), b.extend(side * z), inner[j].extend(depth * z), inner[i].extend(depth * z)];
                let lean = out.normalize_or_zero() * rise.max(1e-3) + Vec3::Z * z * inset.max(1e-3);
                self.face(&slope, lean, worn(tone));
            }
        }
        for [a, b, c] in triangulate(&inner) {
            for z in [-1., 1.] {
                self.face(&[inner[a], inner[b], inner[c]].map(|p| p.extend(depth * z)), Vec3::Z * z, tone);
            }
        }
        self
    }

    /// A tube or cone between two points. Up to eight sides it is faceted,
    /// with more it is shaded round.
    pub fn tube(&mut self, from: impl Into<Vec3>, to: impl Into<Vec3>, r0: f32, r1: f32, sides: usize, tone: Tone) -> &mut Self {
        let (from, to) = (from.into(), to.into());
        let axis = (to - from).normalize_or(Vec3::Y);
        let (u, v) = axis.any_orthonormal_pair();
        let dir = |i: usize| {
            let (s, c) = (TAU * (i as f32 + 0.5) / sides as f32).sin_cos();
            u * c + v * s
        };
        let first = self.positions.len() as u32;
        let mirrored = self.frame.matrix3.determinant() < 0.;
        for i in 0..sides {
            let (a, b) = (dir(i), dir(i + 1));
            if sides <= 8 {
                self.face(&[from + a * r0, from + b * r0, to + b * r1, to + a * r1], a + b, tone);
            }
        }
        if sides > 8 {
            let slope = (r0 - r1) / (to - from).length().max(1e-4);
            for i in 0..=sides {
                let d = dir(i);
                let normal = self.frame.transform_vector3(d + axis * slope).normalize_or(Vec3::Z);
                for (p, r) in [(from, r0), (to, r1)] {
                    let p = self.frame.transform_point3(p + d * r);
                    self.vertex(p, normal, tone);
                }
            }
            for i in 0..sides as u32 {
                let (a, b, c, d) = (first + i * 2, first + i * 2 + 1, first + i * 2 + 2, first + i * 2 + 3);
                let quad = if mirrored { [a, b, c, c, b, d] } else { [a, c, b, c, d, b] };
                self.indices.extend(quad);
            }
        }
        for (p, r, out) in [(from, r0, -axis), (to, r1, axis)] {
            if r > 1e-3 {
                let cap: Vec<Vec3> = (0..sides).map(|i| p + dir(i) * r).collect();
                self.face(&cap, out, tone);
            }
        }
        self
    }

    /// Part of a ring in the xy plane with a rectangular section: `width`
    /// from the middle out and in, `depth` towards the front and back.
    pub fn ring(&mut self, radius: f32, width: f32, depth: f32, start: f32, len: f32, tone: Tone) -> &mut Self {
        let steps = ((len.abs() / TAU * 44.).ceil() as usize).max(2);
        let point = |i: usize, r: f32, z: f32| {
            (Vec2::from_angle(start + len * i as f32 / steps as f32) * r).extend(z)
        };
        let (inner, outer) = (radius - width, radius + width);
        // The section, with its four corners cut.
        let cut = width.min(depth) * 0.35;
        let section = [
            (outer, -depth + cut),
            (outer, depth - cut),
            (outer - cut, depth),
            (inner + cut, depth),
            (inner, depth - cut),
            (inner, -depth + cut),
            (inner + cut, -depth),
            (outer - cut, -depth),
        ];
        for i in 0..steps {
            let mid = Vec2::from_angle(start + len * (i as f32 + 0.5) / steps as f32);
            for (k, &(r0, z0)) in section.iter().enumerate() {
                let (r1, z1) = section[(k + 1) % section.len()];
                let out = (mid * (z1 - z0)).extend(r0 - r1);
                let shade = if k % 2 == 1 { worn(tone) } else { tone };
                self.face(&[point(i, r0, z0), point(i + 1, r0, z0), point(i + 1, r1, z1), point(i, r1, z1)], out, shade);
            }
        }
        if len.abs() < TAU - 1e-3 {
            for (i, turn) in [(0, -PI / 2.), (steps, PI / 2.)] {
                let a = start + len * i as f32 / steps as f32 + turn * len.signum();
                let cap: Vec<Vec3> = section.iter().map(|&(r, z)| point(i, r, z)).collect();
                self.face(&cap, Vec2::from_angle(a).extend(0.), tone);
            }
        }
        self
    }

    /// A single lit rectangle that faces the camera.
    pub fn lamp(&mut self, center: impl Into<Vec3>, half: (f32, f32), tone: Tone) -> &mut Self {
        let c = center.into();
        let (x, y) = (Vec3::X * half.0, Vec3::Y * half.1);
        self.face(&[c - x - y, c + x - y, c + x + y, c - x + y], Vec3::Z, tone);
        self
    }

    /// A flat triangle fan that fades from `near` to `far` opacity: a beam of
    /// light from `from` with its far end `width` across.
    pub fn beam(&mut self, from: Vec3, to: Vec3, w0: f32, w1: f32, tone: Tone, near: f32, far: f32) -> &mut Self {
        let side = (to - from).truncate().perp().normalize_or(Vec2::X).extend(0.);
        let first = self.positions.len() as u32;
        // Short steps, or the triangles would show in a beam that widens.
        const STEPS: u32 = 8;
        for i in 0..=STEPS {
            let u = i as f32 / STEPS as f32;
            let (p, w, alpha) = (from.lerp(to, u), w0 + (w1 - w0) * u, near + (far - near) * u);
            // Fade across the beam as well, so it has no hard edges.
            for (s, a) in [(-1., 0.), (0., 1.), (1., 0.)] {
                let p = self.frame.transform_point3(p + side * s * w);
                self.vertex(p, Vec3::Z, [tone[0], tone[1], tone[2], alpha * a]);
            }
        }
        for i in 0..STEPS {
            let a = first + i * 3;
            self.indices.extend([a, a + 1, a + 3, a + 1, a + 4, a + 3, a + 1, a + 2, a + 5, a + 1, a + 5, a + 4]);
        }
        self
    }

    /// Whether nothing has been added.
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// The largest distance from the origin in the xy plane once the hull sits
    /// at `pivot`.
    #[cfg(test)]
    pub fn reach_from(&self, pivot: Vec3) -> f32 {
        self.positions.iter().map(|p| (Vec3::from(*p) + pivot).truncate().length()).fold(0., f32::max)
    }

    /// How far the hull extends along x.
    #[cfg(test)]
    pub fn reach_x(&self) -> f32 {
        self.positions.iter().map(|p| p[0].abs()).fold(0., f32::max)
    }

    #[cfg(test)]
    pub fn lowest(&self) -> f32 {
        self.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min)
    }

    /// The highest and lowest z.
    #[cfg(test)]
    pub fn depth_range(&self) -> (f32, f32) {
        self.positions.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[2]), hi.max(p[2])))
    }

    pub fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, self.tangents)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// Splits a simple counter-clockwise outline into triangles by cutting ears.
fn triangulate(outline: &[Vec2]) -> Vec<[usize; 3]> {
    let mut left: Vec<usize> = (0..outline.len()).collect();
    let mut triangles = Vec::new();
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|&i| {
            let [a, b, c] = [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
            let (pa, pb, pc) = (outline[a], outline[b], outline[c]);
            (pb - pa).perp_dot(pc - pb) > 0.
                && left.iter().filter(|&&k| k != a && k != b && k != c).all(|&k| {
                    let p = outline[k];
                    (pb - pa).perp_dot(p - pa) < 0. || (pc - pb).perp_dot(p - pb) < 0. || (pa - pc).perp_dot(p - pc) < 0.
                })
        });
        // A degenerate outline has no ear left; cut anywhere to finish.
        let i = ear.unwrap_or(0);
        triangles.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
        left.remove(i);
    }
    if let [a, b, c] = left[..] {
        triangles.push([a, b, c]);
    }
    triangles
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREY: Tone = paint(0.2, 0.2, 0.2);

    /// Signed volume from the triangle windings: positive when every face
    /// points outwards, and the true volume when the mesh is closed.
    fn volume(hull: &Hull) -> f32 {
        let p = |i: u32| Vec3::from(hull.positions[i as usize]);
        hull.indices.chunks(3).map(|t| p(t[0]).dot(p(t[1]).cross(p(t[2]))) / 6.).sum()
    }

    fn check(hull: &Hull, at_least: f32, at_most: f32) {
        let v = volume(hull);
        assert!((at_least..=at_most).contains(&v), "volume {v}");
        for (n, t) in hull.normals.iter().zip(&hull.tangents) {
            let n = Vec3::from(*n);
            let t = Vec3::new(t[0], t[1], t[2]);
            assert!((n.length() - 1.).abs() < 1e-3 && (t.length() - 1.).abs() < 1e-3);
            assert!(n.dot(t).abs() < 1e-3, "tangent {t} leans on normal {n}");
        }
        assert!(hull.positions.iter().flatten().all(|v| v.is_finite()));
        // Each triangle winds the way its normals point.
        for t in hull.indices.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(hull.positions[i as usize]));
            let around = (b - a).cross(c - a);
            if around.length() > 1e-6 {
                assert!(around.dot(Vec3::from(hull.normals[t[0] as usize])) > 0.);
            }
        }
    }

    #[test]
    fn plates_are_closed_and_wound_outwards() {
        let mut hull = Hull::default();
        hull.plate([1., 2., 3.], [1., 0.5, 0.25], 0.05, GREY);
        check(&hull, 0.9, 1.0);
        let mut sharp = Hull::default();
        sharp.plate(Vec3::ZERO, Vec3::ONE, 0., GREY);
        check(&sharp, 7.99, 8.01);
    }

    #[test]
    fn prisms_handle_hollow_outlines_and_either_winding() {
        // An L, which a plain fan would fill in.
        let l = [(0., 0.), (2., 0.), (2., 1.), (1., 1.), (1., 2.), (0., 2.)];
        let mut hull = Hull::default();
        hull.prism(&l, 0.5, 0., 0., GREY);
        check(&hull, 2.99, 3.01);
        let mut back = l;
        back.reverse();
        let mut hull = Hull::default();
        hull.prism(&back, 0.5, 0.1, 0.2, GREY);
        check(&hull, 2.2, 2.99);
    }

    #[test]
    fn tubes_and_rings_are_closed() {
        for sides in [6, 16] {
            let mut hull = Hull::default();
            hull.tube([0., 0., 0.], [3., 1., 0.], 0.5, 0.5, sides, GREY);
            let round = PI * 0.25 * 10f32.sqrt();
            check(&hull, round * 0.8, round * 1.001);
        }
        let mut whole = Hull::default();
        whole.ring(2., 0.2, 0.2, 0., TAU, GREY);
        check(&whole, 1.5, 2.02);
        let mut part = Hull::default();
        part.ring(2., 0.2, 0.2, 0.3, 1.2, GREY);
        check(&part, 0.25, 0.39);
    }

    #[test]
    fn mirrored_parts_still_face_outwards() {
        let mut hull = Hull::default();
        hull.mirrored(|h| {
            h.plate([0., 2., 0.], [0.5; 3], 0.1, GREY);
            h.tube([2., 1., 0.], [2., 2., 0.], 0.3, 0.1, 12, GREY);
        });
        check(&hull, 1.9, 2.5);
        assert!(hull.positions.iter().any(|p| p[1] < -2.));
    }
}
