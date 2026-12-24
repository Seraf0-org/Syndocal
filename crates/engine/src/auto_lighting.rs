//! Auto Lighting: picks scenes from the live sound, and keeps the desk clock
//! on the music's tempo.
//!
//! It starts scenes the way an operator does, and steps back for anyone else:
//! a scene, executor or blackout used by hand, a timeline, or external
//! timecode puts it on hold until somebody resumes it.
use super::*;
use protocol::auto_lighting::{
    AutoLightingAction, AutoLightingConfig, AutoLightingMode, AutoLightingSnapshot,
    AutoLightingStatus, SongLevel,
};

const COMMAND_TTL: Duration = Duration::from_secs(2);
const ACK_TIMEOUT: Duration = Duration::from_secs(3);
/// Below this the detected tempo is not trusted. On five full songs every
/// estimate above it was right; at 0.4 one was two thirds of the real tempo.
const MIN_TEMPO_CONFIDENCE: f32 = 0.45;
const TEMPO_INTERVAL: Duration = Duration::from_millis(500);
/// External timecode counts as in charge until it has been away this long.
const EXTERNAL_CLOCK_RELEASE: Duration = Duration::from_secs(2);
/// A new level waits at least this many beats after the last scene.
const MIN_BEATS_BETWEEN_SCENES: u64 = 4;

const LEVEL_SMOOTHING_SECONDS: f32 = 3.0;
const LEVEL_HISTORY_INTERVAL_SECONDS: f32 = 0.5;
const LEVEL_HISTORY_LEN: usize = 240;
const LEVEL_MIN_HISTORY: usize = 16;
const LEVEL_DWELL_SECONDS: f32 = 6.0;
const SILENCE_DB: f32 = -60.0;
const CALM_BELOW_LOUDEST_DB: f32 = 9.0;
const FEATURE_DB_FLOOR: f32 = -72.0;
/// The upper quarter of the logarithmic feature bands starts near 4 kHz.
/// Cymbals and bright synths separate a chorus from a verse better than
/// loudness, which mastering keeps nearly constant.
const HIGH_BAND_SHARE: f32 = 0.75;
const HIGH_BAND_WEIGHT: f32 = 3.0;

/// Judges the level of the music against its own recent range.
#[derive(Debug, Clone, Default)]
struct SongLevelTracker {
    loudness_power: f32,
    high_power: f32,
    /// Brightness-weighted level and loudness, one entry per half second.
    history: VecDeque<(f32, f32)>,
    since_history: f32,
    /// Time since the sound began.
    heard: f32,
    since_change: f32,
    loudest: f32,
    ceiling: f32,
    floor: f32,
    level: SongLevel,
    silent: bool,
}

impl SongLevelTracker {
    fn update(&mut self, features: &LiveAudioReactiveFeatures, seconds: f32, sensitivity: u8) {
        let seconds = seconds.clamp(0.0, 0.25);
        // A song that has just begun is judged by what has been heard of it;
        // smoothing up from silence would look like a build-up.
        self.heard = if self.silent { 0.0 } else { self.heard + seconds };
        let smoothing = self.heard.clamp(0.05, LEVEL_SMOOTHING_SECONDS);
        let blend = 1.0 - (-seconds / smoothing).exp();
        self.loudness_power += (features.rms * features.rms - self.loudness_power) * blend;
        self.high_power += (high_band_power(features) - self.high_power) * blend;
        self.since_change += seconds;
        let loudness = 10.0 * (self.loudness_power + 1.0e-9).log10();
        self.silent = loudness < SILENCE_DB;
        if self.silent {
            // Between songs: calm, and the range of the last song is kept.
            self.change_to(SongLevel::Calm);
            return;
        }
        let brightness = 10.0 * (self.high_power + 1.0e-9).log10();
        let value = (loudness + HIGH_BAND_WEIGHT * brightness) / (1.0 + HIGH_BAND_WEIGHT);
        self.since_history += seconds;
        if self.history.is_empty() || self.since_history >= LEVEL_HISTORY_INTERVAL_SECONDS {
            self.since_history = 0.0;
            if self.history.len() == LEVEL_HISTORY_LEN {
                self.history.pop_front();
            }
            self.history.push_back((value, loudness));
            let mut values = self.history.iter().map(|entry| entry.0).collect::<Vec<_>>();
            let mut levels = self.history.iter().map(|entry| entry.1).collect::<Vec<_>>();
            self.ceiling = percentile(&mut values, 0.95);
            // Breaks and intros must not stretch the range the chorus is
            // measured in.
            values.retain(|value| *value > self.ceiling - 10.0);
            self.floor = percentile(&mut values, 0.10);
            self.loudest = percentile(&mut levels, 0.95);
        }

        let calm_limit = self.loudest - CALM_BELOW_LOUDEST_DB
            + if self.level == SongLevel::Calm { 1.5 } else { 0.0 };
        let range = self.ceiling - self.floor;
        // 50 puts the limit at 45 % of the range.
        let share = 0.85 - f32::from(sensitivity.min(100)) * 0.008;
        let margin = 0.1 * range + 0.1;
        let peak_limit = self.floor
            + range * share
            + if self.level == SongLevel::Peak {
                -margin
            } else {
                margin
            };
        let level = if loudness < calm_limit {
            SongLevel::Calm
        } else if self.history.len() < LEVEL_MIN_HISTORY || range < 0.8 || value <= peak_limit {
            SongLevel::Normal
        } else {
            SongLevel::Peak
        };
        self.change_to(level);
    }

    fn change_to(&mut self, level: SongLevel) {
        if level != self.level && self.since_change >= LEVEL_DWELL_SECONDS {
            self.level = level;
            self.since_change = 0.0;
        }
    }
}

fn high_band_power(features: &LiveAudioReactiveFeatures) -> f32 {
    let count = usize::from(features.band_count).min(features.bands.len());
    let first = (count as f32 * HIGH_BAND_SHARE) as usize;
    features.bands[first..count]
        .iter()
        .map(|level| 10.0_f32.powf((level.clamp(0.0, 1.0) - 1.0) * -FEATURE_DB_FLOOR / 10.0))
        .sum()
}

fn percentile(values: &mut [f32], share: f32) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f32::total_cmp);
    values[((values.len() - 1) as f32 * share).round() as usize]
}

#[derive(Debug, Clone, Default)]
pub(super) struct RuntimeAutoLighting {
    config: AutoLightingConfig,
    status: AutoLightingStatus,
    tracker: SongLevelTracker,
    last_feature: Option<(u64, u64, Instant)>,
    /// Level the current scene was chosen for.
    shown_level: Option<SongLevel>,
    last_beat: Option<u64>,
    last_change_beat: Option<u64>,
    change_requested: bool,
    recent: VecDeque<CueId>,
    random: u32,
    last_tempo_at: Option<Instant>,
    followed_bpm: Option<f32>,
}

impl RuntimeAutoLighting {
    pub(super) fn from_project(config: AutoLightingConfig) -> Self {
        Self {
            config: config.sanitized(),
            ..Self::default()
        }
    }

    pub(super) fn snapshot(&self) -> AutoLightingSnapshot {
        AutoLightingSnapshot {
            config: self.config.clone(),
            status: self.status.clone(),
        }
    }

    fn is_on(&self) -> bool {
        self.status.mode != AutoLightingMode::Off
    }

    fn hold(&mut self, mode: AutoLightingMode) {
        self.status.mode = mode;
        self.status.next_change_beat = None;
        self.change_requested = false;
    }

    /// An operator used the lighting: leave it to them.
    pub(super) fn note_command(&mut self, command: &EngineCommand) {
        if !operator_takes_lighting(command) {
            return;
        }
        if self.is_on() {
            self.hold(AutoLightingMode::Hold);
        }
        // A scene somebody pressed is theirs, even if it was already on.
        if let EngineCommand::ToggleCue(cue_id)
        | EngineCommand::TriggerCue(cue_id)
        | EngineCommand::TriggerCueWithDirection { cue_id, .. }
        | EngineCommand::ReleaseCue(cue_id) = command
        {
            self.note_scene_start(*cue_id);
        }
    }

    /// The scene is somebody else's from here on.
    pub(super) fn note_scene_start(&mut self, cue_id: CueId) {
        if self.status.current_cue_id == Some(cue_id) {
            self.status.current_cue_id = None;
        }
    }

    fn next_random(&mut self) -> usize {
        self.random = self.random.wrapping_add(0x9E37_79B9);
        let mut value = self.random;
        value = (value ^ (value >> 16)).wrapping_mul(0x85EB_CA6B);
        value = (value ^ (value >> 13)).wrapping_mul(0xC2B2_AE35);
        (value ^ (value >> 16)) as usize
    }
}

fn operator_takes_lighting(command: &EngineCommand) -> bool {
    matches!(
        command,
        EngineCommand::Blackout(_)
            | EngineCommand::SetAllBlackout(_)
            | EngineCommand::SetOutputBlackoutPublished { .. }
            | EngineCommand::TriggerPlaybackExecutorNext(_)
            | EngineCommand::TriggerPlaybackExecutorPrevious(_)
            | EngineCommand::ToggleCue(_)
            | EngineCommand::TriggerCue(_)
            | EngineCommand::TriggerCueWithDirection { .. }
            | EngineCommand::TriggerNextCue
            | EngineCommand::TriggerPreviousCue
            | EngineCommand::TriggerCueListNext(_)
            | EngineCommand::TriggerCueListPrevious(_)
            | EngineCommand::ReleaseCue(_)
    )
}

impl EngineHandle {
    /// Project setting, acknowledged after the snapshot shows it.
    pub fn set_auto_lighting_config(&self, config: AutoLightingConfig) -> Result<(), String> {
        let (ack, receiver) = mpsc::sync_channel(1);
        self.send(EngineCommand::SetAutoLightingConfigPublished {
            config,
            expires_at: Instant::now() + COMMAND_TTL,
            ack,
        })
        .map_err(|error| error.to_string())?;
        receiver
            .recv_timeout(ACK_TIMEOUT)
            .map_err(|error| format!("Auto Lighting setting acknowledgement failed: {error}"))?
    }

    pub fn control_auto_lighting(&self, action: AutoLightingAction) -> Result<(), String> {
        let (ack, receiver) = mpsc::sync_channel(1);
        self.send(EngineCommand::ControlAutoLightingPublished {
            action,
            expires_at: Instant::now() + COMMAND_TTL,
            ack,
        })
        .map_err(|error| error.to_string())?;
        receiver
            .recv_timeout(ACK_TIMEOUT)
            .map_err(|error| format!("Auto Lighting acknowledgement failed: {error}"))?
    }
}

impl EngineRuntime {
    pub(super) fn set_auto_lighting_config(
        &mut self,
        config: AutoLightingConfig,
    ) -> Result<(), String> {
        config.validate()?;
        self.auto_lighting.config = config;
        self.auto_lighting.recent.clear();
        self.refresh_auto_lighting_usable_scenes();
        Ok(())
    }

    pub(super) fn control_auto_lighting(
        &mut self,
        action: AutoLightingAction,
        now: Instant,
    ) -> Result<(), String> {
        let needs_running = match action {
            AutoLightingAction::Start => {
                self.start_auto_lighting(now)?;
                return Ok(());
            }
            AutoLightingAction::Stop => false,
            AutoLightingAction::FixLevel { .. } => false,
            AutoLightingAction::Hold | AutoLightingAction::Resume | AutoLightingAction::Next => {
                true
            }
        };
        if needs_running && !self.auto_lighting.is_on() {
            return Err("Auto Lighting is off".to_string());
        }
        match action {
            AutoLightingAction::Start => {}
            AutoLightingAction::Stop => self.auto_lighting.hold(AutoLightingMode::Off),
            AutoLightingAction::Hold => self.auto_lighting.hold(AutoLightingMode::Hold),
            AutoLightingAction::Resume => self.start_auto_lighting(now)?,
            AutoLightingAction::Next => {
                if self.auto_lighting.status.mode != AutoLightingMode::Running {
                    return Err("Auto Lighting is on hold".to_string());
                }
                self.auto_lighting.change_requested = true;
            }
            AutoLightingAction::FixLevel { level } => {
                self.auto_lighting.status.fixed_level = level;
            }
        }
        Ok(())
    }

    fn start_auto_lighting(&mut self, now: Instant) -> Result<(), String> {
        if self.show_owns_the_clock(now) {
            return Err(
                "Auto Lighting cannot start while a timeline or timecode is running".to_string(),
            );
        }
        self.refresh_auto_lighting_usable_scenes();
        if self
            .auto_lighting
            .config
            .all_scenes()
            .all(|cue_id| self.auto_lighting.status.unusable_cue_ids.contains(&cue_id))
        {
            return Err("Auto Lighting has no scene it can use".to_string());
        }
        self.auto_lighting.status.mode = if self.live_audio_source_is_fresh(now) {
            AutoLightingMode::Running
        } else {
            AutoLightingMode::NoSound
        };
        self.auto_lighting.shown_level = None;
        self.auto_lighting.last_beat = None;
        self.auto_lighting.last_change_beat = None;
        Ok(())
    }

    fn refresh_auto_lighting_usable_scenes(&mut self) {
        let mut unusable = self
            .auto_lighting
            .config
            .all_scenes()
            .filter(|cue_id| !self.auto_lighting_can_use(*cue_id))
            .collect::<Vec<_>>();
        unusable.sort_unstable();
        unusable.dedup();
        self.auto_lighting.status.unusable_cue_ids = unusable;
    }

    /// A scene that starts others by itself could light anything, and one that
    /// gives an excluded fixture any output is refused as a whole: a scene
    /// played without some of its fixtures is not what was authored.
    fn auto_lighting_can_use(&self, cue_id: CueId) -> bool {
        let Some(cue_index) = self.cues.iter().position(|cue| cue.id == cue_id) else {
            return false;
        };
        let cue = &self.cues[cue_index];
        if cue.follow_ms.is_some() || cue.child_timeline.is_some() {
            return false;
        }
        let groups = &self.auto_lighting.config.excluded_group_ids;
        if groups.is_empty() {
            return true;
        }
        let excluded = self
            .fixtures
            .iter()
            .filter(|fixture| {
                fixture
                    .request
                    .group_ids
                    .iter()
                    .any(|group| groups.iter().any(|excluded| group_matches(group, excluded)))
            })
            .map(|fixture| fixture.id)
            .collect::<HashSet<_>>();
        if excluded.is_empty() {
            return true;
        }
        // Aiming a dark fixture is harmless; anything else above zero is not.
        let lights = |fixture_id: FixtureId, attribute: &str, value: u16| {
            value > 0
                && excluded.contains(&fixture_id)
                && !attribute.starts_with("Pan")
                && !attribute.starts_with("Tilt")
        };
        let targets_light = |targets: &[CueFixtureTarget]| {
            targets.iter().any(|target| {
                target
                    .values
                    .iter()
                    .any(|value| lights(target.fixture_id, &value.attribute, value.value))
            })
        };
        if targets_light(&cue.targets)
            || cue.steps.iter().any(|step| targets_light(&step.values))
            || self
                .cue_palette_target_values(&cue.palette_targets)
                .iter()
                .any(|((fixture_id, attribute), value)| lights(*fixture_id, attribute, *value))
        {
            return false;
        }
        let reaches = |fixture_ids: &[FixtureId], group_ids: &[String]| {
            fixture_ids.iter().any(|id| excluded.contains(id))
                || self.fixtures.iter().any(|fixture| {
                    excluded.contains(&fixture.id)
                        && fixture
                            .request
                            .group_ids
                            .iter()
                            .any(|group| group_ids.iter().any(|id| group_matches(group, id)))
                })
        };
        let effect_reaches = self
            .runtime_cue_effect_targets(cue_index)
            .iter()
            .filter(|target| target.enabled)
            .filter_map(|target| {
                self.effects
                    .iter()
                    .find(|effect| effect.id == target.effect_id)
            })
            .map(effect_summary)
            .any(|effect| reaches(&effect.fixture_ids, &effect.target_group_ids));
        let graph_reaches = cue
            .node_graph_targets
            .iter()
            .filter(|target| target.enabled)
            .filter_map(|target| {
                self.node_graphs
                    .iter()
                    .find(|graph| graph.summary.id == target.graph_id)
            })
            .flat_map(|graph| graph.summary.nodes.iter())
            .filter_map(|node| node.output.as_ref())
            .any(|output| reaches(&output.fixture_ids, &output.target_group_ids));
        !effect_reaches && !graph_reaches
    }

    /// A timeline or an external clock decides what happens now.
    fn show_owns_the_clock(&self, now: Instant) -> bool {
        self.timeline_playing
            || self.timeline_follow_transition.is_some()
            || (!matches!(
                self.clock.source,
                ClockSource::Manual | ClockSource::Tap | ClockSource::LiveAudio
            ) && self.clock.last_external_sync.is_some_and(|last_sync| {
                now.saturating_duration_since(last_sync) < EXTERNAL_CLOCK_RELEASE
            }))
    }

    pub(super) fn advance_auto_lighting(&mut self, now: Instant) {
        let show_owns_the_clock = self.show_owns_the_clock(now);
        self.track_song_level(now);
        self.follow_live_tempo(now, show_owns_the_clock);

        if show_owns_the_clock {
            if self.auto_lighting.is_on() && self.auto_lighting.status.mode != AutoLightingMode::Hold
            {
                self.auto_lighting.hold(AutoLightingMode::Timeline);
            }
            // The show must look the way it was made: nothing picked here may
            // stay on underneath it.
            self.release_auto_lighting_scene(now);
            return;
        }
        match self.auto_lighting.status.mode {
            AutoLightingMode::Off | AutoLightingMode::Hold | AutoLightingMode::Timeline => return,
            AutoLightingMode::Running if !self.live_audio_source_is_fresh(now) => {
                self.auto_lighting.hold(AutoLightingMode::NoSound);
                return;
            }
            AutoLightingMode::NoSound if self.live_audio_source_is_fresh(now) => {
                self.auto_lighting.status.mode = AutoLightingMode::Running;
            }
            AutoLightingMode::NoSound => return,
            AutoLightingMode::Running => {}
        }

        let beat = self.clock.snapshot(now).beat_counter;
        if self.auto_lighting.last_beat == Some(beat) {
            return;
        }
        // Tap and SetBpm restart the beat count.
        if self.auto_lighting.last_beat.is_some_and(|last| beat < last) {
            let last_change = self.auto_lighting.last_change_beat;
            self.auto_lighting.last_change_beat = last_change.map(|change| change.min(beat));
        }
        self.auto_lighting.last_beat = Some(beat);

        let level = self
            .auto_lighting
            .status
            .fixed_level
            .unwrap_or(self.auto_lighting.tracker.level);
        let since_change = self
            .auto_lighting
            .last_change_beat
            .map(|change| beat.saturating_sub(change));
        let beats_per_change = u64::from(self.auto_lighting.config.beats_per_change.max(1));
        let new_level = self.auto_lighting.shown_level != Some(level)
            && since_change.is_none_or(|beats| beats >= MIN_BEATS_BETWEEN_SCENES);
        let requested = std::mem::take(&mut self.auto_lighting.change_requested);
        // Nothing to move to between songs.
        let due = since_change.is_none_or(|beats| beats >= beats_per_change)
            && !self.auto_lighting.tracker.silent;
        if new_level || due || requested {
            self.change_auto_lighting_scene(level, new_level && !due && !requested, beat, now);
        }
        self.auto_lighting.status.next_change_beat = self
            .auto_lighting
            .last_change_beat
            .map(|change| change + beats_per_change);
    }

    fn change_auto_lighting_scene(
        &mut self,
        level: SongLevel,
        only_for_level: bool,
        beat: u64,
        now: Instant,
    ) {
        // A level without its own scenes borrows from the nearest one.
        let order = match level {
            SongLevel::Calm => [SongLevel::Calm, SongLevel::Normal, SongLevel::Peak],
            SongLevel::Normal => [SongLevel::Normal, SongLevel::Calm, SongLevel::Peak],
            SongLevel::Peak => [SongLevel::Peak, SongLevel::Normal, SongLevel::Calm],
        };
        let current = self.auto_lighting.status.current_cue_id;
        for (borrowed, source) in order.into_iter().enumerate() {
            let candidates = self
                .auto_lighting
                .config
                .scenes(source)
                .iter()
                .copied()
                .filter(|cue_id| self.auto_lighting_can_use(*cue_id))
                .collect::<Vec<_>>();
            if candidates.is_empty() {
                continue;
            }
            self.auto_lighting.shown_level = Some(level);
            let still_fits = current.is_some_and(|cue_id| candidates.contains(&cue_id));
            if only_for_level && borrowed > 0 && still_fits {
                return;
            }
            // Skip the scenes shown last, always leaving something to choose.
            let skip = candidates.len() / 2;
            let recent = self
                .auto_lighting
                .recent
                .iter()
                .rev()
                .filter(|cue_id| candidates.contains(cue_id))
                .take(skip)
                .copied()
                .collect::<Vec<_>>();
            let fresh = candidates
                .into_iter()
                .filter(|cue_id| !recent.contains(cue_id))
                .collect::<Vec<_>>();
            let chosen = fresh[self.auto_lighting.next_random() % fresh.len()];
            self.auto_lighting.last_change_beat = Some(beat);
            if current != Some(chosen) || !self.cue_is_running(chosen) {
                self.start_auto_lighting_scene(chosen, now);
            }
            return;
        }
        // Every listed scene was deleted or changed since the start.
        self.refresh_auto_lighting_usable_scenes();
        self.auto_lighting.hold(AutoLightingMode::Hold);
    }

    fn start_auto_lighting_scene(&mut self, cue_id: CueId, now: Instant) {
        let Some(cue_index) = self.cues.iter().position(|cue| cue.id == cue_id) else {
            return;
        };
        let previous = self.auto_lighting.status.current_cue_id;
        self.start_cue_at_index(
            cue_index,
            None,
            CueStartContext {
                now,
                source: PendingCueTriggerSource::Manual,
                repeat_count: 1,
                fade_override_ms: self.auto_lighting.config.fade_ms,
                fade_started_at: None,
                timeline_effect_activation: None,
                child_transport_id: None,
                direct_child_anchor_at: Some(now),
                timeline_event_id: None,
            },
        );
        // Scenes of another list do not replace each other. Release the old one
        // after the new one is up, so only what they do not share fades out.
        if let Some(previous) = previous.filter(|previous| *previous != cue_id) {
            if self.cue_is_running(previous) {
                let _ = self.release_cue_by_operator(previous, now);
            }
        }
        let auto = &mut self.auto_lighting;
        auto.status.current_cue_id = Some(cue_id);
        auto.status.change_count = auto.status.change_count.saturating_add(1);
        auto.recent.push_back(cue_id);
        if auto.recent.len() > protocol::auto_lighting::MAX_AUTO_LIGHTING_SCENES_PER_LEVEL {
            auto.recent.pop_front();
        }
    }

    fn release_auto_lighting_scene(&mut self, now: Instant) {
        if let Some(cue_id) = self.auto_lighting.status.current_cue_id.take() {
            if self.cue_is_running(cue_id) {
                let _ = self.release_cue_by_operator(cue_id, now);
            }
        }
    }

    fn cue_is_running(&self, cue_id: CueId) -> bool {
        self.active_cue_id == Some(cue_id)
            || self
                .cue_lists
                .iter()
                .any(|list| list.active_cue_id == Some(cue_id))
            || self.active_group_cue_ids.values().any(|id| *id == cue_id)
    }

    fn track_song_level(&mut self, now: Instant) {
        if !self.live_audio_source_is_fresh(now) {
            self.auto_lighting.last_feature = None;
            return;
        }
        let (Some(features), Some(generation), Some(sequence), Some(captured_at)) = (
            self.live_audio_features.as_ref(),
            self.live_audio_generation,
            self.last_live_audio_frame_sequence,
            self.live_audio_spectrum_updated_at,
        ) else {
            return;
        };
        let auto = &mut self.auto_lighting;
        let seconds = match auto.last_feature {
            Some((last_generation, last_sequence, _))
                if last_generation == generation && last_sequence == sequence =>
            {
                return
            }
            Some((last_generation, _, last_at)) if last_generation == generation => {
                captured_at.saturating_duration_since(last_at).as_secs_f32()
            }
            _ => 0.0,
        };
        auto.last_feature = Some((generation, sequence, captured_at));
        auto.tracker
            .update(features, seconds, auto.config.sensitivity);
        auto.status.heard_level = auto.tracker.level;
    }

    /// Keeps the desk clock on the detected tempo. Only the live clock moves;
    /// the project's own tempo stays what was authored.
    fn follow_live_tempo(&mut self, now: Instant, show_owns_the_clock: bool) {
        let follows = self.auto_lighting.config.follow_tempo && !show_owns_the_clock;
        if !follows {
            if let Some(followed) = self.auto_lighting.followed_bpm.take() {
                // Give back the authored tempo unless somebody else set one.
                if self.clock.source == ClockSource::LiveAudio && self.clock.bpm == followed {
                    let authored = self.clock.project_bpm;
                    self.clock.set_bpm_preserving_beat_position(authored, now);
                    self.clock.source = ClockSource::Manual;
                    self.clock.last_external_sync = None;
                }
            }
            self.auto_lighting.status.following_tempo = false;
            return;
        }
        let fresh = self.live_audio_source_is_fresh(now);
        self.auto_lighting.status.following_tempo =
            fresh && self.clock.source == ClockSource::LiveAudio;
        if !fresh
            || self
                .auto_lighting
                .last_tempo_at
                .is_some_and(|last| now.saturating_duration_since(last) < TEMPO_INTERVAL)
        {
            return;
        }
        let (Some(features), Some(captured_at)) = (
            self.live_audio_features.as_ref(),
            self.live_audio_spectrum_updated_at,
        ) else {
            return;
        };
        let Some(bpm) = features
            .bpm
            .filter(|_| features.bpm_confidence >= MIN_TEMPO_CONFIDENCE)
        else {
            return;
        };
        let age = now.saturating_duration_since(captured_at).as_secs_f32();
        let phase = (features.beat_phase + age * bpm / 60.0).rem_euclid(1.0);
        // Tiny corrections would only make tempo-synced effects shiver.
        let steady = self.clock.source == ClockSource::LiveAudio
            && (bpm / self.clock.bpm - 1.0).abs() < 0.003;
        let next_bpm = if steady { self.clock.bpm } else { clamp_bpm(bpm) };
        self.auto_lighting.last_tempo_at = Some(now);
        let drift = shortest_phase_delta(f64::from(phase), self.clock.beat_position_at(now));
        if steady && drift.abs() < 0.06 {
            self.clock.last_external_sync = Some(now);
            return;
        }
        if !steady {
            if let Err(error) = self.preflight_timeline_transport_authority_invalidation() {
                self.last_error = Some(error);
                return;
            }
        }
        self.clock
            .sync_external_clock(next_bpm, phase, ClockSource::LiveAudio, now);
        self.auto_lighting.followed_bpm = Some(self.clock.bpm);
        self.auto_lighting.status.following_tempo = true;
        if !steady {
            self.invalidate_timeline_transport_authority()
                .expect("live tempo preflight must reserve a transport authority successor");
        }
    }
}
