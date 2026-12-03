#!/bin/sh
# Désinstalle Coffre installé par install.sh. Le coffre et les préférences sont conservés.
set -eu

BIN_DIR="$HOME/.local/bin"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}"
APP_ID="app.coffre.Coffre"
# Identifiant utilisé jusqu'à la version 0.2.0.
OLD_APP_ID="fr.cederig.Coffre"

rm -f "$BIN_DIR/coffre" \
  "$DATA_DIR/icons/hicolor/scalable/mimetypes/application-x-coffre.svg"
for id in "$APP_ID" "$OLD_APP_ID"; do
  rm -f "$DATA_DIR/icons/hicolor/scalable/apps/$id.svg" \
    "$DATA_DIR/mime/packages/$id.xml" \
    "$DATA_DIR/applications/$id.desktop"
done

# Association par défaut créée par « xdg-mime default ».
if [ -f "$CONFIG_DIR/mimeapps.list" ]; then
  sed -i -e "/^application\/x-coffre=$APP_ID\.desktop;\?$/d" \
    -e "/^application\/x-coffre=$OLD_APP_ID\.desktop;\?$/d" "$CONFIG_DIR/mimeapps.list"
fi

gtk-update-icon-cache -q -t "$DATA_DIR/icons/hicolor" 2>/dev/null || true
update-desktop-database -q "$DATA_DIR/applications" 2>/dev/null || true
update-mime-database "$DATA_DIR/mime" 2>/dev/null || true

echo "Coffre désinstallé."
echo "Vos données sont conservées :"
echo "  coffre      : $DATA_DIR/coffre/"
echo "  préférences : $CONFIG_DIR/coffre/"
echo "Supprimez ces dossiers vous-même si vous n'en avez plus besoin : un coffre supprimé ne peut pas être récupéré."
