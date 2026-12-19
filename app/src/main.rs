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

/// Raw 3-byte MIDI message from a midir callback to the audio callback.
type MidiQueue = Arc<ArrayQueue<[u8; 3]>>;

fn main() -> anyhow::Result<()> {
    let midi_queue: MidiQueue = Arc::new(ArrayQueue::new(1024));
    // connections must stay alive for the whole run
    let _midi = connect_all_midi_inputs(&midi_queue);

    let (scope_tx, scope_rx) = ui::audio_buffer::new_buffer(16_384);
    let (_stream, sample_rate) = start_audio(midi_queue, scope_tx)?;

    run_ui(ui::Ui::new(scope_rx, sample_rate))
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
    mut scope: ui::audio_buffer::Producer,
) -> anyhow::Result<(cpal::Stream, u32)> {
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
    let config = supported.config();
    let channels = config.channels as usize;
    let sample_rate = config.sample_rate;

    let mut synth = dsp::Synth::default();
    synth.prepare(sample_rate as f32);
    // allocated once here, never in the callback
    let mut left = vec![0.0f32; 4096];
    let mut right = vec![0.0f32; 4096];
    let mut events: Vec<shared::midi::MidiEvent> = Vec::with_capacity(midi.capacity());

    let stream = device.build_output_stream(
        config,
        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
            // live MIDI has no sample position, so everything lands at the block start
            events.clear();
            while let Some(bytes) = midi.pop() {
                if let Some(message) = shared::midi::MidiMessage::from_bytes(bytes) {
                    events.push(shared::midi::MidiEvent { timing: 0, message });
                }
            }
            let mut pending = events.as_slice();
            for frame_chunk in data.chunks_mut(left.len() * channels) {
                let frames = frame_chunk.len() / channels;
                let (l, r) = (&mut left[..frames], &mut right[..frames]);
                synth.process(pending, l, r);
                pending = &[]; // events belong to the first chunk only
                for (frame, (&l, &r)) in
                    frame_chunk.chunks_mut(channels).zip(l.iter().zip(r.iter()))
                {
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
                scope.push(l, r);
            }
        },
        // printing would garble the TUI
        |_err| {},
        None,
    )?;
    stream.play()?;
    Ok((stream, sample_rate))
}

fn run_ui(mut ui: ui::Ui) -> anyhow::Result<()> {
    let mut terminal = ratatui::init();
    let result = (|| -> anyhow::Result<()> {
        loop {
            terminal.draw(|f| ui.draw(f))?;
            if event::poll(Duration::from_millis(160))?         // ~60 fps; also the input poll interval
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
