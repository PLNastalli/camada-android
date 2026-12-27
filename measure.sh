#!/bin/bash
# measure.sh [SECONDS]: compares the CPU, memory and graphics card usage of whichever Roblox clients are open.
# It only watches: it doesn't open, close or change anything. For a fair comparison, use the same game, at the same spot, with the
# same resolution and quality, one client at a time. The FPS show in the game itself (Shift+F5).
s=${1:-30}; [[ $s =~ ^[1-9][0-9]*$ ]] || { echo "usage: $0 [seconds]"; exit 2; }
hz=$(getconf CLK_TCK)
# processes whose program belongs to each client (web window and helpers included)
grupo() { local p e; for p in /proc/[0-9]*; do [ -O "$p" ] || continue; e=$(readlink "$p/exe" 2>/dev/null); e=${e% (deleted)}; e=${e##*/}
  case "$1:$e:$(cat "$p/cgroup" 2>/dev/null)" in sober:*org.vinegarhq.Sober*|cordial:[cC]ordial*|camada:camada-android*) echo "${p#/proc/}";; esac; done; }
tempo() { local t=0 p l; for p in "$@"; do l=$(cat "/proc/$p/stat" 2>/dev/null) || continue; l=${l##*) }; set -- $l; t=$((t + ${12} + ${13})); done; echo $t; }
mem() { local p; for p in "$@"; do cat "/proc/$p/smaps_rollup" 2>/dev/null; done | awk '/^Pss:/ {s += $2} END {printf "%d", s / 1024}'; }
declare -A P A; for c in camada sober cordial; do P[$c]=$(grupo $c | tr '\n' ' '); [ -n "${P[$c]}" ] && A[$c]=$(tempo ${P[$c]}); done
[ ${#A[@]} -gt 0 ] || { echo "No Roblox client is open."; exit 1; }
sleep "$s"; V=$(nvidia-smi --query-compute-apps=pid,used_memory --format=csv,noheader,nounits 2>/dev/null; nvidia-smi pmon -c 1 -s m 2>/dev/null | awk '$1 ~ /^[0-9]+$/ {print $2", "$4}')
# AMD and Intel: the kernel counts per process in fdinfo; the same driver client shows up in several descriptors
amd() { local p; for p in "$@"; do cat /proc/"$p"/fdinfo/* 2>/dev/null; echo; done | awk '/^pos:/ {c = ""} /^drm-client-id:/ {c = $2} /^drm-(memory|resident)-(vram|local)[0-9]*:/ && c != "" {k = $2 * ($3 == "MiB" ? 1024 : 1); if (k > m[c]) m[c] = k} END {for (i in m) s += m[i]; if (s) printf "%d", s / 1024}'; }
printf '%-9s %10s %12s %12s\n' client "CPU (%)" "memory MB" "video MB"
for c in camada sober cordial; do [ -n "${A[$c]:-}" ] || continue; d=$(( $(tempo ${P[$c]}) - ${A[$c]} ))
  g=$(sort -u <<<"$V" | awk -F', *' -v l=" ${P[$c]}" 'index(l, " "$1" ") && $2 ~ /^[0-9]+$/ && $2 > m[$1] {m[$1] = $2} END {for (i in m) s += m[i]; print s ? s : "-"}'); [ "$g" != - ] || { g=$(amd ${P[$c]}); g=${g:--}; }
  printf '%-9s %10s %12s %12s\n' $c "$(awk "BEGIN {printf \"%.0f\", 100 * $d / $hz / $s}")" "$(mem ${P[$c]})" "$g"; done
echo "CPU: 100% = one whole core. Memory: PSS (the shared part is split among the processes)."
