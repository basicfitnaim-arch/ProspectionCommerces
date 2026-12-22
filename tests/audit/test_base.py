"""Base SQLite (`db`) et filtres (`queries`) : bugs DB-xx et QRY-xx, plus quelques règles verrouillées."""

import datetime as dt
import sqlite3
import sys
import threading
import time
from types import SimpleNamespace

import pytest
import responses

OVERPASS = "https://overpass-api.de/api/interpreter"
SECOURS = ("https://overpass.private.coffee/api/interpreter", "https://overpass.kumi.systems/api/interpreter")
TOUT = {"hide_chains": "0", "hide_dnc": "0"}


# ---------------------------------------------------------------- outils


@pytest.fixture(autouse=True)
def sans_attente(monkeypatch):
    """Vide le cache mémoire de l'assistant et supprime les attentes entre deux serveurs Overpass."""
    from prospection import assistant, osm

    assistant._cache.clear()
    monkeypatch.setattr(osm, "_sleep", lambda *a, **k: None)
    monkeypatch.setattr(osm, "_status_wait", lambda *a, **k: 0)
    yield
    assistant._cache.clear()


@pytest.fixture
def commerce(commerce):
    """Comme la fixture commune, avec `is_chain=0` : sans valeur, les filtres par défaut masquent le commerce."""
    return lambda *a, **champs: commerce(*a, **({"is_chain": 0} | champs))


def element(numero, lat=45.40, lon=4.40, nom=None, **tags):
    tags = tags or {"shop": "bakery"}
    return {"type": "node", "id": numero, "lat": lat, "lon": lon, "tags": {"name": nom or f"Commerce {numero}"} | tags}


def zone_connue(db, nom="testville", **champs):
    """Met la zone en cache pour ne pas appeler Nominatim."""
    db.geocode_put(
        f"fr|{nom}",
        {"kind": "area", "area_id": 3600000001, "label": "Testville, France", "lat": 45.4, "lon": 4.4,
         "rank": 16, "type": "city", "bbox": [45.3, 45.5, 4.3, 4.5]} | champs,
    )


def criteres(**champs):
    return {"zone": "Testville", "scope": "zone", "radius_m": 1000, "groups": [], "types": [], "require_phone": False,
            "exclude_chains": True, "only_no_site": False, "max_results": 0, "auto_notion": False, "fresh": False} | champs


def lancer(db, tache, *args, elements=(), **extra):
    """Exécute une tâche de fond dans le thread du test, Overpass simulé. Renvoie la tâche."""
    from prospection import jobs

    gestion, job = jobs.JobManager(db), jobs.Job("search")
    kw = {"confirmed": True} if tache == "search_job" else {}
    with responses.RequestsMock(assert_all_requests_are_fired=False) as r:
        for url in (OVERPASS, *SECOURS):
            r.post(url, json={"elements": list(elements)} | extra)
        getattr(gestion, tache)(job, *args, **kw)
    return job


def horloge(monkeypatch, instant):
    """Fige l'heure vue par `prospection.db`. Renvoie un objet dont `.t` (datetime avec fuseau) est modifiable."""
    from prospection import db as module

    heure = SimpleNamespace(t=instant)

    class Fige(dt.datetime):
        @classmethod
        def now(cls, tz=None):
            return cls.fromtimestamp(heure.t.timestamp(), tz)

    monkeypatch.setattr(module, "datetime", Fige)
    return heure


# ---------------------------------------------------------------- disparition d'OSM


@pytest.mark.xfail(strict=True, raises=AssertionError,
                   reason="B34 chercher « Boutiques » fait disparaître les restaurants de la zone")
def test_b34_autre_categorie_non_disparue(db):
    zone_connue(db)
    lancer(db, "assisted_search_job", criteres(groups=["restaurants"]),
           elements=[element(1, nom="Chez Paul", amenity="restaurant"), element(2, nom="Le Zinc", amenity="bar")])
    assert not db.get("node/1")["gone"], "précondition : restaurant présent"

    # Un tabac-bar est renvoyé par le filtre « Boutiques », mais l'app le classe dans « restaurants ».
    lancer(db, "assisted_search_job", criteres(groups=["boutiques"], fresh=True),
           elements=[element(3, nom="Tabac-bar du Centre", shop="tobacco", amenity="bar")])

    disparus = [i for i in ("node/1", "node/2") if db.get(i)["gone"]]
    assert disparus == [], f"B34 : la recherche « Boutiques » a marqué disparus les restaurants {disparus}"


@pytest.mark.xfail(strict=True, raises=AssertionError,
                   reason="B36 une réponse Overpass incomplète fait disparaître toute la zone")
def test_b36_reponse_overpass_incomplete(db):
    from prospection import osm

    zone_connue(db)
    lancer(db, "search_job", "Testville", ["boutiques"], elements=[element(i) for i in range(10)])
    assert db.query({})["total"] == 10, "précondition : 10 commerces affichés"

    # Dépassement de temps côté serveur : Overpass répond 200, avec « remark » et une liste vide ou tronquée.
    try:
        lancer(db, "search_job", "Testville", ["boutiques"], elements=[],
               remark='runtime error: Query timed out in "query" at line 4 after 180 seconds.')
    except osm.SearchError:
        pass  # refuser la réponse est un comportement correct

    restants = db.query({})["total"]
    assert restants == 10, f"B36 : {10 - restants} commerces marqués disparus après une réponse Overpass en erreur"


@pytest.mark.xfail(strict=True, raises=AssertionError,
                   reason="B109 le dernier commerce d'un type n'est jamais marqué disparu")
def test_b109_dernier_du_type(db):
    zone_connue(db)
    recherche = criteres(types=["shop=bakery"], fresh=True)
    lancer(db, "assisted_search_job", recherche, elements=[element(1)])
    assert db.get("node/1") is not None, "précondition : boulangerie enregistrée"
    from prospection import assistant

    assistant._cache.clear()
    lancer(db, "assisted_search_job", recherche, elements=[])
    assert db.get("node/1")["gone"], "B109 : la seule boulangerie a quitté OSM mais reste affichée comme ouverte"


@pytest.mark.xfail(strict=True, raises=AssertionError,
                   reason="B143 la même zone écrite avec une autre casse devient une deuxième zone")
def test_b143_casse_de_la_zone(db):
    zone_connue(db)
    lancer(db, "search_job", "Testville", ["boutiques"], elements=[element(1), element(2)])
    lancer(db, "search_job", "testville", ["boutiques"], elements=[element(1)])

    zones = [z for z, _ in db.facets()["zones"]]
    assert len(zones) == 1, f"B143 : une seule ville recherchée, mais les zones {zones} sont enregistrées"
    assert db.get("node/2")["gone"], "B143 : le commerce disparu n'est pas repéré, il est rattaché à l'autre écriture"


@pytest.mark.xfail(strict=True, raises=AssertionError,
                   reason="B144 réduire le rayon de quartier marque disparus les commerces hors du nouveau rayon")
def test_b144_rayon_reduit(cfg, db):
    zone_connue(db, "place jacquard", kind="around", rank=26, type="square")
    cfg.ecrire(rayon_quartier_m=1000)
    proche, loin = element(1), element(2, lat=45.4072)  # environ 800 m du centre
    lancer(db, "search_job", "Place Jacquard", ["boutiques"], elements=[proche, loin])
    cfg.ecrire(rayon_quartier_m=300)
    lancer(db, "search_job", "Place Jacquard", ["boutiques"], elements=[proche])
    assert not db.get("node/2")["gone"], "B144 : commerce à 800 m marqué disparu alors que seul le rayon a changé"


def test_disparition_reapparition_et_deux_zones(db, commerce):
    """Règle de mark_gone : limité à la zone et aux catégories ; revoir un commerce annule la disparition."""
    commerce("Quartier", osm_id="node/1")
    commerce("Ville", osm_id="node/1")
    commerce("Ville", osm_id="node/2")
    commerce("Ville", osm_id="node/3", category_group="sante")
    assert db.mark_gone("Ville", ["boutiques"], {"node/1"}) == 1
    assert [db.get(f"node/{i}")["gone"] for i in (1, 2, 3)] == [False, True, False]
    assert db.mark_gone("Ville", [], set()) == 0
    commerce("Ville", osm_id="node/2")
    assert not db.get("node/2")["gone"]


def test_recherche_limitee_ou_annulee_ne_fait_rien_disparaitre(db):
    from prospection import assistant, jobs, osm

    zone_connue(db)
    tous = [element(i, lat=45.40 + i / 1000) for i in range(6)]
    lancer(db, "assisted_search_job", criteres(types=["shop=bakery"], fresh=True), elements=tous)
    assistant._cache.clear()
    lancer(db, "assisted_search_job", criteres(types=["shop=bakery"], fresh=True, max_results=2), elements=tous)
    assert db.query({})["total"] == 6

    gestion, job = jobs.JobManager(db), jobs.Job("search")
    job.cancel.set()
    with pytest.raises(osm.Cancelled):
        gestion.assisted_search_job(job, criteres(types=["shop=bakery"], max_results=3, fresh=True))
    assert db.query({})["total"] == 6
    assert db.last_searches(1)[0]["status"] == "annulée"


# ---------------------------------------------------------------- couverture


@pytest.mark.xfail(strict=True, raises=AssertionError,
                   reason="B39 une zone est notée « déjà téléchargée » sans que ses commerces soient enregistrés")
@pytest.mark.parametrize("premiere", ["apercu", "recherche_limitee"])
def test_b39_couverture_sans_les_commerces(db, premiere):
    from prospection import assistant

    zone_connue(db)
    dans_osm = [element(i) for i in range(20)]
    if premiere == "apercu":
        job = lancer(db, "preview_job", criteres(types=["shop=bakery"]), elements=dans_osm)
        assert job.result["found"] == 20, "précondition : premier aperçu correct"
    else:
        lancer(db, "assisted_search_job", criteres(types=["shop=bakery"], max_results=5), elements=dans_osm)
        assert db.count() == 5, "précondition : seuls les 5 gardés sont enregistrés"

    assistant._cache.clear()  # 15 minutes plus tard, ou après un redémarrage de l'app
    job = lancer(db, "preview_job", criteres(types=["shop=bakery"]), elements=dans_osm)
    assert job.result["found"] == 20, (
        f"B39 : l'aperçu annonce {job.result['found']} commerces au lieu de 20 (source « {job.result['source']} »)")


@pytest.mark.xfail(strict=True, raises=AssertionError,
                   reason="B150 la couverture reconstruite au démarrage prétend que toutes les catégories sont connues")
def test_b150_couverture_initiale_limitee_aux_categories_cherchees(cfg, db):
    from prospection.db import Database

    zone_connue(db)
    lancer(db, "search_job", "Testville", ["restaurants"], elements=[element(1, amenity="restaurant")])
    assert db.coverages() == [], "précondition : cette recherche n'écrit pas de couverture"

    relance = Database(cfg.module.DB_PATH)
    job = lancer(relance, "preview_job", criteres(types=["shop=bakery"]), elements=[element(2), element(3)])
    assert job.result["found"] == 2, (
        f"B150 : {job.result['found']} boulangerie trouvée au lieu de 2, seuls les restaurants avaient été téléchargés")


# ---------------------------------------------------------------- données venues de Notion, tableau de bord


class NotionFactice:
    """Base Notion en mémoire, avec juste ce que `sync.sync` utilise."""

    def __init__(self, sync):
        self.cle, self.pages, self.ecrits = sync.KEY_PROP, {}, []

    def ajouter(self, osm_id, **proprietes):
        base = {
            self.cle: {"type": "rich_text", "rich_text": [{"plain_text": osm_id}]},
            "Statut": {"type": "select", "select": {"name": "À contacter"}},
            "Potentiel": {"type": "select", "select": None},
            "Note potentiel": {"type": "rich_text", "rich_text": []},
        }
        page = {"id": f"page-{len(self.pages) + 1}", "properties": base | proprietes}
        self.pages[page["id"]] = page
        return page

    def get_data_source(self, _id):
        noms = (self.cle, "Statut", "Potentiel", "Note potentiel")
        return {"properties": {n: {"id": n, "type": "rich_text"} for n in noms} | {"Nom": {"id": "title", "type": "title"}}}

    def query_all(self, *_a, **_k):
        return list(self.pages.values())

    def create_page(self, _ds, props):
        self.ecrits.append(props)
        osm_id = props[self.cle]["rich_text"][0]["text"]["content"]
        return self.ajouter(osm_id)

    def update_page(self, _page_id, props):
        self.ecrits.append(props)
        return {}


@pytest.fixture
def notion(monkeypatch):
    from prospection import sync

    monkeypatch.setattr(sync, "ensure_database", lambda *a, **k: "ds")
    return NotionFactice(sync)


@pytest.mark.xfail(strict=True, raises=AssertionError,
                   reason="B04 un potentiel saisi dans l'app est effacé par la synchronisation suivante")
def test_b04_potentiel_saisi_conserve(cfg, client, db, commerce, notion, monkeypatch):
    from prospection import sync

    cfg.env(NOTION_TOKEN="")
    b = commerce()
    notion.ajouter(b["osm_id"])  # la fiche a déjà été créée par un collègue ; ce poste ne le sait pas encore
    r = client.post("/api/potential", json={"osm_id": b["osm_id"], "potential": "Fort", "note": "gérant intéressé"})
    assert r.get_json()["written_to_notion"] is False, "précondition : saisie gardée en local"
    assert db.get(b["osm_id"])["potential_dirty"] == 1, "précondition : saisie à envoyer à Notion"

    sync.sync(db, notion, log=lambda m: None)

    apres = db.get(b["osm_id"])
    assert (apres["potential"], apres["potential_note"]) == ("Fort", "gérant intéressé"), (
        f"B04 : après la synchro il reste {(apres['potential'], apres['potential_note'])!r}, la saisie est perdue")


@pytest.mark.xfail(strict=True, raises=AssertionError,
                   reason="B147 « À relancer » compte les commerces à ne pas contacter et les disparus")
def test_b147_relances_du_tableau_de_bord(client, db, commerce):
    for i, statut in enumerate(("Contacté", "Ne pas contacter"), 1):
        commerce(osm_id=f"node/{i}")
        db.save_notion_manual({f"node/{i}": {"Statut": statut, "Relancer le": "2020-01-15"}})
    commerce(osm_id="node/3", category_group="sante")
    db.save_notion_manual({"node/3": {"Statut": "Contacté", "Relancer le": "2020-01-15"}})
    db.mark_gone("Testville", ["sante"], set())

    affiches = client.get("/api/businesses?relance_due=1").get_json()["total"]
    assert affiches == 1, "précondition : le filtre « À relancer (7 j) » donne un seul commerce"
    kpi = client.get("/api/dashboard").get_json()["relances"]
    assert kpi == affiches, f"B147 : le tableau de bord annonce {kpi} relances, la liste en montre {affiches}"


@pytest.mark.xfail(strict=True, raises=AssertionError,
                   reason="B148 la date de dernière synchro n'avance pas quand aucune fiche n'a changé")
def test_b148_date_de_derniere_synchro(db, commerce, notion, monkeypatch):
    from prospection import db as module
    from prospection import sync

    commerce()
    monkeypatch.setattr(module, "now_iso", lambda: "2026-01-05T08:00:00+00:00")
    sync.sync(db, notion, log=lambda m: None)
    assert db.dashboard()["last_sync"] == "2026-01-05T08:00:00+00:00", "précondition : première synchro datée"

    monkeypatch.setattr(module, "now_iso", lambda: "2026-03-05T08:00:00+00:00")
    bilan = sync.sync(db, notion, log=lambda m: None)
    assert bilan["unchanged"] == 1, "précondition : rien à changer à la deuxième synchro"
    derniere = db.dashboard()["last_sync"]
    assert derniere > "2026-03-01", f"B148 : synchro du 5 mars, mais le tableau de bord affiche {derniere}"


@pytest.mark.xfail(strict=True, raises=AssertionError,
                   reason="B149 le nombre affiché à côté d'une zone compte les commerces disparus")
def test_b149_compteur_de_zone(db, commerce):
    commerce(osm_id="node/1")
    commerce(osm_id="node/2")
    db.mark_gone("Testville", ["boutiques"], {"node/1"})
    dans_la_liste = db.query(TOUT | {"zones": "Testville"})["total"]
    assert dans_la_liste == 1, "précondition : un seul commerce encore présent"
    affiche = dict(map(tuple, db.facets()["zones"]))["Testville"]
    assert affiche == dans_la_liste, f"B149 : le filtre annonce « Testville {affiche} », la liste en montre {dans_la_liste}"


# ---------------------------------------------------------------- sauvegardes et ouverture de la base


def base_remplie(module, chemin):
    base = module.Database(chemin)
    for i in range(50):
        base.upsert_business({"osm_id": f"node/{i}", "name": f"C{i}", "category_group": "boutiques", "website": ""}, "Z",
                             commit=False)
    lot = base.new_email_batch()
    for i in range(50):
        base.save_email_draft(lot, f"node/{i}", "a@exemple.test", "Objet", "MARQUE " * 300, [])
    return base


def saine(fichier):
    con = sqlite3.connect(fichier)
    try:
        return con.execute("PRAGMA quick_check").fetchone()[0] == "ok"
    except sqlite3.DatabaseError:
        return False
    finally:
        con.close()


@pytest.mark.xfail(strict=True, raises=AssertionError,
                   reason="B51 cinq démarrages avec une base abîmée remplacent toutes les bonnes sauvegardes")
def test_b51_bonnes_sauvegardes_conservees(tmp_path, monkeypatch):
    from prospection import db as module

    heure = horloge(monkeypatch, dt.datetime(2026, 5, 1, 9, tzinfo=dt.UTC))
    chemin, dossier = tmp_path / "base.sqlite3", tmp_path / "sauvegardes"
    base = base_remplie(module, chemin)
    for _ in range(5):
        base.backup(dossier)
        heure.t += dt.timedelta(days=1)
    assert [saine(f) for f in sorted(dossier.iterdir())] == [True] * 5, "précondition : 5 bonnes sauvegardes"
    base.conn.close()

    # Une partie de la table des emails est écrasée sur le disque ; le reste est lisible, l'app s'ouvre normalement.
    brut = bytearray(chemin.read_bytes())
    page = brut.rfind(b"MARQUE MARQUE") // 4096 * 4096
    brut[page : page + 4096] = b"\xaa" * 4096
    chemin.write_bytes(brut)
    assert not saine(chemin), "précondition : base abîmée"

    for _ in range(5):  # cinq démarrages
        base = module.Database(chemin)
        assert base.count() == 50, "précondition : l'app démarre sans rien signaler"
        try:
            base.backup(dossier)
        except sqlite3.DatabaseError:
            pass  # refuser de sauvegarder une base abîmée est un comportement correct
        base.conn.close()
        heure.t += dt.timedelta(minutes=10)
    bonnes = [f.name for f in dossier.iterdir() if saine(f)]
    assert bonnes, "B51 : il ne reste aucune sauvegarde saine, elles ont été remplacées par des copies de la base abîmée"


@pytest.mark.xfail(strict=True, raises=AssertionError,
                   reason="B52 une base illisible empêche l'app de démarrer malgré les sauvegardes")
def test_b52_demarrage_avec_base_illisible(cfg, db, commerce, monkeypatch):
    import app as lanceur
    from prospection import maintenance

    commerce()
    db.backup(cfg.module.DATA_DIR / "sauvegardes")
    db.conn.close()
    cfg.module.DB_PATH.write_bytes(b"\0" * 8192)  # fichier vidé par une coupure de courant

    monkeypatch.setitem(sys.modules, "waitress", SimpleNamespace(serve=lambda *a, **k: None))
    monkeypatch.setattr(maintenance, "setup_logging", lambda: None)
    monkeypatch.setattr(sys, "argv", ["app.py", "--no-browser"])
    try:
        lanceur.main()
    except sqlite3.DatabaseError as e:
        raise AssertionError(f"B52 : l'app s'arrête au démarrage ({e}), une sauvegarde saine existait") from e


def test_rotation_des_sauvegardes(tmp_path, monkeypatch):
    """Garde les 5 plus récentes ; deux sauvegardes dans la même seconde donnent un seul fichier valide."""
    from prospection import db as module

    heure = horloge(monkeypatch, dt.datetime(2026, 5, 1, 9, tzinfo=dt.UTC))
    base = base_remplie(module, tmp_path / "base.sqlite3")
    dossier = tmp_path / "sauvegardes"
    faites = []
    for _ in range(7):
        faites.append(base.backup(dossier))
        heure.t += dt.timedelta(hours=1)
    assert sorted(dossier.iterdir()) == faites[-5:]
    heure.t -= dt.timedelta(hours=1)
    assert base.backup(dossier) == faites[-1]
    assert all(saine(f) for f in dossier.iterdir())


# ---------------------------------------------------------------- décompte des emails, historique


@pytest.mark.xfail(strict=True, raises=AssertionError,
                   reason="B145 le compteur « emails du jour » change de jour à minuit UTC et non à minuit heure locale")
def test_b145_emails_du_jour_en_heure_locale(db, commerce, monkeypatch):
    jour = dt.datetime(2026, 7, 1).astimezone()  # minuit, heure du poste
    decalage = jour.utcoffset()
    if not decalage:
        pytest.skip("poste réglé sur UTC : l'heure locale et l'heure UTC changent de jour en même temps")
    if decalage > dt.timedelta(0):  # France : à 0 h 30 il est encore la veille en UTC
        maintenant, envoi, attendu = jour + dt.timedelta(minutes=30), jour - dt.timedelta(hours=4), 0
    else:  # Amériques : à 23 h 30 il est déjà le lendemain en UTC
        maintenant, envoi, attendu = jour + dt.timedelta(hours=23, minutes=30), jour + dt.timedelta(hours=9), 1
    horloge(monkeypatch, maintenant)
    b = commerce()
    brouillon = db.save_email_draft(db.new_email_batch(), b["osm_id"], "a@exemple.test", "Objet", "Texte", [])
    ts = envoi.astimezone(dt.UTC).replace(microsecond=0).isoformat()
    db.mark_email_sent(brouillon, "a@exemple.test", "Texte", ts, False)

    compte = db.emails_sent_today()
    assert compte == attendu, (
        f"B145 : à {maintenant:%d/%m %H:%M} l'app compte {compte} email envoyé aujourd'hui, "
        f"il est parti le {envoi:%d/%m à %H:%M}")


@pytest.mark.xfail(strict=True, raises=AssertionError,
                   reason="B110 l'historique affiche 0 commerce trouvé pour une recherche annulée qui en a enregistré")
def test_b110_historique_d_une_recherche_annulee(db, monkeypatch):
    from prospection import jobs, osm

    zone_connue(db)
    gestion, job = jobs.JobManager(db), jobs.Job("search")

    def analyse(url, *a, **k):
        job.cancel.set()  # l'utilisateur annule pendant l'analyse du premier site
        return SimpleNamespace(state="Correct", score=90, problems=[], final_url=url)

    monkeypatch.setattr(jobs.analyzer, "analyze", analyse)
    trouves = [element(i, shop="bakery", website=f"https://c{i}.exemple.test") for i in range(3)]
    with responses.RequestsMock() as r:
        r.post(OVERPASS, json={"elements": trouves})
        with pytest.raises(osm.Cancelled):
            gestion.search_job(job, "Testville", ["boutiques"], confirmed=True)
    assert db.count() == 3, "précondition : les 3 commerces sont conservés"
    ligne = db.last_searches(1)[0]
    assert ligne["status"] == "annulée", "précondition : recherche annulée"
    assert ligne["found"] != 0, "B110 : l'historique indique 0 trouvé et 0 nouveau alors que 3 commerces sont enregistrés"


# ---------------------------------------------------------------- concurrence


class ConnexionObservee:
    """Relaie vers la vraie connexion et note les utilisations simultanées par plusieurs threads."""

    def __init__(self, vraie):
        self._vraie, self._dedans, self._garde, self.croisements = vraie, 0, threading.Lock(), 0

    def execute(self, *a, **k):
        with self._garde:
            self._dedans += 1
            self.croisements += self._dedans > 1
        try:
            time.sleep(0.02)
            return self._vraie.execute(*a, **k)
        finally:
            with self._garde:
                self._dedans -= 1

    def __getattr__(self, nom):
        return getattr(self._vraie, nom)


@pytest.mark.xfail(strict=True, raises=AssertionError,
                   reason="B146 /api/business lit les zones sans le verrou de la connexion partagée")
def test_b146_connexion_partagee_sous_verrou(app, db, commerce):
    for i in range(1, 7):
        commerce(osm_id=f"node/{i}")
    db.conn = observee = ConnexionObservee(db.conn)
    depart = threading.Barrier(6)

    def ouvrir_fiche(i):
        depart.wait()
        app.test_client().get(f"/api/business?id=node/{i}")

    fils = [threading.Thread(target=ouvrir_fiche, args=(i,)) for i in range(1, 7)]
    for f in fils:
        f.start()
    for f in fils:
        f.join()
    assert observee.croisements == 0, (
        f"B146 : {observee.croisements} requêtes SQL lancées pendant qu'un autre thread utilisait la même connexion")


def test_methodes_verrouillees_supportent_les_threads(db, commerce):
    """Les méthodes de Database, elles, passent toutes par le verrou : aucune erreur sous charge."""
    commerce()
    erreurs, fin = [], time.monotonic() + 0.8

    def charge(n):
        i = 0
        try:
            while time.monotonic() < fin:
                i += 1
                db.upsert_business({"osm_id": f"way/{n}-{i}", "name": "x", "is_chain": 0}, "Z", commit=False)
                db.query({"q": "x"}), db.facets(), db.pending_analysis_ids(), db.commit()
        except Exception as e:  # noqa: BLE001
            erreurs.append(repr(e))

    fils = [threading.Thread(target=charge, args=(n,)) for n in range(6)]
    for f in fils:
        f.start()
    for f in fils:
        f.join()
    assert erreurs == []


# ---------------------------------------------------------------- filtres et tris


def noms(client, **params):
    r = client.get("/api/businesses", query_string=params)
    assert r.status_code == 200, "précondition : la liste répond"
    return [ligne["name"] for ligne in r.get_json()["rows"]]


@pytest.mark.xfail(strict=True, raises=AssertionError,
                   reason="B53 la recherche ne trouve pas « Épicerie » quand on tape « épicerie » ou « epicerie »")
@pytest.mark.parametrize("saisie, attendu", [
    ("épicerie", "Épicerie du Marché"), ("epicerie", "Épicerie du Marché"), ("café de l'eglise", "Café de l'Église")])
def test_b53_recherche_et_accents(client, commerce, saisie, attendu):
    commerce(name="Épicerie du Marché")
    commerce(name="Café de l'Église")
    assert noms(client, q=attendu) == [attendu], "précondition : le nom exact est trouvé"
    trouves = noms(client, q=saisie)
    assert trouves == [attendu], f"B53 : chercher « {saisie} » donne {trouves}"


@pytest.mark.xfail(strict=True, raises=AssertionError,
                   reason="B151 le tri par nom place les noms accentués après Z")
def test_b151_tri_par_nom_et_accents(client, commerce):
    for nom in ("Zorba", "Épicerie du Marché", "abc Pressing"):
        commerce(name=nom)
    ordre = noms(client, sort="name", dir="asc")
    assert len(ordre) == 3, "précondition : les 3 commerces sont listés"
    assert ordre == ["abc Pressing", "Épicerie du Marché", "Zorba"], f"B151 : ordre obtenu {ordre}"


@pytest.mark.xfail(strict=True, raises=AssertionError,
                   reason="B152 les caractères % et _ tapés dans la recherche servent de jokers")
def test_b152_pourcent_et_souligne(client, commerce):
    commerce(name="Boulangerie 100% bio")
    commerce(name="Les 1001 Fleurs")
    trouves = noms(client, q="100%")
    assert "Boulangerie 100% bio" in trouves, "précondition : le commerce cherché est trouvé"
    assert trouves == ["Boulangerie 100% bio"], f"B152 : chercher « 100% » donne {trouves}"


def test_filtres_sans_injection_sql(client, db, commerce):
    commerce()
    hostile = "x') OR 1=1; DROP TABLE businesses --"
    for cle in ("q", "states", "cats", "groups", "statuses", "potentials", "zones", "ids"):
        assert noms(client, **{cle: hostile}) == [], cle
    for cle in ("sort", "dir", "smin", "smax", "pmin"):
        assert noms(client, **{cle: hostile}) == ["Commerce 1"], cle
    assert db.count() == 1


def test_filtres_par_defaut_et_valeur_vide(db, commerce):
    commerce(name="visible")
    commerce(name="enseigne", is_chain=1)
    commerce(name="dnc", osm_id="node/8")
    commerce(name="disparu", osm_id="node/9", category_group="sante")
    db.save_notion_manual({"node/8": {"Statut": "Ne pas contacter"}})
    db.mark_gone("Testville", ["sante"], set())

    def liste(**p):
        return sorted(r["name"] for r in db.query(p)["rows"])

    assert liste() == ["visible"]
    assert liste(**TOUT, show_gone="1") == ["disparu", "dnc", "enseigne", "visible"]
    assert liste(statuses="(vide)") == ["visible"]
    assert liste(statuses="Ne pas contacter", hide_dnc="0") == ["dnc"]
    assert liste(states="Non analysé|Cassé") == ["visible"]
    assert db.query({})["states"] == {"Non analysé": 1}
