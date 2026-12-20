// Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).
//! ADSR envelope: the shape from the settings, plus a dot per sounding voice that moves
//! along it.
//!
//! The four stages (attack, decay, sustain, release from left to right) get equal widths instead of widths proportional to their times: with
//! a 10 ms attack and a 1 s release the attack would be a single column wide.

use ratatui::style::{Color, Style};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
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

/// Title colors of the attack, decay, sustain and release values: soft frost and aurora
/// tones (Nord palette) - cyan, blue, green, purple - calm next to the plots.
const STAGE_COLORS: [Color; 4] = [
    Color::Rgb(136, 192, 208),
    Color::Rgb(129, 161, 193),
    Color::Rgb(163, 190, 140),
    Color::Rgb(180, 142, 173),
];

#[derive(Default)]
pub struct EnvelopeView {
    /// Kept here because the returned `Chart` borrows its data.
    shape: Vec<(f64, f64)>,
    /// Vertical lines between the stages.
    dividers: Vec<[(f64, f64); 2]>,
    /// Current position of each voice, empty when the voice is silent.
    dots: [Vec<(f64, f64)>; VOICES],
    /// Vertical line from the bottom up to each voice's dot, empty when silent.
    playheads: [Vec<(f64, f64)>; VOICES],
}

impl EnvelopeView {
    pub fn new() -> Self {
        Self::default()
    }

    /// Block title with the envelope settings, e.g. " ADSR A 10ms D 100ms S 80% R 1.0s ",
    /// each stage in its own color; short to fit a narrow panel.
    pub fn title(telemetry: Option<&Telemetry>) -> Line<'static> {
        let mut title = Line::from(" ADSR ");
        let Some(t) = telemetry else {
            return title;
        };
        let stages = [
            format!("A {}", format_time(t.adsr.attack)),
            format!("D {}", format_time(t.adsr.decay)),
            format!("S {:.0}%", t.adsr.sustain * 100.0),
            format!("R {}", format_time(t.adsr.release)),
        ];
        for (text, color) in stages.into_iter().zip(STAGE_COLORS) {
            title.push_span(Span::styled(text, Style::default().fg(color)));
            title.push_span(" ");
        }
        title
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
        // playheads and dots last, so they are drawn on top of the shape
        for ((playhead, dot), color) in self.playheads.iter().zip(&self.dots).zip(VOICE_COLORS) {
            datasets.push(
                Dataset::default()
                    .data(playhead)
                    .marker(Marker::Braille)
                    .graph_type(GraphType::Line)
                    .style(Style::default().fg(color)),
            );
            // a whole cell, so the current level is easy to spot
            datasets.push(
                Dataset::default()
                    .data(dot)
                    .marker(Marker::Block)
                    .graph_type(GraphType::Scatter)
                    .style(Style::default().fg(color)),
            );
        }

        // no labels: the shape speaks for itself, and without labels ratatui draws no axis lines
        Chart::new(datasets)
            .x_axis(Axis::default().bounds([ATTACK, END]))
            .y_axis(Axis::default().bounds([0.0, 1.0]))
            .legend_position(None)
    }

    fn update(&mut self, telemetry: Option<&Telemetry>) {
        self.shape.clear();
        self.dividers.clear();
        for points in self.dots.iter_mut().chain(&mut self.playheads) {
            points.clear();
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

        for (index, ((dot, playhead), voice)) in self
            .dots
            .iter_mut()
            .zip(&mut self.playheads)
            .zip(&telemetry.voices)
            .enumerate()
        {
            let level = voice.envelope.level as f64;
            if let Some(x) = position(voice.envelope.stage, level, &telemetry.adsr, index) {
                dot.push((x, level));
                playhead.extend([(x, 0.0), (x, level)]);
            }
        }
    }
}

/// Where on the shape a voice in `stage` at `level` is; `None` for a silent voice.
/// `voice` = index of the voice, spreads the held voices across the sustain part so they
/// don't cover each other.
fn position(stage: Stage, level: f64, adsr: &Adsr, voice: usize) -> Option<f64> {
    let sustain = adsr.sustain as f64;
    let progress = match stage {
        Stage::Idle => return None,
        Stage::Attack => return Some(ATTACK + level),
        Stage::Decay if sustain < 1.0 => (1.0 - level) / (1.0 - sustain),
        Stage::Decay => 1.0,
        Stage::Sustain => {
            let slot = (voice + 1) as f64 / (VOICES + 1) as f64;
            return Some(SUSTAIN + slot * (RELEASE - SUSTAIN));
        }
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
