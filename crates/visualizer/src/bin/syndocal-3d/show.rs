use protocol::{
    CueFixtureTarget, DmxUniversePreview, PatchedFixtureSummary, StageObjectSummary, Vec3,
    VideoOutputSummary,
};
use serde::Deserialize;
use std::collections::HashMap;
use visualizer::VisualizerSnapshot;

// Read just the projection we need. Never resolve a show file's media or profile paths.
#[derive(Deserialize)]
struct File {
    app: String,
    version: u32,
    snapshot: Patch,
}

#[derive(Deserialize)]
struct Patch {
    fixtures: Vec<PatchedFixtureSummary>,
    #[serde(default)]
    stage_objects: Vec<StageObjectSummary>,
    video: Outputs,
    cues: Vec<Cue>,
    #[serde(default)]
    dmx_previews: Vec<DmxUniversePreview>,
    #[serde(default)]
    dmx_preview: Vec<u8>,
    output: Universe,
}

#[derive(Deserialize)]
struct Universe {
    universe: u16,
}
#[derive(Deserialize)]
struct Outputs {
    outputs: Vec<VideoOutputSummary>,
}
#[derive(Deserialize)]
struct Cue {
    label: String,
    targets: Vec<CueFixtureTarget>,
}

pub struct Show {
    pub patch: VisualizerSnapshot,
    cues: Vec<Cue>,
    saved: Vec<DmxUniversePreview>,
    saved_values: Vec<Vec<protocol::AttributeValueSummary>>,
}

impl Show {
    pub fn open(bytes: &[u8]) -> Result<Self, String> {
        let file: File =
            serde_json::from_slice(bytes).map_err(|e| format!("Invalid .sdc · {e}"))?;
        if file.app != "Syndocal" || !matches!(file.version, 1 | 2) {
            return Err("Expected a Syndocal .sdc v1 or v2 file".into());
        }
        let mut p = file.snapshot;
        // Dense local IDs keep cue targeting and laser lookup constant-time.
        let mut ids = HashMap::new();
        for (i, f) in p.fixtures.iter_mut().enumerate() {
            let id = (i + 1) as u64;
            if ids.insert(f.id, id).is_some()
                || !(1..=512).contains(&f.address)
                || f.controls.iter().any(|c| c.offsets.contains(&0))
            {
                return Err("Invalid fixture ID or DMX patch".into());
            }
            f.id = id;
        }
        p.cues.retain(|c| !c.targets.is_empty());
        for cue in &mut p.cues {
            for target in &mut cue.targets {
                target.fixture_id = *ids
                    .get(&target.fixture_id)
                    .ok_or("Cue references a missing fixture")?;
            }
        }
        if !p.dmx_preview.is_empty()
            && !p
                .dmx_previews
                .iter()
                .any(|f| f.universe == p.output.universe)
        {
            p.dmx_previews.push(DmxUniversePreview {
                universe: p.output.universe,
                values: p.dmx_preview,
            });
        }
        Ok(Self {
            saved: p.dmx_previews.clone(),
            saved_values: p
                .fixtures
                .iter()
                .map(|f| f.attribute_values.clone())
                .collect(),
            patch: VisualizerSnapshot {
                fixtures: p.fixtures,
                stage_objects: p.stage_objects,
                video_outputs: p.video.outputs,
                dmx_previews: p.dmx_previews,
                primary_dmx_universe: p.output.universe,
                primary_dmx_values: Vec::new(),
            },
            cues: p.cues,
        })
    }

    pub fn restore(&mut self) {
        for (fixture, values) in self.patch.fixtures.iter_mut().zip(&self.saved_values) {
            fixture.attribute_values.clone_from(values);
        }
        self.patch.dmx_previews.clone_from(&self.saved);
    }

    pub fn cue(&mut self, index: usize) -> Result<(), String> {
        if index >= self.cues.len() {
            return Err("Unknown cue".into());
        }
        self.restore();
        self.patch.dmx_previews.clear();
        for target in &self.cues[index].targets {
            let fixture = &mut self.patch.fixtures[target.fixture_id as usize - 1];
            for value in &target.values {
                if let Some(v) = fixture
                    .attribute_values
                    .iter_mut()
                    .find(|v| v.attribute.eq_ignore_ascii_case(&value.attribute))
                {
                    v.value = value.value;
                } else {
                    fixture.attribute_values.push(value.clone());
                }
            }
        }
        Ok(())
    }

    pub fn cue_label(&self, index: usize) -> Option<&str> {
        self.cues.get(index).map(|c| c.label.as_str())
    }
    pub fn cue_count(&self) -> usize {
        self.cues.len()
    }

    pub fn demo() -> Self {
        let mut show = Self::open(include_bytes!(
            "../../../../../samples/phase1-mini-show.sdc"
        ))
        .expect("bundled sample");
        let mut fixture = show.patch.fixtures.remove(0);
        fixture.geometries.retain(|g| g.kind == "Beam");
        for g in &mut fixture.geometries {
            g.parent = None;
            g.matrix[7] = 0.;
            g.matrix[11] = 0.;
            g.model_name = None;
            g.model_dimensions = None;
            g.model_primitive = None;
            g.beam_radius = Some(0.075);
        }
        show.patch.video_outputs.clear();
        show.patch.stage_objects.clear();
        show.cues.clear();
        show.saved_values.clear();
        use protocol::StageObjectKind::*;
        for (label, kind, x, z, width, depth) in [
            ("Deck", Stage, 0., 0., 16., 9.),
            ("Upstage", Truss, 0., -3.6, 15., 0.36),
            ("Downstage", Truss, 0., 1.1, 15., 0.36),
            ("Drums", Riser, 0., -2.1, 4.5, 2.5),
            ("Left", Riser, -4.65, -2.1, 3.5, 2.5),
            ("Right", Riser, 4.65, -2.1, 3.5, 2.5),
        ] {
            show.patch.stage_objects.push(StageObjectSummary {
                id: show.patch.stage_objects.len() as u64 + 1,
                label: label.into(),
                kind,
                x,
                z,
                width,
                depth,
                rotation_deg: 0.,
                color: None,
            });
        }
        for i in 0..24 {
            let bank = i / 8;
            let x = (i % 8) as f32 * 1.9 - 6.65;
            fixture.id = i + 1;
            fixture.label = format!(
                "{} {:02}",
                ["Back", "Front", "Floor"][bank as usize],
                i % 8 + 1
            );
            fixture.address = (i * 8 + 1) as u16;
            fixture.position = Vec3 {
                x,
                y: if bank == 2 { 0.32 } else { 5.9 },
                z: [-3.6, 1.1, -0.5][bank as usize],
            };
            show.patch.fixtures.push(fixture.clone());
        }
        show
    }

    pub fn animate(&mut self, seconds: f32) {
        for (i, f) in self.patch.fixtures.iter_mut().enumerate() {
            let x = f.position.x;
            let wave = (seconds * 0.63 + x * 0.35).sin();
            let pulse = (seconds * 0.86 - x * 0.55).cos();
            let (aim, rgb, dimmer, angle): ([f32; 3], [f32; 3], f32, f32) = match i / 8 {
                0 => (
                    [x * 0.5 + wave * 2.4, -5.9, 6.0 + pulse * 1.6],
                    [0.10, 0.58, 1.0],
                    0.98,
                    10.,
                ),
                1 => (
                    [-x * 0.48 - wave * 2.1, -5.9, -1.4 + pulse * 1.2],
                    [0.66, 0.30, 1.0],
                    0.83,
                    7.,
                ),
                _ => (
                    [x * 0.44 + wave * 1.1, 5.6, -3.0 + pulse * 0.7],
                    [1.0, 0.55, 0.21],
                    0.76 + 0.21 * pulse,
                    4.,
                ),
            };
            f.rotation.yaw = aim[0].atan2(aim[2]).to_degrees();
            f.rotation.pitch = (-aim[1]).atan2(aim[0].hypot(aim[2])).to_degrees();
            for (a, value) in f
                .attribute_values
                .iter_mut()
                .zip([dimmer, rgb[0], rgb[1], rgb[2]])
            {
                a.value = (value * 65535.) as u16;
            }
            if let Some(g) = f.geometries.first_mut() {
                g.field_angle_deg = Some(angle);
            }
        }
    }
}
