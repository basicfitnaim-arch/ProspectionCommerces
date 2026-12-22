#!/bin/sh
# Compile l'app d'essai, puis la parcourt. À lancer depuis la racine du dépôt.
set -e
cargo build -q -p prospection-core --example monde
cargo build -q -p prospection-app --features essais
exec node "tests/app/${1:-parcours}.mjs"
