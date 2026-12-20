// Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).
//! ADSR envelope: the shape from the settings, plus a dot per sounding voice that moves
//! along it.
//!
//! The four stages (attack, decay, sustain, release from left to right) get equal widths instead of widths proportional to their times: with
//! a 10 ms attack and a 1 s release the attack would be a single column wide.

use ratatui::style::{Color, Style};
use ratatui::symbols::Marker;
use ratatui::text::Line;
use ratatui::widgets::{Axis, Chart, Dataset, GraphType};
use shared::VOICES;
use shared::adsr::{Adsr, Stage};
use shared::telemetry::Telemetry;

use crate::pitch_view::VOICE_COLORS;

/// x where each stage starts: attack 0..1, decay 1..2, sustain 2..3, release 3..4.
const ATTACK: f64 = 0.0;
const DECAY: f64 = 1.0;
const SUSTAIN: f64 = 2.0;
const RELEASE: f64 = 3.0;
const END: f64 = 4.0;

#[derive(Default)]
pub struct EnvelopeView {
    /// Kept here because the returned `Chart` borrows its data.
    shape: Vec<(f64, f64)>,
    /// Vertical lines between the stages.
    dividers: Vec<[(f64, f64); 2]>,
    /// Current position of each voice, empty when the voice is silent.
    dots: [Vec<(f64, f64)>; VOICES],
}

impl EnvelopeView {
    pub fn new() -> Self {
        Self::default()
    }

    /// Block title with the envelope settings, e.g. " ADSR A 10ms D 100ms S 80% R 1.0s "; short to fit a narrow panel.
    pub fn title(telemetry: Option<&Telemetry>) -> String {
        match telemetry {
            Some(t) => format!(
                " ADSR A {} D {} S {:.0}% R {} ",
                format_time(t.adsr.attack),
                format_time(t.adsr.decay),
                t.adsr.sustain * 100.0,
                format_time(t.adsr.release),
            ),
            None => " ADSR ".into(),
        }
    }

    /// `telemetry` = the latest snapshot, `None` before the first one arrives.
    pub fn draw(&mut self, telemetry: Option<&Telemetry>) -> Chart<'_> {
        self.update(telemetry);

        let mut datasets: Vec<Dataset> = self
            .dividers
            .iter()
            .map(|divider| {
                Dataset::default()
                    .data(divider)
                    .marker(Marker::Braille)
                    .graph_type(GraphType::Line)
                    .style(Style::default().fg(Color::DarkGray))
            })
            .collect();
        datasets.push(
            Dataset::default()
                .data(&self.shape)
                .marker(Marker::Braille)
                .graph_type(GraphType::Line)
                .style(Style::default().fg(Color::White)),
        );
        // dots last, so they are drawn on top of the shape
        datasets.extend(self.dots.iter().zip(VOICE_COLORS).map(|(dot, color)| {
            Dataset::default()
                .data(dot)
                .marker(Marker::Dot)
                .graph_type(GraphType::Scatter)
                .style(Style::default().fg(color))
        }));

        let label_style = Style::default().fg(Color::Cyan);
        Chart::new(datasets)
            .x_axis(
                Axis::default()
                    .style(Style::default().fg(Color::DarkGray))
                    .bounds([ATTACK, END]),
            )
            .y_axis(
                Axis::default()
                    .style(Style::default().fg(Color::DarkGray))
                    .bounds([0.0, 1.0])
                    .labels(["0", "1"].map(|l| Line::styled(l, label_style))),
            )
            .legend_position(None)
    }

    fn update(&mut self, telemetry: Option<&Telemetry>) {
        self.shape.clear();
        self.dividers.clear();
        for dot in &mut self.dots {
            dot.clear();
        }
        let Some(telemetry) = telemetry else {
            return;
        };

        let sustain = telemetry.adsr.sustain as f64;
        self.shape.extend([
            (ATTACK, 0.0),
            (DECAY, 1.0),
            (SUSTAIN, sustain),
            (RELEASE, sustain),
            (END, 0.0),
        ]);
        self.dividers
            .extend([DECAY, SUSTAIN, RELEASE].map(|x| [(x, 0.0), (x, 1.0)]));

        for (dot, voice) in self.dots.iter_mut().zip(&telemetry.voices) {
            let level = voice.envelope.level as f64;
            if let Some(x) = position(voice.envelope.stage, level, &telemetry.adsr) {
                dot.push((x, level));
            }
        }
    }
}

/// Where on the shape a voice in `stage` at `level` is; `None` for a silent voice.
fn position(stage: Stage, level: f64, adsr: &Adsr) -> Option<f64> {
    let sustain = adsr.sustain as f64;
    let progress = match stage {
        Stage::Idle => return None,
        Stage::Attack => return Some(ATTACK + level),
        Stage::Decay if sustain < 1.0 => (1.0 - level) / (1.0 - sustain),
        Stage::Decay => 1.0,
        Stage::Sustain => return Some((SUSTAIN + RELEASE) / 2.0),
        // the release starts from the level at note off, which the shape draws as sustain;
        // a key released during the attack or decay starts higher, so clamp to the shape
        Stage::Release if sustain > 0.0 => 1.0 - level / sustain,
        Stage::Release => 1.0,
    };
    let start = if stage == Stage::Decay {
        DECAY
    } else {
        RELEASE
    };
    Some(start + progress.clamp(0.0, 1.0))
}

fn format_time(seconds: f32) -> String {
    if seconds < 1.0 {
        format!("{:.0}ms", seconds * 1000.0)
    } else {
        format!("{seconds:.1}s")
    }
}
