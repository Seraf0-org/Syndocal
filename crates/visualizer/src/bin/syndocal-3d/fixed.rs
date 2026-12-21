//! Fixed luminaires. Dimensions here are in millimetres, converted at the mesh boundary.
//! The tilt pivot is the origin, and the optical axis is +Z.
use crate::geometry::*;
use std::f32::consts::TAU;

mod vl;
pub use vl::{fresnel, mega64, megapar, pinspot, profile, saber};

type Finish = (V, f32);
const BODY: Finish = ([0.046, 0.054, 0.065], 0.);
const EDGE: Finish = ([0.082, 0.096, 0.114], 0.);
const BLACK: Finish = ([0.014, 0.017, 0.022], 0.);
const RIM: Finish = ([0.14, 0.17, 0.20], 6.);
const ALLOY: Finish = ([0.36, 0.39, 0.42], 6.);
const GLASS: Finish = ([0.038, 0.085, 0.118], 5.);
const PILOT: Finish = ([0.08, 0.95, 0.51], 3.);
const X: V = [1., 0., 0.];
const Y: V = [0., 1., 0.];
const Z: V = [0., 0., 1.];
const BACK: V = [0., 0., -1.];

fn metres(p: V) -> V {
    mul(p, 0.001)
}

fn piece(b: &mut Batch, p: V, size: V, (color, kind): Finish) {
    b.block(metres(p), metres(size), color, kind, 0.);
}

fn face(b: &mut Batch, q: [V; 4], (color, kind): Finish) {
    let normal = unit(cross(sub(q[1], q[0]), sub(q[3], q[0])));
    b.quad(q.map(metres), normal, color, kind);
}

// Octagonal extrusion with a bevel around both end panels.
fn case(b: &mut Batch, p: V, size: V, corner: f32, bevel: f32, f: Finish) {
    let [w, h, d] = mul(size, 0.5);
    let ring = |inset: f32, z| {
        let (x, y) = (w - inset, h - inset);
        // Keep the short straight edges on narrow handles and mounting plates.
        let c = (corner - inset * 0.5).min(x.min(y) - 0.5);
        [
            [-x + c, -y, z],
            [x - c, -y, z],
            [x, -y + c, z],
            [x, y - c, z],
            [x - c, y, z],
            [-x + c, y, z],
            [-x, y - c, z],
            [-x, -y + c, z],
        ]
        .map(|v| add(p, v))
    };
    let rings = [
        ring(bevel, -d),
        ring(0., -d + bevel),
        ring(0., d - bevel),
        ring(bevel, d),
    ];
    for i in 0..8 {
        let j = (i + 1) % 8;
        for pair in rings.windows(2) {
            face(b, [pair[0][i], pair[0][j], pair[1][j], pair[1][i]], f);
        }
        for (k, n, a, c) in [(0, BACK, j, i), (3, Z, i, j)] {
            b.0.extend(
                [add(p, mul(n, d)), rings[k][a], rings[k][c]]
                    .map(|v| vertex(metres(v), n, f.0, f.1)),
            );
        }
    }
}

// Revolve a section of (radius, axial offset) pairs, retaining the hard edges
// between machined steps. Poles are triangle fans, never collapsed quads.
fn spin(b: &mut Batch, p: V, axis: V, sides: usize, profile: &[[f32; 2]], f: Finish) {
    let u = unit(cross(if axis[1].abs() > 0.95 { Z } else { Y }, axis));
    let v = cross(axis, u);
    let mut a = u;
    for i in 1..=sides {
        let (s, c) = (TAU * (i % sides) as f32 / sides as f32).sin_cos();
        let next = add(mul(u, c), mul(v, s));
        for seg in profile.windows(2) {
            let [r0, z0] = seg[0];
            let [r1, z1] = seg[1];
            let point = |dir, r, z| {
                let n = unit(add(mul(dir, z1 - z0), mul(axis, r0 - r1)));
                vertex(metres(add(p, add(mul(axis, z), mul(dir, r)))), n, f.0, f.1)
            };
            let lo = point(a, r0, z0);
            let hi = point(next, r1, z1);
            if r0 > 0. {
                b.0.extend([lo, point(next, r0, z0), hi]);
            }
            if r1 > 0. {
                b.0.extend([lo, hi, point(a, r1, z1)]);
            }
        }
        a = next;
    }
}

fn screw(b: &mut Batch, p: V, n: V) {
    spin(
        b,
        p,
        n,
        10,
        &[[3.5, -0.6], [3.5, 0.9], [2.7, 1.7], [0., 1.7]],
        ALLOY,
    );
    spin(b, p, n, 6, &[[1.6, 2.], [0., 2.]], BLACK);
}

// A shallow spherical cap. The gain decreases outwards as the reflector
// meets the retaining ring. The renderer supplies the live RGB and intensity.
fn lens(b: &mut Batch, p: V, r: f32, sag: f32, sides: usize, tint: V) {
    let curvature = (r * r + sag * sag) / (2. * sag);
    let at = |i: usize, t: f32| {
        let (s, c) = (TAU * (i % sides) as f32 / sides as f32).sin_cos();
        let z = (curvature * curvature - (t * r).powi(2)).sqrt();
        let n = [t * r * c, t * r * s, z];
        let q = add(p, sub(n, mul(Z, curvature)));
        vertex(metres(q), unit(n), mul(tint, 1.25 - 0.73 * t * t), 4.)
    };
    for i in 0..sides {
        let mut a = at(i, 0.4);
        let mut c = at(i + 1, 0.4);
        b.0.extend([at(i, 0.), a, c]);
        for t in [0.76, 0.93, 1.] {
            let d = at(i, t);
            let e = at(i + 1, t);
            b.0.extend([a, d, e, a, e, c]);
            (a, c) = (d, e);
        }
    }
}

// Common recessed rear I/O panel. The local origin is on the back cover.
fn controls(b: &mut Batch, p: V) {
    let at = |x, y, z: f32| add(p, [x, y, -z]);
    case(b, at(0., 0., 1.5), [141., 41., 5.], 5., 1.5, EDGE);
    for x in [-48., -14.] {
        let port = at(x, 0., 4.);
        spin(
            b,
            port,
            BACK,
            16,
            &[[13., -1.], [13., 4.], [11., 5.], [9., 5.], [9., 1.]],
            RIM,
        );
        spin(b, port, BACK, 16, &[[9., 1.], [0., 1.]], BLACK);
        for (dx, y) in [(-4., 2.), (4., 2.), (0., -4.)] {
            spin(
                b,
                at(x + dx, y, 5.),
                BACK,
                6,
                &[[1., 0.], [1., 2.], [0., 2.]],
                ALLOY,
            );
        }
    }
    piece(b, at(30., 6., 4.), [47., 14., 4.], GLASS);
    for i in 0..4 {
        piece(b, at(12. + i as f32 * 12., -10., 5.), [8., 6., 4.], RIM);
    }
    piece(b, at(60., 6., 4.), [4., 4., 3.], PILOT);
    for sign in [-1., 1.] {
        screw(b, at(64. * sign, -13., 4.), BACK);
    }
}

// Bent steel yoke with captive tilt handles.
fn yoke(b: &mut Batch, half_width: f32) {
    let x = half_width + 15.;
    case(b, [0., -174., 0.], [2. * x + 10., 12., 50.], 5., 2., EDGE);
    for s in [-1., 1.] {
        let n = mul(X, s);
        let pivot = mul(n, half_width);
        case(b, [x * s, -73., 0.], [10., 196., 48.], 4., 2., EDGE);
        spin(b, pivot, n, 24, &[[25., -5.], [25., 11.], [0., 11.]], RIM);
        spin(
            b,
            pivot,
            n,
            24,
            &[[21., 19.], [21., 25.], [19., 27.], [0., 27.]],
            RIM,
        );
        spin(
            b,
            pivot,
            n,
            16,
            &[[13., 26.], [13., 37.], [11., 39.], [0., 39.]],
            BLACK,
        );
        case(
            b,
            [(half_width + 36.) * s, -22., 0.],
            [12., 55., 17.],
            4.,
            2.,
            BODY,
        );
        screw(b, mul(n, half_width + 42.), n);
        for z in [-13., 13.] {
            screw(b, [s * (x + 5.), -149., z], n);
        }
    }
}

/// Scanning projector with a raised sliding shutter and twin rear fans.
pub fn laser(b: &mut Batch) {
    case(b, [0., -4., -3.], [349., 210., 284.], 20., 6., BODY);
    case(b, [0., -4., 140.], [358., 222., 14.], 21., 4., EDGE);
    case(b, [0., -4., -146.], [358., 222., 14.], 21., 4., EDGE);

    // Scanner window, mask and retaining rails.
    case(b, [0., 1., 149.], [118., 104., 8.], 8., 2., BLACK);
    case(b, [0., 0., 154.], [88., 62., 6.], 6., 2., GLASS);
    spin(
        b,
        [0., 0., 157.],
        Z,
        28,
        &[[16., -1.], [16., 1.], [13., 2.], [10., 2.], [10., 1.]],
        RIM,
    );
    lens(b, [0., 0., 160.], 10., 2., 28, [1.; 3]);
    piece(b, [0., 57., 159.], [105., 56., 4.], BODY);
    piece(b, [0., 32., 163.], [100., 5., 8.], RIM);
    for s in [-1., 1.] {
        piece(b, [s * 54., 18., 154.], [10., 141., 15.], RIM);
        screw(b, [s * 54., -44., 161.5], Z);
        screw(b, [s * 54., 79., 161.5], Z);
        spin(
            b,
            [s * 31., 57., 161.],
            Z,
            12,
            &[[8., -1.], [8., 7.], [6., 9.], [0., 9.]],
            EDGE,
        );
        screw(b, [s * 31., 57., 170.], Z);
    }
    // Small amber badge and ready indicator.
    piece(
        b,
        [0., -80., 147.],
        [67., 21., 2.],
        ([0.85, 0.44, 0.018], 0.),
    );
    for i in 0..3 {
        piece(
            b,
            [0., -75. + 5. * i as f32, 148.],
            [53. - 8. * i as f32, 2., 1.],
            BLACK,
        );
    }
    spin(
        b,
        [71., 73., 147.],
        Z,
        12,
        &[[6., -1.], [6., 2.], [0., 2.]],
        BLACK,
    );
    spin(
        b,
        [71., 73., 149.],
        Z,
        12,
        &[[4., -1.], [4., 2.], [0., 2.]],
        PILOT,
    );

    for s in [-1., 1.] {
        let x = s * 116.;
        piece(b, [x, -4., 147.], [64., 139., 3.], BLACK);
        for i in 0..12 {
            piece(b, [x, -70. + i as f32 * 12., 149.], [66., 5., 6.], BODY);
        }
        for i in 0..15 {
            piece(
                b,
                [s * 178., -7., -116. + i as f32 * 16.],
                [10., 133., 6.],
                EDGE,
            );
        }
        // Recessed fan with safety grille across the blade opening.
        let fan = [s * 90., 28., -153.];
        spin(
            b,
            fan,
            BACK,
            32,
            &[[59., -1.], [59., 3.], [56., 5.], [52., 5.], [52., 1.]],
            RIM,
        );
        spin(b, fan, BACK, 32, &[[52., 1.], [0., 1.]], BLACK);
        spin(b, fan, BACK, 20, &[[16., 1.], [16., 4.], [0., 4.]], EDGE);
        for r in [23., 33., 43.] {
            spin(b, fan, BACK, 24, &[[r, 3.], [r, 5.], [r - 2., 5.]], EDGE);
        }
        for i in 0..3 {
            let (u, v) = (TAU * i as f32 / 6.).sin_cos();
            let tip = |k: f32| metres(add(fan, [55. * k * u, 55. * k * v, -5.]));
            b.tube(tip(-1.), tip(1.), 1.5e-3, EDGE.0, 6);
        }
        case(b, [s * 68., 115., -13.], [18., 38., 30.], 6., 3., RIM);
        for t in [-1., 1.] {
            let foot = [s * 134., -108., t * 102.];
            spin(
                b,
                foot,
                mul(Y, -1.),
                16,
                &[
                    [19., 0.],
                    [19., 10.],
                    [22., 12.],
                    [22., 29.],
                    [19., 32.],
                    [0., 32.],
                ],
                BLACK,
            );
            for z in [-153., 147.] {
                screw(
                    b,
                    [s * 157., -4. + t * 89., z],
                    if z > 0. { Z } else { BACK },
                );
            }
            screw(b, [s * 139., 101., t * 111.], Y);
        }
    }
    case(b, [0., 136., -13.], [148., 17., 28.], 6., 3., BODY);
    controls(b, [0., -72., -153.]);
}

/// One metre LED batten. Both tilt shoes stay inside the end caps for tiling.
pub fn bar(b: &mut Batch) {
    case(b, [0., 0., -2.], [982., 98., 106.], 10., 5., BODY);
    case(b, [0., 0., 52.], [980., 91., 8.], 7., 2., BLACK);
    for s in [-1., 1.] {
        case(b, [s * 492., 0., 0.], [12., 102., 122.], 5., 4., EDGE);
        piece(b, [0., s * 46., 56.], [980., 7., 11.], RIM);
        for z in [-37., -21., -5., 11., 27.] {
            piece(b, [0., s * 51., z], [981., 7., 5.], EDGE);
        }
        for y in [-35., 35.] {
            for z in [-47., 47.] {
                screw(b, [s * 498., y, z], mul(X, s));
            }
        }
        let x = s * 360.;
        case(b, [x, -71., 0.], [30., 43., 62.], 6., 3., EDGE);
        case(b, [x, -94., 0.], [74., 12., 147.], 5., 3., RIM);
        spin(
            b,
            [x, -70., 0.],
            mul(X, s),
            16,
            &[[13., 14.], [13., 24.], [11., 27.], [0., 27.]],
            BLACK,
        );
        screw(b, [x + s * 27., -70., 0.], mul(X, s));
        for z in [-56., 56.] {
            spin(
                b,
                [x, -88., z],
                Y,
                12,
                &[[7., -1.], [7., 0.7], [0., 0.7]],
                BLACK,
            );
        }
        for y in [-33., -17., -1., 15., 31.] {
            piece(b, [s * 285., y, -58.], [399., 5., 11.], EDGE);
        }
    }
    controls(b, [0., 0., -55.]);
    for y in [-35., 35.] {
        for i in -5..=5 {
            screw(b, [i as f32 * 1000. / 12., y, 56.], Z);
        }
    }
    for i in 0..12 {
        let x = ((i as f32 + 0.5) / 12. - 0.5) * 1000.;
        let p = [x, 0., 56.];
        spin(
            b,
            p,
            Z,
            20,
            &[[38., -1.], [38., 5.], [36., 8.], [34., 8.]],
            EDGE,
        );
        spin(
            b,
            p,
            Z,
            20,
            &[[34., 8.], [32., 9.], [30., 9.], [29., 5.]],
            ALLOY,
        );
        spin(b, p, Z, 20, &[[29., 5.], [27., 3.], [25., 3.]], GLASS);
        lens(b, [x, 0., 68.], 25., 9., 20, [1.; 3]);
    }
}

fn barn_door(b: &mut Batch, out: V) {
    let across = cross(out, Z);
    let local = |x, y, z| add(add(mul(across, x), mul(out, y)), mul(Z, z));
    // Folded edges and clipped corners on each flared leaf.
    let inner = [
        local(-86., 120., 177.),
        local(86., 120., 177.),
        local(144., 168., 285.),
        local(135., 172., 295.),
        local(-135., 172., 295.),
        local(-144., 168., 285.),
    ];
    let outer = inner.map(|p| add(p, mul(out, 2.)));
    for [i, j, k, l] in [[0, 1, 2, 5], [5, 2, 3, 4]] {
        face(b, [inner[i], inner[j], inner[k], inner[l]], BLACK);
        face(b, [outer[l], outer[k], outer[j], outer[i]], BODY);
    }
    for i in 0..6 {
        let j = (i + 1) % 6;
        face(b, [inner[i], outer[i], outer[j], inner[j]], EDGE);
    }
    let hinge = local(0., 120., 177.);
    spin(
        b,
        hinge,
        across,
        10,
        &[[0., -93.], [5., -93.], [5., 93.], [0., 93.]],
        RIM,
    );
    for s in [-1., 1.] {
        let p = local(s * 54., 120., 177.);
        spin(
            b,
            p,
            across,
            10,
            &[[0., -16.], [7., -16.], [7., 16.], [0., 16.]],
            EDGE,
        );
        screw(b, add(hinge, mul(across, 93. * s)), mul(across, s));
    }
    let tab = add(mul(across.map(f32::abs), 73.), mul(out.map(f32::abs), 10.));
    piece(b, local(0., 118., 169.), add(tab, mul(Z, 20.)), BODY);
    screw(b, local(0., 123., 169.), out);
}

/// Only the head tilts about X. The fork rests 180 mm below the pivot.
pub fn par_split(fork: &mut Batch, head: &mut Batch) {
    yoke(fork, 114.);
    // Keep the rear casting and cooling ribs inside a 160 mm sweep radius.
    // The top of the mounting rail is 168 mm below the pivot.
    let p = [0.; 3];
    spin(
        head,
        p,
        Z,
        48,
        &[
            [0., -137.],
            [78., -137.],
            [86., -132.],
            [100., -118.],
            [100., -49.],
            [114., -34.],
            [114., 135.],
            [119., 143.],
            [119., 158.],
            [116., 161.],
            [110., 161.],
        ],
        BODY,
    );
    for i in 0..32 {
        let (s, c) = (TAU * i as f32 / 32.).sin_cos();
        let n = [c, s, 0.];
        let u = [-s, c, 0.];
        let end = |z| {
            [(98., -3.), (108., -2.), (108., 2.), (98., 3.)]
                .map(|(r, w)| add(add(mul(n, r), mul(u, w)), mul(Z, z)))
        };
        let a = end(-116.);
        let d = end(-50.);
        face(head, [a[3], a[2], a[1], a[0]], EDGE);
        face(head, d, EDGE);
        for j in 0..3 {
            face(head, [a[j], a[j + 1], d[j + 1], d[j]], EDGE);
        }
    }
    for z in [-29., 101., 124.] {
        spin(
            head,
            [0., 0., z],
            Z,
            48,
            &[[113., -6.], [118., -4.], [118., 4.], [113., 6.]],
            EDGE,
        );
    }
    spin(
        head,
        p,
        Z,
        48,
        &[[110., 161.], [107., 163.], [105., 163.], [105., 153.]],
        RIM,
    );
    spin(
        head,
        p,
        Z,
        48,
        &[[105., 153.], [98., 148.], [95., 148.]],
        ALLOY,
    );
    lens(head, [0., 0., 160.], 95., 12., 48, [1.; 3]);
    for dir in [X, Y, mul(X, -1.), mul(Y, -1.)] {
        barn_door(head, dir);
    }
    controls(head, [0., 0., -137.]);
}

/// Twin tungsten blinder with rolled metal bezels and wire lamp guards.
pub fn blinder(b: &mut Batch) {
    case(b, [0., 0., -14.], [514., 249., 164.], 22., 9., BODY);
    case(b, [0., 0., 69.], [520., 257., 12.], 21., 4., EDGE);
    case(b, [0., 0., -97.], [502., 238., 12.], 20., 4., EDGE);
    for s in [-1., 1.] {
        let x = s * 130.;
        let p = [x, 0., 0.];
        spin(
            b,
            p,
            Z,
            40,
            &[[121., 74.], [121., 92.], [118., 98.], [114., 98.]],
            BLACK,
        );
        spin(
            b,
            p,
            Z,
            40,
            &[
                [114., 98.],
                [113., 104.],
                [110., 106.],
                [107., 106.],
                [106., 100.],
            ],
            RIM,
        );
        spin(
            b,
            p,
            Z,
            40,
            &[[106., 100.], [105., 94.], [100., 86.]],
            ([0.59, 0.48, 0.34], 6.),
        );
        lens(b, [x, 0., 100.], 100., 14., 40, [1., 0.78, 0.54]);
        for y in [-84_f32, -52., -18., 18., 52., 84.] {
            let half = (110. * 110. - y * y).sqrt();
            b.tube(
                metres([x - half, y, 106.]),
                metres([x + half, y, 106.]),
                0.0016,
                RIM.0,
                6,
            );
        }
        for t in [-1., 1.] {
            for w in [-1., 1.] {
                screw(b, [x + t * 104., 105. * w, 75.], Z);
                screw(b, [x + t * 96., 96. * w, -103.], BACK);
            }
            // Slotted back panel and heat sinks above and below each lamp.
            for j in 0..10 {
                piece(
                    b,
                    [x + s * (j as f32 * 14. - 26.), t * 54., -103.],
                    [8., 64., 2.],
                    BLACK,
                );
            }
            for j in 0..6 {
                piece(
                    b,
                    [x, t * 126., -69. + j as f32 * 20.],
                    [201., 8., 6.],
                    EDGE,
                );
            }
        }
    }
    controls(b, [0., 0., -103.]);
    yoke(b, 257.);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_mesh(mesh: &Batch, expected_lenses: &[V]) {
        assert!(!mesh.0.is_empty());
        assert_eq!(mesh.0.len() % 3, 0);
        let mut lenses = Vec::new();
        let xyz = |v: &Vertex| [v[0], v[1], v[2]];
        for tri in mesh.0.chunks_exact(3) {
            for v in tri {
                assert!(v.iter().all(|x| x.is_finite()));
                assert!((v[3].hypot(v[4]).hypot(v[5]) - 1.).abs() < 1e-4);
                // The pole of each emissive cap is its beam origin.
                if v[9] == 4. && v[3].hypot(v[4]) < 1e-6 && v[5] > 0. {
                    lenses.push(xyz(v));
                }
            }
            let [a, b, c] = [0, 1, 2].map(|i| xyz(&tri[i]));
            let [x, y, z] = cross(sub(b, a), sub(c, a));
            assert!(x.hypot(y).hypot(z) > 1e-12, "collapsed triangle {tri:?}");
        }
        lenses.sort_by(|a, b| a[0].total_cmp(&b[0]));
        lenses.dedup();
        assert_eq!(lenses.len(), expected_lenses.len());
        for (p, &expected) in lenses.into_iter().zip(expected_lenses) {
            assert!(sub(p, expected).into_iter().all(|d| d.abs() < 1e-6));
        }
    }

    fn check_floor(mesh: &Batch, height: f32) {
        let bottom = mesh.0.iter().map(|v| v[1]).fold(f32::INFINITY, f32::min);
        assert!((bottom + height).abs() < 1e-6);
    }

    #[test]
    fn fixed_lamps_match_their_beam_origins_and_mounting_heights() {
        let mut mesh = Batch::default();
        laser(&mut mesh);
        check_mesh(&mesh, &[[0., 0., 0.16]]);
        check_floor(&mesh, 0.14);

        mesh.0.clear();
        bar(&mut mesh);
        let cells: [V; 12] = std::array::from_fn(|i| [(i as f32 - 5.5) / 12., 0., 0.068]);
        check_mesh(&mesh, &cells);
        check_floor(&mesh, 0.10);

        mesh.0.clear();
        blinder(&mut mesh);
        check_mesh(&mesh, &[[-0.13, 0., 0.1], [0.13, 0., 0.1]]);
        check_floor(&mesh, 0.18);
    }

    #[test]
    fn par_clears_the_floor_and_fork_from_horizontal_to_vertical() {
        let (mut fork, mut head) = (Batch::default(), Batch::default());
        par_split(&mut fork, &mut head);
        check_mesh(&fork, &[]);
        check_mesh(&head, &[[0., 0., 0.16]]);
        check_floor(&fork, 0.18);

        // Separate the base rail, side walls and coaxial pivot bearings.
        for tri in fork.0.chunks_exact(3) {
            assert!(tri.iter().all(|v| v[1] < 0.03 && v[2] < 0.03));
            assert!(
                tri.iter().all(|v| v[1] < -0.165)
                    || tri.iter().all(|v| v[0] > 0.122)
                    || tri.iter().all(|v| v[0] < -0.122)
                    || tri.iter().all(|v| v[1].hypot(v[2]) < 0.026)
            );
        }
        for tri in head.0.chunks_exact(3) {
            // At any elevation t in [0, pi/2], height is y*cos(t)+z*sin(t).
            // Bound its minimum at every vertex, hence over each triangle.
            let lower_bound = |v: &Vertex| {
                if v[2] < 0. {
                    -v[1].hypot(v[2])
                } else {
                    v[1].min(0.)
                }
            };
            assert!(tri.iter().all(|v| lower_bound(v) > -0.175));
            // The doors extend past the fork sides. Their projection on the
            // tilted optical axis stays ahead of the entire fork (30 mm max
            // in either positive axis), even when pointing straight up.
            assert!(
                tri.iter().all(|v| v[2] > 0.15)
                    || tri
                        .iter()
                        .all(|v| v[0].abs() < 0.12 && lower_bound(v) > -0.16)
            );
        }
    }
}
