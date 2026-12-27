#!/bin/bash
# Opens Roblox with the program built in this folder. The options are the same as camada-android's (--help).
cd "$(dirname "$(readlink -f "$0")")" || exit 1
B=android/target/x86_64-unknown-linux-gnu/release/camada-android
[ -x "$B" ] || ./build.sh || exit 1
[ -n "$CAMADA_DADOS" ] || { [ -d dados ] && export CAMADA_DADOS="$PWD/dados"; }
exec "$B" "$@"
