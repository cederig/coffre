# Coffre

Gestionnaire de mots de passe pour Linux et Windows, écrit en Rust avec [GPUI](https://www.gpui.rs) (le moteur d'interface de Zed) et les composants de [GPUI Kit](https://gpui-kit.com).

## Fonctionnalités

- Coffre chiffré : **Argon2id** (64 MiB, 3 passes) pour dériver la clé, **XChaCha20-Poly1305** pour chiffrer, en-tête authentifié
- Entrées avec titre, identifiant, mot de passe, URL, description, tags, catégorie et favori, plus les dates de création, de modification et de changement du mot de passe
- Création, modification et suppression (avec confirmation), recherche instantanée, filtres par favoris et par catégorie
- Catégories personnalisables : création (bouton « + » du menu ou du formulaire), renommage et changement de couleur (crayon au survol), suppression sans perte d'entrées
- Générateur de mots de passe (longueur, majuscules, chiffres, symboles, caractères ambigus)
- Jauge de robustesse réaliste ([zxcvbn](https://crates.io/crates/zxcvbn)) : elle détecte les mots courants, motifs clavier, suites, dates et substitutions prévisibles, ainsi que les mots repris du titre ou de l'identifiant. Elle affiche le temps estimé pour casser le mot de passe et la faiblesse détectée
- Copie dans le presse-papiers, **effacé automatiquement après 30 s**
- **Export** du coffre chiffré dans un fichier `.coffre`, avec le mot de passe maître ou un mot de passe différent, **import** avec fusion (la version la plus récente gagne)
- **Plusieurs coffres** : ouverture ou création de n'importe quel fichier `.coffre`, le dernier ouvert est rouvert au lancement et son chemin est affiché dans la barre de titre
- Changement du mot de passe maître
- Verrouillage automatique après 5 minutes d'inactivité
- Thèmes sombre et clair
- Ouverture d'un fichier `.coffre` par double-clic (ou `coffre chemin/vers/fichier.coffre`) : il devient le coffre de travail le temps de la session

## Raccourcis

| Raccourci | Action |
|---|---|
| `Ctrl+N` | Nouvelle entrée |
| `Ctrl+F` | Rechercher |
| `Ctrl+S` | Enregistrer l'entrée |
| `Ctrl+L` | Verrouiller |
| `Échap` | Annuler / fermer |

## Installation

Les versions compilées sont sur la page [Releases](https://github.com/cederig/coffre/releases) du dépôt.

### Debian, Ubuntu et dérivées

Téléchargez `coffre_<version>-1_amd64.deb`, puis :

```sh
sudo apt install ./coffre_<version>-1_amd64.deb
```

Le paquet installe le binaire `/usr/bin/coffre`, l'entrée de menu, l'icône et le type MIME : les fichiers `.coffre` s'ouvrent par double-clic. Il fonctionne sur Ubuntu 22.04 et Debian 12, ainsi que sur les versions plus récentes. Pour le désinstaller : `sudo apt remove coffre`. Vos coffres ne sont pas supprimés.

### Snap

Depuis le Snap Store :

```sh
sudo snap install coffre
```

Ou depuis le fichier `coffre_<version>_amd64.snap` d'une release (non signé par le Store, d'où `--dangerous`) :

```sh
sudo snap install --dangerous ./coffre_<version>_amd64.snap
```

Le snap est confiné : il n'accède à vos fichiers qu'à travers le sélecteur de fichiers (import et export). Les fichiers `.coffre` ne s'ouvrent pas par double-clic, car un snap ne peut pas déclarer de type MIME.

### Windows

Téléchargez `coffre-<version>-windows-x64.zip`, décompressez-le et lancez `coffre.exe`. Aucune installation n'est nécessaire.

L'exécutable n'est pas signé : au premier lancement, Windows SmartScreen peut afficher « Windows a protégé votre ordinateur ». Cliquez sur **Informations complémentaires**, puis **Exécuter quand même**. Pour ouvrir un fichier `.coffre` par double-clic, utilisez **Ouvrir avec…** et choisissez `coffre.exe`.

### Depuis les sources (Linux)

Il faut Rust 1.92 ou plus récent, et les bibliothèques de développement utilisées par GPUI. Sous Debian/Ubuntu :

```sh
sudo apt install libfontconfig-dev libfreetype-dev libwayland-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libx11-xcb-dev libxcb1-dev
```

Puis :

```sh
./install.sh
```

Le script compile en mode release, puis installe pour l'utilisateur courant :

- le binaire dans `~/.local/bin` ;
- l'icône dans `~/.local/share/icons` ;
- l'entrée de menu `fr.cederig.Coffre.desktop`. Ce nom de fichier doit correspondre à l'identifiant de la fenêtre pour que GNOME affiche la bonne icône dans la barre des tâches ;
- le type MIME `application/x-coffre` (`fr.cederig.Coffre.xml`), pour que les fichiers `.coffre` aient l'icône de l'application et s'ouvrent avec Coffre.

Pour désinstaller :

```sh
./uninstall.sh
```

Le script retire le binaire, l'icône, l'entrée de menu et le type MIME. Le coffre et les préférences sont conservés ; supprimez vous-même `~/.local/share/coffre/` et `~/.config/coffre/` si vous n'en avez plus besoin.

Pour construire le paquet `.deb` en local : `cargo install cargo-deb`, puis `cargo deb`. Le paquet est créé dans `target/debian/`. Il dépend de la version de la glibc de la machine qui l'a compilé.

## Publier une release

1. Mettez à jour `version` dans `Cargo.toml`, puis commitez.
2. Créez et poussez le tag correspondant :

   ```sh
   git tag v0.1.2
   git push origin v0.1.2
   ```

Le workflow `.github/workflows/release.yml` lance les tests, compile le zip Windows, le paquet `.deb` (sur Ubuntu 22.04) et le snap (`snap/snapcraft.yaml`, sur Ubuntu 24.04), puis publie les trois fichiers dans la release. Il s'arrête si le tag ne correspond pas à la version de `Cargo.toml`.

### Snap Store

La publication sur le Snap Store et sa configuration sont décrites dans [SNAP.md](SNAP.md).

## Fichiers

| | Coffre par défaut | Préférences |
|---|---|---|
| Linux (`.deb`, sources) | `~/.local/share/coffre/main.coffre` | `~/.config/coffre/settings.json` |
| Snap | `~/snap/coffre/common/data/main.coffre` | `~/snap/coffre/common/config/settings.json` |
| Windows | `%APPDATA%\cederig\coffre\data\main.coffre` | `%APPDATA%\cederig\coffre\config\settings.json` |

Dans le snap, le coffre est placé dans `common`, un dossier partagé par toutes les révisions : un `snap revert` ne ramène donc pas une ancienne version du coffre.

Le coffre a le même format que les exports. Il est écrit de façon atomique ; sous Linux, ses permissions sont `0600`. Les préférences contiennent le thème, le délai de verrouillage et la taille de la fenêtre.

Le mot de passe maître ne peut pas être récupéré. Pensez à exporter régulièrement une sauvegarde.

## Licence

Coffre est distribué sous licence MIT (voir [LICENSE](LICENSE)).
