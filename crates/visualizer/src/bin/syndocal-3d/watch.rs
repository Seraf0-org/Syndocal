//! Follow the path selected by the user, including editors that replace the
//! file on save. Only the worker touches the filesystem after initial open.
use crate::show::Show;
use std::{
    fs::{self, File},
    hash::{DefaultHasher, Hasher},
    io::Read,
    path::Path,
    sync::{mpsc, Arc, Mutex},
    thread,
    time::{Duration, Instant, SystemTime},
};

const POLL: Duration = Duration::from_millis(120);
const VERIFY: Duration = Duration::from_secs(2);
const ERROR_GRACE: Duration = Duration::from_millis(500);

type Stamp = Result<(u64, Option<SystemTime>), String>;
type Update = Result<Show, String>;

fn stamp(path: &Path) -> Stamp {
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("Expected a regular .sdc file".into());
    }
    if meta.len() > crate::LIMIT {
        return Err("Show exceeds the 64 MiB project limit".into());
    }
    Ok((meta.len(), meta.modified().ok()))
}

// A change detector, not a file identity or integrity check. Bound the read
// even if a concurrent writer continues appending to the same file.
fn fingerprint(path: &Path, state: &Stamp) -> Result<u64, String> {
    let &(mut left, _) = state.as_ref().map_err(Clone::clone)?;
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut hash = DefaultHasher::new();
    let mut buf = [0; 32 * 1024];
    while left > 0 {
        let n = left.min(buf.len() as u64) as usize;
        file.read_exact(&mut buf[..n]).map_err(|e| e.to_string())?;
        hash.write(&buf[..n]);
        left -= n as u64;
    }
    Ok(hash.finish())
}

pub struct Watch {
    latest: Arc<Mutex<Option<Update>>>,
    // Dropping the sole sender interrupts every timed wait. Never block the
    // render thread joining a worker that might be reading a network drive.
    _stop: mpsc::Sender<()>,
}

impl Watch {
    pub fn start(path: &Path) -> Result<Self, String> {
        let path = std::path::absolute(path).map_err(|e| e.to_string())?;
        let mut seen = stamp(&path);
        let mut accepted = fingerprint(&path, &seen)?;
        let (stop, rx) = mpsc::channel();
        let latest = Arc::new(Mutex::new(None));
        let slot = Arc::clone(&latest);
        thread::Builder::new()
            .name("sdc-watch".into())
            .spawn(move || {
                let wait = |duration| {
                    matches!(
                        rx.recv_timeout(duration),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    )
                };
                let mut dirty = false;
                let mut warned = false;
                let mut checked = Instant::now();
                while wait(POLL) {
                    let now = stamp(&path);
                    if now != seen {
                        seen = now;
                        dirty = true;
                        continue;
                    }
                    // Fall back to content comparisons for same-length edits
                    // on volumes with coarse or preserved timestamps.
                    if !dirty && checked.elapsed() < VERIFY {
                        continue;
                    }
                    dirty = false;
                    checked = Instant::now();
                    let hash = fingerprint(&path, &seen);
                    if hash == Ok(accepted) && !warned {
                        continue;
                    }
                    if !wait(POLL) {
                        break;
                    }
                    if stamp(&path) != seen {
                        dirty = true;
                        continue;
                    }
                    let update = match &hash {
                        Ok(_) => crate::read_show(&path).map_err(|e| e.to_string()),
                        Err(e) => Err(e.clone()),
                    };
                    if update.is_err() {
                        if warned {
                            continue;
                        }
                        if !wait(ERROR_GRACE) {
                            break;
                        }
                    }
                    // Discard a parse overtaken by another save, including
                    // transient sharing violations and partial JSON writes.
                    if stamp(&path) != seen || fingerprint(&path, &seen) != hash {
                        dirty = true;
                        continue;
                    }
                    warned = update.is_err();
                    if let (Ok(_), Ok(value)) = (&update, hash) {
                        accepted = value;
                    }
                    let previous = slot.lock().unwrap().replace(update);
                    drop(previous);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            latest,
            _stop: stop,
        })
    }

    pub fn poll(&self) -> Option<Update> {
        self.latest.try_lock().ok()?.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::Write,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    struct Sample(PathBuf);

    fn contents(universe: u16) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "app": "Syndocal", "version": 2,
            "snapshot": {
                "fixtures": [], "cues": [], "video": {"outputs": []},
                "output": {"universe": universe}
            }
        }))
        .unwrap()
    }

    impl Sample {
        fn new(universe: u16) -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "syndocal-watch-{}-{}-{}.sdc",
                std::process::id(),
                SystemTime::now()
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let mut file = File::create_new(&path).unwrap();
            let sample = Self(path);
            file.write_all(&contents(universe)).unwrap();
            sample
        }
    }

    impl Drop for Sample {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    fn next(watch: &Watch) -> Update {
        let start = Instant::now();
        loop {
            if let Some(update) = watch.poll() {
                return update;
            }
            assert!(start.elapsed() < Duration::from_secs(8), "no save received");
            thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn atomic_replace_with_same_size_and_timestamp() {
        let source = Sample::new(1);
        let replacement = Sample::new(2);
        let modified = fs::metadata(&source.0).unwrap().modified().unwrap();
        let watch = Watch::start(&source.0).unwrap();
        File::options()
            .write(true)
            .open(&replacement.0)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        fs::rename(&replacement.0, &source.0).unwrap();
        assert_eq!(next(&watch).unwrap().patch.primary_dmx_universe, 2);
        fs::write(&source.0, contents(2)).unwrap();
        thread::sleep(POLL * 5);
        assert!(watch.poll().is_none());
    }

    #[test]
    fn broken_save_reports_once_and_recovers_even_to_original_bytes() {
        let source = Sample::new(1);
        let watch = Watch::start(&source.0).unwrap();
        fs::write(&source.0, b"{").unwrap();
        assert!(next(&watch).is_err());
        thread::sleep(VERIFY + POLL * 2);
        assert!(watch.poll().is_none());
        fs::write(&source.0, contents(1)).unwrap();
        assert_eq!(next(&watch).unwrap().patch.primary_dmx_universe, 1);
    }
}
