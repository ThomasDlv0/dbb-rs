#!/usr/bin/env bash
# Vérifie les paquets avant de les publier : le moteur de dictée est dedans, il se lance, et rien
# ne manquera sur un ordinateur neuf. Un échec ici arrête la publication.
set -euo pipefail
cd "$(dirname "$0")/.."

built=${CARGO_TARGET_DIR:-target}
fail() {
  echo "$*" >&2
  exit 1
}

case $(uname -s) in
  Darwin)
    app=$built/universal-apple-darwin/release/bundle/macos/DBB.app
    for program in dbb dbb-voice; do
      kinds=$(lipo -archs "$app/Contents/MacOS/$program")
      [[ $kinds == *arm64* && $kinds == *x86_64* ]] || fail "$program : seulement $kinds"
    done
    codesign --verify --deep --strict "$app"
    # Sans ce droit, macOS refuse le micro sans même poser la question.
    codesign --display --entitlements - --xml "$app" 2> /dev/null |
      grep -q com.apple.security.device.audio-input || fail "le droit au micro manque"
    "$app/Contents/MacOS/dbb-voice" < /dev/null
    ;;
  Linux)
    into=$(mktemp -d)
    dpkg-deb --extract "$built"/release/bundle/deb/*.deb "$into/deb"
    "$into/deb/usr/bin/dbb-voice" < /dev/null
    image=$(realpath "$built"/release/bundle/appimage/*.AppImage)
    (cd "$into" && "$image" --appimage-extract usr/bin/dbb-voice > /dev/null)
    "$into/squashfs-root/usr/bin/dbb-voice" < /dev/null
    ;;
  *)
    # Un Windows neuf n'a pas les bibliothèques C++ de Microsoft : un programme qui en réclame une
    # ne s'y ouvre pas.
    for program in "$built/release/dbb.exe" apps/desktop/src-tauri/binaries/dbb-voice-*.exe; do
      [[ -f $program ]] || fail "$program n'existe pas"
      if grep -aoiE '(msvcp|vcruntime|concrt|vcomp)[0-9][0-9a-z_]*\.dll' "$program"; then
        fail "$program demande une bibliothèque absente d'un Windows neuf"
      fi
    done
    7z l "$built"/release/bundle/nsis/*-setup.exe | grep -q 'dbb-voice\.exe' || fail "le moteur n'est pas dans l'installeur"
    ;;
esac
echo "Les paquets sont bons."
