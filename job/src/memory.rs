//! What is kept between runs, in `state.json`: the heartbeat, and a little about each job.

use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Known {
    pub first_seen: i64,
    /// the start of a span that is activated and not deactivated
    pub active: Option<i64>,
    /// the query as it last read, which tells an edit
    pub expression: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    pub heartbeat: Option<i64>,
    /// by the job's name in lower case
    pub jobs: BTreeMap<String, Known>,
}

impl Memory {
    pub fn load(path: &Path) -> Result<Memory, String> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Memory::default()),
            Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
        };
        let value: Value = serde_json::from_str(&text).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let mut memory = Memory { heartbeat: value["heartbeat"].as_i64(), jobs: BTreeMap::new() };
        for (name, job) in value["jobs"].as_object().cloned().unwrap_or_default() {
            memory.jobs.insert(
                name,
                Known {
                    first_seen: job["firstSeen"].as_i64().unwrap_or(0),
                    active: job["active"].as_i64(),
                    expression: job["expression"].as_str().unwrap_or("").to_string(),
                },
            );
        }
        Ok(memory)
    }

    /// replaces the file in one step, so a crash leaves the old one or the new one
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let jobs: Map<String, Value> = self
            .jobs
            .iter()
            .map(|(name, k)| (name.clone(), json!({"firstSeen": k.first_seen, "active": k.active, "expression": k.expression})))
            .collect();
        let text = json!({"heartbeat": self.heartbeat, "jobs": jobs}).to_string();
        let fresh = path.with_extension("tmp");
        let write = || -> std::io::Result<()> {
            let mut file = std::fs::File::create(&fresh)?;
            std::io::Write::write_all(&mut file, text.as_bytes())?;
            file.sync_all()?;
            std::fs::rename(&fresh, path)
        };
        write().map_err(|e| format!("cannot write {}: {e}", path.display()))
    }
}
