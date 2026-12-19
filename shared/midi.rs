// Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).
//! MIDI messages decoded into a form the synth can use directly.

/// One MIDI message, already decoded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MidiMessage {
    /// `velocity` 0.0..=1.0
    NoteOn {
        note: u8,
        velocity: f32,
    },
    NoteOff {
        note: u8,
    },
    /// Pitch wheel, -1.0..=1.0 (0.0 = center).
    PitchBend(f32),
    /// Control change, `value` 0.0..=1.0. The mod wheel is `cc` 1.
    ControlChange {
        cc: u8,
        value: f32,
    },
}

/// A MIDI message at a position inside the current audio block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MidiEvent {
    /// Sample offset from the start of the block passed to [`Synth::process`].
    pub timing: u32,
    pub message: MidiMessage,
}

impl MidiMessage {
    /// Decodes a raw 3-byte MIDI message; `None` for messages the synth ignores.
    pub fn from_bytes([status, a, b]: [u8; 3]) -> Option<Self> {
        match status & 0xF0 {
            0x90 if b > 0 => Some(Self::NoteOn {
                note: a,
                velocity: b as f32 / 127.0,
            }),
            // note on with velocity 0 means note off
            0x80 | 0x90 => Some(Self::NoteOff { note: a }),
            0xB0 => Some(Self::ControlChange {
                cc: a,
                value: b as f32 / 127.0,
            }),
            0xE0 => {
                let raw = ((b as i32) << 7 | a as i32) - 8192; // 14 bit, centered
                Some(Self::PitchBend(raw as f32 / 8192.0))
            }
            _ => None,
        }
    }
}

pub fn pitch_to_hz(pitch: f32) -> f32 {
    440.0 * ((pitch - 69.0) / 12.0).exp2()
}

pub fn hz_to_pitch(hz: f32) -> f32 {
    69.0 + 12.0 * (hz / 440.0).log2()
}
