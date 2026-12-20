// Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).
//! Way to send synth state snapshots (`Telemetry`) from the audio thread to the UI.
//!
//! Snapshots are sent at a fixed rate measured in samples, not per block: hosts use
//! blocks of very different lengths, but the UI history needs evenly spaced points.

use shared::telemetry::Telemetry;

/// Snapshots per second.
pub const RATE: f32 = 100.0;

pub struct Producer {
    queue: rtrb::Producer<Telemetry>,
    /// Samples rendered since the last snapshot.
    elapsed: usize,
}

pub struct Consumer(pub(crate) rtrb::Consumer<Telemetry>);

/// `capacity` = how many snapshots fit between two UI frames (or while the editor is closed).
pub fn new_buffer(capacity: usize) -> (Producer, Consumer) {
    let (queue, consumer) = rtrb::RingBuffer::new(capacity);
    (Producer { queue, elapsed: 0 }, Consumer(consumer))
}

impl Producer {
    /// Real-time safe: call from the audio callback / `process` after rendering `samples`
    /// samples. `telemetry` is called only when a snapshot is due.
    pub fn push(
        &mut self,
        samples: usize,
        sample_rate: f32,
        telemetry: impl FnOnce() -> Telemetry,
    ) {
        self.elapsed += samples;
        let interval = (sample_rate / RATE) as usize;
        if self.elapsed < interval {
            return;
        }
        self.elapsed = 0;
        // UI is behind (or the editor is closed): drop the snapshot, never block
        let _ = self.queue.push(telemetry());
    }
}
