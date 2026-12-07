#!/usr/bin/env bash
# Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).
# Builds the plugin bundles: VST3 + CLAP via nice-plug-xtask, then AUv2 via clap-wrapper.
# Output: target/bundled/Synth.{vst3,clap,component}
set -euo pipefail
cd "$(dirname "$0")"

cargo xtask bundle synth_plugin --release

cmake -S au -B target/au-build -DCMAKE_BUILD_TYPE=Release
cmake --build target/au-build --config Release --target Synth_auv2

component=$(find target/au-build -name 'Synth.component' -type d -maxdepth 3 | head -n 1)
rm -rf target/bundled/Synth.component
cp -R "$component" target/bundled/
echo "Created an AUv2 bundle at '$(pwd)/target/bundled/Synth.component'"
