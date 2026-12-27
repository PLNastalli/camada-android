#!/bin/bash
# flatpak.sh SAIDA: gera SAIDA/camada-android.flatpak só com o comando flatpak. Precisa do org.gnome.Platform//50 instalado.
set -euo pipefail; P="$(dirname "$(readlink -f "$0")")"; ID=io.github.plnastalli.camada_android; O="$(readlink -f "$1")"; T="$(mktemp -d)"; trap 'rm -rf --one-file-system "$T"' EXIT
flatpak build-init "$T/app" $ID org.gnome.Platform org.gnome.Platform 50
"$P/arvore.sh" "$T/app/files"
# sem acesso a arquivos pessoais (só à própria pasta de capturas) nem ao D-Bus, fora os avisos do sistema; "input" é para controles
flatpak build-finish "$T/app" --command=camada-launcher --filesystem=xdg-pictures/camada-android:create --share=network --share=ipc --socket=wayland --socket=fallback-x11 --socket=pulseaudio --device=dri --talk-name=org.freedesktop.Notifications
sed -i "s/^devices=dri;/devices=dri;input;/" "$T/app/metadata"; grep -q "^devices=dri;input;" "$T/app/metadata" # flatpak antigo não aceita --device=input
flatpak build-export --disable-sandbox "$T/repo" "$T/app"
flatpak build-bundle "$T/repo" "$O/camada-android.flatpak" $ID --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo
