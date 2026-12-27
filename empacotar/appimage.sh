#!/bin/bash
# appimage.sh SAIDA: gera SAIDA/camada-android-x86_64.AppImage. Precisa do appimagetool (APPIMAGETOOL=caminho). RUNTIME=caminho evita que ele baixe a parte que abre o AppImage.
# As bibliotecas (WebKitGTK, driver de vídeo, som) continuam sendo as do sistema.
set -euo pipefail; P="$(dirname "$(readlink -f "$0")")"; ID=io.github.plnastalli.camada_android; O="$(readlink -f "$1")"; T="$(mktemp -d)"; trap 'rm -rf --one-file-system "$T"' EXIT
"$P/arvore.sh" "$T/usr"; chmod 755 "$T"; cp "$P/$ID.desktop" "$P/$ID.png" "$T/"; cp "$P/$ID.png" "$T/.DirIcon"
cat > "$T/AppRun" <<'S'
#!/bin/sh
# opções vão para o motor; sem opções abre o launcher, ou o jogo se o launcher não funcionar neste sistema
B="$(dirname "$(readlink -f "$0")")/usr/bin"; case "$1" in --*) exec "$B/camada-android" "$@";; esac
"$B/camada-launcher" --versao >/dev/null 2>&1 && exec "$B/camada-launcher" "$@"; exec "$B/camada-android" "$@"
S
chmod 755 "$T/AppRun"
ARCH=x86_64 "${APPIMAGETOOL:-appimagetool}" --no-appstream ${RUNTIME:+--runtime-file "$RUNTIME"} "$T" "$O/camada-android-x86_64.AppImage"
