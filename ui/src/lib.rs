// Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).
//! Shared UI - written once on top of ratatui widgets, independent of the backend.
//!
//! * the standalone app (`app`) draws it into the terminal via crossterm,
//! * the plugin (`plugin`) draws it into the plugin window via egui_ratatui.
//!
//! Frontends differ only in where events come from: each maps crossterm or egui keys
//! to a shared [`Action`] and calls [`UiState::apply`].

pub mod scope;
pub mod tap;

use std::collections::VecDeque;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Chart, LegendPosition, Paragraph};

use scope::oscilloscope::Oscilloscope;
use scope::{Dimension, DisplayMode, GraphConfig};

/// How many samples the scope shows across its width.
const WINDOW: usize = 1024;

/// Keyboard/mouse actions, shared by the terminal and the plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    ToggleTrigger,
}

pub struct UiState {
    osc: Oscilloscope,
    graph: GraphConfig,
    /// Latest samples (2x the window so the trigger has room to find an edge).
    history: VecDeque<f64>,
    tape: scope::SampleTape,
    note: Option<u8>,
}

impl Default for UiState {
    fn default() -> Self {
        Self::new()
    }
}

impl UiState {
    pub fn new() -> Self {
        // defaults as in scope-tui (cfg.rs); trigger on for a stable picture
        let graph = GraphConfig {
            samples: WINDOW as u32,
            initial_samples: WINDOW as u32,
            sampling_rate: 44_100,
            scale: 1.0,
            chunks: 1,
            scatter: false,
            references: true,
            show_ui: true,
            pause: false,
            marker_type: Marker::Braille,
            palette: vec![Color::Red, Color::Yellow, Color::Cyan, Color::Magenta],
            labels_color: Color::Cyan,
            axis_color: Color::DarkGray,
        };
        let osc = Oscilloscope {
            triggering: true,
            ..Oscilloscope::default()
        };
        Self {
            osc,
            graph,
            history: VecDeque::from(vec![0.0; 2 * WINDOW]),
            tape: vec![Vec::with_capacity(2 * WINDOW)],
            note: None,
        }
    }

    pub fn apply(&mut self, action: Action) {
        match action {
            Action::ToggleTrigger => self.osc.toggle_trigger(),
        }
    }

    /// Drains new samples from the audio thread. Call once per frame before `draw`.
    pub fn pull(&mut self, rx: &mut tap::ScopeRx) {
        self.note = rx.note();
        let n = rx.samples.slots();
        if let Ok(chunk) = rx.samples.read_chunk(n) {
            for s in chunk {
                self.history.push_back(s as f64);
            }
        }
        while self.history.len() > 2 * WINDOW {
            self.history.pop_front();
        }
        self.tape[0].clear();
        self.tape[0].extend(self.history.iter().copied());
    }
}

/// The whole UI. `info` = frontend-specific lines (MIDI ports, sample rate, ...).
pub fn draw(frame: &mut Frame, state: &mut UiState, info: &[String]) {
    // explicit background: "default" means the terminal's colour in a terminal,
    // but soft_ratatui (plugin) would paint it blue
    frame.render_widget(
        Block::new().style(Style::default().bg(Color::Black)),
        frame.area(),
    );

    let [header, chart_area, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(5),
        Constraint::Length(info.len() as u16 + 1),
    ])
    .areas(frame.area());

    let note = state
        .note
        .map(|n| format!("{} ({:.1} Hz)", dsp::note_name(n), dsp::midi_to_hz(n)))
        .unwrap_or_else(|| "---".into());
    frame.render_widget(
        Line::from(vec![
            Span::styled(
                format!("{}::synth  ", state.osc.mode_str()),
                Style::default()
                    .fg(state.graph.palette(0))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(format!("{}  ", state.osc.header(&state.graph))),
            Span::raw(format!("note: {note}")),
        ])
        .style(Style::default().fg(state.graph.labels_color)),
        header,
    );

    // chart assembled the same way as in scope-tui (app.rs)
    let mut datasets = Vec::new();
    if state.graph.references {
        datasets.append(&mut state.osc.references(&state.graph));
    }
    datasets.append(&mut state.osc.process(&state.graph, &state.tape));
    let chart = Chart::new(datasets.iter().map(|x| x.into()).collect())
        .x_axis(state.osc.axis(&state.graph, Dimension::X))
        .y_axis(state.osc.axis(&state.graph, Dimension::Y))
        .legend_position(Some(LegendPosition::TopRight))
        .style(Style::default().bg(Color::Black));
    frame.render_widget(chart, chart_area);

    let mut lines: Vec<Line> = info.iter().map(|s| Line::raw(s.as_str())).collect();
    lines.push(Line::styled(
        "[t] trigger",
        Style::default().fg(state.graph.axis_color),
    ));
    frame.render_widget(Paragraph::new(lines), footer);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn draws_scope_with_sine() {
        let (mut tx, mut rx) = tap::channel(16_384);
        let mut synth = dsp::Synth::new();
        synth.note_on(57, 1.0); // A3, 220 Hz
        let mut block = [0.0f32; 2048];
        synth.process(&mut block);
        tx.push(&block);
        tx.set_note(synth.current_note());

        let mut state = UiState::new();
        state.pull(&mut rx);
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        let info = vec!["test frontend".to_string()];
        terminal.draw(|f| draw(f, &mut state, &info)).unwrap();

        let text: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(text.contains("oscillo::synth"));
        assert!(text.contains("note: A3"));
        assert!(text.contains("test frontend"));
        // braille cells = the waveform got plotted
        assert!(
            text.chars()
                .filter(|c| ('\u{2801}'..='\u{28FF}').contains(c))
                .count()
                > 50
        );
    }
}
