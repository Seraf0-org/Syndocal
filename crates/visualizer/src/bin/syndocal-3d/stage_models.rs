//! Detailed procedural stage decks, risers, LED walls, pleated drapes and FOH props.
//! All helpers work in local stage-object coordinates (metres, Y up) and transform
//! into world space via an explicit orthonormal local frame.
use crate::geometry::*;
use std::f32::consts::TAU;

const Y: V = [0., 1., 0.];
const DECK_TOP: V = [0.155, 0.160, 0.170];
const DECK_UNDER: V = [0.036, 0.041, 0.050];
const ALUM_EDGE: V = [0.30, 0.34, 0.38];
const ALUM_LEG: V = [0.42, 0.46, 0.50];
const ALUM_BRACE: V = [0.48, 0.52, 0.56];
const RUBBER: V = [0.020, 0.024, 0.030];
const DARK_METAL: V = [0.055, 0.064, 0.078];
const STEEL_TRIM: V = [0.22, 0.25, 0.29];
const FABRIC: V = [0.015, 0.017, 0.024];

/// Local-to-world transform for an axis-aligned object rotated by `angle` around Y.
pub struct Frame {
    pub origin: V,
    pub u: V,
    pub v: V,
    pub angle: f32,
}

impl Frame {
    pub fn new(origin: V, angle: f32) -> Self {
        let (s, c) = angle.sin_cos();
        Self {
            origin,
            u: [c, 0., s],
            v: [-s, 0., c],
            angle,
        }
    }
    #[inline]
    pub fn pt(&self, x: f32, y: f32, z: f32) -> V {
        add(
            self.origin,
            add([0., y, 0.], add(mul(self.u, x), mul(self.v, z))),
        )
    }
    #[inline]
    pub fn block(&self, mesh: &mut Batch, center: V, size: V, color: V, mat: f32) {
        mesh.block(
            self.pt(center[0], center[1], center[2]),
            size,
            color,
            mat,
            self.angle,
        );
    }
    #[inline]
    pub fn quad(&self, mesh: &mut Batch, pts: [V; 4], color: V, mat: f32) {
        let w = pts.map(|p| self.pt(p[0], p[1], p[2]));
        let n = unit(cross(sub(w[1], w[0]), sub(w[3], w[0])));
        mesh.quad(w, n, color, mat);
    }
    #[inline]
    pub fn tube(&self, mesh: &mut Batch, a: V, b: V, r: f32, color: V, mat: f32, steps: u32) {
        mesh.tube_mat(
            self.pt(a[0], a[1], a[2]),
            self.pt(b[0], b[1], b[2]),
            r,
            color,
            mat,
            steps,
        );
    }
}

/// IntelliStage-style modular accordion folding stage / riser.
///
/// Features 1 m × 1 m modular decks with textured dark top surfaces, brushed silver
/// aluminum perimeter extrusions, corner interlocking clips, twin adjacent module legs
/// with black molded rubber feet, and collapsible aluminum X-bracing scissor lattices
/// that adapt naturally to any height (e.g. 50 cm low stage or 80–100 cm tall stage).
pub fn accordion_deck(
    mesh: &mut Batch,
    frame: &Frame,
    w: f32,
    d: f32,
    y_bottom: f32,
    y_top: f32,
    tint: Option<V>,
) {
    let height = (y_top - y_bottom).max(0.05);
    let deck_t = 0.036_f32.min(height * 0.45);
    let deck_bot = y_top - deck_t;

    // Tile cleanly into ~1 m × 1 m modular platforms (avoiding narrow slivers).
    let nx = (w / 1.0).round().clamp(1., 32.) as usize;
    let nz = (d / 1.0).round().clamp(1., 32.) as usize;
    let tw = w / nx as f32;
    let td = d / nz as f32;
    let gap = 0.006_f32.min(tw.min(td) * 0.04);
    let rim_w = 0.012_f32.min(tw.min(td) * 0.06);

    // Subtle charcoal deck top color (material = 1.0 preserves beam reflections & grain).
    let top_col = tint.map_or(DECK_TOP, |t| [
        (DECK_TOP[0] * 0.78 + t[0] * 0.06).clamp(0.05, 0.32),
        (DECK_TOP[1] * 0.78 + t[1] * 0.06).clamp(0.05, 0.32),
        (DECK_TOP[2] * 0.78 + t[2] * 0.06).clamp(0.05, 0.32),
    ]);

    let large_stage = nx * nz > 40;
    let leg_h = (deck_bot - y_bottom).max(0.);
    let has_scissor = leg_h >= 0.14;
    let foot_h = 0.020_f32.min(leg_h * 0.25);
    let cap_h = 0.018_f32.min(leg_h * 0.25);

    for ix in 0..nx {
        let cx = -w * 0.5 + (ix as f32 + 0.5) * tw;
        for iz in 0..nz {
            let cz = -d * 0.5 + (iz as f32 + 0.5) * td;
            let pw = (tw - gap).max(0.02);
            let pd = (td - gap).max(0.02);
            let id = (pd - rim_w * 2.).max(0.01);

            // 1. Modular deck top surface (covers full tile top like real carpet/TuffCoat
            //    platforms, leaving only a thin dark 6mm seam between adjacent 1m modules).
            let x0 = cx - pw * 0.5;
            let x1 = cx + pw * 0.5;
            let z0 = cz - pd * 0.5;
            let z1 = cz + pd * 0.5;
            // Top textured deck panel (normal +Y).
            let tq = [
                frame.pt(x0, y_top, z1),
                frame.pt(x1, y_top, z1),
                frame.pt(x1, y_top, z0),
                frame.pt(x0, y_top, z0),
            ];
            mesh.quad(tq, Y, top_col, 1.);
            // Underside panel (normal -Y).
            let bq = [
                frame.pt(x0, deck_bot, z0),
                frame.pt(x1, deck_bot, z0),
                frame.pt(x1, deck_bot, z1),
                frame.pt(x0, deck_bot, z1),
            ];
            mesh.quad(bq, mul(Y, -1.), DECK_UNDER, 0.);

            // 2. Brushed aluminum extruded perimeter edge frame tucked 3mm under the top
            //    surface so outer sides show crisp silver extrusions without glowing top grid lines.
            let rim_h = (deck_t - 0.003).max(0.012);
            let mid_y = deck_bot + rim_h * 0.5;
            for s in [-1., 1.] {
                frame.block(
                    mesh,
                    [cx, mid_y, cz + s * (pd - rim_w) * 0.5],
                    [pw, rim_h, rim_w],
                    ALUM_EDGE,
                    6.,
                );
                frame.block(
                    mesh,
                    [cx + s * (pw - rim_w) * 0.5, mid_y, cz],
                    [rim_w, rim_h, id],
                    ALUM_EDGE,
                    6.,
                );
            }

            // 3. Outer-edge interlock latch plates & black corner brackets on exposed borders.
            let edge_x = ix == 0 || ix + 1 == nx;
            let edge_z = iz == 0 || iz + 1 == nz;
            if edge_z {
                let s = if iz == 0 { -1. } else { 1. };
                let ez = cz + s * (pd * 0.5 + 0.002);
                // Center interlock badge plate (visible on outer deck rim in reference photo).
                frame.block(
                    mesh,
                    [cx, mid_y - 0.002, ez],
                    [(pw * 0.14).clamp(0.05, 0.14), deck_t * 0.42, 0.005],
                    RUBBER,
                    0.,
                );
                // Corner black protector caps.
                for cx_s in [-1., 1.] {
                    frame.block(
                        mesh,
                        [cx + cx_s * (pw * 0.5 - 0.025), mid_y, ez],
                        [0.048, deck_t * 0.72, 0.006],
                        RUBBER,
                        0.,
                    );
                }
            }
            if edge_x {
                let s = if ix == 0 { -1. } else { 1. };
                let ex = cx + s * (pw * 0.5 + 0.002);
                frame.block(
                    mesh,
                    [ex, mid_y - 0.002, cz],
                    [0.005, deck_t * 0.42, (pd * 0.14).clamp(0.05, 0.14)],
                    RUBBER,
                    0.,
                );
                for cz_s in [-1., 1.] {
                    frame.block(
                        mesh,
                        [ex, mid_y, cz + cz_s * (pd * 0.5 - 0.025)],
                        [0.006, deck_t * 0.72, 0.048],
                        RUBBER,
                        0.,
                    );
                }
            }

            // 4. Collapsible aluminum accordion riser structure underneath this module.
            if leg_h <= 0.015 {
                continue;
            }
            // Keep full 2x2 scissor detail on outer 2 rows; use 1x1 grid deep inside huge stages.
            let perimeter_depth = ix.min(nx - 1 - ix).min(iz).min(nz - 1 - iz);
            let sub_x = if large_stage && perimeter_depth >= 2 {
                1
            } else if tw >= 0.70 {
                2
            } else {
                1
            };
            let sub_z = if large_stage && perimeter_depth >= 2 {
                1
            } else if td >= 0.70 {
                2
            } else {
                1
            };
            let inset_x = 0.028_f32.min(pw * 0.12);
            let inset_z = 0.028_f32.min(pd * 0.12);
            let span_x = (pw - 2. * inset_x).max(0.02);
            let span_z = (pd - 2. * inset_z).max(0.02);
            let gx = |i: usize| cx - span_x * 0.5 + span_x * (i as f32 / sub_x as f32);
            let gz = |j: usize| cz - span_z * 0.5 + span_z * (j as f32 / sub_z as f32);

            let leg_r = 0.0085_f32.min(leg_h * 0.04);
            let brace_r = 0.0062_f32.min(leg_h * 0.032);
            let y_lo = y_bottom + foot_h;
            let y_hi = deck_bot - cap_h;
            let brace_lo = y_bottom + foot_h + 0.010;
            let brace_hi = (deck_bot - cap_h - 0.008).max(brace_lo + 0.02);
            let sides = if large_stage && perimeter_depth >= 1 {
                4
            } else {
                6
            };

            // Vertical aluminum legs, black rubber foot caps, and black top receiver sockets.
            for i in 0..=sub_x {
                let lx = gx(i);
                for j in 0..=sub_z {
                    let lz = gz(j);
                    // Vertical aluminum upright leg.
                    frame.tube(
                        mesh,
                        [lx, y_lo, lz],
                        [lx, y_hi, lz],
                        leg_r,
                        ALUM_LEG,
                        6.,
                        sides,
                    );
                    // Molded black rubber foot pad sitting flush on y_bottom.
                    frame.block(
                        mesh,
                        [lx, y_bottom + foot_h * 0.5, lz],
                        [0.030, foot_h, 0.030],
                        RUBBER,
                        0.,
                    );
                    // Black top socket/coupler locked to the deck underside.
                    frame.block(
                        mesh,
                        [lx, deck_bot - cap_h * 0.5, lz],
                        [0.028, cap_h, 0.028],
                        RUBBER,
                        0.,
                    );
                }
            }

            // Diagonal X-bracing aluminum scissor tubes along X bays and Z bays.
            if has_scissor {
                let offset = brace_r * 0.65;
                // X-oriented bays (visible on front & rear faces).
                for j in 0..=sub_z {
                    let lz = gz(j);
                    for i in 0..sub_x {
                        let xa = gx(i);
                        let xb = gx(i + 1);
                        // Slight z-offset keeps the two scissor arms clean without z-fighting.
                        frame.tube(
                            mesh,
                            [xa, brace_lo, lz - offset],
                            [xb, brace_hi, lz - offset],
                            brace_r,
                            ALUM_BRACE,
                            6.,
                            4,
                        );
                        frame.tube(
                            mesh,
                            [xa, brace_hi, lz + offset],
                            [xb, brace_lo, lz + offset],
                            brace_r,
                            ALUM_BRACE,
                            6.,
                            4,
                        );
                        // Central scissor pivot hub on outer visible faces.
                        if perimeter_depth == 0 && (j == 0 || j == sub_z) {
                            frame.block(
                                mesh,
                                [(xa + xb) * 0.5, (brace_lo + brace_hi) * 0.5, lz],
                                [0.018, 0.018, offset * 2. + brace_r * 2.2],
                                DARK_METAL,
                                6.,
                            );
                        }
                    }
                }
                // Z-oriented bays (visible on left & right faces).
                for i in 0..=sub_x {
                    let lx = gx(i);
                    for j in 0..sub_z {
                        let za = gz(j);
                        let zb = gz(j + 1);
                        frame.tube(
                            mesh,
                            [lx - offset, brace_lo, za],
                            [lx - offset, brace_hi, zb],
                            brace_r,
                            ALUM_BRACE,
                            6.,
                            4,
                        );
                        frame.tube(
                            mesh,
                            [lx + offset, brace_hi, za],
                            [lx + offset, brace_lo, zb],
                            brace_r,
                            ALUM_BRACE,
                            6.,
                            4,
                        );
                        if perimeter_depth == 0 && (i == 0 || i == sub_x) {
                            frame.block(
                                mesh,
                                [lx, (brace_lo + brace_hi) * 0.5, (za + zb) * 0.5],
                                [offset * 2. + brace_r * 2.2, 0.018, 0.018],
                                DARK_METAL,
                                6.,
                            );
                        }
                    }
                }
            } else {
                // Very low stage (< 14 cm): horizontal tie bars between adjacent legs.
                let mid_leg = (y_lo + y_hi) * 0.5;
                for j in 0..=sub_z {
                    frame.tube(
                        mesh,
                        [gx(0), mid_leg, gz(j)],
                        [gx(sub_x), mid_leg, gz(j)],
                        brace_r,
                        ALUM_BRACE,
                        6.,
                        4,
                    );
                }
                for i in 0..=sub_x {
                    frame.tube(
                        mesh,
                        [gx(i), mid_leg, gz(0)],
                        [gx(i), mid_leg, gz(sub_z)],
                        brace_r,
                        ALUM_BRACE,
                        6.,
                        4,
                    );
                }
            }
        }
    }
}

/// Traditional black-skirted stage or riser deck with brushed aluminum nosing lip,
/// modular deck seams, pleated perimeter fabric skirt, and corner bumper guards.
pub fn skirted_deck(
    mesh: &mut Batch,
    frame: &Frame,
    w: f32,
    d: f32,
    y_bottom: f32,
    y_top: f32,
    tint: Option<V>,
) {
    let height = (y_top - y_bottom).max(0.05);
    let lip_h = 0.044_f32.min(height * 0.5);
    let col = tint.map_or([0.052, 0.064, 0.088], |t| {
        add([0.045, 0.058, 0.082], mul(t, 0.085))
    });

    // Recessed solid inner core.
    frame.block(
        mesh,
        [0., (y_top + y_bottom) * 0.5, 0.],
        [(w - 0.03).max(0.02), height, (d - 0.03).max(0.02)],
        col,
        1.,
    );
    // Full-size top surface (material = 1.0).
    let tq = [
        frame.pt(-w * 0.5, y_top, d * 0.5),
        frame.pt(w * 0.5, y_top, d * 0.5),
        frame.pt(w * 0.5, y_top, -d * 0.5),
        frame.pt(-w * 0.5, y_top, -d * 0.5),
    ];
    mesh.quad(tq, Y, col, 1.);

    // Brushed aluminum perimeter nosing trim + fastener studs.
    let lip_y = y_top - lip_h * 0.5;
    for s in [-1., 1.] {
        frame.block(
            mesh,
            [0., lip_y, s * (d * 0.5 + 0.008)],
            [w + 0.024, lip_h, 0.018],
            ALUM_EDGE,
            6.,
        );
        frame.block(
            mesh,
            [s * (w * 0.5 + 0.008), lip_y, 0.],
            [0.018, lip_h, d + 0.024],
            ALUM_EDGE,
            6.,
        );
        // Dark rubber corner bumpers.
        for t in [-1., 1.] {
            frame.block(
                mesh,
                [s * (w * 0.5 + 0.010), lip_y, t * (d * 0.5 + 0.010)],
                [0.036, lip_h + 0.004, 0.036],
                RUBBER,
                0.,
            );
        }
    }

    // Pleated matte-black fabric skirt hanging around all 4 sides below the metal lip.
    let skirt_top = y_top - lip_h;
    if skirt_top - y_bottom > 0.04 {
        let wave_amp = 0.011;
        // Front & back faces (along X).
        let steps_x = (w * 10.).ceil().clamp(8., 120.) as usize;
        for &sz in &[-1., 1.] {
            let z_base = sz * (d * 0.5 - 0.004);
            for i in 0..steps_x {
                let x0 = -w * 0.5 + w * (i as f32 / steps_x as f32);
                let x1 = -w * 0.5 + w * ((i + 1) as f32 / steps_x as f32);
                let dz0 = sz * wave_amp * (x0 * 24.).sin();
                let dz1 = sz * wave_amp * (x1 * 24.).sin();
                let pts = if sz > 0. {
                    [
                        [x0, y_bottom, z_base + dz0],
                        [x1, y_bottom, z_base + dz1],
                        [x1, skirt_top, z_base + dz1 * 0.5],
                        [x0, skirt_top, z_base + dz0 * 0.5],
                    ]
                } else {
                    [
                        [x1, y_bottom, z_base + dz1],
                        [x0, y_bottom, z_base + dz0],
                        [x0, skirt_top, z_base + dz0 * 0.5],
                        [x1, skirt_top, z_base + dz1 * 0.5],
                    ]
                };
                frame.quad(mesh, pts, FABRIC, 0.);
            }
        }
        // Left & right faces (along Z).
        let steps_z = (d * 10.).ceil().clamp(8., 120.) as usize;
        for &sx in &[-1., 1.] {
            let x_base = sx * (w * 0.5 - 0.004);
            for i in 0..steps_z {
                let z0 = -d * 0.5 + d * (i as f32 / steps_z as f32);
                let z1 = -d * 0.5 + d * ((i + 1) as f32 / steps_z as f32);
                let dx0 = sx * wave_amp * (z0 * 24.).sin();
                let dx1 = sx * wave_amp * (z1 * 24.).sin();
                let pts = if sx > 0. {
                    [
                        [x_base + dx1, y_bottom, z1],
                        [x_base + dx0, y_bottom, z0],
                        [x_base + dx0 * 0.5, skirt_top, z0],
                        [x_base + dx1 * 0.5, skirt_top, z1],
                    ]
                } else {
                    [
                        [x_base + dx0, y_bottom, z0],
                        [x_base + dx1, y_bottom, z1],
                        [x_base + dx1 * 0.5, skirt_top, z1],
                        [x_base + dx0 * 0.5, skirt_top, z0],
                    ]
                };
                frame.quad(mesh, pts, FABRIC, 0.);
            }
        }
    }
}

/// Pro 500 mm × 500 mm modular rental LED video wall with cabinet grid, bezel,
/// die-cast rear power/data boxes, quick-locks, and ground-stack or flown support.
pub fn led_screen(
    mesh: &mut Batch,
    frame: &Frame,
    w: f32,
    d: f32,
    y_bottom: f32,
    y_top: f32,
    floor_y: f32,
    tint: Option<V>,
) {
    let h = (y_top - y_bottom).max(0.2);
    let thick = d.clamp(0.065, 0.14);
    let half_z = thick * 0.5;
    let cy = (y_bottom + y_top) * 0.5;

    let cols = (w / 0.5).round().clamp(1., 32.) as usize;
    let rows = (h / 0.5).round().clamp(1., 18.) as usize;
    let cw = w / cols as f32;
    let ch = h / rows as f32;

    // Subtle matte-black LED diode surface (retains a dark professional tint if colored).
    let diode_col = tint.map_or([0.022, 0.028, 0.038], |t| [
        0.020 + t[0] * 0.045,
        0.024 + t[1] * 0.055,
        0.032 + t[2] * 0.065,
    ]);
    let bezel_col = DARK_METAL;
    let cab_frame = [0.16, 0.185, 0.215];
    let psu_col = [0.035, 0.042, 0.052];
    let status_led = [0.08, 0.92, 0.45];

    // Main cabinet chassis body.
    frame.block(mesh, [0., cy, 0.], [w, h, thick * 0.72], [0.028, 0.033, 0.042], 0.);

    // Slim perimeter extruded aluminum outer bezel (front & sides).
    let bezel = 0.024;
    for s in [-1., 1.] {
        frame.block(
            mesh,
            [0., cy + s * (h * 0.5 + bezel * 0.5), 0.],
            [w + bezel * 2., bezel, thick + 0.01],
            bezel_col,
            6.,
        );
        frame.block(
            mesh,
            [s * (w * 0.5 + bezel * 0.5), cy, 0.],
            [bezel, h, thick + 0.01],
            bezel_col,
            6.,
        );
    }

    // Front 500x500mm LED module tiles with crisp seams & rear die-cast cabinet hardware.
    let seam = 0.005;
    let front_z = half_z;
    let rear_z = -half_z;
    for col in 0..cols {
        let cx = -w * 0.5 + (col as f32 + 0.5) * cw;
        for row in 0..rows {
            let rcy = y_bottom + (row as f32 + 0.5) * ch;
            // Front LED panel tile (slight checker luminance variation like real LED cabinets).
            let shade = if (col + row) % 2 == 0 { 1.0 } else { 0.94 };
            let tile_c = mul(diode_col, shade);
            let x0 = cx - (cw - seam) * 0.5;
            let x1 = cx + (cw - seam) * 0.5;
            let y0 = rcy - (ch - seam) * 0.5;
            let y1 = rcy + (ch - seam) * 0.5;
            frame.quad(
                mesh,
                [
                    [x0, y0, front_z],
                    [x1, y0, front_z],
                    [x1, y1, front_z],
                    [x0, y1, front_z],
                ],
                tile_c,
                0.,
            );

            // Rear die-cast aluminum cabinet perimeter bars + cross-rib + central PSU/receiver box.
            let bar = 0.022_f32.min(cw.min(ch) * 0.12);
            let bz = rear_z - 0.004;
            for s in [-1., 1.] {
                frame.block(
                    mesh,
                    [cx, rcy + s * (ch * 0.5 - bar * 0.5 - 0.003), bz],
                    [cw - 0.008, bar, 0.016],
                    cab_frame,
                    6.,
                );
                frame.block(
                    mesh,
                    [cx + s * (cw * 0.5 - bar * 0.5 - 0.003), rcy, bz],
                    [bar, ch - 0.008, 0.016],
                    cab_frame,
                    6.,
                );
            }
            // Central power/data box + silver quick-lock latch + status LED.
            let box_w = (cw * 0.34).clamp(0.08, 0.19);
            let box_h = (ch * 0.44).clamp(0.10, 0.24);
            frame.block(
                mesh,
                [cx, rcy, rear_z - 0.018],
                [box_w, box_h, 0.028],
                psu_col,
                0.,
            );
            // Status pilot LED on the power box.
            frame.block(
                mesh,
                [cx + box_w * 0.28, rcy + box_h * 0.25, rear_z - 0.034],
                [0.010, 0.010, 0.004],
                status_led,
                3.,
            );
            // Quick-lock lever on top seam.
            frame.block(
                mesh,
                [cx, rcy + ch * 0.5 - 0.014, rear_z - 0.015],
                [0.044, 0.014, 0.014],
                ALUM_EDGE,
                6.,
            );
        }
    }

    // Structural support: Ground-stack rear A-frame ladders if resting on deck/floor,
    // or top aluminum flying header bumper bar with shackles if flown above the floor.
    let grounded = (y_bottom - floor_y).abs() <= 0.12;
    if grounded {
        let supports = ((w / 1.45).round() as usize).clamp(2, 10);
        let reach = (h * 0.30).clamp(0.55, 1.15);
        let top_attach = y_bottom + h * 0.84;
        let mid_attach = y_bottom + h * 0.44;
        // Horizontal rear steel locking bars connecting the A-frames across the wall.
        for &hy in &[mid_attach, top_attach] {
            frame.tube(
                mesh,
                [-w * 0.46, hy, rear_z - 0.045],
                [w * 0.46, hy, rear_z - 0.045],
                0.016,
                ALUM_EDGE,
                6.,
                6,
            );
        }
        // Bottom aluminum ground-stack base header bar along the bottom edge of the LED wall.
        frame.block(
            mesh,
            [0., y_bottom + 0.025, 0.],
            [w + 0.04, 0.05, thick + 0.05],
            STEEL_TRIM,
            6.,
        );
        for i in 0..supports {
            let t = if supports == 1 {
                0.
            } else {
                i as f32 / (supports - 1) as f32 - 0.5
            };
            let sx = t * (w * 0.84);
            let z_wall = rear_z - 0.045;
            let z_back = rear_z - reach;
            // Ground outrigger foot rail extending behind the LED wall.
            frame.block(
                mesh,
                [sx, y_bottom + 0.022, (z_wall + z_back) * 0.5],
                [0.052, 0.044, reach + 0.08],
                STEEL_TRIM,
                6.,
            );
            // Rubber leveling feet at rear & front of outrigger.
            for &fz in &[z_back - 0.02, z_wall + 0.08] {
                frame.block(
                    mesh,
                    [sx, y_bottom + 0.010, fz],
                    [0.075, 0.020, 0.075],
                    RUBBER,
                    0.,
                );
            }
            // Steel ballast weight blocks on the rear outrigger bar.
            frame.block(
                mesh,
                [sx, y_bottom + 0.078, z_back + 0.16],
                [0.20, 0.068, 0.24],
                DARK_METAL,
                0.,
            );
            // Vertical rear aluminum spine + diagonal A-frame brace struts.
            frame.tube(
                mesh,
                [sx, y_bottom + 0.04, z_wall],
                [sx, top_attach, z_wall],
                0.018,
                ALUM_LEG,
                6.,
                6,
            );
            frame.tube(
                mesh,
                [sx, y_bottom + 0.04, z_back],
                [sx, top_attach, z_wall],
                0.016,
                ALUM_LEG,
                6.,
                6,
            );
            frame.tube(
                mesh,
                [sx, y_bottom + 0.04, (z_wall + z_back) * 0.5],
                [sx, mid_attach, z_wall],
                0.013,
                ALUM_BRACE,
                6.,
                6,
            );
        }
    } else {
        // Flown LED wall: top aluminum bumper beam + rigging shackles.
        frame.block(
            mesh,
            [0., y_top + 0.055, 0.],
            [w + 0.06, 0.068, thick + 0.04],
            STEEL_TRIM,
            6.,
        );
        let picks = ((w / 1.8).round() as usize).clamp(2, 8);
        for i in 0..picks {
            let t = i as f32 / (picks - 1).max(1) as f32 - 0.5;
            let px = t * (w * 0.82);
            frame.block(
                mesh,
                [px, y_top + 0.115, 0.],
                [0.028, 0.055, 0.055],
                ALUM_EDGE,
                6.,
            );
        }
    }
}

/// Double-sided pleated theatrical curtain / drape hanging from an aluminum pipe batten.
pub fn pleated_drape(
    mesh: &mut Batch,
    frame: &Frame,
    w: f32,
    d: f32,
    y_bottom: f32,
    y_top: f32,
    tint: Option<V>,
) {
    let h = (y_top - y_bottom).max(0.2);
    let col = tint.map_or(FABRIC, |t| mul(t, 0.14));
    let pipe_y = y_top + 0.018;

    // Top aluminum pipe batten + end caps.
    frame.tube(
        mesh,
        [-w * 0.5 - 0.05, pipe_y, 0.],
        [w * 0.5 + 0.05, pipe_y, 0.],
        0.022,
        ALUM_EDGE,
        6.,
        10,
    );
    for s in [-1., 1.] {
        frame.block(
            mesh,
            [s * (w * 0.5 + 0.055), pipe_y, 0.],
            [0.014, 0.048, 0.048],
            RUBBER,
            0.,
        );
    }

    // Hanging tie loops along the pipe batten.
    let ties = (w / 0.35).round().clamp(2., 36.) as usize;
    for i in 0..=ties {
        let tx = -w * 0.5 + w * (i as f32 / ties as f32);
        frame.block(mesh, [tx, pipe_y - 0.012, 0.], [0.016, 0.052, 0.050], RUBBER, 0.);
    }

    // Continuous double-sided vertical sinusoidal pleats (front + back faces offset by 6 mm).
    let segs = (w * 18.).ceil().clamp(16., 180.) as usize;
    let amp = (d * 0.55).clamp(0.032, 0.095);
    let thick = 0.008;
    let freq = 14.5;
    let wave = |x: f32, y_frac: f32| {
        let spread = 0.72 + 0.28 * (1. - y_frac);
        spread * (amp * (x * freq).sin() + amp * 0.32 * (x * 4.7 + 0.8).sin())
    };
    let v_bands = 2;
    for i in 0..segs {
        let x0 = -w * 0.5 + w * (i as f32 / segs as f32);
        let x1 = -w * 0.5 + w * ((i + 1) as f32 / segs as f32);
        for b in 0..v_bands {
            let f0 = b as f32 / v_bands as f32;
            let f1 = (b + 1) as f32 / v_bands as f32;
            let y0 = y_bottom + h * f0;
            let y1 = y_bottom + h * f1;
            let z00 = wave(x0, f0);
            let z10 = wave(x1, f0);
            let z01 = wave(x0, f1);
            let z11 = wave(x1, f1);
            // Front pleated face (+Z).
            frame.quad(
                mesh,
                [
                    [x0, y0, z00 + thick],
                    [x1, y0, z10 + thick],
                    [x1, y1, z11 + thick],
                    [x0, y1, z01 + thick],
                ],
                col,
                0.,
            );
            // Rear pleated face (-Z) so reverse orbits never see an empty back.
            frame.quad(
                mesh,
                [
                    [x1, y0, z10 - thick],
                    [x0, y0, z00 - thick],
                    [x0, y1, z01 - thick],
                    [x1, y1, z11 - thick],
                ],
                col,
                0.,
            );
        }
    }
}

/// Midas M32R LIVE digital mixing console on a folding tubular steel stand.
/// Auto-selected for Risers labeled M32R / X32 / Mixer / Console / FOH / 卓.
pub fn mixing_console(
    mesh: &mut Batch,
    frame: &Frame,
    w: f32,
    d: f32,
    y_bottom: f32,
    y_top: f32,
) {
    // Ergonomic console deck height (default ~0.78 m above floor if riser height is low).
    let stand_h = (y_top - y_bottom).max(0.74).min(1.25);
    let cw = w.clamp(0.46, 1.35);
    let cd = d.clamp(0.48, 0.85);
    let deck_y = y_bottom + stand_h;

    let body = [0.036, 0.042, 0.052];
    let surface = [0.022, 0.026, 0.034];
    let cheek = [0.46, 0.50, 0.55];
    let fader_cap = [0.68, 0.72, 0.76];
    let tft = [0.06, 0.56, 0.90];
    let scribble_a = [0.10, 0.74, 0.88];
    let scribble_b = [0.92, 0.58, 0.12];
    let mute_red = [0.85, 0.10, 0.08];

    // 1. Sturdy black steel double-X / 4-post folding keyboard/console stand.
    let lx = cw * 0.44;
    let lz = cd * 0.42;
    let r = 0.015;
    for sx in [-1., 1.] {
        // Horizontal bottom runner bar + rubber end caps.
        frame.tube(
            mesh,
            [sx * lx, y_bottom + 0.022, -lz * 1.1],
            [sx * lx, y_bottom + 0.022, lz * 1.1],
            r,
            DARK_METAL,
            0.,
            8,
        );
        for sz in [-1., 1.] {
            frame.block(
                mesh,
                [sx * lx, y_bottom + 0.016, sz * lz * 1.1],
                [0.042, 0.032, 0.042],
                RUBBER,
                0.,
            );
        }
        // Top console cradle rail.
        frame.tube(
            mesh,
            [sx * lx, deck_y - 0.015, -lz],
            [sx * lx, deck_y - 0.015, lz],
            r * 0.9,
            RUBBER,
            0.,
            8,
        );
        // Crossing X-legs on left and right sides.
        frame.tube(
            mesh,
            [sx * lx, y_bottom + 0.025, -lz * 0.92],
            [sx * lx, deck_y - 0.015, lz * 0.85],
            r * 0.88,
            DARK_METAL,
            0.,
            8,
        );
        frame.tube(
            mesh,
            [sx * lx, y_bottom + 0.025, lz * 0.92],
            [sx * lx, deck_y - 0.015, -lz * 0.85],
            r * 0.88,
            DARK_METAL,
            0.,
            8,
        );
    }
    // Central horizontal cross-brace tying left and right X-frames together.
    frame.tube(
        mesh,
        [-lx, y_bottom + stand_h * 0.48, 0.],
        [lx, y_bottom + stand_h * 0.48, 0.],
        r,
        STEEL_TRIM,
        6.,
        8,
    );

    // 2. Sculpted Midas M32R console chassis (sloped lower front, higher rear meter bridge).
    let front_h = 0.068;
    let rear_h = 0.195;
    let zf = cd * 0.5;
    let zr = -cd * 0.5;
    let xh = cw * 0.5;

    // Lower base pan & padded front armrest bolster.
    frame.block(
        mesh,
        [0., deck_y + front_h * 0.45, 0.],
        [cw - 0.026, front_h * 0.9, cd - 0.02],
        body,
        0.,
    );
    frame.block(
        mesh,
        [0., deck_y + front_h * 0.72, zf - 0.028],
        [cw - 0.024, 0.036, 0.056],
        RUBBER,
        0.,
    );

    // Sloped main control deck wedge (from front armrest up to rear hood).
    let z_deck_front = zf - 0.055;
    let y_deck_front = deck_y + front_h;
    let z_deck_rear = zr + 0.045;
    let y_deck_rear = deck_y + rear_h;
    let iw = xh - 0.018;
    // Sloped control surface face.
    frame.quad(
        mesh,
        [
            [-iw, y_deck_front, z_deck_front],
            [iw, y_deck_front, z_deck_front],
            [iw, y_deck_rear, z_deck_rear],
            [-iw, y_deck_rear, z_deck_rear],
        ],
        surface,
        0.,
    );
    // Top hood lip + rear I/O panel backplate.
    frame.quad(
        mesh,
        [
            [-iw, y_deck_rear, z_deck_rear],
            [iw, y_deck_rear, z_deck_rear],
            [iw, y_deck_rear - 0.012, zr],
            [-iw, y_deck_rear - 0.012, zr],
        ],
        body,
        0.,
    );
    frame.quad(
        mesh,
        [
            [iw, deck_y, zr],
            [-iw, deck_y, zr],
            [-iw, y_deck_rear - 0.012, zr],
            [iw, y_deck_rear - 0.012, zr],
        ],
        DARK_METAL,
        0.,
    );

    // Iconic brushed-aluminum Midas M32R contoured side cheeks.
    for s in [-1., 1.] {
        let sx = s * (xh - 0.011);
        let cheek_w = 0.022;
        let out_x = sx + s * cheek_w * 0.5;
        let in_x = sx - s * cheek_w * 0.5;
        let profile = [
            [zf, deck_y],
            [zf, deck_y + front_h * 0.92],
            [z_deck_front, y_deck_front + 0.012],
            [z_deck_rear, y_deck_rear + 0.016],
            [zr, y_deck_rear - 0.008],
            [zr, deck_y],
        ];
        // Outer metallic side face (triangulated fan from centroid).
        let center_z = 0.;
        let center_y = deck_y + front_h * 0.8;
        for i in 0..profile.len() {
            let [za, ya] = profile[i];
            let [zb, yb] = profile[(i + 1) % profile.len()];
            let p0 = frame.pt(out_x, center_y, center_z);
            let p1 = frame.pt(out_x, ya, za);
            let p2 = frame.pt(out_x, yb, zb);
            let n = mul(frame.u, s);
            if s > 0. {
                mesh.0.extend([
                    vertex(p0, n, cheek, 6.),
                    vertex(p2, n, cheek, 6.),
                    vertex(p1, n, cheek, 6.),
                ]);
            } else {
                mesh.0.extend([
                    vertex(p0, n, cheek, 6.),
                    vertex(p1, n, cheek, 6.),
                    vertex(p2, n, cheek, 6.),
                ]);
            }
            // Rim edge connecting inner & outer cheek face.
            let q = if s > 0. {
                [
                    [in_x, ya, za],
                    [out_x, ya, za],
                    [out_x, yb, zb],
                    [in_x, yb, zb],
                ]
            } else {
                [
                    [out_x, ya, za],
                    [in_x, ya, za],
                    [in_x, yb, zb],
                    [out_x, yb, zb],
                ]
            };
            frame.quad(mesh, q, ALUM_EDGE, 6.);
        }
    }

    // Helper: point on the sloped control surface (u in [-1, 1], t in [0=front, 1=rear]).
    let surf = |x: f32, t: f32, lift: f32| {
        let z = z_deck_front + (z_deck_rear - z_deck_front) * t;
        let y = y_deck_front + (y_deck_rear - y_deck_front) * t + lift;
        [x, y, z]
    };

    // 3. 17 Motorized Faders (8 left input + 8 right bus/DCA + 1 main LR) + scribble strips.
    let fader_xs = [
        -0.43, -0.375, -0.32, -0.265, -0.21, -0.155, -0.10, -0.045,
        0.045, 0.10, 0.155, 0.21, 0.265, 0.32, 0.375, 0.43,
    ];
    for (idx, &fx_norm) in fader_xs.iter().enumerate() {
        let fx = fx_norm * (cw - 0.05);
        // Dark fader track slot.
        frame.tube(
            mesh,
            surf(fx, 0.06, 0.002),
            surf(fx, 0.39, 0.002),
            0.003,
            RUBBER,
            0.,
            4,
        );
        // Sculpted motorized fader cap at realistic varied mix positions.
        let pos = 0.14 + 0.18 * (0.5 + 0.5 * ((idx as f32) * 1.15).sin());
        let cap_col = if idx >= 8 { [0.85, 0.72, 0.36] } else { fader_cap };
        frame.block(mesh, surf(fx, pos, 0.012), [0.013, 0.014, 0.022], cap_col, 6.);
        // Glowing LCD channel scribble strip above fader.
        let strip_col = if idx < 8 { scribble_a } else { scribble_b };
        frame.block(mesh, surf(fx, 0.45, 0.005), [0.017, 0.005, 0.014], strip_col, 3.);
        // Mute button (every 4th channel glowing red).
        frame.block(
            mesh,
            surf(fx, 0.50, 0.005),
            [0.011, 0.006, 0.009],
            if idx % 5 == 1 { mute_red } else { STEEL_TRIM },
            if idx % 5 == 1 { 3. } else { 0. },
        );
    }

    // 4. Upper Channel Strip Encoders (left) + 5" Color TFT Screen (right).
    for row in 0..3 {
        let t = 0.62 + row as f32 * 0.12;
        for col in 0..6 {
            let kx = (-0.42 + col as f32 * 0.082) * (cw - 0.05);
            frame.block(mesh, surf(kx, t, 0.011), [0.015, 0.016, 0.015], STEEL_TRIM, 6.);
        }
    }
    // 5" Color TFT screen with recessed black frame & glowing spectrum bars.
    let scr_x = 0.24 * (cw - 0.05);
    let scr_w = (cw * 0.28).clamp(0.11, 0.22);
    frame.block(mesh, surf(scr_x, 0.76, 0.008), [scr_w + 0.016, 0.014, 0.095], RUBBER, 0.);
    frame.block(mesh, surf(scr_x, 0.76, 0.015), [scr_w, 0.004, 0.078], tft, 3.);

    // 5. Rear recessed XLR mic preamp & output jack strip.
    for i in 0..10 {
        let px = (-0.40 + i as f32 * 0.088) * (cw - 0.06);
        frame.block(
            mesh,
            [px, deck_y + 0.085, zr - 0.003],
            [0.018, 0.020, 0.008],
            ALUM_EDGE,
            6.,
        );
    }
}

/// Pro trapezoidal PA loudspeaker cabinet (dual woofer + compression horn grille,
/// side recessed handles, rear amp/Speakon plate, and pole/stand when elevated).
pub fn pa_speaker(
    mesh: &mut Batch,
    frame: &Frame,
    w: f32,
    d: f32,
    y_bottom: f32,
    y_top: f32,
) {
    let total_h = (y_top - y_bottom).max(0.55);
    let cab_h = total_h.min(0.76);
    let pole_h = (total_h - cab_h).max(0.);
    let cab_bot = y_bottom + pole_h;
    let cab_mid = cab_bot + cab_h * 0.5;
    let cw = w.clamp(0.32, 0.72);
    let cd = d.clamp(0.30, 0.65);

    // Optional speaker tripod/pole stand if taller than a single cabinet.
    if pole_h > 0.12 {
        let pole_top = cab_bot + 0.02;
        frame.tube(
            mesh,
            [0., y_bottom + 0.04, 0.],
            [0., pole_top, 0.],
            0.018,
            DARK_METAL,
            6.,
            10,
        );
        let spread = (pole_h * 0.42).clamp(0.24, 0.52);
        let hub_y = y_bottom + (pole_h * 0.45).min(0.55);
        for i in 0..3 {
            let a = i as f32 * TAU / 3.;
            let (s, c) = a.sin_cos();
            frame.tube(
                mesh,
                [0., hub_y, 0.],
                [s * spread, y_bottom + 0.015, c * spread],
                0.014,
                DARK_METAL,
                0.,
                8,
            );
            frame.block(
                mesh,
                [s * spread, y_bottom + 0.012, c * spread],
                [0.04, 0.024, 0.04],
                RUBBER,
                0.,
            );
        }
    }

    // Textured matte-black speaker cabinet shell.
    let shell = [0.030, 0.035, 0.043];
    let grille = [0.075, 0.085, 0.098];
    frame.block(mesh, [0., cab_mid, 0.], [cw, cab_h, cd], shell, 0.);
    // Curved/stepped perforated front steel grille + subtle logo badge.
    frame.block(
        mesh,
        [0., cab_mid, cd * 0.5 + 0.008],
        [cw - 0.036, cab_h - 0.044, 0.018],
        grille,
        6.,
    );
    // Horizontal grille stiffener ribs.
    for i in -3..=3 {
        let gy = cab_mid + i as f32 * (cab_h * 0.12);
        frame.block(
            mesh,
            [0., gy, cd * 0.5 + 0.018],
            [cw - 0.044, 0.008, 0.004],
            DARK_METAL,
            0.,
        );
    }
    // Silver manufacturer emblem at bottom center of grille.
    frame.block(
        mesh,
        [0., cab_bot + 0.055, cd * 0.5 + 0.020],
        [0.052, 0.022, 0.004],
        ALUM_EDGE,
        6.,
    );
    // Recessed side pocket carry handles & rubber corner feet.
    for s in [-1., 1.] {
        frame.block(
            mesh,
            [s * (cw * 0.5 + 0.002), cab_mid, 0.],
            [0.008, 0.13, 0.085],
            RUBBER,
            0.,
        );
        frame.tube(
            mesh,
            [s * (cw * 0.5 + 0.005), cab_mid - 0.045, 0.],
            [s * (cw * 0.5 + 0.005), cab_mid + 0.045, 0.],
            0.010,
            STEEL_TRIM,
            6.,
            6,
        );
    }
    // Rear recessed amplifier heatsink & Speakon connector plate.
    frame.block(
        mesh,
        [0., cab_mid, -cd * 0.5 - 0.004],
        [cw * 0.52, cab_h * 0.56, 0.010],
        DARK_METAL,
        6.,
    );
    frame.block(
        mesh,
        [cw * 0.14, cab_mid + cab_h * 0.16, -cd * 0.5 - 0.011],
        [0.010, 0.010, 0.004],
        [0.08, 0.90, 0.45],
        3.,
    );
}

/// Heavy stage subwoofer cabinet with front acoustic grille, bottom bass-reflex port,
/// rubber corner bumpers, side pocket handles, and top M20 pole mount cup.
pub fn subwoofer(
    mesh: &mut Batch,
    frame: &Frame,
    w: f32,
    d: f32,
    y_bottom: f32,
    y_top: f32,
) {
    let h = (y_top - y_bottom).max(0.45);
    let cy = (y_bottom + y_top) * 0.5;
    let shell = [0.028, 0.032, 0.040];
    let grille = [0.068, 0.078, 0.090];

    frame.block(mesh, [0., cy, 0.], [w, h, d], shell, 0.);
    // Recessed front perforated steel grille (upper 78%) & bass-reflex port slot (bottom).
    frame.block(
        mesh,
        [0., y_bottom + h * 0.58, d * 0.5 + 0.007],
        [w - 0.05, h * 0.72, 0.016],
        grille,
        6.,
    );
    frame.block(
        mesh,
        [0., y_bottom + h * 0.11, d * 0.5 + 0.002],
        [w - 0.09, h * 0.12, 0.012],
        RUBBER,
        0.,
    );
    // Top M20 pole-mount threaded cup.
    frame.block(mesh, [0., y_top + 0.003, 0.], [0.085, 0.008, 0.085], STEEL_TRIM, 6.);
    frame.block(mesh, [0., y_top + 0.006, 0.], [0.038, 0.004, 0.038], RUBBER, 0.);
    // Corner bumpers & side pocket handles.
    for sx in [-1., 1.] {
        frame.block(
            mesh,
            [sx * (w * 0.5 + 0.002), cy, 0.],
            [0.008, 0.14, 0.12],
            RUBBER,
            0.,
        );
        for sz in [-1., 1.] {
            for sy in [-1., 1.] {
                frame.block(
                    mesh,
                    [
                        sx * (w * 0.5 - 0.015),
                        cy + sy * (h * 0.5 - 0.015),
                        sz * (d * 0.5 - 0.015),
                    ],
                    [0.045, 0.045, 0.045],
                    RUBBER,
                    0.,
                );
            }
        }
    }
}

/// Modular aluminum stage access stairs with non-slip treads, aluminum nosing,
/// support frame legs, and tubular side handrails.
pub fn stage_stairs(
    mesh: &mut Batch,
    frame: &Frame,
    w: f32,
    d: f32,
    y_bottom: f32,
    y_top: f32,
) {
    let h = (y_top - y_bottom).max(0.20);
    let steps = (h / 0.20).round().clamp(2., 8.) as usize;
    let step_h = h / steps as f32;
    let step_d = d / steps as f32;

    for i in 0..steps {
        let sy = y_bottom + (i + 1) as f32 * step_h;
        let sz = d * 0.5 - (i as f32 + 0.5) * step_d;
        // Dark anti-slip tread + brushed aluminum front nosing lip.
        frame.block(
            mesh,
            [0., sy - 0.016, sz],
            [w - 0.02, 0.032, step_d - 0.006],
            DECK_TOP,
            1.,
        );
        frame.block(
            mesh,
            [0., sy - 0.016, sz + step_d * 0.5 - 0.008],
            [w, 0.034, 0.018],
            ALUM_EDGE,
            6.,
        );
        // Vertical corner aluminum support legs under each tread.
        for sx in [-1., 1.] {
            let lx = sx * (w * 0.5 - 0.024);
            let lz = sz - step_d * 0.42;
            frame.tube(
                mesh,
                [lx, y_bottom + 0.016, lz],
                [lx, sy - 0.032, lz],
                0.012,
                ALUM_LEG,
                6.,
                6,
            );
            frame.block(
                mesh,
                [lx, y_bottom + 0.010, lz],
                [0.032, 0.020, 0.032],
                RUBBER,
                0.,
            );
        }
    }
    // Side aluminum stringers & detachable tubular safety handrails.
    for sx in [-1., 1.] {
        let lx = sx * (w * 0.5 - 0.012);
        frame.tube(
            mesh,
            [lx, y_bottom + 0.05, d * 0.5],
            [lx, y_top - 0.03, -d * 0.5],
            0.016,
            ALUM_EDGE,
            6.,
            6,
        );
        // Vertical handrail stanchions + sloped top rail + mid rail.
        let rail_h = 0.88;
        frame.tube(
            mesh,
            [lx, y_bottom + step_h, d * 0.5 - step_d * 0.5],
            [lx, y_bottom + step_h + rail_h, d * 0.5 - step_d * 0.5],
            0.014,
            ALUM_LEG,
            6.,
            6,
        );
        frame.tube(
            mesh,
            [lx, y_top, -d * 0.5 + 0.04],
            [lx, y_top + rail_h, -d * 0.5 + 0.04],
            0.014,
            ALUM_LEG,
            6.,
            6,
        );
        frame.tube(
            mesh,
            [lx, y_bottom + step_h + rail_h, d * 0.5 - step_d * 0.5],
            [lx, y_top + rail_h, -d * 0.5 + 0.04],
            0.015,
            ALUM_BRACE,
            6.,
            6,
        );
        frame.tube(
            mesh,
            [lx, y_bottom + step_h + rail_h * 0.52, d * 0.5 - step_d * 0.5],
            [lx, y_top + rail_h * 0.52, -d * 0.5 + 0.04],
            0.010,
            ALUM_EDGE,
            6.,
            6,
        );
    }
}

/// Places the canonical Seiko Giken MM-500S ultrasonic mist generator resting
/// flush on `y_bottom` inside the stage object's local frame.
pub fn ultrasonic_mist(mesh: &mut Batch, frame: &Frame, y_bottom: f32) {
    let mut local = Batch::default();
    crate::arrays::mm500s(&mut local);
    let min_y = local.0.iter().map(|v| v[1]).fold(f32::INFINITY, f32::min);
    let lift = y_bottom - min_y;
    for v in local.0 {
        let p = frame.pt(v[0], v[1] + lift, v[2]);
        let n = add(
            add(mul(frame.u, v[3]), [0., v[4], 0.]),
            mul(frame.v, v[5]),
        );
        mesh.0.push(vertex(p, unit(n), [v[6], v[7], v[8]], v[9]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verify_batch(mesh: &Batch) {
        assert!(!mesh.0.is_empty());
        assert_eq!(mesh.0.len() % 3, 0);
        for v in &mesh.0 {
            assert!(v.iter().all(|x| x.is_finite()));
            assert!((v[3].hypot(v[4]).hypot(v[5]) - 1.).abs() < 1e-3);
        }
    }

    #[test]
    fn accordion_stage_spans_exact_height_for_low_and_tall_presets() {
        for height in [0.50_f32, 0.80, 1.00] {
            let mut mesh = Batch::default();
            let frame = Frame::new([0., 0., 0.], 0.3);
            accordion_deck(&mut mesh, &frame, 6., 4., -height, 0., None);
            verify_batch(&mesh);
            let min_y = mesh.0.iter().map(|v| v[1]).fold(f32::INFINITY, f32::min);
            let max_y = mesh.0.iter().map(|v| v[1]).fold(f32::NEG_INFINITY, f32::max);
            assert!((min_y + height).abs() < 1e-4, "height={height}, min_y={min_y}");
            assert!(max_y.abs() < 1e-4, "height={height}, max_y={max_y}");
            // Keep triangle count well within real-time GPU budget.
            assert!(mesh.0.len() / 3 < 30_000, "triangles={}", mesh.0.len() / 3);
        }
    }

    #[test]
    fn scenic_models_produce_finite_unit_normal_geometry() {
        let frame = Frame::new([1., 0., -2.], 0.5);
        let builders: [fn(&mut Batch, &Frame); 9] = [
            |m, f| skirted_deck(m, f, 4., 3., -0.5, 0., None),
            |m, f| led_screen(m, f, 5., 0.1, 0., 2.8, 0., Some([0.2, 0.7, 1.])),
            |m, f| led_screen(m, f, 4., 0.1, 1.2, 3.4, 0., None),
            |m, f| pleated_drape(m, f, 5., 0.08, 0., 3.5, None),
            |m, f| mixing_console(m, f, 0.5, 0.5, -0.5, 0.28),
            |m, f| pa_speaker(m, f, 0.45, 0.42, -0.5, 1.1),
            |m, f| subwoofer(m, f, 0.7, 0.65, -0.5, 0.1),
            |m, f| stage_stairs(m, f, 1.0, 0.9, -0.5, 0.0),
            |m, f| ultrasonic_mist(m, f, -0.5),
        ];
        for build in builders {
            let mut mesh = Batch::default();
            build(&mut mesh, &frame);
            verify_batch(&mesh);
        }
    }
}
