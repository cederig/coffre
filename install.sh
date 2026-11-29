#!/bin/sh
# Compile Coffre et l'installe pour l'utilisateur courant (binaire, icône, entrée de menu).
set -eu

cd "$(dirname "$0")"

BIN_DIR="$HOME/.local/bin"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
APP_ID="fr.cederig.Coffre"

cargo build --release

install -Dm755 target/release/coffre "$BIN_DIR/coffre"
install -Dm644 "assets/$APP_ID.svg" "$DATA_DIR/icons/hicolor/scalable/apps/$APP_ID.svg"
install -Dm644 "assets/$APP_ID.svg" "$DATA_DIR/icons/hicolor/scalable/mimetypes/application-x-coffre.svg"
install -Dm644 "$APP_ID.xml" "$DATA_DIR/mime/packages/$APP_ID.xml"
# Exec en chemin absolu : le lanceur GNOME n'a pas toujours ~/.local/bin dans son PATH.
sed "s|^Exec=coffre|Exec=$BIN_DIR/coffre|" "$APP_ID.desktop" > "$DATA_DIR/applications/$APP_ID.desktop"
chmod 644 "$DATA_DIR/applications/$APP_ID.desktop"

gtk-update-icon-cache -q -t "$DATA_DIR/icons/hicolor" 2>/dev/null || true
update-desktop-database -q "$DATA_DIR/applications" 2>/dev/null || true
update-mime-database "$DATA_DIR/mime" 2>/dev/null || true
# Les fichiers .coffre s'ouvrent avec Coffre par double-clic.
xdg-mime default "$APP_ID.desktop" application/x-coffre 2>/dev/null || true

echo "Coffre installé : lancez-le depuis le menu des applications ou avec « coffre »."
