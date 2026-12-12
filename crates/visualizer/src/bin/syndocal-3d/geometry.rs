use protocol::{StageObjectKind, Vec3};
use visualizer::{
    build_fixture_model_primitive_mesh, build_fixture_model_render_plans, VisualizerScene,
};

pub type V = [f32; 3];
pub type Vertex = [f32; 10];
pub type Light = [f32; 12];
const Y: V = [0., 1., 0.];
const Z: V = [0., 0., 1.];
const STEEL: V = [0.36, 0.42, 0.5];
const SHELL: V = [0.045, 0.06, 0.085];
const TRIM: V = [0.16, 0.20, 0.26];

pub fn vec3(p: Vec3) -> V {
    [p.x, p.y, p.z]
}
pub fn mul(a: V, s: f32) -> V {
    a.map(|v| v * s)
}
pub fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V, b: V) -> V {
    add(a, mul(b, -1.))
}
fn unit(a: V) -> V {
    mul(a, 1. / (a[0].hypot(a[1]).hypot(a[2])).max(1e-7))
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn vertex(p: V, n: V, c: V, k: f32) -> Vertex {
    [p[0], p[1], p[2], n[0], n[1], n[2], c[0], c[1], c[2], k]
}

#[derive(Default)]
pub struct Batch(pub Vec<Vertex>);
impl Batch {
    fn quad(&mut self, [a, b, c, d]: [V; 4], normal: V, color: V, material: f32) {
        self.0
            .extend([a, b, c, a, c, d].map(|p| vertex(p, normal, color, material)));
    }
    fn block(&mut self, center: V, size: V, color: V, material: f32, angle: f32) {
        let (s, c) = angle.sin_cos();
        let axes = [[c, 0., s], Y, [-s, 0., c]];
        let half = [0, 1, 2].map(|i| mul(axes[i], size[i] * 0.5));
        for i in 0..3 {
            let u = half[(i + 1) % 3];
            let v = half[(i + 2) % 3];
            for sign in [-1., 1.] {
                let p = add(center, mul(half[i], sign));
                self.quad(
                    [
                        sub(sub(p, u), v),
                        sub(add(p, u), v),
                        add(add(p, u), v),
                        add(sub(p, u), v),
                    ],
                    mul(axes[i], sign),
                    color,
                    material,
                );
            }
        }
    }
    fn tube(&mut self, a: V, b: V, r: f32, color: V, steps: u32) {
        let axis = unit(sub(b, a));
        let u = unit(cross(axis, if axis[1].abs() > 0.95 { Z } else { Y }));
        let v = cross(axis, u);
        let mut prev = mul(u, r);
        for i in 1..=steps {
            let (s, c) = (i as f32 * std::f32::consts::TAU / steps as f32).sin_cos();
            let next = add(mul(u, r * c), mul(v, r * s));
            self.quad(
                [add(a, prev), add(b, prev), add(b, next), add(a, next)],
                unit(add(prev, next)),
                color,
                0.,
            );
            prev = next;
        }
    }
    fn truss(&mut self, center: V, axis: V, side: V, length: f32, width: f32) {
        let up = cross(side, axis);
        let r = width * 0.45;
        let corners = [[-r, -r], [r, -r], [r, r], [-r, r]];
        let bays = (length / (1.6 * width)).ceil().clamp(1., 96.) as usize;
        let p = |t: f32, [y, z]: [f32; 2]| {
            add(
                center,
                add(mul(axis, (t - 0.5) * length), add(mul(up, y), mul(side, z))),
            )
        };
        for (i, &a) in corners.iter().enumerate() {
            let b = corners[(i + 1) % 4];
            self.tube(p(0., a), p(1., a), 0.032, STEEL, 6);
            for j in 0..bays {
                let t = (j + j % 2) as f32 / bays as f32;
                let u = (j + 1 - j % 2) as f32 / bays as f32;
                self.tube(p(t, a), p(u, b), 0.014, TRIM, 4);
            }
        }
    }
}

pub struct Stage {
    pub mesh: Batch,
    pub city: Batch,
    pub center: V,
    pub span: V,
    pub scale: f32,
}
impl Stage {
    pub fn new(scene: &VisualizerScene, demo: bool) -> Self {
        let mut mesh = Batch::default();
        let mut min = vec3(scene.bounds.min);
        let mut max = vec3(scene.bounds.max);
        min[1] = min[1].min(0.);
        max[1] = max[1].max(3.);
        let height = max[1] + 0.62;
        let mut modeled = std::collections::HashSet::new();
        for plan in build_fixture_model_render_plans(scene) {
            if let Some(m) = build_fixture_model_primitive_mesh(&plan) {
                modeled.insert(m.fixture_id);
                mesh.0.extend(m.indices.into_iter().map(|i| {
                    let v = &m.vertices[i as usize];
                    vertex(vec3(v.position), vec3(v.normal), TRIM, 0.)
                }));
            }
        }
        for f in &scene.fixtures {
            if modeled.contains(&f.id) {
                continue;
            }
            let p = vec3(f.position);
            let sign = if p[1] > 1. { 1. } else { -1. };
            mesh.block(
                add(p, [0., sign * 0.27, 0.]),
                [0.54, 0.12, 0.36],
                TRIM,
                0.,
                0.,
            );
            for x in [-0.215, 0.215] {
                mesh.block(
                    add(p, [x, sign * 0.12, 0.]),
                    [0.055, 0.30, 0.16],
                    SHELL,
                    0.,
                    0.,
                );
            }
            mesh.block(p, [0.33, 0.30, 0.30], SHELL, 0., 0.);
            if demo && sign > 0. {
                mesh.tube(
                    add(p, [0., 0.32, 0.]),
                    add(p, [0., 0.52, 0.]),
                    0.05,
                    STEEL,
                    6,
                );
            }
        }
        use StageObjectKind::*;
        for o in &scene.stage_objects {
            let (w, d, a) = (o.width, o.depth, o.rotation_deg.to_radians());
            let (s, c) = a.sin_cos();
            let u = [c, 0., s];
            let v = [-s, 0., c];
            let p = |x, y, z| {
                add(
                    vec3(o.position),
                    add([0., y, 0.], add(mul(u, x), mul(v, z))),
                )
            };
            let tint = o
                .color
                .as_ref()
                .and_then(|hex| u32::from_str_radix(hex.trim_start_matches('#'), 16).ok())
                .map(|rgb| [16, 8, 0].map(|shift| ((rgb >> shift) & 255u32) as f32 / 255.));
            // SDC stage objects have a 2D footprint only. Infer elevations for preview.
            match o.kind {
                Truss => {
                    let width = w.min(d).clamp(0.18, 0.6);
                    let (axis, side) = if w >= d { (u, v) } else { (v, u) };
                    mesh.truss(p(0., height, 0.), axis, side, w.max(d), width);
                    max[1] = max[1].max(height + width / 2.);
                    if demo {
                        for x in [-w / 2., w / 2.] {
                            mesh.truss(p(x, height / 2., 0.), Y, Z, height, width);
                        }
                    }
                }
                Screen | Mask => {
                    let h = if o.kind == Mask {
                        height
                    } else {
                        (w * 9. / 16.).max(1.)
                    };
                    mesh.block(
                        p(0., h / 2., 0.),
                        [w, h, d],
                        tint.map_or(SHELL, |t| mul(t, 0.19)),
                        0.,
                        a,
                    );
                    max[1] = max[1].max(h);
                }
                Stage | Riser => {
                    let top = if o.kind == Riser { 0.52_f32 } else { 0. };
                    let h = top.max(0.42);
                    let col = tint.map_or(SHELL, |t| add(SHELL, mul(t, 0.085)));
                    mesh.block(p(0., top - h / 2., 0.), [w, h, d], col, 1., a);
                    if demo {
                        for edge in [-1., 1.] {
                            mesh.block(
                                p(0., top - 0.065, edge * d / 2.),
                                [w, 0.023, 0.025],
                                if top > 0. {
                                    [2., 0.52, 0.12]
                                } else {
                                    [0.07, 0.65, 1.35]
                                },
                                3.,
                                a,
                            );
                            mesh.block(
                                p(edge * w / 2., top - 0.065, 0.),
                                [0.025, 0.023, d],
                                TRIM,
                                3.,
                                a,
                            );
                        }
                        for x in 0..w.ceil() as i32 {
                            mesh.block(
                                p(x as f32 - w / 2., top - h / 2., d / 2.),
                                [0.02, h, 0.025],
                                TRIM,
                                0.,
                                a,
                            );
                        }
                    }
                }
            }
        }
        for s in &scene.video_surfaces {
            let p = vec3(s.position);
            let color = if s.enabled && !s.blackout {
                mul([0.065, 0.3, 0.55], s.opacity)
            } else {
                SHELL
            };
            mesh.block(
                p,
                [s.width, s.height, 0.04],
                color,
                3.,
                s.rotation_deg.to_radians(),
            );
            for (i, r) in [s.width / 2., s.height / 2., s.width / 2.]
                .into_iter()
                .enumerate()
            {
                min[i] = min[i].min(p[i] - r);
                max[i] = max[i].max(p[i] + r);
            }
        }
        let center = mul(add(max, min), 0.5);
        let span = sub(max, min);
        let scale = span[0].max(span[2]).max(span[1] * 1.6).max(6.);
        if !scene.stage_objects.iter().any(|o| o.kind == Stage) {
            mesh.block(
                [center[0], -0.09, center[2]],
                [scale * 1.35, 0.18, scale * 1.35],
                SHELL,
                1.,
                0.,
            );
        }
        Self {
            mesh,
            city: skyline(center, scale),
            center,
            span,
            scale,
        }
    }
}

// Several rings of distinct silhouettes. Windows are shaded procedurally.
fn skyline(center: V, scale: f32) -> Batch {
    let mut b = Batch::default();
    let mut seed = 191u32;
    let mut rand = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed as f32 / u32::MAX as f32
    };
    let p = |x, y, z| add([center[0], 0., center[2]], mul([x, y, z], scale));
    for ring in 0..3 {
        let count = 32 + ring * 15;
        for i in 0..count {
            let (s, c) = (i as f32 / count as f32 * std::f32::consts::TAU).sin_cos();
            let r = 3.1 + ring as f32 * 2.9 + rand() * 0.7;
            let (x, z) = (r * s, r * c);
            let h = (0.4 + rand().powi(2) * 2.5 + ring as f32 * 0.37) * (0.32 + s.abs());
            let (w, d) = (0.22 + rand() * 0.27, 0.28 + rand() * 0.2);
            let color = mul([0.09, 0.13, 0.20], 0.62 + rand() * 0.55);
            b.block(p(x, h / 2. - 0.08, z), mul([w, h, d], scale), color, 2., 0.);
            b.block(
                p(x, h - 0.066, z),
                mul([w * 1.045, 0.018, d * 1.045], scale),
                TRIM,
                0.,
                0.,
            );
            for _ in 0..4 {
                let off = (rand() - 0.5) * w * 0.62;
                b.block(
                    p(x + off, h - 0.06, z),
                    mul([w * 0.19, rand() * 0.17, d * 0.5], scale),
                    SHELL,
                    0.,
                    0.,
                );
            }
            if rand() > 0.6 {
                b.tube(
                    p(x, h - 0.06, z),
                    p(x, h + 0.22, z),
                    scale * 0.003,
                    STEEL,
                    4,
                );
                b.block(
                    p(x, h + 0.22, z),
                    [0.01 * scale; 3],
                    [3., 0.16, 0.02],
                    3.,
                    0.,
                );
            }
        }
    }
    for x in [-1.55, 1.55] {
        for i in 0..7 {
            let z = i as f32 * 0.5 - 2.5;
            b.block(
                p(x, 0.11, z),
                mul([0.074, 0.38, 0.09], scale),
                SHELL,
                0.,
                0.,
            );
            b.block(p(x, 0.31, z), mul([0.22, 0.04, 0.52], scale), TRIM, 0., 0.);
            b.block(
                p(x - 0.1, 0.32, z),
                mul([0.01, 0.025, 0.52], scale),
                [1.1, 0.24, 0.04],
                3.,
                0.,
            );
        }
    }
    b
}
