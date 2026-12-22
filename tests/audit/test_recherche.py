"""Recherche des commerces : géocodage, requêtes Overpass, catégories, assistant.

Nominatim et Overpass sont simulés. Le faux Overpass lit vraiment la requête reçue (zone, rayon,
filtres) et répond avec les éléments correspondants : les tests ne dépendent pas de l'ordre des lignes.
"""

from __future__ import annotations

import json
import re
from types import SimpleNamespace

import pytest
import responses

NOMINATIM = "https://nominatim.openstreetmap.org/search"
RAYON_TERRE_DEG = 111_320  # mètres par degré de latitude


def correspond(filtre: str, tags: dict) -> bool:
    """Le filtre Overpass `["cle"]["cle"~"regex"]…` accepte-t-il ces tags ?"""
    for cle, op, valeur in re.findall(r'\["([^"]+)"(?:(=|!=|!~|~)"([^"]*)")?\]', filtre):
        v = tags.get(cle)
        accepte = {
            "": v is not None,
            "=": v == valeur,
            "!=": v != valeur,
            "~": v is not None and re.search(valeur, v) is not None,
            "!~": v is None or re.search(valeur, v) is None,
        }[op]
        if not accepte:
            return False
    return True


class FauxOSM:
    """Nominatim et Overpass en mémoire."""

    def __init__(self):
        self.lieux: dict[str, object] = {}  # texte cherché -> liste de résultats Nominatim (ou corps brut)
        self.elements: list[dict] = []  # éléments OSM ; `aires` = identifiants de zone qui les contiennent
        self.requetes: list[tuple[str, str]] = []  # (serveur, requête) reçues par Overpass
        self.panne = None  # fonction(serveur, éléments) -> (statut, entêtes, corps) ou None

    def nominatim(self, requete):
        corps = self.lieux.get(requete.params["q"], [])
        return 200, {}, corps if isinstance(corps, str) else json.dumps(corps)

    def overpass(self, requete):
        from urllib.parse import parse_qs

        texte = parse_qs(requete.body)["data"][0]
        serveur = requete.url.split("/")[2]
        self.requetes.append((serveur, texte))
        aire = re.search(r"area\((\d+)\)->", texte)
        trouves = {}
        for filtre, portee in re.findall(r"nwr((?:\[[^\n]*?\])+)\(([^)]*)\);", texte):
            for el in self.elements:
                if portee.startswith("around:"):
                    rayon, lat, lon = map(float, portee[7:].split(","))
                    dedans = abs(el["lat"] - lat) * RAYON_TERRE_DEG <= rayon and abs(el["lon"] - lon) < 0.001
                else:
                    dedans = int(aire.group(1)) in el.get("aires", ())
                if dedans and correspond(filtre, el["tags"]):
                    trouves[el["id"]] = {k: v for k, v in el.items() if k != "aires"}
        elements = list(trouves.values())
        if self.panne and (reponse := self.panne(serveur, elements)):
            return reponse
        if "out count" in texte:
            elements = [{"type": "count", "id": 0, "tags": {"total": str(len(elements))}}]
        return 200, {}, json.dumps({"elements": elements})


@pytest.fixture
def monde(cfg, monkeypatch):
    """Faux Nominatim + Overpass, horloge simulée et cache mémoire vide."""
    from prospection import assistant, osm

    horloge = SimpleNamespace(t=1000.0, attentes=[])

    def dormir(s):
        horloge.t += s
        horloge.attentes.append(s)

    monkeypatch.setattr(osm, "time", SimpleNamespace(monotonic=lambda: horloge.t, sleep=dormir))
    assistant._cache.clear()
    faux = FauxOSM()
    faux.horloge = horloge
    with responses.RequestsMock(assert_all_requests_are_fired=False) as r:
        r.add_callback(responses.GET, NOMINATIM, faux.nominatim)
        for url in osm.overpass_servers():
            r.add_callback(responses.POST, url, faux.overpass)
            r.add(responses.GET, url.rsplit("/", 1)[0] + "/status", body="2 slots available now.\n")
        faux.reseau = r
        yield faux
    assistant._cache.clear()


def lieu(nom, type_="relation", id_=1, categorie="boundary", rang=16, importance=0.5, lat=45.4, lon=4.4, cote=0.05, **plus):
    return {
        "osm_type": type_,
        "osm_id": id_,
        "category": categorie,
        "type": "administrative",
        "addresstype": "city",
        "place_rank": rang,
        "importance": importance,
        "display_name": nom,
        "lat": str(lat),
        "lon": str(lon),
        "boundingbox": [str(lat - cote), str(lat + cote), str(lon - cote), str(lon + cote)],
    } | plus


def element(id_, nom, lat=45.4, lon=4.4, aires=(3600000001,), **tags):
    return {"type": "node", "id": id_, "lat": lat, "lon": lon, "aires": aires, "tags": {"name": nom} | tags}


def parametres(zone, **plus):
    """Mêmes champs que ceux construits par la route /api/assist/*."""
    base = {
        "zone": zone, "scope": "zone", "radius_m": 1000, "groups": [], "types": [], "require_phone": False,
        "exclude_chains": True, "only_no_site": False, "max_results": 0, "auto_notion": False, "fresh": False,
    }  # fmt: skip
    return base | plus


def apercu(db, zone, **plus):
    from prospection.jobs import Job, JobManager

    job = Job("preview")
    JobManager(db).preview_job(job, parametres(zone, **plus))
    return job.result


def recherche(db, zone, **plus):
    from prospection.jobs import Job, JobManager

    job = Job("search")
    JobManager(db).assisted_search_job(job, parametres(zone, **plus))
    return job.result


def quinze_minutes_plus_tard():
    """Le téléchargement gardé en mémoire a expiré (ou l'app a été relancée)."""
    from prospection import assistant

    assistant._cache.clear()


def disparus(db):
    return sorted(b["name"] for b in db.all(include_gone=True) if b["gone"])


# --------------------------------------------------------------------------- géocodage


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B37 un code postal fait planter « Vérifier »")
def test_b37_code_postal(client, monde):
    # Nominatim n'a pas d'objet OSM pour un code postal : ni osm_type ni osm_id dans la réponse.
    resultat = lieu("42000, Saint-Étienne, Loire, France", categorie="place", type="postcode", addresstype="postcode", rang=21)
    del resultat["osm_type"], resultat["osm_id"]
    monde.lieux["42000"] = [resultat]
    r = client.post("/api/assist/locate", json={"zone": "42000"})
    assert r.status_code == 200, f"B37 : code postal refusé avec un statut {r.status_code}"
    assert r.get_json()["kind"] == "around", f"B37 : obtenu {r.get_json()!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B113 réponse illisible de Nominatim : erreur 500")
def test_b113_reponse_nominatim_illisible(client, monde):
    monde.lieux["Saint-Étienne"] = "<html>maintenance</html>"
    r = client.post("/api/assist/locate", json={"zone": "Saint-Étienne"})
    message = (r.get_json(silent=True) or {}).get("error")
    assert r.status_code < 500 and message, f"B113 : statut {r.status_code}, message {message!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B38 un bâtiment homonyme passe avant le quartier")
def test_b38_quartier_avant_batiment(db, monde):
    from prospection import osm

    monde.lieux["Bellevue, Saint-Étienne"] = [
        lieu("Bellevue, Saint-Étienne", "node", 10, "place", 20, 0.35, type="quarter", addresstype="quarter"),
        lieu("Hôpital Bellevue, Saint-Étienne", "relation", 11, "amenity", 30, 0.10, type="hospital", addresstype="amenity"),
        lieu("Rue de Bellevue, Saint-Étienne", "way", 12, "highway", 26, 0.05, type="residential", addresstype="road"),
    ]
    zone = osm.geocode("Bellevue, Saint-Étienne", db)
    assert zone["label"].startswith("Bellevue"), f"B38 : zone retenue {zone['label']!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B114 une adresse portée par un bâtiment devient une zone vide")
def test_b114_adresse_sur_un_batiment(db, monde):
    from prospection import osm

    monde.lieux["12 rue Jacquard, Saint-Étienne"] = [
        lieu("12, Rue Jacquard, Saint-Étienne", "way", 99, "place", 30, 0.01, cote=0.0001, type="house", addresstype="place")
    ]
    zone = osm.geocode("12 rue Jacquard, Saint-Étienne", db)
    assert zone["kind"] == "around", f"B114 : une adresse est traitée comme une zone fermée ({zone!r})"


def test_geocodage_ville_et_cache(db, monde):
    from prospection import osm

    monde.lieux["Saint-Étienne"] = [
        lieu("Saint-Étienne (gare)", "node", 5, "railway", 30, 0.9),
        lieu("Saint-Étienne, Loire", "relation", 7, "boundary", 16, 0.6),
    ]
    zone = osm.geocode("Saint-Étienne", db)
    assert (zone["kind"], zone["area_id"], zone["rank"]) == ("area", 3600000007, 16)
    assert osm.geocode("  SAINT-ÉTIENNE ", db) == zone
    appels = [c for c in monde.reseau.calls if c.request.url.startswith(NOMINATIM)]
    assert len(appels) == 1, "la deuxième demande doit venir du cache"


# --------------------------------------------------------------------------- Overpass


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B36 réponse partielle d'Overpass prise pour complète")
def test_b36_reponse_partielle(db, monde):
    monde.lieux["Testville"] = [lieu("Testville")]
    monde.elements = [element(i, f"Boulangerie {i}", shop="bakery") for i in (1, 2, 3)]
    assert recherche(db, "Testville", groups=["boutiques"])["found"] == 3

    def coupe(serveur, elements):  # le serveur principal manque de temps, les autres vont bien
        if serveur == "overpass-api.de":
            remarque = 'runtime error: Query timed out in "query" at line 3 after 151 seconds.'
            return 200, {}, json.dumps({"elements": elements[:1], "remark": remarque})

    monde.panne = coupe
    recherche(db, "Testville", groups=["boutiques"], fresh=True)
    assert disparus(db) == [], f"B36 : commerces marqués disparus après une réponse coupée : {disparus(db)}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B36 estimation coupée : zéro commerce, pas de confirmation")
def test_b36_comptage_partiel(monde):
    from prospection import osm

    monde.panne = lambda serveur, elements: (
        200, {}, json.dumps({"elements": [], "remark": "runtime error: Query run out of memory using about 2048 MB of RAM."})
    )  # fmt: skip
    try:
        total = osm.count_elements({"kind": "area", "area_id": 3600000001}, ["boutiques"], 700)
    except osm.SearchError:
        return
    raise AssertionError(f"B36 : une estimation en erreur est rendue comme un vrai total ({total})")


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B117 contact avec un caractère spécial : message d'erreur « 'r' »")
@pytest.mark.filterwarnings("ignore::pytest.PytestUnhandledThreadExceptionWarning")
def test_b117_contact_hors_latin1(cfg, serveur):
    from prospection import osm

    serveur.pages["*"] = '{"elements": []}'
    adresse = serveur.url + "/api/interpreter"
    cfg.ecrire(overpass_url=adresse, overpass_secours=[])
    assert osm.run_overpass("[out:json][timeout:30];out;") == [], "le serveur local doit répondre"
    cfg.ecrire(contact="Atelier Exemple – contact@exemple.test")
    try:
        osm.run_overpass("[out:json][timeout:30];out;")
    except KeyError as e:
        raise AssertionError(f"B117 : la recherche s'arrête avec le message {str(e)!r}") from e


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B118 aucun moyen de contact envoyé à Nominatim et Overpass")
def test_b118_contact_livre(cfg):
    import _app

    livre = _app.RACINE / "config.json"
    assert livre.exists(), "config.json livré introuvable"
    cfg.ecrire(contact=json.loads(livre.read_text("utf-8")).get("contact", ""))
    agent = cfg.module.user_agent()
    assert agent.startswith("ProspectionCommerces/"), "l'outil doit donner son nom"
    assert re.search(r"[\w.-]+@[\w.-]+|https?://", agent), f"B118 : User-Agent sans contact : {agent!r}"


def test_bascule_entre_serveurs(monde):
    from prospection import osm

    monde.elements = [element(1, "Boulangerie", shop="bakery")]
    monde.panne = lambda serveur, elements: (504, {}, "") if serveur == "overpass-api.de" else None
    zone = {"kind": "area", "area_id": 3600000001}
    messages = []
    trouves = osm.run_overpass(osm.build_query(zone, ["boutiques"]), on_status=messages.append)
    assert [e["id"] for e in trouves] == [1]
    assert [s for s, _ in monde.requetes] == ["overpass-api.de", "overpass.private.coffee"]
    assert messages == [
        "Interrogation du serveur OpenStreetMap overpass-api.de…",
        "Serveur OSM indisponible, essai avec overpass.private.coffee…",
    ]


def test_deux_tours_puis_erreur_claire(monde):
    from prospection import osm

    monde.panne = lambda serveur, elements: (503, {}, "")
    with pytest.raises(osm.SearchError) as e:
        osm.run_overpass("[out:json][timeout:30];out;")
    assert len(monde.requetes) == 6
    assert str(e.value) == (
        "Les serveurs OpenStreetMap ne répondent pas pour le moment (overpass-api.de : erreur 503; "
        "overpass.private.coffee : erreur 503; overpass.kumi.systems : erreur 503). Réessayez dans quelques minutes."
    )


def test_limite_de_debit_attendue_puis_reessayee(monde):
    from prospection import osm

    refus = iter([True])
    monde.panne = lambda serveur, elements: (429, {}, "") if next(refus, False) else None
    monde.reseau.replace(
        responses.GET, "https://overpass-api.de/api/status", body="Slot available after: 2026-01-01T00:00:00Z, in 12 seconds.\n"
    )
    assert osm.run_overpass("[out:json][timeout:30];out;") == []
    assert [s for s, _ in monde.requetes] == ["overpass-api.de"] * 2, "même serveur après une attente courte"
    assert sum(monde.horloge.attentes) == 12


def test_texte_utilisateur_absent_de_la_requete(db, monde):
    """Le nom de la zone et les types inconnus ne peuvent pas modifier la requête Overpass."""
    piege = 'Testville"];node(1);out;["x'
    monde.lieux[piege] = [lieu("Testville")]
    apercu(db, piege, types=['shop=x"];node(1);out;["y'], groups=["boutiques"])
    (_, requete), = monde.requetes
    assert "node(1)" not in requete
    assert requete.count("nwr[") == 1


# --------------------------------------------------------------------------- élément OSM -> commerce


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B115 pseudo Instagram ou Facebook avec un point pris pour un site")
def test_b115_pseudo_avec_un_point():
    from prospection import osm

    b = osm.element_to_business(element(1, "Le Petit Café", amenity="cafe", **{"contact:instagram": "@le.petit.cafe"}))
    assert b["social"].rstrip("/") == "https://www.instagram.com/le.petit.cafe", f"B115 : lien obtenu {b['social']!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B116 vrai site perdu quand une page Facebook est indiquée avant")
@pytest.mark.parametrize(
    "tags",
    [
        {"website": "https://www.facebook.com/dupont", "contact:website": "https://boulangerie-dupont.example"},
        {"website": "https://www.facebook.com/dupont;https://boulangerie-dupont.example"},
    ],
    ids=["deux-cles", "point-virgule"],
)
def test_b116_site_apres_facebook(tags):
    from prospection import osm

    b = osm.element_to_business(element(1, "Boulangerie Dupont", shop="bakery", **tags))
    assert b["social"] == "https://www.facebook.com/dupont", "la page Facebook doit être gardée"
    assert b["website"] == "https://boulangerie-dupont.example", f"B116 : site obtenu {b['website']!r}"


# --------------------------------------------------------------------------- catégories


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B119 catégorie sans rapport avec le type du commerce")
@pytest.mark.parametrize(
    "tags",
    [
        {"amenity": "theatre", "tourism": "attraction"},
        {"amenity": "arts_centre", "tourism": "gallery"},
        {"shop": "bakery", "amenity": "cafe"},
        {"shop": "bakery", "craft": "bakery"},
        {"amenity": "cinema", "office": "association"},
    ],
    ids=lambda t: "+".join(t.values()),
)
def test_b119_categorie_du_type(tags):
    from prospection import categories

    groupe, libelle, tag = categories.classify(tags)
    cle, valeur = tag.split("=", 1)
    attendu = categories.classify({cle: valeur})[0]
    assert groupe == attendu, f"B119 : « {libelle} » ({tag}) rangé dans {groupe!r} au lieu de {attendu!r}"


def test_chaque_type_est_trouve_par_sa_categorie():
    from prospection import categories

    for tag in categories.LABELS:
        cle, valeur = tag.split("=", 1)
        groupe = categories.classify({cle: valeur})[0]
        trouve = [g for g, d in categories.GROUPS.items() if any(correspond(f, {cle: valeur}) for f in d["filters"])]
        assert trouve == [groupe], tag


# --------------------------------------------------------------------------- assistant


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B39 un aperçu non lancé rend la zone vide pendant 30 jours")
def test_b39_apercu_puis_rayon_reduit(db, monde):
    monde.lieux["Place Jacquard"] = [lieu("Place Jacquard", "way", 3, "highway", 26)]
    monde.elements = [element(i, f"Boulangerie {i}", lat=45.4 + i / 10_000, shop="bakery") for i in range(1, 6)]
    assert apercu(db, "Place Jacquard", scope="radius", radius_m=1000, groups=["boutiques"])["found"] == 5
    r = apercu(db, "Place Jacquard", scope="radius", radius_m=500, groups=["boutiques"])
    assert r["found"] == 5, f"B39 : {r['found']} commerce trouvé en réduisant le rayon (source {r['source']!r})"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B39 les commerces écartés par les critères sont perdus")
def test_b39_recherche_limitee_puis_complete(db, monde):
    monde.lieux["Testville"] = [lieu("Testville")]
    monde.elements = [element(i, f"Boulangerie {i}", shop="bakery") for i in range(1, 6)]
    assert recherche(db, "Testville", groups=["boutiques"], max_results=2)["found"] == 2
    quinze_minutes_plus_tard()
    r = apercu(db, "Testville", groups=["boutiques"])
    assert r["found"] == 5, f"B39 : {r['found']} commerces sur 5 (source {r['source']!r})"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B40 ville voisine crue déjà téléchargée")
def test_b40_ville_voisine(db, monde):
    # Le rectangle qui entoure Grandville contient Petitville, mais ce sont deux communes distinctes.
    monde.lieux["Grandville"] = [lieu("Grandville", id_=1, cote=0.08)]
    monde.lieux["Petitville"] = [lieu("Petitville", id_=2, lat=45.45, lon=4.45, cote=0.01)]
    monde.elements = [
        element(1, "Boulangerie de Grandville", shop="bakery", aires=(3600000001,)),
        element(2, "Boulangerie de Petitville", lat=45.45, lon=4.45, shop="bakery", aires=(3600000002,)),
    ]
    assert recherche(db, "Grandville", groups=["boutiques"])["found"] == 1
    r = apercu(db, "Petitville", groups=["boutiques"])
    assert r["found"] == 1, f"B40 : {r['found']} commerce à Petitville (source {r['source']!r})"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B41 commerces de la ville voisine rattachés puis « disparus »")
def test_b41_voisins_disparus(db, monde):
    monde.lieux["Petitville"] = [lieu("Petitville", id_=2, lat=45.45, lon=4.45, cote=0.01)]
    monde.lieux["Grandville"] = [lieu("Grandville", id_=1, cote=0.08)]
    monde.elements = [
        element(1, "Boulangerie de Grandville", shop="bakery", aires=(3600000001,)),
        element(2, "Boulangerie de Petitville", lat=45.45, lon=4.45, shop="bakery", aires=(3600000002,)),
    ]
    assert recherche(db, "Petitville", groups=["boutiques"])["found"] == 1
    assert recherche(db, "Grandville", groups=["boutiques"])["found"] == 1
    quinze_minutes_plus_tard()
    recherche(db, "Grandville", groups=["boutiques"])  # reprise depuis la base
    recherche(db, "Grandville", groups=["boutiques"], fresh=True)  # puis « Actualiser depuis OpenStreetMap »
    assert disparus(db) == [], f"B41 : toujours dans OSM mais marqués disparus : {disparus(db)}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B42 catégorie entière ignorée dès qu'un type est coché")
def test_b42_type_et_categorie(db, monde):
    monde.lieux["Testville"] = [lieu("Testville")]
    monde.elements = [element(1, "Boulangerie", shop="bakery"), element(2, "Chez Paul", amenity="restaurant")]
    r = apercu(db, "Testville", types=["shop=bakery"], groups=["restaurants"])
    assert r["found"] == 2, f"B42 : {r['found']} commerce au lieu de 2 (type + catégorie entière)"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B34 chercher une catégorie fait disparaître une autre")
def test_b34_autre_categorie_disparue(db, monde):
    monde.lieux["Testville"] = [lieu("Testville")]
    monde.elements = [
        element(1, "Chez Paul", amenity="restaurant"),
        element(2, "Chez Marie", amenity="restaurant"),
        element(3, "Hôtel-restaurant du Parc", tourism="hotel", amenity="restaurant"),
    ]
    assert recherche(db, "Testville", groups=["restaurants"])["found"] == 3
    recherche(db, "Testville", groups=["hebergement"])
    assert disparus(db) == [], f"B34 : restaurants marqués disparus en cherchant les hôtels : {disparus(db)}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B120 la même recherche ne redonne pas le même commerce")
def test_b120_meme_recherche_deux_fois(db, monde):
    monde.lieux["Testville"] = [lieu("Testville")]
    monde.elements = [element(1, "Le Fournil Café", shop="bakery", amenity="cafe")]
    assert recherche(db, "Testville", types=["amenity=cafe"])["found"] == 1
    quinze_minutes_plus_tard()
    r = apercu(db, "Testville", types=["amenity=cafe"])
    assert r["found"] == 1, f"B120 : {r['found']} commerce la deuxième fois (source {r['source']!r})"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B150 zone d'une ancienne recherche partielle déclarée complète")
def test_b150_ancienne_recherche_partielle(cfg, db, monde):
    from prospection.db import Database
    from prospection.jobs import Job, JobManager

    monde.lieux["Testville"] = [lieu("Testville")]
    monde.elements = [element(1, "Chez Paul", amenity="restaurant"), element(2, "Boulangerie", shop="bakery")]
    JobManager(db).search_job(Job("search"), "Testville", ["restaurants"])
    assert [b["name"] for b in db.all()] == ["Chez Paul"], "la première recherche ne porte que sur les restaurants"
    relance = Database(cfg.module.DB_PATH)  # l'app est relancée
    r = apercu(relance, "Testville", groups=["boutiques"])
    assert r["found"] == 1, f"B150 : {r['found']} boutique (source {r['source']!r})"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B121 rayon_quartier_m ignoré par le contrôle de couverture")
def test_b121_rayon_configure(cfg, db, monde):
    cfg.ecrire(rayon_quartier_m=2000)
    monde.lieux["Jacquard"] = [lieu("Jacquard", "node", 4, "place", 20, type="quarter")]
    monde.elements = [element(1, "Proche", shop="bakery"), element(2, "À 1500 m", lat=45.4 + 1500 / RAYON_TERRE_DEG, shop="bakery")]
    assert recherche(db, "Jacquard", scope="radius", radius_m=1000, groups=["boutiques"])["found"] == 1
    r = apercu(db, "Jacquard", scope="zone", groups=["boutiques"])
    assert r["found"] == 2, f"B121 : {r['found']} commerce dans 2000 m (source {r['source']!r})"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B122 l'aperçu compte des sites déjà analysés")
def test_b122_sites_a_analyser(db, monde, monkeypatch):
    from prospection import analyzer

    visites = []

    def analyse(url, *a, **k):
        visites.append(url)
        return SimpleNamespace(state=analyzer.STATE_OK, score=90, problems=[], final_url=url)

    monkeypatch.setattr(analyzer, "analyze", analyse)
    monde.lieux["Testville"] = [lieu("Testville")]
    monde.elements = [element(1, "Boulangerie", shop="bakery", website="https://boulangerie.example")]
    assert recherche(db, "Testville", groups=["boutiques"])["analysed"] == 1
    annonce = apercu(db, "Testville", groups=["boutiques"])["to_analyze"]
    fait = recherche(db, "Testville", groups=["boutiques"])["analysed"]
    assert len(visites) == 1, "un site analysé il y a moins de 7 jours n'est pas revisité"
    assert annonce == fait, f"B122 : {annonce} site annoncé, {fait} analysé"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B123 types accentués classés après la lettre Z")
def test_b123_ordre_alphabetique():
    import unicodedata

    from prospection import assistant

    def cle(texte):
        return "".join(c for c in unicodedata.normalize("NFD", texte.lower()) if not unicodedata.combining(c))

    for groupe in assistant.type_options():
        libelles = [t["label"] for t in groupe["types"]]
        assert libelles == sorted(libelles, key=cle), f"B123 : ordre dans « {groupe['label']} » : {libelles[-3:]} à la fin"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B43 zone proposée pour le suivi hebdomadaire introuvable")
def test_b43_zone_suivie_avec_rayon(client, db, monde, monkeypatch):
    from prospection import maintenance, osm
    from prospection.jobs import Job, JobManager

    monkeypatch.setattr(maintenance, "schedule_status", dict)
    monde.lieux["Place Jacquard"] = [lieu("Place Jacquard", "way", 3, "highway", 26)]
    monde.elements = [element(1, "Boulangerie", shop="bakery")]
    recherche(db, "Place Jacquard", scope="radius", radius_m=500, groups=["boutiques"])
    proposees = client.get("/api/weekly").get_json()["known_zones"]
    assert len(proposees) == 1, "la zone cherchée doit être proposée"
    try:
        JobManager(db).search_job(Job("search"), proposees[0], ["boutiques"], confirmed=True)
    except osm.SearchError as e:
        raise AssertionError(f"B43 : la mise à jour hebdomadaire échoue : {e}") from e


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B143 une ville tapée sans majuscule crée une deuxième zone")
def test_b143_casse_de_la_zone(db, monde):
    monde.lieux["Testville"] = monde.lieux["testville"] = [lieu("Testville")]
    monde.elements = [element(1, "Boulangerie", shop="bakery")]
    recherche(db, "Testville", groups=["boutiques"])
    recherche(db, "testville", groups=["boutiques"])
    zones = [z[0] for z in db.facets()["zones"]]
    assert len(zones) == 1, f"B143 : la même ville apparaît {len(zones)} fois dans les filtres : {zones}"


def test_criteres_et_maximum():
    from prospection import assistant

    lignes = [
        {"name": "loin", "lat": 45.5, "lon": 4.4},
        {"name": "sans position"},
        {"name": "près", "lat": 45.401, "lon": 4.4},
        {"name": "enseigne", "lat": 45.4, "lon": 4.4, "is_chain": 1},
    ]
    gardes, retires = assistant.apply_criteria(lignes, {"max_results": 2}, (45.4, 4.4))
    assert [b["name"] for b in gardes] == ["près", "loin"]
    assert retires == {"enseignes": 1, "sans_telephone": 0, "ont_un_site": 0, "au_dela_du_maximum": 1}


def test_overpass_en_panne_utilise_la_base(db, monde):
    from prospection import osm

    monde.lieux["Testville"] = [lieu("Testville")]
    monde.elements = [element(1, "Boulangerie", shop="bakery")]
    recherche(db, "Testville", groups=["boutiques"])
    monde.panne = lambda serveur, elements: (503, {}, "")
    assert apercu(db, "Testville", groups=["boutiques"], fresh=True)["source"] == "locale"
    with pytest.raises(osm.SearchError, match="Aucun commerce correspondant n'est déjà dans la base locale"):
        apercu(db, "Testville", groups=["sante"], fresh=True)
    assert disparus(db) == []
