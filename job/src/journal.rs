//! `tbjob.log`: every trigger and how its command ended.

use crate::record::Record;
use crate::scheduler::Key;
use crate::stretch::Stretch;
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};

/// entries older than this are dropped: 30 days
const KEEP: i64 = 30 * 86_400_000;

/// a run that never ended
#[derive(Debug, PartialEq, Eq)]
pub struct Unfinished {
    pub run: u64,
    pub job: String,
    pub spans: Vec<Stretch>,
}

pub struct Journal {
    path: PathBuf,
}

impl Journal {
    pub fn new(path: &Path) -> Journal {
        Journal { path: path.to_path_buf() }
    }

    /// added at the end and on the disk before this returns
    pub fn add(&self, records: &[Record]) -> Result<(), String> {
        if records.is_empty() {
            return Ok(());
        }
        let text: String = records.iter().map(|r| r.write() + "\n").collect();
        let write = || -> std::io::Result<()> {
            let mut file = std::fs::OpenOptions::new().append(true).create(true).open(&self.path)?;
            file.write_all(text.as_bytes())?;
            file.sync_data()
        };
        write().map_err(|e| format!("cannot write {}: {e}", self.path.display()))
    }

    /// drops old entries, and returns the triggers already dealt with and the runs that never ended
    pub fn open(&self, now: i64) -> Result<(HashSet<Key>, Vec<Unfinished>), String> {
        let text = match std::fs::read(&self.path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("cannot read {}: {e}", self.path.display())),
        };
        let records: Vec<Record> = text.lines().filter_map(Record::read).filter(|r| r.at >= now - KEEP).collect();
        let kept: String = records.iter().map(|r| r.write() + "\n").collect();
        if kept != text {
            let fresh = self.path.with_extension("tmp");
            std::fs::write(&fresh, kept)
                .and_then(|()| std::fs::rename(&fresh, &self.path))
                .map_err(|e| format!("cannot write {}: {e}", self.path.display()))?;
        }

        let mut seen = HashSet::new();
        let mut running: HashMap<u64, Unfinished> = HashMap::new();
        for record in records {
            if let (Some(hook), Some(time)) = (record.hook, record.time) {
                seen.insert((record.job.to_lowercase(), hook, time));
            }
            let Some(run) = record.run else { continue };
            match record.event.as_str() {
                "start" => {
                    running.insert(run, Unfinished { run, job: record.job, spans: record.spans });
                }
                // an interrupted run has not ended well: it stays
                "exit" | "failed" | "recovered" => {
                    running.remove(&run);
                }
                _ => {}
            }
        }
        let mut unfinished: Vec<Unfinished> = running.into_values().collect();
        unfinished.sort_by_key(|u| u.run);
        Ok((seen, unfinished))
    }
}
