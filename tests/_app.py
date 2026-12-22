"""Charge le code Python actuel de l'app, isolé de ses vraies données.

Deux origines possibles, dans cet ordre :
1. les sources (`app.py`, `prospection/`) si elles sont à la racine du projet ;
2. sinon `ProspectionCommerces.exe` : le bytecode de l'app est lu dans l'archive PyInstaller.
   Il faut alors la même version de Python que celle de l'exe (3.14).

Dans les deux cas le code est copié dans un dossier temporaire. Hors exe, l'app cherche `.env`,
`config.json` et `data/` à côté du paquet : elle ne voit donc jamais ceux du projet.
"""

from __future__ import annotations

import importlib.util
import marshal
import os
import shutil
import struct
import sys
import zlib
from pathlib import Path

RACINE = Path(__file__).resolve().parent.parent
EXE = RACINE / "ProspectionCommerces.exe"
SECRETS_ENV = ("NOTION_TOKEN", "NOTION_PARENT_PAGE_ID", "ANTHROPIC_API_KEY")

_COOKIE = b"MEI\014\013\012\013\016"


def origine() -> str:
    return "sources" if (RACINE / "prospection" / "web.py").exists() else "exe"


def _lire_archive(exe: Path) -> dict[str, bytes]:
    """Bytecode (marshal) de `app` et des modules `prospection.*` contenus dans l'exe."""
    brut = exe.read_bytes()
    pos = brut.rfind(_COOKIE)
    if pos < 0:
        raise RuntimeError(f"{exe} n'est pas une archive PyInstaller")
    _, longueur, toc_pos, toc_len, version, _ = struct.unpack("!8sIIII64s", brut[pos : pos + 88])
    attendue = sys.version_info[0] * 100 + sys.version_info[1]
    if version != attendue:
        raise RuntimeError(f"L'exe est en Python {version}, les tests tournent en {attendue}")
    debut = pos + 88 - longueur
    modules: dict[str, bytes] = {}
    p, fin = debut + toc_pos, debut + toc_pos + toc_len
    while p < fin:
        taille, off, lg, _, compresse, genre = struct.unpack("!IIIIBc", brut[p : p + 18])
        nom = brut[p + 18 : p + taille].rstrip(b"\0").decode()
        donnees = brut[debut + off : debut + off + lg]
        if compresse:
            donnees = zlib.decompress(donnees)
        if genre == b"s" and nom == "app":
            modules["app"] = donnees
        elif genre == b"z":
            table = marshal.loads(donnees[struct.unpack("!I", donnees[8:12])[0] :])
            for nom_mod, (est_paquet, o, n) in dict(table).items():
                if nom_mod.split(".")[0] == "prospection":
                    chemin = nom_mod.replace(".", "/") + ("/__init__" if est_paquet == 1 else "")
                    modules[chemin] = zlib.decompress(donnees[o : o + n])
        p += taille
    return modules


def installer(dest: Path) -> Path:
    """Copie le code de l'app dans `dest` (sans `.env`, sans données) et renvoie `dest`."""
    dest.mkdir(parents=True, exist_ok=True)
    if origine() == "sources":
        shutil.copytree(RACINE / "prospection", dest / "prospection", ignore=shutil.ignore_patterns("__pycache__"))
        shutil.copyfile(RACINE / "app.py", dest / "app.py")
        ressources = RACINE
    else:
        entete = importlib.util.MAGIC_NUMBER + b"\0" * 12
        for chemin, code in _lire_archive(EXE).items():
            f = dest / f"{chemin}.pyc"
            f.parent.mkdir(parents=True, exist_ok=True)
            f.write_bytes(entete + code)
        ressources = RACINE / "_internal"
    for dossier in ("templates", "static"):
        shutil.copytree(ressources / dossier, dest / dossier)
    return dest


def activer(dest: Path) -> None:
    """Rend `prospection` et `app` importables et retire les vraies clés de l'environnement."""
    for cle in SECRETS_ENV:
        os.environ.pop(cle, None)
    sys.path.insert(0, str(dest))
