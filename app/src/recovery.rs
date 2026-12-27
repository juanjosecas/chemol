//! Periodic copy of unsaved work, offered back after an unexpected exit.
//!
//! Each running instance holds a lock on its own file. The system releases the lock when the
//! process ends for any reason, so an unlocked copy belongs to an instance that did not close.

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::model::Document;
use crate::storage::write_atomic;

const INTERVAL: Duration = Duration::from_secs(20);

#[derive(Serialize, Deserialize)]
pub struct Snapshot {
    /// File the document was opened from or saved to.
    pub path: Option<PathBuf>,
    pub document: Document,
}

pub struct Recovery {
    lock: PathBuf,
    data: PathBuf,
    // Held for as long as this instance runs
    _guard: File,
    last_check: Instant,
    last_written: Option<Vec<u8>>,
}

impl Recovery {
    pub fn start(dir: &Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        remove_old_locks(dir);
        let mut n = 0;
        loop {
            let name = format!("{}-{n}", std::process::id());
            let lock = dir.join(format!("{name}.lock"));
            let data = dir.join(format!("{name}.json"));
            let guard = OpenOptions::new().create(true).truncate(false).write(true).open(&lock)?;
            // A leftover copy with this name is someone's unsaved work
            if guard.try_lock().is_ok() && !data.exists() {
                return Ok(Self { lock, data, _guard: guard, last_check: Instant::now(), last_written: None });
            }
            n += 1;
        }
    }

    /// Store unsaved work when enough time has passed, and drop the copy once it is saved.
    pub fn update(&mut self, dirty: bool, path: Option<&PathBuf>, document: &Document) -> Result<(), String> {
        if !dirty {
            self.clear();
            return Ok(());
        }
        if self.last_check.elapsed() < INTERVAL {
            return Ok(());
        }
        self.last_check = Instant::now();
        self.store(path, document)
    }

    pub fn store(&mut self, path: Option<&PathBuf>, document: &Document) -> Result<(), String> {
        let snapshot = Snapshot { path: path.cloned(), document: document.clone() };
        let bytes = serde_json::to_vec(&snapshot).map_err(|e| e.to_string())?;
        if self.last_written.as_ref() != Some(&bytes) {
            write_atomic(&self.data, &bytes).map_err(|e| e.to_string())?;
            self.last_written = Some(bytes);
        }
        Ok(())
    }

    fn clear(&mut self) {
        if self.last_written.take().is_some() {
            let _ = std::fs::remove_file(&self.data);
        }
    }

    /// Time until the next copy is due.
    pub fn next_check(&self) -> Duration {
        INTERVAL.saturating_sub(self.last_check.elapsed())
    }

    /// Normal exit: nothing is left behind.
    pub fn finish(mut self) {
        self.clear();
        let lock = std::mem::take(&mut self.lock);
        // Some systems do not delete a file that is still open
        drop(self);
        let _ = std::fs::remove_file(lock);
    }
}

/// Delete locks left by ended instances that had no unsaved work. Recent ones stay, because
/// another instance may be starting.
fn remove_old_locks(dir: &Path) {
    for path in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()) {
        let old = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .is_ok_and(|t| t.elapsed().is_ok_and(|age| age > Duration::from_secs(86_400)));
        let unused = path.extension().is_some_and(|e| e == "lock") && !path.with_extension("json").exists();
        if old && unused && File::open(&path).is_ok_and(|f| f.try_lock().is_ok()) {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Copies left by instances that are no longer running, newest first.
pub fn leftovers(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .filter(|p| match File::open(p.with_extension("lock")) {
            Ok(lock) => lock.try_lock().is_ok(),
            Err(_) => true,
        })
        .collect();
    found.sort_by_key(|p| std::cmp::Reverse(std::fs::metadata(p).and_then(|m| m.modified()).ok()));
    found
}

pub fn load(copy: &Path) -> Result<Snapshot, String> {
    let bytes = std::fs::read(copy).map_err(|e| e.to_string())?;
    let snapshot: Snapshot = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if snapshot.document.pages.is_empty() {
        return Err("The copy has no pages.".into());
    }
    Ok(snapshot)
}

pub fn discard(copy: &Path) {
    let _ = std::fs::remove_file(copy);
    let _ = std::fs::remove_file(copy.with_extension("lock"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_copies_of_ended_instances_are_offered() {
        let dir = std::env::temp_dir().join(format!("chemol-test-{}-recovery", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut running = Recovery::start(&dir).unwrap();
        let mut document = Document::new();
        document.page_mut().add_atom("N", 1.0, 2.0);
        let path = PathBuf::from("/tmp/example.chemol.json");
        running.store(Some(&path), &document).unwrap();
        assert!(leftovers(&dir).is_empty());

        // Dropping without finish() is what a crash looks like
        drop(running);
        let copies = leftovers(&dir);
        assert_eq!(copies.len(), 1);
        let snapshot = load(&copies[0]).unwrap();
        assert_eq!(snapshot.path, Some(path));
        assert_eq!(snapshot.document.page().atoms[0].element, "N");

        // A new instance must not reuse the name of the leftover copy
        let mut next = Recovery::start(&dir).unwrap();
        next.store(None, &document).unwrap();
        assert_eq!(leftovers(&dir), copies);
        discard(&copies[0]);
        next.finish();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        std::fs::remove_dir(&dir).unwrap();
    }
}
