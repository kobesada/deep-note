// Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).
//! Tap from the audio thread to the UI: samples for the scope + the sounding note.
//!
//! The audio thread owns `ScopeTx` and must never block - `push` neither allocates
//! nor locks, and drops samples when the queue is full (UI falling behind).
//! The UI thread owns `ScopeRx` and drains it once per frame (`UiState::pull`).

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

const NO_NOTE: u8 = u8::MAX;

pub struct ScopeTx {
    samples: rtrb::Producer<f32>,
    note: Arc<AtomicU8>,
}

pub struct ScopeRx {
    pub(crate) samples: rtrb::Consumer<f32>,
    note: Arc<AtomicU8>,
}

/// Creates the tap pair. `capacity` = how many samples fit between two UI frames.
pub fn channel(capacity: usize) -> (ScopeTx, ScopeRx) {
    let (p, c) = rtrb::RingBuffer::new(capacity);
    let note = Arc::new(AtomicU8::new(NO_NOTE));
    (
        ScopeTx {
            samples: p,
            note: note.clone(),
        },
        ScopeRx { samples: c, note },
    )
}

impl ScopeTx {
    /// Real-time safe: call from the audio callback / `process`.
    pub fn push(&mut self, block: &[f32]) {
        let n = block.len().min(self.samples.slots());
        if let Ok(mut chunk) = self.samples.write_chunk_uninit(n) {
            let (a, b) = chunk.as_mut_slices();
            for (dst, src) in a.iter_mut().chain(b.iter_mut()).zip(block) {
                dst.write(*src);
            }
            // SAFETY: all `n` slots were written above
            unsafe { chunk.commit_all() };
        }
    }

    pub fn set_note(&self, note: Option<u8>) {
        self.note.store(note.unwrap_or(NO_NOTE), Ordering::Relaxed);
    }
}

impl ScopeRx {
    pub fn note(&self) -> Option<u8> {
        match self.note.load(Ordering::Relaxed) {
            NO_NOTE => None,
            n => Some(n),
        }
    }
}
