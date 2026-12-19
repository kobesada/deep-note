//! Lowpass filter

use std::f32::consts::TAU;

#[derive(Default)]
pub struct LowPass {
    pub state: f32,
}

impl LowPass {
    /// Filters one sample with the cutoff `cutoff` Hz.
    pub fn process(&mut self, input: f32, cutoff: f32, sample_rate: f32) -> f32 {
        let a = 1.0 - (-TAU * cutoff / sample_rate).exp();
        self.state = self.state + a * (input - self.state);
        self.state
    }

    pub fn reset(&mut self) {
        self.state = 0.0;
    }
}
