// Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).
//! Stereo spectrum analyzer built on the vendored scope-tui spectroscope.

use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::symbols::Marker;
use ratatui::widgets::{Block, Chart, Widget};
use shared::Sample;
use std::collections::VecDeque;

use crate::cutoff_overlay::cutoff_overlay;
use crate::scope_tui::spectroscope::Spectroscope;
use crate::scope_tui::{DataSet, Dimension, DisplayMode, GraphConfig, SampleTape};

/// FFT length in samples. Frequency resolution = sample rate / FFT_SIZE
/// (about 23 Hz at 48 kHz). The audio buffer in `Ui` must hold at least this many samples.
pub const FFT_SIZE: usize = 2048;

/// Frequencies labeled under the spectrum; the chart's x axis is ln(Hz) from 20 Hz to 20 kHz.
const HZ_LABELS: [(f64, &str); 10] = [
    (20.0, "20"),
    (50.0, "50"),
    (100.0, "100"),
    (200.0, "200"),
    (500.0, "500"),
    (1_000.0, "1k"),
    (2_000.0, "2k"),
    (5_000.0, "5k"),
    (10_000.0, "10k"),
    (20_000.0, "20k Hz"),
];
const LABEL_STYLE: Style = Style::new().fg(Color::DarkGray);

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
    pub fn draw(&mut self, audio: &VecDeque<Sample>, cutoff: Option<f32>) -> SpectrumChart<'_> {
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
        let chart = Chart::new(self.datasets.iter().map(|x| x.into()).collect())
            .x_axis(self.spectroscope.axis(&self.graph, Dimension::X))
            .y_axis(self.spectroscope.axis(&self.graph, Dimension::Y))
            .legend_position(None);
        SpectrumChart { chart, block: None }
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

/// The spectrum chart with a row of frequency labels under it.
pub struct SpectrumChart<'a> {
    chart: Chart<'a>,
    block: Option<Block<'a>>,
}

impl<'a> SpectrumChart<'a> {
    pub fn block(mut self, block: Block<'a>) -> Self {
        self.block = Some(block);
        self
    }
}

impl Widget for SpectrumChart<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let inner = match self.block {
            Some(block) => {
                let inner = block.inner(area);
                block.render(area, buf);
                inner
            }
            None => area,
        };
        // labels in the last row inside the border
        let [plot, labels] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(inner);
        self.chart.render(plot, buf);
        if labels.width == 0 || labels.height == 0 {
            return;
        }

        let (low, high) = (20f64.ln(), 20_000f64.ln());
        let right = labels.right();
        // first column a label may start at; labels that would overlap are skipped
        let mut free = labels.x;
        for (hz, text) in HZ_LABELS {
            let width = text.len() as u16;
            let column = labels.x
                + (((hz.ln() - low) / (high - low)) * (labels.width - 1) as f64).round() as u16;
            // centered under its frequency, kept inside the row
            let start = column
                .saturating_sub(width / 2)
                .clamp(labels.x, right.saturating_sub(width));
            if start < free {
                continue;
            }
            buf.set_string(start, labels.y, text, LABEL_STYLE);
            free = start + width + 1;
        }
    }
}
