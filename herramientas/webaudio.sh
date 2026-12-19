#!/usr/bin/env bash
M=~/Documentos/WhatsLinux/herramientas/medir.sh
pkill -x whatslinux; sleep 2; (WL_WEBAUDIO=0 nohup ~/.local/bin/whatslinux >/dev/null 2>&1 &); sleep 90
echo "== sin WebAudio, visible =="; $M $(pgrep -x whatslinux) 12 5 | tail -2
~/.local/bin/whatslinux --alternar; sleep 30
echo "== sin WebAudio, oculta =="; $M $(pgrep -x whatslinux) 12 5 | tail -2
~/.local/bin/whatslinux --alternar
echo FIN
