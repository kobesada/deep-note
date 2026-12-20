// Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).
//! VST3 / CLAP plugin (AU via clap-wrapper, see `au/`).
//!
//! Thin shell around the shared crates: audio comes from `dsp::Synth`, the GUI is the
//! same `ui::Ui` the terminal app uses, rendered into the plugin window through
//! egui_ratatui (ratatui -> soft_ratatui pixels -> egui texture).

use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};

use egui_ratatui::RataguiBackend;
use nice_plug::prelude::*;
use nice_plug_egui::{EguiSettings, EguiState, create_egui_editor};
use ratatui::Terminal;
use shared::midi::{MidiEvent, MidiMessage};
use soft_ratatui::embedded_graphics_unicodefonts::{
    mono_8x13_atlas, mono_8x13_bold_atlas, mono_8x13_italic_atlas,
};
use soft_ratatui::{EmbeddedGraphics, SoftBackend};

/// Initial window size in pixels; with the 8x13 font that is 100x36 terminal cells.
const WINDOW_SIZE: (u32, u32) = (800, 468);

pub struct SynthPlugin {
    params: Arc<SynthParams>,
    synth: dsp::Synth,
    /// Events of the current block, preallocated so `process` never allocates.
    midi_events: Vec<MidiEvent>,
    sample_rate: u32,
    scope_tx: ui::audio_buffer::Producer,
    /// Moved into `ui` when the editor opens for the first time.
    scope_rx: Option<ui::audio_buffer::Consumer>,
    telemetry_tx: ui::telemetry_buffer::Producer,
    /// Moved into `ui` together with `scope_rx`.
    telemetry_rx: Option<ui::telemetry_buffer::Consumer>,
    /// Created lazily by `editor` and kept alive when the window closes, so reopening
    /// the editor reuses it. Locked only by the GUI thread.
    ui: Arc<Mutex<Option<ui::Ui>>>,
}

#[derive(Params)]
pub struct SynthParams {
    /// Remembers the editor window size in the host project.
    #[persist = "editor-state"]
    editor_state: Arc<EguiState>,
}

impl Default for SynthPlugin {
    fn default() -> Self {
        let (scope_tx, scope_rx) = ui::audio_buffer::new_buffer(16_384);
        let (telemetry_tx, telemetry_rx) = ui::telemetry_buffer::new_buffer(256);
        Self {
            params: Arc::new(SynthParams {
                editor_state: EguiState::from_size(WINDOW_SIZE.0, WINDOW_SIZE.1),
            }),
            synth: dsp::Synth::default(),
            midi_events: Vec::with_capacity(1024),
            sample_rate: 48_000,
            scope_tx,
            scope_rx: Some(scope_rx),
            telemetry_tx,
            telemetry_rx: Some(telemetry_rx),
            ui: Arc::new(Mutex::new(None)),
        }
    }
}

/// Everything the editor keeps between frames.
struct EditorState {
    terminal: Terminal<RataguiBackend<EmbeddedGraphics>>,
    ui: Arc<Mutex<Option<ui::Ui>>>,
}

impl Plugin for SynthPlugin {
    const NAME: &'static str = "Deep Note";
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
        self.sample_rate = buffer_config.sample_rate as u32;
        self.synth.prepare(buffer_config.sample_rate);
        true
    }

    fn reset(&mut self) {
        self.synth.reset();
    }

    fn editor(&mut self, _executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        if let Ok(mut ui) = self.ui.lock()
            && ui.is_none()
        {
            *ui = Some(ui::Ui::new(
                self.scope_rx.take()?,
                self.telemetry_rx.take()?,
                self.sample_rate,
            ));
        }
        let soft = SoftBackend::<EmbeddedGraphics>::new(
            (WINDOW_SIZE.0 / 8) as u16,
            (WINDOW_SIZE.1 / 13) as u16,
            mono_8x13_atlas(),
            Some(mono_8x13_bold_atlas()),
            Some(mono_8x13_italic_atlas()),
        );
        let state = EditorState {
            terminal: Terminal::new(RataguiBackend::new("synth", soft)).ok()?,
            ui: self.ui.clone(),
        };
        create_egui_editor(
            self.params.editor_state.clone(),
            state,
            EguiSettings::default(),
            |_ctx, _queue, _state| {},
            |ui, _setter, _queue, state| {
                if let Ok(mut guard) = state.ui.lock()
                    && let Some(synth_ui) = guard.as_mut()
                {
                    let _ = state.terminal.draw(|f| synth_ui.draw(f));
                }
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
        let len = buffer.samples() as u32;
        self.midi_events.clear();
        while let Some(event) = context.next_event() {
            let message = match event {
                NoteEvent::NoteOn { note, velocity, .. } => MidiMessage::NoteOn { note, velocity },
                NoteEvent::NoteOff { note, .. } => MidiMessage::NoteOff { note },
                // host gives 0..1, the synth wants -1..1
                NoteEvent::MidiPitchBend { value, .. } => MidiMessage::PitchBend(value * 2.0 - 1.0),
                NoteEvent::MidiCC { cc, value, .. } => MidiMessage::ControlChange { cc, value },
                _ => continue,
            };
            // capacity is preallocated; dropping events beats allocating on the audio thread
            if self.midi_events.len() < self.midi_events.capacity() {
                self.midi_events.push(MidiEvent {
                    timing: event.timing().min(len.saturating_sub(1)),
                    message,
                });
            }
        }

        let [left, right] = buffer.as_slice() else {
            return ProcessStatus::Normal; // only the stereo layout is declared
        };
        self.synth.process(&self.midi_events, left, right);
        self.scope_tx.push(left, right);
        let synth = &self.synth;
        self.telemetry_tx
            .push(left.len(), self.sample_rate as f32, || {
                synth.get_telemetry()
            });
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
        ClapFeature::Stereo,
    ];
}

impl Vst3Plugin for SynthPlugin {
    const VST3_CLASS_ID: [u8; 16] = *b"KobesSynthPlugin";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}

nice_export_clap!(SynthPlugin);
nice_export_vst3!(SynthPlugin);
