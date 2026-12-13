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
#[derive(Deserialize, Clone, PartialEq)]
struct Cue {
    #[serde(default)]
    id: Option<u64>,
    label: String,
    targets: Vec<CueFixtureTarget>,
}

#[derive(Clone, PartialEq)]
pub struct Show {
    pub style: crate::structure::Style,
    pub patch: VisualizerSnapshot,
    pub source_ids: Vec<u64>,
    cues: Vec<Cue>,
    saved: Vec<DmxUniversePreview>,
    saved_values: Vec<Vec<protocol::AttributeValueSummary>>,
}

/// The stage map has no unit. Light needs metres, and no stage this viewer is
/// for is wider than 60 m, so a wider map is taken to count in 10 cm steps.
fn plan_to_metres(p: &mut Patch) {
    let points = p
        .fixtures
        .iter()
        .map(|f| [f.position.x, f.position.z])
        .chain(p.stage_objects.iter().flat_map(|o| {
            let (sin, cos) = o.rotation_deg.to_radians().sin_cos();
            let x = (o.width * cos).abs().max((o.depth * sin).abs()) * 0.5;
            let z = (o.width * sin).abs().max((o.depth * cos).abs()) * 0.5;
            [[o.x - x, o.z - z], [o.x + x, o.z + z]]
        }));
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for point in points {
        for axis in 0..2 {
            low[axis] = low[axis].min(point[axis]);
            high[axis] = high[axis].max(point[axis]);
        }
    }
    if (high[0] - low[0]).max(high[1] - low[1]) <= 60. {
        return;
    }
    for f in &mut p.fixtures {
        f.position.x *= 0.1;
        f.position.y *= 0.1;
        f.position.z *= 0.1;
        f.plan_length = f.plan_length.map(|length| length * 0.1);
    }
    for o in &mut p.stage_objects {
        o.x *= 0.1;
        o.z *= 0.1;
        o.width *= 0.1;
        o.depth *= 0.1;
    }
}

impl Show {
    pub fn open(bytes: &[u8]) -> Result<Self, String> {
        let file: File =
            serde_json::from_slice(bytes).map_err(|e| format!("Invalid .sdc · {e}"))?;
        if file.app != "Syndocal" || !matches!(file.version, 1 | 2) {
            return Err("Expected a Syndocal .sdc v1 or v2 file".into());
        }
        Self::from_patch(file.snapshot)
    }

    pub fn remote(bytes: &[u8]) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Reply {
            ok: bool,
            #[serde(rename = "type")]
            kind: String,
            snapshot: Patch,
        }
        let reply: Reply =
            serde_json::from_slice(bytes).map_err(|_| "Editor snapshot unavailable")?;
        if !reply.ok || reply.kind != "snapshot" {
            return Err("Unexpected editor reply".into());
        }
        Self::from_patch(reply.snapshot)
    }

    fn from_patch(mut p: Patch) -> Result<Self, String> {
        let source_ids = p.fixtures.iter().map(|f| f.id).collect();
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
            protocol::validate_fixture_stage_layout(f)
                .map_err(|_| "Invalid cell or segment binding")?;
            f.id = id;
        }
        plan_to_metres(&mut p);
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
            style: Default::default(),
            source_ids,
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

    pub fn matching_cue(&self, old: &Self, index: usize) -> Option<usize> {
        let cue = old.cues.get(index)?;
        self.cues.iter().position(|c| match cue.id {
            Some(_) => c.id == cue.id,
            None => c.label == cue.label,
        })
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

        show.patch.fixtures.clear();
        show.patch.dmx_previews.clear();
        let mut place = |kind: &str, x: f32, y: f32, z: f32| {
            let i = show.patch.fixtures.len();
            fixture.id = (i + 1) as u64;
            fixture.label = format!("{kind} {:02}", i + 1);
            fixture.profile_name = kind.into();
            fixture.address = (i * 8 + 1) as u16;
            fixture.position = Vec3 { x, y, z };
            show.patch.fixtures.push(fixture.clone());
        };
        for (kind, y, z) in [
            ("Beam", 5.9, -3.6),
            ("Wash", 5.9, 1.1),
            ("Spot", 0.46, -0.54),
        ] {
            for i in 0..8 {
                place(kind, (i as f32 - 3.5) * 1.9, y, z);
            }
        }
        for side in [-1., 1.] {
            place("Laser", side * 5.92, 0.66, -1.22);
            place("Blinder", side * 3.48, 0.70, -2.09);
            place("PAR", side * 7.02, 0.18, 0.76);
            for x in [0.64, 1.71, 4.65] {
                place("LED Bar", side * x, 0.62, -1.02);
            }
        }
        show.source_ids = show.patch.fixtures.iter().map(|f| f.id).collect();
        show
    }

    pub fn animate(&mut self, seconds: f32) {
        let t = seconds;
        let lift = (0.5 + 0.5 * (t * 0.57).cos()).powi(2);
        let fade = ((t * 0.38 - 1.5).sin() * 1.65 + 0.5).clamp(0., 1.);
        let amber = fade * fade * (3. - 2. * fade);
        for (i, f) in self.patch.fixtures.iter_mut().enumerate() {
            let x = f.position.x;
            let side = x.signum();
            let wave = (t * 0.64 + x.abs() * 0.23).sin();
            let pulse = (t * 1.5 - x.abs() * 0.62).cos();
            let (aim, rgb, dimmer, angle): ([f32; 3], [f32; 3], f32, f32) =
                match f.profile_name.as_str() {
                    "Beam" => (
                        [
                            x * (-0.25 + 0.28 * wave - 0.62 * amber) - side * 0.28,
                            -5.9,
                            5.6 + 1.49 * wave,
                        ],
                        [
                            0.44 + 0.31 * lift + 0.56 * amber,
                            0.77 + 0.09 * lift - 0.20 * amber,
                            1. - 0.78 * amber,
                        ],
                        0.66 + 0.14 * pulse,
                        1.6 + 0.72 * lift,
                    ),
                    "Wash" => (
                        [-x * 0.26, -5.3, -3.8 + 0.56 * wave],
                        [
                            0.25 + 0.37 * (1. - lift) + 0.31 * amber,
                            0.29 - 0.17 * amber,
                            1. - 0.82 * amber,
                        ],
                        0.35 + 0.21 * wave,
                        17.5,
                    ),
                    "Spot" => (
                        [x * (0.34 - 0.28 * wave), 6.6, -2. + 0.9 * wave],
                        [0.09 + 0.91 * amber, 0.67 + 0.18 * pulse, 1. - 0.57 * amber],
                        0.54 + 0.26 * pulse,
                        4.7,
                    ),
                    "Laser" => (
                        [-side * 0.84, 0., 1.],
                        [0.05, 1., 0.83],
                        (0.055 + 0.24 * lift) * (1. - amber),
                        0.1,
                    ),
                    "PAR" => (
                        [-side * 0.5, 1.1, 0.48],
                        [1., 0.42, 0.12],
                        0.32 + 0.15 * pulse,
                        14.,
                    ),
                    "Blinder" => (
                        [0., 0., 1.],
                        [1., 0.59, 0.26],
                        0.022 + 0.045 * pulse.max(0.).powi(3),
                        38.,
                    ),
                    _ => (
                        [0., 0., 1.],
                        [1., 0.50, 0.18],
                        0.06 + 0.07 * pulse.max(0.),
                        24.,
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
                g.beam_angle_deg = Some(angle * 0.79);
                g.beam_radius = Some(if i < 8 {
                    0.085
                } else if i < 16 {
                    0.145
                } else {
                    0.085
                });
            }
        }
    }
}
