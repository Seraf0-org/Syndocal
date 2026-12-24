//! Notices when the timecode that drives the timeline stops arriving.
//!
//! A playback machine that freezes or drops off the network sends no "pause".
//! The timeline then holds its last look, lasers included, until somebody
//! reacts. A project opts in by mapping `TIMECODE_LOST_ADDRESS` to a cue.
use super::{normalize_osc_address, OscControlAction, OscControlMapping, OscInputEvent};
use protocol::CueId;
use std::time::{Duration, Instant};

/// Reserved mapping address: its cues run when the timecode is lost.
pub const TIMECODE_LOST_ADDRESS: &str = "/syndocal/timecode/lost";
/// Longer than a loading hitch, short enough for an unattended look.
pub const TIMECODE_LOST_AFTER: Duration = Duration::from_secs(2);
/// How soon an action that could not run yet is offered again.
const RETRY_AFTER: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimecodeSignal {
    Lost,
    Restored,
    /// The sender paused while the signal was lost.
    Ended,
}

/// Receives a change of the signal; false asks for the same change again.
pub type TimecodeSignalHandler = Box<dyn Fn(TimecodeSignal) -> bool + Send>;

fn is_timecode_lost_mapping(mapping: &OscControlMapping) -> bool {
    normalize_osc_address(&mapping.address) == TIMECODE_LOST_ADDRESS
}

/// Cues mapped to the reserved address. Any other action there is an error, so
/// a guard that cannot act is reported when the input starts, not in a show.
pub fn timecode_lost_cues(mappings: &[OscControlMapping]) -> Result<Vec<CueId>, String> {
    mappings
        .iter()
        .filter(|mapping| is_timecode_lost_mapping(mapping))
        .map(|mapping| match (&mapping.action, mapping.cue_id) {
            (OscControlAction::TriggerCue, Some(cue_id)) => Ok(cue_id),
            _ => Err(format!(
                "{TIMECODE_LOST_ADDRESS} supports the Trigger Cue action only"
            )),
        })
        .collect()
}

#[derive(Debug, Default)]
pub(super) struct TimecodeWatch {
    /// The last timecode, while the sender has not paused.
    last: Option<Instant>,
    lost: bool,
    /// Next time to offer an undelivered change.
    retry_at: Option<(TimecodeSignal, Instant)>,
}

impl TimecodeWatch {
    /// Note one received event. Returns a change to report before the event.
    pub(super) fn observe(
        &mut self,
        event: &OscInputEvent,
        now: Instant,
    ) -> Option<TimecodeSignal> {
        match event {
            OscInputEvent::SyncTimelineTimecode { .. } => {
                self.last = Some(now);
                std::mem::take(&mut self.lost).then_some(TimecodeSignal::Restored)
            }
            // The sender ended the song itself; silence is expected now.
            OscInputEvent::SetTimelinePlaying(false) => {
                let lost = std::mem::take(self).lost;
                lost.then_some(TimecodeSignal::Ended)
            }
            _ => None,
        }
    }

    /// Call often. Returns a change to report now.
    pub(super) fn tick(&mut self, now: Instant) -> Option<TimecodeSignal> {
        if let Some((signal, at)) = self.retry_at {
            return (now >= at).then_some(signal);
        }
        let silent = self
            .last
            .is_some_and(|last| now.duration_since(last) >= TIMECODE_LOST_AFTER);
        (silent && !std::mem::replace(&mut self.lost, silent)).then_some(TimecodeSignal::Lost)
    }

    pub(super) fn reported(&mut self, signal: TimecodeSignal, delivered: bool, now: Instant) {
        self.retry_at = (!delivered).then_some((signal, now + RETRY_AFTER));
    }
}

#[cfg(test)]
#[path = "osc_timecode_watch_tests.rs"]
mod tests;
