//! Picking and direct manipulation in physical window pixels. Keep source
//! IDs across patch reordering, as renderer indices only identify one frame.
use crate::{
    geometry::{add, cross, mul, sub, unit, vec3, Stage, V},
    gpu::Camera,
    rig::Kind,
    show::Show,
};
use protocol::{StageObjectKind as Object, StageObjectSummary};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pick {
    Lamp(u64),
    Object(u64),
}

const X: V = [1., 0., 0.];
const Y: V = [0., 1., 0.];
const Z: V = [0., 0., 1.];
const NEAR: f32 = 0.025;

fn xyz([x, y, z, _]: [f32; 4]) -> V {
    [x, y, z]
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

// As in stage.wgsl, a ray's parameter is forward depth, not radial distance.
fn ray(cam: &Camera, [x, y]: [f32; 2]) -> V {
    let u = (x * 2. / cam[4][0] - 1.) * cam[1][3];
    let v = (1. - y * 2. / cam[4][1]) * cam[2][3];
    add(xyz(cam[3]), add(mul(xyz(cam[1]), u), mul(xyz(cam[2]), v)))
}

struct Bounds {
    center: V,
    axes: [V; 3],
    half: V,
}

impl Bounds {
    fn object(o: &StageObjectSummary, height: f32, style: &crate::structure::Style) -> Self {
        let (s, c) = o.rotation_deg.to_radians().sin_cos();
        let mut w = o.width.abs().max(0.01);
        let mut d = o.depth.abs().max(0.01);
        let (y, h) = match o.kind {
            Object::Truss => {
                let section = w.min(d).clamp(0.18, 0.6);
                if w >= d {
                    d = section;
                } else {
                    w = section;
                }
                let top = style.height(o.id, height + section * 0.5);
                let support = style.support(o.id, &o.label);
                if support == crate::structure::Support::Rail {
                    (top - 0.02, 0.08)
                } else if support == crate::structure::Support::Tower {
                    w = section;
                    d = section;
                    (top * 0.5, top)
                } else {
                    (top - section * 0.5, section)
                }
            }
            Object::Screen | Object::Mask => {
                let top = style.height(
                    o.id,
                    if o.kind == Object::Mask {
                        height
                    } else {
                        (w * 9. / 16.).max(1.)
                    },
                );
                let bottom = style.bottoms.get(&o.id).copied().unwrap_or(0.);
                ((top + bottom) * 0.5, top - bottom)
            }
            Object::Riser => {
                let h = style.height(o.id, 0.52);
                let b = style.bottoms.get(&o.id).copied().unwrap_or(0.);
                ((h + b) * 0.5, h - b)
            }
            Object::Stage => {
                let h = style.stage_height(o.id);
                (-h * 0.5, h)
            }
        };
        Self {
            center: [o.x, y, o.z],
            axes: [[c, 0., s], Y, [-s, 0., c]],
            half: mul([w, h, d], 0.5),
        }
    }

    // Intersect the ray with all three pairs of faces in local space.
    fn intersect(&self, eye: V, dir: V, minimum: f32) -> Option<f32> {
        let offset = sub(self.center, eye);
        let (mut near, mut far) = (NEAR, f32::INFINITY);
        for (axis, half) in self.axes.into_iter().zip(self.half) {
            let d = dot(axis, dir);
            let p = dot(axis, offset);
            let h = half.max(minimum);
            if d.abs() < 1e-6 {
                if p.abs() > h {
                    return None;
                }
                continue;
            }
            let a = (p - h) / d;
            let b = (p + h) / d;
            near = near.max(a.min(b));
            far = far.min(a.max(b));
            if far < near {
                return None;
            }
        }
        Some(near)
    }
}

pub fn anchor(pick: Pick, show: &Show, stage: &Stage) -> Option<V> {
    match pick {
        Pick::Lamp(id) => {
            let i = show.source_ids.iter().position(|&source| source == id)?;
            let f = show.patch.fixtures.get(i)?;
            Some(if stage.rig.pick_frame(i).is_some() {
                stage.rig.center(i)
            } else {
                vec3(f.position)
            })
        }
        Pick::Object(id) => {
            let o = show.patch.stage_objects.iter().find(|o| o.id == id)?;
            let b = Bounds::object(o, stage.rig.truss_height, &show.style);
            Some(if matches!(o.kind, Object::Stage | Object::Riser) {
                add(b.center, mul(Y, b.half[1]))
            } else {
                b.center
            })
        }
    }
}

pub fn hit(camera: Camera, mouse: [f32; 2], show: &Show, stage: &Stage) -> Option<Pick> {
    let eye = xyz(camera[0]);
    let dir = ray(&camera, mouse);
    if !dir.iter().all(|v| v.is_finite()) || dot(dir, dir) < 0.5 {
        return None;
    }
    let mut best: Option<(u8, f32, Pick)> = None;
    let mut consider = |pick: Pick, bounds: Bounds, rank: u8| {
        let depth = dot(sub(bounds.center, eye), xyz(camera[3]));
        if !depth.is_finite() {
            return;
        }
        // Exact fixture hits win over the six-pixel allowance for small
        // distant fixtures. A big deck must never swallow a lamp or riser.
        let mut priority = rank;
        let mut t = bounds.intersect(eye, dir, 0.);
        if t.is_none() && rank == 0 {
            priority = 1;
            t = bounds.intersect(eye, dir, 12. * camera[2][3] * depth / camera[4][1]);
        }
        if let Some(t) = t {
            if best.is_none_or(|(r, dist, _)| (priority, t) < (r, dist)) {
                best = Some((priority, t, pick));
            }
        }
    };

    for (i, (fixture, &id)) in show.patch.fixtures.iter().zip(&show.source_ids).enumerate() {
        let pick = Pick::Lamp(id);
        let Some((kind, pose, width, imported)) = stage.rig.pick_frame(i) else {
            consider(
                pick,
                Bounds {
                    center: vec3(fixture.position),
                    axes: [X, Y, Z],
                    half: [0.2; 3],
                },
                0,
            );
            continue;
        };
        let center = stage.rig.center(i);
        let mut axes = [X, Y, Z];
        let half = if imported {
            // Enclose the imported model's world-space inspection sphere.
            [width / 2.48; 3]
        } else {
            if dot(xyz(pose[0]), xyz(pose[0])) > 1e-6 {
                axes = [0, 1, 2].map(|j| unit(xyz(pose[j])));
            } else {
                axes = axes.map(crate::profile::mounting(fixture));
            }
            let spec = kind.spec();
            if spec.base > 0. {
                let up = if center[1] > 1. { -1. } else { 1. };
                let w = match kind {
                    Kind::MiniSpot => 0.083,
                    Kind::MiniGobo => 0.089,
                    Kind::MiniBeam => 0.131,
                    Kind::Wash7 => 0.167,
                    Kind::TiltBar => 0.5,
                    _ => 0.278,
                };
                consider(
                    pick,
                    Bounds {
                        center: add(center, mul(Y, -spec.base * 0.69 * up)),
                        axes: [X, Y, Z],
                        half: [w, spec.base * 0.31, (w * 0.65).min(0.16)],
                    },
                    0,
                );
            }
            if kind.bar() {
                [width * 0.5, spec.half[1], spec.half[2]]
            } else {
                spec.half
            }
        };
        consider(pick, Bounds { center, axes, half }, 0);
    }
    for post in &stage.posts {
        let (s, c) = post.angle.sin_cos();
        for (y, h, w) in [
            (post.height * 0.5, post.height, post.width),
            (0.016, 0.032, post.base()),
        ] {
            consider(
                Pick::Object(post.id),
                Bounds {
                    center: add(post.foot, mul(Y, y)),
                    axes: [[c, 0., s], Y, [-s, 0., c]],
                    half: [w * 0.5, h * 0.5, w * 0.5],
                },
                2,
            );
        }
    }
    for o in &show.patch.stage_objects {
        let rank = match o.kind {
            Object::Truss => 2,
            Object::Screen => 3,
            Object::Riser => 4,
            Object::Mask => 5,
            Object::Stage => 6,
        };
        consider(
            Pick::Object(o.id),
            Bounds::object(o, stage.rig.truss_height, &show.style),
            rank,
        );
    }
    best.map(|(_, _, pick)| pick)
}

/// Unsnapped displacement from the original press, with camera and anchor
/// fixed for the whole drag. Horizontal motion uses the anchor's XZ plane.
/// For elevation, intersect a vertical plane facing the camera and keep Y.
pub fn drag(camera: Camera, from: [f32; 2], to: [f32; 2], anchor: V, vertical: bool) -> V {
    let relative = sub(anchor, xyz(camera[0]));
    let view = xyz(camera[3]);
    let depth = dot(relative, view);
    if depth < NEAR || camera[4][0] <= 0. || camera[4][1] <= 0. {
        return [0.; 3];
    }
    let a = ray(&camera, from);
    let b = ray(&camera, to);
    let right = xyz(camera[1]);
    let dx = (to[0] - from[0]) * 2. * camera[1][3] * depth / camera[4][0];
    let dy = (from[1] - to[1]) * 2. * camera[2][3] * depth / camera[4][1];
    // At the horizon (or directly overhead for elevation), the plane is
    // edge-on. Fade to a pixel scale at the anchor depth before the pole.
    let (normal, fallback) = if vertical {
        (unit([view[0], 0., view[2]]), mul(Y, dy))
    } else {
        (
            mul(Y, relative[1].signum()),
            add(mul(right, dx), mul(cross(Y, right), dy)),
        )
    };
    let plane = dot(relative, normal);
    let start = dot(a, normal);
    let end = dot(b, normal);
    let visibility = start.min(end).min(plane / depth);
    let mut delta = fallback;
    if visibility > 0.08 {
        let exact = sub(mul(b, plane / end), mul(a, plane / start));
        let w = ((visibility - 0.08) / 0.12).min(1.);
        delta = add(mul(exact, w), mul(fallback, 1. - w));
    }
    if !delta.iter().all(|v| v.is_finite()) {
        return [0.; 3];
    }
    if vertical {
        [0., delta[1], 0.]
    } else {
        [delta[0], 0., delta[2]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig::Rig;

    const MID: [f32; 2] = [400., 300.];

    fn camera(s: f32, c: f32) -> Camera {
        let mut cam = Camera::default();
        cam[0] = [0., 10. * s, 10. * c, 0.];
        cam[1] = [1., 0., 0., 0.8];
        cam[2] = [0., c, -s, 0.6];
        cam[3] = [0., -s, -c, 0.];
        cam[4] = [800., 600., 0., 0.];
        cam
    }

    fn close(a: V, b: V) {
        assert!(sub(a, b).iter().all(|v| v.abs() < 0.0001), "{a:?} != {b:?}");
    }

    #[test]
    fn follows_projected_points_on_both_drag_planes() {
        let cam = camera(0.6, 0.8);
        // For this camera each metre projects to 500 / view_depth pixels.
        let ground = [400. + 500. / 8.4, 300. + 600. / 8.4];
        close(drag(cam, MID, ground, [0.; 3], false), [1., 0., 2.]);
        let raised = [400., 300. - 400. / 9.4];
        close(drag(cam, MID, raised, [0.; 3], true), [0., 1., 0.]);
    }

    #[test]
    fn edge_on_planes_stay_usable() {
        for cam in [camera(1., 0.), camera(0., 1.)] {
            close(drag(cam, MID, [450., 250.], [0.; 3], false), [1., 0., -1.]);
            close(drag(cam, MID, [450., 250.], [0.; 3], true), Y);
            close(drag(cam, MID, MID, [0.; 3], false), [0.; 3]);
        }
        assert_eq!(drag(Camera::default(), MID, MID, [0.; 3], false), [0.; 3]);
    }

    #[test]
    fn bar_ends_keep_source_identity_above_a_rotated_riser_and_deck() {
        let mut show = Show::demo();
        show.patch.fixtures.truncate(1);
        show.source_ids = vec![89];
        let lamp = &mut show.patch.fixtures[0];
        lamp.position = protocol::Vec3 {
            x: 0.,
            y: 1.,
            z: 0.,
        };
        lamp.geometries.clear();
        lamp.plan_length = Some(2.4);
        let objects = &mut show.patch.stage_objects;
        objects.truncate(2);
        objects[0].id = 41;
        objects[1].kind = Object::Riser;
        objects[1].id = 56;
        objects[1].x = 0.;
        objects[1].z = 0.;
        objects[1].width = 3.;
        objects[1].depth = 0.6;
        objects[1].rotation_deg = 90.;
        let scene = crate::scene(&show);
        let mut stage = Stage::new(&scene, false, &show.style);
        Rig::build(&mut stage, &show, &scene, false, &Default::default());
        stage
            .rig
            .update(&scene, false, false, 0., None, &mut Vec::new());
        let at = |mouse| hit(camera(1., 0.), mouse, &show, &stage);
        assert_eq!(at(MID), Some(Pick::Lamp(89)));
        assert_eq!(at([455., 300.]), Some(Pick::Lamp(89)));
        assert_eq!(at([400., 360.]), Some(Pick::Object(56)));
        assert_eq!(at([447., 343.]), Some(Pick::Object(41)));
        assert_eq!(at([400., 560.]), None);
        assert_eq!(anchor(Pick::Lamp(89), &show, &stage), Some(Y));
        assert_eq!(anchor(Pick::Lamp(1), &show, &stage), None);
        close(
            anchor(Pick::Object(56), &show, &stage).unwrap(),
            [0., 0.52, 0.],
        );
    }
}
