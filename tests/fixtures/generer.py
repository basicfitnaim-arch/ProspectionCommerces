"""Produit les cas de référence de la version Rust à partir du code Python actuel.

    python tests/fixtures/generer.py              réécrit les fixtures
    python tests/fixtures/generer.py --verifier   compare sans rien écrire (code 1 si différence)

Le code de l'app est chargé dans un dossier temporaire (voir tests/_app.py) : ni le `.env`, ni la
base, ni config.json du projet ne sont lus. Les pages web sont servies sur 127.0.0.1 et toute
connexion vers l'extérieur est refusée.
"""

from __future__ import annotations

import argparse
import filecmp
import shutil
import socket
import sys
import tempfile
from pathlib import Path

ICI = Path(__file__).resolve().parent
sys.path[:0] = [str(ICI), str(ICI.parent)]
sys.stdout.reconfigure(encoding="utf-8")

import _app

PRODUITS = ("analyseur", "overpass.json", "priorite.json")


def bloquer_reseau() -> None:
    vrai = socket.socket.connect

    def connect(self, adresse):
        if isinstance(adresse, tuple) and adresse[0] not in ("127.0.0.1", "::1", "localhost"):
            raise ConnectionRefusedError(f"réseau externe interdit : {adresse}")
        return vrai(self, adresse)

    socket.socket.connect = connect


def produire(dest: Path) -> None:
    import analyseur
    import overpass
    import priorite

    for module in (analyseur, overpass, priorite):
        module.generer(dest)


def fichiers(base: Path) -> set[Path]:
    trouves = set()
    for nom in PRODUITS:
        chemin = base / nom
        if chemin.is_dir():
            trouves |= {f.relative_to(base) for f in chemin.rglob("*") if f.is_file()}
        elif chemin.exists():
            trouves.add(Path(nom))
    return trouves


def main() -> int:
    options = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    options.add_argument("--verifier", action="store_true", help="compare avec les fixtures en place, sans écrire")
    verifier = options.parse_args().verifier

    with tempfile.TemporaryDirectory(prefix="fixtures-", ignore_cleanup_errors=True) as tmp:
        code, sortie = Path(tmp, "app"), Path(tmp, "sortie")
        sortie.mkdir()
        _app.activer(_app.installer(code))
        bloquer_reseau()
        produire(sortie)

        nouveaux, anciens = fichiers(sortie), fichiers(ICI)
        if verifier:
            ecarts = sorted(nouveaux ^ anciens) + sorted(
                f for f in nouveaux & anciens if not filecmp.cmp(sortie / f, ICI / f, shallow=False)
            )
            for f in ecarts:
                print(f"différent : {f.as_posix()}")
            print("Fixtures à jour." if not ecarts else f"{len(ecarts)} fichier(s) à régénérer.")
            return bool(ecarts)

        for f in anciens - nouveaux:
            (ICI / f).unlink()
        for f in nouveaux:
            (ICI / f).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(sortie / f, ICI / f)
        print(f"{len(nouveaux)} fichiers écrits dans {ICI} (code lu depuis : {_app.origine()}).")
        return 0


if __name__ == "__main__":
    sys.exit(main())
