//! How the viewer is started: from a terminal, by itself, or by Syndocal.
use std::io::BufRead;
use zeroize::Zeroizing;

/// Syndocal passes this and then writes Web Remote URLs to standard input, one
/// per line. The pairing PIN therefore never shows up in a process listing.
pub const FOLLOW_ARGUMENT: &str = "--follow-syndocal";

/// What reaches the window loop from outside the window itself.
pub enum Input {
    Menu(muda::MenuEvent),
    Follow(Zeroizing<String>),
    SyndocalClosed,
}

/// Reads URLs until Syndocal closes its end, which it also does when it exits.
pub fn follow(input: impl BufRead, mut send: impl FnMut(Input)) {
    for line in input.lines() {
        let Ok(line) = line else { break };
        let url = Zeroizing::new(line);
        if !url.trim().is_empty() {
            send(Input::Follow(url));
        }
    }
    send(Input::SyndocalClosed);
}

/// Runs that a script waits on must never stop at a message box.
pub fn is_automated() -> bool {
    std::env::args().any(|arg| {
        matches!(
            arg.as_str(),
            "--smoke" | "--capture" | "--bench" | "--version"
        )
    })
}

pub fn show_failure(error: &str) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Syndocal 3D")
        .set_description(error)
        .show();
}

/// A Windows GUI program has no console of its own. Printing still works when
/// it was started from one. Returns whether someone can read that output.
#[cfg(windows)]
pub fn use_parent_terminal() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    // SAFETY: The call takes no pointers and only affects this process.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) != 0 }
}

#[cfg(not(windows))]
pub fn use_parent_terminal() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_url_is_followed_until_syndocal_closes_the_pipe() {
        let mut seen = Vec::new();
        follow("first\n\r\nsecond\r\n".as_bytes(), |input| {
            seen.push(match input {
                Input::Follow(url) => url.trim().to_string(),
                Input::SyndocalClosed => "closed".into(),
                Input::Menu(_) => unreachable!(),
            })
        });
        assert_eq!(seen, ["first", "second", "closed"]);
    }
}
