# Publication sur le Snap Store

Le workflow `.github/workflows/release.yml` construit le snap (`snap/snapcraft.yaml`) à chaque release. Il le publie sur le canal `stable` du Snap Store si le secret `SNAPCRAFT_STORE_CREDENTIALS` existe dans le dépôt. Sans ce secret, le fichier `.snap` est seulement joint à la release GitHub.

## Configuration (une seule fois)

### 1. Compte et nom du snap

Créez un compte sur [snapcraft.io](https://snapcraft.io), puis :

```sh
sudo snap install snapcraft --classic
snapcraft login
snapcraft register coffre
```

### 2. Identifiants pour GitHub Actions

Ces commandes se lancent de n'importe quel dossier. Elles créent des identifiants limités au snap `coffre`, les enregistrent comme secret du dépôt, puis suppriment le fichier temporaire :

```sh
snapcraft export-login --snaps=coffre \
  --acls package_access,package_push,package_update,package_release \
  --expires 2027-12-31 ~/snap-credentials.txt

gh secret set SNAPCRAFT_STORE_CREDENTIALS -R cederig/coffre < ~/snap-credentials.txt
rm ~/snap-credentials.txt
```

- La première commande demande l'e-mail et le mot de passe du compte Snap Store, puis le code de double authentification s'il est activé.
- `-R cederig/coffre` désigne le dépôt explicitement : la commande fonctionne aussi en dehors du dossier du projet.
- Lancez-les dans votre propre terminal, et ne collez la valeur des identifiants nulle part ailleurs.

Vérification (le secret est listé, sans sa valeur) :

```sh
gh secret list -R cederig/coffre
```

### 3. Renouvellement

Les identifiants expirent le **31/12/2027**. Avant cette date, refaites l'étape 2 avec une nouvelle date d'expiration : `gh secret set` remplace l'ancienne valeur.

## Publier une version

Comme pour les autres paquets : mettez à jour `version` dans `Cargo.toml`, commitez, puis poussez le tag correspondant.

```sh
git tag v0.1.2
git push origin v0.1.2
```

Le snap est publié sur le canal `stable`. Les utilisateurs l'installent avec `sudo snap install coffre`.

## Construire le snap en local

```sh
snapcraft pack
```

`snapcraft pack` construit le snap dans un conteneur LXD, qui doit être installé (`sudo snap install lxd`, puis `sudo lxd init --auto`). Pour l'installer sans passer par le Store :

```sh
sudo snap install --dangerous ./coffre_<version>_amd64.snap
```
