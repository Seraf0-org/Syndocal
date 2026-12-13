use io::artnet::parse_art_dmx_packet;
use protocol::DmxUniversePreview;
use std::{
    collections::BTreeMap,
    net::{SocketAddrV4, UdpSocket},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use visualizer::VisualizerSnapshot;

const STALE: Duration = Duration::from_secs(3);
type Frames = BTreeMap<u16, (Option<Instant>, Vec<u8>)>;

pub struct Receiver(Arc<Mutex<Frames>>);

impl Receiver {
    // Drain independently of rendering. Keep only the latest packet per patched
    // universe while minimized. Never replay saved levels on loss.
    pub fn start(addr: SocketAddrV4, patch: &VisualizerSnapshot) -> Result<Self, String> {
        if patch.fixtures.is_empty() {
            return Err("No fixtures in this patch".into());
        }
        let socket = UdpSocket::bind(addr).map_err(|e| format!("Art-Net {addr} · {e}"))?;
        socket
            .set_read_timeout(Some(Duration::from_millis(100)))
            .map_err(|e| e.to_string())?;
        let frames: Frames = patch
            .fixtures
            .iter()
            .map(|f| (f.universe, (None, vec![0; 512])))
            .collect();
        let receiver = Self(Arc::new(Mutex::new(frames)));
        let state = Arc::downgrade(&receiver.0);
        std::thread::spawn(move || {
            let mut buf = [0; 2048];
            while state.strong_count() != 0 {
                match socket.recv_from(&mut buf) {
                    Ok((n, _)) => {
                        let Some(packet) = parse_art_dmx_packet(&buf[..n]) else {
                            continue;
                        };
                        let Some(shared) = state.upgrade() else { break };
                        let mut frames = shared.lock().unwrap();
                        if let Some((stamp, values)) = frames.get_mut(&packet.universe) {
                            *stamp = Some(Instant::now());
                            values[..packet.data.len()].copy_from_slice(packet.data);
                            values[packet.data.len()..].fill(0);
                        }
                    }
                    Err(e)
                        if matches!(
                            e.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                        ) => {}
                    Err(_) => break,
                }
            }
        });
        Ok(receiver)
    }

    // Repatch without cycling the socket. Never replay a removed universe.
    pub fn repatch(&self, patch: &VisualizerSnapshot) {
        let universes: std::collections::BTreeSet<_> =
            patch.fixtures.iter().map(|f| f.universe).collect();
        let mut frames = self.0.lock().unwrap();
        frames.retain(|u, _| universes.contains(u));
        for u in universes {
            frames.entry(u).or_insert_with(|| (None, vec![0; 512]));
        }
    }

    pub fn apply(&self, patch: &mut VisualizerSnapshot) -> usize {
        let mut count = 0;
        patch.dmx_previews = self
            .0
            .lock()
            .unwrap()
            .iter()
            .map(|(&universe, (stamp, values))| {
                let active = stamp.is_some_and(|t| t.elapsed() < STALE);
                count += usize::from(active);
                DmxUniversePreview {
                    universe,
                    values: if active { values.clone() } else { vec![0; 512] },
                }
            })
            .collect();
        count
    }
}
