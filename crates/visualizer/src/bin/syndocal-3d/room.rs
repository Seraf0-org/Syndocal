//! Low-order diffuse interreflection for the stage preview. Work in metres,
//! independently of the camera. The geometry is cached across DMX frames.
use crate::geometry::{add, mul, sub, Light, V};

const N: usize = 18;
pub type Samples = [[[f32; 4]; 2]; N];
#[derive(Default)]
pub struct Room {
    panels: Vec<Panel>,
    center: V,
    inverse: V,
}
struct Panel {
    center: V,
    half: V,
    s: f32,
    c: f32,
    reflectance: V,
}
impl Panel {
    fn local(&self, p: V) -> V {
        [
            self.c * p[0] + self.s * p[2],
            p[1],
            self.c * p[2] - self.s * p[0],
        ]
    }
    fn intersection(&self, p: V, d: V, limit: f32) -> Option<(f32, V)> {
        let p = self.local(sub(p, self.center));
        let d = self.local(d);
        let mut enter = 0_f32;
        let mut leave = limit;
        let mut face = 0;
        for i in 0..3 {
            if d[i].abs() < 1e-6 {
                if p[i].abs() > self.half[i] {
                    return None;
                }
                continue;
            }
            let a = (-self.half[i] - p[i]) / d[i];
            let b = (self.half[i] - p[i]) / d[i];
            if a.min(b) > enter {
                enter = a.min(b);
                face = i;
            }
            leave = leave.min(a.max(b));
            if enter > leave {
                return None;
            }
        }
        // Avoid self hits on fittings touching the emitter.
        if enter <= 0.025 {
            return None;
        }
        let axis = [[self.c, 0., self.s], [0., 1., 0.], [-self.s, 0., self.c]][face];
        Some((enter, mul(axis, -d[face].signum())))
    }
}
impl Room {
    pub fn panel(&mut self, center: V, size: V, angle: f32, tint: V) {
        let (s, c) = angle.sin_cos();
        self.panels.push(Panel {
            center,
            half: mul(size, 0.5),
            s,
            c,
            reflectance: tint,
        });
    }
    pub fn bounds(&mut self, center: V, span: V) {
        self.center = center;
        self.inverse = span.map(|d| 2. / d.max(1.));
    }
    /// Split flux continuously between neighbours. A pan across a cell edge
    /// must not switch a light on/off, nor may a 320 LED bar count 320 times.
    fn deposit(&self, grid: &mut Samples, p: V, rgb: V) {
        let w = rgb[0].max(rgb[1]).max(rgb[2]);
        if w <= 0. {
            return;
        }
        let [x, y, z] =
            [0, 1, 2].map(|i| ((p[i] - self.center[i]) * self.inverse[i] + 1.).clamp(0., 2.));
        let (i, k) = ((x as usize).min(1), (z as usize).min(1));
        let pair = |t: f32| [(0, 1. - t), (1, t)];
        for (a, fx) in pair(x - i as f32) {
            for (b, fy) in pair(y * 0.5) {
                for (c, fz) in pair(z - k as f32) {
                    let cell = &mut grid[i + a + 3 * b + 6 * (k + c)];
                    let t = fx * fy * fz;
                    for j in 0..3 {
                        cell[0][j] += p[j] * t * w;
                        cell[1][j] += rgb[j] * t;
                    }
                    cell[0][3] += t * w;
                }
            }
        }
    }
    pub fn sample(&self, lights: &mut [Light], haze: f32) -> (Samples, usize) {
        let mut grid = [[[0.; 4]; 2]; N];
        for l in lights {
            l[12..16].fill(0.);
            if l[7] <= 0. {
                continue;
            }
            let p = [l[0], l[1], l[2]];
            let d = [l[4], l[5], l[6]];
            let flux = [l[8], l[9], l[10]];
            let mut reach = l[7];
            let mut surface = None;
            for panel in &self.panels {
                if let Some((t, n)) = panel.intersection(p, d, reach) {
                    l[12..15].copy_from_slice(&n);
                    l[15] = -t * (d[0] * n[0] + d[1] * n[1] + d[2] * n[2]);
                    reach = t;
                    surface = Some(panel);
                }
            }
            // Laser scans are clipped too but do not act as floodlights.
            if l[3] <= 0. {
                continue;
            }
            // Soft lens spill persists in clear air. Only the scattered part
            // depends on haze. Both remain local to the actual emitter.
            self.deposit(
                &mut grid,
                add(p, mul(d, 0.31_f32.min(0.5 * reach))),
                mul(flux, 0.24),
            );
            if haze > 0. {
                self.deposit(
                    &mut grid,
                    add(p, mul(d, (0.47 * reach).min(2.6))),
                    mul(flux, 0.22 * haze),
                );
            }
            if let Some(panel) = surface {
                let radius = if l[16] > 0. {
                    (l[16] * reach).max(l[3])
                } else {
                    l[3] + (l[11] - l[3]) * (reach / l[7])
                };
                let incident = 1.75 / (1. + 0.09 * reach + 0.26 * radius * radius);
                let rgb = [0, 1, 2].map(|i| flux[i] * panel.reflectance[i] * incident);
                self.deposit(&mut grid, add(p, mul(d, reach - 0.025)), rgb);
            }
        }
        let mut n = 0;
        for i in 0..N {
            let mut cell = grid[i];
            let weight = cell[0][3];
            if weight > 1e-7 {
                for coord in &mut cell[0][..3] {
                    *coord /= weight;
                }
                grid[n] = cell;
                n += 1;
            }
        }
        (grid, n)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn spot() -> Light {
        [
            0., 2., 0., 0.06, 0., -1., 0., 9., 1., 0., 0., 1., 0., 0., 0., 0., 0., 0.,
        ]
    }
    fn room() -> Room {
        let mut r = Room::default();
        r.bounds([0., 1., 0.], [6., 2., 6.]);
        r.panel([0., -0.1, 0.], [5., 0.2, 5.], 0., [1.; 3]);
        r
    }
    #[test]
    fn rgb_and_clipping_follow_the_current_frame() {
        let r = room();
        let mut a = [spot()];
        let (red, n) = r.sample(&mut a, 0.);
        assert!(n > 0);
        assert_eq!(a[0][12..15], [0., 1., 0.]);
        assert!((a[0][15] - 2.).abs() < 1e-5);
        a[0][8] = 0.;
        a[0][10] = 1.;
        let (blue, m) = r.sample(&mut a, 0.);
        assert_eq!(n, m);
        for i in 0..n {
            assert_eq!(red[i][1][0], blue[i][1][2]);
            assert_eq!(blue[i][1][0], 0.);
        }
        a[0][5] = 1.;
        r.sample(&mut a, 0.);
        assert_eq!(a[0][12..16], [0.; 4]);
        a[0][10] = 0.;
        assert_eq!(r.sample(&mut a, 1.).1, 0);
    }
    #[test]
    fn bounce_uses_nearest_receiver_and_follows_level() {
        let mut r = room();
        r.panel([0., 0.75, 0.], [2., 0.5, 1.], 0.77, [1.; 3]);
        let mut lit = [spot()];
        let (probe, n) = r.sample(&mut lit, 0.);
        assert_eq!(lit[0][12..16], [0., 1., 0., 1.]);
        let mut half = spot();
        half[8] = 0.5;
        let (faint, m) = r.sample(&mut [half], 0.);
        assert!(n > 0 && n == m);
        for i in 0..n {
            assert!(probe[i][0][1] >= 1.0 && probe[i][0][1] < 2.);
            assert_eq!(probe[i][1][1..3], [0.; 2]);
            assert_eq!(probe[i][1][0] * 0.5, faint[i][1][0]);
        }
        let mut laser = spot();
        laser[3] = -0.004;
        assert_eq!(r.sample(&mut [laser], 1.).1, 0);
        assert_eq!(r.sample(&mut [], 1.).1, 0);
    }
    #[test]
    fn oriented_panels_and_parallel_misses() {
        let mut r = room();
        r.panel(
            [1., 2., 0.],
            [3., 2., 0.1],
            std::f32::consts::FRAC_PI_2,
            [1.; 3],
        );
        let panel = &r.panels[1];
        let d = [1., 0., 0.];
        assert!((panel.intersection([0., 2., 0.], d, 5.).unwrap().0 - 0.95).abs() < 1e-5);
        assert!(panel.intersection([0., 2., 2.], d, 5.).is_none());
        assert!(panel.intersection([0., 2., 0.], d, 0.7).is_none());
    }
}
