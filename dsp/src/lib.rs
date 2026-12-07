// Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).
//! Pure DSP core of the synth - no I/O, no UI, no allocations in `process`.
//!
//! The interface mirrors a plugin lifecycle so the same code runs in the standalone
//! app (`app`) and in the plugin (`plugin`):
//! `prepare` -> (`note_on` / `note_off` / `process`)* -> `reset`.

/// Envelope attack/release time [s] - only to avoid clicks at note start/end.
const ENV_TIME: f32 = 0.005;
/// Output level at full velocity.
const LEVEL: f32 = 0.3;

/// Demo: monophonic sine, last-note priority.
pub struct Synth {
    sample_rate: f32,
    phase: f32,
    freq: f32,
    velocity: f32,
    env: f32,
    env_step: f32,
    /// Held keys in press order (last = sounding note). Fixed size = no allocations.
    held: [u8; 128],
    held_len: usize,
}

impl Default for Synth {
    fn default() -> Self {
        Self::new()
    }
}

impl Synth {
    pub fn new() -> Self {
        let mut s = Self {
            sample_rate: 44_100.0,
            phase: 0.0,
            freq: 440.0,
            velocity: 0.0,
            env: 0.0,
            env_step: 0.0,
            held: [0; 128],
            held_len: 0,
        };
        s.prepare(44_100.0);
        s
    }

    /// Call before the first `process` and whenever the sample rate changes.
    pub fn prepare(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        self.env_step = 1.0 / (ENV_TIME * sample_rate);
    }

    /// Silences everything and forgets held keys (e.g. when the transport stops).
    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.env = 0.0;
        self.held_len = 0;
    }

    /// `velocity` in 0..=1.
    pub fn note_on(&mut self, note: u8, velocity: f32) {
        self.remove_held(note);
        if self.held_len < self.held.len() {
            self.held[self.held_len] = note;
            self.held_len += 1;
        }
        self.freq = midi_to_hz(note);
        self.velocity = velocity;
    }

    pub fn note_off(&mut self, note: u8) {
        self.remove_held(note);
        // fall back to the previous still-held key (last-note priority)
        if let Some(&prev) = self.held[..self.held_len].last() {
            self.freq = midi_to_hz(prev);
        }
    }

    /// Currently sounding note (for the UI).
    pub fn current_note(&self) -> Option<u8> {
        self.held[..self.held_len].last().copied()
    }

    /// Renders a mono block of any length into `out` (overwrites it).
    pub fn process(&mut self, out: &mut [f32]) {
        let gate = self.held_len > 0;
        let dphase = self.freq / self.sample_rate;
        for s in out.iter_mut() {
            self.env = if gate {
                (self.env + self.env_step).min(1.0)
            } else {
                (self.env - self.env_step).max(0.0)
            };
            *s = (std::f32::consts::TAU * self.phase).sin() * self.env * self.velocity * LEVEL;
            self.phase = (self.phase + dphase).fract();
        }
    }

    fn remove_held(&mut self, note: u8) {
        if let Some(i) = self.held[..self.held_len].iter().position(|&n| n == note) {
            self.held.copy_within(i + 1..self.held_len, i);
            self.held_len -= 1;
        }
    }
}

pub fn midi_to_hz(note: u8) -> f32 {
    440.0 * 2f32.powf((note as f32 - 69.0) / 12.0)
}

/// Note name for the UI, e.g. 69 -> "A4".
pub fn note_name(note: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!("{}{}", NAMES[note as usize % 12], note as i32 / 12 - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_note_priority() {
        let mut s = Synth::new();
        s.note_on(60, 1.0);
        s.note_on(64, 1.0);
        assert_eq!(s.current_note(), Some(64));
        s.note_off(64);
        assert_eq!(s.current_note(), Some(60));
        s.note_off(60);
        assert_eq!(s.current_note(), None);
    }

    #[test]
    fn silent_without_notes_and_bounded_with() {
        let mut s = Synth::new();
        let mut buf = [1.0f32; 512];
        s.process(&mut buf);
        assert!(buf.iter().all(|&x| x == 0.0));
        s.note_on(69, 1.0);
        s.process(&mut buf);
        assert!(buf.iter().all(|&x| x.abs() <= LEVEL + 1e-6));
        assert!(buf.iter().any(|&x| x.abs() > 0.1));
    }

    #[test]
    fn names() {
        assert_eq!(note_name(69), "A4");
        assert_eq!(note_name(60), "C4");
        assert!((midi_to_hz(69) - 440.0).abs() < 1e-3);
    }
}
