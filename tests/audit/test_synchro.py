"""Audit de `notion`, `sync` et `jobs`.

L'API Notion est simulée en mémoire par `FauxNotion` (branché sur la bibliothèque `responses`) : pagination,
filtres, validation des types, corbeille, pannes programmées. Plusieurs postes = plusieurs bases SQLite locales
qui parlent à la même base Notion. Aucune attente réelle : l'horloge est simulée.
"""

from __future__ import annotations

import json
import re
import threading
import time as vrai_temps
from collections import Counter
from datetime import UTC
from urllib.parse import parse_qs, urlparse

import pytest
import requests
import responses

API = "https://api.notion.com/v1"
BASE = "11111111-1111-1111-1111-111111111111"
SOURCE = "22222222-2222-2222-2222-222222222222"
JSON_ = {"Content-Type": "application/json"}


# ------------------------------------------------------------------ outils


class Horloge:
    """Remplace le module `time` d'un module de l'app : `sleep` avance l'horloge sans attendre."""

    def __init__(self):
        self.attendu = 0.0
        self.pauses: list[float] = []

    def sleep(self, secondes):
        self.pauses.append(secondes)
        self.attendu += max(0.0, secondes)

    def monotonic(self):
        return vrai_temps.monotonic() + self.attendu

    def time(self):
        return vrai_temps.time() + self.attendu

    def __getattr__(self, nom):
        return getattr(vrai_temps, nom)


class ErreurNotion(Exception):
    def __init__(self, statut, code, message, entetes=None):
        super().__init__(message)
        self.reponse = (statut, entetes or {}, {"object": "error", "status": statut, "code": code, "message": message})


class FauxNotion:
    """Une base Notion partagée, vue à travers l'API HTTP 2025-09-03."""

    def __init__(self):
        self.pages: dict[str, dict] = {}
        self.colonnes: dict[str, dict] = {}
        self.appels: list[tuple[str, str, dict]] = []
        self.avant: list = []  # f(methode, chemin, corps) -> None, une réponse (statut, entêtes, dict) ou une exception
        self.apres: list = []  # idem, mais appelé une fois l'opération enregistrée : la réponse est « perdue »
        self._verrou = threading.RLock()

    # -- accès direct, comme un associé qui agit dans Notion
    def definir_colonnes(self, schema):
        for nom, definition in schema.items():
            type_ = next(iter(definition))
            self.colonnes[nom] = {"id": f"p{len(self.colonnes)}", "name": nom, "type": type_, type_: definition[type_]}

    def ajouter(self, **valeurs):
        """Crée une page. Les clés sont les noms de colonnes, les valeurs sont au format de l'API."""
        return self._creer(valeurs)["id"]

    def de(self, osm_id, corbeille=False):
        """Pages (hors corbeille par défaut) du commerce `osm_id`, dans l'ordre de création."""
        return [p for p in self.pages.values() if self.valeur(p, "ID OSM") == osm_id and (corbeille or not p["in_trash"])]

    def valeur(self, page, colonne):
        v = page["properties"].get(colonne)
        if v is None:
            return None
        brut = v[v["type"]]
        if v["type"] in ("rich_text", "title"):
            return "".join(x["plain_text"] for x in brut) or None
        if v["type"] in ("select", "status"):
            return (brut or {}).get("name")
        if v["type"] == "date":
            return (brut or {}).get("start")
        return brut

    def ecrire(self, page_id, **valeurs):
        self._appliquer(self.pages[page_id], valeurs)

    def nombre(self, methode, motif):
        return sum(1 for m, c, _ in self.appels if m == methode and re.fullmatch(motif, c))

    # -- API
    def _appliquer(self, page, proprietes):
        for nom, v in proprietes.items():
            colonne = self.colonnes.get(nom)
            if colonne is None:
                raise ErreurNotion(400, "validation_error", f"{nom} is not a property that exists.")
            t = colonne["type"]
            if t not in v:
                raise ErreurNotion(400, "validation_error", f"{nom} is expected to be {t}.")
            brut = v[t]
            if t in ("rich_text", "title"):
                for x in brut:
                    if len(x["text"]["content"]) > 2000:
                        raise ErreurNotion(400, "validation_error", f"{nom}: length should be ≤ `2000`.")
                brut = [x | {"plain_text": x["text"]["content"]} for x in brut]
            if t == "select" and brut and "," in brut["name"]:
                raise ErreurNotion(400, "validation_error", "Invalid select option, commas not allowed.")
            page["properties"][nom] = {"id": colonne["id"], "type": t, t: brut}

    def _creer(self, proprietes):
        page = {"object": "page", "id": f"page-{len(self.pages) + 1:04d}", "in_trash": False, "archived": False}
        page["properties"] = {}
        vide = {"rich_text": [], "title": [], "people": []}
        for nom, c in self.colonnes.items():
            page["properties"][nom] = {"id": c["id"], "type": c["type"], c["type"]: vide.get(c["type"])}
        self._appliquer(page, proprietes)
        self.pages[page["id"]] = page
        return page

    def _traiter(self, methode, chemin, params, corps):
        if chemin == "/users/me":
            return {"object": "user", "name": "Robot"}
        if methode == "GET" and chemin == f"/databases/{BASE}":
            return {"id": BASE, "title": [{"plain_text": "Prospection"}], "url": "https://notion.so/base",
                    "data_sources": [{"id": SOURCE, "name": "Prospection"}]}
        if methode == "POST" and chemin == "/databases":
            self.definir_colonnes(corps["initial_data_source"]["properties"])
            return {"id": BASE, "data_sources": [{"id": SOURCE}]}
        if chemin == f"/data_sources/{SOURCE}":
            if methode == "PATCH":
                self.definir_colonnes(corps["properties"])
            return {"id": SOURCE, "properties": self.colonnes}
        if chemin == f"/data_sources/{SOURCE}/query":
            pages = [p for p in self.pages.values() if not p["in_trash"] and self._garde(p, corps.get("filter"))]
            debut = int(corps.get("start_cursor") or 0)
            taille = min(100, corps.get("page_size", 100))
            voulues = params.get("filter_properties")
            lot = [p if not voulues else p | {"properties": {n: v for n, v in p["properties"].items() if v["id"] in voulues}}
                   for p in pages[debut : debut + taille]]
            suite = debut + taille < len(pages)
            return {"results": lot, "has_more": suite, "next_cursor": str(debut + taille) if suite else None}
        if methode == "POST" and chemin == "/pages":
            return self._creer(corps["properties"])
        if chemin.startswith("/pages/") and chemin[7:] in self.pages:
            page = self.pages[chemin[7:]]
            if methode == "PATCH":
                if page["in_trash"] and corps.get("in_trash") is not False:
                    raise ErreurNotion(400, "validation_error", "Can't edit block that is archived. You must unarchive the block before editing.")
                self._appliquer(page, corps.get("properties", {}))
                page["in_trash"] = page["archived"] = corps.get("in_trash", corps.get("archived", page["in_trash"]))
            return page
        raise ErreurNotion(404, "object_not_found", f"Could not find {chemin}.")

    def _garde(self, page, filtre):
        if not filtre:
            return True
        for logique, combine in (("and", all), ("or", any)):
            if logique in filtre:
                return combine(self._garde(page, f) for f in filtre[logique])
        condition = next(v for k, v in filtre.items() if k != "property")
        return "equals" not in condition or self.valeur(page, filtre["property"]) == condition["equals"]

    def __call__(self, requete):
        url = urlparse(requete.url)
        chemin = url.path.removeprefix("/v1")
        corps = json.loads(requete.body) if requete.body else {}
        with self._verrou:
            self.appels.append((requete.method, chemin, corps))
            reponse = next((r for f in list(self.avant) if (r := f(requete.method, chemin, corps)) is not None), None)
            if reponse is None:
                try:
                    reponse = (200, {}, json.loads(json.dumps(self._traiter(requete.method, chemin, parse_qs(url.query), corps))))
                except ErreurNotion as e:
                    reponse = e.reponse
                if reponse[0] == 200:
                    perdue = next((r for f in list(self.apres) if (r := f(requete.method, chemin, corps)) is not None), None)
                    reponse = perdue or reponse
        if isinstance(reponse, Exception):
            return (0, {}, reponse)
        statut, entetes, contenu = reponse
        return (statut, JSON_ | entetes, json.dumps(contenu))


def une_fois(methode, motif, reponse, fois=1):
    """Panne programmée : répond `reponse` aux `fois` premiers appels qui correspondent."""
    reste = [fois]

    def panne(m, chemin, corps):
        if m == methode and re.fullmatch(motif, chemin) and reste[0]:
            reste[0] -= 1
            return reponse
        return None

    return panne


def erreur(statut, code="erreur", **entetes):
    return (statut, entetes, {"object": "error", "status": statut, "code": code, "message": code})


@pytest.fixture
def horloge(monkeypatch):
    from prospection import jobs, notion

    h = Horloge()
    monkeypatch.setattr(notion, "time", h)
    monkeypatch.setattr(jobs, "time", h)
    return h


@pytest.fixture
def reseau():
    """Internet simulé : seules les adresses déclarées répondent, 127.0.0.1 reste joignable."""
    with responses.RequestsMock(assert_all_requests_are_fired=False) as rsps:
        rsps.add_passthru("http://127.0.0.1")
        yield rsps


@pytest.fixture
def faux(cfg, horloge, reseau):
    """La base Notion partagée, vide, avec les colonnes de l'app."""
    from prospection import sync

    cfg.ecrire(notion_database_id=BASE)
    n = FauxNotion()
    n.definir_colonnes(sync.schema())
    for methode in ("GET", "POST", "PATCH"):
        reseau.add_callback(methode, re.compile(re.escape(API) + r"/.*"), callback=n)
    return n


@pytest.fixture
def poste(cfg, tmp_path):
    """`poste("b")` : la base locale d'un autre associé."""
    from prospection.db import Database

    return lambda nom: Database(tmp_path / f"{nom}.sqlite3")


def ajoute(base, osm_id="node/1", zone="Testville", analyse=None, **champs):
    """Ajoute un commerce dans une base locale ; `analyse=(état, score, problèmes, date)`."""
    donnees = {"osm_id": osm_id, "name": f"Commerce {osm_id}", "category": "Boulangerie", "category_group": "boutiques",
               "osm_tag": "shop=bakery", "lat": 45.4, "lon": 4.4} | champs
    base.upsert_business(donnees, zone)
    if analyse:
        etat, score, problemes, date = analyse
        base.save_analysis(osm_id, etat, score, problemes, None, donnees.get("website"))
        with base.conn:
            base.conn.execute("UPDATE businesses SET analyzed_at=? WHERE osm_id=?", (date, osm_id))
    return base.get(osm_id)


def synchro(base, **options):
    from prospection import sync
    from prospection.notion import NotionClient

    return sync.sync(base, NotionClient("ntn_factice"), log=lambda *a: None, **options)


def texte(valeur):
    return {"rich_text": [{"type": "text", "text": {"content": valeur}}]}


def choix(valeur):
    return {"select": {"name": valeur}}


# ------------------------------------------------------------------ client Notion


@pytest.mark.parametrize("panne", [requests.exceptions.ReadTimeout("réponse perdue"), erreur(504, "gateway_timeout")], ids=["delai", "504"])
@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B25 création rejouée après une réponse perdue : fiche en double")
def test_b25_creation_rejouee(faux, db, panne):
    ajoute(db)
    faux.apres.append(une_fois("POST", "/pages", panne))
    synchro(db)
    pages = faux.de("node/1")
    assert pages, "la fiche doit exister dans Notion"
    assert len(pages) == 1, f"B25 : {len(pages)} fiches pour un seul commerce"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B92 erreur 409 (conflit passager) jamais réessayée")
def test_b92_conflit_409(faux, db):
    ajoute(db)
    faux.avant.append(une_fois("POST", "/pages", erreur(409, "conflict_error")))
    r = synchro(db)
    assert r["created"] == 1 and not r["errors"], f"B92 : un seul 409 passager donne {r['created']} créé, erreurs {r['errors']}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B93 panne réseau affichée « Erreur Notion 0 (network) »")
def test_b93_message_reseau(faux, client):
    faux.avant.append(lambda *a: requests.exceptions.ConnectionError("HTTPSConnectionPool(host='api.notion.com', port=443)"))
    reponse = client.get("/api/settings").get_json()
    assert reponse["ok"] is False, "la connexion doit être signalée en échec"
    message = reponse["message"]
    assert "Erreur Notion 0" not in message and "HTTPSConnectionPool" not in message, f"B93 : message affiché : {message!r}"


def test_429_attend_retry_after(faux, db, horloge):
    ajoute(db)
    faux.avant.append(une_fois("POST", "/pages", erreur(429, "rate_limited", **{"Retry-After": "7"}), fois=2))
    assert synchro(db)["created"] == 1
    assert sum(1 for p in horloge.pauses if 7 <= p <= 7.5) == 2


def test_5xx_reessaye_puis_abandonne_au_5e(faux, horloge):
    from prospection.notion import NotionClient, NotionError

    faux.avant.append(une_fois("GET", "/users/me", erreur(502), fois=4))
    assert NotionClient("ntn_factice").me()["name"] == "Robot"
    faux.avant.append(une_fois("GET", "/users/me", erreur(529), fois=9))
    faux.appels.clear()
    with pytest.raises(NotionError) as e:
        NotionClient("ntn_factice").me()
    assert (e.value.status, e.value.code) == (529, "retry_exhausted")
    assert faux.nombre("GET", "/users/me") == 5


def test_espacement_des_appels(faux, horloge):
    from prospection.notion import NotionClient

    c = NotionClient("ntn_factice")
    for _ in range(10):
        c.me()
    assert 9 * 0.35 - 0.1 <= horloge.attendu <= 9 * 0.35 + 0.01


# ------------------------------------------------------------------ synchro


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B04 potentiel et note saisis avant la synchro effacés si la fiche existe déjà")
def test_b04_potentiel_local_efface(faux, db, poste):
    from prospection import sync

    autre = poste("associe")
    ajoute(autre)
    synchro(autre)  # l'associé a déjà envoyé ce commerce dans Notion
    ajoute(db)
    r = sync.set_potential(db, None, "node/1", "Fort", "Le patron veut un devis")
    assert r == {"written_to_notion": False}, "la saisie doit être mise en attente"
    synchro(db)
    local, notion = db.get("node/1"), faux.de("node/1")[0]
    obtenu = (local["potential"], local["potential_note"], faux.valeur(notion, "Potentiel"), faux.valeur(notion, "Note potentiel"))
    assert obtenu == ("Fort", "Le patron veut un devis") * 2, f"B04 : après la synchro (local puis Notion) : {obtenu}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B05 note sans potentiel jamais envoyée puis effacée")
def test_b05_note_seule_perdue(faux, db):
    from prospection import sync

    ajoute(db)
    sync.set_potential(db, None, "node/1", None, "Rappeler mardi, demander Paul")
    synchro(db)
    synchro(db)
    obtenu = (db.get("node/1")["potential_note"], faux.valeur(faux.de("node/1")[0], "Note potentiel"))
    assert obtenu == ("Rappeler mardi, demander Paul",) * 2, f"B05 : note après deux synchros (local, Notion) : {obtenu}"


@pytest.mark.parametrize("deja_dans_notion", [False, True], ids=["fiche-absente", "ecriture-echouee"])
@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B06 date d'envoi d'email jamais transmise par la synchro : deuxième email possible")
def test_b06_date_email_non_transmise(faux, cfg, db, poste, deja_dans_notion):
    from datetime import datetime, timedelta

    from prospection import emails
    from prospection.notion import NotionClient

    ajoute(db, email="contact@commerce.test")
    if deja_dans_notion:
        synchro(db)
    # Ce que fait `emails.send` : la date est notée en local ; l'écriture dans Notion est impossible ou a échoué.
    db.set_email_sent_at("node/1", (datetime.now(UTC) - timedelta(days=2)).replace(microsecond=0).isoformat())
    synchro(db)

    associe = poste("associe")
    ajoute(associe, email="contact@commerce.test")
    synchro(associe)
    cfg.env(EMAIL_MODE_TEST="0")
    brouillon = associe.save_email_draft(1, "node/1", "contact@commerce.test", "Votre site", "Bonjour", [])
    bilan = emails.check_before_send(associe, [brouillon], NotionClient("ntn_factice"))
    assert not bilan["test_mode"], "le scénario suppose un envoi réel"
    assert bilan["to_send"] == [], f"B06 : commerce contacté il y a 2 jours par un associé, pourtant prêt à l'envoi : {bilan['to_send']}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B19 synchro ciblée : statut relu mais fiche non reliée au commerce local")
def test_b19_fiche_non_reliee(faux, db, poste):
    autre = poste("associe")
    ajoute(autre, "node/1")
    synchro(autre)
    faux.ecrire(faux.de("node/1")[0]["id"], Statut=choix("Contacté"))
    ajoute(db, "node/1")
    ajoute(db, "node/2")
    synchro(db, only_ids={"node/2"})  # synchro automatique après une recherche, ou « résultats filtrés »
    b = db.get("node/1")
    assert b["notion_status"] == "Contacté", "le statut doit être relu même hors de la sélection"
    assert b["notion_page_id"] == faux.de("node/1")[0]["id"], f"B19 : fiche lue dans Notion mais notion_page_id = {b['notion_page_id']!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B20 une analyse ancienne écrase l'analyse plus récente d'un associé")
def test_b20_analyse_ancienne_ecrase(faux, db, poste):
    from prospection import analyzer

    site = "http://boulangerie.test"
    ajoute(db, website=site, analyse=(analyzer.STATE_BROKEN, 0, ["Ancien problème"], "2026-01-05T08:00:00+00:00"))
    autre = poste("associe")
    ajoute(autre, website=site, analyse=(analyzer.STATE_OK, 95, [], "2026-03-20T08:00:00+00:00"))
    synchro(autre)
    synchro(db)
    page = faux.de("node/1")[0]
    obtenu = (faux.valeur(page, "Dernière analyse")[:10], faux.valeur(page, "Score"))
    assert obtenu == ("2026-03-20", 95), f"B20 : Notion affiche l'analyse {obtenu} au lieu de celle du 2026-03-20 (95)"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B21 deux postes qui synchronisent en même temps créent deux fiches")
def test_b21_course_entre_deux_postes(faux, db, poste):
    autre = poste("associe")
    for base in (db, autre):
        for i in range(3):
            ajoute(base, f"node/{i}")
    fait = []

    def pendant_la_synchro(methode, chemin, corps):
        # L'associé synchronise pendant que ce poste en est à sa première création.
        if (methode, chemin) == ("POST", "/pages") and not fait:
            fait.append(True)
            faux._verrou.release()  # la requête en cours n'est pas encore traitée par Notion
            try:
                synchro(autre)
            finally:
                faux._verrou.acquire()

    faux.avant.append(pendant_la_synchro)
    synchro(db)
    assert fait, "la synchro concurrente doit avoir eu lieu"
    doubles = {f"node/{i}": len(faux.de(f"node/{i}")) for i in range(3) if len(faux.de(f"node/{i}")) > 1}
    # Le tout premier commerce est créé dans la même seconde : seul un nettoyage après coup peut l'éviter.
    doubles.pop("node/0", None)
    assert not doubles, f"B21 : fiches en double, y compris loin de la collision : {doubles}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B22 fiches en double : seul le Statut de la première est lu")
def test_b22_statut_du_doublon_ignore(faux, db):
    for statut in ("À contacter", "Ne pas contacter"):
        faux.ajouter(**{"Nom": {"title": []}, "ID OSM": texte("node/1"), "Statut": choix(statut)})
    ajoute(db)
    r = synchro(db)
    assert r["duplicates_existing"] == 1, "le doublon doit être compté"
    obtenu = db.get("node/1")["notion_status"]
    assert obtenu == "Ne pas contacter", f"B22 : une des deux fiches dit « Ne pas contacter », l'app retient {obtenu!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B23 colonne Statut passée au type « status » : statuts effacés en silence")
def test_b23_type_de_colonne_change(faux, db):
    from prospection import sync

    ajoute(db)
    synchro(db)
    page = faux.de("node/1")[0]
    faux.ecrire(page["id"], Statut=choix("Ne pas contacter"))
    synchro(db)
    assert db.get("node/1")["notion_status"] == "Ne pas contacter", "le statut doit d'abord être connu"
    # Un associé convertit la colonne en type « Statut » natif de Notion (menu de la colonne → Type).
    faux.colonnes["Statut"] = {"id": faux.colonnes["Statut"]["id"], "name": "Statut", "type": "status", "status": {}}
    page["properties"]["Statut"] = {"id": faux.colonnes["Statut"]["id"], "type": "status", "status": {"name": "Ne pas contacter"}}
    try:
        synchro(db)
    except sync.SetupNeeded:
        pass  # refuser la synchro avec un message clair est aussi une bonne réponse
    obtenu = db.get("node/1")["notion_status"]
    assert obtenu == "Ne pas contacter", f"B23 : après conversion de la colonne, le statut local devient {obtenu!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B07 téléphone ou email complété à la main dans Notion remplacé par du vide")
def test_b07_saisie_manuelle_videe(faux, db):
    from prospection import analyzer

    ajoute(db)
    synchro(db)
    page = faux.de("node/1")[0]
    faux.ecrire(page["id"], Email={"email": "patron@commerce.test"}, Téléphone={"phone_number": "04 77 00 00 00"})
    db.save_analysis("node/1", analyzer.STATE_NOT_FOUND, None, ["Aucun site"], None, None)  # une analyse suffit à déclencher l'envoi
    assert synchro(db)["updated"] == 1, "la fiche doit être mise à jour"
    obtenu = (faux.valeur(page, "Email"), faux.valeur(page, "Téléphone"))
    assert obtenu == ("patron@commerce.test", "04 77 00 00 00"), f"B07 : coordonnées saisies à la main devenues {obtenu}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B89 coupure réseau : la synchro insiste commerce par commerce pendant des heures")
def test_b89_coupure_reseau(faux, db, horloge):
    for i in range(60):
        ajoute(db, f"node/{i}")
    faux.avant.append(lambda m, c, _: requests.exceptions.ConnectionError("coupé") if (m, c) == ("POST", "/pages") else None)
    r = synchro(db)
    assert r["errors"], "la coupure doit être signalée"
    minutes = horloge.attendu / 60
    assert minutes < 3, f"B89 : {minutes:.0f} min d'attente pour 60 commerces, {len(r['errors'])} erreurs identiques"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B90 synchro arrêtée par un refus de Notion annoncée « terminée »")
def test_b90_echec_annonce_termine(faux, client, db):
    for i in range(3):
        ajoute(db, f"node/{i}")
    faux.avant.append(lambda m, c, _: erreur(403, "restricted_resource") if (m, c) == ("POST", "/pages") else None)
    assert client.post("/api/sync", json={}).status_code == 200, "la synchro doit démarrer"
    job = attendre(client)
    assert faux.pages == {}, "rien n'a pu être créé"
    assert job["status"] == "error" or "erreur" in job["message"].lower(), f"B90 : statut {job['status']!r}, message {job['message']!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B24 fiche mise à la corbeille recréée avec le Statut « À contacter »")
def test_b24_corbeille(faux, db):
    ajoute(db)
    synchro(db)
    page = faux.de("node/1")[0]
    faux.ecrire(page["id"], Statut=choix("Ne pas contacter"))
    synchro(db)
    assert db.get("node/1")["notion_status"] == "Ne pas contacter", "le statut doit d'abord être connu"
    page["in_trash"] = page["archived"] = True
    synchro(db)
    statuts = [faux.valeur(p, "Statut") for p in faux.de("node/1")]
    assert statuts in ([], ["Ne pas contacter"]), f"B24 : fiche supprimée recréée avec le statut {statuts}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B91 potentiel changé pendant la lecture de Notion remplacé par l'ancien")
def test_b91_saisie_pendant_la_synchro(faux, db):
    from prospection import sync
    from prospection.notion import NotionClient

    ajoute(db)
    synchro(db)
    fait = []

    def saisie(methode, chemin, corps):
        if chemin.endswith("/query") and not fait:
            fait.append(True)
            sync.set_potential(db, NotionClient("ntn_factice"), "node/1", "Fort", None)

    faux.apres.append(saisie)  # la réponse de Notion est déjà calculée quand l'utilisateur clique
    synchro(db)
    assert fait and faux.valeur(faux.de("node/1")[0], "Potentiel") == "Fort", "la saisie doit être arrivée dans Notion"
    obtenu = db.get("node/1")["potential"]
    assert obtenu == "Fort", f"B91 : Notion contient « Fort », l'app affiche {obtenu!r}"


def test_colonnes_manuelles_jamais_envoyees(faux, db):
    from prospection import analyzer, sync

    ajoute(db)
    synchro(db)
    creation = next(c for m, ch, c in faux.appels if (m, ch) == ("POST", "/pages"))["properties"]
    assert creation["Statut"] == choix("À contacter")
    assert set(creation) & set(sync.MANUAL_PROPS) == {"Statut"}
    db.save_analysis("node/1", analyzer.STATE_NOT_FOUND, None, ["Aucun site"], None, None)
    faux.appels.clear()
    assert synchro(db)["updated"] == 1
    maj = next(c for m, ch, c in faux.appels if m == "PATCH")["properties"]
    assert not set(maj) & {*sync.MANUAL_PROPS, "Email envoyé le"}


def test_sans_changement_aucune_ecriture(faux, db):
    for i in range(201):
        ajoute(db, f"node/{i}")
    assert synchro(db)["created"] == 201
    faux.appels.clear()
    r = synchro(db)
    assert (r["unchanged"], r["created"], r["updated"]) == (201, 0, 0)
    assert faux.nombre("POST", r"/data_sources/.*/query") == 3  # 201 fiches lues par pages de 100
    assert faux.nombre("PATCH", ".*") == faux.nombre("POST", "/pages") == 0


def test_synchro_annulee_reprend_sans_doublon(faux, db):
    for i in range(6):
        ajoute(db, f"node/{i}")
    cancel = threading.Event()
    faux.apres.append(lambda m, c, _: cancel.set() if (m, c) == ("POST", "/pages") and len(faux.pages) == 2 else None)
    r = synchro(db, cancel=cancel)
    assert (r["cancelled"], r["created"]) == (True, 2)
    r = synchro(db)
    assert (r["cancelled"], r["created"], r["unchanged"], len(faux.pages)) == (False, 4, 2, 6)


def test_regles_d_exclusion(faux, cfg, db):
    ajoute(db, "node/chaine", is_chain=1)
    ajoute(db, "node/disparu", zone="Ailleurs")
    ajoute(db, "node/faible")
    ajoute(db, "node/limite")
    db.mark_gone("Ailleurs", ["boutiques"], set())
    db.save_priorities([(90, "", "node/chaine"), (90, "", "node/disparu"), (39, "", "node/faible"), (40, "", "node/limite")])
    cfg.ecrire(notion_priorite_min=40)
    r = synchro(db)
    assert (r["created"], r["excluded"]) == (1, 3) and faux.de("node/limite")
    cfg.ecrire(notion_priorite_min=0, notion_exclure_chaines=False)
    assert synchro(db)["created"] == 2 and not faux.de("node/disparu")
    # Une fiche déjà présente continue d'être mise à jour, même si le commerce devient exclu.
    cfg.ecrire(notion_priorite_min=100)
    db.save_priority("node/limite", 1, "changé")
    r = synchro(db)
    assert (r["updated"], r["excluded"]) == (1, 1)


def test_commerce_disparu_reste_dans_notion(faux, db):
    """La disparition dans OSM se propage : priorité 0 et raison, mais la fiche et ses colonnes manuelles restent."""
    from prospection.jobs import JobManager

    ajoute(db, phone="0477000000")
    JobManager(db).recompute_priorities()
    synchro(db)
    page = faux.de("node/1")[0]
    assert faux.valeur(page, "Priorité") > 0
    faux.ecrire(page["id"], Statut=choix("Intéressé"))
    db.mark_gone("Testville", ["boutiques"], set())
    JobManager(db).recompute_priorities()
    assert synchro(db)["updated"] == 1 and faux.de("node/1") == [page]
    assert (faux.valeur(page, "Priorité"), faux.valeur(page, "Statut")) == (0, "Intéressé")
    assert faux.valeur(page, "Raison priorité") == "N'apparaît plus dans OpenStreetMap (fermé ou déplacé ?)"


def test_limites_de_notion_respectees(faux, db):
    from prospection import analyzer

    ajoute(db, name="N" * 3000, category="Bar, tabac, presse", address="A" * 5000,
           analyse=(analyzer.STATE_WEAK, 40, ["p" * 900] * 4, "2026-01-01T00:00:00+00:00"))
    r = synchro(db)
    assert (r["created"], r["errors"]) == (1, [])
    page = faux.de("node/1")[0]
    assert faux.valeur(page, "Catégorie") == "Bar  tabac  presse"
    assert len(faux.valeur(page, "Problèmes")) == len(faux.valeur(page, "Nom")) == 2000


def test_colonnes_manquantes_ajoutees(faux, db):
    from prospection import sync

    for nom in ("Potentiel", "Relancer le"):
        del faux.colonnes[nom]
    faux.colonnes["Commerce"] = faux.colonnes.pop("Nom") | {"name": "Commerce"}  # colonne titre renommée
    ajoute(db, name="Chez Paul")
    synchro(db)
    assert set(sync.schema()) - {"Nom"} <= set(faux.colonnes) and "Nom" not in faux.colonnes
    assert faux.valeur(faux.de("node/1")[0], "Commerce") == "Chez Paul"


# ------------------------------------------------------------------ tâches


def attendre(client, delai=10):
    fin = vrai_temps.monotonic() + delai
    while vrai_temps.monotonic() < fin:
        job = client.get("/api/job").get_json()
        if job["status"] != "running":
            return job
        vrai_temps.sleep(0.01)
    raise RuntimeError(f"la tâche ne se termine pas : {job}")


def lancer(gestion, genre, cible, *args, delai=10):
    job = gestion.start(genre, cible, *args)
    fin = vrai_temps.monotonic() + delai
    while job.status == "running" and vrai_temps.monotonic() < fin:
        vrai_temps.sleep(0.01)
    assert job.status != "running", f"la tâche ne se termine pas : {job.message}"
    return job


def element(numero, nom=None, type_="node", **tags):
    tags = {cle.replace("__", ":"): v for cle, v in tags.items()}
    return {"type": type_, "id": numero, "lat": 45.4, "lon": 4.4 + numero / 10000, "tags": {"name": nom or f"Commerce {numero}"} | tags}


@pytest.fixture
def osm_local(cfg, db, reseau, horloge):
    """`osm_local(éléments, remark=…)` : prochaine réponse d'Overpass. « Testville » est déjà géocodée."""
    from prospection import assistant

    adresse, reponse = "https://overpass.test/api/interpreter", {}
    cfg.ecrire(overpass_url=adresse, overpass_secours=[])
    reseau.add_callback("POST", adresse, callback=lambda requete: (200, JSON_, json.dumps(reponse)))
    db.geocode_put("fr|testville", {"kind": "area", "area_id": 3600000001, "label": "Testville, France", "lat": 45.4, "lon": 4.4,
                                    "rank": 16, "type": "city", "bbox": [45.0, 46.0, 4.0, 5.0]})
    assistant._cache.clear()

    def repondre(elements, **extra):
        reponse.clear()
        reponse.update({"elements": elements} | extra)

    yield repondre
    assistant._cache.clear()


@pytest.fixture
def sites(monkeypatch):
    """Remplace l'analyse d'un site : `sites.vus` liste les adresses visitées."""
    from prospection import analyzer

    class Sites:
        def __init__(self):
            self.vus: list[str] = []
            self.pendant = lambda url: None

        def __call__(self, url, session=None, timeout=None, category_group=None):
            self.vus.append(url)
            self.pendant(url)
            return analyzer.Result(analyzer.STATE_WEAK, 50, ["Le site est lent."], url)

    s = Sites()
    monkeypatch.setattr(analyzer, "analyze", s)
    return s


def criteres(**options):
    return {"zone": "Testville", "scope": "zone", "groups": [], "types": [], "exclude_chains": False, "max_results": 0} | options


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B36 réponse partielle d'Overpass : tous les commerces manquants sont dits disparus")
def test_b36_reponse_partielle(osm_local, sites, db):
    from prospection.jobs import JobManager

    gestion = JobManager(db)
    osm_local([element(i, shop="bakery") for i in range(1, 21)])
    job = lancer(gestion, "search", gestion.search_job, "Testville", ["boutiques"])
    assert job.result["found"] == 20, "la première recherche doit trouver 20 commerces"
    # Overpass répond 200 avec ce qu'il a eu le temps de lire, et le signale dans « remark ».
    osm_local([element(1, shop="bakery")], remark="runtime error: Query timed out in \"query\" at line 3 after 180 seconds.")
    lancer(gestion, "search", gestion.search_job, "Testville", ["boutiques"])
    disparus = [b for b in db.all() if b["gone"]]
    assert not disparus, f"B36 : {len(disparus)} commerces sur 20 marqués disparus, priorité {disparus[0]['priority']}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B34 chercher une catégorie fait disparaître les commerces d'une autre")
def test_b34_autre_categorie_disparue(osm_local, sites, db):
    from prospection.jobs import JobManager

    gestion = JobManager(db)
    restaurants = [element(i, amenity="restaurant") for i in range(1, 6)]
    librairie_cafe = element(50, "Le Café des livres", shop="books", amenity="cafe")
    osm_local([*restaurants, librairie_cafe])
    lancer(gestion, "search", gestion.assisted_search_job, criteres(groups=["restaurants"]))
    assert not [b for b in db.all() if b["gone"]], "rien n'a disparu après la première recherche"
    # Recherche « Boutiques » : la librairie-café en fait partie (tag shop), les restaurants ne sont pas demandés.
    osm_local([element(60, shop="shoes"), librairie_cafe])
    job = lancer(gestion, "search", gestion.assisted_search_job, criteres(groups=["boutiques"]))
    assert job.status == "done" and job.result["total_zone"] == 2, "la seconde recherche doit aboutir"
    disparus = sorted(b["osm_id"] for b in db.all() if b["gone"])
    assert not disparus, f"B34 : {len(disparus)} restaurants marqués disparus par une recherche de boutiques"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B35 une seule adresse de site malformée arrête toute l'analyse")
def test_b35_adresse_malformee(cfg, db, horloge, serveur):
    from prospection.jobs import JobManager

    serveur.pages["*"] = "<html><title>Boulangerie</title><body>bonjour</body></html>"
    ajoute(db, "node/1", website="http://www.boulangerie..fr")  # faute de frappe réelle dans OSM : deux points
    for i in range(2, 6):
        ajoute(db, f"node/{i}", website=f"{serveur.url}/{i}")
    gestion = JobManager(db)
    lancer(gestion, "pending", gestion.pending_job, None)
    job = lancer(gestion, "pending", gestion.pending_job, None)  # « Reprendre » n'y change rien
    restants = [o for o in db.pending_analysis_ids() if o != "node/1"]
    assert not restants, f"B35 : {len(restants)} sites valides jamais analysés, tâche {job.status!r} : {job.message!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B105 envoi automatique annulé ou en échec annoncé comme réussi")
@pytest.mark.parametrize("cas", ["annulation", "erreurs"])
def test_b105_envoi_automatique_incomplet(osm_local, sites, faux, db, cas):
    from prospection.jobs import JobManager

    gestion = JobManager(db)
    osm_local([element(i, shop="bakery") for i in range(1, 6)])

    def incident(methode, chemin, corps):
        if (methode, chemin) != ("POST", "/pages"):
            return None
        if cas == "annulation":
            gestion.current.cancel.set()  # l'utilisateur clique sur « Annuler » pendant l'envoi
            return None
        return erreur(400, "validation_error")

    faux.avant.append(incident)
    job = lancer(gestion, "search", gestion.assisted_search_job, criteres(groups=["boutiques"], auto_notion=True))
    assert len(faux.pages) < 5, "l'envoi doit être incomplet"
    texte_final = " ".join([job.message, *job.log[-3:], str(job.result["notion"].get("error", ""))]).lower()
    signale = job.status == "cancelled" or any(mot in texte_final for mot in ("annul", "erreur", "échec", "incomplet"))
    assert signale, f"B105 : {len(faux.pages)} fiches envoyées sur 5, tâche {job.status!r}, journal {job.log[-2:]}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B106 deux commerces au même site : règle « restaurant » appliquée selon l'ordre")
def test_b106_cache_par_adresse(cfg, db, horloge, serveur):
    from prospection.jobs import JobManager

    serveur.pages["*"] = "<html><title>Hôtel des Voyageurs</title><body><p>" + "Chambres calmes au centre. " * 80 + "</p></body></html>"
    ajoute(db, "node/1", website=serveur.url + "/", category_group="hebergement")
    ajoute(db, "node/2", website=serveur.url + "/", category_group="restaurants")
    gestion = JobManager(db)
    lancer(gestion, "pending", gestion.pending_job, None)
    hotel, restaurant = db.get("node/1"), db.get("node/2")
    assert hotel["problems"] and not any("restaurant" in p for p in hotel["problems"]), "l'hôtel est analysé sans la règle restaurant"
    assert any("restaurant" in p for p in restaurant["problems"]), (
        f"B106 : la règle « Ni carte ni réservation » manque au restaurant (score {restaurant['score']}, comme l'hôtel)"
    )


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B107 envoi automatique ignoré tant que la base Notion n'est pas créée")
def test_b107_base_a_creer(osm_local, sites, faux, cfg, db, client):
    from prospection.jobs import JobManager

    cfg.ecrire(notion_database_id="")
    cfg.env(NOTION_PARENT_PAGE_ID="33333333333333333333333333333333")
    faux.colonnes.clear()
    assert client.get("/api/state").get_json()["notion_ready"] is True, "l'app se dit prête pour Notion"
    osm_local([element(1, shop="bakery")])
    gestion = JobManager(db)
    job = lancer(gestion, "search", gestion.assisted_search_job, criteres(groups=["boutiques"], auto_notion=True))
    assert job.status == "done", "la recherche doit aboutir"
    assert len(faux.pages) == 1, f"B107 : aucune fiche envoyée, résultat {job.result['notion']}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B108 après une erreur, les priorités ne sont pas recalculées")
def test_b108_priorites_apres_erreur(osm_local, sites, db):
    from prospection.jobs import JobManager

    def panne(url):
        if len(sites.vus) == 3:
            raise RuntimeError("disque plein")

    sites.pendant = panne
    osm_local([element(i, shop="bakery", phone="0477000000", website=f"http://site{i}.test") for i in range(1, 6)])
    gestion = JobManager(db)
    job = lancer(gestion, "search", gestion.search_job, "Testville", ["boutiques"])
    assert job.status == "error" and db.count() == 5, "la recherche doit s'arrêter en erreur après l'enregistrement"
    nulles = [b["osm_id"] for b in db.all() if not b["priority"]]
    assert not nulles, f"B108 : {len(nulles)} commerces avec téléphone restent à la priorité 0"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B109 un type de commerce dont le dernier a fermé n'est jamais marqué disparu")
def test_b109_dernier_du_type(osm_local, sites, db):
    from prospection import assistant
    from prospection.jobs import JobManager

    gestion = JobManager(db)
    osm_local([element(1, shop="bakery")])
    lancer(gestion, "search", gestion.assisted_search_job, criteres(types=["shop=bakery"], fresh=True))
    assistant._cache.clear()
    osm_local([])
    job = lancer(gestion, "search", gestion.assisted_search_job, criteres(types=["shop=bakery"], fresh=True))
    assert job.status == "done" and job.result["total_zone"] == 0, "la seconde recherche doit aboutir sans résultat"
    assert db.get("node/1")["gone"], "B109 : la boulangerie n'est plus dans OSM mais reste affichée comme active"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B39 recherche élargie : seuls les commerces déjà gardés sont proposés")
def test_b39_couverture_tronquee(osm_local, sites, db):
    from prospection import assistant
    from prospection.jobs import JobManager

    gestion = JobManager(db)
    osm_local([element(i, shop="bakery") for i in range(1, 31)])
    job = lancer(gestion, "search", gestion.assisted_search_job, criteres(groups=["boutiques"], max_results=5))
    assert (job.result["total_zone"], job.result["found"]) == (30, 5), "première recherche : 5 gardés sur 30"
    assistant._cache.clear()  # l'app est relancée le lendemain
    job = lancer(gestion, "search", gestion.assisted_search_job, criteres(groups=["boutiques"], max_results=0))
    assert job.result["found"] == 30, f"B39 : sans maximum, {job.result['found']} commerces trouvés sur 30"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B110 recherche annulée : l'historique affiche 0 commerce trouvé")
def test_b110_historique_apres_annulation(osm_local, sites, db):
    from prospection.jobs import JobManager

    gestion = JobManager(db)
    sites.pendant = lambda url: gestion.current.cancel.set()
    osm_local([element(i, shop="bakery", website=f"http://site{i}.test") for i in range(1, 6)])
    job = lancer(gestion, "search", gestion.search_job, "Testville", ["boutiques"])
    ligne = db.last_searches(1)[0]
    assert (job.status, ligne["status"], db.count()) == ("cancelled", "annulée", 5), "annulée après l'enregistrement de 5 commerces"
    assert ligne["found"] == 5, f"B110 : 5 commerces enregistrés, l'historique affiche {ligne['found']} trouvé et {ligne['new']} nouveau"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B111 page Facebook ajoutée dans OSM : la fiche garde « Aucun site indiqué »")
def test_b111_reseau_social_ajoute(osm_local, sites, db):
    from prospection.jobs import JobManager

    gestion = JobManager(db)
    osm_local([element(1, shop="bakery")])
    lancer(gestion, "search", gestion.search_job, "Testville", ["boutiques"])
    osm_local([element(1, shop="bakery", contact__facebook="https://www.facebook.com/chezpaul")])
    lancer(gestion, "search", gestion.search_job, "Testville", ["boutiques"])
    b = db.get("node/1")
    assert b["social"] == "https://www.facebook.com/chezpaul", "la page Facebook doit être enregistrée"
    assert "Facebook" in b["problems"][0], f"B111 : problème affiché : {b['problems']}, raison : {b['priority_reason']!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B112 mise à jour hebdomadaire en cours prise pour une recherche interrompue")
def test_b112_recherche_d_un_autre_processus(osm_local, sites, cfg, db):
    from prospection.db import Database
    from prospection.jobs import JobManager
    from prospection.web import create_app

    en_analyse, reprendre = threading.Event(), threading.Event()

    def premiere_visite(url):
        if len(sites.vus) == 1:
            en_analyse.set()
            reprendre.wait(10)

    sites.pendant = premiere_visite
    osm_local([element(i, shop="bakery", website=f"http://site{i}.test") for i in range(1, 6)])
    hebdo = JobManager(db)  # la tâche planifiée du lundi, dans son propre processus
    hebdo.start("search", hebdo.search_job, "Testville", ["boutiques"], False, True)
    assert en_analyse.wait(5), "la mise à jour hebdomadaire doit être en pleine analyse"
    app = create_app(Database(cfg.module.DB_PATH), auto_resume=True)  # l'utilisateur ouvre l'app
    statut = db.last_searches(1)[0]["status"]
    reprendre.set()
    fenetre = app.config["JOBS"]
    fin = vrai_temps.monotonic() + 10
    while (hebdo.busy() or fenetre.busy()) and vrai_temps.monotonic() < fin:
        vrai_temps.sleep(0.01)
    doubles = sum(n > 1 for n in Counter(sites.vus).values())
    assert statut == "en cours" and not doubles, f"B112 : recherche active marquée {statut!r}, {doubles} sites sur 5 visités deux fois"


def test_une_seule_tache_a_la_fois(db):
    """Deux clics simultanés : le verrou de `start` n'en laisse passer qu'un, et il est rendu après une erreur."""
    from prospection.jobs import JobManager

    gestion, fin, resultats = JobManager(db), threading.Event(), []
    depart = threading.Barrier(16)

    def clic():
        depart.wait()
        try:
            gestion.start("sync", lambda job: fin.wait(5))
            resultats.append("lancée")
        except RuntimeError as e:
            resultats.append(str(e))

    fils = [threading.Thread(target=clic) for _ in range(16)]
    [f.start() for f in fils]
    [f.join() for f in fils]
    fin.set()
    assert Counter(resultats) == {"lancée": 1, "Une tâche est déjà en cours. Attendez la fin ou annulez-la.": 15}
    while gestion.busy():
        vrai_temps.sleep(0.005)

    def plante(job):
        raise ValueError("boum")

    assert lancer(gestion, "sync", plante).status == "error"
    assert lancer(gestion, "sync", lambda job: None).status == "done"


def test_erreur_et_annulation_ferment_la_recherche(osm_local, sites, db):
    from prospection.jobs import JobManager

    gestion = JobManager(db)
    osm_local([element(1, shop="bakery")])
    ajoute(db, "node/99")
    gestion_annulee = lancer(gestion, "search", lambda job: (job.cancel.set(), gestion.search_job(job, "Testville", ["boutiques"])))
    assert gestion_annulee.status == "cancelled" and not db.get("node/99")["gone"]
    db.geocode_put("fr|france", {"kind": "area", "area_id": 1, "label": "France", "lat": 46, "lon": 2, "rank": 4})
    assert lancer(gestion, "search", gestion.search_job, "France", ["boutiques"]).status == "error"
    assert [s["status"] for s in db.last_searches(2)] == ["erreur", "annulée"]
    assert db.interrupted_searches() == []


def test_un_maximum_ne_fait_rien_disparaitre(osm_local, sites, db):
    """Les disparitions se jugent sur toute la zone, pas sur les commerces gardés."""
    from prospection.jobs import JobManager

    gestion = JobManager(db)
    osm_local([element(i, shop="bakery") for i in range(1, 11)])
    lancer(gestion, "search", gestion.assisted_search_job, criteres(groups=["boutiques"]))
    job = lancer(gestion, "search", gestion.assisted_search_job, criteres(groups=["boutiques"], max_results=2, fresh=True))
    assert (job.result["found"], job.result["gone"]) == (2, 0)


@pytest.mark.parametrize("nombre", [10, 60])
def test_attente_entre_sites(cfg, db, horloge, sites, nombre):
    """1,5 s après chaque adresse visitée, y compris la dernière et même si l'hébergeur change ; 0 s si l'adresse est déjà vue."""
    from prospection.jobs import JobManager

    cfg.ecrire(delai_entre_sites_s=1.5)
    for i in range(nombre):
        ajoute(db, f"node/{i}", website=f"http://site{i}.test")
        ajoute(db, f"way/{i}", website=f"http://site{i}.test")
    gestion = JobManager(db)
    assert lancer(gestion, "pending", gestion.pending_job, None).result["analysed"] == 2 * nombre
    assert len(sites.vus) == nombre
    assert horloge.attendu == pytest.approx(1.5 * nombre)


def test_reanalyse_selon_l_age(cfg, db):
    from datetime import datetime, timedelta

    from prospection import analyzer
    from prospection.jobs import JobManager

    def il_y_a(**ecart):
        return (datetime.now(UTC) - timedelta(**ecart)).isoformat()

    cas = {
        "node/recent": (analyzer.STATE_WEAK, il_y_a(days=6, hours=23)),
        "node/vieux": (analyzer.STATE_WEAK, il_y_a(days=7, minutes=1)),
        "node/casse": (analyzer.STATE_BROKEN, il_y_a(minutes=5)),
        "node/bloque": (analyzer.STATE_UNVERIFIED, il_y_a(minutes=5)),
    }
    for oid, (etat, date) in cas.items():
        ajoute(db, oid, website="http://x.test", analyse=(etat, 50, [], date))
    ajoute(db, "node/sans")
    gestion = JobManager(db)
    ids = [*cas, "node/sans"]
    assert gestion._sites_to_analyze(ids, False) == ["node/vieux", "node/casse", "node/bloque"]
    assert gestion._sites_to_analyze(ids, True) == list(cas)
    assert db.get("node/sans")["site_state"] == analyzer.STATE_NOT_FOUND
