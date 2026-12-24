//! Skips rebuilding the canonical project hash while the project is unchanged.
//!
//! The canonical hash needs the whole project as a sorted JSON tree, which is
//! the slow part of every authority check on a large show. The typed project
//! writes the same bytes for the same content, so a SHA-256 of those bytes
//! names one already computed canonical hash. The check itself is unchanged:
//! the whole project is still read and digested every time.
use super::{ProjectControlMappings, ProjectFile};
use sha2::{Digest, Sha256};
use std::{
    collections::VecDeque,
    io::{BufWriter, Write},
    sync::Mutex,
};

/// Before, after and a few candidates; each entry is only two short digests.
const CAPACITY: usize = 16;

type Image = [u8; 32];

struct Digester(Sha256);

impl Write for Digester {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn image(project: &ProjectFile, mappings: &ProjectControlMappings) -> Option<Image> {
    let mut writer = BufWriter::with_capacity(1 << 16, Digester(Sha256::new()));
    serde_json::to_writer(&mut writer, &(project, mappings)).ok()?;
    Some(writer.into_inner().ok()?.0.finalize().into())
}

#[derive(Default)]
pub(super) struct ProjectCheckpointHashCache(Mutex<VecDeque<(Image, String)>>);

impl ProjectCheckpointHashCache {
    pub(super) const fn new() -> Self {
        Self(Mutex::new(VecDeque::new()))
    }

    /// `project` must already be validated: a known image is not proof of that.
    pub(super) fn get_or_compute(
        &self,
        project: &ProjectFile,
        mappings: &ProjectControlMappings,
        compute: impl FnOnce() -> Result<String, String>,
    ) -> Result<String, String> {
        let Some(image) = image(project, mappings) else {
            return compute();
        };
        if let Ok(mut known) = self.0.lock() {
            if let Some(index) = known.iter().position(|(key, _)| *key == image) {
                let entry = known.remove(index).expect("the index was just found");
                let hash = entry.1.clone();
                known.push_front(entry);
                return Ok(hash);
            }
        }
        // Computed without the lock, so other checks are not held up.
        let hash = compute()?;
        if let Ok(mut known) = self.0.lock() {
            known.push_front((image, hash.clone()));
            known.truncate(CAPACITY);
        }
        Ok(hash)
    }
}

#[cfg(test)]
#[path = "project_checkpoint_hash_cache_tests.rs"]
mod tests;
