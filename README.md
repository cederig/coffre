# Coffre
Gestionnaire de mots de passe pour Linux, écrit en Rust avec [iced](https://iced.rs) 0.14.

## Fonctionnalités

- Coffre chiffré : **Argon2id** (64 MiB, 3 passes) pour dériver la clé, **XChaCha20-Poly1305** pour chiffrer, en-tête authentifié
- Entrées avec titre, identifiant, mot de passe, URL, description, tags, catégorie et favori, plus les dates de création, de modification et de changement du mot de passe
- Création, modification et suppression (avec confirmation), recherche instantanée, filtres par favoris et par catégorie
- Catégories personnalisables : création (bouton « + » du menu ou du formulaire), renommage et changement de couleur (crayon au survol), suppression sans perte d'entrées
- Générateur de mots de passe (longueur, majuscules, chiffres, symboles, caractères ambigus)
- Jauge de robustesse réaliste ([zxcvbn](https://crates.io/crates/zxcvbn)) : elle détecte les mots courants, motifs clavier, suites, dates et substitutions prévisibles, ainsi que les mots repris du titre ou de l'identifiant. Elle affiche le temps estimé pour casser le mot de passe et la faiblesse détectée
- Copie dans le presse-papiers, **effacé automatiquement après 30 s**
- **Export** du coffre chiffré dans un fichier `.coffre`, avec le mot de passe maître ou un mot de passe différent, **import** avec fusion (la version la plus récente gagne) et restauration au premier lancement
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

## Compilation et installation

### Linux

```sh
./install.sh
```

Le script compile en mode release, puis installe :

- le binaire dans `~/.local/bin` ;
- l'icône dans `~/.local/share/icons` ;
- l'entrée de menu `fr.cederig.Coffre.desktop`. Ce nom de fichier doit correspondre à l'identifiant de la fenêtre pour que GNOME affiche la bonne icône dans la barre des tâches ;
- le type MIME `application/x-coffre` (`fr.cederig.Coffre.xml`). Les fichiers `.coffre` ont ainsi l'icône de l'application et s'ouvrent avec Coffre.

### Windows

Téléchargez `coffre-<version>-windows-x64.zip` depuis la page **Releases** du dépôt, décompressez-le et lancez `coffre.exe`. Aucune installation n'est nécessaire.

L'exécutable n'est pas signé : au premier lancement, Windows SmartScreen peut afficher « Windows a protégé votre ordinateur ». Cliquez sur **Informations complémentaires**, puis **Exécuter quand même**.

### Publier une release

Le workflow `.github/workflows/release.yml` compile et teste Coffre sous Windows, puis publie le zip dans une release GitHub. Il se déclenche quand on pousse un tag de version :

```sh
git tag v0.1.0
git push origin v0.1.0
```

## Fichiers

| | Linux | Windows |
|---|---|---|
| Coffre | `~/.local/share/coffre/main.coffre` | `%APPDATA%\cederig\coffre\data\main.coffre` |
| Préférences | `~/.config/coffre/settings.json` | `%APPDATA%\cederig\coffre\config\settings.json` |

Le coffre a le même format que les exports. Il est écrit de façon atomique ; sous Linux, ses permissions sont `0600`. Les préférences contiennent le thème, le délai de verrouillage et la taille de la fenêtre.

Le mot de passe maître ne peut pas être récupéré. Pensez à exporter régulièrement une sauvegarde.
