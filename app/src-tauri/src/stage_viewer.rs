//! Opens Syndocal 3D beside the app and lets it follow the running show.
//!
//! The viewer reads the show over its own loopback listener. That listener
//! ignores every command, so the viewer can only look, and it is separate from
//! Web Remote: opening the viewer never starts, stops or reconfigures that.
use engine::EngineHandle;
use io::remote_ws::RemoteWsServer;
use protocol::{EngineSnapshot, RemoteControlConfig, VideoRuntimeStatus};
use serde_json::json;
use std::{
    io::Write,
    net::{Ipv4Addr, TcpListener},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::Mutex,
    time::Duration,
};
use zeroize::Zeroizing;

const PROGRAM: &str = if cfg!(windows) {
    "syndocal-3d.exe"
} else {
    "syndocal-3d"
};
const FOLLOW_ARGUMENT: &str = "--follow-syndocal";
const START_ATTEMPTS: usize = 5;
const SNAPSHOT_ATTEMPTS: usize = 40;
const SNAPSHOT_RETRY: Duration = Duration::from_millis(5);

#[derive(Default)]
pub struct StageViewer(Mutex<Option<Session>>);

struct Session {
    viewer: Child,
    input: ChildStdin,
    feed: ShowFeed,
}

struct ShowFeed {
    url: Zeroizing<String>,
    _server: RemoteWsServer,
}

impl ShowFeed {
    fn start(
        snapshot: impl Fn() -> Option<EngineSnapshot> + Send + Sync + Clone + 'static,
    ) -> Result<Self, String> {
        let mut failure = String::new();
        // Another program can take the free port before the listener binds it.
        for _ in 0..START_ATTEMPTS {
            let port = free_port()?;
            let pin = pairing_pin()?;
            let config = RemoteControlConfig {
                bind_ip: Ipv4Addr::LOCALHOST.to_string(),
                port,
                pairing_pin: pin.to_string(),
                max_connections: 4,
                ..RemoteControlConfig::default()
            };
            match RemoteWsServer::start_with_snapshot_and_video_status_providers_and_dj_link_with_process_fence(
                config,
                |_command| {},
                snapshot.clone(),
                (
                    VideoRuntimeStatus::default,
                    || json!([]),
                    || json!({ "inputs": [], "outputs": [] }),
                    || json!({ "active_routes": [], "active_count": 0 }),
                    || json!({ "report": null, "events": [] }),
                ),
                None,
                None,
            ) {
                Ok(server) => {
                    return Ok(Self {
                        url: Zeroizing::new(format!(
                            "http://localhost:{port}/remote?token={}",
                            pin.as_str()
                        )),
                        _server: server,
                    })
                }
                Err(error) => failure = error.to_string(),
            }
        }
        Err(format!("The 3D view could not read the show: {failure}"))
    }
}

impl StageViewer {
    /// Opens the viewer, or brings the open one forward and reconnects it.
    pub fn open(&self, engine: &EngineHandle) -> Result<(), String> {
        let mut session = self
            .0
            .lock()
            .map_err(|_| "The 3D view state is unavailable".to_string())?;
        if let Some(open) = session.as_mut() {
            if matches!(open.viewer.try_wait(), Ok(None))
                && send_url(&mut open.input, &open.feed.url).is_ok()
            {
                return Ok(());
            }
        }
        *session = None;
        let program = installed_viewer(&std::env::current_exe().map_err(|e| e.to_string())?)?;
        let engine = engine.clone();
        let feed = ShowFeed::start(move || patient_snapshot(|| engine.try_snapshot()))?;
        let mut viewer = Command::new(&program)
            .arg(FOLLOW_ARGUMENT)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("Syndocal 3D did not start: {error}"))?;
        let mut input = viewer
            .stdin
            .take()
            .ok_or("Syndocal 3D did not accept a connection")?;
        send_url(&mut input, &feed.url)
            .map_err(|error| format!("Syndocal 3D closed while starting: {error}"))?;
        *session = Some(Session {
            viewer,
            input,
            feed,
        });
        Ok(())
    }
}

/// The engine republishes its snapshot many times a second. A read that lands on
/// one of those moments tries again instead of showing the viewer as cut off.
fn patient_snapshot(read: impl Fn() -> Option<EngineSnapshot>) -> Option<EngineSnapshot> {
    (0..SNAPSHOT_ATTEMPTS).find_map(|attempt| {
        if attempt > 0 {
            std::thread::sleep(SNAPSHOT_RETRY);
        }
        read()
    })
}

fn send_url(input: &mut impl Write, url: &str) -> std::io::Result<()> {
    let line = Zeroizing::new(format!("{url}\n"));
    input.write_all(line.as_bytes())?;
    input.flush()
}

/// Only the copy installed beside this app is ever started.
fn installed_viewer(app: &Path) -> Result<PathBuf, String> {
    let program = app.with_file_name(PROGRAM);
    if program.is_file() {
        Ok(program)
    } else {
        Err("Syndocal 3D is not installed beside Syndocal.".to_string())
    }
}

fn free_port() -> Result<u16, String> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .map_err(|error| format!("No local port is free for the 3D view: {error}"))
}

fn pairing_pin() -> Result<Zeroizing<String>, String> {
    let mut random = [0u8; 8];
    getrandom::getrandom(&mut random).map_err(|error| error.to_string())?;
    Ok(Zeroizing::new(format!(
        "{:06}",
        u64::from_le_bytes(random) % 1_000_000
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::Read,
        net::{SocketAddr, TcpStream},
    };

    #[test]
    fn a_busy_engine_is_read_again_but_never_waited_on_forever() {
        let reads = std::cell::Cell::new(0);
        let busy_until = |ready: usize| {
            reads.set(0);
            patient_snapshot(|| {
                reads.set(reads.get() + 1);
                (reads.get() >= ready).then(EngineSnapshot::default)
            })
        };
        assert!(busy_until(3).is_some());
        assert_eq!(reads.get(), 3);
        assert!(busy_until(usize::MAX).is_none());
        assert_eq!(reads.get(), SNAPSHOT_ATTEMPTS);
    }

    #[test]
    fn the_feed_answers_on_this_machine_only_with_the_link_the_viewer_accepts() {
        let feed = ShowFeed::start(|| Some(EngineSnapshot::default())).expect("start the feed");
        let (host, pin) = feed
            .url
            .strip_prefix("http://localhost:")
            .and_then(|rest| rest.split_once("/remote?token="))
            .expect("the link has the Web Remote shape");
        assert!(pin.len() == 6 && pin.bytes().all(|byte| byte.is_ascii_digit()));
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, host.parse().expect("port")));
        let ask = |token: &str| {
            let mut stream = TcpStream::connect(address).expect("connect");
            write!(
                stream,
                "GET /ws?token={token} HTTP/1.1\r\nHost: {address}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n"
            )
            .expect("ask");
            let mut status = [0u8; 12];
            stream.read_exact(&mut status).expect("reply");
            String::from_utf8_lossy(&status).into_owned()
        };
        assert_eq!(ask(pin), "HTTP/1.1 101");
        let wrong = if pin == "000000" { "000001" } else { "000000" };
        assert_ne!(ask(wrong), "HTTP/1.1 101");
    }

    #[test]
    fn a_missing_viewer_is_reported_instead_of_searched_for() {
        let error = installed_viewer(Path::new("no-such-folder/syndocal.exe")).unwrap_err();
        assert_eq!(error, "Syndocal 3D is not installed beside Syndocal.");
    }
}
