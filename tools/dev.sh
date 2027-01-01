#!/bin/sh
# Builds toron, serves web/ with the dev swap, and rebuilds on source changes.
set -eu
cd "$(dirname "$0")/.."
DIR=/tmp/toron-dev-web; rm -rf "$DIR"; mkdir -p "$DIR"
for f in web/*; do [ "$(basename "$f")" = app.wasm ] || ln -s "$PWD/$f" "$DIR/$(basename "$f")"; done
rm -f "$DIR/app.js"; cat web/app.js tools/dev-swap.js > "$DIR/app.js"
BLOOD_CC=clang-20 BLOOD_WASM_LD=wasm-ld-20 sh tools/build.sh "$@"
cp web/app.wasm "$DIR/app.wasm"
TORON_HOME="${TORON_HOME:-/tmp/toron-dev-home}" ./toron app --web "$DIR" --port 7717 &
trap 'kill $! 2>/dev/null || true' EXIT INT TERM
echo "toron: open http://localhost:7717/?key=$(sleep 1; awk '{print $2}' "${TORON_HOME:-/tmp/toron-dev-home}/door" 2>/dev/null)"
while :; do
  sleep 1
  if [ -n "$(find app core flow -type f -newer web/app.wasm 2>/dev/null | head -1)" ]; then
    if BLOOD_CC=clang-20 BLOOD_WASM_LD=wasm-ld-20 blood build app --cdylib --target wasm32-unknown-unknown -o web/app.wasm; then
      cp web/app.wasm "$DIR/app.wasm.tmp"; mv "$DIR/app.wasm.tmp" "$DIR/app.wasm"
    else echo "toron: build failed; the open page stays as it was"; fi
  fi
done
