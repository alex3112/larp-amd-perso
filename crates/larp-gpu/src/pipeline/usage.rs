//! Small persistent first-use profile. It is intentionally not a cache of
//! PSOs or translated code: the existing content-keyed blob cache validates
//! the real host description and driver on every actual PSO creation.
//! The profile is only a prediction of which live recipes to warm.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

const FILE: &str = "used-pipelines-v1.txt";
const MAX_HISTORY: usize = 8192;
const DEFAULT_LIMIT: usize = 512;
const MAX_LIMIT: usize = 2048;

fn valid(key: &str) -> bool {
    key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn merge(current: &[String], previous: &[String], max: usize) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for key in current.iter().chain(previous) {
        if result.len() >= max {
            break;
        }
        if valid(key) && seen.insert(key.as_str()) {
            result.push(key.clone());
        }
    }
    result
}

fn history() -> &'static Vec<String> {
    static HISTORY: OnceLock<Vec<String>> = OnceLock::new();
    HISTORY.get_or_init(|| {
        let lines = super::blobs::dir()
            .and_then(|dir| std::fs::read_to_string(dir.join(FILE)).ok())
            .unwrap_or_default();
        let mut seen = HashSet::new();
        lines.lines().filter(|key| valid(key) && seen.insert(*key))
            .take(MAX_HISTORY).map(str::to_owned).collect()
    })
}

fn limit() -> usize {
    static LIMIT: OnceLock<usize> = OnceLock::new();
    *LIMIT.get_or_init(|| std::env::var("LARP_PIPELINE_PRELOAD_LIMIT").ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .unwrap_or(DEFAULT_LIMIT).min(MAX_LIMIT))
}

// A verified executable may supply a small seed measured in earlier
// real gameplay. It is not mixed into this user's actual usage history.
static SEED: OnceLock<&'static str> = OnceLock::new();

pub(crate) fn seed(keys: &'static str) {
    let _ = SEED.set(keys);
}

fn selection() -> &'static HashSet<&'static str> {
    static SELECTED: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SELECTED.get_or_init(|| {
        if history().is_empty() {
            SEED.get().copied().unwrap_or_default().lines()
                .filter(|key| valid(key)).take(limit()).collect()
        } else {
            history().iter().take(limit()).map(String::as_str).collect()
        }
    })
}

pub(crate) fn selected(key: &str) -> bool {
    selection().contains(key)
}

pub(crate) fn announce() {
    tracing::info!(previous_used = history().len(), seed = history().is_empty() && SEED.get().is_some(),
        selected = selection().len(), limit = limit(),
        "pipelines: adaptive startup, no full catalogue replay");
}

#[derive(Default)]
struct Current {
    order: Vec<String>,
    seen: HashSet<String>,
    saved: usize,
}

static CURRENT: Mutex<Option<Current>> = Mutex::new(None);
// Serialize periodic and shutdown writes. Never hold CURRENT across disk I/O.
static WRITING: Mutex<()> = Mutex::new(());

/// Called only on the first actual draw/dispatch of a shared recipe.
pub(crate) fn note(key: &str) {
    if super::blobs::dir().is_none() || !valid(key) {
        return;
    }
    let mut current = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
    let current = current.get_or_insert_with(Current::default);
    if current.order.len() < MAX_HISTORY && current.seen.insert(key.to_owned()) {
        current.order.push(key.to_owned());
    }
}

pub(crate) fn waiting() -> bool {
    CURRENT.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
        .is_some_and(|c| c.saved < c.order.len())
}

/// Latest actual first-use order leads; older sessions fill remaining
/// slots. A partial write cannot replace a complete profile. A failed
/// save leaves the previous profile and the dirty state intact.
pub(crate) fn save() {
    let Some(dir) = super::blobs::dir() else { return };
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let current = {
        let current = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
        let Some(current) = current.as_ref().filter(|c| c.saved < c.order.len()) else { return };
        current.order.clone()
    };
    let merged = merge(&current, history(), MAX_HISTORY);
    let path = dir.join(FILE);
    let tmp = dir.join(format!("{}.{}.tmp", FILE, std::process::id()));
    let result = (|| -> std::io::Result<()> {
        use std::io::Write;
        std::fs::create_dir_all(dir)?;
        let mut file = std::fs::File::create(&tmp)?;
        for key in &merged {
            writeln!(file, "{key}")?;
        }
        file.sync_data()?;
        drop(file);
        std::fs::rename(&tmp, &path)
    })();
    match result {
        Ok(()) => {
            if let Some(state) = CURRENT.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                state.saved = current.len();
            }
            tracing::debug!(used_this_run = current.len(), remembered = merged.len(),
                "pipelines: saved actual first-use profile");
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            tracing::warn!(error = %e, "pipelines: could not save first-use profile");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_prefers_real_recent_order_and_is_bounded() {
        let a = "a".repeat(32);
        let b = "b".repeat(32);
        let c = "c".repeat(32);
        let prior = vec![a.clone(), b.clone()];
        let current = vec![c.clone(), b.clone(), "torn".into(), c.clone()];
        assert_eq!(merge(&current, &prior, 3), vec![c.clone(), b.clone(), a]);
        assert_eq!(merge(&current, &prior, 2), vec![c, b]);
        assert!(merge(&current, &prior, 0).is_empty());
    }
}
