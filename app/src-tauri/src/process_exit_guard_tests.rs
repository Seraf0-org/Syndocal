use super::*;

#[test]
fn a_refused_exit_ends_only_without_windows_and_running_outputs() {
    use MachineOutputRole::{Both, Lighting, Standby, Video};
    assert!(may_end_after_refusal(0, Standby, false, Some(0)));
    for (windows, role, outputs_open, cables) in [
        (1, Standby, false, Some(0)), // The operator can still act.
        (0, Both, false, Some(0)),
        (0, Lighting, false, Some(0)),
        (0, Video, false, Some(0)),
        (0, Standby, true, Some(0)),
        (0, Standby, false, Some(1)),
        (0, Standby, false, None), // Unknown is not proof.
    ] {
        assert!(!may_end_after_refusal(windows, role, outputs_open, cables));
    }
}

#[test]
fn the_limit_counts_only_an_unbroken_time_without_windows() {
    let start = Instant::now();
    let mut windowless = Windowless::default();
    assert!(!windowless.expired(1, start + WINDOWLESS_LIMIT * 5));
    let closed = start + WINDOWLESS_LIMIT * 6;
    assert!(!windowless.expired(0, closed));
    assert!(!windowless.expired(0, closed + WINDOWLESS_LIMIT / 2));
    assert!(!windowless.expired(1, closed + WINDOWLESS_LIMIT / 2));
    assert!(!windowless.expired(0, closed + WINDOWLESS_LIMIT));
    assert!(windowless.expired(0, closed + WINDOWLESS_LIMIT * 2));
}

#[test]
fn exit_wiring_ends_the_process_only_after_the_managed_boundary() {
    let source = include_str!("main.rs");
    let route = &source[source.rfind("tauri::RunEvent::ExitRequested {").unwrap()..];
    let position = |text: &str| route.find(text).unwrap_or_else(|| panic!("missing {text}"));
    let refused = position("Process exit was blocked by managed output boundary");
    let decision = position("if !process_exit_guard::end_after_refusal(");
    let finish = position("process_exit_guard::finish(app_handle);");
    assert!(refused < decision && decision < finish);
    assert!(route[..finish].contains("matches!(event, tauri::RunEvent::Exit)"));
}
