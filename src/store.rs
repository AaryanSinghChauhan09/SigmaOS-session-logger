//! Append-only JSONL event store with size-based rotation.

use crate::event::{EventFilter, LogEvent};
use crate::SessionLoggerError;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

/// Default rotation threshold: 10 MiB per file.
pub const DEFAULT_MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;
/// Default number of rotated files kept.
pub const DEFAULT_KEEP_FILES: usize = 5;

/// Filesystem-backed audit log.
pub struct EventStore {
    dir: PathBuf,
    max_file_bytes: u64,
    keep_files: usize,
    /// Active file name, e.g. `audit-2026-12-25.jsonl`.
    active_name: String,
}

impl EventStore {
    /// Open (creating if needed) a store rooted at `dir`.
    pub fn open(dir: impl Into<PathBuf>) -> Result<Self, SessionLoggerError> {
        Self::with_limits(dir, DEFAULT_MAX_FILE_BYTES, DEFAULT_KEEP_FILES)
    }

    /// Open with explicit rotation limits.
    pub fn with_limits(
        dir: impl Into<PathBuf>,
        max_file_bytes: u64,
        keep_files: usize,
    ) -> Result<Self, SessionLoggerError> {
        let dir = dir.into();
        fs::create_dir_all(&dir)?;
        Ok(Self {
            dir,
            max_file_bytes,
            keep_files: keep_files.max(1),
            active_name: format!("audit-{}.jsonl", chrono_like_date()),
        })
    }

    /// Directory containing log files.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Append one event as a JSON line; rotates first if needed.
    pub fn append(&mut self, event: &LogEvent) -> Result<(), SessionLoggerError> {
        self.rotate_if_needed()?;
        let path = self.active_path();
        let line = serde_json::to_string(event)?;
        let mut f = OpenOptions::new().create(true).append(true).open(&path)?;
        writeln!(f, "{line}")?;
        f.sync_data()?;
        Ok(())
    }

    /// Read all events from active + rotated files, oldest first,
    /// applying `filter`. Corrupt trailing lines (crash truncation) are skipped.
    pub fn query(&self, filter: &EventFilter) -> Result<Vec<LogEvent>, SessionLoggerError> {
        let mut files = self.all_files()?;
        files.sort();
        let mut out = Vec::new();
        for path in files {
            let f = match File::open(&path) {
                Ok(f) => f,
                Err(_) => continue,
            };
            for line in BufReader::new(f).lines() {
                let line = match line {
                    Ok(l) => l,
                    Err(_) => continue,
                };
                if line.trim().is_empty() {
                    continue;
                }
                if let Ok(ev) = serde_json::from_str::<LogEvent>(&line) {
                    if filter.matches(&ev) {
                        out.push(ev);
                    }
                }
            }
        }
        Ok(out)
    }

    /// List active and rotated file paths, newest active last.
    pub fn all_files(&self) -> Result<Vec<PathBuf>, SessionLoggerError> {
        let mut files: Vec<PathBuf> = fs::read_dir(&self.dir)?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.extension().and_then(|s| s.to_str()) == Some("jsonl")
                    && p.file_name()
                        .and_then(|s| s.to_str())
                        .map(|n| n.starts_with("audit-"))
                        .unwrap_or(false)
            })
            .collect();
        files.sort();
        Ok(files)
    }

    fn active_path(&self) -> PathBuf {
        self.dir.join(&self.active_name)
    }

    fn rotate_if_needed(&mut self) -> Result<(), SessionLoggerError> {
        let path = self.active_path();
        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        if size < self.max_file_bytes {
            return Ok(());
        }
        // keep_files counts the active file plus rotated files, so at most
        // keep_files - 1 rotated generations are retained.
        let rotated = self.keep_files.saturating_sub(1);
        if rotated == 0 {
            let _ = fs::remove_file(&path);
        } else {
            for i in (1..rotated).rev() {
                let dst = self.rotated_name(i);
                let src = self.rotated_name(i - 1);
                let _ = fs::rename(self.dir.join(src), self.dir.join(dst));
            }
            let _ = fs::rename(&path, self.dir.join(self.rotated_name(0)));
        }
        self.active_name = format!("audit-{}.jsonl", chrono_like_date());
        self.prune()?;
        Ok(())
    }

    /// Delete oldest files so at most `keep_files` remain (active included).
    fn prune(&self) -> Result<(), SessionLoggerError> {
        let mut files = self.all_files()?;
        if files.len() <= self.keep_files {
            return Ok(());
        }
        // Active file is the lexicographically greatest `audit-<date>.jsonl`
        // only if dates differ; sort by mtime instead for correctness.
        files.sort_by_key(|p| {
            fs::metadata(p)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH)
        });
        let excess = files.len() - self.keep_files;
        // Never delete the active file: it is recreated empty anyway, but be safe.
        let active = self.active_path();
        let mut removed = 0;
        for p in files {
            if removed >= excess {
                break;
            }
            if p != active {
                let _ = fs::remove_file(p);
                removed += 1;
            }
        }
        Ok(())
    }

    fn rotated_name(&self, idx: usize) -> String {
        format!("audit-{}.{}.jsonl", chrono_like_date(), idx)
    }
}

/// `YYYY-MM-DD` from the current date (no chrono dependency).
fn chrono_like_date() -> String {
    // Seconds since epoch -> civil date (Howard Hinnant's algorithm).
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_and_query_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = EventStore::open(dir.path()).unwrap();
        let ev = LogEvent {
            ts: 100,
            pid: 1,
            uid: 1000,
            user: Some("alice".into()),
            session_id: Some("s1".into()),
            ..LogEvent::new(crate::event::EventKind::Command, "ls -la")
        };
        store.append(&ev).unwrap();
        let got = store.query(&EventFilter::default()).unwrap();
        assert_eq!(got, vec![ev]);
    }

    #[test]
    fn skips_corrupt_lines() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = EventStore::open(dir.path()).unwrap();
        store
            .append(&LogEvent::new(crate::event::EventKind::Login, "ok"))
            .unwrap();
        // Simulate crash-truncated tail.
        let path = store.active_path();
        let mut f = OpenOptions::new().append(true).open(&path).unwrap();
        writeln!(f, "{{\"broken\":").unwrap();
        drop(f);
        let got = store.query(&EventFilter::default()).unwrap();
        assert_eq!(got.len(), 1);
    }

    #[test]
    fn rotates_when_full() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = EventStore::with_limits(dir.path(), 10, 3).unwrap();
        for i in 0..20 {
            store
                .append(&LogEvent::new(
                    crate::event::EventKind::Admin,
                    format!("event {i} with enough bytes to rotate"),
                ))
                .unwrap();
        }
        let files = store.all_files().unwrap();
        assert!(files.len() >= 2);
        assert!(files.len() <= 3);
    }
}
