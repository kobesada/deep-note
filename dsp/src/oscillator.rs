//! One sawtooth oscillator: glides between its note in the chord and a random
//! pitch in the cluster.

#[derive(Clone, Copy, Default)]
pub struct Oscillator {
    phase: f32,
    stereo_pan: f32,

    target_pitch: f32,
    cluster_pitch: f32,
    delay: f32,
}

impl Oscillator {
    pub fn start(&mut self, target_pitch: f32, random: &mut fastrand::Rng) {
        self.target_pitch = target_pitch;
        self.cluster_pitch = random.f32_inclusive() * 200.0 + 200.0;
        self.delay = self.target_pitch.min(20000.0).max(0.0) / 20000.0;
        self.stereo_pan = random.f32_inclusive();
        self.phase = 0.0;
    }

    /// Advances the phase by one sample.
    pub fn next_sample(&mut self, wheel: f32, sample_rate: f32) -> f32 {
        let delayed_wheel = (wheel - self.delay).max(0.0) * (1.0 / (1.0 - self.delay));
        let frequency = delayed_wheel * self.target_pitch - self.cluster_pitch;
        let dt = frequency / sample_rate;

        let sample = saw_polyblep(self.phase, dt);

        self.phase += dt;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        sample
    }

    /// Left and right gain for `stereo_pan`.
    pub fn pan_gains(&self) -> (f32, f32) {
        (1.0 - self.stereo_pan, self.stereo_pan)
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
