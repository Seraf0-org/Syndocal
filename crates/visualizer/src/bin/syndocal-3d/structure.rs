//! Visual-only extensions to the flat show plan. Never sent to the desk.
use crate::{catalog::Kind, geometry::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Default modular folding stage height (50 cm low stage, matching VL2027).
pub const DEFAULT_STAGE_HEIGHT: f32 = 0.50;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeckStyle {
    #[default]
    Accordion,
    Skirted,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiserStyle {
    #[default]
    Accordion,
    Skirted,
    Console,
    Speaker,
    Subwoofer,
    Stairs,
    Mist,
}

impl RiserStyle {
    pub fn label(self) -> &'static str {
        match self {
            Self::Accordion => "Accordion",
            Self::Skirted => "Skirted",
            Self::Console => "M32R Console",
            Self::Speaker => "PA Speaker",
            Self::Subwoofer => "Subwoofer",
            Self::Stairs => "Stairs",
            Self::Mist => "MM-500S Mist",
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Accordion => Self::Skirted,
            Self::Skirted => Self::Console,
            Self::Console => Self::Speaker,
            Self::Speaker => Self::Subwoofer,
            Self::Subwoofer => Self::Stairs,
            Self::Stairs => Self::Mist,
            Self::Mist => Self::Accordion,
        }
    }
}

#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub tripods: std::collections::BTreeSet<u64>,
    pub flat: std::collections::BTreeSet<u64>,
    pub bottoms: BTreeMap<u64, f32>,
    pub supports: BTreeMap<u64, Support>,
    /// Metres to the top of the visible structure (or deck height for Stage).
    pub heights: BTreeMap<u64, f32>,
    pub models: BTreeMap<u64, Kind>,
    pub decks: BTreeMap<u64, DeckStyle>,
    pub risers: BTreeMap<u64, RiserStyle>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Support {
    Both,
    Start,
    End,
    Suspended,
    Rail,
    Tower,
}
impl Style {
    pub fn support(&self, id: u64, label: &str) -> Support {
        self.supports.get(&id).copied().unwrap_or_else(|| {
            let name = label.to_lowercase();
            if name
                .split(|c: char| !c.is_alphabetic())
                .any(|s| s == "rail")
                || name.contains("レール")
            {
                Support::Rail
            } else if name.contains("suspended") || name.contains("吊りトラス") {
                Support::Suspended
            } else {
                Support::Both
            }
        })
    }
    pub fn height(&self, id: u64, default: f32) -> f32 {
        self.heights.get(&id).copied().unwrap_or(default)
    }
    pub fn stage_height(&self, id: u64) -> f32 {
        self.heights
            .get(&id)
            .copied()
            .unwrap_or(DEFAULT_STAGE_HEIGHT)
            .clamp(0.15, 2.0)
    }
    pub fn deck_style(&self, id: u64, label: &str) -> DeckStyle {
        self.decks.get(&id).copied().unwrap_or_else(|| {
            let name = label.to_lowercase();
            if name.contains("skirt") || name.contains("スカート") {
                DeckStyle::Skirted
            } else {
                DeckStyle::Accordion
            }
        })
    }
    pub fn riser_style(&self, id: u64, label: &str) -> RiserStyle {
        self.risers.get(&id).copied().unwrap_or_else(|| {
            let name = label.to_lowercase();
            let has_word = |w: &str| {
                name.split(|c: char| !c.is_alphanumeric())
                    .any(|token| token == w)
            };
            if name.contains("m32")
                || name.contains("x32")
                || name.contains("mixer")
                || name.contains("console")
                || has_word("foh")
                || name.contains("ミキサー")
                || name.contains("音響卓")
                || name.contains("卓")
            {
                RiserStyle::Console
            } else if name.contains("subwoofer")
                || has_word("sub")
                || name.contains("ウーファー")
                || name.contains("サブウーファー")
            {
                RiserStyle::Subwoofer
            } else if name.contains("speaker")
                || name.contains("line array")
                || name.contains("スピーカー")
                || has_word("pa")
            {
                RiserStyle::Speaker
            } else if name.contains("stair")
                || name.contains("step")
                || name.contains("階段")
                || name.contains("ステップ")
            {
                RiserStyle::Stairs
            } else if name.contains("mm500")
                || name.contains("mm-500")
                || name.contains("mist")
                || name.contains("ultrasonic")
                || name.contains("超音波")
                || name.contains("ミスト")
                || name.contains("星光")
            {
                RiserStyle::Mist
            } else if name.contains("skirt") || name.contains("スカート") {
                RiserStyle::Skirted
            } else {
                RiserStyle::Accordion
            }
        })
    }
}
#[derive(Debug, Clone, Copy)]
pub struct Post {
    pub id: u64,
    pub foot: V,
    pub width: f32,
    pub height: f32,
    pub angle: f32,
    pub flat: bool,
    pub junction: bool,
}
impl Post {
    pub fn base(&self) -> f32 {
        (self.width * 2.4).clamp(0.42, 0.85)
    }
    /// Merge a shared corner even if one span reaches the outside face of
    /// its neighbour. Never merge a pair of distinct, parallel uprights.
    pub fn insert(self, posts: &mut Vec<Self>) {
        for prev in posts.iter_mut() {
            let min = prev.width.min(self.width);
            let distance = (prev.foot[0] - self.foot[0]).hypot(prev.foot[2] - self.foot[2]);
            if distance < min * 0.13 && (prev.height - self.height).abs() < min {
                let junction = prev.junction || self.junction;
                // Prefer a stable owner across reordering.
                if self.id < prev.id {
                    *prev = self
                }
                prev.junction = junction;
                return;
            }
            if (prev.angle - self.angle).cos().abs() < 0.01
                && distance < min * 0.8
                && (prev.height - self.height).abs() < min * 0.5
            {
                let delta = sub(self.foot, prev.foot);
                let (s, c) = prev.angle.sin_cos();
                let p = add(prev.foot, mul([c, 0., s], delta[0] * c + delta[2] * s));
                let junction = prev.junction || self.junction;
                if self.id < prev.id {
                    *prev = self
                }
                prev.foot = p;
                prev.junction = junction;
                return;
            }
        }
        posts.push(self);
    }
    pub fn draw(&self, mesh: &mut Batch) {
        let (s, c) = self.angle.sin_cos();
        let up = [0., 1., 0.];
        let a = [c, 0., s];
        let b = [-s, 0., c];
        let p = |y| add(self.foot, mul(up, y));
        let w = self.width;
        let base = self.base();
        let edge = [0.23, 0.265, 0.285];
        let dark = [0.06, 0.07, 0.085];
        let alloy = [0.46, 0.50, 0.54];
        // Heavy steel base plate with beveled plinth, gusset ribs and spigot pins.
        mesh.block(p(0.010), [base, 0.020, base], edge, 6., self.angle);
        mesh.block(
            p(0.024),
            [base - 0.036, 0.008, base - 0.036],
            [0.18, 0.21, 0.235],
            6.,
            self.angle,
        );
        mesh.block(
            p(0.041),
            [w + 0.075, 0.026, w + 0.075],
            [0.135, 0.15, 0.17],
            6.,
            self.angle,
        );
        // Carry handle slots on two opposite edges of the base plate.
        for side in [-1., 1.] {
            let slot = add(self.foot, mul(a, side * (base * 0.43)));
            mesh.block(
                add(slot, [0., 0.022, 0.]),
                [0.024, 0.006, 0.11],
                dark,
                0.,
                self.angle,
            );
        }
        // Corner leveling bolts & conical half-coupler spigots at the truss chord footprint.
        let chord = w * 0.45;
        for i in [-1., 1.] {
            for j in [-1., 1.] {
                let q = add(
                    self.foot,
                    add(mul(a, i * base * 0.405), mul(b, j * base * 0.405)),
                );
                mesh.block(
                    add(q, [0., 0.032, 0.]),
                    [0.026, 0.012, 0.026],
                    alloy,
                    6.,
                    self.angle,
                );
                mesh.block(
                    add(q, [0., 0.041, 0.]),
                    [0.014, 0.008, 0.014],
                    [0.34, 0.38, 0.42],
                    6.,
                    self.angle,
                );
                // Diagonal reinforcement rib from collar toward corner.
                let inner = add(
                    self.foot,
                    add(mul(a, i * (w * 0.5 + 0.025)), mul(b, j * (w * 0.5 + 0.025))),
                );
                let outer = add(
                    self.foot,
                    add(mul(a, i * base * 0.34), mul(b, j * base * 0.34)),
                );
                mesh.tube_mat(
                    add(inner, [0., 0.048, 0.]),
                    add(outer, [0., 0.024, 0.]),
                    0.009,
                    edge,
                    6.,
                    6,
                );
                // Conical spigot pin locking the upright chord into the base plate.
                if !self.flat || j < 0. {
                    let sp = add(
                        self.foot,
                        add(
                            mul(a, i * chord),
                            mul(b, if self.flat { 0. } else { j * chord }),
                        ),
                    );
                    mesh.tube_mat(
                        add(sp, [0., 0.048, 0.]),
                        add(sp, [0., 0.088, 0.]),
                        (w * 0.095).min(0.032),
                        alloy,
                        6.,
                        8,
                    );
                }
            }
        }
        let end = self.height.max(0.13);
        if self.flat {
            mesh.ladder(p((end + 0.054) * 0.5), up, a, end - 0.054, w)
        } else {
            mesh.truss(p((end + 0.054) * 0.5), up, b, end - 0.054, w);
        }
        // Top collar plate.
        mesh.block(
            p(end - 0.012),
            [w + 0.018, 0.024, w + 0.018],
            edge,
            6.,
            self.angle,
        );
        // 6-way machined aluminum corner junction cube where horizontal spans meet this upright.
        if self.junction {
            let cube_h = w * 0.94;
            let mid = p(end + cube_h * 0.5);
            let frame_r = (w * 0.082).min(0.03);
            let half = w * 0.45;
            let corners = [
                [-half, -half],
                [half, -half],
                [half, half],
                [-half, half],
            ];
            let at = |y: f32, [cx, cz]: [f32; 2]| {
                add(mid, add(mul(up, y), add(mul(a, cx), mul(b, cz))))
            };
            // Vertical & horizontal corner-block frame tubes.
            for (idx, &ca) in corners.iter().enumerate() {
                let cb = corners[(idx + 1) % 4];
                mesh.tube_mat(at(-cube_h * 0.5, ca), at(cube_h * 0.5, ca), frame_r, alloy, 6., 8);
                for y in [-cube_h * 0.5, cube_h * 0.5] {
                    mesh.tube_mat(at(y, ca), at(y, cb), frame_r * 0.85, alloy, 6., 6);
                }
                // Conical coupler bosses on the bottom face of the corner block.
                mesh.tube_mat(
                    at(-cube_h * 0.5 - 0.024, ca),
                    at(-cube_h * 0.5 + 0.018, ca),
                    frame_r * 1.15,
                    [0.32, 0.36, 0.40],
                    6.,
                    8,
                );
            }
            // Recessed brushed aluminum top plate + dark corner bolt pockets.
            mesh.block(
                p(end + cube_h - 0.008),
                [w * 0.88, 0.016, w * 0.88],
                [0.26, 0.30, 0.34],
                6.,
                self.angle,
            );
            for &[cx, cz] in &corners {
                mesh.block(
                    add(p(end + cube_h + 0.002), add(mul(a, cx), mul(b, cz))),
                    [0.022, 0.008, 0.022],
                    dark,
                    0.,
                    self.angle,
                );
            }
        }
    }
}
pub fn tripod(mesh: &mut Batch, center: V) {
    let black = [0.032, 0.038, 0.048];
    let matte = [0.055, 0.062, 0.074];
    let chrome = [0.46, 0.50, 0.55];
    let metal = [0.16, 0.185, 0.215];
    let top = center[1] - 0.108;
    if top < 0.3 {
        return;
    }
    let at = |h| [center[0], h, center[2]];
    let shoulder = (top.min(1.65) * 0.44).max(0.22);
    let spreader = (shoulder * 0.34).max(0.14);
    let foot_radius = shoulder * 0.72;

    // Top flanged mounting plate, spigot socket & safety wing-bolt.
    mesh.block(at(top - 0.009), [0.24, 0.018, 0.24], metal, 6., 0.);
    mesh.block(at(top - 0.024), [0.072, 0.016, 0.072], black, 0., 0.);
    mesh.tube_mat(at(top - 0.065), at(top - 0.024), 0.026, black, 0., 12);
    // Wing-bolt / T-knob on the top mounting collar.
    mesh.tube_mat(
        add(at(top - 0.045), [0.022, 0., 0.]),
        add(at(top - 0.045), [0.062, 0., 0.]),
        0.006,
        chrome,
        6.,
        8,
    );
    mesh.block(
        add(at(top - 0.045), [0.066, 0., 0.]),
        [0.014, 0.046, 0.018],
        black,
        0.,
        0.,
    );

    // Lower powder-coated outer mast + upper chrome telescopic extension tube.
    mesh.tube_mat(at(spreader - 0.03), at(shoulder + 0.08), 0.024, black, 0., 12);
    mesh.tube_mat(at(shoulder + 0.06), at(top - 0.024), 0.017, chrome, 6., 12);

    // Knurled telescopic height-locking collar + T-handle clamp & safety cotter pin.
    mesh.tube_mat(at(shoulder + 0.045), at(shoulder + 0.115), 0.033, matte, 0., 12);
    mesh.tube_mat(at(shoulder + 0.115), at(shoulder + 0.125), 0.025, chrome, 6., 12);
    mesh.tube_mat(
        add(at(shoulder + 0.08), [0.028, 0., 0.]),
        add(at(shoulder + 0.08), [0.078, 0., 0.]),
        0.006,
        chrome,
        6.,
        8,
    );
    mesh.block(
        add(at(shoulder + 0.08), [0.082, 0., 0.]),
        [0.016, 0.056, 0.020],
        black,
        0.,
        0.,
    );
    // Safety pin directly above the height collar.
    mesh.tube_mat(
        add(at(shoulder + 0.155), [-0.038, 0., 0.]),
        add(at(shoulder + 0.155), [0.038, 0., 0.]),
        0.004,
        chrome,
        6.,
        6,
    );

    // Upper leg pivot hub & lower sliding spreader hub with locking T-knob.
    mesh.tube_mat(at(shoulder - 0.032), at(shoulder + 0.032), 0.044, matte, 0., 12);
    mesh.tube_mat(at(spreader - 0.026), at(spreader + 0.026), 0.038, matte, 0., 12);
    mesh.tube_mat(
        add(at(spreader), [0.032, 0., 0.]),
        add(at(spreader), [0.072, 0., 0.]),
        0.0055,
        chrome,
        6.,
        8,
    );
    mesh.block(
        add(at(spreader), [0.076, 0., 0.]),
        [0.014, 0.044, 0.018],
        black,
        0.,
        0.,
    );

    for i in 0..3 {
        let angle = i as f32 * std::f32::consts::TAU / 3.;
        let (s, c) = angle.sin_cos();
        let radial = [s, 0., c];
        let leg_vec = mul(radial, foot_radius);
        let hip = add(at(shoulder), mul(radial, 0.034));
        let ankle = add(at(0.028), leg_vec);
        // Main angled tripod leg tube + pivot bracket ear.
        mesh.tube_mat(hip, ankle, 0.016, black, 0., 10);
        // Hinged flat steel spreader brace from lower hub to mid-leg collar.
        let mid_leg = add(
            at(shoulder * 0.48 + 0.014),
            mul(radial, 0.034 + (foot_radius - 0.034) * 0.52),
        );
        mesh.tube_mat(
            add(at(spreader), mul(radial, 0.03)),
            mid_leg,
            0.0085,
            chrome,
            6.,
            8,
        );
        mesh.tube_mat(
            add(mid_leg, [0., -0.015, 0.]),
            add(mid_leg, [0., 0.015, 0.]),
            0.021,
            matte,
            0.,
            8,
        );
        // Ribbed angled non-slip rubber foot pad resting flush on Y = 0.
        mesh.block(
            add(at(0.016), mul(radial, foot_radius + 0.008)),
            [0.046, 0.032, 0.072],
            black,
            0.,
            -angle,
        );
        mesh.block(
            add(at(0.004), mul(radial, foot_radius + 0.010)),
            [0.052, 0.008, 0.080],
            [0.018, 0.022, 0.028],
            0.,
            -angle,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotated_corner_and_ground() {
        for degrees in [0.0_f32, 35., 90., 135.] {
            let a = degrees.to_radians();
            let p = Post {
                id: 1,
                flat: false,
                foot: [2., 0., -1.],
                height: 2.55,
                width: 0.25,
                angle: a,
                junction: false,
            };
            let mut posts = vec![];
            p.insert(&mut posts);
            let (s, c) = a.sin_cos();
            Post {
                id: 2,
                foot: add(p.foot, mul([-s, 0., c], 0.125)),
                angle: a + std::f32::consts::FRAC_PI_2,
                ..p
            }
            .insert(&mut posts);
            assert_eq!(posts.len(), 1);
            let mut mesh = Batch::default();
            posts[0].draw(&mut mesh);
            let max = mesh
                .0
                .iter()
                .map(|v| v[1])
                .fold(f32::NEG_INFINITY, f32::max);
            let min = mesh.0.iter().map(|v| v[1]).fold(f32::INFINITY, f32::min);
            assert!(min.abs() < 0.0001 && (max - p.height).abs() < 0.025);
        }
    }
}
