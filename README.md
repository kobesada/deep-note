# Synth

MIDI synthesizer in Rust for the SYN course. It runs in the terminal and as a VST3 / CLAP / AU.

| crate    | what it is                                                     | author    |
|----------|----------------------------------------------------------------|-----------|
| `dsp`    | sound generation (no I/O, no UI)                               | Adam Kobes |
| `ui`     | shared UI + oscilloscope (vendored from [scope-tui](https://github.com/alemidev/scope-tui), MIT) | Adam Kobes |
| `app`    | standalone terminal app (cpal + midir)                         | Claude    |
| `plugin` | VST3 / CLAP plugin (nice-plug + egui_ratatui)                  | Claude    |
| `xtask`  | plugin bundling (`cargo xtask bundle`)                         | Claude    |
| `au/`    | AU wrapper (clap-wrapper)                                      | Claude    |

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
