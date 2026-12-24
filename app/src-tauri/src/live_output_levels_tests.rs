use super::*;
use crate::tests::MediaAssetA6CommandHarness;
use protocol::MachineOutputRole;
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

fn blackout(target: OutputControlTargetRoleV1, enabled: bool) -> LiveOutputLevelV1 {
    LiveOutputLevelV1::Blackout { target, enabled }
}

#[test]
fn live_blackout_is_visible_on_return_for_each_target() {
    use OutputControlTargetRoleV1::{Both, Lighting, Video};
    let harness = MediaAssetA6CommandHarness::new();
    let state = &harness.state;
    for (target, enabled, lighting, video) in [
        (Lighting, true, true, false),
        (Video, true, true, true),
        (Lighting, false, false, true),
        (Both, false, false, false),
        (Both, true, true, true),
    ] {
        let generation = state.project_external_command_admission.generation();
        set_live_output_level(state, blackout(target, enabled)).unwrap();
        let snapshot = state.engine.snapshot();
        assert_eq!(
            (snapshot.blackout, snapshot.video.blackout),
            (lighting, video)
        );
        assert_ne!(
            state.project_external_command_admission.generation(),
            generation,
            "an authority read in flight must notice the saved blackout bit changed"
        );
    }
}

#[test]
fn live_masters_reach_the_engine_and_the_next_authority_read_adopts_them() {
    let harness = MediaAssetA6CommandHarness::new();
    let state = &harness.state;
    let revision = state.project_coordinator.lock().unwrap().revision;
    for level in [
        LiveOutputLevelV1::LightingMaster { level: 0.25 },
        LiveOutputLevelV1::VideoMaster { level: 0.75 },
        LiveOutputLevelV1::GroupSubmaster {
            group_id: " front ".into(),
            level: 0.5,
        },
    ] {
        let generation = state.project_external_command_admission.generation();
        set_live_output_level(state, level).unwrap();
        assert_ne!(
            state.project_external_command_admission.generation(),
            generation
        );
    }
    state.engine.await_snapshot_publication().unwrap();
    let snapshot = state.engine.snapshot();
    assert_eq!(snapshot.lighting_master, 0.25);
    assert_eq!(snapshot.video.master_opacity, 0.75);
    // Levels are saved with the project, so the identity advances once, on the
    // next read, instead of being recomputed inside every fader step.
    let mut coordinator = state.project_coordinator.lock().unwrap();
    assert_eq!(coordinator.revision, revision);
    for _ in 0..2 {
        crate::reconcile_project_checkpoint_for_coordinator(state, &mut coordinator).unwrap();
        assert_eq!(coordinator.revision, revision + 1);
    }
}

#[test]
fn live_levels_are_refused_without_the_output_or_during_a_project_transaction() {
    let harness = MediaAssetA6CommandHarness::new();
    let state = &harness.state;
    for level in [
        LiveOutputLevelV1::LightingMaster { level: f32::NAN },
        LiveOutputLevelV1::VideoMaster { level: 1.01 },
        LiveOutputLevelV1::GroupSubmaster {
            group_id: " ".into(),
            level: 1.0,
        },
    ] {
        assert!(set_live_output_level(state, level).is_err());
    }
    state
        .project_transaction_active
        .store(true, Ordering::Release);
    assert!(set_live_output_level(state, blackout(OutputControlTargetRoleV1::Both, true)).is_err());
    state
        .project_transaction_active
        .store(false, Ordering::Release);
    state
        .engine
        .set_output_ownership_role(MachineOutputRole::Standby)
        .unwrap();
    for target in [
        OutputControlTargetRoleV1::Lighting,
        OutputControlTargetRoleV1::Video,
        OutputControlTargetRoleV1::Both,
    ] {
        assert!(set_live_output_level(state, blackout(target, true)).is_err());
    }
    state.engine.await_snapshot_publication().unwrap();
    let snapshot = state.engine.snapshot();
    assert!(!snapshot.blackout && !snapshot.video.blackout);
}

#[test]
fn live_level_payload_is_strict() {
    let parse = |value| serde_json::from_value::<LiveOutputLevelV1>(value);
    assert_eq!(
        parse(serde_json::json!({ "kind": "blackout", "target": "both", "enabled": true }))
            .unwrap(),
        blackout(OutputControlTargetRoleV1::Both, true)
    );
    for invalid in [
        serde_json::json!({ "kind": "blackout", "target": "both", "enabled": true, "extra": 1 }),
        serde_json::json!({ "kind": "blackout", "enabled": true }),
        serde_json::json!({ "kind": "arm" }),
    ] {
        assert!(parse(invalid).is_err());
    }
}

/// Sends a callback command every few milliseconds, like a playback host, and
/// counts how many never reach the engine: refused at once, or queued behind
/// the project gate and discarded there. Returns once the queue is empty.
fn count_dropped_callbacks(state: &Arc<AppState>, work: impl FnOnce()) -> (u64, u64) {
    let stop = Arc::new(AtomicBool::new(false));
    let sent = Arc::new(AtomicU64::new(0));
    let dropped = Arc::new(AtomicU64::new(0));
    let installed = Arc::new(AtomicBool::new(true));
    let deferred = &state.project_external_command_admission.deferred;
    let discarded_before = deferred.discarded();
    let worker = {
        let (state, stop) = (Arc::clone(state), Arc::clone(&stop));
        let installed = Arc::clone(&installed);
        let (sent, dropped) = (Arc::clone(&sent), Arc::clone(&dropped));
        std::thread::spawn(move || {
            let epoch = state.project_callback_epoch.load(Ordering::Acquire);
            // Clock samples skip while the gate is held, so its longest hold
            // is the longest gap a timecode source can see.
            let (mut held_since, mut longest) = (None, Duration::ZERO);
            while !stop.load(Ordering::Acquire) {
                match state.project_external_command_admission.gate.try_lock() {
                    Ok(_) => held_since = None,
                    Err(_) => {
                        let since = *held_since.get_or_insert_with(Instant::now);
                        longest = longest.max(since.elapsed());
                    }
                }
                sent.fetch_add(1, Ordering::AcqRel);
                if !crate::send_engine_command_if_callback_epoch(
                    &state.engine,
                    &state.project_callback_epoch,
                    &state.project_transaction_active,
                    &state.project_external_command_admission,
                    &installed,
                    epoch,
                    EngineCommand::TriggerCue(1),
                ) {
                    dropped.fetch_add(1, Ordering::AcqRel);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            println!("project gate held for at most {longest:?}");
        })
    };
    work();
    stop.store(true, Ordering::Release);
    worker.join().unwrap();
    while deferred.pending() > 0 {
        std::thread::sleep(Duration::from_millis(1));
    }
    (
        sent.load(Ordering::Acquire),
        dropped.load(Ordering::Acquire) + deferred.discarded() - discarded_before,
    )
}

/// Measures a real project named by `SYNDOCAL_LIVE_LEVEL_PROJECT`; DMX stays off.
/// `managed` is the previous path without its two IPC admission checks, whose
/// single cost is `check`.
#[test]
#[ignore = "needs a local project file"]
fn measure_live_blackout_on_a_real_project() {
    let Ok(path) = std::env::var("SYNDOCAL_LIVE_LEVEL_PROJECT") else {
        return;
    };
    let harness = MediaAssetA6CommandHarness::new();
    let state = &harness.state;
    let mut file: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mut project: protocol::EngineSnapshot =
        serde_json::from_value(file["snapshot"].take()).unwrap();
    project.output.enabled = false;
    project
        .dmx_outputs
        .iter_mut()
        .for_each(|output| output.enabled = false);
    state
        .engine
        .load_project_snapshot_and_wait(project)
        .unwrap();
    *state.project_coordinator.lock().unwrap() = crate::project_coordinator_for_initial_snapshot(
        state.engine.persistence_snapshot().unwrap(),
    );

    let check = {
        let mut coordinator = state.project_coordinator.lock().unwrap();
        let started = Instant::now();
        crate::reconcile_project_checkpoint_for_coordinator(state, &mut coordinator).unwrap();
        started.elapsed()
    };
    println!("check {check:?}");
    // The same project in the same minute: without and with the known hash.
    {
        let coordinator = state.project_coordinator.lock().unwrap();
        let mappings = &coordinator.mappings;
        for _ in 0..3 {
            let snapshot = state.engine.persistence_snapshot().unwrap();
            let file = crate::project_file_for_save_from_parts(snapshot, &coordinator.ancillary);
            let started = Instant::now();
            crate::validate_project_file(&file).unwrap();
            let full = crate::canonical_project_checkpoint_hash(&file, mappings).unwrap();
            let without = started.elapsed();
            let started = Instant::now();
            let known = crate::project_checkpoint_hash(&file, mappings).unwrap();
            println!("hash {without:?} -> {:?}", started.elapsed());
            assert_eq!(full, known);
        }
    }

    use crate::output_blackout_control::tests as managed;
    let request = managed::authorize(
        state,
        &[
            crate::output_lease::OutputLeaseResource::Lighting,
            crate::output_lease::OutputLeaseResource::Video,
        ],
    );
    let fence = managed::fence(state);
    let mut elapsed = Duration::ZERO;
    let mut outcome = None;
    let (sent, dropped) = count_dropped_callbacks(state, || {
        let started = Instant::now();
        outcome = Some(
            crate::output_blackout_control::set_blackout_with_output_control_fence_authorized(
                state,
                OutputControlTargetRoleV1::Lighting,
                true,
                &fence,
                &request,
                None,
                &|| Ok(()),
            ),
        );
        elapsed = started.elapsed();
    });
    println!(
        "managed {elapsed:?} ok={} callbacks {sent} dropped {dropped}",
        outcome.unwrap().is_ok()
    );

    // The return already includes the UI's snapshot confirmation, so the
    // outputs are dark no later than this. One reader polls like the UI does.
    let mut returns = Vec::new();
    let reading = Arc::new(AtomicBool::new(true));
    let reader = {
        let (state, reading) = (Arc::clone(state), Arc::clone(&reading));
        std::thread::spawn(move || {
            while reading.load(Ordering::Acquire) {
                let _ = state.engine.snapshot_for_ui();
                std::thread::sleep(Duration::from_millis(50));
            }
        })
    };
    let (sent, dropped) = count_dropped_callbacks(state, || {
        for press in 0..30 {
            let enabled = press % 2 == 1;
            let started = Instant::now();
            set_live_output_level(
                state,
                blackout(OutputControlTargetRoleV1::Lighting, enabled),
            )
            .unwrap();
            returns.push(started.elapsed());
            assert_eq!(state.engine.snapshot_for_ui().blackout, enabled);
        }
    });
    reading.store(false, Ordering::Release);
    reader.join().unwrap();
    returns.sort();
    println!(
        "live x30 median {:?} slowest {:?} callbacks {sent} dropped {dropped}",
        returns[15], returns[29]
    );

    // What the page runs right after a press: the project identity poll (it
    // hashes the whole project) and a full snapshot read.
    let mut polls = Vec::new();
    let (sent, dropped) = count_dropped_callbacks(state, || {
        for press in 0..4 {
            set_live_output_level(
                state,
                blackout(OutputControlTargetRoleV1::Lighting, press % 2 == 1),
            )
            .unwrap();
            let started = Instant::now();
            let cursor = (
                0,
                0,
                String::new(),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            );
            crate::poll_project_authority_bundle_seqlock(state, cursor)
                .unwrap()
                .expect("the poll adopts the blackout");
            let _ = state.engine.snapshot_for_ui();
            polls.push(started.elapsed());
        }
    });
    println!("live with page refresh {polls:?} callbacks {sent} dropped {dropped}");

    // The button lights up from the snapshot read alone; the page runs it next
    // to the identity poll.
    let lamp: Vec<Duration> = (0..4)
        .map(|press| {
            let pressed = Instant::now();
            let enabled = press % 2 == 1;
            set_live_output_level(
                state,
                blackout(OutputControlTargetRoleV1::Lighting, enabled),
            )
            .unwrap();
            std::thread::scope(|scope| {
                scope.spawn(|| {
                    let cursor = (
                        0,
                        0,
                        String::new(),
                        None,
                        None,
                        None,
                        None,
                        None,
                        None,
                        None,
                    );
                    let _ = crate::poll_project_authority_bundle_seqlock(state, cursor);
                });
                std::thread::sleep(Duration::from_millis(20));
                assert_eq!(state.engine.snapshot_for_ui().blackout, enabled);
                pressed.elapsed()
            })
        })
        .collect();
    println!("press to visible snapshot during the poll {lamp:?}");

    // The page's recovery timer reads this bundle every ten seconds while the
    // project has unsaved changes.
    let cursor = (
        0,
        0,
        String::new(),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    );
    let authority = crate::poll_project_authority_bundle_seqlock(state, cursor)
        .unwrap()
        .unwrap();
    let started = Instant::now();
    let (sent, dropped) = count_dropped_callbacks(state, || {
        crate::get_project_checkpoint_bundle_core(
            state,
            authority.project_epoch,
            authority.project_revision,
            authority.checkpoint_hash.clone(),
        )
        .map(|_| ())
        .unwrap();
    });
    println!(
        "recovery timer {:?} callbacks {sent} dropped {dropped}",
        started.elapsed()
    );
}
