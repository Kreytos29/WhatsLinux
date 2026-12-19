#!/usr/bin/env bash
# Compila e instala WhatsLinux para el usuario actual (sin sudo).
set -e
cd "$(dirname "$0")"
cargo build --release
install -Dm755 target/release/whatslinux ~/.local/bin/whatslinux
install -Dm644 datos/whatslinux.png ~/.local/share/icons/hicolor/256x256/apps/whatslinux.png
mkdir -p ~/.local/share/applications
sed "s|^Exec=whatslinux|Exec=$HOME/.local/bin/whatslinux|" datos/whatslinux.desktop > ~/.local/share/applications/whatslinux.desktop
if [[ "${1:-}" == "--autoinicio" ]]; then
  mkdir -p ~/.config/autostart
  sed "s|^Exec=whatslinux$|Exec=$HOME/.local/bin/whatslinux --oculto|" datos/whatslinux.desktop > ~/.config/autostart/whatslinux.desktop
  echo "Autoinicio activado (arranca escondido en la bandeja)."
fi
gtk-update-icon-cache -q ~/.local/share/icons/hicolor 2>/dev/null || true
update-desktop-database -q ~/.local/share/applications 2>/dev/null || true
echo "Instalado: busca «WhatsLinux» en tu menú."
