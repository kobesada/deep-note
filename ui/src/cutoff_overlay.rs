// Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).

//! Lowpass filter drawn over the spectrum: the frequency response of the lowpass
//! cascade in `dsp` and a vertical line at the cutoff.
//!
//! Uses the spectroscope's coordinates: x = ln(Hz), y = ln(magnitude). Because the
//! spectrum's y is a natural log too, the curve drops exactly as much as the filter
//! attenuates the spectrum below it.

use ratatui::style::{Color, Style};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::GraphType;

use crate::scope_tui::DataSet;

const MIN_HZ: f64 = 20.0;
const MAX_HZ: f64 = 20_000.0;
/// Points of the response curve, spread evenly on the log frequency axis.
const POINTS: usize = 64;
const COLOR: Color = Color::Green;

/// `cutoff` in Hz; `top` = y of the pass band (0 dB), just below the top of the chart.
pub(crate) fn cutoff_overlay(cutoff: f64, top: f64) -> [DataSet; 2] {
    let response = (0..POINTS)
        .map(|i| {
            let x = MIN_HZ.ln() + (MAX_HZ.ln() - MIN_HZ.ln()) * i as f64 / (POINTS - 1) as f64;
            (x, top + gain(x.exp(), cutoff).ln())
        })
        .collect();
    let line = vec![(cutoff.ln(), 0.0), (cutoff.ln(), top)];
    [
        DataSet::new(None, line, Marker::Braille, GraphType::Line, COLOR),
        DataSet::new(None, response, Marker::Braille, GraphType::Line, COLOR),
    ]
}

/// Chart title with a legend for the overlay in the overlay's color, e.g.
/// " Spectrum  ── lowpass 2.3 kHz ".
pub(crate) fn title(cutoff: Option<f32>) -> Line<'static> {
    let mut title = Line::from(" Spectrum ");
    if let Some(cutoff) = cutoff {
        let hz = if cutoff >= 1000.0 {
            format!("{:.1} kHz", cutoff / 1000.0)
        } else {
            format!("{cutoff:.0} Hz")
        };
        title.push_span(Span::styled(
            format!(" ── lowpass {hz} "),
            Style::default().fg(COLOR),
        ));
    }
    title
}

/// One-pole stages in the lowpass cascade. Must match `LOW_PASS_COUNT` in `dsp`.
const STAGES: i32 = 2;

/// Magnitude response of the lowpass: `STAGES` identical one-pole stages with the same
/// cutoff. 1 in the pass band, 0.707^`STAGES` at the cutoff (-6 dB for 2 stages), then
/// -6 dB x `STAGES` per octave.
fn gain(hz: f64, cutoff: f64) -> f64 {
    (1.0 / (1.0 + (hz / cutoff).powi(2)).sqrt()).powi(STAGES)
}
