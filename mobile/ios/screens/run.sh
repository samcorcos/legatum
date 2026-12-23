#!/usr/bin/env bash
# Screenshots of the native game screens (mobile/ios/App/LegatumEngine) in the iOS Simulator, one PNG per page of
# Pages.swift and the page files beside it, at 320x568 and 390x844 points. Needs an Apple-silicon Mac with Xcode. See
# mobile/README.md.
#   run.sh [--size 320|390] [--out DIR] [PAGE...]   build, then take every page (or only the ones named)
#   run.sh --clean                                  delete the two simulators it made
# Both sizes are taken at the same time, each on its own simulator: the quick pages first, then the slow ones one at a time
# (tour.py makes the plan). It ends with a summary, and fails if a page failed or was not reached.
# The simulators are kept (shut down) between runs, and every checkout on a Mac shares them, one run at a time: a run
# waits for the lock LEGATUM_SIM_LOCK (a folder, made by whoever holds it) before it starts one. LEGATUM_BUILD_QUEUE is
# a command put in front of the two compiles, for a Mac that queues them. No page starts after LEGATUM_SCREENS_LIMIT
# seconds, so that the summary is printed before CI's own limit (55 minutes) stops the job.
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
locked=
cleanup() {
  local job size udid
  for job in $(jobs -p); do kill "$job" 2>/dev/null || true; done
  server stop || true
  if [ -n "$locked" ]; then
    for size in "${sizes[@]}"; do
      udid=$(device_udid "legatum-screens-$size")
      [ -z "$udid" ] || xcrun simctl shutdown "$udid" 2>/dev/null || true
    done
    rm -f "$lock/owner"
    rmdir "$lock"
  fi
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
crash() { # PID REPORT...: why that app crashed and where, from the Mac's crash reports; fails if none is about it
  python3 - "$@" <<'PY'
import json, sys
for path in sys.argv[2:]:
    with open(path) as f:
        next(f)
        report = json.load(f)
    if report.get("pid") == int(sys.argv[1]):
        break
else:
    sys.exit(1)
print({k: report.get(k) for k in ("exception", "termination", "asi")})
thread = next((t for t in report["threads"] if t.get("triggered")), report["threads"][0])
print("Thread", thread.get("name") or thread.get("queue"))
for frame in thread["frames"][:40]:
    print("  ", report["usedImages"][frame["imageIndex"]].get("name"), frame.get("symbol", hex(frame["imageOffset"])))
PY
}
step() { printf '%5d s  %s\n' "$SECONDS" "$*"; } # with the time, so a slow run shows where it went
machine() { # how hard the Mac is working, to tell a slow page from a slow Mac
  step "Load $(sysctl -n vm.loadavg) on $(sysctl -n hw.ncpu) cores; swap: $(sysctl -n vm.swapusage)"
}

boot() { # SIZE: start its simulator, made on the first run
  local name=legatum-screens-$1 type udid
  case $1 in
    # No iPhone on a current iOS is 320 points wide, so the screens are laid out at 320x568 in the top left of an
    # iPhone SE (same 2x pixels, status bar and lack of a home indicator), and the picture is cut to it.
    320) type=com.apple.CoreSimulator.SimDeviceType.iPhone-SE-3rd-generation ;;
    390) type=com.apple.CoreSimulator.SimDeviceType.iPhone-14 ;;
  esac
  udid=$(device_udid "$name")
  [ -n "$udid" ] || udid=$(xcrun simctl create "$name" "$type")
  xcrun simctl bootstatus "$udid" -b > /dev/null
  xcrun simctl ui "$udid" appearance light
  xcrun simctl status_bar "$udid" override --time 9:41 --batteryState charged --batteryLevel 100
  echo "$udid" > "$build/udid-$1"
  step "The $1 pt simulator is up"
}
boots=()
boot_all() {
  local size
  until mkdir "$lock" 2>/dev/null; do
    echo "Waiting for the simulator: $(cat "$lock/owner" 2>/dev/null || echo "someone") holds $lock"
    sleep 20
  done
  locked=1
  basename "$root" > "$lock/owner"
  step "Starting the simulators"
  for size in "${sizes[@]}"; do
    boot "$size" &
    boots+=($!)
  done
}
server start
# CI's Mac is this run's alone: its simulators start during the compile.
[ -z "${CI:-}" ] || boot_all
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
mobile/ios/screens/tour.py plan "${sizes[*]}" ${pages[@]+"${pages[@]}"} > "$build/plan"
: > "$build/results"
server ready
mkdir -p "$out"
[ ${#boots[@]} -gt 0 ] || boot_all
for job in "${boots[@]}"; do wait "$job"; done

take() { # SIZE PAGE: open the page and take its picture; fails if it did not open
  local size=$1 page=$2 png=$out/$2-$1.png udid documents pid end why='' reports report window=()
  udid=$(cat "$build/udid-$size")
  documents=$(cat "$build/documents-$size")
  [ "$size" != 320 ] || window=(-width 320 -height 568)
  rm -f "$png" "$out/FAILED-$page-$size".* "$documents/shown" "$documents/failed" "$documents/log"
  touch "$build/launched-$size"
  pid=$(xcrun simctl launch --terminate-running-process "$udid" "$id" -page "$page" ${window[@]+"${window[@]}"} | awk '{print $NF}')
  if [ -z "$pid" ]; then
    step "FAILED  $page at $size: the app did not start"
    return 1
  fi
  # A simulator's app is a process of this Mac, so a crash ends the wait at once.
  end=$((SECONDS + 180)) # a page may play several turns, and CI's Macs vary
  until [ -e "$documents/shown" ] || [ -e "$documents/failed" ] || [ $SECONDS -ge $end ] || ! kill -0 "$pid" 2>/dev/null; do
    sleep 0.2
  done
  if [ -e "$documents/shown" ]; then
    if xcrun simctl io "$udid" screenshot "$png" > /dev/null 2> "$build/shot-$size.log"; then
      # Less one pixel on each side: sips takes the offset 0 0 for "the middle".
      [ "$size" != 320 ] || sips --cropToHeightWidth 1134 638 --cropOffset 1 1 "$png" > /dev/null
      step "ok      $page-$size.png"
      return 0
    fi
    why="no picture: $(cat "$build/shot-$size.log")"
  elif [ -e "$documents/failed" ]; then
    why=$(cat "$documents/failed")
  elif kill -0 "$pid" 2>/dev/null; then
    why="the app never answered; what it was doing is in FAILED-$page-$size.txt"
    sample "$pid" 3 -file "$out/FAILED-$page-$size.txt" > /dev/null 2>&1 || true
  else
    why="the app crashed. The Mac wrote no report within 60 seconds."
    for _ in {1..12}; do # it is written after the crash, later on a busy Mac
      sleep 5
      reports=()
      while IFS= read -r report; do reports+=("$report"); done \
        < <(find ~/Library/Logs/DiagnosticReports -name 'Screens*.ips' -newer "$build/launched-$size")
      # The other simulator's app has the same name: only this one's report counts.
      if [ ${#reports[@]} -gt 0 ] && report=$(crash "$pid" "${reports[@]}" 2>&1); then
        why="the app crashed. $report"
        break
      fi
    done
  fi
  step "FAILED  $page at $size: $why"
  rm -f "$png"
  xcrun simctl io "$udid" screenshot "$out/FAILED-$page-$size.png" > /dev/null 2>&1 || true
  return 1
}

install() { # SIZE: put the app on its simulator
  local udid data
  udid=$(cat "$build/udid-$1")
  server simulator "$udid"
  xcrun simctl install "$udid" "$app"
  data=$(xcrun simctl get_app_container "$udid" "$id" data)
  echo "$data/Documents" > "$build/documents-$1"
}

tour() { # PASS SIZE: every page of the plan's pass at that size
  local page began state bad=0 list
  list=$(awk -F '\t' -v pass="$1" -v size="$2" '$1 == pass && $2 == size { print $3 }' "$build/plan")
  for page in $list; do
    if [ -n "$limit" ] && [ $SECONDS -ge "$limit" ]; then
      step "Out of time after $limit s: the rest at $2 are not tried"
      return 0
    fi
    began=$SECONDS
    state=FAILED
    bad=$((bad + 1))
    # Printed in one piece: the other size's tour writes here too.
    if take "$2" "$page" > "$build/said-$2"; then state=ok bad=0; fi
    sed 's/^/           /' "$(cat "$build/documents-$2")/log" 2>/dev/null | tail -n 60 >> "$build/said-$2" || true
    cat "$build/said-$2"
    printf '%s\t%s\t%s\t%s\n' "$state" "$2" "$page" "$((SECONDS - began))" >> "$build/results"
    if [ $bad -ge 3 ]; then
      step "Three pages in a row failed: the rest at $2 are not tried"
      return 0
    fi
  done
}

machine
tours=()
for size in "${sizes[@]}"; do
  (
    install "$size"
    tour quick "$size"
  ) &
  tours+=($!)
done
# A tour that stops early leaves pages out of the results, which the summary counts as not reached.
for job in "${tours[@]}"; do wait "$job" || true; done
machine
# One at a time: these stop the map at an exact moment, which a busy Mac misses.
for size in "${sizes[@]}"; do
  [ ! -e "$build/documents-$size" ] || tour slow "$size"
done
step "Done"
mobile/ios/screens/tour.py summary "$build/plan" "$build/results"
