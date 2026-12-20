//! Snapshot of the synth state, sent from the audio thread to the UI

use crate::adsr::{Adsr, Stage};
use crate::{OSCILLATORS, VOICES};

#[derive(Clone, Copy, Default, Debug)]
pub struct Telemetry {
    pub voices: [VoiceTelemetry; VOICES],
    pub adsr: Adsr,
    pub wheel: f32,
    pub cutoff: f32,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct VoiceTelemetry {
    pub note: u8,
    pub envelope: EnvelopeTelemetry,
    pub pitches: [f32; OSCILLATORS],
}

impl VoiceTelemetry {
    pub fn is_active(&self) -> bool {
        self.envelope.stage != Stage::Idle
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct EnvelopeTelemetry {
    pub stage: Stage,
    pub level: f32,
}
