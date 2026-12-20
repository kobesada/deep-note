#!/usr/bin/env bash
# Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).
# Builds the plugin bundles: VST3 + CLAP via nice-plug-xtask, then AUv2 via clap-wrapper.
# Output: target/bundled/Deep Note.{vst3,clap,component}, universal (Intel + Apple Silicon).
# Needs the ARM target once: rustup target add aarch64-apple-darwin x86_64-apple-darwin
set -euo pipefail
cd "$(dirname "$0")"

cargo xtask bundle-universal synth_plugin --release
# Apple Silicon refuses to load unsigned code; sign the bundles ad hoc.
codesign --sign - --force --deep "target/bundled/Deep Note.clap"
codesign --sign - --force --deep "target/bundled/Deep Note.vst3"

cmake -S au -B target/au-build -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_OSX_ARCHITECTURES="x86_64;arm64"
cmake --build target/au-build --config Release --target Synth_auv2

component=$(find target/au-build -name 'Deep Note.component' -type d -maxdepth 3 | head -n 1)
# CMake overwrites Info.plist on every configure; restore clap-wrapper's plist with the
# AudioComponents entry (without it macOS does not see the AU) and re-sign ad hoc.
cp target/au-build/Synth_auv2-build-helper-output/auv2_Info.plist "$component/Contents/Info.plist"
# CMake copies the CLAP into the AU only when it sees the bundle change, so a rebuilt
# CLAP binary is not always picked up. Always embed the fresh one.
rm -rf "$component/Contents/PlugIns/Deep Note.clap"
cp -R "target/bundled/Deep Note.clap" "$component/Contents/PlugIns/"
codesign --sign - --force --deep "$component"
rm -rf "target/bundled/Deep Note.component"
cp -R "$component" target/bundled/
echo "Created an AUv2 bundle at '$(pwd)/target/bundled/Deep Note.component'"
