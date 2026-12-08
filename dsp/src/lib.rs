//! Polyphonic synth engine, shared by the standalone app and the plugin.

use shared::midi::MidiEvent;

pub struct Synth {
    sample_rate: f32,
}

impl Default for Synth {
    fn default() -> Self {
        Self::new()
    }
}

impl Synth {
    pub fn new() -> Self {
        Self {
            sample_rate: 44_100.0,
        }
    }

    /// Called before playback starts and whenever the sample rate changes.
    pub fn prepare(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
    }

    /// Silences all voices (transport stop, plugin reset).
    pub fn reset(&mut self) {}

    /// Renders one block. `left` and `right` have the same length; `midi` is sorted by
    /// `timing` and every `timing` is less than that length.
    ///
    /// Runs on the audio thread: no allocations, locks or I/O.
    pub fn process(&mut self, midi: &[MidiEvent], left: &mut [f32], right: &mut [f32]) {
        let _ = (midi, left, right, self.sample_rate);
    }
}
