use shared::adsr::Adsr;
use shared::telemetry::VoiceTelemetry;
use shared::{OCTAVES, OSCILLATORS, SUB_OSCILLATORS};

use crate::adsr::Envelope;
use crate::oscillator::Oscillator;

#[derive(Clone, Copy)]
pub struct Voice {
    pub note: u8,
    pub age: u64,
    envelope: Envelope,
    oscillators: [Oscillator; OSCILLATORS],
    normalization: f32,
}

impl Voice {
    pub fn new(adsr: Adsr, sample_rate: f32) -> Self {
        Self {
            note: 0,
            age: 0,
            envelope: Envelope::new(adsr, sample_rate),
            normalization: 1.0 / ((OCTAVES * SUB_OSCILLATORS) as f32).sqrt(),
            oscillators: Default::default(),
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.envelope.set_sample_rate(sample_rate);
    }

    /// Starts the voice for `note`: sets up all oscillators and the envelope.
    pub fn note_on(&mut self, note: u8, age: u64, random: &mut fastrand::Rng) {
        self.envelope.note_on();
        self.age = age;
        self.note = note;

        for octave in 0..OCTAVES {
            for sub_oscillator in 0..SUB_OSCILLATORS {
                self.oscillators[octave * SUB_OSCILLATORS + sub_oscillator].start(
                    (note as f32)
                        + 12.0 * (octave as f32 - 2.0)
                        + 0.05 * (sub_oscillator as f32 - 1.0),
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

    pub fn get_telemetry(&self, wheel: f32) -> VoiceTelemetry {
        VoiceTelemetry {
            note: self.note,
            envelope: self.envelope.get_telemetry(),
            pitches: std::array::from_fn(|i| self.oscillators[i].get_telemetry(wheel)),
        }
    }

    /// Renders one stereo sample for the wheel position `t`.
    pub fn next_sample(&mut self, wheel: f32, sample_rate: f32) -> (f32, f32) {
        let (left, right) = self
            .oscillators
            .iter_mut()
            .map(|oscillator| oscillator.next_sample_stereo(wheel, sample_rate))
            .fold((0.0, 0.0), |(left, right), (l, r)| (left + l, right + r));

        let gain = self.envelope.next_level() * self.normalization;

        (left * gain, right * gain)
    }
}
