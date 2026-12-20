// Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).
//! Standalone synth in the terminal.
//!
//! Threads:
//! * cpal audio callback - renders `dsp::Synth`, must never block,
//! * midir callbacks (one per MIDI port) - push note messages into a lock-free queue,
//! * main thread - the shared `ui` in the terminal. `q` / `Esc` quits.

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, bail};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_queue::ArrayQueue;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use shared::midi::{MidiEvent, MidiMessage};

/// Raw 3-byte MIDI message from a midir callback to the audio callback.
type MidiQueue = Arc<ArrayQueue<[u8; 3]>>;

fn main() -> anyhow::Result<()> {
    let midi_queue: MidiQueue = Arc::new(ArrayQueue::new(1024));
    // connections must stay alive for the whole run
    let _midi = connect_all_midi_inputs(&midi_queue);

    let (scope_tx, scope_rx) = ui::audio_buffer::new_buffer(16_384);
    let (telemetry_tx, telemetry_rx) = ui::telemetry_buffer::new_buffer(256);
    let (_stream, sample_rate) = start_audio(midi_queue, scope_tx, telemetry_tx)?;

    run_ui(ui::Ui::new(scope_rx, telemetry_rx, sample_rate))
}

/// Connects to every available MIDI input port.
fn connect_all_midi_inputs(queue: &MidiQueue) -> Vec<midir::MidiInputConnection<()>> {
    let mut connections = Vec::new();
    let Ok(probe) = midir::MidiInput::new("synth") else {
        return connections;
    };
    for port in probe.ports() {
        // `connect` consumes the MidiInput, so every port needs its own instance
        let Ok(input) = midir::MidiInput::new("synth") else {
            continue;
        };
        let queue = queue.clone();
        let callback = move |_stamp: u64, msg: &[u8], _: &mut ()| {
            if let [status, a, b] = *msg {
                // a full queue only happens if audio is stalled; dropping is fine then
                let _ = queue.push([status, a, b]);
            }
        };
        if let Ok(conn) = input.connect(&port, "synth-in", callback, ()) {
            connections.push(conn);
        }
    }
    connections
}

/// Opens the default output device and starts rendering. Returns the stream and its sample rate.
fn start_audio(
    midi: MidiQueue,
    scope: ui::audio_buffer::Producer,
    telemetry: ui::telemetry_buffer::Producer,
) -> anyhow::Result<(cpal::Stream, u32)> {
    let (device, config) = open_output()?;
    let sample_rate = config.sample_rate;
    let mut renderer = Renderer::new(midi, scope, telemetry, &config);

    let stream = device.build_output_stream(
        config,
        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| renderer.render(data),
        // printing would garble the TUI
        |_err| {},
        None,
    )?;
    stream.play()?;
    Ok((stream, sample_rate))
}

/// Default output device and its default config; only f32 samples are supported.
fn open_output() -> anyhow::Result<(cpal::Device, cpal::StreamConfig)> {
    let device = cpal::default_host()
        .default_output_device()
        .context("no audio output device")?;
    let supported = device.default_output_config()?;
    if supported.sample_format() != cpal::SampleFormat::F32 {
        bail!(
            "output sample format {:?} is not supported (expected f32)",
            supported.sample_format()
        );
    }
    Ok((device, supported.config()))
}

/// Everything the audio callback owns. Buffers are allocated once in `new`, never in `render`.
struct Renderer {
    synth: dsp::Synth,
    midi: MidiQueue,
    events: Vec<MidiEvent>,
    left: Vec<f32>,
    right: Vec<f32>,
    channels: usize,
    sample_rate: f32,
    scope: ui::audio_buffer::Producer,
    telemetry: ui::telemetry_buffer::Producer,
}

impl Renderer {
    /// Longest block the synth renders at once; longer device buffers are split.
    const MAX_BLOCK: usize = 4096;

    fn new(
        midi: MidiQueue,
        scope: ui::audio_buffer::Producer,
        telemetry: ui::telemetry_buffer::Producer,
        config: &cpal::StreamConfig,
    ) -> Self {
        let sample_rate = config.sample_rate as f32;
        let mut synth = dsp::Synth::default();
        synth.prepare(sample_rate);
        Self {
            synth,
            events: Vec::with_capacity(midi.capacity()),
            midi,
            left: vec![0.0; Self::MAX_BLOCK],
            right: vec![0.0; Self::MAX_BLOCK],
            channels: config.channels as usize,
            sample_rate,
            scope,
            telemetry,
        }
    }

    /// Fills one interleaved device buffer. Runs on the audio thread.
    fn render(&mut self, data: &mut [f32]) {
        self.collect_midi();
        let mut pending = self.events.as_slice();
        for chunk in data.chunks_mut(Self::MAX_BLOCK * self.channels) {
            let frames = chunk.len() / self.channels;
            let (left, right) = (&mut self.left[..frames], &mut self.right[..frames]);
            self.synth.process(pending, left, right);
            pending = &[]; // events belong to the first chunk only

            write_interleaved(chunk, self.channels, left, right);
            self.scope.push(left, right);
            let synth = &self.synth;
            self.telemetry
                .push(frames, self.sample_rate, || synth.get_telemetry());
        }
    }

    /// Moves the queued MIDI messages into `events`. Live MIDI has no sample position, so
    /// everything lands at the block start.
    fn collect_midi(&mut self) {
        self.events.clear();
        while let Some(bytes) = self.midi.pop() {
            if let Some(message) = MidiMessage::from_bytes(bytes) {
                self.events.push(MidiEvent { timing: 0, message });
            }
        }
    }
}

/// Writes the stereo signal into an interleaved device buffer: a mono device gets the
/// average, channels beyond the second get silence.
fn write_interleaved(output: &mut [f32], channels: usize, left: &[f32], right: &[f32]) {
    for (frame, (&l, &r)) in output.chunks_mut(channels).zip(left.iter().zip(right)) {
        match frame {
            [mono] => *mono = 0.5 * (l + r),
            [fl, fr, rest @ ..] => {
                *fl = l;
                *fr = r;
                rest.fill(0.0);
            }
            [] => {}
        }
    }
}

fn run_ui(mut ui: ui::Ui) -> anyhow::Result<()> {
    let mut terminal = ratatui::init();
    let result = (|| -> anyhow::Result<()> {
        loop {
            terminal.draw(|f| ui.draw(f))?;
            if event::poll(Duration::from_millis(60))?         // ~60 fps; also the input poll interval
                && let Event::Key(key) = event::read()?
                && key.kind == KeyEventKind::Press
                && matches!(key.code, KeyCode::Char('q') | KeyCode::Esc)
            {
                return Ok(());
            }
        }
    })();
    ratatui::restore();
    result
}
