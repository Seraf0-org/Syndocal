//! Original moving luminaires. All three meshes share the tilt bearing centre.
//! Pan transforms the fork and head together, tilt transforms only the head.
use crate::geometry::*;
use std::f32::consts::{FRAC_PI_2, TAU};

mod variants;
pub use variants::{beam, mini_beam, mini_gobo, mini_spot, tilt_bar, wash7, MINI_BEAM};

const X: V = [1., 0., 0.];
const UP: V = [0., 1., 0.];
const FRONT: V = [0., 0., 1.];
const REAR: V = [0., 0., -1.];
const ORIGIN: V = [0.; 3];

type Finish = (V, f32);
const CASING: Finish = ([0.054, 0.063, 0.079], 0.);
const RUBBER: Finish = ([0.025, 0.031, 0.041], 0.);
const RECESS: Finish = ([0.006, 0.009, 0.014], 0.);
const ALLOY: Finish = ([0.098, 0.119, 0.146], 6.);
const NICKEL: Finish = ([0.31, 0.36, 0.42], 6.);
const GLASS: Finish = ([0.025, 0.065, 0.092], 5.);
const LENS: Finish = ([1.; 3], 4.);
const DISPLAY: Finish = ([0.045, 0.61, 0.88], 3.);

pub fn build(base: &mut Batch, fork: &mut Batch, head: &mut Batch, wash: bool) {
    pedestal(base);
    yoke(fork);
    housing(head);
    if wash {
        wash_face(head);
    } else {
        spot_face(head);
    }
}

// Turn a profile of (radius, axial distance, finish) around an axis. The finish
// belongs to the span ending at that point. Split normals at sharp shoulders
// but interpolate them along the glass and around the moulded casing.
fn turn(
    b: &mut Batch,
    centre: V,
    axis: V,
    steps: usize,
    start: [f32; 2],
    profile: &[(f32, f32, Finish)],
) {
    let u = if axis[0].abs() > 0.9 { UP } else { X };
    let v = cross(axis, u);
    let point = |i: usize| {
        if i == 0 {
            start
        } else {
            [profile[i - 1].0, profile[i - 1].1]
        }
    };
    let slope = |i| {
        let [r, z] = point(i);
        let [s, t] = point(i + 1);
        unit([t - z, 0., r - s])
    };
    let blend = |a: V, b: V| {
        if a[0] * b[0] + a[2] * b[2] > 0.66 {
            unit(add(a, b))
        } else {
            a
        }
    };
    let radial = |j| {
        let (s, c) = (TAU * (j % steps) as f32 / steps as f32).sin_cos();
        add(mul(u, c), mul(v, s))
    };
    for (i, &(r1, z1, (colour, kind))) in profile.iter().enumerate() {
        let [r0, z0] = point(i);
        let n = slope(i);
        let n0 = if i > 0 { blend(n, slope(i - 1)) } else { n };
        let n1 = if i + 1 < profile.len() {
            blend(n, slope(i + 1))
        } else {
            n
        };
        let edge = |d| {
            let vert = |r: f32, z, f: V| {
                let p = add(centre, add(mul(d, r), mul(axis, z)));
                let normal = if r == 0. {
                    mul(axis, f[2].signum())
                } else {
                    add(mul(d, f[0]), mul(axis, f[2]))
                };
                vertex(p, normal, colour, kind)
            };
            [vert(r0, z0, n0), vert(r1, z1, n1)]
        };
        let mut a = edge(u);
        for j in 1..=steps {
            let c = edge(radial(j));
            if r0 > 0. {
                b.0.extend([a[0], c[0], c[1]]);
            }
            if r1 > 0. {
                b.0.extend([a[0], c[1], a[1]]);
            }
            a = c;
        }
    }
}

// Horizontal rounded rectangles, in order from the bottom up. Vary the
// footprint and centre between sections to shape the shoulders of each arm.
struct Section {
    centre: V,
    half_x: f32,
    half_z: f32,
    radius: f32,
}

fn loft(b: &mut Batch, sections: &[Section], (colour, kind): Finish) {
    const SIDES: usize = 16;
    let sample = |i: usize, ring: &Section| {
        let corner = i / 4;
        let angle = (corner as f32 + (i % 4) as f32 / 3.) * FRAC_PI_2;
        let (s, c) = angle.sin_cos();
        let sx = if corner == 0 || corner == 3 { 1. } else { -1. };
        let sz = if corner < 2 { -1. } else { 1. };
        let p = add(
            ring.centre,
            [
                sx * (ring.half_x - ring.radius) + c * ring.radius,
                0.,
                sz * (ring.half_z - ring.radius) - s * ring.radius,
            ],
        );
        (p, [-s, 0., -c])
    };
    for pair in sections.windows(2) {
        let edge = |i| {
            let (p, t) = sample(i, &pair[0]);
            let (q, _) = sample(i, &pair[1]);
            let n = unit(cross(t, sub(q, p)));
            [vertex(p, n, colour, kind), vertex(q, n, colour, kind)]
        };
        let mut a = edge(0);
        for j in 1..=SIDES {
            let c = edge(j % SIDES);
            b.0.extend([a[0], c[0], c[1], a[0], c[1], a[1]]);
            a = c;
        }
    }
    for (ring, sign) in [(&sections[0], -1.), (&sections[sections.len() - 1], 1.)] {
        let cap = |p| vertex(p, mul(UP, sign), colour, kind);
        for i in 0..SIDES {
            let a = cap(sample(i, ring).0);
            let c = cap(sample((i + 1) % SIDES, ring).0);
            b.0.extend([
                cap(ring.centre),
                if sign > 0. { a } else { c },
                if sign > 0. { c } else { a },
            ]);
        }
    }
}

fn moulding(b: &mut Batch, centre: V, size: V, radius: f32, paint: Finish) {
    let [x, y, z] = mul(size, 0.5);
    let bevel = (radius * 0.35).min(y * 0.42);
    let rings =
        [(-y, bevel), (-y + bevel, 0.), (y - bevel, 0.), (y, bevel)].map(|(h, d)| Section {
            centre: add(centre, mul(UP, h)),
            half_x: x - d,
            half_z: z - d,
            radius: radius - d,
        });
    loft(b, &rings, paint);
}

fn panel(b: &mut Batch, p: V, size: V, (colour, k): Finish) {
    b.block(p, size, colour, k, 0.);
}

fn screw(b: &mut Batch, p: V, axis: V) {
    // Low button head with a dark hexagonal socket.
    turn(
        b,
        p,
        axis,
        6,
        [0.004, -0.001],
        &[
            (0.0035, 0.0017, NICKEL),
            (0.0018, 0.0017, ALLOY),
            (0., 0.0017, RECESS),
        ],
    );
}

fn pedestal(b: &mut Batch) {
    for x in [-0.161, 0.161] {
        for z in [-0.101, 0.101] {
            turn(
                b,
                [x, 0., z],
                UP,
                12,
                [0., -0.460],
                &[
                    (0.023, -0.460, RUBBER),
                    (0.026, -0.457, RUBBER),
                    (0.026, -0.444, RUBBER),
                ],
            );
        }
    }
    moulding(b, [0., -0.439, 0.], [0.425, 0.021, 0.294], 0.033, RUBBER);
    moulding(b, [0., -0.399, 0.], [0.430, 0.066, 0.296], 0.036, CASING);
    moulding(b, [0., -0.362, 0.], [0.438, 0.019, 0.302], 0.038, ALLOY);
    turn(
        b,
        ORIGIN,
        UP,
        32,
        [0.146, -0.355],
        &[
            (0.144, -0.350, ALLOY),
            (0.136, -0.347, ALLOY),
            (0.130, -0.347, NICKEL),
            (0.130, -0.341, RUBBER),
            (0.125, -0.337, ALLOY),
            (0.125, -0.333, ALLOY),
            (0., -0.333, RUBBER),
        ],
    );
    for side in [-1., 1.] {
        // The open hand grips are fixed to the stationary base.
        for z in [-0.089, 0.089] {
            moulding(
                b,
                [side * 0.235, -0.401, z],
                [0.072, 0.032, 0.032],
                0.011,
                CASING,
            );
        }
        moulding(
            b,
            [side * 0.264, -0.401, 0.],
            [0.028, 0.033, 0.185],
            0.012,
            RUBBER,
        );
        for i in -4..=4 {
            panel(
                b,
                [side * 0.2148, -0.398, i as f32 * 0.014],
                [0.002, 0.038, 0.007],
                RECESS,
            );
        }
        for i in 0..8 {
            panel(
                b,
                [side * (0.093 + i as f32 * 0.0105), -0.399, 0.148],
                [0.005, 0.035, 0.002],
                RECESS,
            );
        }
        for y in [-0.422, -0.376] {
            screw(b, [side * 0.173, y, 0.148], FRONT);
            screw(b, [side * 0.173, y, -0.148], REAR);
        }
    }
    // Display, signal meter and four navigation keys.
    panel(b, [0., -0.399, 0.149], [0.152, 0.052, 0.006], RUBBER);
    panel(b, [-0.024, -0.399, 0.152], [0.080, 0.035, 0.002], GLASS);
    for i in 0..6 {
        let h = 0.005 + (i % 4) as f32 * 0.003;
        panel(
            b,
            [-0.055 + i as f32 * 0.006, -0.409 + h * 0.5, 0.153],
            [0.004, h, 0.001],
            DISPLAY,
        );
    }
    for (i, w) in [0.026, 0.019, 0.023].into_iter().enumerate() {
        panel(
            b,
            [-0.015 + w * 0.5, -0.391 - i as f32 * 0.007, 0.153],
            [w, 0.002, 0.001],
            DISPLAY,
        );
    }
    for x in [0.035, 0.055] {
        for y in [-0.409, -0.389] {
            turn(
                b,
                [x, y, 0.151],
                FRONT,
                10,
                [0.008, 0.],
                &[(0.007, 0.004, ALLOY), (0., 0.004, CASING)],
            );
        }
    }
    // Recessed rear connector wells with locking collars and contact pins.
    panel(b, [0., -0.399, -0.149], [0.300, 0.054, 0.006], RUBBER);
    for x in [-0.116, -0.063, 0.063, 0.116] {
        let p = [x, -0.399, -0.151];
        turn(
            b,
            p,
            REAR,
            16,
            [0.020, 0.],
            &[
                (0.019, 0.008, ALLOY),
                (0.016, 0.010, NICKEL),
                (0.014, 0.010, ALLOY),
                (0.013, 0.003, RECESS),
                (0., 0.003, RECESS),
            ],
        );
        for pin in 0..3 {
            let (s, c) = (TAU * pin as f32 / 3.).sin_cos();
            let q = add(p, [c * 0.007, s * 0.007, 0.]);
            turn(
                b,
                q,
                REAR,
                6,
                [0.0016, 0.002],
                &[(0.0016, 0.008, ALLOY), (0., 0.008, NICKEL)],
            );
        }
    }
    panel(b, [0., -0.399, -0.153], [0.048, 0.031, 0.006], ALLOY);
    panel(b, [0., -0.399, -0.156], [0.039, 0.022, 0.002], RECESS);
}

fn yoke(b: &mut Batch) {
    moulding(b, [0., -0.304, 0.], [0.445, 0.063, 0.168], 0.040, CASING);
    moulding(b, [0., -0.276, 0.], [0.380, 0.018, 0.146], 0.031, RUBBER);
    for side in [-1., 1.] {
        let axis = mul(X, side);
        let rings = [
            (-0.331, 0.195, 0.031, 0.069),
            (-0.316, 0.202, 0.039, 0.083),
            (-0.281, 0.207, 0.040, 0.085),
            (-0.235, 0.210, 0.035, 0.074),
            (-0.119, 0.211, 0.029, 0.056),
            (-0.065, 0.210, 0.030, 0.063),
            (-0.014, 0.210, 0.031, 0.071),
            (0.022, 0.210, 0.031, 0.067),
            (0.047, 0.210, 0.029, 0.051),
            (0.063, 0.210, 0.025, 0.031),
            (0.067, 0.210, 0.020, 0.016),
        ]
        .map(|(y, x, half_x, half_z)| Section {
            centre: [side * x, y, 0.],
            half_x,
            half_z,
            radius: 0.012,
        });
        loft(b, &rings, CASING);
        // Bearing spindle and the concentric steps of the outer hub cover.
        turn(
            b,
            ORIGIN,
            axis,
            24,
            [0.047, 0.125],
            &[
                (0.047, 0.165, RUBBER),
                (0.044, 0.168, ALLOY),
                (0.040, 0.168, NICKEL),
                (0.040, 0.190, RUBBER),
            ],
        );
        turn(
            b,
            ORIGIN,
            axis,
            32,
            [0.060, 0.231],
            &[
                (0.060, 0.242, RUBBER),
                (0.055, 0.247, ALLOY),
                (0.049, 0.247, ALLOY),
                (0.047, 0.245, RECESS),
                (0.043, 0.245, RECESS),
                (0.041, 0.249, NICKEL),
                (0.037, 0.251, ALLOY),
                (0., 0.251, CASING),
            ],
        );
        for i in 0..4 {
            let (s, c) = (FRAC_PI_2 * i as f32).sin_cos();
            screw(b, [side * 0.247, 0.052 * s, 0.052 * c], axis);
        }
        moulding(
            b,
            [side * 0.238, -0.150, 0.],
            [0.016, 0.143, 0.077],
            0.007,
            ALLOY,
        );
        for i in 0..8 {
            let y = -0.105 - i as f32 * 0.013;
            panel(b, [side * 0.246, y, 0.], [0.002, 0.006, 0.051], RECESS);
        }
        for z in [-0.048, 0.048] {
            screw(b, [side * 0.247, -0.295, z], axis);
        }
    }
}

const SHOULDER: [f32; 2] = [0.145, 0.068];

fn housing(b: &mut Batch) {
    turn(
        b,
        ORIGIN,
        FRONT,
        48,
        [0., -0.177],
        &[
            (0.082, -0.177, RECESS),
            (0.083, -0.186, RUBBER),
            (0.086, -0.189, ALLOY),
            (0.104, -0.189, CASING),
            (0.117, -0.184, CASING),
            (0.129, -0.172, CASING),
            (0.139, -0.152, CASING),
            (0.142, -0.137, CASING),
            (0.142, -0.130, ALLOY),
            (0.134, -0.130, RUBBER),
            (0.134, -0.078, RECESS),
            (0.145, -0.078, RUBBER),
            (0.149, -0.070, ALLOY),
            (0.151, -0.053, CASING),
            (0.151, 0.039, CASING),
            (0.150, 0.051, CASING),
            (0.146, 0.058, CASING),
            (0.145, 0.061, ALLOY),
            (0.145, 0.064, RECESS),
            (SHOULDER[0], SHOULDER[1], ALLOY),
        ],
    );

    // Each vane sits in the annular recess. Its ends disappear into the two
    // flanges, so only the crown and the two walls are visible.
    for i in 0..32 {
        let angle = i as f32 * TAU / 32.;
        let at = |offset: f32, r: f32, z| {
            let (s, c) = (angle + offset).sin_cos();
            [c * r, s * r, z]
        };
        let points = [
            (-0.059, 0.132),
            (-0.039, 0.142),
            (0.039, 0.142),
            (0.059, 0.132),
        ];
        for edge in points.windows(2) {
            let (a, r) = edge[0];
            let (c, t) = edge[1];
            let p = at(a, r, -0.131);
            let q = at(c, t, -0.131);
            let n = unit(cross(sub(q, p), FRONT));
            b.quad([p, q, at(c, t, -0.077), at(a, r, -0.077)], n, CASING.0, 0.);
        }
    }
    // Rear cooling grille clipped to the inside of the circular vent.
    for i in -7..=7 {
        let y = i as f32 * 0.011;
        let width = 2. * (0.084_f32.powi(2) - y * y).sqrt();
        panel(b, [0., y, -0.182], [width, 0.004, 0.012], CASING);
    }
    turn(
        b,
        ORIGIN,
        REAR,
        24,
        [0.026, 0.186],
        &[
            (0.025, 0.190, ALLOY),
            (0.022, 0.192, ALLOY),
            (0., 0.192, RUBBER),
        ],
    );
    for i in 0..6 {
        let (s, c) = (TAU * i as f32 / 6.).sin_cos();
        screw(b, [0.094 * c, 0.094 * s, -0.189], REAR);
    }
}

fn spot_face(b: &mut Batch) {
    // Taper to a telescoping barrel. The gasket returns inside the rim to
    // meet the convex optic at its full 85 mm radius.
    turn(
        b,
        ORIGIN,
        FRONT,
        48,
        SHOULDER,
        &[
            (0.143, 0.082, CASING),
            (0.136, 0.108, CASING),
            (0.126, 0.136, CASING),
            (0.121, 0.144, CASING),
            (0.116, 0.147, ALLOY),
            (0.112, 0.147, RECESS),
            (0.112, 0.154, RUBBER),
            (0.117, 0.155, ALLOY),
            (0.118, 0.159, ALLOY),
            (0.118, 0.166, CASING),
            (0.116, 0.168, ALLOY),
            (0.116, 0.193, CASING),
            (0.119, 0.196, RUBBER),
            (0.119, 0.209, RUBBER),
            (0.115, 0.216, ALLOY),
            (0.110, 0.219, CASING),
            (0.100, 0.219, CASING),
            (0.098, 0.218, NICKEL),
            (0.096, 0.214, ALLOY),
            (0.092, 0.214, RECESS),
            (0.090, 0.210, GLASS),
            (0.085, 0.210, GLASS),
            (0.085, 0.204, RECESS),
            (0.078, 0.210, LENS),
            (0.060, 0.217, LENS),
            (0.032, 0.223, LENS),
            (0., 0.225, LENS),
        ],
    );
    for i in 0..8 {
        let (s, c) = (TAU * i as f32 / 8.).sin_cos();
        screw(b, [0.105 * c, 0.105 * s, 0.219], FRONT);
    }
}

fn wash_face(b: &mut Batch) {
    turn(
        b,
        ORIGIN,
        FRONT,
        48,
        SHOULDER,
        &[
            (0.151, 0.076, CASING),
            (0.156, 0.089, CASING),
            (0.158, 0.102, CASING),
            (0.158, 0.118, CASING),
            (0.156, 0.120, ALLOY),
            (0.156, 0.124, RECESS),
            (0.159, 0.126, ALLOY),
            (0.159, 0.144, RUBBER),
            (0.156, 0.149, ALLOY),
            (0.149, 0.149, CASING),
            (0.146, 0.146, ALLOY),
            (0.146, 0.134, RUBBER),
            (0., 0.134, RECESS),
        ],
    );
    for (count, radius, offset) in [(1, 0., 0.), (6, 0.058, 0.), (12, 0.116, 0.5)] {
        for i in 0..count {
            let (s, c) = (TAU * (i as f32 + offset) / count as f32).sin_cos();
            let p = [radius * c, radius * s, 0.];
            turn(
                b,
                p,
                FRONT,
                16,
                [0.0285, 0.133],
                &[
                    (0.0285, 0.142, ALLOY),
                    (0.0270, 0.144, NICKEL),
                    (0.0250, 0.144, GLASS),
                    (0.0250, 0.140, GLASS),
                    (0.0220, 0.145, LENS),
                    (0.0140, 0.149, LENS),
                    (0., 0.150, LENS),
                ],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_heads_match_their_beam_origins_and_clear_the_yoke() {
        for wash in [false, true] {
            let (mut base, mut fork, mut head) =
                (Batch::default(), Batch::default(), Batch::default());
            build(&mut base, &mut fork, &mut head, wash);
            let triangles = (base.0.len() + fork.0.len() + head.0.len()) / 3;
            assert!(triangles < 20_000, "wash={wash}, {triangles} triangles");
            for mesh in [&base, &fork, &head] {
                assert_eq!(mesh.0.len() % 3, 0);
                for v in &mesh.0 {
                    assert!(v.iter().all(|x| x.is_finite()));
                    assert!((v[3].hypot(v[4]).hypot(v[5]) - 1.).abs() < 0.0001);
                }
            }
            let bottom = base.0.iter().map(|v| v[1]).fold(f32::INFINITY, f32::min);
            assert_eq!(bottom, -0.460);
            let z = if wash { 0.150 } else { 0.225 };
            assert!(head.0.iter().any(|v| v[9] == 4. && v[..3] == [0., 0., z]));

            // A cylinder about X contains the entire head through 360° tilt.
            // Pan preserves height. Each fork triangle lies below the swept
            // cylinder, outside its ends, or in the coaxial bearing itself.
            assert!(head
                .0
                .iter()
                .all(|v| v[0].abs() <= 0.160 && v[1].hypot(v[2]) <= 0.255));
            assert!(base.0.iter().all(|v| v[1] < -0.260));
            for tri in fork.0.chunks_exact(3) {
                assert!(
                    tri.iter().all(|v| v[1] < -0.260)
                        || tri.iter().all(|v| v[0] > 0.161)
                        || tri.iter().all(|v| v[0] < -0.161)
                        || tri.iter().all(|v| v[1].hypot(v[2]) < 0.048)
                );
            }
        }
    }
}
