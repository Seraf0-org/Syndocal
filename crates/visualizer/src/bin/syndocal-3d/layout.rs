//! Independent 3D placements. No attributes, DMX values, paths, or credentials
//! are read from or written to a layout. IDs are from the show, not draw slots.
use super::{geometry::V, pick::Pick, show::Show, Result};
use protocol::{Rotation3, StageObjectKind, StageObjectSummary, Vec3};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet, VecDeque},
    io::{Read, Write},
    path::Path,
};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Placement {
    position: Vec3,
    rotation: Rotation3,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    version: u32,
    fixtures: BTreeMap<u64, Placement>,
    objects: Vec<StageObjectSummary>,
    surfaces: BTreeMap<u64, [f32; 4]>,
}

impl Layout {
    pub fn of(show: &Show) -> Self {
        Self {
            version: 1,
            fixtures: show
                .source_ids
                .iter()
                .zip(&show.patch.fixtures)
                .map(|(&id, f)| {
                    (
                        id,
                        Placement {
                            position: f.position,
                            rotation: f.rotation,
                        },
                    )
                })
                .collect(),
            objects: show.patch.stage_objects.clone(),
            surfaces: show
                .patch
                .video_outputs
                .iter()
                .map(|o| {
                    let m = &o.mapping;
                    (o.id, [m.stage_x, m.stage_y, m.stage_z, m.rotation_deg])
                })
                .collect(),
        }
    }
    pub fn apply(&self, show: &mut Show) {
        for (id, f) in show.source_ids.iter().zip(&mut show.patch.fixtures) {
            if let Some(p) = self.fixtures.get(id) {
                f.position = p.position;
                f.rotation = p.rotation;
            }
        }
        show.patch.stage_objects.clone_from(&self.objects);
        for o in &mut show.patch.video_outputs {
            if let Some(&[x, y, z, angle]) = self.surfaces.get(&o.id) {
                let m = &mut o.mapping;
                m.stage_x = x;
                m.stage_y = y;
                m.stage_z = z;
                m.rotation_deg = angle;
            }
        }
    }
    pub fn align(&mut self, source: &Self, only: Option<Pick>, include_stage: bool) -> bool {
        match only {
            None if !include_stage => self.fixtures.clone_from(&source.fixtures),
            None => *self = source.clone(),
            Some(Pick::Lamp(id)) => {
                let Some(p) = source.fixtures.get(&id) else {
                    return false;
                };
                self.fixtures.insert(id, p.clone());
            }
            Some(Pick::Object(id)) => {
                let Some(o) = source.objects.iter().find(|o| o.id == id) else {
                    return false;
                };
                let Some(target) = self.objects.iter_mut().find(|o| o.id == id) else {
                    return false;
                };
                if target.kind != o.kind {
                    return false;
                }
                *target = o.clone();
            }
        }
        true
    }
    pub fn move_by(&mut self, pick: Pick, [x, y, z]: V, yaw: f32, pitch: f32, size: [f32; 2]) {
        let offset = |v: f32, d: f32| (v + d).clamp(-10000., 10000.);
        match pick {
            Pick::Lamp(id) => {
                if let Some(f) = self.fixtures.get_mut(&id) {
                    f.position.x = offset(f.position.x, x);
                    f.position.y = offset(f.position.y, y);
                    f.position.z = offset(f.position.z, z);
                    f.rotation.yaw = (f.rotation.yaw + yaw) % 360.;
                    f.rotation.pitch = (f.rotation.pitch + pitch) % 360.;
                }
            }
            Pick::Object(id) => {
                if let Some(o) = self.objects.iter_mut().find(|o| o.id == id) {
                    o.x = offset(o.x, x);
                    o.z = offset(o.z, z);
                    o.rotation_deg = (o.rotation_deg + yaw) % 360.;
                    o.width = (o.width + size[0]).clamp(0.05, 1000.);
                    o.depth = (o.depth + size[1]).clamp(0.05, 1000.);
                }
            }
        }
    }
    pub fn insert(&mut self, kind: StageObjectKind, center: V) -> Pick {
        use StageObjectKind::*;
        let (width, depth) = match kind {
            Truss => (6., 0.36),
            Stage => (10., 6.),
            Screen => (4., 0.1),
            Mask => (3., 0.08),
            Riser => (2., 1.),
        };
        let id = (1..=u64::MAX)
            .rev()
            .find(|n| self.objects.iter().all(|o| o.id != *n))
            .unwrap();
        self.objects.push(StageObjectSummary {
            id,
            label: format!("3D {kind:?} {}", self.objects.len() + 1),
            kind,
            x: center[0],
            z: center[2],
            width,
            depth,
            rotation_deg: 0.,
            color: None,
        });
        Pick::Object(id)
    }
    pub fn remove(&mut self, id: u64) {
        self.objects.retain(|o| o.id != id);
    }
    pub fn read(path: &Path) -> Result<Self> {
        let mut data = Vec::new();
        std::fs::File::open(path)?
            .take(4_194_305)
            .read_to_end(&mut data)?;
        if data.len() > 4_194_304 {
            return Err("Layout exceeds 4 MiB".into());
        }
        let layout: Self = serde_json::from_slice(&data)?;
        let mut ids = HashSet::new();
        let valid = |v: f32| v.abs() <= 10000.;
        if layout.version != 1
            || layout.objects.len() > 1024
            || layout.objects.iter().any(|o| {
                !ids.insert(o.id)
                    || ![o.x, o.z, o.rotation_deg].into_iter().all(valid)
                    || !(0.001..=1000.).contains(&o.width)
                    || !(0.001..=1000.).contains(&o.depth)
            })
            || layout.fixtures.values().any(|f| {
                ![
                    f.position.x,
                    f.position.y,
                    f.position.z,
                    f.rotation.yaw,
                    f.rotation.pitch,
                    f.rotation.roll,
                ]
                .into_iter()
                .all(valid)
            })
            || !layout.surfaces.values().flatten().copied().all(valid)
        {
            return Err("Invalid 3D layout".into());
        }
        Ok(layout)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        if !path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("s3d"))
        {
            return Err("Choose a .s3d file".into());
        }
        let bytes = serde_json::to_vec(self)?;
        if bytes.len() > 4_194_304 || self.objects.len() > 1024 {
            return Err("Layout exceeds limit".into());
        }
        let temp = path.with_extension("s3d.writing");
        let mut file = std::fs::File::create_new(&temp)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(temp, path)?;
        Ok(())
    }
}

#[derive(Default)]
pub struct Editor {
    pub source: Option<Layout>,
    pub selected: Option<Pick>,
    pub enabled: bool,
    pub dirty: bool,
    undo: VecDeque<Layout>,
    redo: Vec<Layout>,
}
impl Editor {
    pub fn remember(&mut self, current: Layout) {
        if self.undo.len() >= 32 {
            self.undo.pop_front();
        }
        self.undo.push_back(current);
        self.redo.clear();
        self.dirty = true;
    }
    pub fn history(&mut self, current: Layout, redo: bool) -> Option<Layout> {
        let previous = if redo {
            let p = self.redo.pop()?;
            self.undo.push_back(current);
            p
        } else {
            let p = self.undo.pop_back()?;
            self.redo.push(current);
            p
        };
        self.dirty = true;
        Some(previous)
    }
}
