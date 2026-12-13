//! Renders FX for a stage preview without touching the running engine.
use super::*;
use protocol::ProgrammerValueSummary;

/// FX compiled the way the engine compiles them, over a private copy of the
/// patch. It holds no output, so sampling it never reaches a fixture.
pub struct EffectPreview {
    fixtures: Vec<RuntimeFixture>,
    effects: Vec<RuntimeEffect>,
    epoch: Instant,
}

impl EffectPreview {
    /// An FX that does not resolve against the patch is left out, as it would
    /// be silent in the show.
    pub fn new(fixtures: &[PatchedFixtureSummary], effects: &[EffectParamsSnapshot]) -> Self {
        let epoch = Instant::now();
        let output = DmxOutputConfig {
            enabled: false,
            ..DmxOutputConfig::default()
        };
        let mut runtime = EngineRuntime::new_with_shared_telemetry_and_ownership(
            output,
            Arc::new(EngineSharedTelemetry::new()),
            OutputOwnershipGate::for_role(MachineOutputRole::Standby),
            Arc::new(RwLock::new(HashMap::new())),
            Arc::new(RwLock::new(TimelineAudioProjectionAuthority::default())),
            Arc::new(AtomicU64::new(1)),
            Arc::new(AtomicU64::new(1)),
            #[cfg(test)]
            (
                Arc::new(AtomicBool::new(false)),
                Arc::new(AtomicBool::new(false)),
            ),
        );
        runtime.fixtures = fixtures.iter().map(runtime_fixture_from_snapshot).collect();
        let effects = effects
            .iter()
            .enumerate()
            .filter_map(|(index, params)| {
                runtime
                    .runtime_effect_from_params_snapshot(index as EffectId + 1, params, epoch)
                    .ok()
            })
            .collect();
        Self {
            fixtures: std::mem::take(&mut runtime.fixtures),
            effects,
            epoch,
        }
    }

    /// The channels the FX change `elapsed_ms` after they started, over `base`.
    pub fn sample(
        &self,
        base: &HashMap<FixtureId, HashMap<String, u16>>,
        bpm: f32,
        elapsed_ms: f64,
    ) -> Vec<ProgrammerValueSummary> {
        let elapsed = if elapsed_ms.is_finite() {
            elapsed_ms.clamp(0.0, 86_400_000.0) / 1000.0
        } else {
            0.0
        };
        let now = self.epoch + Duration::from_secs_f64(elapsed);
        let bpm = clamp_bpm(bpm);
        let beats = elapsed * f64::from(bpm) / 60.0;
        let clock = ClockSnapshot {
            bpm,
            beat_phase: beats.fract() as f32,
            beat_counter: beats as u64,
            tap_count: 0,
            source: ClockSource::Manual,
            external_sync_age_ms: None,
            external_sync_locked: false,
        };
        let mut sampled = Vec::new();
        for fixture in &self.fixtures {
            let stored = base.get(&fixture.id);
            for control in &fixture.profile.dmx_modes[fixture.mode_index].controls {
                let base_value = stored
                    .and_then(|values| values.get(&control.attribute))
                    .copied()
                    .unwrap_or(control.default_value);
                let value = self.effects.iter().fold(base_value, |value, effect| {
                    apply_runtime_effect_to_attribute(
                        effect,
                        fixture,
                        &control.attribute,
                        value,
                        now,
                        &clock,
                        1.0,
                    )
                });
                if value != base_value {
                    sampled.push(ProgrammerValueSummary {
                        fixture_id: fixture.id,
                        attribute: control.attribute.clone(),
                        value,
                    });
                }
            }
        }
        sampled
    }
}

#[cfg(test)]
#[path = "effect_preview_tests.rs"]
mod tests;
