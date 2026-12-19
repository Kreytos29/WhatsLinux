#!/usr/bin/env bash
# hilos.sh [segundos] -> CPU y despertares por hilo de toda la app
T=${1:-120}; R=$(pgrep -x whatslinux)
kids() { echo $1; for c in $(cat /proc/$1/task/*/children 2>/dev/null); do kids $c; done; }
snap() { for p in $(kids $R); do for t in /proc/$p/task/*; do
  echo "$p/${t##*/} $(awk '{print $14+$15}' $t/stat 2>/dev/null) $(awk '/^voluntary_ctxt/{print $2}' $t/status 2>/dev/null) $(cat /proc/$p/comm)|$(cat $t/comm)"; done; done; }
snap > /tmp/h0; sleep $T; snap > /tmp/h1
join <(sort /tmp/h0) <(sort /tmp/h1) | awk -v T=$T -v hz=$(getconf CLK_TCK) '{cpu=($5-$2)/hz/T*100; wk=($6-$3)/T; if(cpu>0.05||wk>2) printf "%6.2f%%  %6.0f desp/s  %s\n", cpu, wk, $7}' | sort -rn | head -20
