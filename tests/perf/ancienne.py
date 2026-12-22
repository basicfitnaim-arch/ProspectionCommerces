"""Mesures de l'ancienne app (Python), dans un dossier temporaire, sans clé et sans réseau extérieur.

    python tests/perf/ancienne.py analyse <adresse du serveur simulé> <nombre de sites>
    python tests/perf/ancienne.py requetes
"""

import json
import shutil
import socket
import statistics
import sys
import tempfile
import time
from pathlib import Path

RACINE = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(RACINE / "tests"))
import _app  # noqa: E402

dossier = Path(tempfile.mkdtemp(prefix="prospection-perf-"))
_app.activer(_app.installer(dossier / "app"))


def analyse(adresse: str, n: int) -> dict:
    hote, port = adresse.removeprefix("http://").split(":")
    vrai = socket.getaddrinfo

    def resoudre(nom, _port, *a, **k):
        if not str(nom).endswith(".test"):
            raise socket.gaierror(f"nom refusé pendant la mesure : {nom}")
        return vrai(hote, int(port), *a, **k)

    socket.getaddrinfo = resoudre
    from prospection import db, jobs

    base = db.Database(dossier / "essai.sqlite3")
    for i in range(n):
        base.upsert_business({
            "osm_id": f"node/{i}", "name": f"Commerce {i}", "category": "Boulangerie", "category_group": "boutiques",
            "address": "", "lat": 45.7, "lon": 4.8, "phone": "", "email": "", "website": f"http://site{i}.test",
            "social": "", "opening_hours": "", "is_chain": 0}, "essai")
    gestion = jobs.JobManager(base)
    debut = time.perf_counter()
    gestion.pending_job(jobs.Job("pending"))
    duree = time.perf_counter() - debut
    faits = base.conn.execute("SELECT site_state, count(*) FROM businesses GROUP BY 1").fetchall()
    return {"sites": n, "secondes": round(duree, 2), "etats": [list(x) for x in faits]}


def requetes() -> dict:
    copie = dossier / "copie.sqlite3"
    shutil.copyfile(RACINE / "tests" / "data" / "prospection.sqlite3", copie)
    from prospection import db

    base = db.Database(copie)
    sortie = {}
    for nom, params in {
        "première page, tri par priorité": {},
        "texte « boulangerie », tri par nom": {"q": "boulangerie", "sort": "name", "dir": "asc"},
        "sites cassés ou faibles avec téléphone": {"states": ["Cassé", "Faible"], "phone": "1"},
        "points de la carte": None,
    }.items():
        temps = []
        for _ in range(30):
            debut = time.perf_counter()
            base.points({}) if params is None else base.query(params, 0, 200)
            temps.append((time.perf_counter() - debut) * 1000)
        sortie[nom] = round(statistics.median(temps), 2)
    return sortie


if __name__ == "__main__":
    r = analyse(sys.argv[2], int(sys.argv[3])) if sys.argv[1] == "analyse" else requetes()
    print(json.dumps(r, ensure_ascii=False))
