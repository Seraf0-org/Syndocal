//! Dimensions in mm. The equipment layout and reference models give
//! envelope and emitter sizes. Small fittings and cable poses are estimates.
use super::*;

const ORIGIN: V = [0.; 3];
const BLUE: Finish = ([0.02, 0.18, 0.49], 0.);
const GREY: Finish = ([0.42, 0.46, 0.48], 0.);

// Stamped U strap. The two side arms slope from the bearing to a slotted
// bridge. Two nested straps can stand on the floor without a separate base.
fn strap(b: &mut Batch, x: f32, y: f32, z: f32, depth: f32, t: f32) {
    let foot = [0., y, z];
    let edge = mul(unit(cross(X, foot)), depth * 0.5);
    let toe = mul(Z, y.signum() * depth * 0.5);
    for s in [-1., 1.] {
        let p = mul(X, x * s);
        let inner = mul(X, -t * 0.5);
        let side = |offset: V| {
            let top = add(p, offset);
            let bottom = add(top, foot);
            [
                sub(top, edge),
                sub(bottom, toe),
                add(bottom, toe),
                add(top, edge),
            ]
        };
        let a = side(inner);
        let d = side(mul(inner, -1.));
        face(b, [a[3], a[2], a[1], a[0]], EDGE);
        face(b, d, EDGE);
        for i in 0..4 {
            let j = (i + 1) % 4;
            face(b, [a[i], a[j], d[j], d[i]], BODY);
        }
        piece(
            b,
            add(foot, mul(X, s * (x + 7.) * 0.5)),
            [x - 7., t, depth],
            EDGE,
        );
        piece(
            b,
            add(foot, mul(Z, s * depth * 0.375)),
            [14., t, depth * 0.25],
            EDGE,
        );
    }
}

fn pivot(b: &mut Batch, start: f32, end: f32, r: f32) {
    for side in [-1., 1.] {
        let n = mul(X, side);
        spin(
            b,
            ORIGIN,
            n,
            20,
            &[[r * 0.58, start], [r * 0.58, end - 4.], [0., end - 4.]],
            RIM,
        );
        spin(
            b,
            ORIGIN,
            n,
            16,
            &[
                [0., end - 5.],
                [r, end - 5.],
                [r, end - 1.5],
                [r - 1.5, end],
                [0., end],
            ],
            BLACK,
        );
        spin(
            b,
            ORIGIN,
            n,
            6,
            &[[4., end - 0.5], [4., end + 0.2], [0., end + 0.2]],
            RIM,
        );
    }
}

// Axially symmetric sockets can face backwards or sit on opposed port bays.
fn socket(b: &mut Batch, p: V, n: V, f: Finish, dmx: bool) {
    spin(
        b,
        p,
        n,
        16,
        &[[10.5, -1.], [10.5, 2.], [9., 3.], [7.5, 3.], [7.5, 0.6]],
        f,
    );
    spin(b, p, n, 16, &[[7.5, 0.6], [0., 0.6]], BLACK);
    let up = cross(X, n);
    if dmx {
        for (x, y) in [(-4., 1.5), (4., 1.5), (0., -3.)] {
            let pin = add(p, add(mul(X, x), mul(up, y)));
            spin(b, pin, n, 6, &[[1., 0.5], [1., 2.7], [0., 2.7]], ALLOY);
        }
    } else {
        piece(b, add(add(p, mul(n, 2.)), mul(X, 6.5)), [2., 3., 3.], f);
    }
}

// The two Mega Par Profile revisions share the 107 RGB + central UV layout.
// Reconstruct the staggered board with a gap for the larger centre optic.
pub fn megapar(fork: &mut Batch, head: &mut Batch, plus: bool) {
    for s in [-1., 1.] {
        strap(fork, 104. + s * 1.4, -119.95, s * 36., 19., 2.5);
    }
    pivot(fork, 93., 109.8, 13.);
    spin(
        head,
        ORIGIN,
        Z,
        48,
        &[
            [0., -14.],
            [92., -14.],
            [95., -6.],
            [100., 27.],
            [100., 32.],
            [101., 33.],
            [101., 35.],
            [99., 37.],
            [86.5, 37.],
        ],
        BODY,
    );
    spin(head, ORIGIN, Z, 48, &[[86.5, 37.], [0., 37.]], BLACK);
    for i in 0..40 {
        let (s, c) = (i as f32 * TAU / 40.).sin_cos();
        let end = |r: f32, z| metres([r * c, r * s, z]);
        head.tube(end(94., -9.), end(99.7, 25.), 0.00075, EDGE.0, 6);
    }
    for i in 0..6 {
        let (s, c) = (i as f32 * TAU / 6.).sin_cos();
        screw(head, [94. * s, 94. * c, 37.], Z);
    }
    let rows = [4, 8, 9, 10, 11, 10, 11, 10, 11, 10, 9, 8, 3];
    for (i, count) in rows.into_iter().enumerate() {
        let y = (i as f32 - 6.) * 11.69;
        for j in 0..count {
            // Stagger the short bottom row against the adjacent even row.
            let x = (j as f32 - (count - 1) as f32 * 0.5) * 13.5 - if i == 0 { 6.75 } else { 0. };
            if x.hypot(y) < 14. {
                continue;
            }
            let p = [x, y, 0.];
            spin(head, p, Z, 8, &[[6., 36.8], [6., 38.7], [4.8, 39.]], ALLOY);
            spin(
                head,
                p,
                Z,
                8,
                &[[4.8, 39.], [4.2, 40.6], [2.4, 42.], [0., 42.]],
                ([0.89, 0.96, 1.], 4.),
            );
        }
    }
    spin(
        head,
        ORIGIN,
        Z,
        24,
        &[[12., 36.8], [12., 40.], [11., 41.], [8.9, 41.]],
        RIM,
    );
    lens(head, [0., 0., 46.], 8.9, 5., 24, [0.62, 0.29, 1.]);
    case(head, [0., 0., -23.], [114., 72., 22.], 4., 2., BODY);
    for s in [-1., 1.] {
        case(head, [s * 66., 0., -23.5], [58., 92., 23.], 5., 2., BODY);
        for t in [-1., 1.] {
            spin(
                head,
                [82. * s, t * 31., -35.],
                BACK,
                12,
                &[[7., -1.], [7., 6.], [6., 8.], [0., 8.]],
                BLACK,
            );
        }
        socket(head, [s * 57., 46. * s, -24.], mul(Y, s), RIM, true);
        piece(head, [-s * 57., s * 47., -24.], [28., 4., 18.], BLACK);
        for dx in [-6., 0., 6.] {
            piece(head, [-s * 57. + dx, s * 49., -24.], [2., 2., 6.], ALLOY);
        }
    }
    piece(head, [0., 18., -35.], [48., 18., 3.], GLASS);
    for i in 0..4 {
        piece(head, [-21. + 14. * i as f32, -3., -35.], [9., 6., 4.], EDGE);
    }
    // The external distinction is the manufacturer badge, not a new optic.
    piece(
        head,
        [0., -24., -34.],
        [if plus { 25. } else { 44. }, 5., 2.],
        GREY,
    );
}

/// ADJ MEGA 64 Profile Plus / Eliminator MEGA 64 Profile EP.
/// Compact sit-flat 12 × 4W Quad (RGB+UV) LED PAR (261 × 260 × 110 mm) with
/// dual scissor yoke, 9+3 TIR collimator optics, and side-exiting DMX/IEC bays.
pub fn mega64(fork: &mut Batch, head: &mut Batch, plus: bool) {
    for s in [-1., 1.] {
        strap(fork, 118. + s * 1.6, -130.0, s * 42., 20., 2.6);
    }
    pivot(fork, 108., 127.0, 14.);

    // Sculpted circular front bezel + stepped sit-flat housing.
    spin(
        head,
        ORIGIN,
        Z,
        48,
        &[
            [0., -22.],
            [105., -22.],
            [110., -14.],
            [114., 26.],
            [114., 38.],
            [116., 41.],
            [116., 45.],
            [112., 48.],
            [97., 48.],
            [95., 45.],
        ],
        BODY,
    );
    spin(head, ORIGIN, Z, 48, &[[95., 45.], [0., 45.]], BLACK);

    // Fluted perimeter cooling ribs around the barrel & 6 stainless bezel screws.
    for i in 0..36 {
        let (s, c) = (i as f32 * TAU / 36.).sin_cos();
        let end = |r: f32, z| metres([r * c, r * s, z]);
        head.tube(end(109., -12.), end(114.2, 34.), 0.0009, EDGE.0, 6);
    }
    for i in 0..6 {
        let (s, c) = (i as f32 * TAU / 6.).sin_cos();
        screw(head, [104.5 * s, 104.5 * c, 48.], Z);
    }

    // 12 × 4W Quad TIR optical collimators: outer ring of 9 + inner triangle of 3.
    let mut optics = Vec::with_capacity(12);
    for i in 0..9 {
        let a = i as f32 * TAU / 9.;
        optics.push([a.cos() * 68., a.sin() * 68.]);
    }
    for i in 0..3 {
        let a = i as f32 * TAU / 3. + std::f32::consts::FRAC_PI_6;
        optics.push([a.cos() * 27., a.sin() * 27.]);
    }
    for [x, y] in optics {
        let p = [x, y, 0.];
        spin(
            head,
            p,
            Z,
            20,
            &[[16.5, 44.5], [16.5, 47.2], [15.0, 48.0], [13.5, 46.8]],
            RIM,
        );
        spin(
            head,
            p,
            Z,
            20,
            &[[13.5, 46.8], [12.4, 48.2], [12.0, 48.5]],
            ALLOY,
        );
        lens(head, [x, y, 52.0], 12.0, 4.0, 16, [1.; 3]);
    }
    // Central emitter reference cap (keeps optical origin on Z axis at 52 mm).
    spin(
        head,
        ORIGIN,
        Z,
        16,
        &[[7., 44.5], [7., 47.0], [5.5, 47.5], [0., 47.5]],
        EDGE,
    );
    lens(head, [0., 0., 52.0], 2.2, 0.8, 12, [0.9, 0.94, 1.]);

    // Sit-flat rear chassis box with side-exiting DMX & IEC connector bays.
    case(head, [0., 0., -33.], [138., 96., 32.], 8., 3., BODY);
    for s in [-1., 1.] {
        // Side-mounted connector pods flush inside the sit-flat envelope.
        case(head, [s * 84., 0., -31.], [44., 110., 30.], 6., 2., BODY);
        for t in [-1., 1.] {
            // Rear rubberized feet so the fixture can sit flat pointing straight up.
            spin(
                head,
                [s * 92., t * 38., -46.],
                BACK,
                12,
                &[[8., -1.], [8., 6.], [6.5, 8.], [0., 8.]],
                BLACK,
            );
        }
        // Top & bottom side-facing XLR DMX ports (+Y / -Y of the side pod).
        socket(head, [s * 82., 55. * s, -31.], mul(Y, s), RIM, true);
        // Opposed IEC power inlet / pass-through port.
        piece(head, [-s * 82., s * 56., -31.], [28., 4., 18.], BLACK);
        for dx in [-6., 0., 6.] {
            piece(head, [-s * 82. + dx, s * 58., -31.], [2., 2., 6.], ALLOY);
        }
    }
    // Rear OLED/LED menu display, 4 navigation buttons & model strip.
    piece(head, [0., 22., -49.5], [52., 20., 3.], GLASS);
    for i in 0..4 {
        piece(head, [-24. + 16. * i as f32, -2., -49.5], [10., 7., 4.], EDGE);
    }
    piece(
        head,
        [0., -28., -49.],
        [if plus { 32. } else { 52. }, 6., 2.],
        if plus { BLUE } else { GREY },
    );
    // Safety eye loop at rear bottom.
    spin(
        head,
        [0., -42., -48.],
        BACK,
        12,
        &[[6., -1.], [6., 5.], [3.5, 5.], [3.5, 1.]],
        RIM,
    );
}

// Sawtooth glass section, with a small convex centre and an annular return
// between adjacent optical zones. Rings share their edge with the next zone.
fn stepped_lens(b: &mut Batch, r: f32, z: f32, zones: usize) {
    let dr = r / zones as f32;
    lens(b, [0., 0., z], dr, 2., 40, [1.; 3]);
    for i in 1..zones {
        let inner = dr * i as f32;
        let outer = inner + dr;
        let g = 1.05 - 0.38 * i as f32 / zones as f32;
        spin(
            b,
            ORIGIN,
            Z,
            40,
            &[[outer, z - 2.], [inner + 0.45, z - 0.6]],
            ([g; 3], 4.),
        );
        spin(
            b,
            ORIGIN,
            Z,
            40,
            &[[inner + 0.45, z - 0.6], [inner, z - 2.]],
            GLASS,
        );
    }
}

/// Saber Spot RGBW. The integral DMX tails curl against the rear cover to
/// keep the connectors clear of the floor on upward tilts.
pub fn saber(fork: &mut Batch, head: &mut Batch) {
    for s in [-1., 1.] {
        strap(fork, 52. + 2. * s, -117.5, 72. * s, 18., 3.);
    }
    pivot(fork, 40., 67.3, 12.5);
    spin(
        head,
        ORIGIN,
        Z,
        40,
        &[
            [0., -79.],
            [40., -79.],
            [42., -77.],
            [42., -71.],
            [40.5, -69.],
            [40.5, -22.],
            [43.5, -19.],
            [43.5, 72.],
            [44., 74.],
            [44., 82.],
            [42., 84.],
            [37., 84.],
        ],
        BODY,
    );
    for z in [-65., -55., -45., -35., -25.] {
        spin(
            head,
            [0., 0., z],
            Z,
            32,
            &[[40., -2.], [44., -1.5], [44., 1.5], [40., 2.]],
            EDGE,
        );
    }
    spin(
        head,
        ORIGIN,
        Z,
        40,
        &[[37., 84.], [35., 84.], [34.5, 82.]],
        RIM,
    );
    stepped_lens(head, 34.5, 84., 4);
    piece(head, [0., -14., -80.], [26., 12., 3.], GLASS);
    for x in [-15., -5., 5., 15.] {
        spin(
            head,
            [x, -28., -79.],
            BACK,
            10,
            &[[2.4, -1.], [2.4, 3.], [0., 3.]],
            RIM,
        );
    }
    for s in [-1., 1.] {
        socket(
            head,
            [s * 16., 20., -79.],
            BACK,
            if s > 0. { BLUE } else { GREY },
            false,
        );
        screw(head, [s * 27., -23., -79.], BACK);
        screw(head, [s * 31., 18., -79.], BACK);
        let x = s * 29.;
        spin(
            head,
            [x, -4., -79.],
            BACK,
            12,
            &[[5., -1.], [5., 6.], [0., 6.]],
            BLACK,
        );
        let mut prev = [x, -4., -84.];
        for i in 1..=8 {
            let (a, c) = (TAU * i as f32 / 32.).sin_cos();
            let next = [x, -16. + 12. * c, -84. - 12. * a];
            head.tube(metres(prev), metres(next), 0.0032, BLACK.0, 10);
            prev = next;
        }
        let down = mul(Y, -1.);
        spin(
            head,
            prev,
            down,
            14,
            &[[0., -1.], [5., -1.], [8., 7.], [8., 18.], [0., 18.]],
            EDGE,
        );
        socket(head, add(prev, mul(down, 18.)), down, RIM, true);
    }
}

/// Compact RGBW pinspot. The DSF patch specifies a single 16-degree beam
/// and no physical dimensions. This is a representative fixed-iris design.
pub fn pinspot(fork: &mut Batch, head: &mut Batch) {
    strap(fork, 48.5, -102., 0., 24., 4.);
    pivot(fork, 39., 63.8, 12.);
    case(head, [0., 0., -17.], [82., 76., 94.], 14., 4., BODY);
    case(head, [0., 0., 28.], [86., 80., 8.], 15., 2., EDGE);
    for s in [-1., 1.] {
        for i in -3..=3 {
            piece(head, [i as f32 * 8., s * 39.5, -16.], [3., 5., 76.], EDGE);
            piece(
                head,
                [s * 41., i as f32 * 5.5, -28.],
                [1.6, 2.5, 22.],
                BLACK,
            );
        }
        for t in [-1., 1.] {
            screw(head, [s * 31., t * 26., 32.], Z);
            screw(head, [s * 41., t * 19., -49.], mul(X, s));
            screw(head, [s * 30., t * 23., -64.], BACK);
        }
        socket(head, [s * 18., -9., -64.], BACK, RIM, true);
        for y in [9., 19.] {
            spin(
                head,
                [s * 21., y, -64.],
                BACK,
                10,
                &[[2.5, -1.], [2.5, 2.], [0., 2.]],
                RIM,
            );
        }
    }
    piece(head, [0., 14., -65.], [28., 13., 4.], GLASS);
    spin(
        head,
        [0., -23., -64.],
        BACK,
        16,
        &[[6., -1.], [6., 5.], [4., 13.], [0., 13.]],
        BLACK,
    );

    // A tapered barrel, ribbed focus collar and deep anti-glare lip.
    spin(
        head,
        ORIGIN,
        Z,
        40,
        &[
            [36., 31.],
            [36., 36.],
            [31., 42.],
            [31., 66.],
            [34.5, 69.],
            [34.5, 83.],
            [32., 86.],
            [26.5, 86.],
            [25., 79.],
        ],
        BODY,
    );
    for z in [49., 54., 59.] {
        spin(
            head,
            [0., 0., z],
            Z,
            40,
            &[[30.5, -1.75], [33., -1.], [33., 1.], [30.5, 1.75]],
            EDGE,
        );
    }
    // Eight overlapping-looking blades form a continuous annulus. Both
    // edges use the same vertex coordinates as the barrel and glass.
    let rim = |i: usize, r: f32, z| {
        let (s, c) = (TAU * (i % 40) as f32 / 40.).sin_cos();
        [r * c, r * s, z]
    };
    for i in 0..40 {
        face(
            head,
            [
                rim(i, 25., 79.),
                rim(i + 1, 25., 79.),
                rim(i + 2, 22.5, 73.),
                rim(i + 1, 22.5, 73.),
            ],
            if i % 5 == 0 { BLACK } else { RIM },
        );
    }
    lens(head, [0., 0., 78.], 22.5, 5., 40, [1.; 3]);
}

fn fins(b: &mut Batch, r: f32, depth: f32, z0: f32, z1: f32, count: usize) {
    for i in 0..count {
        let (s, c) = (TAU * (i as f32 + 0.5) / count as f32).sin_cos();
        let line = |z| {
            [
                (r - 1., -2.),
                (r + depth, -1.25),
                (r + depth, 1.25),
                (r - 1., 2.),
            ]
            .map(|(a, w)| [a * c - w * s, a * s + w * c, z])
        };
        let a = line(z0);
        let d = line(z1);
        face(b, [a[3], a[2], a[1], a[0]], EDGE);
        face(b, d, EDGE);
        for j in 0..3 {
            face(b, [a[j], a[j + 1], d[j + 1], d[j]], EDGE);
        }
    }
}

// Two long leaves and two shorter side leaves sit on a square lens frame.
fn leaf(b: &mut Batch, n: V) {
    let u = cross(n, Z);
    let p = |x, r, z| add(add(mul(u, x), mul(n, r)), mul(Z, z));
    let side = n[0] != 0.;
    let [width, shoulder, tip, r1, r2, z1, z2] = if side {
        [71., 69., 57., 108., 112., 196., 205.]
    } else {
        [76., 92., 77., 111., 115., 224., 233.8]
    };
    let inner = [
        p(-width, 78., 128.),
        p(width, 78., 128.),
        p(shoulder, r1, z1),
        p(tip, r2, z2),
        p(-tip, r2, z2),
        p(-shoulder, r1, z1),
    ];
    let outer = inner.map(|v| add(v, n));
    for [a, c, d, e] in [[0, 1, 2, 5], [5, 2, 3, 4]] {
        face(b, [inner[a], inner[c], inner[d], inner[e]], BLACK);
        face(b, [outer[e], outer[d], outer[c], outer[a]], BODY);
    }
    for i in 0..6 {
        let j = (i + 1) % 6;
        face(b, [inner[i], outer[i], outer[j], inner[j]], EDGE);
    }
    piece(
        b,
        p(0., 79., 123.),
        if side { [6., 152., 8.] } else { [164., 6., 8.] },
        EDGE,
    );
    for x in [-44., 44.] {
        spin(
            b,
            p(x, 79., 127.),
            u,
            10,
            &[[0., -12.], [3., -12.], [3., 12.], [0., 12.]],
            RIM,
        );
    }
}

/// Encore FR50Z. The yoke faces -Y like the other fixtures and hangs above
/// the head once the rig inverts a high mounting.
pub fn fresnel(fork: &mut Batch, head: &mut Batch) {
    strap(fork, 86., -170.3, 0., 41., 6.);
    pivot(fork, 72., 118.85, 14.);
    for s in [-1., 1.] {
        case(fork, [s * 111., -20., 0.], [12., 45., 12.], 4., 2., BODY);
    }
    spin(
        head,
        ORIGIN,
        Z,
        40,
        &[
            [0., -103.],
            [74., -103.],
            [77., -100.],
            [77., -94.],
            [75., -92.],
            [75., 94.],
            [78., 96.],
            [78., 104.],
            [76., 108.],
            [76., 117.],
            [74., 120.],
            [50.6, 120.],
        ],
        BODY,
    );
    fins(head, 75., 3., -90., 90., 36);
    stepped_lens(head, 50.6, 122., 9);
    case(head, [0., 78., 0.], [116.3, 78., 192.8], 8., 3., BODY);
    for s in [-1., 1.] {
        for t in [-1., 1.] {
            screw(head, [s * 46.5, t * 46.5, 120.], Z);
            spin(
                head,
                [48. * s, 117., 78. * t],
                Y,
                14,
                &[[7., -1.], [7., 8.], [0., 8.]],
                BLACK,
            );
            screw(head, [s * 49., 78. + t * 24., -96.4], BACK);
        }
        socket(
            head,
            [s * 40., 83., -96.4],
            BACK,
            if s > 0. { BLUE } else { GREY },
            false,
        );
        socket(head, [s * 14., 86., -96.4], BACK, RIM, true);
        leaf(head, mul(X, s));
        leaf(head, mul(Y, s));
    }
    // Corner mounts connect the round casting to the removable frame.
    for n in [X, Y, mul(X, -1.), mul(Y, -1.)] {
        piece(head, add(mul(n, 73.), mul(Z, 118.)), [17., 17., 11.], EDGE);
    }
    let hub = [0., -16., -103.];
    spin(
        head,
        hub,
        BACK,
        32,
        &[[39., -1.], [39., 1.], [0., 1.]],
        BLACK,
    );
    for i in -6..=6 {
        let x = i as f32 * 5.2;
        let length = 2. * (39. * 39. - x * x).sqrt();
        piece(head, [x, -16., -104.6], [2.5, length, 2.8], EDGE);
    }
    piece(head, [58., 78., 8.], [3., 43., 72.], BLACK);
    piece(head, [60., 78., 12.], [2., 18., 38.], GLASS);
    for y in [69., 87.] {
        for z in [-21., 39.] {
            spin(
                head,
                [59., y, z],
                X,
                10,
                &[[3., 0.], [3., 3.], [0., 3.]],
                GREY,
            );
        }
    }
    spin(
        head,
        [58., 73., -70.],
        X,
        18,
        &[[10., -1.], [10., 11.], [8., 13.], [0., 13.]],
        RIM,
    );
}

/// Generic ellipsoidal reflector spotlight. Dimensions are illustrative.
/// Four independent shutter planes separate the reflector and lens tube.
pub fn profile(fork: &mut Batch, head: &mut Batch) {
    strap(fork, 125., -251., 0., 56., 8.);
    pivot(fork, 96., 164.8, 21.);
    for s in [-1., 1.] {
        case(fork, [s * 152., -27., 0.], [16., 67., 21.], 6., 3., EDGE);
    }
    spin(
        head,
        ORIGIN,
        Z,
        48,
        &[
            [0., -208.],
            [57., -208.],
            [61., -203.],
            [61., -184.],
            [83., -169.],
            [103., -137.],
            [103., 22.],
            [99., 36.],
            [86., 65.],
            [86., 120.],
            [81., 130.],
            [81., 167.],
            [75., 174.],
            [75., 304.],
            [86., 314.],
            [86., 338.],
            [83., 341.],
            [77., 341.],
            [77., 326.],
            [72., 323.],
        ],
        BODY,
    );
    fins(head, 103., 8., -134., 19., 32);
    for z in [-131., 15.] {
        spin(
            head,
            [0., 0., z],
            Z,
            40,
            &[[102., -6.], [112., -4.], [112., 4.], [102., 6.]],
            EDGE,
        );
    }
    // Removable lamp housing, centring wheels, grip and strain relief.
    spin(
        head,
        [0., 0., -208.],
        BACK,
        20,
        &[[24., -1.], [24., 10.], [18., 15.], [0., 15.]],
        RIM,
    );
    spin(
        head,
        [0., 0., -223.],
        BACK,
        12,
        &[[11., -1.], [11., 13.], [0., 13.]],
        BLACK,
    );
    for s in [-1., 1.] {
        screw(head, [s * 42., 0., -208.], BACK);
        case(head, [s * 35., 82., -134.], [16., 82., 23.], 5., 3., EDGE);
    }
    case(head, [0., 123., -134.], [86., 19., 23.], 6., 3., BLACK);
    spin(
        head,
        [0., -39., -208.],
        BACK,
        16,
        &[[10., -1.], [10., 9.], [7., 19.], [0., 19.]],
        BLACK,
    );
    for (index, n) in [X, Y, mul(X, -1.), mul(Y, -1.)].into_iter().enumerate() {
        let z = 71. + index as f32 * 13.;
        let at = |r| add(mul(n, r), mul(Z, z));
        let dims = |a, b, d| if n[0] != 0. { [a, b, d] } else { [b, a, d] };
        spin(
            head,
            [0., 0., z],
            Z,
            36,
            &[[85., -4.], [88., -3.], [88., 3.], [85., 4.]],
            BLACK,
        );
        piece(head, at(102.), dims(38., 32., 2.), ALLOY);
        case(head, at(133.), dims(29., 42., 11.), 7., 2., EDGE);
        screw(head, add(at(133.), mul(Z, 5.5)), Z);
    }
    // Sliding focus track, clamp and two bands around the removable tube.
    for z in [165., 278.] {
        spin(
            head,
            [0., 0., z],
            Z,
            40,
            &[[74., -6.], [84., -4.], [84., 4.], [74., 6.]],
            EDGE,
        );
    }
    piece(head, [0., -79., 224.], [27., 12., 124.], EDGE);
    piece(head, [0., -85., 224.], [8., 2., 95.], BLACK);
    spin(
        head,
        [0., -85., 212.],
        mul(Y, -1.),
        16,
        &[
            [6., -2.],
            [6., 14.],
            [15., 16.],
            [15., 28.],
            [13., 30.],
            [0., 30.],
        ],
        RIM,
    );
    lens(head, [0., 0., 335.], 72., 12., 48, [1.; 3]);
    // Filter frame and sprung top retaining latch.
    for s in [-1., 1.] {
        piece(head, [s * 86., 0., 343.], [10., 182., 10.], EDGE);
        piece(head, [0., s * 86., 343.], [162., 10., 10.], EDGE);
        for t in [-1., 1.] {
            screw(head, [s * 86., t * 81., 348.], Z);
        }
    }
    case(head, [0., 91., 333.], [36., 19., 44.], 6., 3., RIM);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optical_origins_and_mounts_match_the_fixture_pivots() {
        type Builder = fn(&mut Batch, &mut Batch);
        let models: [(Builder, V, f32, usize); 8] = [
            (|f, h| megapar(f, h, false), [110., 121.2, 50.], 46., 108),
            (|f, h| megapar(f, h, true), [110., 121.2, 50.], 46., 108),
            (|f, h| mega64(f, h, false), [128., 131.3, 56.], 52., 1),
            (|f, h| mega64(f, h, true), [128., 131.3, 56.], 52., 1),
            (saber, [67.5, 119., 110.], 84., 1),
            (pinspot, [64., 104., 86.], 78., 1),
            (fresnel, [119.05, 173.3, 233.8], 122., 1),
            (profile, [165., 255., 355.], 335., 1),
        ];
        for (build, extent, z, count) in models {
            let (mut fork, mut head) = (Batch::default(), Batch::default());
            build(&mut fork, &mut head);
            let floor = fork.0.iter().map(|v| v[1]).fold(f32::INFINITY, f32::min);
            assert!((floor + extent[1] * 0.001).abs() < 1e-5);
            for v in fork.0.iter().chain(&head.0) {
                assert!(v.iter().all(|f| f.is_finite()));
                assert!((v[3].hypot(v[4]).hypot(v[5]) - 1.).abs() < 1e-4);
                assert!(
                    (0..3).all(|i| v[i].abs() <= extent[i] * 0.001 + 1e-5),
                    "{v:?}"
                );
            }
            assert!(head.0.iter().any(|v| v[9] == 4.
                && v[0] == 0.
                && v[1] == 0.
                && (v[2] - z * 0.001).abs() < 1e-5));
            // Each secondary LED has an octagonal cap at 42 mm.
            let caps = head
                .0
                .chunks_exact(3)
                .filter(|tri| {
                    tri.iter()
                        .all(|v| v[9] == 4. && v[5] > 0.9999 && (v[2] - 0.042).abs() < 1e-5)
                })
                .count();
            assert_eq!(caps, 8 * (count - 1));
        }
    }
}
