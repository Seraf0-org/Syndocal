//! Compact units use photo estimates. The other three fixtures use
//! original generic housings.
use super::*;

const GOLD: Finish = ([0.55, 0.32, 0.075], 6.);
const RED: Finish = ([0.87, 0.022, 0.007], 3.);

// Reuse the rounded loft along the optical axis. The quarter-turn maps
// local Y into +Z, including the already computed shading normals.
fn shell(b: &mut Batch, sections: &[[f32; 4]], finish: Finish) {
    let start = b.0.len();
    let rings = sections
        .iter()
        .map(|&[z, half_x, half_z, radius]| Section {
            centre: [0., z, 0.],
            half_x,
            half_z,
            radius,
        })
        .collect::<Vec<_>>();
    loft(b, &rings, finish);
    for v in &mut b.0[start..] {
        (v[1], v[2]) = (-v[2], v[1]);
        (v[4], v[5]) = (-v[5], v[4]);
    }
}

fn bolt(b: &mut Batch, p: V, axis: V) {
    turn(
        b,
        p,
        axis,
        8,
        [0.0019, -0.0006],
        &[
            (0.0016, 0.0006, NICKEL),
            (0.0008, 0.0006, ALLOY),
            (0., 0.0006, RECESS),
        ],
    );
}

fn sockets(b: &mut Batch, xs: [f32; 2], y: f32, depth: f32) {
    for (i, x) in xs.into_iter().enumerate() {
        let p = [x, y, -depth];
        turn(
            b,
            p,
            REAR,
            20,
            [0.012, -0.001],
            &[
                (0.012, 0.003, ALLOY),
                (0.011, 0.004, NICKEL),
                (0.009, 0.004, ALLOY),
                (0.009, 0.002, RECESS),
                (0., 0.002, RECESS),
            ],
        );
        for (dx, dy) in [(-0.0034, -0.002), (0.0034, -0.002), (0., 0.0035)] {
            let pin = add(p, [dx, dy, 0.]);
            if i == 0 {
                turn(
                    b,
                    pin,
                    REAR,
                    8,
                    [0.0009, 0.0018],
                    &[(0.0009, 0.004, GOLD), (0., 0.004, GOLD)],
                );
            } else {
                turn(
                    b,
                    pin,
                    REAR,
                    8,
                    [0.0016, 0.0018],
                    &[(0.0012, 0.003, ALLOY), (0., 0.003, RECESS)],
                );
            }
        }
    }
}

fn controls(b: &mut Batch, p: V, segments: Finish) {
    panel(b, p, [0.051, 0.019, 0.003], GLASS);
    // A001, or four unlit segment masks on the gobo fixture.
    for (i, bits) in [0x77, 0x3f, 0x3f, 0x06].into_iter().enumerate() {
        let x = (i as f32 - 1.5) * 0.011;
        for (bit, (dx, dy)) in [
            (0., 0.005),
            (0.003, 0.0025),
            (0.003, -0.0025),
            (0., -0.005),
            (-0.003, -0.0025),
            (-0.003, 0.0025),
            (0., 0.),
        ]
        .into_iter()
        .enumerate()
        {
            let dims = if dx == 0. {
                [0.005, 0.001, 0.0005]
            } else {
                [0.001, 0.0037, 0.0005]
            };
            let finish = if bits & (1 << bit) != 0 {
                segments
            } else {
                ALLOY
            };
            panel(b, add(p, [x + dx, dy, 0.00165]), dims, finish);
        }
        turn(
            b,
            add(p, [x, -0.015, 0.]),
            FRONT,
            12,
            [0.0033, -0.002],
            &[
                (0.0033, 0.001, RUBBER),
                (0.0027, 0.0016, ALLOY),
                (0., 0.0016, RUBBER),
            ],
        );
    }
}

fn fan(b: &mut Batch, p: V, r: f32) {
    turn(
        b,
        p,
        REAR,
        24,
        [r * 1.09, -0.001],
        &[
            (r * 1.06, 0.002, ALLOY),
            (r, 0.002, ALLOY),
            (r, 0.0007, RUBBER),
            (0., 0.0007, RECESS),
        ],
    );
    for i in -4..=4 {
        let y = i as f32 * r * 0.204;
        let w = 2. * (r * r - y * y).sqrt();
        panel(b, add(p, [0., y, -0.0021]), [w, r * 0.086, 0.002], CASING);
    }
    turn(
        b,
        p,
        REAR,
        16,
        [r * 0.25, 0.001],
        &[(r * 0.22, 0.0038, ALLOY), (0., 0.0038, RUBBER)],
    );
}

// Fixed footing, pan bearing and a separate fork with a relieved inside
// shoulder. The axis is the origin even for the smaller floor-mounted unit.
fn compact(base: &mut Batch, fork: &mut Batch, ring: bool) {
    let (pivot, width, depth, top, pan, foot) = if ring {
        (0.188, 0.080, 0.066, 0.057, 0.067, 0.008)
    } else {
        (0.214, 0.0825, 0.070, 0.065, 0.084, 0.012)
    };
    let at = |h: f32| h - pivot;
    let body = [
        (foot, width - 0.002, depth - 0.002),
        (foot + 0.002, width, depth),
        (top - 0.014, width, depth),
        (top - 0.005, width - 0.008, depth),
        (top, width - if ring { 0.022 } else { 0.012 }, depth - 0.002),
    ]
    .map(|(h, half_x, half_z)| Section {
        centre: [0., at(h), 0.],
        half_x,
        half_z,
        radius: 0.005,
    });
    loft(base, &body, CASING);
    let hub = if ring { 0.053 } else { 0.044 };
    turn(
        base,
        ORIGIN,
        UP,
        32,
        [hub, at(top - 0.002)],
        &[
            (hub, at(pan - 0.006), RUBBER),
            (hub + 0.002, at(pan - 0.005), ALLOY),
            (hub + 0.002, at(pan), ALLOY),
            (0., at(pan), RUBBER),
        ],
    );
    for s in [-1., 1.] {
        for z in [-1., 1.] {
            let x = s * (width - 0.018);
            turn(
                base,
                [x, -pivot, z * (depth - 0.018)],
                UP,
                12,
                [0., 0.],
                &[
                    (0.007, 0., RUBBER),
                    (0.008, 0.002, RUBBER),
                    (0.008, foot + 0.001, RUBBER),
                ],
            );
        }
        for h in [foot + 0.006, top - 0.018] {
            bolt(base, [s * 0.067, at(h), depth], FRONT);
        }
        if ring {
            for i in -7..=7 {
                let z = i as f32 * 0.0065;
                base.tube(
                    [s * 0.064, at(top - 0.002), z],
                    [s * 0.0785, at(top - 0.012), z],
                    0.00085,
                    RECESS.0,
                    6,
                );
            }
        } else {
            for i in 0..6 {
                panel(
                    base,
                    [s * width, at(0.036), -0.035 + i as f32 * 0.014],
                    [0.001, 0.019, 0.009],
                    RECESS,
                );
            }
        }
    }
    controls(
        base,
        [0., at(if ring { 0.032 } else { 0.040 }), depth + 0.0008],
        if ring { NICKEL } else { RED },
    );
    let service_y = at(if ring { 0.028 } else { 0.034 });
    let ports = if ring {
        [0.056, 0.027]
    } else {
        [-0.025, 0.014]
    };
    sockets(base, ports, service_y, depth);
    let inlet = [if ring { -0.013 } else { 0.052 }, service_y, -depth];
    panel(base, inlet, [0.028, 0.024, 0.004], ALLOY);
    panel(
        base,
        add(inlet, [0., 0., -0.002]),
        [0.023, 0.019, 0.002],
        RECESS,
    );
    for i in -1..=1 {
        panel(
            base,
            add(
                inlet,
                [
                    i as f32 * 0.007,
                    if i == 0 { 0.004 } else { -0.001 },
                    -0.004,
                ],
            ),
            [0.0015, 0.005, 0.003],
            NICKEL,
        );
    }
    if ring {
        fan(base, [-0.053, service_y, -depth], 0.016);
    }
    let (outer, inner, thick, drum) = if ring {
        (0.087, 0.057, 0.025, 0.037)
    } else {
        (0.081, 0.051, 0.027, 0.029)
    };
    let low = at(pan) - 0.0009;
    let high = if ring { -0.095 } else { -0.105 };
    moulding(
        fork,
        [0., (low + high) * 0.5, 0.],
        [2. * outer - 0.004, high - low, 2. * thick - 0.001],
        0.009,
        CASING,
    );
    for sign in [-1., 1.] {
        let axis = mul(X, sign);
        let arm = [
            (low + 0.005, inner - 0.020, outer - 0.004, thick - 0.002),
            (high - 0.002, inner - 0.011, outer - 0.001, thick),
            (high + 0.006, inner, outer, thick),
            (-0.016, inner, outer, thick),
            (0.009, inner, outer, thick),
            (0.024, inner + 0.005, outer - 0.004, thick - 0.007),
            (0.027, inner + 0.008, outer - 0.008, thick - 0.012),
        ]
        .map(|(y, l, r, half_z)| Section {
            centre: [sign * (l + r) * 0.5, y, 0.],
            half_x: (r - l) * 0.5,
            half_z,
            radius: 0.004,
        });
        loft(fork, &arm, CASING);
        turn(
            fork,
            ORIGIN,
            axis,
            20,
            [0.013, 0.045],
            &[(0.013, inner + 0.004, ALLOY)],
        );
        turn(
            fork,
            ORIGIN,
            axis,
            32,
            [drum, inner + 0.002],
            &[
                (drum, outer - 0.002, CASING),
                (drum - 0.002, outer + 0.0005, ALLOY),
                (drum * 0.76, outer + 0.0005, RUBBER),
                (drum * 0.73, outer + 0.0015, ALLOY),
                (0., outer + 0.0015, CASING),
            ],
        );
        for y in [high + 0.008, -0.021] {
            bolt(fork, [sign * (inner + outer) * 0.5, y, thick], FRONT);
        }
    }
}

pub fn mini_spot(base: &mut Batch, fork: &mut Batch, head: &mut Batch) {
    compact(base, fork, false);
    shell(
        head,
        &[
            [-0.063, 0.046, 0.057, 0.023],
            [-0.059, 0.0495, 0.061, 0.025],
            [0.041, 0.0495, 0.061, 0.025],
            [0.046, 0.046, 0.058, 0.023],
        ],
        CASING,
    );
    turn(
        head,
        ORIGIN,
        FRONT,
        40,
        [0.049, 0.042],
        &[
            (0.048, 0.049, CASING),
            (0.042, 0.058, CASING),
            (0.043, 0.059, ALLOY),
            (0.043, 0.069, ALLOY),
            (0.043, 0.072, RUBBER),
            (0.041, 0.074, RUBBER),
            (0.034, 0.074, RUBBER),
            (0.0328, 0.072, GLASS),
            (0.026, 0.073, LENS),
            (0.014, 0.0746, LENS),
            (0., 0.075, LENS),
        ],
    );
    // Twenty-four ribs grip the projecting manual focus ring.
    for i in 0..24 {
        let (s, c) = (TAU * i as f32 / 24.).sin_cos();
        turn(
            head,
            [c * 0.043, s * 0.043, 0.],
            FRONT,
            6,
            [0., 0.060],
            &[
                (0.0017, 0.061, ALLOY),
                (0.0017, 0.071, ALLOY),
                (0., 0.072, ALLOY),
            ],
        );
    }
    for sign in [-1., 1.] {
        for i in 0..5 {
            panel(
                head,
                [sign * 0.0495, 0.026, -0.004 - i as f32 * 0.010],
                [0.0008, 0.024, 0.005],
                RECESS,
            );
        }
        for y in [-0.042, 0.042] {
            bolt(head, [sign * 0.033, y, -0.063], REAR);
        }
    }
    for i in -2..=2 {
        panel(
            head,
            [i as f32 * 0.014, 0.016, -0.063],
            [0.006, 0.042, 0.001],
            RECESS,
        );
    }
    panel(head, [0., -0.043, -0.064], [0.055, 0.013, 0.003], ALLOY);
}

pub fn mini_gobo(base: &mut Batch, fork: &mut Batch, head: &mut Batch) {
    compact(base, fork, true);
    shell(
        head,
        &[
            [-0.058, 0.040, 0.045, 0.015],
            [-0.034, 0.0495, 0.051, 0.026],
            [0.012, 0.052, 0.054, 0.032],
            [0.052, 0.0505, 0.0525, 0.038],
            [0.068, 0.046, 0.048, 0.042],
        ],
        CASING,
    );
    // The continuous halo follows the emitter's dimmer. Keep its cyan
    // tint distinct from the neutral centre, without another light source.
    turn(
        head,
        ORIGIN,
        FRONT,
        48,
        [0.0475, 0.062],
        &[
            (0.0475, 0.071, CASING),
            (0.045, 0.073, ALLOY),
            (0.041, 0.073, RUBBER),
            (0.041, 0.075, GLASS),
            (0.039, 0.0758, ([0.02, 0.36, 0.48], 4.)),
            (0.0354, 0.0758, ([0.02, 0.36, 0.48], 4.)),
            (0.0348, 0.077, RUBBER),
            (0.0335, 0.077, ALLOY),
            (0.0335, 0.075, GLASS),
            (0.026, 0.078, LENS),
            (0.014, 0.0803, LENS),
            (0., 0.081, LENS),
        ],
    );
    panel(head, [0., 0., -0.059], [0.076, 0.083, 0.004], RECESS);
    for i in -6..=6 {
        let h = if i32::abs(i) < 5 { 0.0385 } else { 0.033 };
        for sign in [-1., 1.] {
            panel(
                head,
                [i as f32 * 0.0057, sign * (h * 0.5 + 0.001), -0.065],
                [0.0022, h, 0.009],
                ALLOY,
            );
        }
    }
    panel(head, [0., 0., -0.065], [0.075, 0.0018, 0.010], RUBBER);
}

pub fn beam(base: &mut Batch, fork: &mut Batch, head: &mut Batch) {
    pedestal(base);
    yoke(fork);
    // Twin exhausts in the flat back of the lamp compartment. The housing
    // narrows toward the projecting snoot and its inset front element.
    shell(
        head,
        &[
            [-0.174, 0.108, 0.100, 0.032],
            [-0.164, 0.120, 0.111, 0.040],
            [-0.114, 0.134, 0.132, 0.056],
            [-0.091, 0.139, 0.137, 0.061],
            [0.047, 0.139, 0.137, 0.065],
            [0.063, 0.135, 0.131, 0.069],
            [0.120, 0.108, 0.104, 0.077],
            [0.133, 0.101, 0.099, 0.089],
        ],
        CASING,
    );
    for s in [-1., 1.] {
        fan(head, [s * 0.05, 0., -0.174], 0.043);
        for y in [-0.080, 0.080] {
            screw(head, [s * 0.085, y, -0.174], REAR);
            for j in 0..5 {
                panel(
                    head,
                    [s * 0.047, y.signum() * (0.057 + j as f32 * 0.006), -0.174],
                    [0.065, 0.003, 0.0015],
                    RECESS,
                );
            }
        }
        for i in 0..11 {
            let z = -0.078 + 0.011 * i as f32;
            panel(head, [0., s * 0.137, z], [0.115, 0.0015, 0.006], RECESS);
        }
    }
    turn(
        head,
        ORIGIN,
        FRONT,
        48,
        [0.100, 0.125],
        &[
            (0.100, 0.143, ALLOY),
            (0.096, 0.150, CASING),
            (0.088, 0.152, RECESS),
            (0.088, 0.164, RUBBER),
            (0.092, 0.165, ALLOY),
            (0.092, 0.204, CASING),
            (0.093, 0.207, ALLOY),
            (0.093, 0.212, RUBBER),
            (0.091, 0.224, CASING),
            (0.087, 0.229, CASING),
            (0.083, 0.229, ALLOY),
            (0.082, 0.228, NICKEL),
            (0.079, 0.225, RECESS),
            (0.074, 0.224, GLASS),
            (0.074, 0.216, RUBBER),
            (0.069, 0.222, LENS),
            (0.056, 0.229, LENS),
            (0.041, 0.234, LENS),
            (0.020, 0.237, LENS),
            (0., 0.238, LENS),
        ],
    );
    for j in 0..18 {
        let (s, c) = (TAU * j as f32 / 18.).sin_cos();
        turn(
            head,
            [0.092 * c, 0.092 * s, 0.],
            FRONT,
            6,
            [0., 0.168],
            &[
                (0.002, 0.169, ALLOY),
                (0.002, 0.199, ALLOY),
                (0., 0.202, ALLOY),
            ],
        );
    }
}

/// Size of the 150 W beam spot against the big beam it shares its bodywork with.
pub const MINI_BEAM: f32 = 0.47;

pub fn mini_beam(base: &mut Batch, fork: &mut Batch, head: &mut Batch) {
    beam(base, fork, head);
    for part in [base, fork, head] {
        for v in &mut part.0 {
            for d in &mut v[..3] {
                *d *= MINI_BEAM;
            }
        }
    }
}

fn cell(b: &mut Batch, p: V, radius: f32) {
    turn(
        b,
        p,
        FRONT,
        24,
        [radius * 1.15, -0.022],
        &[
            (radius * 1.15, -0.010, CASING),
            (radius * 1.10, -0.007, ALLOY),
            (radius * 1.06, -0.006, NICKEL),
            (radius, -0.006, GLASS),
            (radius, -0.009, GLASS),
            (radius * 0.90, -0.005, LENS),
            (radius * 0.68, -0.002, LENS),
            (radius * 0.36, -0.0005, LENS),
            (0., 0., LENS),
        ],
    );
}

pub fn wash7(base: &mut Batch, fork: &mut Batch, head: &mut Batch) {
    // A smaller chassis shares the same handle and yoke tooling, with a
    // shallow flared LED engine instead of the spot's zoom barrel.
    for (part, build) in [(base, pedestal as fn(&mut Batch)), (fork, yoke)] {
        let start = part.0.len();
        build(part);
        for v in &mut part.0[start..] {
            for d in &mut v[..3] {
                *d *= 0.60;
            }
        }
    }
    turn(
        head,
        ORIGIN,
        FRONT,
        40,
        [0., -0.082],
        &[
            (0.055, -0.082, CASING),
            (0.063, -0.079, ALLOY),
            (0.069, -0.070, CASING),
            (0.072, -0.055, CASING),
            (0.081, -0.034, CASING),
            (0.086, -0.020, CASING),
            (0.086, 0.019, CASING),
            (0.088, 0.026, ALLOY),
            (0.088, 0.031, RECESS),
            (0.093, 0.041, CASING),
            (0.094, 0.066, RUBBER),
            (0.092, 0.074, ALLOY),
            (0.089, 0.077, CASING),
            (0.084, 0.077, ALLOY),
            (0.083, 0.073, ALLOY),
            (0.083, 0.062, RUBBER),
            (0., 0.062, RECESS),
        ],
    );
    fan(head, [0., 0., -0.082], 0.043);
    for i in 0..6 {
        let (s, c) = (TAU * i as f32 / 6.).sin_cos();
        cell(head, [0.054 * c, 0.054 * s, 0.081], 0.023);
        bolt(head, [0.086 * c, 0.086 * s, 0.077], FRONT);
        bolt(head, [0.051 * c, 0.051 * s, -0.082], REAR);
    }
    cell(head, [0., 0., 0.081], 0.023);
}

pub fn tilt_bar(base: &mut Batch, fork: &mut Batch, head: &mut Batch) {
    // Fixed base and drive cheeks stay together throughout the tilt.
    moulding(base, [0., -0.146, 0.], [0.984, 0.069, 0.141], 0.016, CASING);
    moulding(base, [0., -0.178, 0.], [0.976, 0.011, 0.135], 0.014, RUBBER);
    for s in [-1., 1.] {
        for z in [-0.047, 0.047] {
            turn(
                base,
                [0.391 * s, 0., z],
                UP,
                12,
                [0., -0.190],
                &[(0.016, -0.190, RUBBER), (0.017, -0.180, RUBBER)],
            );
        }
        for group in [0.092, 0.210, 0.328] {
            for slot in -4..=4 {
                let x = s * (group + slot as f32 * 0.010);
                panel(base, [x, -0.146, 0.0705], [0.005, 0.033, 0.0015], RECESS);
            }
            fan(base, [s * group, -0.146, -0.0705], 0.022);
        }
        for x in [0.058, 0.414] {
            screw(base, [s * x, -0.146, 0.0705], FRONT);
        }
        let axis = mul(X, s);
        let cheek = [
            (-0.130, 0.024, 0.052),
            (-0.105, 0.024, 0.061),
            (-0.035, 0.023, 0.057),
            (0.007, 0.023, 0.051),
            (0.034, 0.022, 0.037),
            (0.046, 0.018, 0.020),
        ]
        .map(|(y, half_x, half_z)| Section {
            centre: [s * 0.474, y, 0.],
            half_x,
            half_z,
            radius: 0.009,
        });
        loft(fork, &cheek, CASING);
        turn(
            fork,
            ORIGIN,
            axis,
            24,
            [0.023, 0.442],
            &[(0.023, 0.455, ALLOY)],
        );
        turn(
            fork,
            ORIGIN,
            axis,
            32,
            [0.040, 0.492],
            &[
                (0.039, 0.498, RUBBER),
                (0.035, 0.500, ALLOY),
                (0.032, 0.500, ALLOY),
                (0.030, 0.499, RECESS),
                (0.027, 0.500, ALLOY),
                (0., 0.500, CASING),
            ],
        );
        for z in [-0.027, 0.027] {
            bolt(fork, [s * 0.498, -0.089, z], axis);
        }
    }
    controls(base, [0., -0.140, 0.071], DISPLAY);
    sockets(base, [-0.024, 0.024], -0.146, 0.0705);
    shell(
        head,
        &[
            [-0.066, 0.432, 0.038, 0.012],
            [-0.053, 0.445, 0.049, 0.011],
            [0.036, 0.446, 0.052, 0.008],
            [0.053, 0.444, 0.050, 0.008],
            [0.056, 0.441, 0.047, 0.007],
        ],
        CASING,
    );
    panel(head, [0., 0., 0.056], [0.878, 0.090, 0.003], RECESS);
    for i in 0..10 {
        let x = (i as f32 - 4.5) * 0.088;
        cell(head, [x, 0., 0.075], 0.035);
        for y in [-0.039, 0.039] {
            bolt(head, [x + 0.038, y, 0.0575], FRONT);
        }
        for j in -4..=4 {
            panel(
                head,
                [x + j as f32 * 0.007, 0., -0.069],
                [0.0028, 0.060, 0.009],
                ALLOY,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variants_keep_their_mounts_apertures_and_tilt_clearance() {
        type Builder = fn(&mut Batch, &mut Batch, &mut Batch);
        for (build, height, front, half_width, sweep, bearing, cells) in [
            (mini_spot as Builder, 0.214, 0.075, 0.050, 0.088, 0.014, 1),
            (mini_gobo, 0.188, 0.081, 0.0521, 0.088, 0.014, 1),
            (beam, 0.460, 0.238, 0.140, 0.250, 0.048, 1),
            (
                mini_beam,
                0.460 * MINI_BEAM,
                0.238 * MINI_BEAM,
                0.140 * MINI_BEAM,
                0.250 * MINI_BEAM,
                0.048 * MINI_BEAM,
                1,
            ),
            (wash7, 0.276, 0.081, 0.0941, 0.128, 0.029, 7),
            (tilt_bar, 0.190, 0.075, 0.4461, 0.090, 0.024, 10),
        ] {
            let [mut base, mut fork, mut head] = std::array::from_fn(|_| Batch::default());
            build(&mut base, &mut fork, &mut head);
            let triangles = (base.0.len() + fork.0.len() + head.0.len()) / 3;
            assert!(triangles < 20_000, "{height}: {triangles} triangles");
            for mesh in [&base, &fork, &head] {
                assert!(!mesh.0.is_empty());
                for v in &mesh.0 {
                    assert!(v.iter().all(|n| n.is_finite()));
                    assert!((v[3].hypot(v[4]).hypot(v[5]) - 1.).abs() < 0.0001);
                }
            }
            let bottom = base.0.iter().map(|v| v[1]).fold(f32::INFINITY, f32::min);
            assert!((height + bottom).abs() < 0.00001);
            let mut centres = Vec::<V>::new();
            for v in &head.0 {
                assert!(
                    v[0].abs() <= half_width && v[1].hypot(v[2]) <= sweep,
                    "{height} {v:?}"
                );
                let p = [v[0], v[1], v[2]];
                if v[9] == 4. && v[2] == front && !centres.contains(&p) {
                    centres.push(p);
                }
            }
            assert_eq!(centres.len(), cells);
            if cells == 10 {
                for (i, p) in centres.iter().enumerate() {
                    assert!((p[0] - (i as f32 - 4.5) * 0.088).abs() < 0.00001);
                }
            }
            assert!(base.0.iter().all(|v| v[1] < -sweep));
            for tri in fork.0.chunks_exact(3) {
                assert!(
                    tri.iter().all(|v| v[1] < -sweep)
                        || tri.iter().all(|v| v[0] > half_width)
                        || tri.iter().all(|v| v[0] < -half_width)
                        || tri.iter().all(|v| v[1].hypot(v[2]) < bearing),
                    "{height} {tri:?}"
                );
            }
        }
    }
}
