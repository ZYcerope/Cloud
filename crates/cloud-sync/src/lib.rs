//! Bounded synchronization coordination, journal dispatch and retry policy.
//!
//! The local SQLite journal is the durable source of pending work. This crate
//! dispatches journal entries into a bounded in-memory queue; a remote transfer
//! worker is a separate component and must acknowledge or retry each sequence.

use std::time::Duration;

use cloud_catalog::{Catalog, JournalEntry, JournalOperation};
use thiserror::Error;
use tokio::sync::mpsc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncCommand {
    Upload {
        sequence: i64,
        operation_id: String,
        relative_path: String,
    },
    Remove {
        sequence: i64,
        operation_id: String,
        relative_path: String,
    },
    Rename {
        sequence: i64,
        operation_id: String,
        from: String,
        to: String,
    },
    Reconcile {
        sequence: i64,
        operation_id: String,
    },
    Download {
        sequence: i64,
        operation_id: String,
        object_id: String,
    },
}

#[derive(Debug, Clone)]
pub struct SyncQueue {
    sender: mpsc::Sender<SyncCommand>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidCapacity;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    pub initial_delay: Duration,
    pub maximum_delay: Duration,
    pub maximum_attempts: u32,
}

#[derive(Debug, Error)]
pub enum SchedulerError {
    #[error("the synchronization worker has closed its queue")]
    QueueClosed,
    #[error("the blocking database worker failed: {0}")]
    Worker(String),
    #[error("local change journal failed: {0}")]
    Catalog(String),
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            initial_delay: Duration::from_secs(1),
            maximum_delay: Duration::from_secs(15 * 60),
            maximum_attempts: 12,
        }
    }
}

impl RetryPolicy {
    /// Deterministic per-operation jitter avoids synchronized retry waves while
    /// keeping crash recovery and tests reproducible.
    pub fn delay_for(&self, operation_id: &str, attempt: u32) -> Option<Duration> {
        if attempt >= self.maximum_attempts {
            return None;
        }

        let initial_ms = self.initial_delay.as_millis().min(u64::MAX as u128) as u64;
        let maximum_ms = self.maximum_delay.as_millis().min(u64::MAX as u128) as u64;
        let multiplier = 1_u64.checked_shl(attempt.min(63)).unwrap_or(u64::MAX);
        let base = initial_ms.saturating_mul(multiplier).min(maximum_ms);

        if base == 0 {
            return Some(Duration::ZERO);
        }

        let mut input = Vec::with_capacity(operation_id.len() + 4);
        input.extend_from_slice(operation_id.as_bytes());
        input.extend_from_slice(&attempt.to_le_bytes());
        let digest = blake3::hash(&input);
        let random = u64::from_le_bytes(
            digest.as_bytes()[0..8]
                .try_into()
                .expect("BLAKE3 digest has at least eight bytes"),
        );
        let jitter_window = (base / 4).max(1);
        let jitter = random % jitter_window;
        Some(Duration::from_millis(base.saturating_sub(jitter)))
    }
}

impl SyncQueue {
    pub fn bounded(
        capacity: usize,
    ) -> Result<(Self, mpsc::Receiver<SyncCommand>), InvalidCapacity> {
        if capacity == 0 {
            return Err(InvalidCapacity);
        }

        let (sender, receiver) = mpsc::channel(capacity);
        Ok((Self { sender }, receiver))
    }

    /// Awaiting send applies backpressure when the queue reaches capacity.
    pub async fn submit(
        &self,
        command: SyncCommand,
    ) -> Result<(), mpsc::error::SendError<SyncCommand>> {
        self.sender.send(command).await
    }

    pub fn capacity(&self) -> usize {
        self.sender.max_capacity()
    }

    pub fn remaining_capacity(&self) -> usize {
        self.sender.capacity()
    }
}

/// Claims due journal rows before queuing them. If the worker is gone, the same
/// stable operation ID is returned to retry state instead of being lost.
pub async fn dispatch_due(
    catalog: &Catalog,
    queue: &SyncQueue,
    policy: RetryPolicy,
    now_ms: u64,
    limit: usize,
) -> Result<usize, SchedulerError> {
    let catalog_for_read = catalog.clone();
    let entries = tokio::task::spawn_blocking(move || {
        catalog_for_read.pending_changes(now_ms, limit.clamp(1, 1_000))
    })
    .await
    .map_err(|error| SchedulerError::Worker(error.to_string()))?
    .map_err(|error| SchedulerError::Catalog(error.to_string()))?;

    let mut dispatched = 0;
    for entry in entries {
        let sequence = entry.sequence;
        let operation_id = entry.operation_id.clone();
        let attempts = entry.attempts;
        let command = command_from_entry(entry)?;
        let catalog_for_claim = catalog.clone();
        let claimed = tokio::task::spawn_blocking(move || {
            catalog_for_claim.mark_processing(sequence)
        })
        .await
        .map_err(|error| SchedulerError::Worker(error.to_string()))?
        .map_err(|error| SchedulerError::Catalog(error.to_string()))?;

        if !claimed {
            continue;
        }
        if queue.submit(command).await.is_err() {
            let catalog_for_retry = catalog.clone();
            let delay = policy.delay_for(&operation_id, attempts);
            tokio::task::spawn_blocking(move || match delay {
                Some(delay) => catalog_for_retry
                    .mark_retry(
                        sequence,
                        now_ms,
                        delay.as_millis().min(u64::MAX as u128) as u64,
                        "sync worker unavailable",
                    )
                    .map(|_| ()),
                None => catalog_for_retry
                    .mark_failed(sequence, "retry budget exhausted")
                    .map(|_| ()),
            })
            .await
            .map_err(|error| SchedulerError::Worker(error.to_string()))?
            .map_err(|error| SchedulerError::Catalog(error.to_string()))?;
            return Err(SchedulerError::QueueClosed);
        }

        dispatched += 1;
    }

    Ok(dispatched)
}

fn command_from_entry(entry: JournalEntry) -> Result<SyncCommand, SchedulerError> {
    let sequence = entry.sequence;
    let operation_id = entry.operation_id;
    match entry.operation {
        JournalOperation::Upsert => Ok(SyncCommand::Upload {
            sequence,
            operation_id,
            relative_path: entry.source_path.ok_or_else(|| {
                SchedulerError::Catalog("upload journal entry has no source path".into())
            })?,
        }),
        JournalOperation::Remove => Ok(SyncCommand::Remove {
            sequence,
            operation_id,
            relative_path: entry.source_path.ok_or_else(|| {
                SchedulerError::Catalog("remove journal entry has no source path".into())
            })?,
        }),
        JournalOperation::Rename => Ok(SyncCommand::Rename {
            sequence,
            operation_id,
            from: entry.source_path.ok_or_else(|| {
                SchedulerError::Catalog("rename journal entry has no source path".into())
            })?,
            to: entry.target_path.ok_or_else(|| {
                SchedulerError::Catalog("rename journal entry has no target path".into())
            })?,
        }),
        JournalOperation::Rescan => Ok(SyncCommand::Reconcile {
            sequence,
            operation_id,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cloud_catalog::{JournalOperation, JournalStatus};
    use tempfile::tempdir;

    #[tokio::test]
    async fn bounded_queue_delivers_commands_and_reports_capacity() {
        let (queue, mut receiver) = SyncQueue::bounded(1).expect("capacity is valid");
        assert_eq!(queue.capacity(), 1);
        assert_eq!(queue.remaining_capacity(), 1);
        queue
            .submit(SyncCommand::Upload {
                sequence: 1,
                operation_id: "operation-1".into(),
                relative_path: "docs/plan.md".into(),
            })
            .await
            .expect("receiver is alive");

        assert!(matches!(
            receiver.recv().await,
            Some(SyncCommand::Upload { sequence: 1, .. })
        ));
    }

    #[test]
    fn rejects_zero_capacity() {
        assert!(SyncQueue::bounded(0).is_err());
    }

    #[test]
    fn retry_delay_is_capped_deterministic_and_exhaustible() {
        let policy = RetryPolicy::default();
        let first = policy.delay_for("operation-a", 0).expect("retry allowed");
        let repeated = policy.delay_for("operation-a", 0).expect("retry allowed");
        assert_eq!(first, repeated);

        let high = policy
            .delay_for("operation-b", 10)
            .expect("retry allowed before budget");
        assert!(high <= policy.maximum_delay);
        assert!(policy.delay_for("operation-a", 12).is_none());
    }

    #[tokio::test]
    async fn scheduler_claims_and_dispatches_due_journal_entries() {
        let directory = tempdir().expect("temp dir");
        let catalog =
            Catalog::open(directory.path().join("catalog.sqlite3")).expect("catalog opens");
        catalog
            .append_change(
                JournalOperation::Upsert,
                Some("notes/design.md"),
                None,
                100,
            )
            .expect("append journal");
        let (queue, mut receiver) = SyncQueue::bounded(4).expect("queue");

        assert_eq!(
            dispatch_due(&catalog, &queue, RetryPolicy::default(), 100, 10)
                .await
                .expect("dispatch"),
            1
        );
        let command = receiver.recv().await.expect("command queued");
        let sequence = match command {
            SyncCommand::Upload {
                sequence,
                operation_id,
                relative_path,
            } => {
                assert_eq!(relative_path, "notes/design.md");
                assert!(!operation_id.is_empty());
                sequence
            }
            other => panic!("unexpected command: {other:?}"),
        };

        let pending = catalog.pending_changes(100, 10).expect("pending");
        assert!(pending.is_empty());
        assert!(!catalog.mark_processing(sequence).expect("already claimed"));
    }

    #[tokio::test]
    async fn closed_worker_returns_claimed_operation_to_retry_state() {
        let directory = tempdir().expect("temp dir");
        let catalog =
            Catalog::open(directory.path().join("catalog.sqlite3")).expect("catalog opens");
        catalog
            .append_change(JournalOperation::Rescan, None, None, 100)
            .expect("append journal");
        let (queue, receiver) = SyncQueue::bounded(1).expect("queue");
        drop(receiver);

        assert!(matches!(
            dispatch_due(&catalog, &queue, RetryPolicy::default(), 100, 10).await,
            Err(SchedulerError::QueueClosed)
        ));
        let pending = catalog.pending_changes(u64::MAX, 10).expect("retry due");
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].status, JournalStatus::Retry);
        assert_eq!(pending[0].attempts, 1);
    }
}
