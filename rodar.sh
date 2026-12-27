#!/bin/bash
# Abre o Roblox com o programa compilado nesta pasta. As opções são as mesmas do camada-android (--ajuda).
cd "$(dirname "$(readlink -f "$0")")" || exit 1
B=android/target/x86_64-unknown-linux-gnu/release/camada-android
[ -x "$B" ] || ./compilar.sh || exit 1
[ -n "$CAMADA_DADOS" ] || { [ -d dados ] && export CAMADA_DADOS="$PWD/dados"; }
exec "$B" "$@"
