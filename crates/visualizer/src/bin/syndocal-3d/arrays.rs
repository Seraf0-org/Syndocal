//! Fixed fixtures, +Z out of the lens. Local measurements are millimetres
//! about the tilt pivot. Housings and supports use approximate dimensions.
use crate::geometry::*;
use std::f32::consts::TAU;

type Surface = (V, f32);
const CASE: Surface = ([0.042, 0.05, 0.062], 0.);
const EDGE: Surface = ([0.09, 0.102, 0.122], 0.);
const DARK: Surface = ([0.008, 0.011, 0.016], 0.);
const ALLOY: Surface = ([0.33, 0.37, 0.42], 6.);
const STEEL: Surface = ([0.13, 0.15, 0.18], 6.);
const GLASS: Surface = ([0.023, 0.053, 0.073], 5.);
const LIGHT: Surface = ([1.; 3], 4.);
const X: V = [1., 0., 0.];
const Y: V = [0., 1., 0.];
const Z: V = [0., 0., 1.];
const REAR: V = [0., 0., -1.];

fn mm(p: V) -> V {
    mul(p, 0.001)
}
fn block(b: &mut Batch, center: V, size: V, f: Surface) {
    b.block(mm(center), mm(size), f.0, f.1, 0.);
}
fn quad(b: &mut Batch, points: [V; 4], f: Surface) {
    let n = unit(cross(sub(points[1], points[0]), sub(points[3], points[0])));
    b.quad(points.map(mm), n, f.0, f.1);
}
fn tile(b: &mut Batch, p: V, w: f32, h: f32, f: Surface) {
    let x = w * 0.5;
    let y = h * 0.5;
    quad(
        b,
        [[-x, -y, 0.], [x, -y, 0.], [x, y, 0.], [-x, y, 0.]].map(|v| add(p, v)),
        f,
    );
}

// A closed extrusion of a convex profile in the plane of u and v.
fn extrusion(b: &mut Batch, p: V, axes: [V; 2], outline: &[[f32; 2]], depth: f32, f: Surface) {
    let [u, v] = axes;
    let n = cross(u, v);
    let at = |i: usize, t: f32| {
        let [x, y] = outline[i % outline.len()];
        add(p, add(add(mul(u, x), mul(v, y)), mul(n, t * depth * 0.5)))
    };
    for i in 0..outline.len() {
        quad(b, [at(i, -1.), at(i + 1, -1.), at(i + 1, 1.), at(i, 1.)], f);
        for s in [-1., 1.] {
            let mut tri = [add(p, mul(n, s * depth * 0.5)), at(i, s), at(i + 1, s)];
            if s < 0. {
                tri.swap(1, 2);
            }
            b.0.extend(tri.map(|v| vertex(mm(v), mul(n, s), f.0, f.1)));
        }
    }
}

fn shell(b: &mut Batch, p: V, size: V, c: f32, f: Surface) {
    let [x, y, d] = mul(size, 0.5);
    extrusion(
        b,
        p,
        [X, Y],
        &[
            [-x + c, -y],
            [x - c, -y],
            [x, -y + c],
            [x, y - c],
            [x - c, y],
            [-x + c, y],
            [-x, y - c],
            [-x, -y + c],
        ],
        d * 2.,
        f,
    );
}

// Two circular edges or a fan. The single-pole case costs one triangle per
// side, including the convex caps used for the individual bar lenses.
fn section(b: &mut Batch, p: V, n: V, ends: [[f32; 2]; 2], sides: usize, f: Surface) {
    let [[r, z], [r2, z2]] = ends;
    let u = unit(cross(if n[1].abs() > 0.95 { Z } else { Y }, n));
    let v = cross(n, u);
    let point = |i: usize, outer: bool| {
        let (sin, cos) = (TAU * (i % sides) as f32 / sides as f32).sin_cos();
        let radial = add(mul(u, cos), mul(v, sin));
        let (radius, offset) = if outer { (r, z) } else { (r2, z2) };
        let normal = if radius == 0. {
            n
        } else {
            unit(add(mul(n, r - r2), mul(radial, z2 - z)))
        };
        vertex(
            mm(add(p, add(mul(n, offset), mul(radial, radius)))),
            normal,
            f.0,
            f.1,
        )
    };
    for i in 0..sides {
        b.0.extend([point(i, true), point(i + 1, true), point(i, false)]);
        if r2 > 0. {
            b.0.extend([point(i, false), point(i + 1, true), point(i + 1, false)]);
        }
    }
}
fn disc(b: &mut Batch, p: V, n: V, r: f32, f: Surface) {
    section(b, p, n, [[r, 0.], [0., 0.]], 12, f);
}
fn knob(b: &mut Batch, p: V, n: V, r: f32, d: f32, f: Surface) {
    section(b, p, n, [[r, 0.], [r, d]], 16, f);
    section(b, p, n, [[r, d], [0., d]], 16, f);
}
fn dmx(b: &mut Batch, p: V, r: f32) {
    knob(b, p, REAR, r, 5., ALLOY);
    disc(b, add(p, [0., 0., -5.3]), REAR, r * 0.79, DARK);
    for [x, y] in [[-0.31, -0.2], [0.31, -0.2], [0., 0.35]] {
        disc(b, add(p, [r * x, r * y, -6.]), REAR, r * 0.105, ALLOY);
    }
}

fn display(b: &mut Batch, p: V, w: f32) {
    block(b, p, [w, w * 0.4, 3.], GLASS);
    for i in 0..4 {
        let x = (i as f32 - 1.5) * w * 0.215;
        for j in [-1., 0., 1.] {
            block(
                b,
                add(p, [x, j * w * 0.126, -1.65]),
                [w * 0.112, w * 0.019, 0.5],
                ([0.37, 0.052, 0.027], 0.),
            );
        }
        for s in [-1., 1.] {
            block(
                b,
                add(p, [x + s * w * 0.069, 0., -1.65]),
                [w * 0.019, w * 0.23, 0.5],
                ([0.37, 0.052, 0.027], 0.),
            );
        }
        knob(b, add(p, [x, -w * 0.42, 1.]), REAR, w * 0.056, 4., EDGE);
    }
}

fn fan(b: &mut Batch, p: V, r: f32, slots: usize) {
    knob(b, p, REAR, r, 2., STEEL);
    disc(b, add(p, [0., 0., -2.3]), REAR, r * 0.9, DARK);
    for i in 0..slots {
        let (s, c) = (TAU * i as f32 / slots as f32).sin_cos();
        let q = |x: f32, y: f32| add(p, [r * (x * c - y * s), r * (x * s + y * c), -3.]);
        quad(
            b,
            [
                q(0.19, -0.045),
                q(0.19, 0.045),
                q(0.94, 0.13),
                q(0.94, 0.035),
            ],
            EDGE,
        );
    }
    disc(b, add(p, [0., 0., -3.2]), REAR, r * 0.26, CASE);
}

fn support(b: &mut Batch, half: f32, floor: f32, back: f32) {
    let x = half + 9.;
    for sign in [-1., 1.] {
        let n = mul(X, sign);
        let pivot = mul(n, half);
        knob(b, pivot, n, 24., 10., STEEL);
        knob(b, add(pivot, mul(n, 10.)), n, 21., 11., DARK);
        disc(b, add(pivot, mul(n, 22.)), n, 8., EDGE);
        let arm = unit([0., -floor + 9., -back]);
        let side = cross(n, arm);
        let end = floor - 9.;
        extrusion(
            b,
            [sign * x, -end * 0.5, -back * 0.5],
            [arm, side],
            &[
                [-end.hypot(back) * 0.5 - 10., -16.],
                [end.hypot(back) * 0.5 + 1., -16.],
                [end.hypot(back) * 0.5 + 1., 16.],
                [-end.hypot(back) * 0.5 - 10., 16.],
            ],
            5.,
            CASE,
        );
    }
    block(b, [0., -floor + 5., -back], [x * 2. + 5., 10., 35.], CASE);
    for t in [-0.7, 0., 0.7] {
        block(b, [x * t, -floor + 10., -back], [14., 0.7, 6.], DARK);
    }
}

/// Two flat layers preserve the SMD ceramic border and die
/// without drawing thousands of invisible sides under the protective panel.
pub fn strongpoint(b: &mut Batch) {
    extrusion(
        b,
        [0.; 3],
        [Z, Y],
        &[
            [-85., -105.],
            [-55., -132.],
            [65., -132.],
            [85., -127.5],
            [85., 127.5],
            [60., 136.],
            [-45., 136.],
            [-85., 105.],
        ],
        490.,
        CASE,
    );
    block(
        b,
        [0., 0., 86.5],
        [453., 216., 2.5],
        ([0.012, 0.022, 0.019], 0.),
    );
    for s in [-1., 1.] {
        block(b, [0., 119. * s, 90.], [489., 21., 10.], EDGE);
        block(b, [235. * s, 0., 90.], [20., 220., 10.], EDGE);
        block(b, [247. * s, 0., -5.], [4., 231., 158.], CASE);
        for y in [-95., -84., -73., -62., -51., 56., 67., 78., 89., 100.] {
            for z in [-29., 37.] {
                block(b, [249.4 * s, y, z], [1.3, 3.4, 25.], DARK);
            }
        }
        for y in [125., 129.] {
            block(b, [0., s * y, 87.], [493., 2.2, 16.], STEEL);
        }
        for y in [-113., 113.] {
            disc(b, [233. * s, y, 96.], Z, 2.3, ALLOY);
        }
    }
    for row in 0..20 {
        for col in 0..48 {
            let x = -218. + 436. * col as f32 / 47.;
            let y = -99.5 + 199. * row as f32 / 19.;
            tile(b, [x, y, 90.2], 6.9, 7.2, ([0.57, 0.59, 0.57], 0.));
            tile(b, [x, y, 90.75], 4.6, 4.7, LIGHT);
        }
    }
    support(b, 249., 177., 85.);
    block(b, [0., 0., -86.5], [478., 209., 5.], EDGE);
    fan(b, [0., 0., -89.], 44., 16);
    display(b, [-129., 22., -90.], 75.);
    for y in [27., -25.] {
        dmx(b, [-205., y, -90.], 12.5);
    }
    for (y, f) in [
        (32., ([0.012, 0.045, 0.64], 0.)),
        (-29., ([0.65, 0.68, 0.69], 0.)),
    ] {
        shell(b, [185., y, -91.], [44., 41., 5.], 4., f);
        knob(b, [185., y, -93.], REAR, 16., 5., f);
        disc(b, [185., y, -98.4], REAR, 10.8, DARK);
    }
}

/// The silver scanner surround is deliberately off-centre.
pub fn f3200a(b: &mut Batch) {
    shell(b, [0.; 3], [210., 170., 260.], 14., CASE);
    for s in [-1., 1.] {
        shell(b, [0., 0., s * 133.], [214., 174., 8.], 11., EDGE);
        for t in [-1., 1.] {
            for z in [-139., 139.] {
                disc(b, [s * 92., t * 71., z], mul(Z, z.signum()), 4., ALLOY);
            }
            block(b, [s * 75., -96., t * 95.], [24., 24., 24.], DARK);
        }
        for x in [61., 67., 73., 79.] {
            block(b, [s * x, 85., 0.], [2., 3., 245.], DARK);
        }
        for y in [-55., -47., -39., 38., 46.] {
            block(b, [s * 105., y, 0.], [3., 2., 244.], DARK);
        }
        knob(b, [s * 105., 0., 0.], mul(X, s), 17., 27., DARK);
        block(b, [119. * s, 81., 0.], [6., 166., 24.], CASE);
        for i in 0..8 {
            let a = TAU * (i as f32 + 0.5) / 32.;
            let (sin, cos) = a.sin_cos();
            extrusion(
                b,
                [s * (96. + 23. * cos), 164. + 23. * sin, 0.],
                [[s * cos, sin, 0.], [-s * sin, cos, 0.]],
                &[[-3., -2.55], [3., -2.55], [3., 2.55], [-3., 2.55]],
                24.,
                CASE,
            );
        }
    }
    block(b, [0., 187., 0.], [192., 6., 24.], CASE);
    block(b, [0., 190., 0.], [10., 0.6, 9.], DARK);
    let p = [-35., 18., 137.];
    for ends in [
        [[45., 0.], [45., 10.]],
        [[45., 10.], [43., 12.]],
        [[43., 12.], [37., 12.]],
        [[37., 12.], [37., 4.]],
    ] {
        section(b, p, Z, ends, 40, ALLOY);
    }
    section(b, p, Z, [[37., 5.], [0., 5.]], 40, GLASS);
    block(b, [-34., 10., 143.], [54., 47., 2.], DARK);
    block(b, [-23., 27., 145.], [19., 7., 1.], ALLOY);
    knob(b, [-35., 18., 144.], Z, 5., 6.9, GLASS);
    section(b, [-35., 18., 152.], Z, [[4., -1.], [0., 0.]], 16, LIGHT);
    b.0.extend(
        [[46., 10., 139.], [84., 10., 139.], [65., 42., 139.]]
            .map(|v| vertex(mm(v), Z, [0.89, 0.56, 0.01], 0.)),
    );
    tile(b, [65., 26., 139.5], 2.8, 10., DARK);
    tile(b, [65., 16., 139.5], 3., 3., DARK);
    disc(b, [50., 59., 141.], Z, 3., GLASS);
    // Compact model mark, cut from flat strips like the screen-printed face.
    let strokes = [
        (0., 6., 7., 1.5),
        (4., 3., 1.5, 6.),
        (4., -3., 1.5, 6.),
        (0., -6., 7., 1.5),
        (-4., -3., 1.5, 6.),
        (-4., 3., 1.5, 6.),
        (0., 0., 7., 1.5),
    ];
    for (i, glyph) in [0x71, 0x4f, 0x5b, 0x3f, 0x3f, 0x77].into_iter().enumerate() {
        for (j, (x, y, w, h)) in strokes.into_iter().enumerate() {
            if glyph & (1 << j) != 0 {
                tile(
                    b,
                    [(i as f32 - 2.5) * 13. + x, y - 48., 138.],
                    w,
                    h,
                    ([0.58; 3], 0.),
                );
            }
        }
    }
    display(b, [25., 35., -138.], 66.);
    for y in [10., 47.] {
        dmx(b, [-75., y, -139.], 16.);
    }
    for x in [-52., -75.] {
        block(b, [x, -39., -141.], [21., 20., 8.], ALLOY);
        block(b, [x, -39., -146.], [16., 14., 2.], DARK);
    }
    shell(b, [71., -44., -142.], [38., 43., 10.], 3., DARK);
    fan(b, [0., -43., -138.], 27., 8);
}

/// The installed housing is 997 mm. Only its X coordinates
/// are normalized for the rig, including the CAD spacing of the 320 diodes.
pub fn megabar(b: &mut Batch) {
    let start = b.0.len();
    shell(b, [0.; 3], [997., 71.48, 70.], 4., CASE);
    block(b, [0., 0., 35.8], [974., 53., 3.], DARK);
    for s in [-1., 1.] {
        block(b, [s * 494.5, 0., 0.], [8., 71.48, 71.], EDGE);
        for t in [-1., 1.] {
            disc(b, [s * 489., t * 30., 37.], Z, 1.5, ALLOY);
        }
        for y in [19., 24., 29.] {
            block(b, [0., s * y, -35.8], [970., 1.8, 1.5], DARK);
        }
        block(b, [s * 440., 0., -37.5], [27., 18., 7.], DARK);
        for x in [-6., 0., 6.] {
            block(
                b,
                [s * 440. + x, if x == 0. { 4. } else { -3. }, -41.5],
                [1.8, 4., 2.],
                ALLOY,
            );
        }
        dmx(b, [s * 390., 0., -35.], 10.);
        block(b, [s * 425., -43., -15.], [5., 25., 31.], EDGE);
        block(b, [s * 425., -56., -26.], [38., 4., 121.], EDGE);
        for z in [-75., 22.] {
            block(b, [s * 425., -54., z], [7., 0.5, 10.], DARK);
        }
    }
    display(b, [0., 6., -36.5], 34.);
    let pattern = [b"RGBAG", b"BGABR", b"GABRG", b"BRGAB"];
    for (row, colors) in pattern.into_iter().enumerate() {
        for col in 0..80 {
            let x = -478. + 956. * col as f32 / 79.;
            let y = (row as f32 - 1.5) * 11.5;
            let tint = match colors[col % 5] {
                b'R' => [1., 0.01, 0.005],
                b'G' => [0.01, 1., 0.025],
                b'B' => [0.01, 0.045, 1.],
                _ => [1., 0.36, 0.018],
            };
            let p = [x, y, 41.];
            section(b, p, Z, [[5.1, -3.], [0., -3.]], 8, ALLOY);
            section(b, p, Z, [[4.65, -2.8], [0., 0.]], 8, (tint, 4.));
        }
    }
    for v in &mut b.0[start..] {
        v[0] /= 0.997;
    }
}

fn panel(b: &mut Batch, w: f32, h: f32, d: f32, floor: f32) {
    shell(b, [0., 0., -4.], [w, h, 2. * d - 8.], 13., CASE);
    shell(b, [0., 0., d - 9.], [w + 2., h + 2., 10.], 12., EDGE);
    shell(b, [0., 0., d - 3.], [w - 16., h - 16., 4.], 7., DARK);
    support(b, w * 0.5 + 1., floor, 0.);
    for s in [-1., 1.] {
        for t in [-1., 1.] {
            disc(
                b,
                [s * (w * 0.5 - 10.), t * (h * 0.5 - 10.), d - 2.],
                Z,
                2.5,
                ALLOY,
            );
            for i in 0..8 {
                block(
                    b,
                    [s * w * 0.5, t * (h * 0.5 - 42.), i as f32 * 14. - 53.],
                    [1.5, 36., 5.],
                    DARK,
                );
            }
        }
        fan(b, [s * 155., 0., -d], 38., 12);
        dmx(b, [s * 76., 0., -d], 12.);
    }
    display(b, [0., 13., -d - 1.], 62.);
}

/// A continuous flash tube between insulating end caps and folded reflector.
pub fn xenon(b: &mut Batch) {
    panel(b, 504., 235., 74., 190.);
    let flank = [
        [-103., 99.],
        [-72., 84.],
        [-36., 76.],
        [0., 74.],
        [36., 76.],
        [72., 84.],
        [103., 99.],
    ];
    for seg in flank.windows(2) {
        let [[y, z], [y2, z2]] = [seg[0], seg[1]];
        quad(
            b,
            [[-222., y, z], [222., y, z], [222., y2, z2], [-222., y2, z2]],
            ALLOY,
        );
    }
    for s in [-1., 1.] {
        block(b, [s * 230., 0., 86.], [16., 213., 28.], STEEL);
        block(
            b,
            [s * 214., 0., 87.],
            [18., 39., 24.],
            ([0.69, 0.66, 0.59], 0.),
        );
        block(b, [0., s * 105., 86.], [456., 6., 29.], EDGE);
        block(b, [0., s * 64., 102.], [446., 2., 2.], STEEL);
    }
    section(b, [0., 0., 87.], X, [[13., -205.], [13., 205.]], 20, LIGHT);
}

fn reflector(b: &mut Batch, p: V, r: f32, sides: usize) {
    for (r1, z1, r2, z2, f) in [
        (1.15, -0.27, 1.15, -0.07, CASE),
        (1.15, -0.07, 1.10, -0.025, STEEL),
        (1.10, -0.025, 1.04, -0.025, ALLOY),
        (1.04, -0.025, 1., -0.09, DARK),
        (1., -0.09, 0.83, -0.053, ([0.53; 3], 4.)),
        (0.83, -0.053, 0.45, -0.013, ([0.88; 3], 4.)),
        (0.45, -0.013, 0., 0., LIGHT),
    ] {
        section(b, p, Z, [[r * r1, r * z1], [r * r2, r * z2]], sides, f);
    }
}

pub fn blinder4(b: &mut Batch) {
    panel(b, 494., 458., 97., 280.);
    for x in [-116., 116.] {
        for y in [-116., 116.] {
            reflector(b, [x, y, 119.], 93., 32);
            for s in [-1., 1.] {
                for t in [-1., 1.] {
                    disc(b, [x + 95. * s, y + 90. * t, 97.], Z, 3., ALLOY);
                }
            }
        }
    }
}

pub fn matrix(b: &mut Batch) {
    panel(b, 524., 270., 93., 215.);
    for i in 0..8 {
        for j in 0..4 {
            reflector(
                b,
                [(i as f32 - 3.5) * 62., (j as f32 - 1.5) * 62., 98.],
                25.,
                12,
            );
        }
    }
}

/// DMX smoke / haze machine with front brass vapor nozzle, rear cutaway fluid
/// reservoir bottle, side cooling louvers, top carry handle, and hanging yoke.
pub fn smoke(b: &mut Batch) {
    const BRASS: Surface = ([0.62, 0.44, 0.14], 6.);
    const BOTTLE: Surface = ([0.16, 0.20, 0.24], 0.);
    const FLUID: Surface = ([0.04, 0.16, 0.28], 5.);
    const ROCKER: Surface = ([0.88, 0.08, 0.04], 3.);
    const READY: Surface = ([0.08, 0.92, 0.45], 3.);

    // Main rugged steel forward chassis + recessed rear tank cradle.
    shell(b, [0., 0., 28.], [214., 160., 224.], 10., CASE);
    // Lower base tray extending back under the fluid tank bay.
    shell(b, [0., -64., -112.], [214., 32., 76.], 6., EDGE);
    // Front & rear beveled end collars.
    shell(b, [0., 0., 143.], [218., 164., 8.], 11., EDGE);
    for s in [-1., 1.] {
        // Side tank-cage guard walls.
        block(b, [s * 102., -20., -112.], [8., 96., 70.], CASE);
        // Side cooling louver vents along the forward heater housing.
        for i in 0..9 {
            block(
                b,
                [s * 107.5, -28. + i as f32 * 9.5, 42.],
                [2., 4., 118.],
                DARK,
            );
        }
        // Corner front faceplate rivets.
        for t in [-1., 1.] {
            disc(b, [s * 94., t * 68., 147.5], Z, 3.2, ALLOY);
            // Four non-slip rubber floor feet (bottom = -102 mm).
            block(b, [s * 80., -91., t * 104. + 10.], [24., 22., 24.], DARK);
        }
        // Side hanging yoke arms + knurled pivot knobs.
        knob(b, [s * 107., 8., 22.], mul(X, s), 16., 24., DARK);
        block(b, [s * 121., 76., 22.], [6., 144., 26.], EDGE);
    }
    // Top yoke crossbar + folding carry handle on top of the heater cover.
    block(b, [0., 148., 22.], [248., 6., 26.], EDGE);
    block(b, [0., 151.5, 22.], [12., 1., 10.], DARK);
    for s in [-1., 1.] {
        block(b, [s * 48., 92., 58.], [10., 24., 16.], STEEL);
    }
    block(b, [0., 103., 58.], [106., 10., 18.], DARK);

    // Front circular blast cavity, perforated heat-guard collar & machined brass nozzle.
    let nozzle = [0., 4., 147.];
    for ends in [
        [[46., 0.], [46., 8.]],
        [[46., 8.], [42., 11.]],
        [[42., 11.], [38., 11.]],
        [[38., 11.], [38., 2.]],
    ] {
        section(b, nozzle, Z, ends, 32, STEEL);
    }
    section(b, nozzle, Z, [[38., 2.], [0., 2.]], 32, DARK);
    for ends in [
        [[14., 2.], [12., 18.]],
        [[12., 18.], [8., 21.]],
        [[8., 21.], [5., 21.]],
        [[5., 21.], [5., 14.]],
    ] {
        section(b, nozzle, Z, ends, 24, BRASS);
    }
    section(b, nozzle, Z, [[5., 14.], [0., 14.]], 24, DARK);
    // High-temperature amber caution triangle badge next to nozzle.
    b.0.extend(
        [[56., 26., 148.], [86., 26., 148.], [71., 52., 148.]]
            .map(|v| vertex(mm(v), Z, [0.90, 0.54, 0.02], 0.)),
    );
    tile(b, [71., 39., 148.5], 2.5, 9., DARK);
    tile(b, [71., 31., 148.5], 2.6, 2.6, DARK);

    // Translucent frosted polyethylene fog-fluid reservoir bottle with blue fluid fill.
    shell(b, [0., -14., -112.], [152., 66., 60.], 12., FLUID);
    shell(b, [0., 38., -112.], [152., 42., 60.], 12., BOTTLE);
    // Upper bottle shoulder & threaded neck + ribbed black cap.
    block(b, [0., 64., -112.], [44., 12., 44.], BOTTLE);
    block(b, [0., 76., -112.], [48., 14., 48.], DARK);
    // Silicone fluid feed tube arching from cap into the rear pump bulkhead.
    let mut prev = [0., 83., -112.];
    for i in 1..=6 {
        let t = i as f32 / 6.;
        let next = [0., 83. + (t * std::f32::consts::PI).sin() * 14. - t * 28., -112. + t * 30.];
        b.tube(mm(prev), mm(next), 0.004, ALLOY.0, 8);
        prev = next;
    }

    // Rear lower control & I/O panel (DMX XLR in/out, IEC power, red rocker, display).
    for x in [-72., -44.] {
        dmx(b, [x, -64., -150.], 11.);
    }
    block(b, [66., -64., -152.], [26., 18., 6.], DARK);
    block(b, [30., -64., -152.], [18., 12., 4.], ROCKER);
    disc(b, [12., -64., -151.], REAR, 3.5, READY);
    display(b, [-12., -62., -151.], 32.);
}

/// Seiko Giken MM-500S external-tank ultrasonic mist generator.
/// Real dimensions: W 470 × D 240 × H 330 mm body (+ 45° white U-PVC elbow duct).
pub fn mm500s(b: &mut Batch) {
    const NAVY: Surface = ([0.055, 0.140, 0.285], 0.);
    const NAVY_DARK: Surface = ([0.038, 0.100, 0.210], 0.);
    const LID: Surface = ([0.155, 0.168, 0.184], 0.);
    const LATCH: Surface = ([0.205, 0.218, 0.232], 0.);
    const PVC: Surface = ([0.74, 0.76, 0.78], 0.);
    const PVC_SHADE: Surface = ([0.62, 0.64, 0.67], 0.);
    const PLUG_BLUE: Surface = ([0.14, 0.24, 0.62], 0.);
    const SWITCH_RED: Surface = ([0.86, 0.08, 0.05], 3.);
    const LABEL_WHITE: Surface = ([0.76, 0.78, 0.80], 0.);

    // 1. Main deep-navy polyethylene body (W 470 × D 240 × H 262 mm, y = -148..+114).
    // Extruded along Y so corners on X/Z are cleanly rounded.
    let rounded_xz = |hx: f32, hz: f32, r: f32| -> [[f32; 2]; 12] {
        let mut pts = [[0.; 2]; 12];
        let corners = [
            (hx - r, hz - r, 0.),
            (-hx + r, hz - r, std::f32::consts::FRAC_PI_2),
            (-hx + r, -hz + r, std::f32::consts::PI),
            (hx - r, -hz + r, 3. * std::f32::consts::FRAC_PI_2),
        ];
        for (c, (cx, cz, a0)) in corners.into_iter().enumerate() {
            for k in 0..3 {
                let a = a0 + (k as f32) * std::f32::consts::FRAC_PI_2 * 0.5;
                pts[c * 3 + k] = [cx + r * a.cos(), cz + r * a.sin()];
            }
        }
        pts
    };
    let body_prof = rounded_xz(235., 120., 22.);
    extrusion(b, [0., -18., 0.], [X, REAR], &body_prof, 260., NAVY);
    // Molded upper rim flange around the top of the blue tank.
    let rim_prof = rounded_xz(239., 124., 23.);
    extrusion(b, [0., 106., 0.], [X, REAR], &rim_prof, 18., NAVY_DARK);

    // 2. Four corner caster housings + dark rubber roller wheels (bottom = -165 mm).
    for sx in [-1., 1.] {
        for sz in [-1., 1.] {
            let cx = sx * 190.;
            let cz = sz * 82.;
            block(b, [cx, -153., cz], [36., 12., 34.], NAVY_DARK);
            section(
                b,
                [cx, -155., cz],
                Z,
                [[10., -7.], [10., 7.]],
                12,
                DARK,
            );
            section(b, [cx, -155., cz + 7.], Z, [[10., 0.], [0., 0.]], 12, DARK);
            section(b, [cx, -155., cz - 7.], REAR, [[10., 0.], [0., 0.]], 12, DARK);
        }
    }

    // 3. Sculpted two-zone dark-grey top lid (y = +115..+165 mm).
    let lid_prof = rounded_xz(237., 122., 22.);
    extrusion(b, [0., 125., 0.], [X, REAR], &lid_prof, 20., LID);
    // Left raised nozzle deck (x = -232..-14, y = +135..+165).
    let left_deck = rounded_xz(108., 114., 16.);
    extrusion(b, [-123., 150., 0.], [X, REAR], &left_deck, 30., LID);
    // Center stepped bridge + translucent level sensor cap.
    block(b, [12., 143., 0.], [56., 18., 216.], LID);
    section(b, [12., 152., 0.], Y, [[11., 0.], [11., 7.]], 16, LABEL_WHITE);
    section(b, [12., 159., 0.], Y, [[11., 0.], [0., 0.]], 16, GLASS);
    // Right raised deck with molded recessed rectangular storage tray.
    let right_deck = rounded_xz(96., 114., 16.);
    extrusion(b, [134., 146., 0.], [X, REAR], &right_deck, 22., LID);
    // Tray perimeter rim walls rising to y = +165 mm.
    for sz in [-1., 1.] {
        block(b, [134., 160., sz * 92.], [168., 10., 24.], LID);
    }
    for sx in [-1., 1.] {
        block(b, [134. + sx * 76., 160., 0.], [24., 10., 164.], LID);
    }
    block(b, [134., 156.5, 0.], [128., 2., 158.], EDGE);

    // 4. Four heavy-duty grey snap-lock lid latches (2 front, 2 rear) + blue guide ribs.
    for sz in [-1., 1.] {
        for sx in [-1., 1.] {
            let lx = sx * 145.;
            let lz = sz * 123.;
            // Upper hinge shoulder on grey lid.
            block(b, [lx, 134., lz - sz * 2.], [36., 24., 14.], LATCH);
            // Main latch clasp body straddling the blue rim.
            block(b, [lx, 102., lz + sz * 4.], [30., 56., 12.], LATCH);
            // Lower pull lip & catch tab.
            block(b, [lx, 74., lz + sz * 7.], [28., 10., 12.], LID);
            // Flanking molded blue rib guides on the body.
            for gx in [-1., 1.] {
                block(b, [lx + gx * 20., 84., sz * 121.], [5., 66., 6.], NAVY_DARK);
            }
        }
    }

    // 5. Iconic 45° curved white U-PVC elbow mist outlet duct on left top deck.
    let duct_x = -126.;
    let duct_r = 55.;
    let inner_r = 48.;
    // Base collar ring seated into the left grey lid.
    section(b, [duct_x, 162., 0.], Y, [[59., 0.], [59., 40.]], 32, PVC);
    section(b, [duct_x, 202., 0.], Y, [[59., 0.], [duct_r, 4.]], 32, PVC_SHADE);

    // Smooth curved 45° elbow bending toward -X (+Y -> 45° toward -X).
    let bend_cx = duct_x - 108.;
    let bend_cy = 204.;
    let bend_r = 108.;
    let steps = 8usize;
    let sides = 28usize;
    let max_ang = std::f32::consts::FRAC_PI_4;
    let ring_pt = |ang: f32, rad: f32, j: usize| -> (V, V) {
        let (sa, ca) = ang.sin_cos();
        let center = [bend_cx + bend_r * ca, bend_cy + bend_r * sa, 0.];
        let radial_x = [ca, sa, 0.];
        let radial_z = Z;
        let phi = TAU * (j % sides) as f32 / sides as f32;
        let (sp, cp) = phi.sin_cos();
        let n = add(mul(radial_x, cp), mul(radial_z, sp));
        (add(center, mul(n, rad)), n)
    };
    for s in 0..steps {
        let a0 = max_ang * s as f32 / steps as f32;
        let a1 = max_ang * (s + 1) as f32 / steps as f32;
        for j in 0..sides {
            let (p00, n00) = ring_pt(a0, duct_r, j);
            let (p01, n01) = ring_pt(a0, duct_r, j + 1);
            let (p11, n11) = ring_pt(a1, duct_r, j + 1);
            let (p10, n10) = ring_pt(a1, duct_r, j);
            b.0.extend([
                vertex(mm(p00), n00, PVC.0, 0.),
                vertex(mm(p10), n10, PVC.0, 0.),
                vertex(mm(p11), n11, PVC.0, 0.),
                vertex(mm(p00), n00, PVC.0, 0.),
                vertex(mm(p11), n11, PVC.0, 0.),
                vertex(mm(p01), n01, PVC.0, 0.),
            ]);
        }
    }
    // Expanded upper socket bell & hollow dark mist bore at the 45° outlet tip.
    let (sa, ca) = max_ang.sin_cos();
    let tip_center = [bend_cx + bend_r * ca, bend_cy + bend_r * sa, 0.];
    let tip_axis = [-sa, ca, 0.];
    let bell_r = 59.5;
    section(b, tip_center, tip_axis, [[duct_r, 0.], [bell_r, 3.]], 32, PVC_SHADE);
    section(b, tip_center, tip_axis, [[bell_r, 3.], [bell_r, 42.]], 32, PVC);
    section(b, tip_center, tip_axis, [[bell_r, 42.], [inner_r, 42.]], 32, PVC_SHADE);
    section(b, tip_center, tip_axis, [[inner_r, 42.], [inner_r, 12.]], 32, DARK);
    section(b, tip_center, tip_axis, [[inner_r, 12.], [0., 12.]], 32, DARK);

    // 6. Front face (+Z): water-level circular sight glass & MM-500S nameplate plaque.
    let win = [0., 68., 120.];
    section(b, win, Z, [[24., 0.], [24., 5.]], 24, LATCH);
    section(b, win, Z, [[24., 5.], [17., 5.]], 24, LATCH);
    section(b, win, Z, [[17., 4.], [0., 4.]], 24, GLASS);
    // Silver/white & dark-grey two-tone nameplate badge.
    block(b, [0., 6., 121.], [98., 50., 2.], DARK);
    tile(b, [-17., 6., 122.4], 60., 44., LABEL_WHITE);
    tile(b, [30., 6., 122.4], 32., 44., EDGE);
    // Crisp model title bars mimicking the MM-500S label print.
    tile(b, [-16., 16., 122.8], 46., 4., DARK);
    tile(b, [-18., 4., 122.8], 42., 9., DARK);

    // 7. Right side face (+X): blue air-intake duct with steel worm-gear clamp,
    //    illuminated red round power switch, and lower cable gland / drain plug.
    let intake = [235., -52., 0.];
    section(b, intake, X, [[54., 0.], [54., 42.]], 32, NAVY);
    section(b, intake, X, [[54., 42.], [48., 42.]], 32, NAVY_DARK);
    section(b, intake, X, [[48., 42.], [48., 8.]], 32, DARK);
    section(b, intake, X, [[48., 8.], [0., 8.]], 32, DARK);
    // Stainless steel worm-gear hose clamp band + top tension screw block.
    section(b, intake, X, [[56.2, 12.], [56.2, 24.]], 32, ALLOY);
    block(b, [253., 6., 0.], [16., 14., 22.], ALLOY);
    block(b, [253., 6., 14.], [10., 10., 8.], STEEL);
    // Illuminated red round rocker power switch (upper-right).
    let sw = [235., 66., 34.];
    section(b, sw, X, [[15., 0.], [15., 5.]], 18, DARK);
    section(b, sw, X, [[11., 5.], [11., 9.]], 18, SWITCH_RED);
    section(b, sw, X, [[11., 9.], [0., 9.]], 18, SWITCH_RED);
    // Lower-front waterproof cable gland & blue drain cap.
    let gland = [235., -112., 76.];
    section(b, gland, X, [[13., 0.], [13., 8.]], 12, DARK);
    section(b, gland, X, [[9., 8.], [9., 16.]], 12, PLUG_BLUE);
    section(b, gland, X, [[9., 16.], [0., 16.]], 12, PLUG_BLUE);

    // 8. Rear face (-Z): recessed vertical plumbing bay with white Water Inlet
    //    (external tank hose fitting) & dark-grey Overflow Outlet bulkhead nuts.
    block(b, [0., -24., -121.], [72., 166., 4.], NAVY_DARK);
    // Upper Water Inlet (dark hex bulkhead nut + white PVC threaded connector).
    let inlet = [0., 18., -122.];
    section(b, inlet, REAR, [[22., 0.], [22., 10.]], 6, EDGE);
    section(b, inlet, REAR, [[22., 10.], [13., 10.]], 6, EDGE);
    section(b, inlet, REAR, [[13., 10.], [13., 22.]], 16, PVC);
    section(b, inlet, REAR, [[13., 22.], [7., 22.]], 16, PVC_SHADE);
    section(b, inlet, REAR, [[7., 22.], [0., 22.]], 16, DARK);
    // Lower Overflow / Drain Outlet (dark hex bulkhead nut + dark barb fitting).
    let drain = [0., -70., -122.];
    section(b, drain, REAR, [[21., 0.], [21., 10.]], 6, EDGE);
    section(b, drain, REAR, [[21., 10.], [13., 10.]], 6, EDGE);
    section(b, drain, REAR, [[13., 10.], [13., 20.]], 16, DARK);
    section(b, drain, REAR, [[13., 20.], [8., 20.]], 16, EDGE);
    section(b, drain, REAR, [[8., 20.], [0., 20.]], 16, DARK);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn array_meshes_have_valid_faces_mounting_and_emission() {
        for (build, width, floor, face) in [
            (strongpoint as fn(&mut Batch), 0.542, 0.177, 0.09075),
            (f3200a, 0.264, 0.108, 0.152),
            (megabar, 1., 0.058, 0.041),
            (xenon, 0.55, 0.19, 0.100),
            (blinder4, 0.54, 0.28, 0.119),
            (matrix, 0.57, 0.215, 0.098),
            (smoke, 0.262, 0.102, 0.0),
            (mm500s, 0.554, 0.165, 0.0),
        ] {
            let mut b = Batch::default();
            build(&mut b);
            assert!(b.0.len() < 3 * 8500);
            let mut bounds = [0_f32; 3];
            for tri in b.0.chunks_exact(3) {
                let [p, q, r] = [0, 1, 2].map(|i| [tri[i][0], tri[i][1], tri[i][2]]);
                assert!(cross(sub(q, p), sub(r, p)).iter().any(|x| x.abs() > 1e-12));
                for v in tri {
                    assert!(v.iter().all(|x| x.is_finite()));
                    assert!((v[3].hypot(v[4]).hypot(v[5]) - 1.).abs() < 1e-4);
                    bounds[0] = bounds[0].max(2. * v[0].abs());
                    bounds[1] = bounds[1].max(-v[1]);
                    if v[9] == 4. {
                        bounds[2] = bounds[2].max(v[2]);
                    }
                }
            }
            for (actual, expected) in bounds.into_iter().zip([width, floor, face]) {
                assert!((actual - expected).abs() < 1e-5, "{actual} vs {expected}");
            }
        }
    }

    #[test]
    fn grids_match_the_smd_and_rgba_counts() {
        let mut b = Batch::default();
        strongpoint(&mut b);
        assert_eq!(b.0.iter().filter(|v| v[9] == 4.).count(), 960 * 6);
        b.0.clear();
        megabar(&mut b);
        let mut counts = [0; 4];
        for v in b.0.iter().filter(|v| v[9] == 4.) {
            let k = if v[8] == 1. {
                2
            } else if v[7] == 1. {
                1
            } else if v[7] > 0.2 {
                3
            } else {
                0
            };
            counts[k] += 1;
        }
        assert_eq!(counts, [64, 96, 96, 64].map(|n| n * 8 * 3));
    }
}
