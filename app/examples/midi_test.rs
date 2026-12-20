// Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).
//! MIDI test sender: plays the Deep Note-like gesture in a loop.
//!
//! 1. Mod wheel to the top (127), then holds D3 + A3 (the random cluster).
//! 2. Slowly turns the mod wheel (CC1) down to 0 (the cluster converges to the chord).
//! 3. Holds the chord, releases the notes and waits for the release tail.
//!
//! Creates a virtual MIDI output port called "Synth test" (CoreMIDI on macOS, ALSA on
//! Linux; not supported on Windows). Start this first, then the app - the app connects
//! to MIDI ports only at startup.
//!
//!     cargo run --example midi_test

use std::thread::sleep;
use std::time::Duration;

use midir::os::unix::VirtualOutput;

/// D3 and A3; every voice adds two octaves below and above.
const NOTES: [u8; 2] = [50, 57];
const VELOCITY: u8 = 100;

const NOTE_ON: u8 = 0x90; // channel 1
const NOTE_OFF: u8 = 0x80;
const CONTROL_CHANGE: u8 = 0xB0;
const MOD_WHEEL: u8 = 1;

/// How long the cluster sounds before the wheel starts moving.
const CLUSTER_TIME: Duration = Duration::from_secs(3);
/// How long the wheel takes from 127 down to 0.
const SWEEP_TIME: Duration = Duration::from_secs(10);
/// How long the final chord is held.
const CHORD_TIME: Duration = Duration::from_secs(5);
/// Silence after note off, so the release tail can fade out.
const TAIL_TIME: Duration = Duration::from_secs(3);

fn main() -> anyhow::Result<()> {
    let output = midir::MidiOutput::new("synth-test")?;
    let mut port = output
        .create_virtual("Synth test")
        .map_err(|e| anyhow::anyhow!("cannot create virtual MIDI port: {e}"))?;
    println!("Virtual MIDI port \"Synth test\" is up. Now start the app. Ctrl+C to stop.");

    loop {
        port.send(&[CONTROL_CHANGE, MOD_WHEEL, 127])?;
        for note in NOTES {
            port.send(&[NOTE_ON, note, VELOCITY])?;
        }
        println!("cluster");
        sleep(CLUSTER_TIME);

        println!("sweep");
        let step = SWEEP_TIME / 127;
        for value in (0..127).rev() {
            port.send(&[CONTROL_CHANGE, MOD_WHEEL, value])?;
            sleep(step);
        }

        println!("chord");
        sleep(CHORD_TIME);

        for note in NOTES {
            port.send(&[NOTE_OFF, note, 0])?;
        }
        println!("release");
        sleep(TAIL_TIME);
    }
}
