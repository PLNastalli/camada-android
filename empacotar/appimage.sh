#!/bin/bash
# appimage.sh OUTPUT: makes OUTPUT/camada-android-x86_64.AppImage. Needs appimagetool (APPIMAGETOOL=path). RUNTIME=path keeps it from downloading the part that opens the AppImage.
# The libraries (WebKitGTK, video driver, sound) are still the system's.
set -euo pipefail; P="$(dirname "$(readlink -f "$0")")"; ID=io.github.plnastalli.camada_android; O="$(readlink -f "$1")"; T="$(mktemp -d)"; trap 'rm -rf --one-file-system "$T"' EXIT
"$P/arvore.sh" "$T/usr"; chmod 755 "$T"; cp "$P/$ID.desktop" "$P/$ID.png" "$T/"; cp "$P/$ID.png" "$T/.DirIcon"
cat > "$T/AppRun" <<'S'
#!/bin/sh
# options go to the engine; without options it opens the launcher, or the game if the launcher doesn't work on this system
B="$(dirname "$(readlink -f "$0")")/usr/bin"; case "$1" in --*) exec "$B/camada-android" "$@";; esac
"$B/camada-launcher" --version >/dev/null 2>&1 && exec "$B/camada-launcher" "$@"; exec "$B/camada-android" "$@"
S
chmod 755 "$T/AppRun"
ARCH=x86_64 "${APPIMAGETOOL:-appimagetool}" --no-appstream ${RUNTIME:+--runtime-file "$RUNTIME"} "$T" "$O/camada-android-x86_64.AppImage"
