// Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).
//! Standalone synth in the terminal.
//!
//! Threads:
//! * cpal audio callback - renders `dsp::Synth`, must never block,
//! * midir callbacks (one per MIDI port) - push note messages into a lock-free queue,
//! * main thread - ratatui UI in the terminal (shared `ui::draw`).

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
    let (_midi_connections, midi_names) = connect_all_midi_inputs(&midi_queue);

    let (scope_tx, mut scope_rx) = ui::tap::channel(16_384);
    let (_stream, output_info) = start_audio(midi_queue, scope_tx)?;

    let mut info = vec![output_info];
    info.push(if midi_names.is_empty() {
        "MIDI: no input ports found - connect a keyboard and restart".into()
    } else {
        format!("MIDI: {}", midi_names.join(", "))
    });
    info.push("[q] quit".into());

    run_ui(&mut scope_rx, &info)
}

/// Connects to every available MIDI input port. Returns the connections and port names.
fn connect_all_midi_inputs(
    queue: &MidiQueue,
) -> (Vec<midir::MidiInputConnection<()>>, Vec<String>) {
    let mut connections = Vec::new();
    let mut names = Vec::new();
    let Ok(probe) = midir::MidiInput::new("synth") else {
        return (connections, names);
    };
    for port in probe.ports() {
        // `connect` consumes the MidiInput, so every port needs its own instance
        let Ok(input) = midir::MidiInput::new("synth") else {
            continue;
        };
        let name = input.port_name(&port).unwrap_or_else(|_| "?".into());
        let queue = queue.clone();
        let callback = move |_stamp: u64, msg: &[u8], _: &mut ()| {
            if let [status, a, b] = *msg {
                // a full queue only happens if audio is stalled; dropping is fine then
                let _ = queue.push([status, a, b]);
            }
        };
        if let Ok(conn) = input.connect(&port, "synth-in", callback, ()) {
            connections.push(conn);
            names.push(name);
        }
    }
    (connections, names)
}

/// Opens the default output device and starts rendering. Returns the stream and a status line.
fn start_audio(
    midi: MidiQueue,
    mut scope: ui::tap::ScopeTx,
) -> anyhow::Result<(cpal::Stream, String)> {
    let host = cpal::default_host();
    let device = host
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
    let name = device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| "default output".into());

    let mut synth = dsp::Synth::new();
    synth.prepare(sample_rate as f32);
    // allocated once here, never in the callback
    let mut mono = vec![0.0f32; 4096];

    let stream = device.build_output_stream(
        config,
        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
            while let Some([status, note, velocity]) = midi.pop() {
                match status & 0xF0 {
                    0x90 if velocity > 0 => synth.note_on(note, velocity as f32 / 127.0),
                    0x80 | 0x90 => synth.note_off(note),
                    _ => {}
                }
            }
            for frame_chunk in data.chunks_mut(mono.len() * channels) {
                let frames = frame_chunk.len() / channels;
                let block = &mut mono[..frames];
                synth.process(block);
                for (frame, &s) in frame_chunk.chunks_mut(channels).zip(block.iter()) {
                    frame.fill(s);
                }
                scope.push(block);
            }
            scope.set_note(synth.current_note());
        },
        // printing would garble the TUI; a real app could surface this in the UI
        |_err| {},
        None,
    )?;
    stream.play()?;
    Ok((
        stream,
        format!("Output: {name} @ {sample_rate} Hz, {channels} ch"),
    ))
}

fn run_ui(scope_rx: &mut ui::tap::ScopeRx, info: &[String]) -> anyhow::Result<()> {
    let mut terminal = ratatui::init();
    let mut state = ui::UiState::new();
    let result = (|| -> anyhow::Result<()> {
        loop {
            state.pull(scope_rx);
            terminal.draw(|f| ui::draw(f, &mut state, info))?;
            // ~60 fps; also the input poll interval
            if event::poll(Duration::from_millis(16))?
                && let Event::Key(key) = event::read()?
                && key.kind == KeyEventKind::Press
            {
                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                    KeyCode::Char('t') => state.apply(ui::Action::ToggleTrigger),
                    _ => {}
                }
            }
        }
    })();
    ratatui::restore();
    result
}
