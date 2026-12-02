use crate::text;
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    context: String,
    raw: String,
    candidate: String,
    count: f64,
    updated: f64,
}
#[derive(Serialize, Deserialize)]
struct Document {
    version: u32,
    entries: Vec<Entry>,
}
pub(crate) struct History {
    path: PathBuf,
    entries: Vec<Entry>,
}
fn now() -> Result<f64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs_f64())
}
fn validate(context: &str, raw: &str, candidate: &str) -> Result<()> {
    text::supported(context)?;
    text::supported(raw)?;
    text::supported(candidate)?;
    ensure!(
        context.chars().count() <= 4096
            && raw.chars().count() <= 192
            && candidate.chars().count() <= 384,
        "selection is too long"
    );
    ensure!(
        !text::key(raw, true).is_empty()
            && !text::words(candidate).is_empty()
            && candidate.chars().all(|c| c as u32 >= 32),
        "selection must contain visible text"
    );
    ensure!(
        text::key(&text::strip(raw), true) == text::key(&text::strip(candidate), true),
        "selected candidate does not match raw keys"
    );
    Ok(())
}
fn count(e: &Entry, t: f64) -> f64 {
    e.count * 2_f64.powf(-((t - e.updated).max(0.0)) / (30.0 * 86400.0))
}
impl History {
    pub fn load(path: PathBuf) -> Result<Self> {
        let doc = fs::read_to_string(&path)
            .ok()
            .and_then(|body| serde_json::from_str::<Document>(&body).ok());
        let Some(doc) = doc else {
            return Ok(Self {
                path,
                entries: Vec::new(),
            });
        };
        // A valid Python history can contain text unsupported by this backend.
        // Transfer ownership to Python instead of resetting and overwriting it.
        for e in doc
            .entries
            .iter()
            .skip(doc.entries.len().saturating_sub(5000))
        {
            text::supported(&e.context)?;
            text::supported(&e.raw)?;
            text::supported(&e.candidate)?;
        }
        let entries = (|| -> Result<Vec<Entry>> {
            let mut out: Vec<Entry> = Vec::new();
            let start = doc.entries.len().saturating_sub(5000);
            for mut e in doc.entries.into_iter().skip(start) {
                validate(&e.context, &e.raw, &e.candidate)?;
                if e.count <= 0.0 || !e.count.is_finite() || !e.updated.is_finite() {
                    continue;
                }
                e.context = text::key(&e.context, false);
                e.raw = text::key(&e.raw, true);
                e.candidate = text::key(&e.candidate, false);
                if let Some(old) = out.iter_mut().find(|old| {
                    old.context == e.context && old.raw == e.raw && old.candidate == e.candidate
                }) {
                    *old = e;
                } else {
                    out.push(e);
                }
            }
            Ok(out)
        })()
        .unwrap_or_default();
        Ok(Self { path, entries })
    }
    pub fn record(&mut self, context: &str, raw: &str, candidate: &str) -> Result<()> {
        validate(context, raw, candidate)?;
        let (context, raw, candidate) = (
            text::key(context, false),
            text::key(raw, true),
            text::key(candidate, false),
        );
        let t = now()?;
        let mut next = self.entries.clone();
        if let Some(e) = next
            .iter_mut()
            .find(|e| e.context == context && e.raw == raw && e.candidate == candidate)
        {
            e.count = (count(e, t) + 1.0).min(1e6);
            e.updated = t;
        } else {
            next.push(Entry {
                context,
                raw,
                candidate,
                count: 1.0,
                updated: t,
            });
        }
        if next.len() > 5000 {
            let oldest = next
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.updated.total_cmp(&b.1.updated))
                .map(|(i, _)| i)
                .unwrap();
            next.remove(oldest);
        }
        let parent = self
            .path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| std::path::Path::new("."));
        fs::create_dir_all(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer(
            file.as_file_mut(),
            &Document {
                version: 1,
                entries: next.clone(),
            },
        )?;
        file.flush()?;
        file.as_file().sync_all()?;
        file.persist(&self.path)
            .map_err(|e| e.error)
            .context("save local selection history")?;
        self.entries = next;
        Ok(())
    }
    pub fn bonuses(&self, context: &str, raw: &str, candidates: &[String]) -> Result<Vec<f64>> {
        let (context, raw) = (text::key(context, false), text::key(raw, true));
        let t = now()?;
        let mut totals = std::collections::HashMap::<&str, f64>::new();
        for e in &self.entries {
            if e.raw == raw {
                *totals.entry(&e.candidate).or_default() +=
                    count(e, t) * if e.context == context { 1.0 } else { 0.05 };
            }
        }
        Ok(candidates
            .iter()
            .map(|c| {
                3.0 * totals
                    .get(text::key(c, false).as_str())
                    .copied()
                    .unwrap_or(0.0)
                    .ln_1p()
            })
            .collect())
    }
}
