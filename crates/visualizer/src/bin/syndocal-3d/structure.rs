//! Visual-only extensions to the flat show plan. Never sent to the desk.
use crate::{catalog::Kind, geometry::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub tripods: std::collections::BTreeSet<u64>,
    pub flat: std::collections::BTreeSet<u64>,
    pub bottoms: BTreeMap<u64, f32>,
    pub supports: BTreeMap<u64, Support>,
    /// Metres to the top of the visible structure, from the venue floor.
    pub heights: BTreeMap<u64, f32>,
    pub models: BTreeMap<u64, Kind>,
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
}
#[derive(Debug, Clone, Copy)]
pub struct Post {
    pub id: u64,
    pub foot: V,
    pub width: f32,
    pub height: f32,
    pub angle: f32,
    pub flat: bool,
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
                // Prefer a stable owner across reordering.
                if self.id < prev.id {
                    *prev = self
                }
                return;
            }
            if (prev.angle - self.angle).cos().abs() < 0.01
                && distance < min * 0.8
                && (prev.height - self.height).abs() < min * 0.5
            {
                let delta = sub(self.foot, prev.foot);
                let (s, c) = prev.angle.sin_cos();
                let p = add(prev.foot, mul([c, 0., s], delta[0] * c + delta[2] * s));
                if self.id < prev.id {
                    *prev = self
                }
                prev.foot = p;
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
        mesh.block(p(0.014), [base, 0.028, base], edge, 6., self.angle);
        mesh.block(
            p(0.041),
            [w + 0.07, 0.026, w + 0.07],
            [0.135, 0.15, 0.17],
            6.,
            self.angle,
        );
        for i in [-1., 1.] {
            for j in [-1., 1.] {
                let q = add(
                    self.foot,
                    add(mul(a, i * base * 0.405), mul(b, j * base * 0.405)),
                );
                mesh.block(
                    add(q, [0., 0.034, 0.]),
                    [0.026, 0.012, 0.026],
                    [0.42, 0.47, 0.5],
                    6.,
                    self.angle,
                );
            }
        }
        let end = self.height.max(0.13);
        if self.flat {
            mesh.ladder(p((end + 0.054) * 0.5), up, a, end - 0.054, w)
        } else {
            mesh.truss(p((end + 0.054) * 0.5), up, b, end - 0.054, w);
        }
        mesh.block(
            p(end - 0.012),
            [w + 0.016, 0.024, w + 0.016],
            edge,
            6.,
            self.angle,
        );
    }
}
pub fn tripod(mesh: &mut Batch, center: V) {
    let black = [0.035, 0.042, 0.053];
    let metal = [0.135, 0.155, 0.178];
    let top = center[1] - 0.108;
    if top < 0.3 {
        return;
    }
    let at = |h| [center[0], h, center[2]];
    let shoulder = top.min(1.6) * 0.43;
    mesh.block(at(top - 0.01), [0.22, 0.02, 0.24], metal, 6., 0.);
    mesh.tube(at(0.16), at(shoulder + 0.07), 0.028, black, 10);
    mesh.tube(at(shoulder), at(top - 0.014), 0.017, metal, 10);
    mesh.tube(at(shoulder - 0.03), at(shoulder + 0.03), 0.046, black, 10);
    for i in 0..3 {
        let (s, c) = (i as f32 * std::f32::consts::TAU / 3.).sin_cos();
        let leg = [s * shoulder * 0.71, 0., c * shoulder * 0.71];
        let end = add(at(0.025), leg);
        mesh.tube(at(shoulder), end, 0.017, black, 8);
        mesh.tube(
            at(0.19),
            add(at(shoulder * 0.45 + 0.014), mul(leg, 0.55)),
            0.009,
            metal,
            6,
        );
        mesh.block(end, [0.052, 0.05, 0.081], black, 0., 0.);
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
