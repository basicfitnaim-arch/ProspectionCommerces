"""Le socle lui-même : code chargé hors du projet, réseau bloqué, serveur local utilisable."""

from pathlib import Path

import pytest


def test_app_chargee_hors_du_projet(cfg):
    import _app
    from prospection import web

    assert not Path(web.__file__).is_relative_to(_app.RACINE)
    assert cfg.module.notion_token() == "ntn_factice"


def test_reseau_externe_bloque():
    import requests

    with pytest.raises(requests.ConnectionError):
        requests.get("https://api.notion.com/v1/users/me", timeout=2)


def test_routes_de_base(client, commerce):
    commerce()
    assert client.get("/api/ping").get_json()["app"] == "ProspectionCommerces"
    assert client.get("/api/state").get_json()["count"] == 1
    assert client.get("/").status_code == 200


def test_serveur_local(serveur):
    import requests

    serveur.pages["/"] = "<p>bonjour</p>"
    assert "bonjour" in requests.get(serveur.url + "/", timeout=2).text
