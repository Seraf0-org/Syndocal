//! Local meshes are uploaded once. A frame changes only the rigid transforms,
//! emitted RGB and the light instances, including for a dark moving head.
use crate::{fixed, geometry::*, moving, profile, show::Show};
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

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum Kind {
    Spot,
    Wash,
    Bar,
    Par,
    Blinder,
    Laser,
}
impl Kind {
    fn detect(f: &protocol::PatchedFixtureSummary) -> Self {
        let name = format!("{} {}", f.profile_name, f.label).to_lowercase();
        let has = |terms: &[&str]| terms.iter().any(|k| name.contains(k));
        if has(&["laser", "レーザー"])
            || f.geometries.iter().any(|g| {
                g.beam_type
                    .as_deref()
                    .is_some_and(|t| t.eq_ignore_ascii_case("laser"))
            })
        {
            Self::Laser
        } else if has(&["blinder", "ブラインダー", "strobe", "ストロボ"]) {
            Self::Blinder
        } else if has(&[
            "batten",
            "pixelbar",
            "ledbar",
            " bar",
            "strip",
            "バーライト",
        ]) || f.plan_length.is_some()
        {
            Self::Bar
        } else if has(&[
            "par can",
            "parcan",
            "パーライト",
            "led par",
            "par64",
            "par 64",
        ]) || name.starts_with("par ")
        {
            Self::Par
        } else if has(&["wash", "ウォッシュ"]) {
            Self::Wash
        } else {
            Self::Spot
        }
    }
    fn aperture(self) -> (f32, f32) {
        match self {
            Self::Spot => (0.225, 0.085),
            Self::Wash => (0.15, 0.145),
            Self::Bar => (0.068, 0.028),
            Self::Par => (0.16, 0.095),
            Self::Blinder => (0.1, 0.1),
            Self::Laser => (0.16, 0.004),
        }
    }
    fn placement(
        self,
        f: &protocol::PatchedFixtureSummary,
        optic: Option<&FixtureGeometryNode>,
    ) -> (V, f32) {
        // An authored beam marks the lens at rest, not the tilt pivot.
        let pivot = optic.map_or_else(
            || vec3(f.position),
            |g| sub(vec3(g.position), mul(vec3(g.direction), self.aperture().0)),
        );
        let width = if self == Kind::Bar {
            f.plan_length.unwrap_or(1.).clamp(0.08, 12.)
        } else {
            1.
        };
        (pivot, width)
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

struct Part {
    verts: Range<u32>,
    fixtures: Vec<usize>,
    joint: usize,
}
struct Lamp {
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
    parts: Vec<Part>,
    lamps: Vec<Lamp>,
    pub truss_height: f32,
    pub draws: Vec<(Range<u32>, Range<u32>)>,
    pub poses: Vec<Pose>,
}
impl Rig {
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
                .zip(&show.patch.fixtures)
                .all(|(lamp, f)| !lamp.imported && lamp.kind == Kind::detect(f))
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
            ..Self::default()
        };
        let mesh = &mut stage.mesh.0;
        rig.parts.push(Part {
            verts: 0..mesh.len() as u32,
            fixtures: vec![],
            joint: 0,
        });
        let optics = optics(scene);
        for (i, f) in show.patch.fixtures.iter().enumerate() {
            let kind = Kind::detect(f);
            let optic = if demo {
                None
            } else {
                optics.get(&f.id).copied()
            };
            let (pivot, mut width) = kind.placement(f, optic);
            let mut center = pivot;
            let model = models.get(&f.id);
            let articulation = model.and_then(|_| Articulation::new(f));
            let mut radius = kind.aperture().1;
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
                            joint,
                        });
                    }
                }
            }
            rig.lamps.push(Lamp {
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
        for kind in [
            Kind::Spot,
            Kind::Wash,
            Kind::Par,
            Kind::Bar,
            Kind::Laser,
            Kind::Blinder,
        ] {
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
            let [mut a, mut b, mut c] = std::array::from_fn(|_| Batch::default());
            match kind {
                Kind::Spot | Kind::Wash => {
                    moving::build(&mut a, &mut b, &mut c, kind == Kind::Wash)
                }
                Kind::Bar => fixed::bar(&mut c),
                Kind::Laser => fixed::laser(&mut c),
                Kind::Par => fixed::par_split(&mut b, &mut c),
                Kind::Blinder => fixed::blinder(&mut c),
            }
            for (joint, part) in [a, b, c].into_iter().enumerate() {
                if part.0.is_empty() {
                    continue;
                }
                let start = mesh.len() as u32;
                mesh.extend(part.0);
                rig.parts.push(Part {
                    verts: start..mesh.len() as u32,
                    fixtures: fixtures.clone(),
                    joint,
                });
            }
        }
        stage.rig = rig;
    }

    pub fn focus(&self, i: usize) -> (V, f32) {
        let lamp = &self.lamps[i];
        if lamp.imported {
            return (lamp.center, lamp.width);
        }
        match lamp.kind {
            Kind::Spot | Kind::Wash => ([0., -0.11, 0.], 1.02),
            Kind::Bar => ([0.; 3], lamp.width * 0.92),
            Kind::Par | Kind::Blinder => ([0.; 3], 0.72),
            Kind::Laser => ([0.; 3], 0.59),
        }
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
            let laser = kind == Kind::Laser;
            let offset = kind.aperture().0;
            let radius = lamp.radius;
            let rgb = if laser && !lasers {
                [0.; 3]
            } else {
                b.color.map(|v| v * v * b.intensity)
            };
            let inspecting = inspect.is_some();
            // Hinge around the pan axis. Keep the base still as DMX changes.
            let p = if inspecting { [0.; 3] } else { lamp.pivot };
            let dir = if inspecting {
                if matches!(kind, Kind::Spot | Kind::Wash) {
                    unit([0.21, 0.23, 1.])
                } else {
                    Z
                }
            } else {
                unit(vec3(b.direction))
            };
            let has_fork = matches!(kind, Kind::Spot | Kind::Wash | Kind::Par);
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
            let width = if kind == Kind::Bar { lamp.width } else { 1. };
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
                    pose(p, mul(X, sign), up, Z, rgb),
                    pose(p, right, up, cross(right, up), rgb),
                    pose(p, mul(right, width), top, dir, light),
                ];
                add(p, mul(dir, offset))
            };
            if inspecting || rgb == [0.; 3] {
                continue;
            }
            let mut emit = |pos: V, axis: V, scale: f32, end: f32| {
                let [r, g, b1] = mul(rgb, scale);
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
                ]);
            };
            if demo && laser {
                for n in -4..=4 {
                    let scan = n as f32 * 0.075;
                    let slope = 0.52 + 0.08 * (time * 0.82).sin() + scan * 0.42;
                    let axis = add(dir, add(mul(right, -p[0].signum() * scan), mul(top, slope)));
                    emit(origin, unit(axis), 1., 0.008);
                }
            } else if laser {
                emit(origin, dir, 1., 0.008);
            } else {
                let end = b
                    .field_angle_deg
                    .or(b.beam_angle_deg)
                    .filter(|a| *a > 0. && *a < 179.)
                    .map_or(b.radius, |a| {
                        radius + b.length * (a.to_radians() * 0.5).tan()
                    })
                    .max(radius);
                let cells = match kind {
                    Kind::Bar if !lamp.imported => 12,
                    Kind::Blinder if !lamp.imported => 2,
                    _ => 1,
                };
                for j in 0..cells {
                    let x = if cells == 2 {
                        (j as f32 - 0.5) * 0.26
                    } else {
                        ((j as f32 + 0.5) / cells as f32 - 0.5) * width
                    };
                    emit(add(origin, mul(right, x)), dir, 1. / cells as f32, end);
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
                    self.poses.push(self.lamps[i].poses[part.joint]);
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
        let mut stage = Stage::new(&initial, false);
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
        let mut stage = Stage::new(&frame, false);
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
