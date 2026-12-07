//! Way to send samples from the audio thread to the UI.

use shared::Sample;

pub struct Producer(rtrb::Producer<Sample>);
pub struct Consumer(pub(crate) rtrb::Consumer<Sample>);

/// `capacity` = how many samples fit between two UI frames.
pub fn new_buffer(capacity: usize) -> (Producer, Consumer) {
    let (p, c) = rtrb::RingBuffer::new(capacity);
    (Producer(p), Consumer(c))
}

impl Producer {
    /// Real-time safe: call from the audio callback / `process`.
    /// `left` and `right` should have the same length; extra samples in the longer one are ignored.
    pub fn push(&mut self, left: &[f32], right: &[f32]) {
        for (&left, &right) in left.iter().zip(right) {
            if self.0.push(Sample { left, right }).is_err() {
                break; // UI is behind, drop the rest
            }
        }
    }
}
