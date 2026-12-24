use super::*;
use crate::tests::MediaAssetA6CommandHarness;
use std::time::{Duration, Instant};

const CUE: CueId = 7;

/// A project whose timeline is long enough to keep playing.
fn harness() -> MediaAssetA6CommandHarness {
    let harness = MediaAssetA6CommandHarness::new();
    let engine = &harness.state.engine;
    let mut project = engine.persistence_snapshot().unwrap();
    project.timeline.phases = serde_json::from_value(serde_json::json!([
        { "id": 1, "label": "Song", "start_ms": 0, "end_ms": 600_000 }
    ]))
    .unwrap();
    project.timeline.duration_ms = 600_000;
    project.timeline_bank.clear(); // Loading files the timeline again.
    engine.load_project_snapshot_and_wait(project).unwrap();
    harness
}

fn guard(harness: &MediaAssetA6CommandHarness, cues: Vec<CueId>) -> Guard {
    let state = &harness.state;
    let epoch = Arc::clone(&state.project_mapping_callback_epoch);
    Guard {
        engine: state.engine.clone(),
        cues,
        captured_epoch: epoch.load(Ordering::Acquire),
        epoch,
        transaction_active: Arc::clone(&state.project_transaction_active),
        admission: Arc::clone(&state.project_external_command_admission),
        installed: Arc::new(AtomicBool::new(true)),
        progress: Arc::default(),
    }
}

fn playing(guard: &Guard) -> bool {
    let _ = guard.engine.persistence_snapshot();
    guard
        .engine
        .control_plane_runtime_snapshot()
        .timeline_transport_active
}

fn wait_until(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < deadline, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn without_a_mapped_cue_nothing_is_watched() {
    let harness = harness();
    assert!(guard(&harness, vec![]).into_handler().is_none());
    assert!(guard(&harness, vec![CUE]).into_handler().is_some());
}

#[test]
fn a_loss_stops_the_running_timeline_and_its_return_resumes_it() {
    let harness = harness();
    let guard = guard(&harness, vec![CUE]);
    guard
        .engine
        .send(EngineCommand::SetTimelinePlaying(true))
        .unwrap();
    wait_until("play", || playing(&guard));
    assert!(guard.handle(TimecodeSignal::Lost));
    wait_until("stopped", || !playing(&guard));
    assert!(guard.handle(TimecodeSignal::Restored));
    wait_until("resumed", || playing(&guard));
}

/// The guard notes no project change; that is right only while this holds.
#[test]
fn what_the_guard_sends_is_not_part_of_the_saved_project() {
    for command in [
        EngineCommand::TriggerCue(CUE),
        EngineCommand::SetTimelinePlaying(false),
        EngineCommand::SetTimelinePlaying(true),
    ] {
        assert!(!command.mutates_persistence_snapshot());
    }
}

#[test]
fn a_timeline_that_was_stopped_or_ended_is_not_started() {
    let harness = harness();
    let guard = guard(&harness, vec![CUE]);
    assert!(guard.handle(TimecodeSignal::Lost));
    assert!(guard.handle(TimecodeSignal::Restored));
    assert!(!playing(&guard));

    guard
        .engine
        .send(EngineCommand::SetTimelinePlaying(true))
        .unwrap();
    wait_until("play", || playing(&guard));
    assert!(guard.handle(TimecodeSignal::Lost));
    wait_until("stopped", || !playing(&guard));
    assert!(guard.handle(TimecodeSignal::Ended));
    assert!(guard.handle(TimecodeSignal::Restored));
    assert!(!playing(&guard));
}

#[test]
fn a_busy_project_delays_the_action_but_does_not_lose_or_repeat_it() {
    let harness = harness();
    let guard = guard(&harness, vec![CUE]);
    guard
        .engine
        .send(EngineCommand::SetTimelinePlaying(true))
        .unwrap();
    wait_until("play", || playing(&guard));
    let busy = guard.admission.gate.lock().unwrap();
    assert!(!guard.handle(TimecodeSignal::Lost));
    assert!(!guard.handle(TimecodeSignal::Lost), "still waiting");
    assert_eq!(guard.admission.deferred.pending(), 1, "offered once");
    drop(busy);
    wait_until("queue", || guard.admission.deferred.pending() == 0);
    assert!(guard.handle(TimecodeSignal::Lost));
    wait_until("stopped", || !playing(&guard));
}

#[test]
fn a_signal_that_returned_while_the_project_was_busy_changes_nothing() {
    let harness = harness();
    let guard = guard(&harness, vec![CUE]);
    guard
        .engine
        .send(EngineCommand::SetTimelinePlaying(true))
        .unwrap();
    wait_until("play", || playing(&guard));
    let busy = guard.admission.gate.lock().unwrap();
    assert!(!guard.handle(TimecodeSignal::Lost));
    guard.handle(TimecodeSignal::Restored);
    drop(busy);
    wait_until("queue", || guard.admission.deferred.pending() == 0);
    assert!(playing(&guard));
}

/// Plays every timeline of `SYNDOCAL_LIVE_LEVEL_PROJECT` from a simulated
/// sender, silences it while the attributes that cue `SYNDOCAL_TIMECODE_LOST_CUE`
/// turns off are on, and lets it return. DMX stays off.
#[test]
#[ignore = "needs a local project file"]
fn measure_timecode_loss_on_a_real_project() {
    let (Ok(path), Ok(cue)) = (
        std::env::var("SYNDOCAL_LIVE_LEVEL_PROJECT"),
        std::env::var("SYNDOCAL_TIMECODE_LOST_CUE"),
    ) else {
        return;
    };
    let cue: CueId = cue.parse().unwrap();
    let harness = MediaAssetA6CommandHarness::new();
    let mut file: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mut project: protocol::EngineSnapshot =
        serde_json::from_value(file["snapshot"].take()).unwrap();
    project.output.enabled = false;
    project
        .dmx_outputs
        .iter_mut()
        .for_each(|output| output.enabled = false);
    let off = project
        .cues
        .iter()
        .find(|item| item.id == cue)
        .unwrap()
        .clone();
    let mut timelines: Vec<_> = project
        .timeline_bank
        .iter()
        .chain([&project.timeline])
        .map(|timeline| (timeline.id, timeline.duration_ms))
        .collect();
    timelines.sort_by_key(|(id, _)| id.0);
    timelines.dedup_by_key(|(id, _)| *id);
    let engine = &harness.state.engine;
    engine.load_project_snapshot_and_wait(project).unwrap();
    let guard = guard(&harness, vec![cue]);
    let lit = || -> usize {
        let snapshot = engine.snapshot();
        off.targets
            .iter()
            .flat_map(|target| {
                target
                    .values
                    .iter()
                    .map(move |value| (target.fixture_id, value))
            })
            .filter(|(fixture, value)| {
                snapshot
                    .fixtures
                    .iter()
                    .find(|item| item.id == *fixture)
                    .and_then(|item| {
                        item.attribute_values
                            .iter()
                            .find(|current| current.attribute == value.attribute)
                    })
                    .is_some_and(|current| current.value != value.value)
            })
            .count()
    };
    let run = |from_ms: u64, for_ms: u64| {
        let started = Instant::now();
        while started.elapsed() < Duration::from_millis(for_ms) {
            engine
                .send(EngineCommand::SyncTimelineTimecode {
                    position_ms: from_ms + started.elapsed().as_millis() as u64,
                    source: protocol::ClockSource::Ltc,
                })
                .unwrap();
            std::thread::sleep(Duration::from_millis(40));
        }
    };
    let mut tested = 0;
    for (timeline, duration_ms) in timelines {
        // Like a sender's own stop: nothing stays on from the previous one.
        engine
            .send(EngineCommand::SetTimelinePlaying(false))
            .unwrap();
        engine.send(EngineCommand::TriggerCue(cue)).unwrap();
        wait_until("a dark start", || lit() == 0);
        engine
            .send(EngineCommand::SelectTimeline {
                selector: protocol::TimelineSelector::Id(timeline),
            })
            .unwrap();
        engine
            .send(EngineCommand::SetTimelinePlaying(true))
            .unwrap();
        let found = (2_000..duration_ms.saturating_sub(4_000))
            .step_by(6_000)
            .find(|at| {
                run(*at, 160);
                lit() > 0
            });
        let Some(at) = found else {
            println!("timeline {timeline:?}: never on at the sampled times");
            continue;
        };
        tested += 1;
        let before = lit();
        let started = Instant::now();
        assert!(guard.handle(TimecodeSignal::Lost));
        wait_until("off", || lit() == 0);
        let took = started.elapsed();
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!((lit(), playing(&guard)), (0, false), "it stays off");
        assert!(guard.handle(TimecodeSignal::Restored));
        run(at, 160);
        wait_until("on again", || {
            run(at, 80);
            lit() > 0
        });
        assert!(playing(&guard));
        println!(
            "timeline {timeline:?} at {at} ms: {before} on, off after {took:?}, back {}",
            lit()
        );
    }
    assert!(tested > 0);
}
