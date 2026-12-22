"""Cas de référence de la recherche : requêtes Overpass, zones, catégories, conversion en commerce.

`generer(dest)` écrit `dest/overpass.json` avec les vraies fonctions de l'app (déjà importable).
Quand la sortie Python est un bug, le cas garde la sortie Python et ajoute `bug` (identifiant) et
`attendu_rust` (sortie complète attendue de la version Rust).
"""

from __future__ import annotations

import json
from pathlib import Path
from unittest import mock

AIRE = {"kind": "area", "area_id": 3600117761}
RAYON = {"kind": "around", "lat": 45.4401, "lon": 4.38725, "radius_m": 500}


def _requetes_categorie(groupes: list[str]) -> dict:
    """Les six requêtes possibles pour des catégories entières (recherche complète, assistant, comptage)."""
    from prospection import assistant, osm

    comptages = []
    with mock.patch.object(osm, "run_overpass", lambda q, *a, **k: comptages.append(q) or []):
        osm.count_elements(AIRE, groupes, 700)
        osm.count_elements(RAYON, groupes, RAYON["radius_m"])
    filtres = assistant.filters_for([], groupes)
    return {
        "complete_aire": osm.build_query(AIRE, groupes, 700),
        "complete_rayon": osm.build_query(RAYON, groupes, RAYON["radius_m"]),
        "comptage_aire": comptages[0],
        "comptage_rayon": comptages[1],
        "assistant_aire": assistant.build_query(AIRE, filtres),
        "assistant_rayon": assistant.build_query(RAYON, filtres),
    }


def _requetes_assistant(filtres: list[str]) -> dict:
    from prospection import assistant

    return {
        "assistant_aire": assistant.build_query(AIRE, filtres),
        "assistant_rayon": assistant.build_query(RAYON, filtres),
    }


def _categories() -> dict:
    from prospection.categories import GROUPS

    return {
        cle: {"libelle": g["label"], "icone": g["icon"], "filtres": list(g["filters"]), "requetes": _requetes_categorie([cle])}
        for cle, g in GROUPS.items()
    }


def _types() -> dict:
    from prospection import assistant
    from prospection.categories import LABELS, classify

    sortie = {}
    for tag, libelle in LABELS.items():
        cle, valeur = tag.split("=", 1)
        sortie[tag] = {
            "libelle": libelle,
            "categorie": classify({cle: valeur})[0],
            "requetes": _requetes_assistant(assistant.filters_for([tag], [])),
        }
    return sortie


def _selections() -> list[dict]:
    """Plusieurs catégories, plusieurs types, mélange des deux, types inconnus."""
    from prospection import assistant
    from prospection.categories import GROUPS

    cas = [
        ("plusieurs catégories", [], ["boutiques", "restaurants", "sante"]),
        ("plusieurs types", ["shop=bakery", "amenity=cafe", "craft=plumber"], []),
        ("types inconnus ou hostiles ignorés", ["shop=bakery", "shop", "shop=inconnu", 'shop=x"];node(1);out;["y'], []),
        ("types et catégorie entière", ["shop=bakery"], ["restaurants"]),
    ]
    sortie = []
    for nom, types, groupes in cas:
        entree = {"cas": nom, "types": types, "categories": groupes}
        entree["requetes"] = _requetes_assistant(assistant.filters_for(types, groupes))
        if types and groupes:
            union = assistant.filters_for(types, []) + [f for g in groupes for f in GROUPS[g]["filters"]]
            entree |= {"bug": "B42", "attendu_rust": _requetes_assistant(union)}
        sortie.append(entree)
    return sortie


def _classement() -> list[dict]:
    """Objets qui portent plusieurs tags, ou un tag sans libellé."""
    from prospection.categories import classify

    cas = [  # (tags, catégorie attendue si la catégorie Python est fausse)
        ({"shop": "bakery"}, None),
        ({"shop": "yes"}, None),
        ({"shop": "bakery;pastry"}, None),
        ({"craft": "basket_maker"}, None),
        ({"healthcare": "yes", "amenity": "pharmacy"}, None),
        ({"shop": "optician", "healthcare": "optometrist"}, None),
        ({"tourism": "hotel", "amenity": "restaurant"}, None),
        ({"shop": "hairdresser", "craft": "hairdresser"}, None),
        ({"amenity": "car_wash", "shop": "car"}, None),
        ({}, None),
        ({"shop": "bakery", "amenity": "cafe"}, "boutiques"),
        ({"shop": "bakery", "craft": "bakery"}, "boutiques"),
        ({"amenity": "theatre", "tourism": "attraction"}, "loisirs"),
        ({"amenity": "arts_centre", "tourism": "gallery"}, "loisirs"),
        ({"amenity": "cinema", "office": "association"}, "loisirs"),
        ({"leisure": "sports_centre", "healthcare": "physiotherapist"}, "loisirs"),
    ]
    sortie = []
    for tags, corrige in cas:
        groupe, libelle, tag = classify(tags)
        entree = {"tags": tags, "resultat": {"category_group": groupe, "category": libelle, "osm_tag": tag}}
        if corrige:
            entree |= {"bug": "B119", "attendu_rust": entree["resultat"] | {"category_group": corrige}}
        sortie.append(entree)
    return sortie


def _elements() -> list[dict]:
    from prospection.osm import element_to_business

    def noeud(**tags):
        return {"type": "node", "id": 101, "lat": 45.4401, "lon": 4.3872, "tags": {"name": "Commerce"} | tags}

    adresse = {"addr:housenumber": "12", "addr:street": "Rue Jacquard", "addr:postcode": "42000", "addr:city": "Saint-Étienne"}
    fb = "https://www.facebook.com/dupont"
    site = "https://boulangerie-dupont.example"
    cas = [  # (nom, élément, bug, champs corrigés)
        ("complet", noeud(shop="bakery", phone="+33 4 77 00 00 00", email="contact@exemple.test", website=site,
                          opening_hours="Mo-Fr 07:00-19:00; Sa 07:00-13:00", **adresse), None, None),
        ("sans nom", {"type": "node", "id": 102, "lat": 45.4, "lon": 4.4, "tags": {"shop": "bakery"}}, None, None),
        ("nom fait d'espaces", noeud(name="   ", shop="bakery"), None, None),
        ("sans tags", {"type": "node", "id": 103, "lat": 45.4, "lon": 4.4}, None, None),
        ("way avec center", {"type": "way", "id": 201, "center": {"lat": 45.41, "lon": 4.41},
                             "tags": {"name": " Garage du Pont ", "shop": "car_repair"}}, None, None),
        ("relation avec center", {"type": "relation", "id": 301, "center": {"lat": 45.42, "lon": 4.42},
                                  "tags": {"name": "Hôtel du Parc", "tourism": "hotel"}}, None, None),
        ("way sans center", {"type": "way", "id": 202, "tags": {"name": "Sans position", "shop": "books"}}, None, None),
        ("plusieurs valeurs", noeud(shop="florist", website="fleurs.example ; https://autre.example",
                                    phone="04 77 00 00 01;06 00 00 00 01", email="a@exemple.test; b@exemple.test"), None, None),
        ("clés contact:*", noeud(shop="clothes", **{"contact:website": "https://mode.example", "contact:mobile": "06 00 00 00 02",
                                                    "contact:email": "mode@exemple.test"}), None, None),
        ("clé url et lieu-dit", noeud(craft="winery", url="domaine.example", **{"addr:place": "Le Bourg", "addr:city": "Chavanay"}),
         None, None),
        ("Facebook en website", noeud(amenity="restaurant", website="facebook.com/chezpaul"), None, None),
        ("site et Facebook", noeud(amenity="bar", website="https://bar.example", **{"contact:facebook": "lebar"}), None, None),
        ("pseudo Instagram simple", noeud(shop="beauty", **{"contact:instagram": "@institut_belle"}), None, None),
        ("Facebook avant Instagram", noeud(shop="beauty", instagram="belle", facebook="https://facebook.com/belle"), None, None),
        ("enseigne", noeud(shop="convenience", brand="Vival", **{"brand:wikidata": "Q7937525"}), None, None),
        ("marque sans wikidata", noeud(shop="convenience", brand="Vival"), None, None),
        ("exploitant avec wikidata", noeud(amenity="theatre", **{"operator:wikidata": "Q42716"}), None, None),
        ("pseudo Instagram avec un point", noeud(amenity="cafe", **{"contact:instagram": "@le.petit.cafe"}),
         "B115", {"social": "https://www.instagram.com/le.petit.cafe"}),
        ("pseudo Facebook avec un point", noeud(shop="bakery", **{"contact:facebook": "boulangerie.dupont.42"}),
         "B115", {"social": "https://www.facebook.com/boulangerie.dupont.42"}),
        ("Facebook puis vrai site", noeud(shop="bakery", website=fb, **{"contact:website": site}), "B116", {"website": site}),
        ("Facebook et site dans la même clé", noeud(shop="bakery", website=f"{fb};{site}"), "B116", {"website": site}),
        ("boulangerie-café", noeud(shop="bakery", amenity="cafe"), "B119", {"category_group": "boutiques"}),
    ]  # fmt: skip
    sortie = []
    for nom, el, bug, corrige in cas:
        entree = {"cas": nom, "element": el, "commerce": element_to_business(el)}
        if bug:
            entree |= {"bug": bug, "attendu_rust": entree["commerce"] | corrige}
        sortie.append(entree)
    return sortie


def _geocodage() -> list[dict]:
    """Réponse Nominatim -> zone retenue, et ce que l'assistant en dit (`level`)."""
    from prospection import assistant, osm

    def res(nom, type_osm, id_, categorie, genre, rang, importance):
        return {
            "osm_type": type_osm, "osm_id": id_, "category": categorie, "type": genre, "addresstype": genre,
            "place_rank": rang, "importance": importance, "display_name": nom, "lat": "45.44", "lon": "4.39",
            "boundingbox": ["45.42", "45.46", "4.37", "4.41"],
        }  # fmt: skip

    commune = res("Saint-Étienne, Loire", "relation", 117761, "boundary", "administrative", 16, 0.6)
    quartier = res("Bellevue, Saint-Étienne", "node", 10, "place", "quarter", 20, 0.35)
    hopital = res("Hôpital Bellevue, Saint-Étienne", "relation", 11, "amenity", "hospital", 30, 0.1)
    maison = res("12, Rue Jacquard, Saint-Étienne", "way", 99, "place", "house", 30, 0.01)
    code_postal = res("42000, Saint-Étienne", None, None, "place", "postcode", 21, 0.1)
    del code_postal["osm_type"], code_postal["osm_id"]
    autour = {"kind": "around", "level": "petit"}
    cas = [
        ("commune", [res("Gare", "node", 5, "railway", "station", 30, 0.9), commune], None, None),
        ("département", [res("Loire", "relation", 7420, "boundary", "administrative", 12, 0.7)], None, None),
        ("quartier délimité", [res("Jacquard", "way", 77, "place", "neighbourhood", 22, 0.3)], None, None),
        ("quartier réduit à un point", [quartier], None, None),
        ("rue", [res("Rue Jacquard", "way", 78, "highway", "residential", 26, 0.05)], None, None),
        ("aucun résultat", [], None, None),
        ("code postal sans objet OSM", [code_postal], "B37",
         autour | {"label": "42000, Saint-Étienne", "lat": 45.44, "lon": 4.39, "rank": 21, "type": "postcode"}),
        ("quartier et hôpital homonyme", [quartier, hopital], "B38",
         autour | {"label": "Bellevue, Saint-Étienne", "lat": 45.44, "lon": 4.39, "rank": 20, "type": "quarter"}),
        ("adresse portée par un bâtiment", [maison], "B114",
         autour | {"label": "12, Rue Jacquard, Saint-Étienne", "lat": 45.44, "lon": 4.39, "rank": 30, "type": "house"}),
    ]  # fmt: skip
    sortie = []
    for nom, resultats, bug, attendu in cas:
        base = mock.Mock(geocode_get=lambda cle: None)
        reponse = mock.Mock(status_code=200, json=lambda r=resultats: r)
        with mock.patch.object(osm.requests, "get", return_value=reponse), mock.patch.object(osm.time, "sleep"):
            try:
                zone = assistant.describe_area(osm.geocode("la zone", base, "fr"))
            except osm.SearchError as e:
                zone = {"erreur": str(e)}
            except TypeError as e:
                zone = {"exception": type(e).__name__}
        entree = {"cas": nom, "nominatim": resultats, "zone": zone}
        if bug:
            boite = [float(x) for x in resultats[0]["boundingbox"]]
            entree |= {"bug": bug, "attendu_rust": attendu | {"bbox": boite}}
        sortie.append(entree)
    return sortie


def generer(dest: Path) -> None:
    contenu = {
        "zones": {"aire": AIRE, "rayon": RAYON},
        "categories": _categories(),
        "types": _types(),
        "selections": _selections(),
        "classement": _classement(),
        "elements": _elements(),
        "geocodage": _geocodage(),
    }
    texte = json.dumps(contenu, ensure_ascii=False, indent=2) + "\n"
    Path(dest, "overpass.json").write_text(texte, encoding="utf-8", newline="\n")
