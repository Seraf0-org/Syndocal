//! Shared admission and emission for OSC/DMX Perform input.
//! The renderer remains the sole owner of the resulting project command.

use crate::{
    deferred_external_commands::{run_or_queue, CallbackFence, Dispatch},
    midi_fader_input, midi_renderer_routed, ExternalControlDispatchState,
};
use io::osc::OscInputEvent;
use protocol::{DmxControlMapping, RendererRoutedInput};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
};
use tauri::Emitter;

pub(crate) fn forward(
    app: &tauri::AppHandle,
    event_name: &'static str,
    connection: midi_fader_input::Connection,
    sequence: &Arc<AtomicU64>,
    fences: ExternalControlDispatchState<'_>,
    input: RendererRoutedInput,
) {
    let app = app.clone();
    forward_with(connection, sequence, fences, input, move |payload| {
        let _ = app.emit(event_name, payload);
    });
}

fn forward_with(
    connection: midi_fader_input::Connection,
    sequence: &Arc<AtomicU64>,
    fences: ExternalControlDispatchState<'_>,
    input: RendererRoutedInput,
    emit: impl FnOnce(midi_renderer_routed::Input) + Send + 'static,
) -> bool {
    let (callback_epoch, transaction_active, admission, installed, captured_epoch) = fences;
    let sequence = Arc::clone(sequence);
    // An OSC trigger is sent once, so a busy project queues it. The emission
    // runs after admission is released.
    let outcome = run_or_queue(
        admission,
        CallbackFence {
            epoch: callback_epoch,
            captured_epoch,
            transaction_active,
            installed,
        },
        || {},
        move |_| {
            let reserved = sequence.fetch_update(Ordering::AcqRel, Ordering::Acquire, |value| {
                value.checked_add(1)
            });
            if let Ok(previous) = reserved {
                emit(midi_renderer_routed::Input {
                    connection,
                    sequence: previous + 1,
                    input,
                });
            }
        },
    );
    outcome != Dispatch::Refused
}

fn forward_batch_with(
    connection: midi_fader_input::Connection,
    sequence: &AtomicU64,
    fences: ExternalControlDispatchState<'_>,
    inputs: Vec<RendererRoutedInput>,
    mut emit: impl FnMut(midi_renderer_routed::Input),
) -> bool {
    let (callback_epoch, transaction_active, admission, installed, captured_epoch) = fences;
    let permitted = crate::run_if_installed_project_callback_epoch(
        admission,
        callback_epoch,
        captured_epoch,
        transaction_active,
        installed,
        || true,
    )
    .unwrap_or(false);
    if !permitted {
        return false;
    }
    let Ok(count) = u64::try_from(inputs.len()) else {
        return false;
    };
    // Reserve the whole frame before emitting. A busy gate or exhausted sequence
    // never half-consumes a DMX frame and replays its already emitted triggers.
    let Ok(previous) = sequence.fetch_update(Ordering::AcqRel, Ordering::Acquire, |value| {
        value.checked_add(count)
    }) else {
        return false;
    };
    // Admission is released before emission. The receiver checks the captured
    // project epoch and exact input session; sequence gaps imply no command.
    for (offset, input) in inputs.into_iter().enumerate() {
        emit(midi_renderer_routed::Input {
            connection,
            sequence: previous + offset as u64 + 1,
            input,
        });
    }
    true
}

pub(crate) struct DmxFrame<'a> {
    pub universe: u16,
    pub values: &'a [u8; 512],
    pub previous: &'a Mutex<HashMap<u16, Box<[u8; 512]>>>,
    pub mappings: &'a [DmxControlMapping],
}

pub(crate) fn forward_dmx_frame(
    app: &tauri::AppHandle,
    connection: midi_fader_input::Connection,
    sequence: &AtomicU64,
    fences: ExternalControlDispatchState<'_>,
    frame: DmxFrame<'_>,
) -> Option<Vec<OscInputEvent>> {
    forward_dmx_frame_with(connection, sequence, fences, frame, |payload| {
        let _ = app.emit(midi_renderer_routed::DMX_EVENT, payload);
    })
}

fn forward_dmx_frame_with(
    connection: midi_fader_input::Connection,
    sequence: &AtomicU64,
    fences: ExternalControlDispatchState<'_>,
    frame: DmxFrame<'_>,
    emit: impl FnMut(midi_renderer_routed::Input),
) -> Option<Vec<OscInputEvent>> {
    let mut previous = frame.previous.lock().ok()?;
    let events = io::dmx_input::control_events_from_changed_frame(
        frame.universe,
        frame.values,
        previous.get(&frame.universe).map(|value| value.as_ref()),
        frame.mappings,
    );
    let mut routed = Vec::new();
    let mut legacy = Vec::new();
    for event in events {
        match event {
            OscInputEvent::RendererRouted(input) => routed.push(input),
            event => legacy.push(event),
        }
    }
    if !forward_batch_with(connection, sequence, fences, routed, emit) {
        return None;
    }
    // Keep the previous accepted frame when publication is busy. Repeating the
    // same final DMX value after admission reopens must deliver that value once.
    previous.insert(frame.universe, Box::new(*frame.values));
    Some(legacy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ProjectExternalCommandAdmission;
    use protocol::MidiControlAction;
    use std::sync::atomic::AtomicBool;

    fn input() -> RendererRoutedInput {
        RendererRoutedInput {
            action: MidiControlAction::VideoTake,
            layer_id: None,
            clip_slot_id: None,
            isf_stage_id: None,
            video_group_id: None,
            control: None,
            position: 1.0,
            value: 1.0,
            active: true,
            toggle: false,
        }
    }

    #[test]
    fn forwarding_checks_every_callback_fence_without_holding_admission_during_emit() {
        let epoch = Arc::new(AtomicU64::new(7));
        let active = Arc::new(AtomicBool::new(false));
        let admission = Arc::new(ProjectExternalCommandAdmission::default());
        let installed = Arc::new(AtomicBool::new(true));
        let sequence = Arc::new(AtomicU64::new(0));
        let connection = midi_fader_input::Connection::new(42).unwrap();
        for (current_epoch, is_installed, expected) in
            [(7, true, true), (8, true, false), (7, false, false)]
        {
            epoch.store(current_epoch, Ordering::Release);
            installed.store(is_installed, Ordering::Release);
            let forwarded = Arc::new(AtomicBool::new(false));
            let (seen, gate) = (Arc::clone(&forwarded), Arc::clone(&admission));
            let accepted = forward_with(
                connection,
                &sequence,
                (&epoch, &active, &admission, &installed, 7),
                input(),
                move |payload| {
                    assert!(gate.gate.try_lock().is_ok());
                    assert_eq!(payload.connection.project_epoch, 42);
                    assert_eq!(payload.connection.input_session, connection.input_session);
                    assert_eq!(payload.sequence, 1);
                    seen.store(true, Ordering::Release);
                },
            );
            assert_eq!(
                (accepted, forwarded.load(Ordering::Acquire)),
                (expected, expected)
            );
        }
        assert_eq!(sequence.load(Ordering::Acquire), 1);
    }

    #[test]
    fn forwarding_waits_for_a_busy_project_and_rejects_sequence_exhaustion() {
        let epoch = Arc::new(AtomicU64::new(7));
        let active = Arc::new(AtomicBool::new(false));
        let admission = Arc::new(ProjectExternalCommandAdmission::default());
        let installed = Arc::new(AtomicBool::new(true));
        let sequence = Arc::new(AtomicU64::new(0));
        let connection = midi_fader_input::Connection::new(42).unwrap();
        let (sender, received) = std::sync::mpsc::channel();
        let guard = admission.gate.lock().unwrap();
        assert!(forward_with(
            connection,
            &sequence,
            (&epoch, &active, &admission, &installed, 7),
            input(),
            move |payload| sender.send(payload.sequence).unwrap(),
        ));
        assert!(received.try_recv().is_err());
        assert_eq!(sequence.load(Ordering::Acquire), 0);
        drop(guard);
        let second = std::time::Duration::from_secs(1);
        assert_eq!(received.recv_timeout(second).unwrap(), 1);
        while admission.deferred.pending() > 0 {
            std::thread::yield_now();
        }
        sequence.store(u64::MAX, Ordering::Release);
        forward_with(
            connection,
            &sequence,
            (&epoch, &active, &admission, &installed, 7),
            input(),
            |_| panic!("exhausted sequence must not wrap"),
        );
    }

    #[test]
    fn dmx_repeated_final_frame_recovers_after_every_admission_fence_without_duplicate_triggers() {
        let epoch = Arc::new(AtomicU64::new(7));
        let active = Arc::new(AtomicBool::new(false));
        let admission = Arc::new(ProjectExternalCommandAdmission::default());
        let installed = Arc::new(AtomicBool::new(false));
        let sequence = AtomicU64::new(0);
        let connection = midi_fader_input::Connection::new(42).unwrap();
        let previous = Mutex::new(HashMap::new());
        let mappings: Vec<DmxControlMapping> = ["VideoTake", "VideoIsfParam"]
            .into_iter()
            .map(|action| {
                serde_json::from_value(serde_json::json!({
                    "universe": 0, "channel": 1, "action": action,
                    "layer_id": 1, "isf_stage_id": 3, "attribute": "gain", "low": 0.0, "high": 1.0
                }))
                .unwrap()
            })
            .collect();
        let mut values = [0; 512];
        values[0] = 255;
        let mut emitted = Vec::new();
        for (busy, pending, is_installed) in [
            (false, false, false),
            (false, true, true),
            (true, false, true),
        ] {
            active.store(pending, Ordering::Release);
            installed.store(is_installed, Ordering::Release);
            let guard = busy.then(|| admission.gate.lock().unwrap());
            let result = forward_dmx_frame_with(
                connection,
                &sequence,
                (&epoch, &active, &admission, &installed, 7),
                DmxFrame {
                    universe: 0,
                    values: &values,
                    previous: &previous,
                    mappings: &mappings,
                },
                |input| emitted.push(input),
            );
            assert!(result.is_none());
            drop(guard);
            assert!(previous.lock().unwrap().is_empty());
            assert!(emitted.is_empty());
            assert_eq!(sequence.load(Ordering::Acquire), 0);
        }
        active.store(false, Ordering::Release);
        for _ in 0..2 {
            let result = forward_dmx_frame_with(
                connection,
                &sequence,
                (&epoch, &active, &admission, &installed, 7),
                DmxFrame {
                    universe: 0,
                    values: &values,
                    previous: &previous,
                    mappings: &mappings,
                },
                |input| {
                    assert!(admission.gate.try_lock().is_ok());
                    emitted.push(input);
                },
            );
            assert!(result.unwrap().is_empty());
        }
        assert_eq!(
            emitted.len(),
            2,
            "one trigger and one final fader value, without replay"
        );
        assert_eq!(emitted[0].input.action, MidiControlAction::VideoTake);
        assert_eq!(emitted[1].input.value, 1.0);
        assert_eq!((emitted[0].sequence, emitted[1].sequence), (1, 2));
    }
}
