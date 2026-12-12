use protocol::{StageObjectKind, Vec3};
use visualizer::VisualizerScene;

pub type V = [f32; 3];
pub type Vertex = [f32; 10];
// Origin, axis, RGB receiver plane, PAR half-intensity slope and falloff exponent.
pub type Light = [f32; 18];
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
pub fn sub(a: V, b: V) -> V {
    add(a, mul(b, -1.))
}
pub fn unit(a: V) -> V {
    mul(a, 1. / (a[0].hypot(a[1]).hypot(a[2])).max(1e-7))
}
pub fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn vertex(p: V, n: V, c: V, k: f32) -> Vertex {
    [p[0], p[1], p[2], n[0], n[1], n[2], c[0], c[1], c[2], k]
}

#[derive(Default)]
pub struct Batch(pub Vec<Vertex>);
impl Batch {
    pub fn quad(&mut self, [a, b, c, d]: [V; 4], normal: V, color: V, material: f32) {
        self.0
            .extend([a, b, c, a, c, d].map(|p| vertex(p, normal, color, material)));
    }
    pub fn block(&mut self, center: V, size: V, color: V, material: f32, angle: f32) {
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
    pub fn tube(&mut self, a: V, b: V, r: f32, color: V, steps: u32) {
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
    pub fn ladder(&mut self, center: V, axis: V, web: V, len: f32, width: f32) {
        let r = (width * 0.1).min(0.026);
        let at = |t: f32, sign: f32| {
            add(
                center,
                add(
                    mul(axis, (t - 0.5) * len),
                    mul(web, (width * 0.5 - r) * sign),
                ),
            )
        };
        for sign in [-1., 1.] {
            self.tube(at(0., sign), at(1., sign), r, STEEL, 10);
        }
        let bays = (len / (width * 0.87)).ceil().clamp(1., 160.) as usize;
        let mut sign = 1.;
        for i in 0..bays {
            self.tube(
                at(i as f32 / bays as f32, sign),
                at((i + 1) as f32 / bays as f32, -sign),
                r * 0.34,
                STEEL,
                6,
            );
            sign = -sign;
        }
        for t in [0., 1.] {
            self.tube(at(t, -1.), at(t, 1.), r * 0.55, TRIM, 6);
        }
    }
    pub fn truss(&mut self, center: V, axis: V, side: V, length: f32, width: f32) {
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
            self.tube(p(0., a), p(1., a), (width * 0.073).min(0.028), STEEL, 8);
            for t in [0., 1.] {
                self.tube(p(t, a), p(t, b), width * 0.044, STEEL, 6);
            }
            for j in 0..bays {
                let t = (j + j % 2) as f32 / bays as f32;
                let u = (j + 1 - j % 2) as f32 / bays as f32;
                self.tube(p(t, a), p(u, b), (width * 0.035).min(0.015), TRIM, 5);
            }
        }
    }
}

pub struct Stage {
    pub posts: Vec<crate::structure::Post>,
    pub mesh: Batch,
    pub rig: crate::rig::Rig,
    pub center: V,
    pub span: V,
    pub scale: f32,
}
impl Stage {
    pub fn new(scene: &VisualizerScene, demo: bool, style: &crate::structure::Style) -> Self {
        use crate::structure::{Post, Support};
        let mut posts = Vec::new();
        let mut room = crate::room::Room::default();
        let mut mesh = Batch::default();
        let mut min = vec3(scene.bounds.min);
        let mut max = vec3(scene.bounds.max);
        min[1] = min[1].min(0.);
        max[1] = max[1].max(3.);
        let height = max[1] + 0.72;
        if demo {
            // Short omega brackets on both bottom chords of a 36 cm square truss.
            for f in &scene.fixtures {
                let p = vec3(f.position);
                if p[1] < 5. {
                    continue;
                }
                for x in [-0.118, 0.118] {
                    mesh.block(add(p, [x, 0.47, 0.]), [0.042, 0.025, 0.38], TRIM, 0., 0.);
                    for z in [-0.162, 0.162] {
                        mesh.block(add(p, [x, 0.504, z]), [0.038, 0.075, 0.032], TRIM, 0., 0.);
                        mesh.tube(
                            add(p, [x - 0.022, 0.558, z]),
                            add(p, [x + 0.022, 0.558, z]),
                            0.043,
                            STEEL,
                            12,
                        );
                    }
                }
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
                    let top = style.height(o.id, height + width * 0.5);
                    let support = style.support(o.id, &o.label);
                    let tower = support == Support::Tower;
                    let flat = style.flat.contains(&o.id);
                    if support == Support::Rail {
                        // Narrow ceiling track, slot and suspension fittings.
                        let length = w.max(d);
                        let c = p(0., top - 0.02, 0.);
                        let angle = if w >= d {
                            a
                        } else {
                            a + std::f32::consts::FRAC_PI_2
                        };
                        mesh.block(c, [length, 0.04, 0.048], TRIM, 6., angle);
                        mesh.block(
                            add(c, [0., -0.021, 0.]),
                            [length, 0.003, 0.019],
                            SHELL,
                            0.,
                            angle,
                        );
                        let count = (length / 1.5).ceil().clamp(1., 32.) as u32;
                        for i in 0..=count {
                            let q = add(
                                c,
                                mul(axis, length * 0.96 * (i as f32 / count as f32 - 0.5)),
                            );
                            mesh.block(
                                add(q, mul(Y, 0.025)),
                                [0.085, 0.022, 0.062],
                                STEEL,
                                6.,
                                angle,
                            );
                            mesh.tube(add(q, mul(Y, 0.035)), add(q, mul(Y, 0.18)), 0.006, STEEL, 8);
                            mesh.block(
                                add(q, mul(Y, 0.18)),
                                [0.074, 0.009, 0.074],
                                TRIM,
                                6.,
                                angle,
                            );
                        }
                    } else if !tower && flat {
                        mesh.ladder(p(0., top - width * 0.5, 0.), axis, Y, w.max(d), width);
                    } else if !tower {
                        mesh.truss(p(0., top - width * 0.5, 0.), axis, side, w.max(d), width);
                    }
                    max[1] = max[1].max(top);
                    let ends: &[f32] = match support {
                        Support::Tower => &[0.],
                        Support::Suspended | Support::Rail => &[],
                        Support::Start => &[-1.],
                        Support::End => &[1.],
                        Support::Both => &[-1., 1.],
                    };
                    for &sign in ends {
                        let foot = add(
                            p(0., 0., 0.),
                            mul(axis, sign * (w.max(d) - width).max(0.) * 0.5),
                        );
                        Post {
                            id: o.id,
                            foot,
                            width,
                            angle: if w >= d {
                                a
                            } else {
                                a + std::f32::consts::FRAC_PI_2
                            },
                            flat,
                            height: if tower { top } else { top - width * 0.94 },
                        }
                        .insert(&mut posts);
                    }
                }
                Screen | Mask => {
                    let h = style.height(
                        o.id,
                        if o.kind == Mask {
                            height
                        } else {
                            (w * 9. / 16.).max(1.)
                        },
                    );
                    let bottom = style.bottoms.get(&o.id).copied().unwrap_or(0.);
                    let gain = if o.kind == Mask { 0.26 } else { 0.9 };
                    room.panel(
                        p(0., (h + bottom) * 0.5, 0.),
                        [w, h - bottom, d],
                        a,
                        mul(tint.unwrap_or([1.; 3]), gain),
                    );
                    mesh.block(
                        p(0., (h + bottom) * 0.5, 0.),
                        [w, h - bottom, d],
                        tint.map_or(SHELL, |t| mul(t, 0.19)),
                        0.,
                        a,
                    );
                    max[1] = max[1].max(h);
                }
                Stage | Riser => {
                    let top = if o.kind == Riser {
                        style.height(o.id, 0.52_f32)
                    } else {
                        0.
                    };
                    max[1] = max[1].max(top);
                    let h = if o.kind == Riser {
                        top - style.bottoms.get(&o.id).copied().unwrap_or(0.)
                    } else {
                        0.42
                    };
                    let col = tint.map_or(SHELL, |t| add(SHELL, mul(t, 0.085)));
                    let pos = p(0., top - h / 2., 0.);
                    let size = [w, h, d];
                    if w.max(d) > 0.25 {
                        room.panel(
                            pos,
                            size,
                            a,
                            tint.map_or([0.67; 3], |t| add([0.25; 3], mul(t, 0.55))),
                        );
                    }
                    mesh.block(pos, size, col, 1., a);
                    if demo {
                        // Black skirt, a metal lip and individual deck panels.
                        mesh.block(p(0., top - 0.045, d / 2.), [w, 0.045, 0.022], TRIM, 6., a);
                        for i in 0..w.ceil() as i32 {
                            let x = i as f32 - w / 2. + 0.14;
                            mesh.block(
                                p(x, top - 0.048, d / 2. + 0.012),
                                [0.014, 0.014, 0.01],
                                STEEL,
                                6.,
                                a,
                            );
                        }
                    }
                }
            }
        }
        let has_deck = scene.stage_objects.iter().any(|o| o.kind == Stage);
        for post in &mut posts {
            // Stage top is Y=0. Beyond its footprint the venue floor is lower.
            if has_deck
                && !scene.stage_objects.iter().any(|o| {
                    if o.kind != Stage {
                        return false;
                    }
                    let (s, c) = o.rotation_deg.to_radians().sin_cos();
                    let [x, _, z] = sub(post.foot, vec3(o.position));
                    (x * c + z * s).abs() <= o.width * 0.5 && (z * c - x * s).abs() <= o.depth * 0.5
                })
            {
                post.foot[1] = if demo { -0.48 } else { -0.42 };
                post.height -= post.foot[1];
            }
            post.draw(&mut mesh);
            for i in [0, 2] {
                min[i] = min[i].min(post.foot[i] - post.base() * 0.71);
                max[i] = max[i].max(post.foot[i] + post.base() * 0.71);
            }
        }
        for s in &scene.video_surfaces {
            let p = vec3(s.position);
            room.panel(
                p,
                [s.width, s.height, 0.04],
                s.rotation_deg.to_radians(),
                [0.44; 3],
            );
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
        if !demo || !has_deck {
            let floor = if has_deck { -0.42 } else { 0. };
            room.panel(
                [center[0], floor - 0.09, center[2]],
                [scale * 1.35, 0.18, scale * 1.35],
                0.,
                [0.46; 3],
            );
            mesh.block(
                [center[0], floor - 0.09, center[2]],
                [scale * 1.35, 0.18, scale * 1.35],
                SHELL,
                1.,
                0.,
            );
        }
        if demo {
            room.panel([0., 4.25, -5.5], [20., 9.5, 0.08], 0., [0.22; 3]);
            room.panel([0., -0.55, 0.], [39., 0.14, 30.], 0., [0.35; 3]);
            // Overlapping pleats of a matte black upstage drape.
            for i in 0..360 {
                let corner = |j: i32, y: f32| {
                    let x = j as f32 / 18. - 10.;
                    [
                        x,
                        y,
                        -5.5 + 0.087 * (x * 16.8 + 0.12 * y).sin() + 0.035 * (x * 5.1).sin(),
                    ]
                };
                let a = corner(i, -0.5);
                let b = corner(i + 1, -0.5);
                mesh.quad(
                    [a, b, corner(i + 1, 9.), corner(i, 9.)],
                    unit(cross(sub(b, a), Y)),
                    [0.011, 0.012, 0.022],
                    2.,
                );
            }
            mesh.block(
                [0., -0.55, 0.],
                [39., 0.14, 30.],
                [0.015, 0.017, 0.021],
                1.,
                0.,
            );
        }
        room.bounds(center, span);
        Self {
            posts,
            mesh,
            rig: crate::rig::Rig::empty(room),
            center,
            span,
            scale,
        }
    }
}
