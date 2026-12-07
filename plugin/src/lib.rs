// Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).
//! VST3 / CLAP plugin (AU via clap-wrapper, see `au/`).
//!
//! Thin shell around the shared crates: audio comes from `dsp::Synth`, the GUI is the
//! same `ui::draw` the terminal app uses, rendered into the plugin window through
//! egui_ratatui (ratatui -> soft_ratatui pixels -> egui texture).

use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};

use egui_ratatui::RataguiBackend;
use nice_plug::prelude::*;
use nice_plug_egui::{EguiSettings, EguiState, create_egui_editor};
use ratatui::Terminal;
use soft_ratatui::embedded_graphics_unicodefonts::{
    mono_8x13_atlas, mono_8x13_bold_atlas, mono_8x13_italic_atlas,
};
use soft_ratatui::{EmbeddedGraphics, SoftBackend};

/// Initial window size in pixels; with the 8x13 font that is 100x36 terminal cells.
const WINDOW_SIZE: (u32, u32) = (800, 468);

pub struct SynthPlugin {
    params: Arc<SynthParams>,
    synth: dsp::Synth,
    scope_tx: ui::tap::ScopeTx,
    /// Locked only by the GUI thread (the audio thread only touches `scope_tx`).
    scope_rx: Arc<Mutex<ui::tap::ScopeRx>>,
}

#[derive(Params)]
pub struct SynthParams {
    /// Remembers the editor window size in the host project.
    #[persist = "editor-state"]
    editor_state: Arc<EguiState>,
}

impl Default for SynthPlugin {
    fn default() -> Self {
        let (scope_tx, scope_rx) = ui::tap::channel(16_384);
        Self {
            params: Arc::new(SynthParams {
                editor_state: EguiState::from_size(WINDOW_SIZE.0, WINDOW_SIZE.1),
            }),
            synth: dsp::Synth::new(),
            scope_tx,
            scope_rx: Arc::new(Mutex::new(scope_rx)),
        }
    }
}

/// Everything the editor keeps between frames.
struct EditorState {
    terminal: Terminal<RataguiBackend<EmbeddedGraphics>>,
    ui: ui::UiState,
    scope_rx: Arc<Mutex<ui::tap::ScopeRx>>,
    info: Vec<String>,
}

impl Plugin for SynthPlugin {
    const NAME: &'static str = "Synth";
    const VENDOR: &'static str = "Kobes";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    // generator: no audio input, stereo output
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];
    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn initialize(
        &mut self,
        _layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        self.synth.prepare(buffer_config.sample_rate);
        true
    }

    fn reset(&mut self) {
        self.synth.reset();
    }

    fn editor(&mut self, _executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        let soft = SoftBackend::<EmbeddedGraphics>::new(
            (WINDOW_SIZE.0 / 8) as u16,
            (WINDOW_SIZE.1 / 13) as u16,
            mono_8x13_atlas(),
            Some(mono_8x13_bold_atlas()),
            Some(mono_8x13_italic_atlas()),
        );
        let state = EditorState {
            terminal: Terminal::new(RataguiBackend::new("synth", soft)).ok()?,
            ui: ui::UiState::new(),
            scope_rx: self.scope_rx.clone(),
            info: vec!["MIDI: from host".into()],
        };
        create_egui_editor(
            self.params.editor_state.clone(),
            state,
            EguiSettings::default(),
            |_ctx, _queue, _state| {},
            |ui, _setter, _queue, state| {
                if let Ok(mut rx) = state.scope_rx.lock() {
                    state.ui.pull(&mut rx);
                }
                // same key mapping as the terminal app
                if ui.input(|i| i.key_pressed(egui::Key::T)) {
                    state.ui.apply(::ui::Action::ToggleTrigger);
                }
                let (ui_state, info) = (&mut state.ui, &state.info);
                let _ = state.terminal.draw(|f| ::ui::draw(f, ui_state, info));
                ui.add(state.terminal.backend_mut());
                // the scope is animated: keep redrawing
                ui.ctx().request_repaint();
            },
        )
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let len = buffer.samples();
        let channels = buffer.as_slice();
        let mut pos = 0;
        let mut next = context.next_event();
        loop {
            // render up to the next MIDI event so notes start sample-accurately
            let end = next
                .as_ref()
                .map_or(len, |e| (e.timing() as usize).min(len));
            if end > pos {
                let (first, rest) = channels.split_first_mut().expect("stereo output");
                let block = &mut first[pos..end];
                self.synth.process(block);
                for ch in rest.iter_mut() {
                    ch[pos..end].copy_from_slice(block);
                }
                self.scope_tx.push(block);
                pos = end;
            }
            match next {
                Some(NoteEvent::NoteOn { note, velocity, .. }) => {
                    self.synth.note_on(note, velocity)
                }
                Some(NoteEvent::NoteOff { note, .. }) => self.synth.note_off(note),
                Some(_) => {}
                None => break,
            }
            next = context.next_event();
        }
        self.scope_tx.set_note(self.synth.current_note());
        ProcessStatus::Normal
    }
}

impl ClapPlugin for SynthPlugin {
    const CLAP_ID: &'static str = "cz.kobes.synth";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Semester project synth (SYN)");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Synthesizer,
        ClapFeature::Mono,
    ];
}

impl Vst3Plugin for SynthPlugin {
    const VST3_CLASS_ID: [u8; 16] = *b"KobesSynthPlugin";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}

nice_export_clap!(SynthPlugin);
nice_export_vst3!(SynthPlugin);
