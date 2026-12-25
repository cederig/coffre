# Coffre

**English** · [Français](README.fr.md) · [Deutsch](README.de.md) · [Español](README.es.md)

A password manager for Linux and Windows, written in Rust with [GPUI](https://www.gpui.rs) (the UI engine behind Zed) and the [GPUI Kit](https://gpui-kit.com) components. "Coffre" is French for "chest", as in *coffre-fort*, a safe.

## Features

- **Strong encryption**: Argon2id (64 MiB, 3 passes) to derive the key, XChaCha20-Poly1305 to encrypt, authenticated header
- **Multiple vaults**: open or create any `.coffre` file. The last one opened is reopened at startup, and its path is shown in the title bar
- **Complete entries**: title, username, password, URL, description, tags, category and favorite, plus the dates of creation, modification and last password change
- **Instant search**, with filters by favorites and category; create, edit and delete entries (with confirmation)
- **Custom categories**: create them ("+" button in the menu or the form), rename and recolor them (pencil on hover), delete them without losing entries
- **Password generator**: length, uppercase, digits, symbols, ambiguous characters
- **Realistic strength meter** ([zxcvbn](https://crates.io/crates/zxcvbn)): it detects common words, keyboard patterns, sequences, dates and predictable substitutions, as well as words taken from the title or username. It shows the estimated time to crack the password and the weakness found
- **Clipboard cleared automatically** 30 s after a copy
- **Export and import**: encrypted export to a `.coffre` file, with the master password or a different one; import merges entries (the most recent version wins)
- **Master password change**
- **Automatic locking** after 5 minutes of inactivity
- **Dark and light themes**
- **Four languages**: English, French, German and Spanish. Coffre follows the system language; you can choose another one in the menu or on the unlock screen
- **Double-click to open** a `.coffre` file (or `coffre path/to/file.coffre`)

## Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+N` | New entry |
| `Ctrl+F` | Search |
| `Ctrl+S` | Save the entry |
| `Ctrl+L` | Lock |
| `Esc` | Cancel / close |

## Installation

Prebuilt versions are on the repository's [Releases](https://github.com/cederig/coffre/releases) page.

### Debian, Ubuntu and derivatives

Download the latest version, [coffre_amd64.deb](https://github.com/cederig/coffre/releases/latest/download/coffre_amd64.deb), then:

```sh
sudo apt install ./coffre_amd64.deb
```

The package installs the `/usr/bin/coffre` binary, the menu entry, the icon and the MIME type, so `.coffre` files open with a double-click. It works on Ubuntu 22.04 and Debian 12, and on later versions. To uninstall it: `sudo apt remove coffre`. Your vaults are not deleted.

### Snap

From the Snap Store:

```sh
sudo snap install coffre
```

Or from the `coffre_<version>_amd64.snap` file of a release (not signed by the Store, hence `--dangerous`):

```sh
sudo snap install --dangerous ./coffre_<version>_amd64.snap
```

The snap is confined: it only reaches your files through the file picker (open, create, import and export). The path in the title bar is then the one the system assigns to the file (`/run/user/…/doc/…`). `.coffre` files do not open with a double-click, because a snap cannot declare a MIME type.

### Windows

Download the latest version, [coffre-windows-x64.zip](https://github.com/cederig/coffre/releases/latest/download/coffre-windows-x64.zip), extract it and run `coffre.exe`. No installation is needed.

The executable is not signed: on first launch, Windows SmartScreen may show "Windows protected your PC". Click **More info**, then **Run anyway**. To open a `.coffre` file with a double-click, use **Open with…** and choose `coffre.exe`.

### From source (Linux)

You need Rust 1.92 or later (the minimum version declared in `Cargo.toml`): check with `rustc --version` and update with `rustup update stable`. You also need the development libraries used by GPUI. On Debian/Ubuntu:

```sh
sudo apt install libfontconfig-dev libfreetype-dev libwayland-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libx11-xcb-dev libxcb1-dev
```

Then:

```sh
./install.sh
```

The script builds in release mode, then installs for the current user:

- the binary in `~/.local/bin`;
- the icon in `~/.local/share/icons`;
- the menu entry `app.coffre.Coffre.desktop`. This file name must match the window identifier for GNOME to show the right icon in the dock;
- the MIME type `application/x-coffre` (`app.coffre.Coffre.xml`), so that `.coffre` files have the application's icon and open with Coffre.

To uninstall:

```sh
./uninstall.sh
```

The script removes the binary, the icon, the menu entry and the MIME type. The vault and preferences are kept; delete `~/.local/share/coffre/` and `~/.config/coffre/` yourself if you no longer need them.

To build the `.deb` package locally: `cargo install cargo-deb`, then `cargo deb`. The package is created in `target/debian/`. It depends on the glibc version of the machine that built it.

## Files

| | Default vault | Preferences |
|---|---|---|
| Linux (`.deb`, source) | `~/.local/share/coffre/main.coffre` | `~/.config/coffre/settings.json` |
| Snap | `~/snap/coffre/common/data/main.coffre` | `~/snap/coffre/common/config/settings.json` |
| Windows | `%APPDATA%\Coffre\data\main.coffre` | `%APPDATA%\Coffre\config\settings.json` |

In the snap, the vault is stored in `common`, a folder shared by all revisions: a `snap revert` therefore does not bring back an older version of the vault.

The vault has the same format as exports. It is written atomically; on Linux, its permissions are `0600`. The preferences hold the theme, the language, the locking delay, the window size and the last vault opened.

The master password cannot be recovered. Remember to export a backup regularly.

## Translations

The texts are in `locales/`, one file per language. To add a language, translate `locales/en.json` into a new file and declare it in `src/i18n.rs` (`LANGUAGES`, and `FILES` in the tests). The tests check that no text is missing.

## License

Coffre is distributed under the MIT license (see [LICENSE](LICENSE)).
