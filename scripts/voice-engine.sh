#!/usr/bin/env bash
# Construit le moteur de dictée, le vérifie, et le range là où Tauri le prend pour l'emballer
# avec DBB. Il faut CMake et un compilateur C++.
#
#   scripts/voice-engine.sh                          pour cet ordinateur
#   scripts/voice-engine.sh universal-apple-darwin   pour les deux genres de Mac
set -euo pipefail
cd "$(dirname "$0")/.."

# Comme `minimumSystemVersion` dans tauri.conf.json.
export MACOSX_DEPLOYMENT_TARGET=11.0
place=apps/desktop/src-tauri/binaries
host=$(rustc -vV | sed -n 's/^host: //p')

build() {
  local target=$1 exe=
  if [[ $target == *windows* ]]; then exe=.exe; fi
  cargo build --release --package dbb-voice --features engine --bin dbb-voice --target "$target"
  mkdir -p "$place"
  cp "${CARGO_TARGET_DIR:-target}/$target/release/dbb-voice$exe" "$place/dbb-voice-$target$exe"
}

# Il se lance, et s'arrête quand on n'a rien à lui dire.
starts() {
  "$1" < /dev/null
  echo "Le moteur se lance : $1"
}

case ${1:-$host} in
  universal-apple-darwin)
    build aarch64-apple-darwin
    build x86_64-apple-darwin
    lipo -create -output "$place/dbb-voice-$1" "$place"/dbb-voice-{aarch64,x86_64}-apple-darwin
    starts "$place/dbb-voice-$1"
    ;;
  "$host")
    build "$host"
    starts "$(ls "$place/dbb-voice-$host"*)"
    ;;
  *) build "$1" ;;
esac
