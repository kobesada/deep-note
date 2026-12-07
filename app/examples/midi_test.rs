// Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).
//! MIDI test sender: plays middle C (C4, MIDI note 60) once per second.
//!
//! Creates a virtual MIDI output port called "Synth test" (CoreMIDI on macOS, ALSA on
//! Linux; not supported on Windows). Start this first, then the app - the app connects
//! to MIDI ports only at startup.
//!
//!     cargo run --example midi_test

use std::thread::sleep;
use std::time::Duration;

use midir::os::unix::VirtualOutput;

const NOTE: u8 = 60; // C4
const VELOCITY: u8 = 100;
const NOTE_ON: u8 = 0x90; // channel 1
const NOTE_OFF: u8 = 0x80;

fn main() -> anyhow::Result<()> {
    let output = midir::MidiOutput::new("synth-test")?;
    let mut port = output
        .create_virtual("Synth test")
        .map_err(|e| anyhow::anyhow!("cannot create virtual MIDI port: {e}"))?;
    println!("Virtual MIDI port \"Synth test\" is up. Now start the app. Ctrl+C to stop.");

    loop {
        port.send(&[NOTE_ON, NOTE, VELOCITY])?;
        println!("C4 on");
        sleep(Duration::from_millis(500));
        port.send(&[NOTE_OFF, NOTE, 0])?;
        sleep(Duration::from_millis(500));
    }
}
