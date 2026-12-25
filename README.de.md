# Coffre

[English](README.md) · [Français](README.fr.md) · **Deutsch** · [Español](README.es.md)

Ein Passwortmanager für Linux und Windows, geschrieben in Rust mit [GPUI](https://www.gpui.rs) (der Oberflächen-Engine von Zed) und den Komponenten von [GPUI Kit](https://gpui-kit.com). „Coffre“ ist das französische Wort für „Truhe“, wie in *coffre-fort*, dem Tresor.

## Funktionen

- **Starke Verschlüsselung**: Argon2id (64 MiB, 3 Durchläufe) zur Ableitung des Schlüssels, XChaCha20-Poly1305 zur Verschlüsselung, authentifizierter Header
- **Mehrere Tresore**: beliebige `.coffre`-Dateien öffnen oder anlegen. Der zuletzt geöffnete Tresor wird beim Start wieder geöffnet, sein Pfad steht in der Titelleiste
- **Vollständige Einträge**: Titel, Benutzername, Passwort, URL, Beschreibung, Tags, Kategorie und Favorit, dazu das Datum der Erstellung, der letzten Änderung und des letzten Passwortwechsels
- **Sofortige Suche** mit Filtern nach Favoriten und Kategorie; Einträge anlegen, bearbeiten und löschen (mit Bestätigung)
- **Eigene Kategorien**: anlegen (Schaltfläche „+“ im Menü oder im Formular), umbenennen und umfärben (Stift beim Überfahren mit der Maus), löschen, ohne Einträge zu verlieren
- **Passwortgenerator**: Länge, Großbuchstaben, Ziffern, Sonderzeichen, verwechselbare Zeichen
- **Realistische Stärkeanzeige** ([zxcvbn](https://crates.io/crates/zxcvbn)): Sie erkennt häufige Wörter, Tastaturmuster, Folgen, Datumsangaben und vorhersehbare Ersetzungen sowie Wörter aus dem Titel oder dem Benutzernamen. Sie zeigt die geschätzte Zeit zum Knacken des Passworts und die gefundene Schwachstelle
- **Zwischenablage wird automatisch geleert**, 30 s nach dem Kopieren
- **Export und Import**: verschlüsselter Export in eine `.coffre`-Datei, mit dem Master-Passwort oder einem anderen Passwort; beim Import werden die Einträge zusammengeführt (die neueste Version gewinnt)
- **Änderung des Master-Passworts**
- **Automatische Sperre** nach 5 Minuten Inaktivität
- **Dunkles und helles Design**
- **Vier Sprachen**: Englisch, Französisch, Deutsch und Spanisch. Coffre folgt der Systemsprache; im Menü oder auf dem Entsperrbildschirm lässt sich eine andere wählen
- **Öffnen per Doppelklick** einer `.coffre`-Datei (oder `coffre pfad/zur/datei.coffre`)

## Tastenkürzel

| Tastenkürzel | Aktion |
|---|---|
| `Strg+N` | Neuer Eintrag |
| `Strg+F` | Suchen |
| `Strg+S` | Eintrag speichern |
| `Strg+L` | Sperren |
| `Esc` | Abbrechen / schließen |

## Installation

Fertige Versionen gibt es auf der Seite [Releases](https://github.com/cederig/coffre/releases) des Repositorys.

### Debian, Ubuntu und Derivate

Laden Sie die neueste Version herunter, [coffre_amd64.deb](https://github.com/cederig/coffre/releases/latest/download/coffre_amd64.deb), dann:

```sh
sudo apt install ./coffre_amd64.deb
```

Das Paket installiert das Programm `/usr/bin/coffre`, den Menüeintrag, das Symbol und den MIME-Typ, sodass sich `.coffre`-Dateien per Doppelklick öffnen. Es läuft unter Ubuntu 22.04 und Debian 12 sowie neueren Versionen. Deinstallation: `sudo apt remove coffre`. Ihre Tresore werden nicht gelöscht.

### Snap

Aus dem Snap Store:

```sh
sudo snap install coffre
```

Oder aus der Datei `coffre_<version>_amd64.snap` eines Releases (nicht vom Store signiert, daher `--dangerous`):

```sh
sudo snap install --dangerous ./coffre_<version>_amd64.snap
```

Das Snap ist abgeschottet: Es greift nur über die Dateiauswahl auf Ihre Dateien zu (Öffnen, Anlegen, Import und Export). Der Pfad in der Titelleiste ist dann derjenige, den das System der Datei zuweist (`/run/user/…/doc/…`). `.coffre`-Dateien lassen sich nicht per Doppelklick öffnen, weil ein Snap keinen MIME-Typ anmelden kann.

### Windows

Laden Sie die neueste Version herunter, [coffre-windows-x64.zip](https://github.com/cederig/coffre/releases/latest/download/coffre-windows-x64.zip), entpacken Sie sie und starten Sie `coffre.exe`. Eine Installation ist nicht nötig.

Das Programm ist nicht signiert: Beim ersten Start zeigt Windows SmartScreen eventuell „Der Computer wurde durch Windows geschützt“ an. Klicken Sie auf **Weitere Informationen** und dann auf **Trotzdem ausführen**. Um eine `.coffre`-Datei per Doppelklick zu öffnen, wählen Sie **Öffnen mit…** und dann `coffre.exe`.

### Aus dem Quellcode (Linux)

Sie brauchen Rust 1.92 oder neuer (die in `Cargo.toml` angegebene Mindestversion): prüfen mit `rustc --version`, aktualisieren mit `rustup update stable`. Außerdem werden die Entwicklungsbibliotheken benötigt, die GPUI verwendet. Unter Debian/Ubuntu:

```sh
sudo apt install libfontconfig-dev libfreetype-dev libwayland-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libx11-xcb-dev libxcb1-dev
```

Dann:

```sh
./install.sh
```

Das Skript kompiliert im Release-Modus und installiert dann für den aktuellen Benutzer:

- das Programm in `~/.local/bin`;
- das Symbol in `~/.local/share/icons`;
- den Menüeintrag `app.coffre.Coffre.desktop`. Dieser Dateiname muss der Fensterkennung entsprechen, damit GNOME das richtige Symbol im Dock anzeigt;
- den MIME-Typ `application/x-coffre` (`app.coffre.Coffre.xml`), damit `.coffre`-Dateien das Symbol der Anwendung tragen und sich mit Coffre öffnen.

Zum Deinstallieren:

```sh
./uninstall.sh
```

Das Skript entfernt das Programm, das Symbol, den Menüeintrag und den MIME-Typ. Tresor und Einstellungen bleiben erhalten; löschen Sie `~/.local/share/coffre/` und `~/.config/coffre/` selbst, wenn Sie sie nicht mehr brauchen.

Um das `.deb`-Paket lokal zu bauen: `cargo install cargo-deb`, dann `cargo deb`. Das Paket landet in `target/debian/`. Es hängt von der glibc-Version des Rechners ab, auf dem es gebaut wurde.

## Dateien

| | Standardtresor | Einstellungen |
|---|---|---|
| Linux (`.deb`, Quellcode) | `~/.local/share/coffre/main.coffre` | `~/.config/coffre/settings.json` |
| Snap | `~/snap/coffre/common/data/main.coffre` | `~/snap/coffre/common/config/settings.json` |
| Windows | `%APPDATA%\Coffre\data\main.coffre` | `%APPDATA%\Coffre\config\settings.json` |

Im Snap liegt der Tresor in `common`, einem Ordner, den alle Revisionen gemeinsam nutzen: Ein `snap revert` holt also keine ältere Version des Tresors zurück.

Der Tresor hat dasselbe Format wie die Exporte. Er wird atomar geschrieben; unter Linux hat er die Berechtigungen `0600`. Die Einstellungen enthalten das Design, die Sprache, die Sperrzeit, die Fenstergröße und den zuletzt geöffneten Tresor.

Das Master-Passwort lässt sich nicht wiederherstellen. Exportieren Sie regelmäßig eine Sicherung.

## Übersetzungen

Die Texte liegen in `locales/`, eine Datei pro Sprache. Um eine Sprache hinzuzufügen, übersetzen Sie `locales/en.json` in eine neue Datei und tragen sie in `src/i18n.rs` ein (`LANGUAGES` und `FILES` in den Tests). Die Tests prüfen, dass kein Text fehlt.

## Lizenz

Coffre steht unter der MIT-Lizenz (siehe [LICENSE](LICENSE)).
