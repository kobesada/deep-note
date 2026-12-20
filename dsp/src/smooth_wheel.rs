//! Mod wheel with smoothing: the 128 MIDI steps would be audible as jumps.

/// Time constant: after this time `current` has covered ~63 % of a jump,
/// after 5x this time practically all of it.
const SMOOTHING_TIME: f32 = 0.02;

/// Closer than this to the target, `current` snaps to it. Without it the value
/// gets stuck short of the target: once `coefficient * distance` is smaller than
/// the f32 resolution around `current`, adding it changes nothing. 1e-4 is far
/// below one MIDI step (1/127) and inaudible.
const SNAP_DISTANCE: f32 = 1e-4;

pub struct SmoothWheel {
    target: f32,
    current: f32,
    /// Fraction of the remaining distance covered per sample, 0..1.
    coefficient: f32,
}

impl SmoothWheel {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            target: 0.0,
            current: 0.0,
            coefficient: coefficient(sample_rate),
        }
    }

    /// Recomputes the coefficient so the smoothing time stays the same.
    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.coefficient = coefficient(sample_rate);
    }

    /// New value from a control change message, 0.0..1.0.
    pub fn set(&mut self, value: f32) {
        self.target = value;
    }

    /// Jumps to `value` without smoothing.
    pub fn jump(&mut self, value: f32) {
        self.target = value;
        self.current = value;
    }

    /// Current smoothed value, without advancing.
    pub fn get_telemetry(&self) -> f32 {
        self.current
    }

    /// Moves one sample closer to the target and returns the smoothed value.
    pub fn next_value(&mut self) -> f32 {
        let distance = self.target - self.current;
        if distance.abs() < SNAP_DISTANCE {
            self.current = self.target;
        } else {
            self.current += self.coefficient * distance;
        }
        self.current
    }
}

fn coefficient(sample_rate: f32) -> f32 {
    1.0 - (-1.0 / (SMOOTHING_TIME * sample_rate)).exp()
}
