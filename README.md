# Synth

> Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).

Semester project for SYN: a MIDI-controlled synthesizer written in Rust. It runs as a
standalone terminal app and as a VST3 / CLAP / AU plugin. The UI is written once
with [ratatui](https://ratatui.rs) and drawn in both.

The current demo is a monophonic sine (last-note priority) with an oscilloscope
showing the generated output.

## Workspace

| crate     | what it is                                                                    |
|-----------|-------------------------------------------------------------------------------|
| `dsp`     | Pure DSP core (`Synth`). No I/O, no UI, no allocations in `process`.          |
| `ui`      | Shared ratatui UI: `UiState`, `draw`, the `Action` enum, and the audio-to-UI `tap`. |
| `app`     | Standalone app (binary `synth`). Uses cpal for output, midir for MIDI input from all ports, and crossterm for the terminal. |
| `plugin`  | nice-plug plugin (`synth_plugin`) that draws the same `ui::draw` through egui_ratatui. |
| `xtask`   | `cargo xtask bundle` (nice-plug-xtask).                                       |
| `au/`     | CMake project that wraps the CLAP into an AUv2 with clap-wrapper.             |

```
MIDI ──> dsp::Synth ──> audio out
              │
              └─ ui::tap (lock-free) ──> ui::UiState ──> ui::draw ──┬─ terminal (crossterm)
                                                                    └─ plugin window (egui_ratatui)
```

The oscilloscope is vendored from [scope-tui](https://github.com/alemidev/scope-tui)
(MIT, see `ui/src/scope/LICENSE-scope-tui`). The crossterm-specific parts were removed.

## Running the standalone app

```bash
cargo run --release -p app
```

Plug in the MIDI keyboard before starting; the app connects to every MIDI input port it
finds. Keys: `t` toggles the scope trigger, `q`/`Esc` quits.

## Building the plugins

VST3 and CLAP:

```bash
cargo xtask bundle synth_plugin --release
```

VST3, CLAP and AUv2. This needs CMake and the Xcode command line tools. The first run
downloads clap-wrapper, the CLAP SDK and Apple's AudioUnitSDK.

```bash
./build.sh
```

The bundles end up in `target/bundled/` (`Synth.vst3`, `Synth.clap`, `Synth.component`).
To use them on macOS, copy them to `~/Library/Audio/Plug-Ins/{VST3,CLAP,Components}/`.

## Tests

```bash
cargo test
```

## Version pins (why)

The stack has to agree on a single egui version:

* `egui_ratatui 2.2` uses egui 0.34 and ratatui 0.30. scope-tui also uses ratatui 0.30.
* `nice-plug-egui 0.1.5` uses egui 0.34. Newer nice-plug-egui versions are on egui 0.35+.
* Upstream nih-plug is still on egui 0.31, which is why this project uses the
  [nice-plug](https://codeberg.org/RustAudio/nice-plug) fork.

Bump `nice-plug-egui` only together with an `egui_ratatui` release that uses the same
egui version.
