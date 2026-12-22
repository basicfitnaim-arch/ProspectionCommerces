"""Socle commun : l'app tourne dans un dossier temporaire, sans réseau externe ni sous-processus."""

from __future__ import annotations

import http.server
import json
import re
import socket
import subprocess
import sys
import threading
from pathlib import Path
from types import SimpleNamespace

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import _app

LOCAL = {"127.0.0.1", "localhost", "::1", ""}


def pytest_configure(config):
    import tempfile

    dossier = Path(tempfile.mkdtemp(prefix="prospection-tests-"))
    config._dossier_app = dossier
    _app.activer(_app.installer(dossier))


def pytest_unconfigure(config):
    import logging
    import shutil

    logging.shutdown()
    shutil.rmtree(getattr(config, "_dossier_app", ""), ignore_errors=True)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_makereport(item, call):
    """Un xfail ne compte que s'il échoue pour la raison annoncée.

    La raison commence par l'identifiant du bug (« B07 … ») et le message de l'assertion doit le
    contenir. Sinon (import cassé, fixture en erreur, autre assertion) le test est un vrai échec.
    """
    rapport = yield
    marque = item.get_closest_marker("xfail")
    if marque and call.excinfo is not None and rapport.skipped:
        identifiant = re.match(r"\S+", marque.kwargs.get("reason", "") or "?").group()
        annonce = re.search(rf"\b{re.escape(identifiant)}\b", str(call.excinfo.value))
        if call.when != "call" or not annonce:
            rapport.outcome = "failed"
            rapport.longrepr = f"Échec sans rapport avec {identifiant} : {call.excinfo.getrepr(style='short')}"
            if hasattr(rapport, "wasxfail"):
                del rapport.wasxfail
    return rapport


@pytest.fixture(autouse=True)
def isolement(monkeypatch):
    """Bloque toute connexion hors de la machine, tout sous-processus et les vraies clés."""
    for cle in _app.SECRETS_ENV:
        monkeypatch.delenv(cle, raising=False)
    vrai_connect, vrai_dns = socket.socket.connect, socket.getaddrinfo

    def connect(self, adresse):
        if isinstance(adresse, tuple) and adresse[0] not in LOCAL:
            raise ConnectionRefusedError(f"réseau externe interdit dans les tests : {adresse}")
        return vrai_connect(self, adresse)

    def getaddrinfo(hote, *a, **k):
        nom = hote.decode() if isinstance(hote, bytes) else hote
        if nom is not None and nom not in LOCAL:
            raise socket.gaierror(f"réseau externe interdit dans les tests : {nom}")
        return vrai_dns(hote, *a, **k)

    def interdit(*a, **k):
        raise RuntimeError(f"sous-processus interdit dans les tests : {a[:1]}")

    monkeypatch.setattr(socket.socket, "connect", connect)
    monkeypatch.setattr(socket, "getaddrinfo", getaddrinfo)
    monkeypatch.setattr(subprocess, "Popen", interdit)
    monkeypatch.setattr(subprocess, "run", interdit)


@pytest.fixture
def cfg(tmp_path, monkeypatch):
    """Module `config` pointé sur un dossier vierge, avec de faux secrets et aucun délai.

    `cfg.ecrire(cle=valeur)` modifie config.json, `cfg.env(CLE="valeur")` modifie le `.env` factice.
    """
    from prospection import config

    racine = tmp_path / "poste"
    (racine / "data").mkdir(parents=True)
    monkeypatch.setattr(config, "ROOT", racine)
    monkeypatch.setattr(config, "CONFIG_PATH", racine / "config.json")
    monkeypatch.setattr(config, "ENV_PATH", racine / ".env")
    monkeypatch.setattr(config, "DATA_DIR", racine / "data")
    monkeypatch.setattr(config, "DB_PATH", racine / "data" / "prospection.sqlite3")

    def ecrire(**valeurs):
        actuel = json.loads(config.CONFIG_PATH.read_text("utf-8")) if config.CONFIG_PATH.exists() else {}
        config.CONFIG_PATH.write_text(json.dumps(actuel | valeurs, ensure_ascii=False), "utf-8")

    def env(**valeurs):
        for cle, valeur in valeurs.items():
            config.write_env_value(cle, valeur)

    ecrire(delai_entre_sites_s=0, delai_entre_emails_s=0, notion_database_id="")
    env(
        EXPEDITEUR_NOM="Testeur",
        SMTP_HOTE="127.0.0.1",
        SMTP_PORT="2525",
        SMTP_ADRESSE="expediteur@exemple.test",
        SMTP_MOT_DE_PASSE="motdepasse-factice",
        EMAIL_MODE_TEST="1",
        EMAIL_ADRESSE_TEST="boite-test@exemple.test",
        ANTHROPIC_API_KEY="sk-ant-factice",
        NOTION_TOKEN="ntn_factice",
    )
    return SimpleNamespace(module=config, racine=racine, ecrire=ecrire, env=env)


@pytest.fixture
def db(cfg):
    from prospection.db import Database

    return Database(cfg.module.DB_PATH)


@pytest.fixture
def app(db):
    from prospection.web import create_app

    application = create_app(db)
    application.testing = False  # les erreurs non gérées doivent donner un 500, comme en production
    return application


@pytest.fixture
def client(app):
    return app.test_client()


@pytest.fixture
def commerce(db):
    """Fabrique : `commerce(osm_id="node/1", name="…", …)` ajoute un commerce et renvoie sa ligne."""

    def creer(zone="Testville", **champs):
        numero = db.count() + 1
        base = {
            "osm_id": f"node/{numero}",
            "name": f"Commerce {numero}",
            "category": "Boulangerie",
            "category_group": "boutiques",
            "is_chain": 0,  # comme element_to_business : NULL serait masqué par le filtre « enseignes »
            "lat": 45.4,
            "lon": 4.4,
        }
        base |= champs
        db.upsert_business(base, zone)
        return db.get(base["osm_id"])

    return creer


@pytest.fixture
def serveur():
    """Petit serveur HTTP local.

    `serveur.pages["/chemin"] = html` ou `(statut, entêtes, corps)` ou une fonction(handler).
    `serveur.url` est l'adresse de base, `serveur.recues` la liste des requêtes (méthode, chemin, entêtes, corps).
    """
    pages: dict = {}
    recues: list = []

    class Handler(http.server.BaseHTTPRequestHandler):
        def _repondre(self):
            corps_recu = self.rfile.read(int(self.headers.get("Content-Length") or 0))
            recues.append((self.command, self.path, dict(self.headers), corps_recu))
            page = pages.get(self.path, pages.get("*", (404, {}, "introuvable")))
            if callable(page):
                return page(self)
            statut, entetes, corps = page if isinstance(page, tuple) else (200, {}, page)
            brut = corps.encode("utf-8") if isinstance(corps, str) else corps
            self.send_response(statut)
            for cle, valeur in ({"Content-Type": "text/html; charset=utf-8"} | entetes).items():
                self.send_header(cle, valeur)
            self.send_header("Content-Length", str(len(brut)))
            self.end_headers()
            if self.command != "HEAD":
                self.wfile.write(brut)

        do_GET = do_POST = do_HEAD = do_PATCH = _repondre

        def log_message(self, *a):
            pass

    http_ = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=http_.serve_forever, daemon=True).start()
    yield SimpleNamespace(url=f"http://127.0.0.1:{http_.server_port}", port=http_.server_port, pages=pages, recues=recues)
    http_.shutdown()
    http_.server_close()
