#!/bin/bash
# The old name of install.sh, kept because its address is in people's notes and scripts. Every option works, the old names included.
set -euo pipefail
P="$(dirname "$(readlink -f "$0")")"
# only from the project's folder: an install.sh next to a downloaded copy may belong to some other program
if [ -f "$P/install.sh" ] && [ -f "$P/android/src/atualiza.rs" ]; then exec bash "$P/install.sh" "$@"; fi
command -v curl >/dev/null || { echo "Install curl first."; exit 1; }
I="$(mktemp)"; trap 'rm -f "$I"' EXIT
curl -fsSL --proto '=https' https://raw.githubusercontent.com/PLNastalli/camada-android/main/install.sh -o "$I" || { echo "Couldn't download the installer. Check your internet and try again."; exit 1; }
bash "$I" "$@"
