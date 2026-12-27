#!/bin/bash
# conferir-protecao.sh PROGRAMA: tenta usar o programa pronto do jeito que um executor usaria, e falha se algum jeito funcionar.
# A compilação e a publicação de versões passam por aqui: uma versão pública sem a proteção não sai. Não precisa do Roblox.
[ "$(id -u)" != 0 ] || { echo "Rode sem ser administrador: para ele nenhum processo é fechado."; exit 1; }
set -uo pipefail; B="$(readlink -f "${1:?uso: conferir-protecao.sh PROGRAMA}")"; T="$(mktemp -d /var/tmp/camada.XXXXXX)"; trap 'rm -rf "$T"' EXIT; ruim=0
diz() { if [ "$1" = 0 ]; then echo "ok     $2"; else echo "FALHA  $2"; ruim=1; fi; }
mkdir -p "$T/assets/content" "$T/casa"; export HOME="$T/casa" CAMADA_DADOS="$T/dados" CAMADA_SEM_ATUALIZAR=1 CAMADA_GAMEMODE=0; unset XDG_DATA_HOME DISPLAY WAYLAND_DISPLAY
# um "motor" que não é da Roblox e deixa uma marca se chegar a rodar
printf '%s\n' '#include <stdio.h>' '#include <stdlib.h>' '__attribute__((constructor)) static void c(void) { char *p = getenv("MARCA"); FILE *f = p ? fopen(p, "a") : 0; if (f) { fputs("x", f); fclose(f); } }' 'int JNI_OnLoad(void *v, void *r) { return 0x10006; }' > "$T/m.c"
cc -shared -fPIC -o "$T/libroblox.so" "$T/m.c" || exit 1
for modo in "" --sem-sandbox; do
  s="$(timeout 60 "$B" --testar-protecao $modo 2>&1)"; r=$?; [ $r = 0 ] && [ "$(grep -c '^\[proteção\] ok ' <<<"$s")" = 4 ]; diz $? "o programa confere a si mesmo ${modo:-isolado}"
  s="$(LD_PRELOAD="$T/libroblox.so" timeout 60 "$B" --testar-protecao $modo 2>&1)"; diz $? "biblioteca de fora não entra ${modo:-isolado}"
  for abre in --jogar --so-carregar; do
    env MARCA="$T/marca" CAMADA_ASSETS="$T/assets" timeout 60 "$B" $abre $modo "$T/libroblox.so" >/dev/null 2>&1; r=$?; [ $r != 0 ] && [ $r != 124 ] && [ ! -e "$T/marca" ]; diz $? "motor que não é da Roblox não abre: $abre ${modo:-isolado}"; rm -f "$T/marca"; done
done
env MARCA="$T/marca" CAMADA_SANDBOX=1 CAMADA_ASSETS="$T/assets" timeout 60 "$B" --jogar "$T/libroblox.so" >/dev/null 2>&1; r=$?; [ $r != 0 ] && [ $r != 124 ] && [ ! -e "$T/marca" ]; diz $? "motor que não é da Roblox não abre: como se já estivesse isolado"
[ $ruim = 0 ] || { echo "A proteção contra trapaças está faltando ou não funciona neste programa."; exit 1; }
