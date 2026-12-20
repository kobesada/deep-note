pub mod audio_buffer;
mod cutoff_overlay;
pub mod envelope_view;
pub mod oscilloscope_view;
pub mod pitch_view;
pub mod spectroscope_view;
pub mod telemetry_buffer;

mod scope_tui;

use std::collections::VecDeque;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::widgets::Block;
use shared::Sample;
use shared::telemetry::Telemetry;

use crate::envelope_view::EnvelopeView;
use crate::pitch_view::PitchView;
use crate::spectroscope_view::SpectroscopeView;
use oscilloscope_view::{OscilloscopeView, WINDOW};

/// Telemetry snapshots kept for the time plots: 10 s.
const TELEMETRY_HISTORY: usize = 10 * telemetry_buffer::RATE as usize;

pub struct Ui {
    audio_consumer: audio_buffer::Consumer,
    audio: VecDeque<Sample>,

    telemetry_consumer: telemetry_buffer::Consumer,
    telemetry: VecDeque<Telemetry>,

    pitch: PitchView,
    envelope: EnvelopeView,
    oscilloscope: OscilloscopeView,
    spectroscope: SpectroscopeView,
}

impl Ui {
    pub fn new(
        audio_consumer: audio_buffer::Consumer,
        telemetry_consumer: telemetry_buffer::Consumer,
        sample_rate: u32,
    ) -> Self {
        Self {
            audio_consumer,
            audio: VecDeque::new(),
            telemetry_consumer,
            telemetry: VecDeque::with_capacity(TELEMETRY_HISTORY),
            pitch: PitchView::new(),
            envelope: EnvelopeView::new(),
            oscilloscope: OscilloscopeView::new(),
            spectroscope: SpectroscopeView::new(sample_rate),
        }
    }

    pub fn draw(&mut self, frame: &mut Frame) {
        self.pull_data();

        let [top, spectroscope_card] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(20)]).areas(frame.area());

        // one empty column between side by side cards: a cell is about half as wide as it is
        // high, so this matches the gap between stacked cards
        let [pitch_card, right] =
            Layout::horizontal([Constraint::Ratio(2, 3), Constraint::Ratio(1, 3)])
                .spacing(1)
                .areas(top);

        let [oscilloscope_card, envelope_card] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(15)]).areas(right);

        let latest = self.telemetry.back();
        frame.render_widget(
            self.envelope
                .draw(latest)
                .block(Block::bordered().title(EnvelopeView::title(latest))),
            envelope_card,
        );
        frame.render_widget(
            self.pitch
                .draw(&self.telemetry, TELEMETRY_HISTORY as f64 / telemetry_buffer::RATE as f64)
                .block(Block::bordered().title(" Oscillator pitch ")),
            pitch_card,
        );
        frame.render_widget(
            self.oscilloscope
                .draw(&self.audio)
                .block(Block::bordered().title(" Oscilloscope ")),
            oscilloscope_card,
        );
        frame.render_widget(
            self.spectroscope
                .draw(&self.audio, latest.map(|t| t.cutoff))
                .block(Block::bordered().title(cutoff_overlay::title(latest.map(|t| t.cutoff)))),
            spectroscope_card,
        );
    }

    fn pull_data(&mut self) {
        self.pull_audio();
        self.pull_telemetry();
    }

    fn pull_audio(&mut self) {
        while let Ok(s) = self.audio_consumer.0.pop() {
            self.audio.push_back(s);
        }
        let extra = self.audio.len().saturating_sub(2 * WINDOW);
        self.audio.drain(..extra); // we keep only the latest N samples
    }

    fn pull_telemetry(&mut self) {
        while let Ok(snapshot) = self.telemetry_consumer.0.pop() {
            if self.telemetry.len() == TELEMETRY_HISTORY {
                self.telemetry.pop_front();
            }
            self.telemetry.push_back(snapshot);
        }
    }
}
