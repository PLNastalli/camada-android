#!/bin/bash
# arvore.sh FOLDER: puts the built program and the shortcuts in FOLDER/bin and FOLDER/share (used by the AppImage and the Flatpak).
set -euo pipefail; P="$(dirname "$(readlink -f "$0")")"; ID=io.github.plnastalli.camada_android; D="$1"
install -Dm755 "${BIN:-$P/../android/target/x86_64-unknown-linux-gnu/release/camada-android}" "$D/bin/camada-android"
install -Dm755 "${LAUNCHER:-$P/../launcher/target/release/camada-launcher}" "$D/bin/camada-launcher"
install -Dm644 "$P/../launcher/THIRD-PARTY.txt" "$P/../LICENSE" -t "$D/share/licenses/$ID"
install -Dm644 "$P/$ID.desktop" "$P/$ID.jogo.desktop" -t "$D/share/applications"; install -Dm644 "$P/$ID.svg" "$P/$ID.jogo.svg" -t "$D/share/icons/hicolor/scalable/apps"; install -Dm644 "$P/$ID.metainfo.xml" -t "$D/share/metainfo"
