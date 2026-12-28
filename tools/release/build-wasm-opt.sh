#!/usr/bin/env bash
# Builds wasm-opt 117 from Binaryen's own source into DIR/wasm-opt, for the web deploy (.github/workflows/deploy-web.yml).
# wasm-pack downloads the same version as a static Linux program, which takes 2 to 4 times as long on the engine and
# gives the same bytes (issue 3623). A wasm-opt on PATH wins over that download.
# Usage: tools/release/build-wasm-opt.sh DIR
# When wasm-pack moves to another Binaryen version, change the version and checksum here and the version in deploy-web.yml with it, and compare the
# output of both programs for the engine and the 3D map again.
set -euo pipefail
out="${1:?usage: build-wasm-opt.sh DIR}"
version=117
sha256=9acf7cc5be94bcd16bebfb93a1f5ac6be10e0995a33e1981dd7c404dafe83387 # tag version_117, commit c62a0c97168e

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
curl -fsSL --retry 3 -o "$work/src.tgz" "https://github.com/WebAssembly/binaryen/archive/refs/tags/version_$version.tar.gz"
echo "$sha256  $work/src.tgz" | sha256sum -c -
mkdir "$work/src"
tar xzf "$work/src.tgz" -C "$work/src" --strip-components=1
cmake -S "$work/src" -B "$work/build" -DCMAKE_BUILD_TYPE=Release -DBUILD_STATIC_LIB=ON -DBUILD_TESTS=OFF -DENABLE_WERROR=OFF
cmake --build "$work/build" --target wasm-opt -j "$(nproc)"
strip "$work/build/bin/wasm-opt"
"$work/build/bin/wasm-opt" --version | grep -qw "version $version"
mkdir -p "$out"
mv "$work/build/bin/wasm-opt" "$out/wasm-opt"
