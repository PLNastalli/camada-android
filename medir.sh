#!/bin/bash
# medir.sh [SEGUNDOS]: compara o uso de CPU, memória e placa de vídeo dos clientes do Roblox que estiverem abertos.
# Só observa: não abre, não fecha e não altera nada. Para uma comparação justa, use o mesmo jogo, no mesmo lugar, com a
# mesma resolução e a mesma qualidade, um cliente por vez. Os FPS aparecem no próprio jogo (Shift+F5).
s=${1:-30}; [[ $s =~ ^[1-9][0-9]*$ ]] || { echo "uso: $0 [segundos]"; exit 2; }
hz=$(getconf CLK_TCK)
# processos cujo executável pertence a cada cliente (inclui a janela web e os auxiliares)
grupo() { local p e; for p in /proc/[0-9]*; do [ -O "$p" ] || continue; e=$(readlink "$p/exe" 2>/dev/null); e=${e% (deleted)}; e=${e##*/}
  case "$1:$e:$(cat "$p/cgroup" 2>/dev/null)" in sober:*org.vinegarhq.Sober*|cordial:[cC]ordial*|camada:camada-android*) echo "${p#/proc/}";; esac; done; }
tempo() { local t=0 p l; for p in "$@"; do l=$(cat "/proc/$p/stat" 2>/dev/null) || continue; l=${l##*) }; set -- $l; t=$((t + ${12} + ${13})); done; echo $t; }
mem() { local p; for p in "$@"; do cat "/proc/$p/smaps_rollup" 2>/dev/null; done | awk '/^Pss:/ {s += $2} END {printf "%d", s / 1024}'; }
declare -A P A; for c in camada sober cordial; do P[$c]=$(grupo $c | tr '\n' ' '); [ -n "${P[$c]}" ] && A[$c]=$(tempo ${P[$c]}); done
[ ${#A[@]} -gt 0 ] || { echo "Nenhum cliente do Roblox aberto."; exit 1; }
sleep "$s"; V=$(nvidia-smi --query-compute-apps=pid,used_memory --format=csv,noheader,nounits 2>/dev/null; nvidia-smi pmon -c 1 -s m 2>/dev/null | awk '$1 ~ /^[0-9]+$/ {print $2", "$4}')
# AMD e Intel: o kernel conta por processo em fdinfo; o mesmo cliente do driver aparece em vários descritores
amd() { local p; for p in "$@"; do cat /proc/"$p"/fdinfo/* 2>/dev/null; echo; done | awk '/^pos:/ {c = ""} /^drm-client-id:/ {c = $2} /^drm-(memory|resident)-(vram|local)[0-9]*:/ && c != "" {k = $2 * ($3 == "MiB" ? 1024 : 1); if (k > m[c]) m[c] = k} END {for (i in m) s += m[i]; if (s) printf "%d", s / 1024}'; }
printf '%-9s %10s %12s %12s\n' cliente "CPU (%)" "memória MB" "vídeo MB"
for c in camada sober cordial; do [ -n "${A[$c]:-}" ] || continue; d=$(( $(tempo ${P[$c]}) - ${A[$c]} ))
  g=$(sort -u <<<"$V" | awk -F', *' -v l=" ${P[$c]}" 'index(l, " "$1" ") && $2 ~ /^[0-9]+$/ && $2 > m[$1] {m[$1] = $2} END {for (i in m) s += m[i]; print s ? s : "-"}'); [ "$g" != - ] || { g=$(amd ${P[$c]}); g=${g:--}; }
  printf '%-9s %10s %12s %12s\n' $c "$(awk "BEGIN {printf \"%.0f\", 100 * $d / $hz / $s}")" "$(mem ${P[$c]})" "$g"; done
echo "CPU: 100% = um núcleo inteiro. Memória: PSS (a parte compartilhada é dividida entre os processos)."
