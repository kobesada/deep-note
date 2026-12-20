pub mod adsr;
pub mod midi;
pub mod telemetry;

/// Keys that can sound at the same time.
pub const VOICES: usize = 5;
/// Octaves around the played note: -2, -1, 0, +1, +2.
pub const OCTAVES: usize = 5;
/// Oscillators per octave.
pub const SUB_OSCILLATORS: usize = 3;
/// Oscillators per voice.
pub const OSCILLATORS: usize = OCTAVES * SUB_OSCILLATORS;

#[derive(Clone, Copy, Default, Debug)]
pub struct Sample {
    pub left: f32,
    pub right: f32,
}
