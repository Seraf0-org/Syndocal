use super::*;
use protocol::auto_lighting::{
    AutoLightingAction, AutoLightingConfig, AutoLightingMode, SongLevel,
};

const LASER_FIXTURE: FixtureId = 2;

/// One simulated desk: fixture 1 is a wash, fixture 2 a laser.
struct Desk {
    runtime: EngineRuntime,
    now: Instant,
    sequence: u64,
    /// Beat of the simulated music, kept across tempo changes.
    beat: f64,
    song_bpm: f32,
    confidence: f32,
    sounding: bool,
    loud: bool,
}

impl Desk {
    fn new(cues: &[(CueId, &str, FixtureId)]) -> Self {
        let mut runtime = runtime_with_move_fixtures(2);
        for fixture in &mut runtime.fixtures {
            fixture.request.group_ids = vec![if fixture.id == LASER_FIXTURE {
                // A nested group belongs to the excluded one above it.
                "laser/beam".to_string()
            } else {
                "wash".to_string()
            }];
        }
        for (cue_id, group, fixture_id) in cues {
            create_group_recall_cue(
                &mut runtime,
                *cue_id,
                group,
                RecallMode::ReplaceGroup,
                GroupRecallTarget {
                    fade_ms: 0,
                    attribute: "Dimmer",
                    value: 1_000 + *cue_id as u16,
                },
                Vec::new(),
            );
            let cue = runtime.cues.iter_mut().find(|cue| cue.id == *cue_id).unwrap();
            cue.targets[0].fixture_id = *fixture_id;
        }
        let now = Instant::now();
        runtime.clock = BpmClock::new(120.0, now);
        Self {
            runtime,
            now,
            sequence: 0,
            beat: 0.0,
            song_bpm: 120.0,
            confidence: 0.0,
            sounding: true,
            loud: true,
        }
    }

    fn configure(&mut self, config: AutoLightingConfig) {
        self.runtime.set_auto_lighting_config(config).unwrap();
    }

    fn act(&mut self, action: AutoLightingAction) -> Result<(), String> {
        self.runtime.control_auto_lighting(action, self.now)
    }

    fn start(&mut self) {
        self.run(0.1);
        self.act(AutoLightingAction::Start).unwrap();
    }

    /// Runs the desk for a while at 30 sound frames a second.
    fn run(&mut self, seconds: f64) {
        for _ in 0..(seconds * 30.0).round() as usize {
            self.now += Duration::from_nanos(33_333_333);
            self.beat += f64::from(self.song_bpm) / 60.0 / 30.0;
            if self.sounding {
                self.sequence += 1;
                let mut frame = test_live_audio_frame(1, self.sequence, &[]);
                frame.features.band_count = 16;
                let level = if self.loud { 0.8 } else { 0.4 };
                frame.features.bands = [level; protocol::LIVE_AUDIO_FEATURE_BAND_CAPACITY];
                frame.features.rms = if self.loud { 0.3 } else { 0.02 };
                frame.features.bpm = Some(self.song_bpm);
                frame.features.bpm_confidence = self.confidence;
                frame.features.beat_phase = self.beat.rem_euclid(1.0) as f32;
                self.runtime.apply_live_audio_frame(frame, self.now, self.now);
            }
            self.runtime.advance_auto_lighting(self.now);
            self.runtime.apply_active_fade(self.now);
        }
    }

    fn mode(&self) -> AutoLightingMode {
        self.runtime.auto_lighting.snapshot().status.mode
    }

    fn scene(&self) -> Option<CueId> {
        self.runtime.auto_lighting.snapshot().status.current_cue_id
    }

    fn changes(&self) -> u64 {
        self.runtime.auto_lighting.snapshot().status.change_count
    }

    fn dimmer(&self, fixture_id: FixtureId) -> u16 {
        self.runtime
            .values
            .get(&(fixture_id, "Dimmer".to_string()))
            .copied()
            .unwrap_or(0)
    }

    fn running_scenes(&self) -> Vec<CueId> {
        let mut running = self
            .runtime
            .cue_lists
            .iter()
            .filter_map(|list| list.active_cue_id)
            .chain(self.runtime.active_group_cue_ids.values().copied())
            .collect::<Vec<_>>();
        running.sort_unstable();
        running.dedup();
        running
    }
}

fn wash_scenes(calm: &[CueId], normal: &[CueId], peak: &[CueId]) -> AutoLightingConfig {
    AutoLightingConfig {
        calm_cue_ids: calm.to_vec(),
        normal_cue_ids: normal.to_vec(),
        peak_cue_ids: peak.to_vec(),
        beats_per_change: 8,
        ..AutoLightingConfig::default()
    }
}

#[test]
fn scenes_change_on_the_beat_without_repeating() {
    let mut desk = Desk::new(&[(1, "look", 1), (2, "look", 1), (3, "look", 1), (4, "look", 1)]);
    desk.configure(wash_scenes(&[], &[1, 2, 3, 4], &[]));
    desk.start();
    let mut seen = Vec::new();
    // 8 beats at 120 BPM are 4 seconds; look halfway between two changes.
    desk.run(2.0);
    for _ in 0..8 {
        seen.push(desk.scene().unwrap());
        assert_eq!(desk.running_scenes(), vec![desk.scene().unwrap()]);
        assert_eq!(desk.dimmer(1), 1_000 + desk.scene().unwrap() as u16);
        desk.run(4.0);
    }
    assert_eq!(desk.changes(), 9);
    for window in seen.windows(3) {
        assert!(window[0] != window[1] && window[0] != window[2], "{seen:?}");
    }
    let mut kinds = seen.clone();
    kinds.sort_unstable();
    kinds.dedup();
    assert_eq!(kinds.len(), 4, "{seen:?}");
}

#[test]
fn a_quiet_passage_gets_a_calm_scene_and_the_old_scene_goes_out() {
    let mut desk = Desk::new(&[(1, "look", 1), (2, "other", 1), (3, "third", 1)]);
    desk.configure(wash_scenes(&[2], &[1], &[3]));
    desk.start();
    desk.run(20.0);
    assert_eq!(desk.scene(), Some(1));
    desk.loud = false;
    desk.run(15.0);
    assert_eq!(desk.scene(), Some(2));
    // The groups differ, so nothing but the controller could release scene 1.
    assert_eq!(desk.running_scenes(), vec![2]);
    // Full sound after a break is the high point of what was heard so far.
    desk.loud = true;
    desk.run(15.0);
    assert_eq!(desk.scene(), Some(3));

    desk.act(AutoLightingAction::FixLevel {
        level: Some(SongLevel::Calm),
    })
    .unwrap();
    desk.run(4.0);
    assert_eq!(desk.scene(), Some(2));
    desk.act(AutoLightingAction::FixLevel { level: None }).unwrap();
    desk.run(4.0);
    assert_eq!(desk.scene(), Some(3));
}

#[test]
fn an_operator_always_wins() {
    let mut desk = Desk::new(&[(1, "look", 1), (2, "look", 1), (9, "look", 1)]);
    desk.configure(wash_scenes(&[], &[1, 2], &[]));
    for command in [
        EngineCommand::TriggerCue(9),
        EngineCommand::ToggleCue(9),
        EngineCommand::ReleaseCue(1),
        EngineCommand::TriggerNextCue,
        EngineCommand::SetAllBlackout(true),
        EngineCommand::Blackout(false),
    ] {
        desk.start();
        desk.run(5.0);
        assert_eq!(desk.mode(), AutoLightingMode::Running);
        desk.runtime.apply_command(command);
        let changes = desk.changes();
        desk.run(20.0);
        assert_eq!(desk.mode(), AutoLightingMode::Hold);
        assert_eq!(desk.changes(), changes);
        desk.act(AutoLightingAction::Stop).unwrap();
        desk.runtime.apply_command(EngineCommand::SetAllBlackout(false));
    }
    // Its own scene changes are not an operator's.
    desk.start();
    desk.run(30.0);
    assert_eq!(desk.mode(), AutoLightingMode::Running);
}

#[test]
fn auto_vj_keeps_running_while_scenes_change() {
    let mut desk = Desk::new(&[(1, "look", 1), (2, "look", 1)]);
    for layer_id in 1..=2 {
        add_runtime_test_video_layer(&mut desk.runtime, layer_id, VideoLayerState::default());
    }
    desk.runtime
        .set_auto_vj_config(AutoVjConfig {
            eligible_layer_ids: vec![1, 2],
            ..AutoVjConfig::default()
        })
        .unwrap();
    desk.runtime.set_auto_vj_armed(true, desk.now).unwrap();
    desk.configure(wash_scenes(&[], &[1, 2], &[]));
    desk.start();
    desk.run(20.0);
    assert!(desk.changes() > 2);
    assert!(!desk.runtime.auto_vj.status.hold);
}

#[test]
fn lost_sound_keeps_the_scene_and_returns_by_itself() {
    let mut desk = Desk::new(&[(1, "look", 1), (2, "look", 1)]);
    desk.configure(wash_scenes(&[], &[1, 2], &[]));
    desk.start();
    desk.run(5.0);
    let (scene, changes) = (desk.scene(), desk.changes());
    desk.sounding = false;
    desk.run(30.0);
    assert_eq!(desk.mode(), AutoLightingMode::NoSound);
    assert_eq!((desk.scene(), desk.changes()), (scene, changes));
    assert_eq!(desk.dimmer(1), 1_000 + scene.unwrap() as u16);
    desk.sounding = true;
    desk.run(5.0);
    assert_eq!(desk.mode(), AutoLightingMode::Running);
    assert!(desk.changes() > changes);
}

#[test]
fn a_timeline_takes_over_with_nothing_left_underneath() {
    for external in [false, true] {
        let mut desk = Desk::new(&[(1, "look", 1), (2, "look", 1)]);
        desk.configure(wash_scenes(&[], &[1, 2], &[]));
        desk.start();
        desk.run(5.0);
        // Turned off or on hold, its scene still has to go.
        if external {
            desk.act(AutoLightingAction::Hold).unwrap();
        }
        assert_eq!(desk.running_scenes().len(), 1);
        if external {
            desk.runtime
                .clock
                .mark_timecode_sync(ClockSource::MidiTimecode, desk.now);
        } else {
            desk.runtime.timeline_playing = true;
        }
        desk.run(1.0);
        assert!(desk.running_scenes().is_empty());
        assert_eq!(desk.dimmer(1), 0);
        assert!(desk.act(AutoLightingAction::Start).is_err());
        desk.runtime.timeline_playing = false;
        desk.run(10.0);
        assert_eq!(
            desk.mode(),
            if external {
                AutoLightingMode::Hold
            } else {
                AutoLightingMode::Timeline
            }
        );
        assert!(desk.running_scenes().is_empty());
        desk.act(AutoLightingAction::Resume).unwrap();
        desk.run(5.0);
        assert_eq!(desk.running_scenes().len(), 1);
    }
}

#[test]
fn a_timeline_keeps_the_scene_it_shares_with_auto_lighting() {
    let mut desk = Desk::new(&[(1, "look", 1)]);
    desk.configure(wash_scenes(&[], &[1], &[]));
    desk.start();
    desk.run(5.0);
    assert_eq!(desk.running_scenes(), vec![1]);
    desk.runtime.start_cue_at_index(
        0,
        None,
        CueStartContext {
            now: desk.now,
            source: PendingCueTriggerSource::Timeline,
            repeat_count: 1,
            fade_override_ms: None,
            fade_started_at: None,
            timeline_effect_activation: None,
            child_transport_id: None,
            direct_child_anchor_at: Some(desk.now),
            timeline_event_id: None,
        },
    );
    desk.runtime.timeline_playing = true;
    desk.run(1.0);
    assert_eq!(desk.mode(), AutoLightingMode::Timeline);
    assert_eq!(desk.running_scenes(), vec![1]);
}

#[test]
fn excluded_fixtures_stay_dark() {
    let mut desk = Desk::new(&[
        (1, "look", 1),
        (2, "look", LASER_FIXTURE),
        (3, "look", 1),
        (4, "look", 1),
        (5, "look", 1),
    ]);
    // Scene 3 aims the laser, 4 runs an effect on it, 5 goes on to scene 2.
    let aim = CueFixtureTarget {
        fixture_id: LASER_FIXTURE,
        values: vec![AttributeValueSummary {
            attribute: "Pan".to_string(),
            value: 30_000,
        }],
    };
    desk.runtime.cues[2].targets.push(aim);
    let mut laser_effect = test_lfo_request(
        "Laser effect",
        LfoShape::Square,
        1_000,
        0.0,
        EffectBlendMode::Override,
        1_000,
        1_000,
    );
    laser_effect.fixture_ids = Vec::new();
    laser_effect.target_group_ids = vec!["laser".to_string()];
    desk.runtime.apply_command(EngineCommand::AddLfoEffect {
        effect_id: 50,
        request: laser_effect,
    });
    desk.runtime
        .apply_command(EngineCommand::SetEffectEnabled {
            effect_id: 50,
            enabled: false,
        });
    desk.runtime.cues[3].effect_targets = vec![CueEffectTarget {
        effect_id: 50,
        enabled: true,
        params: None,
        transition_ms: None,
    }];
    desk.runtime.cues[4].follow_ms = Some(500);

    let mut config = wash_scenes(&[2, 3], &[1, 2, 3, 4, 5], &[2, 4]);
    config.excluded_group_ids = vec!["laser".to_string()];
    desk.configure(config.clone());
    desk.start();
    assert_eq!(
        desk.runtime.auto_lighting.snapshot().status.unusable_cue_ids,
        vec![2, 4, 5]
    );
    for level in [SongLevel::Calm, SongLevel::Normal, SongLevel::Peak] {
        desk.act(AutoLightingAction::FixLevel { level: Some(level) }).unwrap();
        for _ in 0..20 {
            desk.run(4.0);
            assert!(matches!(desk.scene(), Some(1 | 3)), "{:?}", desk.scene());
            assert_eq!(desk.dimmer(LASER_FIXTURE), 0);
        }
    }

    config.excluded_group_ids.clear();
    desk.configure(config);
    assert_eq!(
        desk.runtime.auto_lighting.snapshot().status.unusable_cue_ids,
        vec![5]
    );

    desk.configure(wash_scenes(&[5], &[99], &[]));
    desk.act(AutoLightingAction::Stop).unwrap();
    assert!(desk.act(AutoLightingAction::Start).is_err());
}

#[test]
fn the_clock_follows_the_music_and_gives_the_tempo_back() {
    let mut desk = Desk::new(&[(1, "look", 1)]);
    desk.song_bpm = 97.0;
    desk.configure(AutoLightingConfig {
        follow_tempo: true,
        ..AutoLightingConfig::default()
    });
    desk.run(5.0);
    assert_eq!(desk.runtime.clock.bpm, 120.0, "an unsure tempo is not used");
    desk.confidence = 0.8;
    desk.run(3.0);
    assert_eq!(desk.runtime.clock.bpm, 97.0);
    assert_eq!(desk.runtime.clock.project_bpm, 120.0);
    assert_eq!(desk.runtime.clock.source, ClockSource::LiveAudio);
    let snapshot = desk.runtime.clock.snapshot(desk.now);
    let error = shortest_phase_delta(
        desk.beat.rem_euclid(1.0),
        f64::from(snapshot.beat_phase),
    );
    assert!(error.abs() < 0.07, "{error}");
    let counted = snapshot.beat_counter;
    desk.run(60.0);
    let beats = desk.runtime.clock.snapshot(desk.now).beat_counter - counted;
    assert!((96..=98).contains(&beats), "{beats}");
    assert!(desk.runtime.auto_lighting.snapshot().status.following_tempo);

    // A break without a clear beat keeps counting at the last tempo.
    desk.confidence = 0.1;
    desk.run(5.0);
    assert_eq!(desk.runtime.clock.bpm, 97.0);

    desk.confidence = 0.8;
    desk.runtime.timeline_playing = true;
    desk.run(1.0);
    assert_eq!(desk.runtime.clock.bpm, 120.0);
    assert_eq!(desk.runtime.clock.source, ClockSource::Manual);
    assert!(!desk.runtime.auto_lighting.snapshot().status.following_tempo);
}

#[test]
fn a_tempo_somebody_else_set_is_left_alone() {
    let mut desk = Desk::new(&[(1, "look", 1)]);
    desk.song_bpm = 97.0;
    desk.confidence = 0.8;
    desk.configure(AutoLightingConfig {
        follow_tempo: true,
        ..AutoLightingConfig::default()
    });
    desk.run(2.0);
    desk.runtime
        .clock
        .sync_external_clock(140.0, 0.0, ClockSource::AbletonLink, desk.now);
    for _ in 0..10 {
        desk.run(0.5);
        desk.runtime
            .clock
            .sync_external_clock(140.0, 0.0, ClockSource::AbletonLink, desk.now);
    }
    assert_eq!(desk.runtime.clock.bpm, 140.0);
}

#[test]
fn doing_nothing_costs_no_change_in_light_or_file() {
    let mut desk = Desk::new(&[(1, "look", 1)]);
    let before = desk.runtime.build_persistence_snapshot();
    desk.confidence = 0.9;
    desk.song_bpm = 97.0;
    desk.run(10.0);
    assert_eq!(desk.runtime.clock.bpm, 120.0);
    assert!(desk.running_scenes().is_empty());
    let after = desk.runtime.build_persistence_snapshot();
    assert_eq!(after.auto_lighting, before.auto_lighting);
    assert!(!serde_json::to_string(&after).unwrap().contains("auto_lighting"));

    desk.configure(wash_scenes(&[], &[1], &[]));
    desk.start();
    desk.run(5.0);
    let saved = desk.runtime.build_persistence_snapshot().auto_lighting;
    assert_eq!(saved.config, wash_scenes(&[], &[1], &[]));
    assert_eq!(saved.status, Default::default());
}
