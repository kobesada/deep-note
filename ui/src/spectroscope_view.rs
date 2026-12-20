// Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).
//! Stereo spectrum analyzer built on the vendored scope-tui spectroscope.

use ratatui::style::Color;
use ratatui::symbols::Marker;
use ratatui::widgets::Chart;
use shared::Sample;
use std::collections::VecDeque;

use crate::cutoff_overlay::cutoff_overlay;
use crate::scope_tui::spectroscope::Spectroscope;
use crate::scope_tui::{DataSet, Dimension, DisplayMode, GraphConfig, SampleTape};

/// FFT length in samples. Frequency resolution = sample rate / FFT_SIZE
/// (about 23 Hz at 48 kHz). The audio buffer in `Ui` must hold at least this many samples.
pub const FFT_SIZE: usize = 2048;

/// y of the lowpass pass band in the spectroscope's units (the chart is 0..7.5 high).
const CUTOFF_TOP: f64 = 6.5;

pub struct SpectroscopeView {
    spectroscope: Spectroscope,
    graph: GraphConfig,
    tape: SampleTape,
    /// Kept here because the returned `Chart` borrows its data.
    datasets: Vec<DataSet>,
}

impl SpectroscopeView {
    /// `sample_rate` of the audio, needed to put the bins at the right frequencies.
    pub fn new(sample_rate: u32) -> Self {
        Self {
            spectroscope: Spectroscope {
                sampling_rate: sample_rate,
                buffer_size: FFT_SIZE as u32,
                // scope-tui averages consecutive non-overlapping buffers; we get an
                // overlapping window every frame, so averaging would smear it
                average: 1,
                buf: Vec::new(),
                window: true, // Hann window, less spectral leakage
                log_y: true,
                phase_diff: false,
            },
            graph: GraphConfig {
                // x axis spans 20 Hz .. 20 kHz when samples == initial_samples * chunks
                samples: FFT_SIZE as u32,
                initial_samples: FFT_SIZE as u32,
                chunks: 1,
                scale: 1.0,
                marker_type: Marker::Braille,
                palette: vec![Color::Red, Color::Yellow], // left, right
                labels_color: Color::Cyan,
                axis_color: Color::DarkGray,
                ..GraphConfig::default()
            },
            tape: vec![Vec::with_capacity(FFT_SIZE), Vec::with_capacity(FFT_SIZE)],
            datasets: Vec::new(),
        }
    }

    /// `cutoff` = lowpass cutoff in Hz to draw over the spectrum, `None` to hide it.
    pub fn draw(&mut self, audio: &VecDeque<Sample>, cutoff: Option<f32>) -> Chart<'_> {
        self.update(audio);

        // frequency grid lines (20 Hz, 30 Hz, ... 20 kHz) under the spectrum
        self.datasets = self.spectroscope.references(&self.graph);
        let mut spectrum = self.spectroscope.process(&self.graph, &self.tape);
        self.datasets.append(&mut spectrum);
        // over the spectrum, so the curve stays visible
        if let Some(cutoff) = cutoff {
            self.datasets
                .extend(cutoff_overlay(cutoff as f64, CUTOFF_TOP * self.graph.scale));
        }
        Chart::new(self.datasets.iter().map(|x| x.into()).collect())
            .x_axis(self.spectroscope.axis(&self.graph, Dimension::X))
            .y_axis(self.spectroscope.axis(&self.graph, Dimension::Y))
            .legend_position(None)
    }

    /// Fills the tape with exactly `FFT_SIZE` latest samples per channel. The FFT needs
    /// that exact length, so missing samples (e.g. right after start) are zeros.
    fn update(&mut self, audio: &VecDeque<Sample>) {
        let latest = audio.iter().skip(audio.len().saturating_sub(FFT_SIZE));
        let padding = FFT_SIZE.saturating_sub(audio.len());
        for ch in self.tape.iter_mut() {
            ch.clear();
            ch.resize(padding, 0.0);
        }
        for s in latest {
            self.tape[0].push(s.left as f64);
            self.tape[1].push(s.right as f64);
        }
    }
}
