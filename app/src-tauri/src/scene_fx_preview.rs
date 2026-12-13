//! Lets the stage draw a scene's FX as the engine would play them. Each window
//! keeps its own compiled FX; nothing here reaches the engine or an output.
use engine::{EffectPreview, EngineHandle};
use protocol::{EffectParamsSnapshot, FixtureId, ProgrammerValueSummary};
use serde::Deserialize;
use std::{collections::HashMap, sync::Mutex};

#[derive(Default)]
pub struct SceneFxPreviews(Mutex<HashMap<String, WindowPreview>>);

struct WindowPreview {
    effects: EffectPreview,
    base: HashMap<FixtureId, HashMap<String, u16>>,
}

#[derive(Deserialize)]
pub struct SceneFxPreviewRequest {
    /// The FX to compile; absent keeps the ones sent before.
    #[serde(default)]
    effects: Option<Vec<EffectParamsSnapshot>>,
    /// The values under the FX; absent keeps the ones sent before.
    #[serde(default)]
    values: Option<Vec<ProgrammerValueSummary>>,
    bpm: f32,
    elapsed_ms: f64,
}

impl SceneFxPreviews {
    pub fn sample(
        &self,
        window: &str,
        engine: &EngineHandle,
        request: SceneFxPreviewRequest,
    ) -> Result<Vec<ProgrammerValueSummary>, String> {
        let compiled = request
            .effects
            .map(|effects| EffectPreview::new(&engine.snapshot().fixtures, &effects));
        let mut previews = self
            .0
            .lock()
            .map_err(|_| "Scene FX preview state is unavailable".to_string())?;
        if let Some(effects) = compiled {
            let base = previews
                .remove(window)
                .map(|preview| preview.base)
                .unwrap_or_default();
            previews.insert(window.to_string(), WindowPreview { effects, base });
        }
        let preview = previews
            .get_mut(window)
            .ok_or("No scene FX preview is open in this window")?;
        if let Some(values) = request.values {
            preview.base.clear();
            for value in values {
                preview
                    .base
                    .entry(value.fixture_id)
                    .or_default()
                    .insert(value.attribute, value.value);
            }
        }
        Ok(preview
            .effects
            .sample(&preview.base, request.bpm, request.elapsed_ms))
    }
}
