#!/usr/bin/env bash
# medir.sh PID_RAIZ [muestras] [intervalo_s] -> RAM (PSS) y CPU de un proceso y todos sus hijos
root=$1; n=${2:-6}; iv=${3:-5}
kids() { echo $1; for c in $(cat /proc/$1/task/*/children 2>/dev/null); do kids $c; done; }
tot_pss=0; tot_cpu0=0
ticks() { local s=0; for p in $(kids $root); do [[ -r /proc/$p/stat ]] && s=$((s + $(awk '{print $14+$15}' /proc/$p/stat))); done; echo $s; }
hz=$(getconf CLK_TCK)
t0=$(ticks); s0=$(date +%s.%N)
sum=0; max=0
for i in $(seq $n); do
  pss=0; for p in $(kids $root); do v=$(awk '/^Pss:/{print $2}' /proc/$p/smaps_rollup 2>/dev/null); pss=$((pss + ${v:-0})); done
  pss=$((pss/1024)); sum=$((sum+pss)); (( pss > max )) && max=$pss
  sleep $iv
done
t1=$(ticks); s1=$(date +%s.%N)
echo "procesos: $(kids $root | wc -l)"
for p in $(kids $root); do printf "  %-18s %5d MB\n" "$(cat /proc/$p/comm 2>/dev/null)" $(( $(awk '/^Pss:/{print $2}' /proc/$p/smaps_rollup 2>/dev/null || echo 0)/1024 )); done
echo "RAM media: $((sum/n)) MB   máx: $max MB"
awk -v a=$t0 -v b=$t1 -v x=$s0 -v y=$s1 -v hz=$hz 'BEGIN{printf "CPU media: %.2f %% de un núcleo\n", (b-a)/hz/(y-x)*100}'
