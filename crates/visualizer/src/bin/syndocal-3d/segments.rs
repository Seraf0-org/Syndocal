//! Compile the desk's physical cell -> logical color -> control bindings once.
//! The same per-cell RGB drives the LEDs, projected light and room response.
use crate::{catalog::Kind, geometry::V};
use protocol::{
    AttributeResolution, FixtureStageColorRole as Role, PatchedFixtureSummary as Fixture,
};
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
enum Channel {
    Color(usize),
    Master,
    Local,
}
#[derive(Default)]
struct Group {
    controls: Vec<(usize, Channel)>,
    rgb: V,
}
pub struct Cell {
    pub at: [f32; 2],
    group: usize,
}
pub struct Segments {
    pub cells: Vec<Cell>,
    groups: Vec<Group>,
}

fn descriptor(s: &str) -> (Option<Channel>, Option<usize>) {
    let name: String = s
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let base = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let index = name[base.len()..].parse().ok();
    let short = ["coloradd", "colorrgb", "color", "generic"]
        .iter()
        .find_map(|p| base.strip_prefix(p))
        .unwrap_or(base);
    let channel = match short {
        "r" | "red" => Channel::Color(0),
        "g" | "green" => Channel::Color(1),
        "b" | "blue" => Channel::Color(2),
        "w" | "white" | "warmwhite" | "coldwhite" | "coolwhite" => Channel::Color(3),
        "a" | "amber" => Channel::Color(4),
        "uv" | "ultraviolet" => Channel::Color(5),
        "dimmer" | "intensity" | "masterdimmer" | "masterintensity" => Channel::Master,
        _ => return (None, index),
    };
    (Some(channel), index)
}

fn value(f: &Fixture, index: usize, frame: Option<&[u8]>) -> f32 {
    let c = &f.controls[index];
    let raw = if let Some(frame) = frame {
        let byte = |ch: usize| {
            c.offsets
                .get(ch)
                .and_then(|&o| (usize::from(f.address) + usize::from(o)).checked_sub(2))
                .filter(|&i| i < 512)
                .and_then(|i| frame.get(i))
                .copied()
                .unwrap_or(0) as u16
        };
        if c.resolution == AttributeResolution::SixteenBit {
            (byte(0) << 8) | byte(1)
        } else {
            byte(0) * 257
        }
    } else {
        f.attribute_values
            .iter()
            .rev()
            .find(|v| c.attribute.eq_ignore_ascii_case(&v.attribute))
            .map_or(c.default_value, |v| v.value)
    };
    raw as f32 / 65535.
}

impl Group {
    fn read(&mut self, f: &Fixture, frame: Option<&[u8]>) {
        let mut color = [0_f32; 6];
        let mut dim = [None::<f32>; 2];
        let mut additive = false;
        for &(index, ch) in &self.controls {
            let level = value(f, index, frame);
            match ch {
                Channel::Color(role) => {
                    color[role] = (color[role] + level).min(1.);
                    additive = true;
                }
                Channel::Master | Channel::Local => {
                    let i = usize::from(matches!(ch, Channel::Local));
                    dim[i] = Some(dim[i].unwrap_or(0.).max(level));
                }
            }
        }
        let [r, g, b, w, a, u] = color;
        let level = dim[0].unwrap_or(1.) * dim[1].unwrap_or(1.);
        let rgb = if additive {
            [r + w + a, g + w + 0.66 * a, b + w + 0.72 * u]
        } else if dim.iter().any(Option::is_some) {
            [1.; 3]
        } else {
            [0.; 3]
        };
        self.rgb = rgb.map(|v| v.min(1.).powi(2) * level);
    }
}

/// Match the mapping editor's numbered controls and named geometry fallback.
fn inferred(f: &Fixture, kind: Kind) -> Vec<Group> {
    let channels: Vec<_> = f
        .controls
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let (role, index) = descriptor(&c.attribute);
            let (alt, number) = descriptor(&c.channel_name);
            Some((
                i,
                role.or(alt)?,
                index.or(number),
                c.geometry
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty()),
            ))
        })
        .collect();
    let mut numbers = BTreeSet::new();
    let mut names = BTreeSet::new();
    for &(_, ch, num, name) in &channels {
        if matches!(ch, Channel::Color(_)) {
            numbers.insert(num.unwrap_or(1));
            if let Some(name) = name {
                names.insert(name);
            }
        }
    }
    if numbers.len() <= 1 && names.len() <= 1 {
        numbers = channels.iter().filter_map(|(_, _, i, _)| *i).collect();
    }
    let numbered = numbers.len() > 1;
    let mut names: Vec<_> = names.into_iter().collect();
    names.sort_by_key(|name| {
        f.geometries
            .iter()
            .position(|g| g.name == *name)
            .unwrap_or(usize::MAX)
    });
    let n = if numbered { numbers.len() } else { names.len() };
    if n <= 1
        && matches!(kind, Kind::Par | Kind::MegaParEp | Kind::MegaParPlus)
        && channels
            .iter()
            .any(|(_, c, _, _)| matches!(c, Channel::Color(4 | 5)))
    {
        return vec![Group {
            controls: channels
                .into_iter()
                .map(|(index, ch, _, _)| (index, ch))
                .collect(),
            ..Default::default()
        }];
    }
    if n <= 1 || n > protocol::FIXTURE_STAGE_LAYOUT_MAX_ENTRIES {
        return Vec::new();
    }
    let mut groups: Vec<_> = (0..n).map(|_| Group::default()).collect();
    for (i, kind, num, name) in channels {
        let id = if numbered {
            let index = num.or_else(|| matches!(kind, Channel::Color(_)).then_some(1));
            if let Some(index) = index {
                let Some(slot) = numbers.iter().position(|&n| n == index) else {
                    continue;
                };
                Some(slot)
            } else {
                None
            }
        } else {
            name.and_then(|s| names.iter().position(|&n| n == s))
        };
        if let Some(slot) = id {
            let local = if matches!(kind, Channel::Master) {
                Channel::Local
            } else {
                kind
            };
            groups[slot].controls.push((i, local));
        } else {
            for group in &mut groups {
                group.controls.push((i, kind));
            }
        }
    }
    groups
}

impl Segments {
    pub fn new(f: &Fixture, kind: Kind) -> Option<Self> {
        if kind.laser() {
            return None;
        }
        // Map 2D grid offsets onto the actual aperture rather than treating
        // five plan units per LED as five metres of hardware.
        let face = match kind {
            Kind::MegaBar => [0.956 * 80. / 79. / 0.997, 0.046],
            Kind::Bar => [1., 0.056],
            Kind::TiltBar => [0.88, 0.08],
            Kind::Strongpoint => [0.436 * 48. / 47., 0.199 * 20. / 19.],
            Kind::Matrix => [0.496, 0.248],
            Kind::Blinder => [0.52, 0.26],
            Kind::Blinder4 => [0.464, 0.464],
            _ => [kind.spec().radius * 2.; 2],
        };
        let mut cells = vec![];
        let groups = if let Some(layout) = &f.stage_layout {
            let mut groups = layout
                .logical_segments
                .iter()
                .map(|s| {
                    let mut controls: Vec<_> = s
                        .color_controls
                        .iter()
                        .map(|c| {
                            let id = match c.role {
                                Role::Red => 0,
                                Role::Green => 1,
                                Role::Blue => 2,
                                Role::White => 3,
                                Role::Amber => 4,
                                Role::Uv => 5,
                            };
                            (c.control_index as usize, Channel::Color(id))
                        })
                        .collect();
                    if let Some(master) = layout.global_dimmer_control_index {
                        controls.push((master as usize, Channel::Master));
                    }
                    Group {
                        controls,
                        ..Default::default()
                    }
                })
                .collect::<Vec<_>>();
            if groups.is_empty() {
                groups.push(Group::default());
            }
            let mut lo = [f32::INFINITY; 2];
            let mut hi = [f32::NEG_INFINITY; 2];
            for c in &layout.cells {
                let p = [c.offset_x, -c.offset_z];
                for i in 0..2 {
                    lo[i] = lo[i].min(p[i]);
                    hi[i] = hi[i].max(p[i]);
                }
            }
            let size = [layout.cell_width, layout.cell_depth];
            for c in &layout.cells {
                let p = [c.offset_x, -c.offset_z];
                let at = [0, 1]
                    .map(|i| face[i] * (p[i] - (lo[i] + hi[i]) * 0.5) / (hi[i] - lo[i] + size[i]));
                cells.push(Cell {
                    at,
                    group: c.logical_segment_index.unwrap_or(0) as usize,
                });
            }
            groups
        } else {
            let groups = inferred(f, kind);
            let n = groups.len();
            let vertical = kind == Kind::Strongpoint && n >= 4 && n.is_multiple_of(4);
            let cols = if vertical {
                4
            } else if kind == Kind::Matrix && n == 32 {
                8
            } else if kind == Kind::Blinder4 && n == 4 {
                2
            } else {
                n.max(1)
            };
            let rows = n / cols;
            for group in 0..n {
                let (x, y) = if vertical {
                    (group / rows, group % rows)
                } else {
                    (group % cols, rows - 1 - group / cols)
                };
                let at = [
                    face[0] * ((x as f32 + 0.5) / cols as f32 - 0.5),
                    face[1] * ((y as f32 + 0.5) / rows as f32 - 0.5),
                ];
                cells.push(Cell { at, group });
            }
            groups
        };
        if cells.is_empty() {
            return None;
        }
        cells.sort_by(|a, b| {
            a.at[0]
                .total_cmp(&b.at[0])
                .then(a.at[1].total_cmp(&b.at[1]))
        });
        Some(Self { groups, cells })
    }
    pub fn read(&mut self, f: &Fixture, frame: Option<&[u8]>) {
        for g in &mut self.groups {
            g.read(f, frame);
        }
    }
    // A physical-only layout uses the fixture's single computed color.
    pub fn apply_shared_color(&mut self, rgb: V) {
        if self.groups.len() == 1 && self.groups[0].controls.is_empty() {
            self.groups[0].rgb = rgb;
        }
    }
    pub fn rgb(&self, i: usize) -> V {
        self.groups[self.cells[i].group].rgb
    }
    pub fn nearest(&self, p: [f32; 2]) -> usize {
        let dist = |c: &Cell| (c.at[0] - p[0]).powi(2) + (c.at[1] - p[1]).powi(2);
        self.cells
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| dist(a).total_cmp(&dist(b)))
            .unwrap()
            .0
    }
}
