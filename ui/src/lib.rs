pub mod audio_buffer;
pub mod oscilloscope_view;
pub mod spectroscope_view;

mod scope_tui;

use std::collections::VecDeque;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::widgets::Block;
use shared::Sample;

use crate::spectroscope_view::SpectroscopeView;
use oscilloscope_view::{OscilloscopeView, WINDOW};

pub struct Ui {
    audio_consumer: audio_buffer::Consumer,
    audio: VecDeque<Sample>,

    oscilloscope: OscilloscopeView,
    spectroscope: SpectroscopeView,
}

impl Ui {
    pub fn new(audio_consumer: audio_buffer::Consumer, sample_rate: u32) -> Self {
        Self {
            audio_consumer,
            audio: VecDeque::new(),
            oscilloscope: OscilloscopeView::new(),
            spectroscope: SpectroscopeView::new(sample_rate),
        }
    }

    pub fn draw(&mut self, frame: &mut Frame) {
        self.pull_data();

        let [top, bottom] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(15)]).areas(frame.area());


        //top
        let [_top_left, top_right] =
            Layout::horizontal([Constraint::Ratio(2, 3), Constraint::Ratio(1, 3)]).areas(top);

        let [_, _] =
            Layout::vertical([Constraint::Ratio(2, 3), Constraint::Ratio(1, 3)])
                .areas(top_right);


        //bottom
        let [oscilloscope_card, spectroscope_card] =
            Layout::horizontal([Constraint::Ratio(1, 3), Constraint::Ratio(2, 3)]).areas(bottom);

        frame.render_widget(
            self.oscilloscope
                .draw(&self.audio)
                .block(Block::bordered().title(" Oscilloscope ")),
            oscilloscope_card,
        );
        frame.render_widget(
            self.spectroscope
                .draw(&self.audio)
                .block(Block::bordered().title(" Spectrum ")),
            spectroscope_card,
        );
    }

    fn pull_data(&mut self) {
        self.pull_audio();
    }

    fn pull_audio(&mut self) {
        while let Ok(s) = self.audio_consumer.0.pop() {
            self.audio.push_back(s);
        }
        let extra = self.audio.len().saturating_sub(2 * WINDOW);
        self.audio.drain(..extra); // we keep only the latest N samples
    }
}
