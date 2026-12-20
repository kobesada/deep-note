//! One sawtooth oscillator: glides between its note in the chord and a random
//! pitch in the cluster.

use shared::midi::{hz_to_pitch, pitch_to_hz};

/// The cluster band, Hz.
const CLUSTER_MIN_HZ: f32 = 200.0;
const CLUSTER_MAX_HZ: f32 = 400.0;

/// Pitch range used to map an oscillator's height to its `delay`:
/// C1 (MIDI 24) moves first, C8 (MIDI 108) last.
const MIN_PITCH: f32 = 24.0;
const MAX_PITCH: f32 = 108.0;

/// Part of the wheel travel (0..1) one oscillator needs for its whole glide.
/// Smaller = more staggered arrivals.
const WINDOW_LENGTH: f32 = 0.5;

#[derive(Clone, Copy, Default)]
pub struct Oscillator {
    /// 0.0..1.0, kept between blocks so the waveform never jumps.
    phase: f32,

    /// Pitch in the chord, semitones.
    target_pitch: f32,
    /// Random pitch in the cluster band, semitones.
    cluster_pitch: f32,
    /// 0.0 = lowest (glides first), 0.5 = highest (reaches the chord last).
    delay_start: f32,

    left_gain: f32,
    right_gain: f32,
}

impl Oscillator {
    pub fn start(&mut self, target_pitch: f32, random: &mut fastrand::Rng) {
        let cluster_hz = CLUSTER_MIN_HZ + random.f32() * (CLUSTER_MAX_HZ - CLUSTER_MIN_HZ);
        let delay = ((target_pitch - MIN_PITCH) / (MAX_PITCH - MIN_PITCH)).clamp(0.0, 1.0);

        self.target_pitch = target_pitch;
        self.cluster_pitch = hz_to_pitch(cluster_hz);
        self.delay_start = delay * (1.0 - WINDOW_LENGTH);
        self.phase = random.f32();

        let angle = random.f32() * std::f32::consts::FRAC_PI_2;
        self.left_gain = angle.cos();
        self.right_gain = angle.sin();
    }

    /// Pitch in semitones for the UI.
    pub fn get_telemetry(&self, wheel: f32) -> f32 {
        self.pitch(wheel)
    }

    /// Returns the sample and advances the phase by one sample.
    pub fn next_sample(&mut self, wheel: f32, sample_rate: f32) -> f32 {
        let dt = pitch_to_hz(self.pitch(wheel)) / sample_rate;
        let sample = saw_polyblep(self.phase, dt);

        self.phase += dt;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        sample
    }

    /// Returns the stereo sample and advances the phase by one sample.
    pub fn next_sample_stereo(&mut self, wheel: f32, sample_rate: f32) -> (f32, f32) {
        let sample = self.next_sample(wheel, sample_rate);
        (sample * self.left_gain, sample * self.right_gain)
    }

    /// Current pitch in semitones for the wheel position `wheel`.
    fn pitch(&self, wheel: f32) -> f32 {
        let progress = ((wheel - self.delay_start) / WINDOW_LENGTH).clamp(0.0, 1.0);
        let eased = progress * progress * (3.0 - 2.0 * progress); // smoothstep
        self.cluster_pitch + eased * (self.target_pitch - self.cluster_pitch)
    }
}

/// Band-limited sawtooth. `phase` 0.0..1.0, `dt` = frequency / sample_rate.
fn saw_polyblep(phase: f32, dt: f32) -> f32 {
    2.0 * phase - 1.0 - poly_blep(phase, dt)
}

/// Smooths the jump at phase 0/1 over one sample on each side.
fn poly_blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        // just after the jump
        let t = t / dt;
        t + t - t * t - 1.0
    } else if t > 1.0 - dt {
        // just before the jump
        let t = (t - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}
