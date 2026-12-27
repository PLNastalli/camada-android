#!/bin/bash
# check-protection.sh PROGRAM: tries to use the finished program the way an executor would, and fails if any way works.
# Builds and releases go through here: a public version without the protection doesn't come out. It doesn't need Roblox.
[ "$(id -u)" != 0 ] || { echo "Run this as a normal user: no process is closed to the administrator."; exit 1; }
set -uo pipefail; B="$(readlink -f "${1:?usage: check-protection.sh PROGRAM}")"; T="$(mktemp -d /var/tmp/camada.XXXXXX)"; trap 'rm -rf "$T"' EXIT; ruim=0
diz() { if [ "$1" = 0 ]; then echo "ok     $2"; else echo "FAILED $2"; ruim=1; fi; }
mkdir -p "$T/assets/content" "$T/casa"; export HOME="$T/casa" CAMADA_DADOS="$T/dados" CAMADA_SEM_ATUALIZAR=1 CAMADA_GAMEMODE=0; unset XDG_DATA_HOME DISPLAY WAYLAND_DISPLAY
# an "engine" that isn't Roblox's and leaves a mark if it ever runs
printf '%s\n' '#include <stdio.h>' '#include <stdlib.h>' '__attribute__((constructor)) static void c(void) { char *p = getenv("MARCA"); FILE *f = p ? fopen(p, "a") : 0; if (f) { fputs("x", f); fclose(f); } }' 'int JNI_OnLoad(void *v, void *r) { return 0x10006; }' > "$T/m.c"
cc -shared -fPIC -o "$T/libroblox.so" "$T/m.c" || exit 1
for modo in "" --no-sandbox; do
  s="$(timeout 60 "$B" --test-protection $modo 2>&1)"; r=$?; [ $r = 0 ] && [ "$(grep -c '^\[protection\] ok ' <<<"$s")" = 4 ]; diz $? "the program checks itself ${modo:-sandboxed}"
  s="$(LD_PRELOAD="$T/libroblox.so" timeout 60 "$B" --test-protection $modo 2>&1)"; diz $? "an outside library doesn't get in ${modo:-sandboxed}"
  for abre in --play --load-only; do
    env MARCA="$T/marca" CAMADA_ASSETS="$T/assets" timeout 60 "$B" $abre $modo "$T/libroblox.so" >/dev/null 2>&1; r=$?; [ $r != 0 ] && [ $r != 124 ] && [ ! -e "$T/marca" ]; diz $? "an engine that isn't Roblox's doesn't open: $abre ${modo:-sandboxed}"; rm -f "$T/marca"; done
done
env MARCA="$T/marca" CAMADA_SANDBOX=1 CAMADA_ASSETS="$T/assets" timeout 60 "$B" --play "$T/libroblox.so" >/dev/null 2>&1; r=$?; [ $r != 0 ] && [ $r != 124 ] && [ ! -e "$T/marca" ]; diz $? "an engine that isn't Roblox's doesn't open: as if already sandboxed"
[ $ruim = 0 ] || { echo "The protection against cheats is missing or doesn't work in this program."; exit 1; }
