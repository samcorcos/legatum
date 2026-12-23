#!/usr/bin/env bash
# Screenshots of the native game screens (mobile/ios/App/LegatumEngine) in the iOS Simulator, one PNG per page of
# Pages.swift and the page files beside it, at 320x568 and 390x844 points. Needs an Apple-silicon Mac with Xcode. See
# mobile/README.md.
#   run.sh [--size 320|390] [--out DIR] [PAGE...]   build, then take every page (or only the ones named)
#   run.sh --clean                                  delete the two simulators it made
# On a pull request in CI, a line "Screens: race, city" in its text names the pages (tour.py reads it). One simulator runs at a
# time: two at once swamp a CI Mac (docs/learnings/2026-12/23-simulator-tour-waits.md). It ends with a summary, and fails
# if a page failed or was not reached.
# The simulators are kept (shut down) between runs, and every checkout on a Mac shares them, one run at a time: a run
# waits for the lock LEGATUM_SIM_LOCK (a folder, made by whoever holds it) before it starts one. LEGATUM_BUILD_QUEUE is
# a command put in front of the two compiles, for a Mac that queues them. No page starts after LEGATUM_SCREENS_LIMIT
# seconds, so that the summary is printed before CI's own limit (55 minutes) stops the job. The first size may use half.
set -euo pipefail
cd "$(dirname "$0")/../../.."
root=$PWD
id=com.playlegatum.screens
lock=${LEGATUM_SIM_LOCK:-/tmp/legatum-sim.lock}
out=$root/mobile/ios/screens/out
sizes=(320 390)
pages=()
clean=
limit=${LEGATUM_SCREENS_LIMIT:-${CI:+3000}}
while [ $# -gt 0 ]; do
  case $1 in
    --size)
      case $2 in 320 | 390) sizes=("$2") ;; *) echo "--size is 320 or 390" >&2; exit 2 ;; esac
      shift 2 ;;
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

# Pages that need a server on this Mac bring a <name>-server.sh, read at each stage with: `start` (before the compile; it may
# write to $app and $build), `ready` (before the simulators; fails if the server did not start), `simulator UDID` (before the
# app is installed there), `stop` (also when `start` never ran).
server() {
  local file
  for file in mobile/ios/screens/*-server.sh; do
    [ ! -e "$file" ] || . "$file" "$@"
  done
}
build=$(mktemp -d)
# Before anything slow: a name that is no page ends the run here.
mobile/ios/screens/tour.py plan "${sizes[*]}" ${pages[@]+"${pages[@]}"} > "$build/plan" || { rm -rf "$build"; exit 2; }
: > "$build/results"
udid=
locked=
cleanup() {
  server stop || true
  [ -z "$udid" ] || xcrun simctl shutdown "$udid" 2>/dev/null || true
  [ -z "$locked" ] || { rm -f "$lock/owner"; rmdir "$lock"; }
  rm -rf "$build"
}
trap cleanup EXIT
app=$build/Screens.app
mkdir -p "$app/public"
mobile/ios/screens/art.sh "$app/public"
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
crash() { # REPORT: why the app crashed and where, from the Mac's crash report
  python3 - "$1" <<'PY'
import json, sys
with open(sys.argv[1]) as f:
    next(f)
    report = json.load(f)
print({k: report.get(k) for k in ("exception", "termination", "asi")})
thread = next((t for t in report["threads"] if t.get("triggered")), report["threads"][0])
print("Thread", thread.get("name") or thread.get("queue"))
for frame in thread["frames"][:40]:
    print("  ", report["usedImages"][frame["imageIndex"]].get("name"), frame.get("symbol", hex(frame["imageOffset"])))
PY
}
step() { printf '%5d s  %s\n' "$SECONDS" "$*"; } # with the time, so a slow run shows where it went
server start
# A simulator's app has a Keychain only if it carries these, as Xcode's own simulator builds do.
cat > "$build/app.xcent" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>application-identifier</key><string>SCREENS.$id</string>
  <key>keychain-access-groups</key><array><string>SCREENS.$id</string></array>
</dict></plist>
EOF
xcrun derq query -f xml -i "$build/app.xcent" -o "$build/app.der" --raw
# The page lists of every file here, as one.
echo "let allTourPages: [TourPage] = $(sed -n 's/^let \([A-Za-z0-9_]*\): \[TourPage\].*/\1/p' mobile/ios/screens/*.swift | paste -sd + -)" > "$build/Lists.swift"
step "Compiling the screens"
${LEGATUM_BUILD_QUEUE:-} xcrun --sdk iphonesimulator swiftc -parse-as-library -swift-version 5 -Onone -module-name Screens \
  -target arm64-apple-ios15.0-simulator -I crates/native/include "$lib" -lc++ \
  -Xlinker -sectcreate -Xlinker __TEXT -Xlinker __entitlements -Xlinker "$build/app.xcent" \
  -Xlinker -sectcreate -Xlinker __TEXT -Xlinker __ents_der -Xlinker "$build/app.der" \
  -framework Metal -framework QuartzCore -framework CoreGraphics -framework Foundation -framework Speech \
  -framework AVFoundation mobile/ios/App/LegatumEngine/Sources/LegatumEngine/*.swift mobile/ios/screens/*.swift "$build/Lists.swift" \
  -o "$app/Screens" 2> "$build/swift.log" || { grep -A3 "error:" "$build/swift.log" >&2 || cat "$build/swift.log" >&2; exit 1; }
server ready

mkdir -p "$out"
until mkdir "$lock" 2>/dev/null; do
  echo "Waiting for the simulator: $(cat "$lock/owner" 2>/dev/null || echo "someone") holds $lock"
  sleep 20
done
locked=1
basename "$root" > "$lock/owner"
left=${#sizes[@]}
for size in "${sizes[@]}"; do
  # An even share of the time still left, so what the first size leaves over is the second's.
  [ -z "$limit" ] || deadline=$((SECONDS + (limit - SECONDS) / left))
  left=$((left - 1))
  todo=$(awk -F '\t' -v size="$size" '$1 == size { print $2 }' "$build/plan")
  [ -n "$todo" ] || continue
  case $size in
    # No iPhone on a current iOS is 320 points wide, so the screens are laid out at 320x568 in the top left of an
    # iPhone SE (same 2x pixels, status bar and lack of a home indicator), and the picture is cut to it.
    320) type=com.apple.CoreSimulator.SimDeviceType.iPhone-SE-3rd-generation; window=(-width 320 -height 568) ;;
    390) type=com.apple.CoreSimulator.SimDeviceType.iPhone-14; window=() ;;
  esac
  name=legatum-screens-$size
  udid=$(device_udid "$name")
  [ -n "$udid" ] || udid=$(xcrun simctl create "$name" "$type")
  step "Starting the $size pt simulator"
  xcrun simctl bootstatus "$udid" -b > /dev/null
  xcrun simctl ui "$udid" appearance light
  xcrun simctl status_bar "$udid" override --time 9:41 --batteryState charged --batteryLevel 100
  server simulator "$udid"
  xcrun simctl install "$udid" "$app"
  documents=$(xcrun simctl get_app_container "$udid" "$id" data)/Documents
  step "Taking the pictures"
  bad=0
  for page in $todo; do
    if [ -n "$limit" ] && [ $SECONDS -ge "$deadline" ]; then
      step "Out of time: the rest at $size are not tried"
      break
    fi
    began=$SECONDS
    png=$out/$page-$size.png
    rm -f "$png" "$out/FAILED-$page-$size".* "$documents/shown" "$documents/failed" "$documents/log"
    touch "$build/launched"
    pid=$(xcrun simctl launch --terminate-running-process "$udid" "$id" -page "$page" ${window[@]+"${window[@]}"} | awk '{print $NF}')
    # A simulator's app is a process of this Mac, so a crash ends the wait at once.
    end=$((SECONDS + 180)) # a page may play several turns, and CI's Macs vary
    until [ -e "$documents/shown" ] || [ -e "$documents/failed" ] || [ $SECONDS -ge $end ] || ! kill -0 "$pid" 2>/dev/null; do
      sleep 0.2
    done
    if [ -e "$documents/shown" ]; then
      xcrun simctl io "$udid" screenshot "$png" > /dev/null 2> "$build/shot.log" || { cat "$build/shot.log" >&2; exit 1; }
      # Less one pixel on each side: sips takes the offset 0 0 for "the middle".
      [ "$size" != 320 ] || sips --cropToHeightWidth 1134 638 --cropOffset 1 1 "$png" > /dev/null
      step "ok      $page-$size.png"
      state=ok
      bad=0
    else
      state=FAILED
      if [ -e "$documents/failed" ]; then
        why=$(cat "$documents/failed")
      elif kill -0 "$pid" 2>/dev/null; then
        why="the app never answered; what it was doing is in FAILED-$page-$size.txt"
        sample "$pid" 3 -file "$out/FAILED-$page-$size.txt" > /dev/null 2>&1 || true
      else
        why="the app crashed. The Mac wrote no report within 60 seconds."
        for _ in {1..12}; do # it is written after the crash, later on a busy Mac
          sleep 5
          report=$(find ~/Library/Logs/DiagnosticReports -name 'Screens*.ips' -newer "$build/launched" | tail -n 1)
          [ -z "$report" ] || { why="the app crashed. $(crash "$report" 2>&1 || true)"; break; }
        done
      fi
      step "FAILED  $page at $size: $why"
      bad=$((bad + 1))
      xcrun simctl io "$udid" screenshot "$out/FAILED-$page-$size.png" > /dev/null 2>&1 || true
    fi
    printf '%s\t%s\t%s\t%s\n' "$state" "$size" "$page" "$((SECONDS - began))" >> "$build/results"
    sed 's/^/           /' "$documents/log" 2>/dev/null | tail -n 60 || true
    if [ $bad -ge 3 ]; then
      step "Three pages in a row failed: the rest at $size are not tried"
      break
    fi
  done
  xcrun simctl shutdown "$udid"
  udid=
done
step "Done"
mobile/ios/screens/tour.py summary "$build/plan" "$build/results"
