# Deep Note

A MIDI synthesizer plugin inspired by the THX Deep Note: the famous sound that starts as a cloud of wandering tones and slowly converges into one huge chord.

Hold a chord on your MIDI keyboard and use the **mod wheel**:

- **wheel at the top**: the notes wander in a dense, buzzing cluster
- **move the wheel down**: the notes glide into the chord you are holding, the highest ones last, and the sound opens up

It works as a plugin in your music software (AU, VST3 and CLAP) and as a standalone terminal app. Both show live visuals: the pitch of every oscillator, the envelope, an oscilloscope and a spectrum.

Made in Rust as a semester project for the SYN (Synthesizers) course.

![The plugin in Logic Pro playing D and A: the cluster converges into the chord](docs/deep-note.gif)

🔊 **[Listen to the demo (deep-note.wav)](docs/deep-note.wav)**:

## Install

Download the zip from **Releases** and unzip it. Use the format your music software supports:

| file | format |
|------|--------|
| `Deep Note.component` | Audio Unit (macOS: Logic Pro, GarageBand) |
| `Deep Note.vst3` | VST3 (Ableton Live, Cubase, FL Studio, Reaper…) |
| `Deep Note.clap` | CLAP (Bitwig, Reaper…) |

Copy the files into the plugin folders:

| | AU | VST3 | CLAP |
|-|----|------|------|
| macOS | `~/Library/Audio/Plug-Ins/Components` | `~/Library/Audio/Plug-Ins/VST3` | `~/Library/Audio/Plug-Ins/CLAP` |
| Windows | | `C:\Program Files\Common Files\VST3` | `C:\Program Files\Common Files\CLAP` |
| Linux | | `~/.vst3` | `~/.clap` |

On macOS the plugin is not notarized by Apple, so remove the download quarantine:

```bash
xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/*/"Deep Note".*
```

Restart your music software and add **Deep Note** (by Kobes) to an instrument track. The macOS build runs on both Intel and Apple Silicon Macs.

## How to play it

1. Push the mod wheel all the way **up**.
2. Hold one to five keys: you hear a wandering cluster.
3. Slowly move the wheel **down**: the tones glide into your chord.

Every key plays 15 sawtooth oscillators over five octaves. Up to five keys sound at once; a sixth replaces the oldest.

## Build from source

### macOS

Install [Homebrew](https://brew.sh) if you do not have it:

```bash
/bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"
```

Install the Xcode command line tools, Rust (via `rustup`) and CMake:

```bash
xcode-select --install
```

```bash
brew install rustup cmake
```

`rustup` from Homebrew is not on the PATH by default. Add it, reopen the terminal and install both Mac targets:

```bash
echo 'export PATH="$(brew --prefix rustup)/bin:$PATH"' >> ~/.zshrc
```

```bash
rustup default stable && rustup target add x86_64-apple-darwin aarch64-apple-darwin
```

Then build in the project folder. The universal (Intel + Apple Silicon) bundles end up in `target/bundled/`:

```bash
./build.sh
```

### Windows and Linux

With Rust from [rustup.rs](https://rustup.rs), build the VST3 and CLAP plugins into `target/bundled/` (Linux needs the ALSA and X11 dev packages; only macOS is tested):

```bash
cargo xtask bundle synth_plugin --release
```

## Standalone terminal app

Plug in a MIDI keyboard and run:

```bash
cargo run --release
```

Without a keyboard, start the test script first; it plays the Deep Note gesture over a virtual MIDI port (macOS and Linux), and then start the app in a second terminal:

```bash
cargo run --release --example midi_test
```

## How it works

```mermaid
flowchart TB
    KEYS[/"🎹 Keys<br/>NoteOn / NoteOff · up to 5 notes"/]
    WHEEL[/"🎛️ Mod wheel · CC 1<br/>top = cluster · bottom = chord"/]

    WHEEL --> SMOOTH["Inverted · smoothing"]
    SMOOTH --> T(("t<br/>0 = cluster<br/>1 = chord"))

    KEYS --> ALLOC{{"Voice allocation<br/>1 voice per key"}}

    subgraph VOICE["🔊 Voice · one per key"]
        direction TB
        OCT["5 octaves<br/>−2 · −1 · 0 · +1 · +2"]
        SUB["3 sub-oscillators per octave<br/>saw · random phase · small detune"]
        PITCH["Pitch glide in semitones<br/>target note ⟷ random 200–400 Hz<br/>higher octaves arrive later · ease-in-out"]
        PAN["Random stereo pan"]
        ADSR["ADSR envelope"]
        OCT --> SUB --> PITCH --> PAN --> ADSR
    end

    ALLOC --> OCT
    ADSR --> MIX["Σ Sum of all voices<br/>1/√N normalization"]

    subgraph FX["✨ Master chain"]
        direction TB
        LPF["Lowpass filter · 2 one-pole stages per channel, 12 dB/oct<br/>opens 300 Hz → 18 kHz as t grows"]
        CLIP["Output gain + tanh soft clip<br/>keeps peaks below ±1"]
        LPF --> CLIP
    end

    MIX --> LPF
    CLIP --> OUT[\"🔈 Stereo out · left / right"\]

    T -. pitch .-> PITCH
    T -. cutoff .-> LPF

    classDef input fill:#1e3a5f,stroke:#4ea1ff,color:#e6f1ff,stroke-width:2px
    classDef control fill:#4a2a00,stroke:#ffb347,color:#fff3e0,stroke-width:2px
    classDef voice fill:#103b2c,stroke:#3ddc97,color:#e8fff5
    classDef fx fill:#3b1d4a,stroke:#c77dff,color:#f7ecff
    classDef output fill:#5c1a1a,stroke:#ff6b6b,color:#ffecec,stroke-width:2px

    class KEYS,WHEEL input
    class SMOOTH,T control
    class ALLOC,OCT,SUB,PITCH,PAN,ADSR,MIX voice
    class LPF,CLIP fx
    class OUT output

    style VOICE fill:#0b241b,stroke:#3ddc97,color:#3ddc97
    style FX fill:#22112b,stroke:#c77dff,color:#c77dff
    linkStyle 12,13 stroke:#ffb347,stroke-width:2px
```

## Project structure

The project is a Rust workspace with several crates (packages):

| crate    | what it is | author |
|----------|------------|--------|
| `shared` | types used by more crates: stereo `Sample`, MIDI decoding (`MidiMessage`, `pitch_to_hz`), ADSR settings, `Telemetry` snapshot for the UI, voice / oscillator counts | Adam Kobes + Claude |
| `dsp`    | sound generation, no I/O and no UI: `Synth` with voice allocation, saw oscillators gliding between cluster and chord, ADSR envelope, smoothed and inverted mod wheel, 12 dB/oct lowpass, output soft clip | Adam Kobes |
| `ui`     | ratatui UI shared by the app and the plugin: oscillator pitch over time, ADSR envelope, oscilloscope, spectrum with the lowpass curve; lock-free audio and telemetry queues from the audio thread (scope views vendored from [scope-tui](https://github.com/alemidev/scope-tui), MIT) | Claude + Adam Kobes |
| `app`    | standalone terminal app: audio out via cpal, MIDI in from every port via midir; `examples/midi_test.rs` plays the Deep Note gesture over a virtual MIDI port | Claude |
| `plugin` | VST3 / CLAP plugin (nice-plug), draws the same ui in the plugin window via egui_ratatui | Claude |
| `xtask`  | plugin bundling (`cargo xtask bundle`) | Claude |
| `au/`    | AU wrapper around the CLAP build (clap-wrapper, CMake), built by `build.sh` | Claude |

## Credits

- The oscilloscope and spectrum views are adapted from [scope-tui](https://github.com/alemidev/scope-tui) by alemi.dev, MIT license (see `ui/src/scope_tui/LICENSE-scope-tui`).
- Inspired by the THX Deep Note by Dr. James A. Moorer.

## License

[MIT](LICENSE)
