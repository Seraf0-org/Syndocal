use super::*;

struct Input {
    admission: Arc<ProjectExternalCommandAdmission>,
    epoch: Arc<AtomicU64>,
    active: Arc<AtomicBool>,
    installed: Option<Arc<AtomicBool>>,
    seen: Arc<Mutex<Vec<u32>>>,
}

impl Input {
    fn new() -> Self {
        Self {
            admission: Arc::default(),
            epoch: Arc::new(AtomicU64::new(7)),
            active: Arc::default(),
            installed: Some(Arc::new(AtomicBool::new(true))),
            seen: Arc::default(),
        }
    }

    fn send(&self, value: u32) -> Dispatch<()> {
        let seen = Arc::clone(&self.seen);
        run_or_queue(
            &self.admission,
            CallbackFence {
                epoch: &self.epoch,
                captured_epoch: 7,
                transaction_active: &self.active,
                installed: self.installed.as_ref().unwrap(),
            },
            move || seen.lock().unwrap().push(value),
            |_| {},
        )
    }

    fn wait_until_idle(&self) {
        let deadline = Instant::now() + MAX_WAIT + Duration::from_secs(5);
        while self.admission.deferred.pending() > 0 {
            assert!(Instant::now() < deadline, "the queue never drained");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn seen(&self) -> Vec<u32> {
        self.seen.lock().unwrap().clone()
    }
}

#[test]
fn commands_received_while_the_project_is_busy_run_later_in_order() {
    let input = Input::new();
    assert_eq!(input.send(0), Dispatch::Ran(()));
    let gate = input.admission.gate.lock().unwrap();
    let started = Instant::now();
    for value in 1..200 {
        assert_eq!(input.send(value), Dispatch::Queued);
    }
    assert!(
        started.elapsed() < Duration::from_millis(500),
        "a callback must not wait for the gate"
    );
    assert_eq!(input.seen(), [0]);
    drop(gate);
    // A command arriving during the drain may not overtake the queue.
    for value in 200..300 {
        assert_ne!(input.send(value), Dispatch::Refused);
    }
    input.wait_until_idle();
    assert_eq!(input.seen(), (0..300).collect::<Vec<_>>());
    assert_eq!(input.admission.deferred.discarded(), 0);
}

#[test]
fn a_transaction_holds_commands_back_without_losing_them() {
    let input = Input::new();
    input.active.store(true, Ordering::Release);
    assert_eq!(input.send(1), Dispatch::Queued);
    std::thread::sleep(Duration::from_millis(30));
    assert!(input.seen().is_empty());
    input.active.store(false, Ordering::Release);
    input.wait_until_idle();
    assert_eq!(input.seen(), [1]);
}

#[test]
fn a_replaced_project_or_stopped_input_discards_its_queued_commands() {
    let input = Input::new();
    let gate = input.admission.gate.lock().unwrap();
    assert_eq!(input.send(1), Dispatch::Queued);
    input.epoch.store(8, Ordering::Release);
    drop(gate);
    input.wait_until_idle();

    let mut input_b = Input::new();
    let admission = Arc::clone(&input_b.admission);
    let gate = admission.gate.lock().unwrap();
    assert_eq!(input_b.send(1), Dispatch::Queued);
    drop(input_b.installed.take());
    drop(gate);
    input_b.wait_until_idle();
    for input in [&input, &input_b] {
        assert!(input.seen().is_empty());
        assert_eq!(input.admission.deferred.discarded(), 1);
    }
}

#[test]
fn a_command_that_waited_too_long_is_discarded() {
    let input = Input::new();
    let gate = input.admission.gate.lock().unwrap();
    assert_eq!(input.send(1), Dispatch::Queued);
    input.wait_until_idle();
    drop(gate);
    assert!(input.seen().is_empty());
    assert_eq!(input.admission.deferred.discarded(), 1);
}

#[test]
fn stale_uninstalled_and_faulted_inputs_are_refused_at_once() {
    let input = Input::new();
    input.epoch.store(8, Ordering::Release);
    assert_eq!(input.send(1), Dispatch::Refused);
    input.epoch.store(7, Ordering::Release);
    let installed = input.installed.as_ref().unwrap();
    installed.store(false, Ordering::Release);
    assert_eq!(input.send(1), Dispatch::Refused);
    installed.store(true, Ordering::Release);
    input
        .admission
        .recovery_authority_faulted
        .store(true, Ordering::Release);
    assert_eq!(input.send(1), Dispatch::Refused);
    assert!(input.seen().is_empty());
}

#[test]
fn what_follows_a_command_runs_after_the_gate_is_released() {
    let input = Input::new();
    let free = Arc::new(AtomicBool::new(false));
    let send = || {
        let (admission, free) = (Arc::clone(&input.admission), Arc::clone(&free));
        run_or_queue(
            &input.admission,
            CallbackFence {
                epoch: &input.epoch,
                captured_epoch: 7,
                transaction_active: &input.active,
                installed: input.installed.as_ref().unwrap(),
            },
            || {},
            move |_| free.store(admission.gate.try_lock().is_ok(), Ordering::Release),
        )
    };
    assert_eq!(send(), Dispatch::Ran(()));
    assert!(free.swap(false, Ordering::AcqRel));
    let gate = input.admission.gate.lock().unwrap();
    assert_eq!(send(), Dispatch::Queued);
    drop(gate);
    input.wait_until_idle();
    assert!(free.load(Ordering::Acquire));
}
