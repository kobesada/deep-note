use ratatui::style::Color;
use ratatui::symbols::Marker;
use ratatui::widgets::Chart;
use shared::Sample;
use std::collections::VecDeque;

use crate::scope_tui::oscilloscope::Oscilloscope;
use crate::scope_tui::{DataSet, Dimension, DisplayMode, GraphConfig, SampleTape};

/// How many samples the scope shows across its width.
pub const WINDOW: usize = 1024;

pub struct OscilloscopeView {
    oscilloscope: Oscilloscope,
    graph: GraphConfig,
    tape: SampleTape,
    /// Kept here because the returned `Chart` borrows its data.
    datasets: Vec<DataSet>,
}

impl Default for OscilloscopeView {
    fn default() -> Self {
        Self::new()
    }
}

impl OscilloscopeView {
    pub fn new() -> Self {
        Self {
            oscilloscope: Oscilloscope {
                triggering: true, // periodic signals stand still on screen
                peaks: false,
                ..Oscilloscope::default()
            },
            graph: GraphConfig {
                samples: WINDOW as u32,
                scale: 1.0,
                marker_type: Marker::Braille,
                palette: vec![Color::Red, Color::Yellow], // left, right
                labels_color: Color::Cyan,
                axis_color: Color::DarkGray,
                ..GraphConfig::default()
            },
            // left, right
            tape: vec![
                Vec::with_capacity(2 * WINDOW),
                Vec::with_capacity(2 * WINDOW),
            ],
            datasets: Vec::new(),
        }
    }

    pub fn draw(&mut self, audio: &VecDeque<Sample>) -> Chart<'_> {
        self.update(audio);

        self.datasets = self.oscilloscope.process(&self.graph, &self.tape);
        Chart::new(self.datasets.iter().map(|x| x.into()).collect())
            .x_axis(self.oscilloscope.axis(&self.graph, Dimension::X))
            .y_axis(self.oscilloscope.axis(&self.graph, Dimension::Y))
            .legend_position(None)
    }

    fn update(&mut self, audio: &VecDeque<Sample>) {
        self.tape[0].clear();
        self.tape[1].clear();
        self.tape[0].extend(audio.iter().map(|s| s.left as f64));
        self.tape[1].extend(audio.iter().map(|s| s.right as f64));
    }
}
