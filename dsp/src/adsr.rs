#[derive(Clone, Copy)]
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone, Copy)]
pub struct Envelope {
    stage: Stage,
    level: f32,
    settings: Adsr,
    sample_rate: f32,

    attack_step: f32,
    decay_step: f32,
    release_step: f32,
}

impl Envelope {
    pub fn new(settings: Adsr, sample_rate: f32) -> Self {
        let mut envelope = Self {
            stage: Stage::Idle,
            level: 0.0,
            settings,
            sample_rate,
            attack_step: 0.0,
            decay_step: 0.0,
            release_step: 0.0,
        };
        envelope.update_steps();
        envelope
    }

    /// Recomputes the steps for a new sample rate.
    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        self.update_steps();
    }

    pub fn note_on(&mut self) {
        self.stage = Stage::Attack;
    }

    pub fn note_off(&mut self) {
        if self.stage == Stage::Idle {
            return;
        }
        self.release_step = step(self.level, self.settings.release, self.sample_rate);
        self.stage = Stage::Release;
    }

    pub fn is_idle(&self) -> bool {
        self.stage == Stage::Idle
    }

    /// Advances by one sample and returns the level 0.0..1.0.
    pub fn next_level(&mut self) -> f32 {
        match self.stage {
            Stage::Idle => self.level = 0.0,
            Stage::Attack => {
                self.level = (self.level + self.attack_step).min(1.0);
                if self.level >= 1.0 {
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                let sustain = self.settings.sustain;
                self.level = (self.level - self.decay_step).max(sustain);
                if self.level <= sustain {
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => self.level = self.settings.sustain,
            Stage::Release => {
                self.level = (self.level - self.release_step).max(0.0);
                if self.level <= 0.0 {
                    self.stage = Stage::Idle;
                }
            }
        }

        self.level
    }

    fn update_steps(&mut self) {
        self.attack_step = step(1.0, self.settings.attack, self.sample_rate);
        self.decay_step = step(
            1.0 - self.settings.sustain,
            self.settings.decay,
            self.sample_rate,
        );
        self.release_step = step(self.level, self.settings.release, self.sample_rate);
    }
}

fn step(range: f32, seconds: f32, sample_rate: f32) -> f32 {
    if seconds <= 0.0 {
        f32::INFINITY
    } else {
        range / (seconds * sample_rate)
    }
}
