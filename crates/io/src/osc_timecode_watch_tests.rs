use super::*;
use crate::osc::{OscInput, OscInputConfig};
use protocol::ClockSource;
use rosc::{encoder, OscMessage, OscPacket, OscType};
use std::{
    net::UdpSocket,
    sync::mpsc::{channel, RecvTimeoutError},
};

fn timecode(position_ms: u64) -> OscInputEvent {
    OscInputEvent::SyncTimelineTimecode {
        position_ms,
        source: ClockSource::Ltc,
    }
}

fn mapping(address: &str, action: &str, cue_id: Option<u64>) -> OscControlMapping {
    serde_json::from_value(serde_json::json!({
        "address": address, "action": action, "cue_id": cue_id, "low": 0.0, "high": 1.0,
    }))
    .unwrap()
}

#[test]
fn silence_after_timecode_is_reported_once_and_its_return_too() {
    let (start, mut watch) = (Instant::now(), TimecodeWatch::default());
    let at = |ms| start + Duration::from_millis(ms);
    assert_eq!(watch.tick(at(60_000)), None, "nothing was ever received");
    assert_eq!(watch.observe(&timecode(1), at(60_000)), None);
    assert_eq!(watch.tick(at(61_999)), None, "a short hitch is not a loss");
    assert_eq!(watch.tick(at(62_000)), Some(TimecodeSignal::Lost));
    watch.reported(TimecodeSignal::Lost, true, at(62_000));
    assert_eq!(
        watch.tick(at(90_000)),
        None,
        "an operator's later look stays"
    );
    assert_eq!(
        watch.observe(&timecode(2), at(90_000)),
        Some(TimecodeSignal::Restored)
    );
    assert_eq!(watch.observe(&timecode(3), at(90_010)), None);
    assert_eq!(watch.tick(at(92_010)), Some(TimecodeSignal::Lost));
}

#[test]
fn a_pause_from_the_sender_ends_the_watch() {
    let (start, mut watch) = (Instant::now(), TimecodeWatch::default());
    watch.observe(&timecode(1), start);
    let pause = OscInputEvent::SetTimelinePlaying(false);
    assert_eq!(watch.observe(&pause, start), None);
    assert_eq!(watch.tick(start + Duration::from_secs(60)), None);
    // Paused only after the loss was noticed: nothing may resume later.
    watch.observe(&timecode(2), start);
    let lost = start + TIMECODE_LOST_AFTER;
    assert_eq!(watch.tick(lost), Some(TimecodeSignal::Lost));
    assert_eq!(watch.observe(&pause, lost), Some(TimecodeSignal::Ended));
    assert_eq!(watch.observe(&timecode(3), lost), None);
}

#[test]
fn an_action_that_could_not_run_is_offered_again_until_it_does() {
    let (start, mut watch) = (Instant::now(), TimecodeWatch::default());
    watch.observe(&timecode(1), start);
    let lost = start + TIMECODE_LOST_AFTER;
    assert_eq!(watch.tick(lost), Some(TimecodeSignal::Lost));
    watch.reported(TimecodeSignal::Lost, false, lost);
    assert_eq!(watch.tick(lost), None);
    assert_eq!(watch.tick(lost + RETRY_AFTER), Some(TimecodeSignal::Lost));
    watch.reported(TimecodeSignal::Lost, true, lost + RETRY_AFTER);
    assert_eq!(watch.tick(lost + RETRY_AFTER * 9), None);
}

#[test]
fn only_cues_can_be_mapped_to_the_reserved_address() {
    let other = mapping("/desk/1", "LightingMaster", None);
    assert_eq!(timecode_lost_cues(&[other.clone()]), Ok(vec![]));
    let cue = mapping("syndocal/timecode/lost/", "TriggerCue", Some(7));
    assert_eq!(timecode_lost_cues(&[other, cue]), Ok(vec![7]));
    let wrong = mapping(TIMECODE_LOST_ADDRESS, "LightingMaster", None);
    assert!(timecode_lost_cues(&[wrong]).is_err());
    // A wildcard fader mapping never becomes a safety action by accident.
    let wildcard = mapping("/syndocal/timecode/*", "TriggerCue", Some(7));
    assert_eq!(timecode_lost_cues(&[wildcard]), Ok(vec![]));
}

#[test]
fn a_silent_sender_is_noticed_over_a_real_socket() {
    let port = UdpSocket::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let (signals, received) = channel();
    let handler = signals.clone();
    let input = OscInput::start_with_timecode_watch(
        OscInputConfig {
            bind_ip: "127.0.0.1".into(),
            port,
        },
        Vec::new(),
        Some(Box::new(move |signal| handler.send(Some(signal)).is_ok())),
        move |event| {
            if matches!(event, OscInputEvent::SyncTimelineTimecode { .. }) {
                signals.send(None).unwrap();
            }
        },
    )
    .unwrap();
    let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
    let packet = encoder::encode(&OscPacket::Message(OscMessage {
        addr: "/syndocal/timeline/timecode".into(),
        args: vec![OscType::Int(1_000), OscType::String("ltc".into())],
    }))
    .unwrap();
    let send = || sender.send_to(&packet, ("127.0.0.1", port)).unwrap();
    let wait = Duration::from_secs(10);
    send();
    assert_eq!(received.recv_timeout(wait), Ok(None));
    let silent_since = Instant::now();
    assert_eq!(received.recv_timeout(wait), Ok(Some(TimecodeSignal::Lost)));
    assert!(silent_since.elapsed() >= TIMECODE_LOST_AFTER - Duration::from_millis(50));
    send();
    assert_eq!(
        received.recv_timeout(wait),
        Ok(Some(TimecodeSignal::Restored))
    );
    assert_eq!(
        received.recv_timeout(wait),
        Ok(None),
        "then the event itself"
    );
    drop(input);
    assert_eq!(
        received.recv_timeout(wait),
        Err(RecvTimeoutError::Disconnected)
    );
}
