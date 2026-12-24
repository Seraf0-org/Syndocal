//! Makes sure a closed Syndocal really ends.
//!
//! Three things could leave a process without any window behind: an exit the
//! managed lease boundary refused (nothing asked again), an output shutdown
//! that never returned, and a library that hangs while the process unloads.
//! None of this runs while a window is open.
use super::{
    apply_standby_output_ownership_role_command, native_video_output_retirement_labels, AppState,
    MachineOutputRole,
};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};

const RETRY_AFTER: Duration = Duration::from_secs(1);
/// Outputs stop within seconds; recordings and video workers are joined there.
const WINDOWLESS_LIMIT: Duration = Duration::from_secs(30);
const CLEANUP_LIMIT: Duration = Duration::from_secs(10);

#[derive(Default)]
pub(crate) struct ProcessExitGuard {
    watching: AtomicBool,
    retrying: AtomicBool,
    restart: AtomicBool,
}

/// After a refused managed release, the process may still end once nobody can
/// operate it and the engine shows that no output is left running.
pub(crate) fn may_end_after_refusal(
    windows_open: usize,
    role: MachineOutputRole,
    output_windows_or_workers_open: bool,
    active_dmx_cables: Option<usize>,
) -> bool {
    windows_open == 0
        && role == MachineOutputRole::Standby
        && !output_windows_or_workers_open
        && active_dmx_cables == Some(0)
}

/// How long the process has had no window, restarted whenever one is open.
#[derive(Default)]
struct Windowless(Option<Instant>);

impl Windowless {
    fn expired(&mut self, windows_open: usize, now: Instant) -> bool {
        if windows_open > 0 {
            self.0 = None;
            return false;
        }
        now.duration_since(*self.0.get_or_insert(now)) >= WINDOWLESS_LIMIT
    }
}

/// Watch from the moment the main window closes.
pub(crate) fn watch(app: &AppHandle) {
    if app
        .state::<ProcessExitGuard>()
        .watching
        .swap(true, Ordering::AcqRel)
    {
        return;
    }
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("syndocal-exit-watch".to_string())
        .spawn(move || {
            let mut windowless = Windowless::default();
            loop {
                if windowless.expired(app.windows().len(), Instant::now()) {
                    eprintln!("Syndocal had no window for {WINDOWLESS_LIMIT:?} and did not end; ending it");
                    terminate();
                    return;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        });
}

pub(crate) fn note_exit_code(app: &AppHandle, code: Option<i32>) {
    if code == Some(tauri::RESTART_EXIT_CODE) {
        app.state::<ProcessExitGuard>()
            .restart
            .store(true, Ordering::Release);
    }
}

/// The managed boundary refused this exit. True lets the process end anyway;
/// otherwise the outputs are stopped again and exit is requested once more.
pub(crate) fn end_after_refusal(app: &AppHandle, state: &AppState) -> bool {
    let windows_open = app.windows().len();
    let outputs_open =
        native_video_output_retirement_labels(app, &state.native_video_output_workers)
            .map_or(true, |labels| !labels.is_empty());
    let cables = state
        .engine
        .try_independent_usb_dmx_route_statuses()
        .ok()
        .zip(
            state
                .engine
                .try_show_serial_dmx_safety_blackout_route_status_snapshot()
                .ok(),
        )
        .map(|(cables, first)| {
            usize::from(first.status.active)
                + cables.iter().filter(|cable| cable.status.active).count()
        });
    let role = state.engine.output_ownership_status().effective_role;
    if may_end_after_refusal(windows_open, role, outputs_open, cables) {
        eprintln!("No window and no running output remain; ending the process");
        return true;
    }
    if windows_open == 0
        && !app
            .state::<ProcessExitGuard>()
            .retrying
            .swap(true, Ordering::AcqRel)
    {
        let app = app.clone();
        let _ = std::thread::Builder::new()
            .name("syndocal-exit-retry".to_string())
            .spawn(move || {
                std::thread::sleep(RETRY_AFTER);
                let state = app.state::<AppState>();
                if let Err(error) = apply_standby_output_ownership_role_command(
                    &app,
                    &state,
                    MachineOutputRole::Standby,
                ) {
                    eprintln!("Stopping outputs again before exit: {error}");
                }
                app.state::<ProcessExitGuard>()
                    .retrying
                    .store(false, Ordering::Release);
                app.exit(0);
            });
    }
    false
}

/// `RunEvent::Exit`: every boundary has passed. `ExitProcess` would now unload
/// video, audio and driver libraries one by one after killing their threads,
/// and a library that waits for such a thread never returns. Clean up as Tauri
/// does, then end the process directly. A restart stays with Tauri.
pub(crate) fn finish(app: &AppHandle) {
    if !cfg!(target_os = "windows")
        || app
            .state::<ProcessExitGuard>()
            .restart
            .load(Ordering::Acquire)
    {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("syndocal-exit-deadline".to_string())
        .spawn(|| {
            std::thread::sleep(CLEANUP_LIMIT);
            eprintln!("Cleanup before exit took longer than {CLEANUP_LIMIT:?}; ending the process");
            terminate();
        });
    app.cleanup_before_exit();
    terminate();
}

#[cfg(target_os = "windows")]
fn terminate() {
    use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
    // SAFETY: the pseudo handle always names this process.
    if let Err(error) = unsafe { TerminateProcess(GetCurrentProcess(), 0) } {
        eprintln!("The process could not end itself: {error}");
    }
}

#[cfg(not(target_os = "windows"))]
fn terminate() {
    std::process::exit(0);
}

#[cfg(test)]
#[path = "process_exit_guard_tests.rs"]
mod tests;
