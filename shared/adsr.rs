//! Envelope settings and stages, shared by `dsp` (runs the envelope) and `ui` (draws it).

#[derive(Clone, Copy, Default, Debug)]
pub struct Adsr {
    /// Seconds.
    pub attack: f32,
    /// Seconds.
    pub decay: f32,
    /// Level 0.0..1.0.
    pub sustain: f32,
    /// Seconds.
    pub release: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Stage {
    #[default]
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}
