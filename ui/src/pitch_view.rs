// Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).
//! Pitch of every oscillator over time: one line per oscillator flowing from right
//! (now) to left (past). The lines bend as the cluster converges to the chord.

use std::collections::VecDeque;

use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::symbols::Marker;
use ratatui::widgets::{Axis, Block, Chart, Dataset, GraphType, Widget};
use shared::midi::pitch_to_hz;
use shared::telemetry::Telemetry;
use shared::{OSCILLATORS, VOICES};

use crate::telemetry_buffer::RATE;

/// Frequency axis limits, Hz. The axis is logarithmic: equal distances are equal musical
/// intervals, so the octaves of the chord are evenly spaced (on a linear axis everything
/// below 2 kHz would be squeezed into the bottom tenth). Within these limits the axis
/// zooms to the visible lines.
const MIN_HZ: f64 = 20.0;
const MAX_HZ: f64 = 20_000.0;

/// Empty space above and below the lines, as a part of their range.
const ZOOM_MARGIN: f64 = 0.1;
/// Narrowest range the axis zooms to, in log10 Hz: one octave. Keeps a single note from
/// filling the whole height.
const ZOOM_MIN_SPAN: f64 = 0.301;
/// Part of the way to the new range the axis moves per frame, so it glides instead of jumping.
const ZOOM_SPEED: f64 = 0.1;
/// Number of frequency labels on the y axis.
const LABELS: usize = 5;
const LABEL_STYLE: Style = Style::new().fg(Color::DarkGray);

/// One color per voice, so each played key's octaves stand out together.
pub(crate) const VOICE_COLORS: [Color; VOICES] = [
    Color::Cyan,
    Color::Magenta,
    Color::Yellow,
    Color::Green,
    Color::LightBlue,
];

/// A continuous piece of one oscillator's line: the voice was sounding the whole time.
struct Segment {
    color: Color,
    /// (seconds relative to now, log10 Hz)
    points: Vec<(f64, f64)>,
}

pub struct PitchView {
    /// Kept here because the returned `Chart` borrows its data.
    segments: Vec<Segment>,
    /// Current y axis range, log10 Hz; glides towards the range of the lines.
    bounds: [f64; 2],
}

impl Default for PitchView {
    fn default() -> Self {
        Self::new()
    }
}

impl PitchView {
    pub fn new() -> Self {
        Self {
            segments: Vec::new(),
            bounds: [MIN_HZ.log10(), MAX_HZ.log10()],
        }
    }

    /// `history` = evenly spaced snapshots, oldest first; `seconds` = width of the time axis.
    pub fn draw(&mut self, history: &VecDeque<Telemetry>, seconds: f64) -> PitchChart<'_> {
        self.update(history);
        self.zoom();

        let datasets = self
            .segments
            .iter()
            .map(|segment| {
                Dataset::default()
                    .data(&segment.points)
                    .marker(Marker::Braille)
                    .graph_type(GraphType::Line)
                    .style(Style::default().fg(segment.color))
            })
            .collect();

        // no axis labels on the chart itself: ratatui would draw axis lines next to them, and
        // the card border already frames the plot; `PitchChart` draws the labels instead
        let chart = Chart::new(datasets)
            .x_axis(Axis::default().bounds([-seconds, 0.0]))
            .y_axis(Axis::default().bounds(self.bounds))
            .legend_position(None);
        PitchChart {
            chart,
            block: None,
            y_labels: self.labels(),
            x_labels: [
                format!("-{seconds:.0} s"),
                format!("-{:.0} s", seconds / 2.0),
                "now".into(),
            ],
        }
    }

    /// Rebuilds the line segments from the history.
    fn update(&mut self, history: &VecDeque<Telemetry>) {
        self.segments.clear();
        let newest = history.len().saturating_sub(1) as f64;

        for voice in 0..VOICES {
            for oscillator in 0..OSCILLATORS {
                let mut points = Vec::new();
                let mut note = None;

                for (i, snapshot) in history.iter().enumerate() {
                    let state = &snapshot.voices[voice];
                    // a silent voice or a new key on the same voice breaks the line
                    let continues = state.is_active() && note.is_none_or(|n| n == state.note);
                    if !continues && !points.is_empty() {
                        self.push_segment(voice, std::mem::take(&mut points));
                    }
                    if !state.is_active() {
                        note = None;
                        continue;
                    }
                    note = Some(state.note);

                    let time = (i as f64 - newest) / RATE as f64;
                    let hz = pitch_to_hz(state.pitches[oscillator]) as f64;
                    points.push((time, hz.clamp(MIN_HZ, MAX_HZ).log10()));
                }
                if !points.is_empty() {
                    self.push_segment(voice, points);
                }
            }
        }
    }

    /// Moves `bounds` a step towards the range of the visible lines (plus a margin).
    /// With nothing to show the axis zooms out to the full range.
    fn zoom(&mut self) {
        let (low, high) = self
            .segments
            .iter()
            .flat_map(|segment| &segment.points)
            .fold(
                (f64::INFINITY, f64::NEG_INFINITY),
                |(low, high), &(_, y)| (low.min(y), high.max(y)),
            );
        let target = if low > high {
            [MIN_HZ.log10(), MAX_HZ.log10()]
        } else {
            let center = (low + high) / 2.0;
            let span = ((high - low) * (1.0 + 2.0 * ZOOM_MARGIN)).max(ZOOM_MIN_SPAN);
            [
                (center - span / 2.0).max(MIN_HZ.log10()),
                (center + span / 2.0).min(MAX_HZ.log10()),
            ]
        };
        for (bound, target) in self.bounds.iter_mut().zip(target) {
            *bound += ZOOM_SPEED * (target - *bound);
        }
    }

    /// Frequencies evenly spaced on the (log) axis, from bottom to top.
    fn labels(&self) -> [String; LABELS] {
        let [low, high] = self.bounds;
        std::array::from_fn(|i| {
            let hz = 10f64.powf(low + (high - low) * i as f64 / (LABELS - 1) as f64);
            if hz >= 1000.0 {
                format!("{:.1}k", hz / 1000.0)
            } else {
                format!("{hz:.0}")
            }
        })
    }

    fn push_segment(&mut self, voice: usize, points: Vec<(f64, f64)>) {
        self.segments.push(Segment {
            color: VOICE_COLORS[voice],
            points,
        });
    }
}

/// The pitch chart with its labels in a margin on the left (frequency) and bottom (time).
pub struct PitchChart<'a> {
    chart: Chart<'a>,
    block: Option<Block<'a>>,
    /// Bottom to top.
    y_labels: [String; LABELS],
    /// Left, center, right.
    x_labels: [String; 3],
}

impl<'a> PitchChart<'a> {
    pub fn block(mut self, block: Block<'a>) -> Self {
        self.block = Some(block);
        self
    }
}

impl Widget for PitchChart<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let inner = match self.block {
            Some(block) => {
                let inner = block.inner(area);
                block.render(area, buf);
                inner
            }
            None => area,
        };

        let label_width = self.y_labels.iter().map(String::len).max().unwrap_or(0) as u16;
        let [y_labels, plot_column] =
            Layout::horizontal([Constraint::Length(label_width + 1), Constraint::Fill(1)])
                .areas(inner);
        let [plot, x_labels] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(plot_column);
        self.chart.render(plot, buf);
        if plot.height == 0 || plot.width == 0 {
            return;
        }

        // y labels evenly spaced from the bottom row to the top row of the plot
        let rows = plot.height - 1;
        for (i, label) in self.y_labels.iter().enumerate() {
            let y = plot.bottom() - 1 - i as u16 * rows / (LABELS as u16 - 1);
            buf.set_string(y_labels.x, y, label, LABEL_STYLE);
        }

        let [left, center, right] = &self.x_labels;
        let width = x_labels.width;
        let row = x_labels.y;
        buf.set_string(x_labels.x, row, left, LABEL_STYLE);
        let center_x = x_labels.x + width.saturating_sub(center.len() as u16) / 2;
        buf.set_string(center_x, row, center, LABEL_STYLE);
        // one cell away from the border
        let right_x = x_labels.x + width.saturating_sub(right.len() as u16 + 1);
        buf.set_string(right_x, row, right, LABEL_STYLE);
    }
}
