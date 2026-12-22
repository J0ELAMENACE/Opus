<p align="center">
  <img src="maquette/icon.svg" width="180" alt="Logo d'Opus : un prisme qui sépare la lumière en cinq couleurs">
</p>

# Opus

Carnet culturel personnel : les films, séries, animés, livres et jeux vidéo que tu veux voir, lire ou jouer, ceux que tu as terminés, et ce que tu en as pensé.

Application de bureau pour Windows, écrite en Rust avec [egui](https://github.com/emilk/egui). Tout reste sur ta machine : pas de compte, pas de serveur.

<p align="center">
  <img src="apercus/opus.png" width="900" alt="La liste des œuvres, avec la fiche d'un film ouverte à droite (données inventées)">
</p>

## Ce que fait Opus

- Recherche en ligne dans cinq catégories, avec ajout de plusieurs œuvres d'un coup, ou saisie manuelle.
- État de chaque œuvre (à faire, en cours, terminé, abandonné), note sur cinq étoiles (demi-étoiles comprises) et note personnelle.
- Filtres par catégorie, état, initiale et titre, trois tris, doublons refusés (même titre et même année dans une catégorie).
- Couvertures gardées sur le disque, donc visibles hors ligne.
- Export et import de la bibliothèque en JSON.

| Raccourci | Action |
|---|---|
| `Ctrl+N` | Ajouter une œuvre |
| `Ctrl+F` | Filtrer par titre |
| `Échap` | Fermer la fenêtre, puis la fiche |

## Installer

Il faut [Rust](https://rustup.rs) 1.95 ou plus récent, avec les outils de compilation C++ de Visual Studio.

```powershell
git clone https://github.com/J0ELAMENACE/Opus.git
cd Opus
.\installer.ps1
```

Le script compile Opus, le copie dans `%LOCALAPPDATA%\Programs\Opus` et l'ajoute au menu Démarrer. Pour mettre à jour : ferme Opus, puis `git pull` et `.\installer.ps1`.

## Recherche en ligne

| Catégorie | Service | Clé |
|---|---|---|
| Films | [OMDb](https://www.omdbapi.com/apikey.aspx) | gratuite, à demander |
| Séries | [TVMaze](https://www.tvmaze.com/api) | aucune |
| Animés | [AniList](https://anilist.co) | aucune |
| Livres | [Open Library](https://openlibrary.org) | aucune |
| Jeux | [RAWG](https://rawg.io/apidocs) | gratuite, à demander |

Les clés se placent dans `%USERPROFILE%\.config\opus\opus.toml` :

```toml
[cles]
omdb = "ta-clé"
rawg = "ta-clé"
```

Sans clé, seules les recherches de films et de jeux sont indisponibles.

## Données

| Emplacement | Contenu |
|---|---|
| `%APPDATA%\opus\opus-data.json` | La bibliothèque |
| `%APPDATA%\opus\opus-data.json.bak` | La version précédente, gardée à chaque enregistrement |
| `%APPDATA%\opus\covers\` | Les couvertures réduites, pour l'affichage hors ligne |
| `%APPDATA%\opus\fenetre.ron` | La taille et la position de la fenêtre |

Un fichier de bibliothèque illisible, ou disparu alors que sa copie `.bak` existe, provoque une erreur : rien n'est écrasé.

## Organisation du dépôt

```
src/
  modele.rs         une œuvre, sa catégorie, son état
  stockage.rs       lecture, écriture sûre, import, export
  bibliotheque.rs   filtres, tris, compteurs, doublons
  sources/          un module par service de recherche
  couvertures.rs    téléchargement et cache des images
  config.rs         clés des services
  ui/               interface egui
examples/           aperçus en console
tests/fixtures/     données de test inventées ou réduites
assets/             logo et icône intégrés à l'exécutable
maquette/           maquette HTML de l'interface
installer.ps1       compilation et installation
apercus/            capture de ce README
```

## Développer

```powershell
cargo run                                     # ta bibliothèque
cargo run -- chemin\vers\copie.json           # une autre, pour essayer sans risque
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Les tests pilotent aussi l'interface, sur une bibliothèque inventée. `cargo test captures -- --ignored` enregistre une image de chaque écran dans `target/captures/`. Les exemples de `examples/` s'affichent en console, sans modifier ta bibliothèque.
