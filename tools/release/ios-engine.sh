#!/usr/bin/env bash
# Builds the game engine as native code for the iPhone app (crates/native, issue 2280): the Rust crate as a static
# library for iPhones and for the simulator on Apple-silicon Macs, packed as
# mobile/ios/App/LegatumEngine/LegatumEngineC.xcframework, which the app's LegatumEngine Swift package links.
# The phone runs this in place of WebAssembly, which Lockdown Mode turns off in the app's web view.
# Run on a Mac with Xcode, before opening or archiving the app. Usage: tools/release/ios-engine.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
out=mobile/ios/App/LegatumEngine/LegatumEngineC.xcframework
targets=(aarch64-apple-ios aarch64-apple-ios-sim)
rustup target add "${targets[@]}"
# One cargo run for both targets compiles them side by side. The deployment target matches the app's
# (IPHONEOS_DEPLOYMENT_TARGET in App.xcodeproj).
target_flags=()
args=()
for target in "${targets[@]}"; do
  target_flags+=(--target "$target")
  args+=(-library "target/$target/release/liblegatum_native.a" -headers crates/native/include)
done
IPHONEOS_DEPLOYMENT_TARGET=15.0 cargo build --release --locked -p legatum-native --lib "${target_flags[@]}"

rm -rf "$out"
xcodebuild -create-xcframework "${args[@]}" -output "$out"
echo "Native engine ready: $(du -sh "$out" | cut -f1) in $out"
