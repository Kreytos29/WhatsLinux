#!/usr/bin/env bash
# Prueba configuraciones de memoria: reinicia la app con cada una y mide
M=~/Documentos/WhatsLinux/herramientas/medir.sh
prueba() {
  pkill -x whatslinux; sleep 2
  (env "$@" nohup ~/.local/bin/whatslinux >/dev/null 2>&1 &)
  sleep 90
  echo "== $* =="; $M $(pgrep -x whatslinux) 24 5 | tail -2
}
prueba WL_MEM_LIMIT_MB=800
prueba WL_MEM_LIMIT_MB=800 JSC_useFTLJIT=false
pkill -x whatslinux; sleep 2; (nohup ~/.local/bin/whatslinux >/dev/null 2>&1 &)
echo FIN
