#!/bin/sh
# Dev only: builds into a temporary folder, serves it with the hot swap, rebuilds on source changes.
set -eu
cd "$(dirname "$0")/.."
DIR=$(mktemp -d "${TMPDIR:-/tmp}/toron-dev-XXXXXX")
trap 'kill ${APP:-} 2>/dev/null || true; rm -rf "$DIR"' EXIT INT TERM
CC=${BLOOD_CC:-clang-20}; LD=${BLOOD_WASM_LD:-wasm-ld-20}; W=0; J=0; C=0
join() { node tools/dev.js web/app.js tools/dev-swap.js "$DIR/app.js" "$DIR/app.webmanifest" "$W $J $C"; }
page() { BLOOD_CC="$CC" BLOOD_WASM_LD="$LD" blood build app --dev --cdylib --target wasm32-unknown-unknown -o "$DIR/app.wasm"; }
for f in web/*; do case "$(basename "$f")" in app.js|app.webmanifest|app.wasm|app.css) ;; *) ln -s "$PWD/$f" "$DIR/$(basename "$f")" ;; esac; done; cp web/app.css "$DIR/app.css"
BLOOD_CC="$CC" BLOOD_WASM_LD="$LD" blood build daemon -o "$DIR/toron" && page && join
export TORON_HOME="${TORON_HOME:-$DIR/home}"; "$DIR/toron" app --web "$DIR" --port 7717 & APP=$!
for _ in 1 2 3 4 5 6 7 8 9 10; do [ -f "$TORON_HOME/door" ] && break; sleep 0.2; done; echo "toron: open http://localhost:7717/?key=$(awk '{print $2}' "$TORON_HOME/door" 2>/dev/null)"
while sleep 1; do
  if find app core flow -type f -newer "$DIR/app.wasm" 2>/dev/null | grep -q .; then if page; then W=$((W+1)); join; else echo "toron: build failed; the open page stays as it was"; fi; fi
  if [ web/app.js -nt "$DIR/app.js" ] || [ tools/dev-swap.js -nt "$DIR/app.js" ] || [ tools/dev.js -nt "$DIR/app.js" ]; then J=$((J+1)); join; fi
  if ! cmp -s web/app.css "$DIR/app.css"; then cp web/app.css "$DIR/app.css"; C=$((C+1)); join; fi
done
