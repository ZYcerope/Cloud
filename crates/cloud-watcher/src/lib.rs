//! Cross-platform filesystem event adapter.
//!
//! Native watcher events are hints, not the source of truth. Queue overflow,
//! ambiguous rename events and backend errors explicitly request reconciliation.

use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use notify::{
    Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher,
    event::{ModifyKind, RenameMode},
};
use thiserror::Error;
use tokio::{sync::mpsc, time::sleep};

const MAX_BATCH_CHANGES: usize = 2_048;
const DEFAULT_DEBOUNCE: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FsChange {
    Upsert { path: String },
    Remove { path: String },
    Rename { from: String, to: String },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangeBatch {
    pub changes: Vec<FsChange>,
    pub rescan_required: bool,
}

impl ChangeBatch {
    fn rescan() -> Self {
        Self {
            changes: Vec::new(),
            rescan_required: true,
        }
    }
}

#[derive(Debug, Error)]
pub enum WatchError {
    #[error("filesystem watcher capacity must be greater than zero")]
    InvalidCapacity,
    #[error("vault root could not be resolved: {0}")]
    Io(#[from] std::io::Error),
    #[error("filesystem watcher could not start: {0}")]
    Notify(#[from] notify::Error),
}

enum RawSignal {
    Change(FsChange),
    RescanRequired,
}

/// Owns the native watcher. Keep it alive for as long as the receiver is used.
pub struct VaultWatcher {
    _watcher: RecommendedWatcher,
}

pub struct WatchReceiver {
    receiver: mpsc::Receiver<RawSignal>,
    overflow: Arc<AtomicBool>,
    debounce: Duration,
}

impl VaultWatcher {
    pub fn watch(
        root: impl AsRef<Path>,
        capacity: usize,
    ) -> Result<(Self, WatchReceiver), WatchError> {
        if capacity == 0 {
            return Err(WatchError::InvalidCapacity);
        }

        fs::create_dir_all(root.as_ref())?;
        let root = fs::canonicalize(root.as_ref())?;
        let (sender, receiver) = mpsc::channel(capacity);
        let overflow = Arc::new(AtomicBool::new(false));
        let callback_overflow = Arc::clone(&overflow);
        let callback_root = root.clone();

        let mut watcher = RecommendedWatcher::new(
            move |result: notify::Result<Event>| {
                let signals = match result {
                    Ok(event) => normalize_event(&callback_root, event),
                    Err(_) => vec![RawSignal::RescanRequired],
                };

                for signal in signals {
                    if sender.try_send(signal).is_err() {
                        callback_overflow.store(true, Ordering::Release);
                        break;
                    }
                }
            },
            Config::default(),
        )?;

        watcher.watch(&root, RecursiveMode::Recursive)?;

        Ok((
            Self { _watcher: watcher },
            WatchReceiver {
                receiver,
                overflow,
                debounce: DEFAULT_DEBOUNCE,
            },
        ))
    }
}

impl WatchReceiver {
    /// Receives a debounced, coalesced batch. If native events overflow the
    /// bounded queue, the batch requests a full reconciliation instead.
    pub async fn recv_batch(&mut self) -> Option<ChangeBatch> {
        if self.overflow.swap(false, Ordering::AcqRel) {
            return Some(ChangeBatch::rescan());
        }

        let first = self.receiver.recv().await?;
        let mut raw = vec![first];
        let delay = sleep(self.debounce);
        tokio::pin!(delay);

        loop {
            tokio::select! {
                _ = &mut delay => break,
                next = self.receiver.recv() => match next {
                    Some(signal) => raw.push(signal),
                    None => break,
                },
            }
            if raw.len() >= MAX_BATCH_CHANGES {
                return Some(ChangeBatch::rescan());
            }
        }

        if self.overflow.swap(false, Ordering::AcqRel) {
            return Some(ChangeBatch::rescan());
        }

        let mut changes = Vec::new();
        let mut rescan_required = false;
        for signal in raw {
            match signal {
                RawSignal::Change(change) => changes.push(change),
                RawSignal::RescanRequired => rescan_required = true,
            }
        }

        if rescan_required || changes.len() > MAX_BATCH_CHANGES {
            return Some(ChangeBatch::rescan());
        }

        Some(ChangeBatch {
            changes: coalesce(changes),
            rescan_required: false,
        })
    }
}

fn normalize_event(root: &Path, event: Event) -> Vec<RawSignal> {
    let kind = event.kind;
    let paths = event.paths;

    match kind {
        EventKind::Access(_) => Vec::new(),
        EventKind::Modify(ModifyKind::Name(RenameMode::Both)) if paths.len() == 2 => {
            match (
                relative_path(root, &paths[0]),
                relative_path(root, &paths[1]),
            ) {
                (Some(from), Some(to)) => {
                    vec![RawSignal::Change(FsChange::Rename { from, to })]
                }
                _ => vec![RawSignal::RescanRequired],
            }
        }
        EventKind::Modify(ModifyKind::Name(_)) => vec![RawSignal::RescanRequired],
        EventKind::Create(_) | EventKind::Modify(_) => {
            changes_for_paths(root, paths, true)
        }
        EventKind::Remove(_) => changes_for_paths(root, paths, false),
        EventKind::Any | EventKind::Other => vec![RawSignal::RescanRequired],
    }
}

fn changes_for_paths(root: &Path, paths: Vec<PathBuf>, upsert: bool) -> Vec<RawSignal> {
    if paths.is_empty() || paths.len() > MAX_BATCH_CHANGES {
        return vec![RawSignal::RescanRequired];
    }

    let mut signals = Vec::with_capacity(paths.len());
    for path in paths {
        let Some(path) = relative_path(root, &path) else {
            signals.push(RawSignal::RescanRequired);
            continue;
        };
        let change = if upsert {
            FsChange::Upsert { path }
        } else {
            FsChange::Remove { path }
        };
        signals.push(RawSignal::Change(change));
    }
    signals
}

fn relative_path(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    if relative.as_os_str().is_empty()
        || relative
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return None;
    }

    let normalized = relative
        .components()
        .filter_map(|part| match part {
            Component::Normal(value) => Some(value.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/");

    if normalized.is_empty() || is_internal_path(&normalized) {
        return None;
    }
    Some(normalized)
}

fn is_internal_path(path: &str) -> bool {
    path.split('/').any(|part| part == ".cloud")
        || path.ends_with(".partial")
        || path.ends_with(".tmp")
}

fn coalesce(changes: Vec<FsChange>) -> Vec<FsChange> {
    let mut by_path = BTreeMap::<String, FsChange>::new();
    let mut renames = Vec::new();

    for change in changes {
        match change {
            FsChange::Upsert { path } => {
                by_path.insert(path.clone(), FsChange::Upsert { path });
            }
            FsChange::Remove { path } => {
                by_path.insert(path.clone(), FsChange::Remove { path });
            }
            rename @ FsChange::Rename { .. } => renames.push(rename),
        }
    }

    let mut result = by_path.into_values().collect::<Vec<_>>();
    result.extend(renames);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excludes_internal_paths_and_partial_writes() {
        assert!(is_internal_path(".cloud/cache/thumbnail.webp"));
        assert!(is_internal_path("folder/document.partial"));
        assert!(is_internal_path("folder/temp.tmp"));
        assert!(!is_internal_path("folder/document.pdf"));
    }

    #[test]
    fn paths_outside_the_vault_are_rejected() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let root = temporary.path().join("vault");
        let outside = temporary.path().join("outside.txt");
        std::fs::create_dir_all(&root).expect("create vault");
        std::fs::write(&outside, "outside").expect("write outside");
        assert!(relative_path(&root, &outside).is_none());
        assert!(relative_path(&root, &root).is_none());
        assert_eq!(
            relative_path(&root, &root.join("docs/plan.md")),
            Some("docs/plan.md".into())
        );
    }

    #[test]
    fn coalescing_keeps_the_last_state_for_a_path() {
        let result = coalesce(vec![
            FsChange::Upsert {
                path: "docs/plan.md".into(),
            },
            FsChange::Remove {
                path: "docs/plan.md".into(),
            },
            FsChange::Upsert {
                path: "docs/plan.md".into(),
            },
        ]);

        assert_eq!(
            result,
            vec![FsChange::Upsert {
                path: "docs/plan.md".into()
            }]
        );
    }
}
