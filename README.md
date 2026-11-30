# logelerfinka

Outil en ligne de commande pour administrer le site Logeler Finka : archives photo, représentations, distribution et textes du site.

## Installation

Télécharge le binaire de ton système dans les [releases](https://github.com/logelerfinka/cli/releases), renomme-le `logelerfinka` et rends-le exécutable (`chmod +x logelerfinka`). Ou, avec Rust installé :

```sh
cargo install --git https://github.com/logelerfinka/cli
```

## Première utilisation

```sh
logelerfinka initialize
```

La commande crée ta clé privée dans le dossier de configuration de ton compte (`~/.config/logelerfinka/key` sous Linux, `~/Library/Application Support/logelerfinka/key` sous macOS) et affiche la clé publique. Mets cette clé publique dans la variable `ADMINISTRATOR_PUBLIC_KEY` du backend, puis redéploie-le. `logelerfinka key` la réaffiche à tout moment.

Chaque requête est signée avec ta clé privée : elle ne quitte jamais ton ordinateur. Pour changer de clé, relance `logelerfinka initialize --force` et mets à jour `ADMINISTRATOR_PUBLIC_KEY`.

## Commandes

```sh
logelerfinka archives list
logelerfinka archives create 2026 "Nom de l'archive" --kid "Prénom"
logelerfinka archives view 2026
logelerfinka archives upload 2026 photos/*.jpg
logelerfinka archives remove 2026 3 7
logelerfinka archives delete 2026

logelerfinka performances list
logelerfinka performances add 2026-12-04
logelerfinka performances set 2026-12-04 --booked
logelerfinka performances set 2026-12-04 --free --inactive
logelerfinka performances delete 2026-12-04

logelerfinka cast list
logelerfinka cast add "Personnage" "Rôle dans l'histoire" "Acteur"
logelerfinka cast edit 2 --actor "Autre acteur"
logelerfinka cast move 4 1
logelerfinka cast delete 2

logelerfinka parameters list
logelerfinka parameters get show-description
logelerfinka parameters set show-name "Nouveau nom"
logelerfinka parameters set show-description

logelerfinka health
```

Les photos et les personnages se désignent par leur numéro dans `archives view` et `cast list`. `parameters set` sans valeur ouvre ton éditeur (`$EDITOR`) sur le texte actuel. Les suppressions demandent une confirmation, que `-y` évite. `--help` détaille chaque commande.

L'outil parle à `https://api.logelerfinka.fr`. Pour un backend local : `--api http://localhost:8080` ou la variable `LOGELERFINKA_API_URL`.

## Développement

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Pousser un tag `vX.Y.Z` publie les binaires Linux, macOS et Windows dans une release.
