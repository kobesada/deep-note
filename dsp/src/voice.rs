use crate::adsr::{Adsr, Envelope};
use crate::oscillator::Oscillator;

/// Octaves around the played note: -2, -1, 0, +1, +2.
pub const OCTAVES: usize = 5;
/// Oscillators per octave.
pub const SUB_OSCILLATORS: usize = 3;

#[derive(Clone, Copy)]
pub struct Voice {
    pub note: u8,
    pub age: u64,
    pub envelope: Envelope,
    normalization: f32,
    oscillators: [Oscillator; SUB_OSCILLATORS * OCTAVES],
}

impl Voice {
    pub fn new(adsr: Adsr, sample_rate: f32) -> Self {
        Self {
            note: 0,
            age: 0,
            envelope: Envelope::new(adsr, sample_rate),
            normalization: 1.0 / ((OCTAVES + SUB_OSCILLATORS) as f32).sqrt(),
            oscillators: Default::default(),
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.envelope.set_sample_rate(sample_rate);
    }

    /// Starts the voice for `note`: sets up all oscillators and the envelope.
    pub fn note_on(&mut self, pitch: f32, velocity: f32, age: u64, random: &mut fastrand::Rng) {
        self.envelope.note_on();

        for OCTAVE in 0..OCTAVES {
            for SUB_OSCILLATOR in 0..SUB_OSCILLATORS {
                self.oscillators[OCTAVE * SUB_OSCILLATOR].start(
                    pitch + 12.0 * (OCTAVE as f32 - 2.0) + 0.05 * (SUB_OSCILLATOR as f32 - 1.0),
                    random,
                )
            }
        }
    }

    pub fn note_off(&mut self) {
        self.envelope.note_off();
    }

    /// Is the voice still sounding (also during release)?
    pub fn is_active(&self) -> bool {
        !self.envelope.is_idle()
    }

    /// Renders one stereo sample for the wheel position `t`.
    pub fn next_sample(&mut self, wheel: f32, sample_rate: f32) -> (f32, f32) {
        let mut left = 0.0;
        let mut right = 0.0;

        for mut oscillator in self.oscillators {
            let sample = oscillator.next_sample(wheel, sample_rate);
            let (left_gain, right_gain) = oscillator.pan_gains();
            left += left_gain * sample;
            right += right_gain * sample;
        }

        let gain = self.envelope.next_level() * self.normalization;

        (left * gain, right * gain)
    }
}
