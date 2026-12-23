//! Keeps OSC/MIDI input that arrives while the project admission gate is busy.
//!
//! An input callback must never wait for that gate: a project replacement
//! holds it while joining the very worker the callback runs on. Instead the
//! callback hands its command to a short in-order queue, and a separate thread
//! (never joined by a replacement) runs it as soon as the gate is free.
//!
//! Every fence is checked again when a queued command finally runs. It is
//! discarded when the project or its mappings changed, when its input was
//! stopped, or when it waited longer than `MAX_WAIT`.
use crate::{try_lock_project_external_command_admission, ProjectExternalCommandAdmission};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        mpsc::{sync_channel, SyncSender},
        Arc, Mutex, Weak,
    },
    time::{Duration, Instant},
};

const MAX_WAIT: Duration = Duration::from_secs(5);
const RETRY_INTERVAL: Duration = Duration::from_millis(2);
const CAPACITY: usize = 4096;

/// The callback generation a command was received under.
pub(crate) struct CallbackFence<'a> {
    pub epoch: &'a Arc<AtomicU64>,
    pub captured_epoch: u64,
    pub transaction_active: &'a Arc<AtomicBool>,
    pub installed: &'a Arc<AtomicBool>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Dispatch<T> {
    Ran(T),
    Queued,
    Refused,
}

/// The `installed` flag is owned by the input's own callback, so it can no
/// longer be upgraded once that input was stopped or replaced.
struct Job {
    admission: Arc<ProjectExternalCommandAdmission>,
    epoch: Arc<AtomicU64>,
    captured_epoch: u64,
    transaction_active: Arc<AtomicBool>,
    installed: Weak<AtomicBool>,
    received: Instant,
    run: Box<dyn FnOnce(std::sync::MutexGuard<'_, ()>) + Send>,
}

#[derive(Default)]
pub(crate) struct DeferredExternalCommands {
    sender: Mutex<Option<SyncSender<Job>>>,
    pending: Arc<AtomicUsize>,
    discarded: AtomicU64,
    last_report: Mutex<Option<Instant>>,
}

impl DeferredExternalCommands {
    pub(crate) fn pending(&self) -> usize {
        self.pending.load(Ordering::Acquire)
    }

    #[cfg(test)]
    pub(crate) fn discarded(&self) -> u64 {
        self.discarded.load(Ordering::Acquire)
    }

    fn note_discarded(&self, reason: &str) {
        let total = self.discarded.fetch_add(1, Ordering::AcqRel) + 1;
        // A fader can lose hundreds a second; one line a second tells enough.
        let Ok(mut last) = self.last_report.lock() else {
            return;
        };
        if last.is_some_and(|at| at.elapsed() < Duration::from_secs(1)) {
            return;
        }
        *last = Some(Instant::now());
        eprintln!("Discarded an external control command ({reason}); {total} since start");
    }

    fn push(&self, job: Job) -> bool {
        let Ok(mut sender) = self.sender.lock() else {
            return false;
        };
        if sender.is_none() {
            let (created, receiver) = sync_channel::<Job>(CAPACITY);
            let pending = Arc::clone(&self.pending);
            let started = std::thread::Builder::new()
                .name("external-command-queue".to_string())
                .spawn(move || {
                    for job in receiver {
                        run_when_admitted(job);
                        // Only now may a newer command take the direct path.
                        pending.fetch_sub(1, Ordering::AcqRel);
                    }
                });
            if started.is_err() {
                return false;
            }
            *sender = Some(created);
        }
        self.pending.fetch_add(1, Ordering::AcqRel);
        let queued = sender
            .as_ref()
            .is_some_and(|sender| sender.try_send(job).is_ok());
        if !queued {
            self.pending.fetch_sub(1, Ordering::AcqRel);
        }
        queued
    }
}

fn run_when_admitted(job: Job) {
    let Job {
        admission,
        epoch,
        captured_epoch,
        transaction_active,
        installed,
        received,
        run,
    } = job;
    loop {
        let input_is_current = epoch.load(Ordering::Acquire) == captured_epoch
            && installed
                .upgrade()
                .is_some_and(|installed| installed.load(Ordering::Acquire));
        if !input_is_current {
            admission
                .deferred
                .note_discarded("its project or input was replaced");
            return;
        }
        if received.elapsed() > MAX_WAIT {
            admission
                .deferred
                .note_discarded("the project stayed busy too long");
            return;
        }
        if let Some(guard) = try_lock_project_external_command_admission(&admission) {
            // The epoch only changes under this gate, so check it again here.
            if epoch.load(Ordering::Acquire) == captured_epoch
                && installed.strong_count() > 0
                && !transaction_active.load(Ordering::Acquire)
            {
                run(guard);
                return;
            }
        }
        std::thread::sleep(RETRY_INTERVAL);
    }
}

/// Run `admitted` under the project gate, then `after` once it is released.
/// While the gate or a project transaction is busy both are queued instead,
/// and later commands follow them in order.
pub(crate) fn run_or_queue<T: Send + 'static>(
    admission: &Arc<ProjectExternalCommandAdmission>,
    fence: CallbackFence<'_>,
    admitted: impl FnOnce() -> T + Send + 'static,
    after: impl FnOnce(&T) + Send + 'static,
) -> Dispatch<T> {
    let input_is_current = || {
        fence.epoch.load(Ordering::Acquire) == fence.captured_epoch
            && fence.installed.load(Ordering::Acquire)
    };
    if admission.deferred.pending() == 0 {
        if let Some(guard) = try_lock_project_external_command_admission(admission) {
            if !input_is_current() {
                return Dispatch::Refused;
            }
            if !fence.transaction_active.load(Ordering::Acquire) {
                let result = admitted();
                drop(guard);
                after(&result);
                return Dispatch::Ran(result);
            }
        }
    }
    if !input_is_current() || admission.is_faulted() {
        return Dispatch::Refused;
    }
    let queued = admission.deferred.push(Job {
        admission: Arc::clone(admission),
        epoch: Arc::clone(fence.epoch),
        captured_epoch: fence.captured_epoch,
        transaction_active: Arc::clone(fence.transaction_active),
        installed: Arc::downgrade(fence.installed),
        received: Instant::now(),
        run: Box::new(move |guard| {
            let result = admitted();
            drop(guard);
            after(&result);
        }),
    });
    if queued {
        Dispatch::Queued
    } else {
        admission.deferred.note_discarded("the queue is full");
        Dispatch::Refused
    }
}

#[cfg(test)]
#[path = "deferred_external_commands_tests.rs"]
mod tests;
