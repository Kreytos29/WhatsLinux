#!/usr/bin/env bash
M=~/Documentos/WhatsLinux/herramientas/medir.sh
sleep 90
echo "== visible =="; $M $(pgrep -x whatslinux) 12 5 | tail -2
P=$(pgrep -f WebKitWebProcess | while read p; do echo "$(awk '/^Pss:/{print $2}' /proc/$p/smaps_rollup) $p"; done | sort -n | tail -1 | cut -d' ' -f2)
echo "-- hilos ocupados (visible) --"; top -H -b -n2 -d3 -p $P | awk '/^ *PID/{c++} c==2' | sed -n 2,6p | awk '{print $9"% "$12}'
echo "-- hilos app --"; top -H -b -n2 -d3 -p $(pgrep -x whatslinux) | awk '/^ *PID/{c++} c==2' | sed -n 2,4p | awk '{print $9"% "$12}'
~/.local/bin/whatslinux --alternar; sleep 30
echo "== oculta =="; $M $(pgrep -x whatslinux) 12 5 | tail -2
~/.local/bin/whatslinux --alternar
echo FIN
