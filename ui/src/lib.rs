pub mod audio_buffer;
#[allow(dead_code)] // vendored from scope-tui, kept close to upstream
mod scope;

use std::collections::VecDeque;

use ratatui::Frame;
use ratatui::style::{Color, Style};
use ratatui::symbols::Marker;
use ratatui::widgets::Chart;

use scope::oscilloscope::Oscilloscope;
use scope::{Dimension, DisplayMode, GraphConfig, SampleTape};
use shared::Sample;

/// How many samples the scope shows across its width.
const WINDOW: usize = 1024;
const AUDIO_CAPACITY: usize = 2 * WINDOW;

pub struct Ui {
    audio_consumer: audio_buffer::Consumer,
    audio: VecDeque<Sample>,

    oscilloscope: Oscilloscope,
    graph: GraphConfig,
    tape: SampleTape,
}

impl Ui {
    pub fn new(audio_consumer: audio_buffer::Consumer) -> Self {
        Self {
            audio_consumer,
            // trigger on: periodic signals stand still on screen
            oscilloscope: Oscilloscope {
                triggering: true,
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
            audio: VecDeque::from(vec![Sample::default(); AUDIO_CAPACITY]),
            tape: vec![Vec::with_capacity(AUDIO_CAPACITY); 2], // left, right
        }
    }

    pub fn draw(&mut self, frame: &mut Frame) {
        self.pull_data();
        self.draw_oscilloscope(frame);
    }

    fn draw_oscilloscope(&mut self, frame: &mut Frame) {
        let datasets = self.oscilloscope.process(&self.graph, &self.tape);
        let chart = Chart::new(datasets.iter().map(|x| x.into()).collect())
            .x_axis(self.oscilloscope.axis(&self.graph, Dimension::X))
            .y_axis(self.oscilloscope.axis(&self.graph, Dimension::Y))
            .legend_position(None)
            .style(Style::default().bg(Color::Black));
        frame.render_widget(chart, frame.area());
    }

    fn pull_data(&mut self) {
        self.pull_audio();
    }

    fn pull_audio(&mut self) {
        while let Ok(s) = self.audio_consumer.0.pop() {
            self.audio.push_back(s);
        }
        let extra = self.audio.len().saturating_sub(AUDIO_CAPACITY);
        self.audio.drain(..extra); // we keep only the latest N samples

        // copy to oscilloscope
        self.tape[0].clear();
        self.tape[1].clear();
        self.tape[0].extend(self.audio.iter().map(|s| s.left as f64));
        self.tape[1].extend(self.audio.iter().map(|s| s.right as f64));
    }
}
