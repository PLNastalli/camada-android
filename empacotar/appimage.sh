#!/bin/bash
# appimage.sh SAIDA: gera SAIDA/camada-android-x86_64.AppImage. Precisa do appimagetool (APPIMAGETOOL=caminho).
# As bibliotecas (WebKitGTK, driver de vídeo, som) continuam sendo as do sistema.
set -euo pipefail; P="$(dirname "$(readlink -f "$0")")"; ID=io.github.plnastalli.camada_android; O="$(readlink -f "$1")"; T="$(mktemp -d)"; trap 'rm -rf --one-file-system "$T"' EXIT
"$P/arvore.sh" "$T/usr"; chmod 755 "$T"; cp "$P/$ID.desktop" "$P/$ID.png" "$T/"; cp "$P/$ID.png" "$T/.DirIcon"; ln -s usr/bin/camada-android "$T/AppRun"
ARCH=x86_64 "${APPIMAGETOOL:-appimagetool}" --no-appstream "$T" "$O/camada-android-x86_64.AppImage"
