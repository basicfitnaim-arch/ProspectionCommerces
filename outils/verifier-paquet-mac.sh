#!/bin/bash
# Déballe l'app macOS, contrôle sa signature, ses deux processeurs et chaque fichier.
# Usage : outils/verifier-paquet-mac.sh <app.tar.gz>
set -euo pipefail
paquet=${1:?archive à contrôler}
[ -f "$paquet.sig" ] || { echo "Signature de mise à jour absente : $paquet.sig" >&2; exit 1; }
dossier=$(mktemp -d)
trap 'rm -rf "$dossier"' EXIT
tar -xzf "$paquet" -C "$dossier"
app="$dossier/ProspectionCommerces.app"
codesign --verify --deep --strict "$app"
lipo "$app/Contents/MacOS/ProspectionCommerces" -verify_arch arm64 x86_64
cargo run --quiet --package prospection-controle -- paquet-mac "$dossier"
