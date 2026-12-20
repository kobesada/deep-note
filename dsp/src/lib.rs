// Templates: everything is unused until `process` is implemented.
#![allow(dead_code)]

mod adsr;
mod lowpass;
mod oscillator;
mod smooth_wheel;
mod voice;

use shared::VOICES;
use shared::adsr::Adsr;
use shared::midi::{MidiEvent, MidiMessage};
use shared::telemetry::Telemetry;

use lowpass::LowPass;
use smooth_wheel::SmoothWheel;
use voice::Voice;

const CUTOFF_MIN: f32 = 300.0;
const CUTOFF_MAX: f32 = 18_000.0;

/// Headroom to prevent peaks over 1.0
const OUTPUT_GAIN: f32 = 0.7;

const LOW_PASS_COUNT: usize = 2;

pub struct Synth {
    voices: [Voice; VOICES],
    adsr: Adsr,

    lowpass_left: [LowPass; LOW_PASS_COUNT],
    lowpass_right: [LowPass; LOW_PASS_COUNT],

    wheel: SmoothWheel,
    random: fastrand::Rng,

    normalization: f32,
    note_counter: u64,
    sample_rate: f32,
}

impl Default for Synth {
    fn default() -> Self {
        let sample_rate = 44_100.0;
        let adsr = Adsr {
            attack: 0.01,
            decay: 0.1,
            sustain: 0.8,
            release: 1.0,
        };
        // the physical wheel rests at the bottom, which is t = 1 (chord), see `handle_midi`
        let mut wheel = SmoothWheel::new(sample_rate);
        wheel.jump(1.0);
        Self {
            sample_rate,
            voices: [Voice::new(adsr, sample_rate); VOICES],
            wheel,
            adsr,
            lowpass_left: Default::default(),
            lowpass_right: Default::default(),
            random: fastrand::Rng::with_seed(0x1234_5678),
            normalization: 1.0 / (VOICES as f32).sqrt(),
            note_counter: 0,
        }
    }
}

impl Synth {
    /// Called before playback starts and whenever the sample rate changes.
    pub fn prepare(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        for voice in &mut self.voices {
            voice.set_sample_rate(sample_rate);
        }
        self.wheel.set_sample_rate(sample_rate);
    }

    /// Silences all voices (transport stop, plugin reset).
    pub fn reset(&mut self) {
        for voice in &mut self.voices {
            voice.note_off();
        }
    }

    /// Renders one block. `left` and `right` have the same length; `midi` holds new events and is sorted by
    /// `timing` and every `timing` is less than that length.
    ///
    /// Runs on the audio thread: no allocations, locks or I/O.
    pub fn process(&mut self, midi: &[MidiEvent], left: &mut [f32], right: &mut [f32]) {
        for signal in midi {
            self.handle_midi(signal.message);
        }

        for i in 0..left.len() {
            let wheel = self.wheel.next_value();

            let (left_sample, right_sample) = self
                .voices
                .iter_mut()
                .map(|voice| voice.next_sample(wheel, self.sample_rate))
                .fold((0.0, 0.0), |(left, right), (l, r)| (left + l, right + r));

            left[i] = left_sample * self.normalization;
            right[i] = right_sample * self.normalization;

            let cutoff = cutoff(wheel);

            self.lowpass_left.iter_mut().for_each(|lowpass| {
                left[i] = lowpass.process(left[i], cutoff, self.sample_rate);
            });

            self.lowpass_right.iter_mut().for_each(|lowpass| {
                right[i] = lowpass.process(right[i], cutoff, self.sample_rate);
            });

            left[i] = (left[i] * OUTPUT_GAIN).tanh();
            right[i] = (right[i] * OUTPUT_GAIN).tanh();
        }
    }

    /// Snapshot of the current state for the UI.
    pub fn get_telemetry(&self) -> Telemetry {
        let wheel = self.wheel.get_telemetry();
        Telemetry {
            voices: std::array::from_fn(|i| self.voices[i].get_telemetry(wheel)),
            adsr: self.adsr,
            wheel,
            cutoff: cutoff(wheel),
        }
    }

    fn handle_midi(&mut self, message: MidiMessage) {
        match message {
            MidiMessage::NoteOn { note, .. } => {
                self.note_counter += 1;
                if let Some(voice) = self.voices.iter_mut().find(|voice| !voice.is_active()) {
                    voice.note_on(note, self.note_counter, &mut self.random);
                } else if let Some(voice) = self.voices.iter_mut().min_by_key(|voice| voice.age) {
                    voice.note_on(note, self.note_counter, &mut self.random);
                }
            }
            MidiMessage::NoteOff { note } => self
                .voices
                .iter_mut()
                .filter(|voice| voice.note == note && voice.is_active())
                .for_each(|voice| voice.note_off()),
            MidiMessage::ControlChange { cc: 1, value } => {
                // inverted: wheel at the bottom = t 1 (chord), at the top = t 0 (cluster)
                let t = 1.0 - value;
                if self.voices.iter().any(Voice::is_active) {
                    self.wheel.set(t);
                } else {
                    self.wheel.jump(t);
                }
            }
            MidiMessage::ControlChange { .. } => {}
            MidiMessage::PitchBend(_) => {}
        }
    }
}

/// Lowpass cutoff in Hz: exponential, so equal wheel travel opens the filter by equal intervals.
fn cutoff(wheel: f32) -> f32 {
    CUTOFF_MIN * (CUTOFF_MAX / CUTOFF_MIN).powf(wheel)
}
