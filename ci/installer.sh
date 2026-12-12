#!/bin/sh
set -e
ici="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/256x256/apps"
cp "$ici/Vrac" "$HOME/.local/bin/vrac"
chmod +x "$HOME/.local/bin/vrac"
cp "$ici/vrac.png" "$HOME/.local/share/icons/hicolor/256x256/apps/vrac.png"
sed -e "s|@EXEC@|$HOME/.local/bin/vrac|" -e "s|@ICON@|vrac|" "$ici/vrac.desktop" > "$HOME/.local/share/applications/vrac.desktop"
# Vrac s'appelait Lanceur : retire l'ancienne entrée du menu (les réglages sont repris par l'appli).
rm -f "$HOME/.local/bin/lanceur" "$HOME/.local/share/applications/lanceur.desktop" "$HOME/.local/share/icons/hicolor/256x256/apps/lanceur.png"
echo "Vrac est installé. Cherche « Vrac » dans le menu des applications, ou lance ~/.local/bin/vrac."
