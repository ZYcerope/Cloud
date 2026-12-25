//! Bounded command queue primitives. A transfer worker and remote transport are roadmap items.

use tokio::sync::mpsc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncCommand {
    Upload { relative_path: String },
    Download { object_id: String },
    Delete { object_id: String },
}

#[derive(Debug, Clone)]
pub struct SyncQueue {
    sender: mpsc::Sender<SyncCommand>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidCapacity;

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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn bounded_queue_delivers_commands() {
        let (queue, mut receiver) = SyncQueue::bounded(1).expect("capacity is valid");
        queue
            .submit(SyncCommand::Upload {
                relative_path: "docs/plan.md".into(),
            })
            .await
            .expect("receiver is alive");

        assert!(matches!(
            receiver.recv().await,
            Some(SyncCommand::Upload { .. })
        ));
    }

    #[test]
    fn rejects_zero_capacity() {
        assert!(SyncQueue::bounded(0).is_err());
    }
}
