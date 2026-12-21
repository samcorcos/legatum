#!/usr/bin/env bash
# Screenshots of the native game screens (mobile/ios/App/LegatumEngine) in the iOS Simulator, one PNG per page of
# Pages.swift, at 320x568 and 390x844 points. Needs an Apple-silicon Mac with Xcode. See mobile/README.md.
#   run.sh [--size 320|390] [--out DIR] [PAGE...]   build, then take every page (or only the ones named)
#   run.sh --clean                                  delete the two simulators it made
# The simulators are kept (shut down) between runs, and every checkout on a Mac shares them, one run at a time: a run
# waits for the lock LEGATUM_SIM_LOCK (a folder, made by whoever holds it) before it starts one. LEGATUM_BUILD_QUEUE is
# a command put in front of the two compiles, for a Mac that queues them.
set -euo pipefail
cd "$(dirname "$0")/../../.."
root=$PWD
id=com.playlegatum.screens
lock=${LEGATUM_SIM_LOCK:-/tmp/legatum-sim.lock}
out=$root/mobile/ios/screens/out
sizes=(320 390)
pages=()
clean=
while [ $# -gt 0 ]; do
  case $1 in
    --size) sizes=("$2"); shift 2 ;;
    --out) mkdir -p "$2"; out=$(cd "$2" && pwd); shift 2 ;;
    --clean) clean=1; shift ;;
    -*) echo "Unknown option $1" >&2; exit 2 ;;
    *) pages+=("$1"); shift ;;
  esac
done

device_udid() { # NAME: the simulator's id, if it exists
  xcrun simctl list devices available -j | python3 -c '
import json, sys
print(next((d["udid"] for ds in json.load(sys.stdin)["devices"].values() for d in ds if d["name"] == sys.argv[1]), ""))' "$1"
}
if [ -n "$clean" ]; then
  for size in 320 390; do
    udid=$(device_udid "legatum-screens-$size")
    [ -z "$udid" ] || { xcrun simctl shutdown "$udid" 2>/dev/null || true; xcrun simctl delete "$udid"; }
  done
  exit 0
fi

# LEGATUM_ENGINE_LIB: an engine already built for the simulator (CI's xcframework); otherwise it is built here.
lib=${LEGATUM_ENGINE_LIB:-}
if [ -z "$lib" ]; then
  target=${CARGO_TARGET_DIR:-$root/target}
  rustup target add aarch64-apple-ios-sim
  IPHONEOS_DEPLOYMENT_TARGET=15.0 ${LEGATUM_BUILD_QUEUE:-} cargo build --release --locked -p legatum-native --lib --target aarch64-apple-ios-sim
  lib=$target/aarch64-apple-ios-sim/release/liblegatum_native.a
fi

build=$(mktemp -d)
udid=
locked=
cleanup() {
  [ -z "$udid" ] || xcrun simctl shutdown "$udid" 2>/dev/null || true
  [ -z "$locked" ] || { rm -f "$lock/owner"; rmdir "$lock"; }
  rm -rf "$build"
}
trap cleanup EXIT
app=$build/Screens.app
mkdir -p "$app/public"
# The art the shipped app carries, but no sound: this app must stay silent on a developer's Mac.
tools/release/app-dist.sh --art-only > /dev/null
cp -R app/public/terrain "$app/public/"
cp -R app/dist/terrain "$app/public/"
cp -R crates/wasm/tests/fixtures/saves "$app/saves"
cat > "$app/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>$id</string>
  <key>CFBundleExecutable</key><string>Screens</string>
  <key>CFBundleName</key><string>Screens</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>1.0</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>LSRequiresIPhoneOS</key><true/>
  <key>MinimumOSVersion</key><string>15.0</string>
  <key>UILaunchScreen</key><dict/>
  <key>UIApplicationSceneManifest</key><dict><key>UIApplicationSupportsMultipleScenes</key><false/></dict>
  <key>UISupportedInterfaceOrientations</key><array><string>UIInterfaceOrientationPortrait</string></array>
</dict></plist>
EOF
echo "Compiling the screens"
${LEGATUM_BUILD_QUEUE:-} xcrun --sdk iphonesimulator swiftc -parse-as-library -swift-version 5 -Onone -module-name Screens \
  -target arm64-apple-ios15.0-simulator -I crates/native/include "$lib" -lc++ \
  -framework Metal -framework QuartzCore -framework CoreGraphics -framework Foundation -framework Speech \
  -framework AVFoundation mobile/ios/App/LegatumEngine/Sources/LegatumEngine/*.swift mobile/ios/screens/*.swift \
  -o "$app/Screens" 2> "$build/swift.log" || { grep -A3 "error:" "$build/swift.log" >&2 || cat "$build/swift.log" >&2; exit 1; }
if [ ${#pages[@]} -eq 0 ]; then
  # shellcheck disable=SC2207
  pages=($(sed -n 's/^ *TourPage("\([^"]*\)".*/\1/p' mobile/ios/screens/Pages.swift))
fi

mkdir -p "$out"
until mkdir "$lock" 2>/dev/null; do
  echo "Waiting for the simulator: $(cat "$lock/owner" 2>/dev/null || echo "someone") holds $lock"
  sleep 20
done
locked=1
basename "$root" > "$lock/owner"
failed=0
for size in "${sizes[@]}"; do
  case $size in
    # No iPhone that runs these systems is 320 points wide, so the screens get a 320x568 window in the top left of an
    # iPhone SE (same 2x pixels, status bar and lack of a home indicator), and the picture is cut to it.
    320) type=com.apple.CoreSimulator.SimDeviceType.iPhone-SE-3rd-generation; window=(-width 320 -height 568) ;;
    390) type=com.apple.CoreSimulator.SimDeviceType.iPhone-14; window=() ;;
    *) echo "--size is 320 or 390" >&2; exit 2 ;;
  esac
  name=legatum-screens-$size
  udid=$(device_udid "$name")
  [ -n "$udid" ] || udid=$(xcrun simctl create "$name" "$type")
  xcrun simctl bootstatus "$udid" -b > /dev/null
  xcrun simctl ui "$udid" appearance light
  xcrun simctl status_bar "$udid" override --time 9:41 --batteryState charged --batteryLevel 100
  xcrun simctl install "$udid" "$app"
  documents=$(xcrun simctl get_app_container "$udid" "$id" data)/Documents
  for page in "${pages[@]}"; do
    png=$out/$page-$size.png
    rm -f "$png" "$documents/shown" "$documents/failed"
    xcrun simctl launch --terminate-running-process --stderr="$build/app.log" "$udid" "$id" -page "$page" ${window[@]+"${window[@]}"} > /dev/null
    for _ in $(seq 1 480); do
      [ ! -e "$documents/shown" ] && [ ! -e "$documents/failed" ] || break
      sleep 0.25
    done
    if [ -e "$documents/shown" ]; then
      xcrun simctl io "$udid" screenshot "$png" > /dev/null 2> "$build/shot.log" || { cat "$build/shot.log" >&2; exit 1; }
      [ "$size" != 320 ] || sips --cropToHeightWidth 1136 640 --cropOffset 0 0 "$png" > /dev/null
      echo "ok      $png"
    else
      failed=1
      echo "FAILED  $page at $size: $(cat "$documents/failed" 2>/dev/null || echo "the app crashed or never answered")"
      tail -n 20 "$build/app.log" 2>/dev/null || true
    fi
  done
  xcrun simctl shutdown "$udid"
  udid=
done
exit $failed
