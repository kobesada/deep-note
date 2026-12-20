# Synth

MIDI synthesizer in Rust for the SYN course, inspired by the THX Deep Note. It runs in the terminal and as a VST3 / CLAP / AU. The keys set the target chord. With the mod wheel at the top the notes wander in a cluster; turning the wheel down lets them converge into the chord, the highest ones last.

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

## Usage

Standalone app (plug in the MIDI keyboard first).

```bash
cargo run --release
```

To build the plugins into `target/bundled/`, run the script below. It needs CMake and the Xcode command line tools.

```bash
./build.sh
```

To build only VST3 and CLAP (no CMake needed, works on any OS):

```bash
cargo xtask bundle synth_plugin --release
```

## Crates

| crate    | what it is | author |
|----------|------------|--------|
| `shared` | types used by more crates: stereo `Sample`, MIDI decoding (`MidiMessage`, `pitch_to_hz`), ADSR settings, `Telemetry` snapshot for the UI, voice / oscillator counts | Adam Kobes + Claude |
| `dsp`    | sound generation, no I/O and no UI: `Synth` with voice allocation, saw oscillators gliding between cluster and chord, ADSR envelope, smoothed and inverted mod wheel, 12 dB/oct lowpass, output soft clip | Adam Kobes |
| `ui`     | ratatui UI shared by the app and the plugin: oscillator pitch over time, ADSR envelope, oscilloscope, spectrum with the lowpass curve; lock-free audio and telemetry queues from the audio thread (scope views vendored from [scope-tui](https://github.com/alemidev/scope-tui), MIT) | Claude + Adam Kobes |
| `app`    | standalone terminal app: audio out via cpal, MIDI in from every port via midir; `examples/midi_test.rs` plays the Deep Note gesture over a virtual MIDI port | Claude |
| `plugin` | VST3 / CLAP plugin (nice-plug), draws the same ui in the plugin window via egui_ratatui | Claude |
| `xtask`  | plugin bundling (`cargo xtask bundle`) | Claude |
| `au/`    | AU wrapper around the CLAP build (clap-wrapper, CMake), built by `build.sh` | Claude |
