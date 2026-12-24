//! Runs the project's "timecode lost" cues when a playback machine that drives
//! the timeline over OSC goes silent, and lets the timeline continue when it
//! returns. Off unless the project maps `TIMECODE_LOST_ADDRESS` to a cue.
//!
//! This does what the sender's own pause would have done: the timeline and its
//! effects stop, then the cues run. Like every OSC command it passes the
//! project gate; if a busy project discards it, it is offered again.
use super::{
    deferred_external_commands::{run_or_queue, CallbackFence, Dispatch},
    ProjectExternalCommandAdmission,
};
use engine::{EngineCommand, EngineHandle};
use io::osc::timecode_watch::{TimecodeSignal, TimecodeSignalHandler};
use protocol::CueId;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc,
};

pub(crate) struct Guard {
    pub engine: EngineHandle,
    pub cues: Vec<CueId>,
    pub epoch: Arc<AtomicU64>,
    pub captured_epoch: u64,
    pub transaction_active: Arc<AtomicBool>,
    pub admission: Arc<ProjectExternalCommandAdmission>,
    pub installed: Arc<AtomicBool>,
    pub progress: Arc<Progress>,
}

#[derive(Default)]
pub(crate) struct Progress {
    /// The signal is lost now; a queued action checks it before running.
    lost: AtomicBool,
    /// The cues for the current loss have run.
    applied: AtomicBool,
    /// An action waits in the queue.
    waiting: AtomicBool,
    /// This guard stopped a running timeline.
    resume: AtomicBool,
}

/// Clears `waiting` when the queue runs or discards its job.
struct Waiting(Arc<Progress>);

impl Drop for Waiting {
    fn drop(&mut self) {
        self.0.waiting.store(false, Ordering::Release);
    }
}

impl Guard {
    pub(crate) fn into_handler(self) -> Option<TimecodeSignalHandler> {
        (!self.cues.is_empty())
            .then(|| -> TimecodeSignalHandler { Box::new(move |signal| self.handle(signal)) })
    }

    fn dispatch(&self, job: impl FnOnce() + Send + 'static) -> bool {
        let fence = CallbackFence {
            epoch: &self.epoch,
            captured_epoch: self.captured_epoch,
            transaction_active: &self.transaction_active,
            installed: &self.installed,
        };
        matches!(
            run_or_queue(&self.admission, fence, job, |_| {}),
            Dispatch::Ran(())
        )
    }

    /// Returns false until the change has really been carried out.
    pub(crate) fn handle(&self, signal: TimecodeSignal) -> bool {
        match signal {
            TimecodeSignal::Lost => self.lost(),
            TimecodeSignal::Restored => self.restored(),
            TimecodeSignal::Ended => {
                self.progress.lost.store(false, Ordering::Release);
                self.progress.resume.store(false, Ordering::Release);
                true
            }
        }
    }

    fn lost(&self) -> bool {
        let progress = &self.progress;
        if !progress.lost.swap(true, Ordering::AcqRel) {
            progress.applied.store(false, Ordering::Release);
            eprintln!("Timecode over OSC stopped without a pause; running the timecode-lost cues");
        }
        if progress.applied.load(Ordering::Acquire) {
            return true;
        }
        if progress.waiting.swap(true, Ordering::AcqRel) {
            return false;
        }
        let waiting = Waiting(Arc::clone(progress));
        let (engine, cues) = (self.engine.clone(), self.cues.clone());
        // Neither transport nor running a cue changes the saved project, so
        // there is no project change to note here.
        self.dispatch(move || {
            let progress = &waiting.0;
            if !progress.lost.load(Ordering::Acquire) {
                return; // It came back while this waited.
            }
            if engine
                .control_plane_runtime_snapshot()
                .timeline_transport_active
            {
                let stopped = engine
                    .send(EngineCommand::SetTimelinePlaying(false))
                    .is_ok();
                progress.resume.store(stopped, Ordering::Release);
            }
            let mut sent = true;
            for cue in cues {
                sent &= engine.send(EngineCommand::TriggerCue(cue)).is_ok();
            }
            progress.applied.store(sent, Ordering::Release);
        });
        progress.applied.load(Ordering::Acquire)
    }

    fn restored(&self) -> bool {
        let progress = &self.progress;
        if progress.lost.swap(false, Ordering::AcqRel) {
            eprintln!("Timecode over OSC returned");
        }
        if !progress.resume.load(Ordering::Acquire) {
            return true;
        }
        let (engine, progress) = (self.engine.clone(), Arc::clone(progress));
        self.dispatch(move || {
            if !progress.lost.load(Ordering::Acquire)
                && progress.resume.swap(false, Ordering::AcqRel)
            {
                let _ = engine.send(EngineCommand::SetTimelinePlaying(true));
            }
        })
    }
}

#[cfg(test)]
#[path = "osc_timecode_guard_tests.rs"]
mod tests;
