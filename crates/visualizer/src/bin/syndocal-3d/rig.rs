//! Local meshes are uploaded once. A frame changes only the rigid transforms,
//! emitted RGB and the light instances, including for a dark moving head.
pub use crate::catalog::Kind;
use crate::{geometry::*, profile, segments::Segments, show::Show};
use std::{collections::HashMap, ops::Range};
use visualizer::{FixtureGeometryNode, VisualizerScene};

const X: V = [1., 0., 0.];
const Y: V = [0., 1., 0.];
const Z: V = [0., 0., 1.];

pub type Pose = [[f32; 4]; 4];
fn pose(p: V, x: V, y: V, z: V, rgb: V) -> Pose {
    let row = |v: V, w: f32| [v[0], v[1], v[2], w];
    [row(x, p[0]), row(y, p[1]), row(z, p[2]), row(rgb, 0.)]
}

// Imported vertices and pivots already include the mounting transform. Apply
// the live angles about the mounted local axes, not the global X and Y axes.
struct Articulation {
    pivots: profile::Joints,
    pan_axis: V,
    tilt_axis: V,
    mount_yaw: f32,
    mount_pitch: f32,
}
impl Articulation {
    fn new(f: &protocol::PatchedFixtureSummary) -> Option<Self> {
        let mount = profile::mounting(f);
        Some(Self {
            pivots: profile::joints(f)?,
            pan_axis: mount(Y),
            tilt_axis: mount(X),
            mount_yaw: f.rotation.yaw,
            mount_pitch: f.rotation.pitch,
        })
    }

    fn motion(&self, yaw: f32, pitch: f32, origin: V) -> (Pose, Pose, V) {
        let pan = rotation(self.pan_axis, yaw - self.mount_yaw);
        let tilt = rotation(self.tilt_axis, pitch - self.mount_pitch);
        let profile::Joints { pan: p, tilt: t } = self.pivots;
        let fork = pose(sub(p, pan(p)), pan(X), pan(Y), pan(Z), [0.; 3]);
        // Pan carries both the tilt pivot and all tilted parts of the head.
        let moved_tilt = add(p, pan(sub(t, p)));
        let rotate = |v| pan(tilt(v));
        let head = pose(
            sub(moved_tilt, rotate(t)),
            rotate(X),
            rotate(Y),
            rotate(Z),
            [0.; 3],
        );
        (fork, head, add(moved_tilt, rotate(sub(origin, t))))
    }
}

fn rotation(axis: V, degrees: f32) -> impl Fn(V) -> V {
    let (s, c) = degrees.to_radians().sin_cos();
    move |v| {
        let dot = axis[0] * v[0] + axis[1] * v[1] + axis[2] * v[2];
        add(
            add(mul(v, c), mul(cross(axis, v), s)),
            mul(axis, dot * (1. - c)),
        )
    }
}

fn optics(scene: &VisualizerScene) -> HashMap<u64, &FixtureGeometryNode> {
    scene
        .fixture_geometries
        .iter()
        .filter(|g| g.kind.eq_ignore_ascii_case("Beam"))
        .rev()
        .map(|g| (g.fixture_id, g))
        .collect()
}

// PAR beam angle is the full width at half intensity. A separately
// authored wider field specifies the 10% contour. Equal angles are common
// on imported profiles, in which case use a smooth Gaussian falloff.
fn distribution(kind: Kind, radius: f32, b: &visualizer::BeamNode) -> (f32, [f32; 2]) {
    if kind.laser() {
        return (0.008, [0.; 2]);
    }
    let slope = |angle: f32| (angle.to_radians() * 0.5).tan();
    let valid = |a: &f32| *a > 0. && *a < 179.;
    let beam = b.beam_angle_deg.filter(valid);
    let field = b.field_angle_deg.filter(valid);
    if matches!(
        kind,
        Kind::Par | Kind::MegaParEp | Kind::MegaParPlus | Kind::Mega64Ep | Kind::Mega64Plus
    ) {
        let half = slope(beam.or(field).unwrap_or(30.));
        let curve = field
            .map(slope)
            .filter(|s| *s > half + 1e-5)
            .map_or(2., |s| {
                (10_f32.log2().ln() / (s / half).ln()).clamp(1., 12.)
            });
        let edge = half * 128_f32.log2().powf(1. / curve);
        return (radius + b.length * edge, [half, curve]);
    }
    let end = field
        .or(beam)
        .map_or(b.radius, |a| radius + b.length * slope(a));
    (end.max(radius), [0.; 2])
}

struct Part {
    verts: Range<u32>,
    fixtures: Vec<usize>,
    joint: usize,
    cell: Option<usize>,
}
struct Lamp {
    cells: Option<Segments>,
    kind: Kind,
    center: V,
    width: f32,
    pivot: V,
    poses: [Pose; 3],
    imported: bool,
    articulation: Option<Articulation>,
    radius: f32,
}
#[derive(Default)]
pub struct Rig {
    pub room: crate::room::Room,
    parts: Vec<Part>,
    lamps: Vec<Lamp>,
    pub truss_height: f32,
    pub draws: Vec<(Range<u32>, Range<u32>)>,
    pub poses: Vec<Pose>,
}
impl Rig {
    pub fn empty(room: crate::room::Room) -> Self {
        Self {
            room,
            ..Self::default()
        }
    }
    pub fn center(&self, i: usize) -> V {
        self.lamps[i].center
    }

    pub fn pick_frame(&self, i: usize) -> Option<(Kind, Pose, f32, bool)> {
        self.lamps
            .get(i)
            .map(|lamp| (lamp.kind, lamp.poses[2], lamp.width, lamp.imported))
    }

    pub fn compatible(&self, show: &Show) -> bool {
        self.lamps.len() == show.patch.fixtures.len()
            && self
                .lamps
                .iter()
                .enumerate()
                .all(|(i, lamp)| !lamp.imported && lamp.kind == Kind::for_lamp(show, i))
    }

    /// Refresh a compatible plan in place. The next update applies the new
    /// mounting directions and writes both poses and emitters for this frame.
    pub fn reposition(&mut self, show: &Show, scene: &VisualizerScene) {
        debug_assert!(self.compatible(show));
        let optics = optics(scene);
        for (lamp, f) in self.lamps.iter_mut().zip(&show.patch.fixtures) {
            (lamp.pivot, lamp.width) = lamp.kind.placement(f, optics.get(&f.id).copied());
            lamp.center = lamp.pivot;
        }
    }

    pub fn build(
        stage: &mut Stage,
        show: &Show,
        scene: &VisualizerScene,
        demo: bool,
        models: &HashMap<u64, Batch>,
    ) {
        // Match Stage::new before the screen and video extents expand the bounds.
        let mut rig = Self {
            truss_height: scene.bounds.max.y.max(3.) + 0.72,
            room: std::mem::take(&mut stage.rig.room),
            ..Self::default()
        };
        for (id, f) in show.source_ids.iter().zip(&show.patch.fixtures) {
            if show.style.tripods.contains(id) {
                crate::structure::tripod(&mut stage.mesh, vec3(f.position));
            }
        }
        let mesh = &mut stage.mesh.0;
        rig.parts.push(Part {
            verts: 0..mesh.len() as u32,
            fixtures: vec![],
            joint: 0,
            cell: None,
        });
        let optics = optics(scene);
        for (i, f) in show.patch.fixtures.iter().enumerate() {
            let kind = Kind::for_lamp(show, i);
            let optic = if demo {
                None
            } else {
                optics.get(&f.id).copied()
            };
            let (pivot, mut width) = kind.placement(f, optic);
            let mut center = pivot;
            let model = models
                .get(&f.id)
                .filter(|_| !show.style.models.contains_key(&show.source_ids[i]));
            let articulation = model.and_then(|_| Articulation::new(f));
            let mut radius = kind.spec().radius;
            if let Some(model) = model {
                if let Some(r) = optics
                    .get(&f.id)
                    .and_then(|g| g.beam_radius)
                    .filter(|r| r.is_finite() && *r > 0.)
                {
                    radius = r;
                }
                let mut lo = [f32::INFINITY; 3];
                let mut hi = [f32::NEG_INFINITY; 3];
                for v in &model.0 {
                    for j in 0..3 {
                        lo[j] = lo[j].min(v[j]);
                        hi[j] = hi[j].max(v[j]);
                    }
                }
                center = mul(add(hi, lo), 0.5);
                // Fit the actual bounding sphere, including the near corners
                // as the inspection camera orbits an asymmetric housing.
                let radius_from_center = model
                    .0
                    .iter()
                    .map(|v| {
                        let [x, y, z] = sub([v[0], v[1], v[2]], center);
                        x.hypot(y).hypot(z)
                    })
                    .fold(0.05, f32::max);
                width = radius_from_center * 2.48;
                // The importer's negative material tags belong to whole
                // triangles. Strip them when packing the immutable GPU mesh.
                let count = if articulation.is_some() { 3 } else { 1 };
                for joint in 0..count {
                    let start = mesh.len() as u32;
                    for tri in model.0.chunks_exact(3) {
                        let group = if count == 1 {
                            0
                        } else if tri[0][9] == -2. {
                            2
                        } else if tri[0][9] == -1. {
                            1
                        } else {
                            0
                        };
                        if group == joint {
                            mesh.extend(tri.iter().map(|&v| {
                                let mut v = v;
                                v[9] = v[9].max(0.);
                                v
                            }));
                        }
                    }
                    let verts = start..mesh.len() as u32;
                    if !verts.is_empty() {
                        rig.parts.push(Part {
                            verts,
                            fixtures: vec![i],
                            cell: None,
                            joint,
                        });
                    }
                }
            }
            rig.lamps.push(Lamp {
                cells: Segments::new(f, kind),
                kind,
                center,
                width,
                pivot,
                imported: model.is_some(),
                articulation,
                radius,
                poses: [[[0.; 4]; 4]; 3],
            });
        }
        for &kind in Kind::ALL {
            let fixtures: Vec<_> = rig
                .lamps
                .iter()
                .enumerate()
                .filter(|(_, f)| !f.imported && f.kind == kind)
                .map(|(i, _)| i)
                .collect();
            if fixtures.is_empty() {
                continue;
            }
            for (joint, mut part) in kind.build().into_iter().enumerate() {
                if joint == 2 && fixtures.iter().any(|&i| rig.lamps[i].cells.is_some()) {
                    rig.split_lenses(&mut part.0, &fixtures, mesh);
                }
                if part.0.is_empty() {
                    continue;
                }
                let start = mesh.len() as u32;
                mesh.extend(part.0);
                rig.parts.push(Part {
                    verts: start..mesh.len() as u32,
                    fixtures: fixtures.clone(),
                    cell: None,
                    joint,
                });
            }
        }
        stage.rig = rig;
    }

    // Keep a single instanced housing. Only the emissive triangles are
    // partitioned, once per distinct physical layout (DMX order may differ).
    fn split_lenses(
        &mut self,
        vertices: &mut Vec<Vertex>,
        lamps: &[usize],
        mesh: &mut Vec<Vertex>,
    ) {
        let mut groups = std::collections::BTreeMap::<Vec<[u32; 2]>, Vec<usize>>::new();
        for &i in lamps {
            let key = self.lamps[i]
                .cells
                .as_ref()
                .map(|map| map.cells.iter().map(|c| c.at.map(f32::to_bits)).collect())
                .unwrap_or_default();
            groups.entry(key).or_default().push(i);
        }
        let mut lenses = Vec::new();
        for tri in std::mem::take(vertices).chunks_exact(3) {
            if tri[0][9] == 4. {
                lenses.extend_from_slice(tri);
            } else {
                vertices.extend_from_slice(tri);
            }
        }
        for (_, fixtures) in groups {
            let layout = self.lamps[fixtures[0]].cells.as_ref();
            let mut parts = vec![vec![]; layout.map_or(1, |m| m.cells.len())];
            for tri in lenses.chunks_exact(3) {
                let p = [0, 1].map(|i| (tri[0][i] + tri[1][i] + tri[2][i]) / 3.);
                let cell = layout.map_or(0, |m| m.nearest(p));
                parts[cell].extend_from_slice(tri);
            }
            for (i, face) in parts.into_iter().enumerate() {
                if face.is_empty() {
                    continue;
                }
                let start = mesh.len() as u32;
                mesh.extend(face);
                self.parts.push(Part {
                    verts: start..mesh.len() as u32,
                    fixtures: fixtures.clone(),
                    joint: 2,
                    cell: layout.map(|_| i),
                });
            }
        }
    }

    pub fn read_cells(&mut self, patch: &visualizer::VisualizerSnapshot) {
        for (lamp, f) in self.lamps.iter_mut().zip(&patch.fixtures) {
            if let Some(map) = &mut lamp.cells {
                let data = patch
                    .dmx_previews
                    .iter()
                    .rev()
                    .find(|d| d.universe == f.universe)
                    .map(|d| d.values.as_slice())
                    .or_else(|| {
                        (patch.primary_dmx_universe == f.universe
                            && !patch.primary_dmx_values.is_empty())
                        .then_some(patch.primary_dmx_values.as_slice())
                    });
                map.read(f, data);
            }
        }
    }

    pub fn focus(&self, i: usize) -> (V, f32) {
        let lamp = &self.lamps[i];
        if lamp.imported {
            return (lamp.center, lamp.width);
        }
        let spec = lamp.kind.spec();
        if lamp.kind.bar() {
            return ([0.; 3], lamp.width.max(0.27) * spec.distance);
        }
        (
            [0., (spec.half[1] - spec.base).min(0.) * 0.46, 0.],
            spec.distance,
        )
    }
    pub fn update(
        &mut self,
        scene: &VisualizerScene,
        demo: bool,
        lasers: bool,
        time: f32,
        inspect: Option<usize>,
        lights: &mut Vec<Light>,
    ) {
        let identity = pose([0.; 3], X, Y, Z, [0.; 3]);
        for (i, b) in scene.beams.iter().enumerate() {
            let lamp = &mut self.lamps[i];
            let kind = lamp.kind;
            let laser = kind.laser();
            let offset = kind.spec().lens;
            let radius = lamp.radius;
            let rgb = if laser && !lasers {
                [0.; 3]
            } else {
                b.color.map(|v| v * v * b.intensity)
            };
            if let Some(map) = &mut lamp.cells {
                map.apply_shared_color(rgb);
            }
            let inspecting = inspect.is_some();
            // Hinge around the pan axis. Keep the base still as DMX changes.
            let p = if inspecting { [0.; 3] } else { lamp.pivot };
            let dir = if inspecting {
                if kind.spec().base > 0. {
                    unit([0.21, 0.23, 1.])
                } else {
                    Z
                }
            } else {
                unit(vec3(b.direction))
            };
            let has_fork = kind.fork();
            let sign = if !inspecting && p[1] > 1. && has_fork {
                -1.
            } else {
                1.
            };
            let up = mul(Y, sign);
            let mut right = if dir[0].hypot(dir[2]) < 1e-6 {
                // Keep a full-size horizontal bearing at vertical aim.
                let (s, c) = scene.fixtures[i].yaw_deg.to_radians().sin_cos();
                mul([c, 0., -s], sign)
            } else {
                unit(cross(up, dir))
            };
            let mut top = cross(dir, right);
            let roll = scene.fixtures[i].roll_deg.to_radians();
            // The boresight already includes the mount's roll. Rotating the
            // fork's X axis again would shear its frame relative to world up.
            if !inspecting && !has_fork && roll != 0. {
                let (s, c) = roll.sin_cos();
                right = add(mul(right, c), mul(top, s));
                top = cross(dir, right);
            }
            let width = if kind.bar() { lamp.width } else { 1. };
            let light = if inspecting { mul(rgb, 0.065) } else { rgb };
            let origin = if let Some(joints) = &lamp.articulation {
                let f = &scene.fixtures[i];
                let (fork, head, origin) = joints.motion(f.yaw_deg, f.pitch_deg, vec3(b.origin));
                lamp.poses = [identity, fork, head];
                origin
            } else if lamp.imported {
                lamp.poses = [identity; 3];
                vec3(b.origin)
            } else {
                lamp.poses = [
                    if kind == Kind::TiltBar {
                        pose(p, right, up, cross(right, up), rgb)
                    } else {
                        pose(p, mul(X, sign), up, Z, rgb)
                    },
                    pose(p, right, up, cross(right, up), rgb),
                    pose(p, mul(right, width), top, dir, light),
                ];
                let front = add(p, mul(dir, offset));
                if kind == Kind::F3200 {
                    add(front, add(mul(right, -0.035), mul(top, 0.018)))
                } else {
                    front
                }
            };
            if inspecting || kind.is_effect() || (lamp.cells.is_none() && rgb == [0.; 3]) {
                continue;
            }
            let (end, profile) = distribution(kind, radius, b);
            let mut emit = |pos: V, axis: V, color: V, scale: f32| {
                if color == [0.; 3] {
                    return;
                }
                let [r, g, b1] = mul(color, scale);
                lights.push([
                    pos[0],
                    pos[1],
                    pos[2],
                    if laser { -radius } else { radius },
                    axis[0],
                    axis[1],
                    axis[2],
                    b.length,
                    r,
                    g,
                    b1,
                    end,
                    0.,
                    0.,
                    0.,
                    0.,
                    profile[0],
                    profile[1],
                ]);
            };
            if demo && laser {
                for n in -4..=4 {
                    let scan = n as f32 * 0.075;
                    let slope = 0.52 + 0.08 * (time * 0.82).sin() + scan * 0.42;
                    let axis = add(dir, add(mul(right, -p[0].signum() * scan), mul(top, slope)));
                    emit(origin, unit(axis), rgb, 1.);
                }
            } else if laser {
                emit(origin, dir, rgb, 1.);
            } else if let Some(map) = &lamp.cells {
                let scale = 1. / map.cells.len() as f32;
                for (cell, src) in map.cells.iter().enumerate() {
                    let [x, y] = src.at;
                    emit(
                        add(origin, add(mul(right, x * width), mul(top, y))),
                        dir,
                        map.rgb(cell),
                        scale,
                    );
                }
            } else {
                let (nx, ny, sx, sy) = if lamp.imported {
                    (1, 1, 0., 0.)
                } else {
                    match kind {
                        Kind::Bar => (12, 1, width / 12., 0.),
                        Kind::MegaBar => (8, 1, width * (0.956 * 10. / 79. / 0.997), 0.),
                        Kind::TiltBar => (10, 1, 0.088, 0.),
                        Kind::Blinder => (2, 1, 0.26, 0.),
                        Kind::Blinder4 => (2, 2, 0.232, 0.232),
                        Kind::Matrix => (8, 4, 0.062, 0.062),
                        Kind::Strongpoint => (4, 1, 0.110, 0.),
                        Kind::Xenon => (6, 1, 0.071, 0.),
                        _ => (1, 1, 0., 0.),
                    }
                };
                for r in 0..ny {
                    for c in 0..nx {
                        let x = (c as f32 - (nx - 1) as f32 * 0.5) * sx;
                        let y = (r as f32 - (ny - 1) as f32 * 0.5) * sy;
                        emit(
                            add(origin, add(mul(right, x), mul(top, y))),
                            dir,
                            rgb,
                            1. / (nx * ny) as f32,
                        );
                    }
                }
            }
        }

        self.poses.clear();
        self.draws.clear();
        for (k, part) in self.parts.iter().enumerate() {
            let begin = self.poses.len() as u32;
            if k == 0 && inspect.is_none() {
                self.poses.push(identity);
            }
            for &i in &part.fixtures {
                if inspect.is_none_or(|s| i == s) {
                    let lamp = &self.lamps[i];
                    let mut transform = lamp.poses[part.joint];
                    if let (Some(slot), Some(map)) = (part.cell, &lamp.cells) {
                        let rgb = map.rgb(slot);
                        transform[3][..3]
                            .copy_from_slice(&mul(rgb, if inspect.is_some() { 0.22 } else { 1. }));
                    }
                    self.poses.push(transform);
                }
            }
            if self.poses.len() as u32 > begin {
                self.draws
                    .push((part.verts.clone(), begin..self.poses.len() as u32));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn par_angles_bound_half_and_tenth_intensity_and_default_to_thirty_degrees() {
        let mut b = crate::scene(&Show::demo()).beams.remove(0);
        b.beam_angle_deg = None;
        b.field_angle_deg = None;
        let (_, [half, exponent]) = distribution(Kind::MegaParEp, 0.08, &b);
        assert!((6. * half - 1.6077).abs() < 0.001);
        assert_eq!(exponent, 2.);
        b.beam_angle_deg = Some(15.);
        b.field_angle_deg = Some(30.);
        let (_, [half, exponent]) = distribution(Kind::Par, 0.08, &b);
        let at = |deg: f32| 2_f32.powf(-((deg * 0.5).to_radians().tan() / half).powf(exponent));
        assert!((at(15.) - 0.5).abs() < 0.001);
        assert!((at(30.) - 0.1).abs() < 0.001);
        assert_eq!(distribution(Kind::MegaBar, 0.01, &b).1, [0.; 2]);
    }

    fn transform(pose: Pose, [x, y, z]: V) -> V {
        std::array::from_fn(|i| pose[i][3] + x * pose[0][i] + y * pose[1][i] + z * pose[2][i])
    }
    fn close(actual: V, expected: V) {
        assert!(
            sub(actual, expected).iter().all(|v| v.abs() < 0.001),
            "{actual:?} != {expected:?}"
        );
    }

    #[test]
    fn live_plan_moves_the_bar_and_all_emitters_together() {
        let mut show = Show::demo();
        show.patch.fixtures.truncate(1);
        let f = &mut show.patch.fixtures[0];
        f.plan_length = Some(1.);
        f.geometries[0].matrix[11] = 0.4;
        for attr in &mut f.attribute_values {
            if !matches!(attr.attribute.as_str(), "Pan" | "Tilt") {
                attr.value = u16::MAX;
            }
        }
        let initial = crate::scene(&show);
        let mut stage = Stage::new(&initial, false, &show.style);
        Rig::build(&mut stage, &show, &initial, false, &HashMap::new());
        let rig = &mut stage.rig;
        let mut lights = Vec::new();
        rig.update(&initial, false, true, 0., None, &mut lights);
        let draws = rig.draws.clone();

        let f = &mut show.patch.fixtures[0];
        f.position = protocol::Vec3 {
            x: 3.,
            y: 2.,
            z: 1.,
        };
        f.rotation.yaw = 90.;
        f.plan_length = Some(2.4);
        assert!(rig.compatible(&show));
        let moved = crate::scene(&show);
        rig.reposition(&show, &moved);
        lights.clear();
        rig.update(&moved, false, true, 0., None, &mut lights);

        assert_eq!(rig.draws, draws);
        assert_eq!(lights.len(), 12);
        let bar = rig.lamps[0].poses[2];
        close(transform(bar, [0.; 3]), [3.332, 2., 1.]);
        for (i, light) in lights.iter().enumerate() {
            let x = (i as f32 + 0.5) / 12. - 0.5;
            close(transform(bar, [x, 0., 0.068]), [3.4, 2., 1. - 2.4 * x]);
            close(
                light[..3].try_into().unwrap(),
                transform(bar, [x, 0., 0.068]),
            );
            close(light[4..7].try_into().unwrap(), X);
        }
        show.patch.fixtures[0].plan_length = None;
        assert!(!rig.compatible(&show));
        show.patch.fixtures.clear();
        assert!(!rig.compatible(&show));
    }

    #[test]
    fn imported_mesh_and_emitter_share_mounted_pan_and_tilt() {
        let mut show = Show::demo();
        show.patch.fixtures.truncate(1);
        let f = &mut show.patch.fixtures[0];
        f.position = protocol::Vec3 {
            x: 2.,
            y: 3.,
            z: 4.,
        };
        f.rotation.yaw = 90.;
        f.rotation.roll = 90.;
        let mut beam = f.geometries[0].clone();
        let mut pan = beam.clone();
        pan.name = "Pan".into();
        pan.kind = "Axis".into();
        let mut tilt = pan.clone();
        tilt.name = "Tilt".into();
        tilt.parent = Some(pan.name.clone());
        tilt.matrix[7] = 1.;
        tilt.matrix[11] = 2.;
        beam.parent = Some(tilt.name.clone());
        beam.matrix[11] = 1.;
        beam.beam_radius = Some(0.013);
        f.geometries = vec![pan, tilt, beam];
        for control in &mut f.controls {
            if matches!(control.attribute.as_str(), "Pan" | "Tilt") {
                control.geometry = Some(control.attribute.clone());
            }
        }
        for attr in &mut f.attribute_values {
            attr.value = match attr.attribute.as_str() {
                "Pan" => 43_691, // approximately 90 degrees
                "Tilt" => 54_613,
                _ => u16::MAX,
            };
        }
        let mut mesh = Batch::default();
        for tag in [-2., 0., -1.] {
            mesh.0.extend([X, Y, Z].map(|p| vertex(p, Y, X, tag)));
        }
        let models = HashMap::from([(f.id, mesh)]);
        let frame = crate::scene(&show);
        let mut stage = Stage::new(&frame, false, &show.style);
        let first = stage.mesh.0.len();
        Rig::build(&mut stage, &show, &frame, false, &models);
        assert!(!stage.rig.compatible(&show));
        assert_eq!(stage.mesh.0.len(), first + 9);
        assert!(stage.mesh.0[first..].iter().all(|v| v[9] == 0.));
        let mut lights = Vec::new();
        stage.rig.update(&frame, false, true, 0., None, &mut lights);
        assert_eq!(lights.len(), 1);
        assert_eq!(lights[0][3], 0.013);
        let [base, fork, head] = stage.rig.lamps[0].poses;
        let t = [1., 5., 4.];
        close(transform(base, t), t);
        close(transform(fork, t), [1., 3., 2.]);
        close(transform(head, t), [1., 3., 2.]);
        close(transform(head, vec3(frame.beams[0].origin)), [2., 3., 2.]);
        close(lights[0][..3].try_into().unwrap(), [2., 3., 2.]);
        close(lights[0][4..7].try_into().unwrap(), X);
    }
}
