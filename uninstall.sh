#!/bin/sh
# Désinstalle Coffre installé par install.sh. Le coffre et les préférences sont conservés.
set -eu

BIN_DIR="$HOME/.local/bin"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}"
APP_ID="fr.cederig.Coffre"

rm -f "$BIN_DIR/coffre" \
  "$DATA_DIR/icons/hicolor/scalable/apps/$APP_ID.svg" \
  "$DATA_DIR/icons/hicolor/scalable/mimetypes/application-x-coffre.svg" \
  "$DATA_DIR/mime/packages/$APP_ID.xml" \
  "$DATA_DIR/applications/$APP_ID.desktop"

# Association par défaut créée par « xdg-mime default ».
if [ -f "$CONFIG_DIR/mimeapps.list" ]; then
  sed -i "/^application\/x-coffre=$APP_ID\.desktop;\?$/d" "$CONFIG_DIR/mimeapps.list"
fi

gtk-update-icon-cache -q -t "$DATA_DIR/icons/hicolor" 2>/dev/null || true
update-desktop-database -q "$DATA_DIR/applications" 2>/dev/null || true
update-mime-database "$DATA_DIR/mime" 2>/dev/null || true

echo "Coffre désinstallé."
echo "Vos données sont conservées :"
echo "  coffre      : $DATA_DIR/coffre/"
echo "  préférences : $CONFIG_DIR/coffre/"
echo "Supprimez ces dossiers vous-même si vous n'en avez plus besoin : un coffre supprimé ne peut pas être récupéré."
