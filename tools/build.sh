#!/bin/sh
# Builds toron: the app for the browser into web/, then the program into $1 (default: ./toron).
# The browser build needs Clang 19 or newer; $BLOOD_CC and $BLOOD_WASM_LD name it.
set -eu
cd "$(dirname "$0")/.."
blood build app --cdylib --target wasm32-unknown-unknown -o web/app.wasm
# Any processor of this kind runs it, not only the newer ones.
[ "$(uname -m)" != x86_64 ] || export BLOOD_CPU=x86-64
blood build daemon -o "${1:-toron}"
