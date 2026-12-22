"""Cas de référence de la priorité et du potentiel, produits par le code Python actuel.

`generer(dest)` écrit `dest/priorite.json` :
- `priorites` : fiche du commerce -> (priorité, raison), par `priority.compute` ;
- `raisons_courtes` : phrase de problème -> libellé court, par `priority._short` ;
- `potentiel` : saisie manuelle Fort / Moyen / Faible (jamais calculée) : propriétés Notion et ordre de tri.

Quand la sortie Python est un bug, le cas garde la sortie Python dans `attendu` et porte en plus
`bug` (identifiant) et `attendu_rust` (résultat voulu).
"""

from __future__ import annotations

import json
import sqlite3
from pathlib import Path

CASSE = "Cassé"
FAIBLE = "Faible"
CORRECT = "Correct"
NON_TROUVE = "Site non trouvé (à vérifier)"
NON_VERIFIABLE = "Non vérifiable (à regarder)"

HTTPS = "Le site n'est pas sécurisé (pas de HTTPS) : Chrome affiche « Non sécurisé » à côté de l'adresse."
MOBILE = (
    "Le site n'est pas adapté aux téléphones : il s'affiche en tout petit sur mobile, alors que la majorité des "
    "clients cherchent sur leur téléphone."
)
COPYRIGHT = "Le bas de page indique « © 2015 » : le site semble ne plus être mis à jour depuis 11 ans."
ADRESSE_GRATUITE = (
    "Le site est sur une adresse gratuite Wix (martin.wixsite.com) au lieu d'un nom de domaine à son nom : moins "
    "professionnel et moins bien référencé."
)
PRESQUE_VIDE = (
    "La page d'accueil ne contient presque pas de texte : rien pour convaincre le client ni pour être trouvé sur Google."
)
MENTIONS = "Aucun lien vers les mentions légales : elles sont obligatoires en France pour tout site professionnel."
CARTE = "Ni carte ni réservation en ligne : c'est ce que les clients cherchent en premier pour un restaurant."
LIEN_MORT = "Le lien du site indiqué dans les annuaires (OpenStreetMap) mène à une page qui n'existe plus."
DOMAINE_EXPIRE = "L'adresse du site n'existe plus (nom de domaine introuvable) : il a probablement expiré."
ERREUR_404 = "Le site affiche une erreur (404, page introuvable) : les clients tombent sur une page cassée."
ADRESSE_INVALIDE = "L'adresse du site indiquée est invalide."
VERS_RESEAU_SOCIAL = "L'adresse indiquée renvoie vers un réseau social : nous n'avons pas trouvé de vrai site à son nom."

FICHE = {
    "website": "https://boulangerie.test/",
    "site_state": None,
    "score": None,
    "problems": [],
    "phone": "+33 4 00 00 00 00",
    "email": "",
    "social": "",
    "category_group": "boutiques",
    "is_chain": 0,
    "brand": "",
    "gone": 0,
}
SANS_CONTACT = {"phone": "", "email": ""}
HORS_VITRINE = {"category_group": "services"}

# (nom, champs qui changent par rapport à FICHE[, bug, priorité voulue, raison voulue])
CAS = [
    ("disparu d'OSM", {"gone": 1, "site_state": CASSE}),
    ("disparu d'OSM avant enseigne", {"gone": 1, "is_chain": 1, "brand": "Paul"}),
    ("enseigne avec marque", {"is_chain": 1, "brand": "Paul", "site_state": CASSE}),
    ("enseigne sans marque", {"is_chain": 1, "site_state": FAIBLE, "score": 10}),
    ("cassé, téléphone, vitrine", {"site_state": CASSE, "score": 0, "problems": [DOMAINE_EXPIRE]}),
    ("cassé, erreur 404", {"site_state": CASSE, "score": 0, "problems": [ERREUR_404]}),
    ("cassé, hors vitrine", {"site_state": CASSE, "score": 0, "problems": [DOMAINE_EXPIRE], **HORS_VITRINE}),
    ("cassé, email seulement", {"site_state": CASSE, "problems": [DOMAINE_EXPIRE], "phone": "", "email": "a@b.test"}),
    ("cassé, aucun contact", {"site_state": CASSE, "problems": [DOMAINE_EXPIRE], **SANS_CONTACT}),
    ("cassé, aucun problème noté", {"site_state": CASSE, "score": 0}),
    (
        "cassé, libellé court absent",
        {"site_state": CASSE, "score": 0, "website": "http://", "problems": ["L'adresse ne mène pas à une page web (contenu de type application/pdf)."]},
        "B140",
        100,
        "Site cassé (pas une page web) · téléphone dispo",
    ),
    ("non vérifiable", {"site_state": NON_VERIFIABLE}),
    ("non vérifiable, hors vitrine, aucun contact", {"site_state": NON_VERIFIABLE, **HORS_VITRINE, **SANS_CONTACT}),
    ("sans site", {"site_state": NON_TROUVE, "website": ""}),
    ("sans site, hors vitrine", {"site_state": NON_TROUVE, "website": "", **HORS_VITRINE}),
    ("sans site, email seulement", {"site_state": NON_TROUVE, "website": "", "phone": "", "email": "a@b.test"}),
    ("sans site, aucun contact", {"site_state": NON_TROUVE, "website": "", **SANS_CONTACT}),
    ("sans site, pas encore analysé", {"website": ""}),
    ("sans site, état vide", {"website": "", "site_state": ""}),
    ("réseau social", {"site_state": NON_TROUVE, "website": "", "social": "https://www.facebook.com/martin"}),
    ("réseau social, aucun contact", {"site_state": NON_TROUVE, "website": "", "social": "https://fb.me/m", **SANS_CONTACT}),
    ("réseau social, pas encore analysé", {"website": "", "social": "https://www.instagram.com/martin"}),
    (
        "site qui redirige vers un réseau social",
        {"site_state": NON_TROUVE, "problems": [VERS_RESEAU_SOCIAL]},
        "B142",
        90,
        "Pas de site, seulement une page sur les réseaux sociaux · téléphone dispo",
    ),
    (
        "site présent mais pas encore analysé",
        {},
        "B50",
        45,
        "Site pas encore analysé · téléphone dispo",
    ),
    (
        "site présent mais pas encore analysé, aucun contact, hors vitrine",
        {**HORS_VITRINE, **SANS_CONTACT},
        "B50",
        15,
        "Site pas encore analysé · pas de téléphone ni email (passer en boutique)",
    ),
    ("faible 69", {"site_state": FAIBLE, "score": 69, "problems": [HTTPS, COPYRIGHT]}),
    ("faible 65", {"site_state": FAIBLE, "score": 65, "problems": [HTTPS, COPYRIGHT]}),
    ("faible 60", {"site_state": FAIBLE, "score": 60, "problems": [HTTPS, MOBILE]}),
    ("faible 55", {"site_state": FAIBLE, "score": 55, "problems": [HTTPS, MOBILE]}),
    ("faible 50, hors vitrine", {"site_state": FAIBLE, "score": 50, "problems": [HTTPS, MOBILE], **HORS_VITRINE}),
    ("faible 35, email seulement", {"site_state": FAIBLE, "score": 35, "problems": [MOBILE], "phone": "", "email": "a@b.test"}),
    ("faible 20, aucun contact", {"site_state": FAIBLE, "score": 20, "problems": [HTTPS, MOBILE], **SANS_CONTACT}),
    ("faible 5, sous le plafond", {"site_state": FAIBLE, "score": 5, "problems": [HTTPS, MOBILE], **HORS_VITRINE}),
    ("faible 0, plafonné à 100", {"site_state": FAIBLE, "score": 0, "problems": [HTTPS, MOBILE, COPYRIGHT]}),
    ("faible, un seul problème", {"site_state": FAIBLE, "score": 60, "problems": [MOBILE]}),
    ("faible, aucun problème noté", {"site_state": FAIBLE, "score": 60}),
    ("faible sans score", {"site_state": FAIBLE, "problems": [HTTPS]}),
    (
        "faible, mentions légales en deuxième",
        {"site_state": FAIBLE, "score": 65, "problems": [HTTPS, MENTIONS]},
        "B140",
        68,
        "Site faible (65/100) : pas de HTTPS, pas de mentions légales · téléphone dispo",
    ),
    (
        "faible, restaurant sans carte",
        {"site_state": FAIBLE, "score": 60, "category_group": "restaurants", "problems": [HTTPS, CARTE]},
        "B140",
        71,
        "Site faible (60/100) : pas de HTTPS, ni carte ni réservation · téléphone dispo",
    ),
    (
        "faible, lien mort dans OSM",
        {"site_state": FAIBLE, "score": 65, "problems": [MOBILE, LIEN_MORT]},
        "B141",
        68,
        "Site faible (65/100) : pas adapté au mobile, lien périmé dans OSM · téléphone dispo",
    ),
    ("correct 70", {"site_state": CORRECT, "score": 70, "problems": [HTTPS]}),
    ("correct 85", {"site_state": CORRECT, "score": 85}),
    ("correct 100", {"site_state": CORRECT, "score": 100}),
    ("correct 100, aucun contact : plancher 0", {"site_state": CORRECT, "score": 100, **SANS_CONTACT}),
    ("correct, vitrine : pas de bonus", {"site_state": CORRECT, "score": 80, "category_group": "restaurants"}),
    ("correct, téléphone et email", {"site_state": CORRECT, "score": 80, "email": "a@b.test"}),
    ("correct sans score", {"site_state": CORRECT}),
]
CAS += [
    (f"bonus vitrine : {groupe}", {"site_state": NON_VERIFIABLE, "category_group": groupe})
    for groupe in ("boutiques", "restaurants", "beaute", "artisans", "loisirs", "hebergement", "sante", "services", None)
]

# Phrase de problème -> (bug, libellé voulu), ou rien quand le libellé actuel est bon.
PHRASES = [
    (HTTPS,),
    ("Le certificat de sécurité du site est invalide ou expiré : les navigateurs affichent un avertissement.",),
    (MOBILE,),
    (COPYRIGHT,),
    ("Le bas de page indique « © 2024 » : le site n'a pas été mis à jour récemment.",),
    ("Le site utilise Flash, une technologie qui ne fonctionne plus dans aucun navigateur depuis 2021.",),
    ("Le site est construit avec des « cadres » (technique des années 2000), mal lus par Google et les téléphones.",),
    ("Le site utilise des briques techniques très anciennes (jQuery 1.12.4), signe qu'il n'a pas été modernisé.",),
    (ADRESSE_GRATUITE,),
    ("Le site est très lent : 7 secondes pour répondre (beaucoup de visiteurs partent après 3 secondes).",),
    ("Le site est lent : 3.5 secondes pour répondre.",),
    (PRESQUE_VIDE,),
    ("La page n'a pas de titre clair : dans Google, le résultat n'indique pas le nom ni l'activité du commerce.",),
    ("Pas de description pour Google : le texte affiché sous le lien dans les résultats est choisi au hasard.",),
    ("Pas de numéro de téléphone cliquable : sur mobile, le client ne peut pas appeler d'un simple toucher.",),
    (MENTIONS, "B140", "pas de mentions légales"),
    ("Pas de page ni de formulaire de contact : le client ne peut pas écrire facilement.", "B140", "pas de contact"),
    (CARTE, "B140", "ni carte ni réservation"),
    ("La page d'accueil est très lourde (2 Mo de code) : lente à charger sur mobile.", "B140", "page très lourde"),
    ("L'adresse du site renvoie vers un autre domaine (maison-martin.test).",),
    (LIEN_MORT, "B141", "lien périmé dans OSM"),
    (ERREUR_404,),
    ("Le site affiche une erreur (500, erreur du serveur) : les clients tombent sur une page cassée.",),
    (
        "Le site n'est pas en ligne : page « en construction », « domaine à vendre » ou page par défaut de l'hébergeur.",
    ),
    ("L'adresse ne mène pas à une page web (contenu de type application/pdf).", "B140", "pas une page web"),
    (ADRESSE_INVALIDE, "B140", "adresse invalide"),
    ("Le site ne répond pas (délai dépassé) : les clients voient une page blanche.",),
    (DOMAINE_EXPIRE,),
    ("Le site a un problème de sécurité (certificat) qui empêche de l'ouvrir.",),
    ("Le site tourne en boucle (redirections infinies) et ne s'affiche jamais.",),
    ("Le site est injoignable : impossible de s'y connecter.",),
]

NOTE_LONGUE = "é" * 2001


def _suite(attendu, bug: str | None = None, voulu=None) -> dict:
    if bug is None:
        return {"attendu": attendu}
    assert voulu != attendu, f"le bug {bug} n'est plus reproduit : {attendu}"
    return {"attendu": attendu, "bug": bug, "attendu_rust": voulu}


def _priorites() -> list[dict]:
    from prospection import priority

    sortie = []
    for nom, champs, *bug in CAS:
        entree = FICHE | champs
        points, raison = priority.compute(entree)
        voulu = {"priorite": bug[1], "raison": bug[2]} if bug else None
        sortie.append(
            {"nom": nom, "entree": entree, **_suite({"priorite": points, "raison": raison}, bug[0] if bug else None, voulu)}
        )
    return sortie


def _raisons_courtes() -> list[dict]:
    from prospection import priority

    return [{"probleme": phrase, **_suite(priority._short(phrase), *bug)} for phrase, *bug in PHRASES]


def _proprietes_notion() -> list[dict]:
    from prospection import sync

    sortie = []
    for potentiel, note in [
        ("Fort", "Gérant intéressé"),
        ("Moyen", None),
        ("Faible", ""),
        (None, "Note sans potentiel"),
        (None, None),
        ("Fort", NOTE_LONGUE),
        ("fort", None),
        ("Très fort", None),
    ]:
        try:
            resultat = {"attendu": sync.potential_properties(potentiel, note)}
        except ValueError as e:
            resultat = {"erreur": str(e)}
        sortie.append({"potentiel": potentiel, "note": note, **resultat})
    return sortie


def _tri() -> dict:
    """Ordre réel donné par SQLite avec la clause ORDER BY de l'app."""
    from prospection import queries

    lignes = [
        ("Bar B", "Moyen", 50),
        ("Bar A", "Moyen", 50),
        ("Café", "Fort", 10),
        ("Fleuriste", "Faible", 90),
        ("Garage", None, 95),
        ("Hôtel", "", 40),
        ("Librairie", "Fort", 80),
    ]
    base = sqlite3.connect(":memory:")
    base.execute("CREATE TABLE businesses (name TEXT, potential TEXT, priority INTEGER)")
    base.executemany("INSERT INTO businesses VALUES (?, ?, ?)", lignes)
    ordres = {}
    for sens in ("desc", "asc"):
        clause = queries.order_by({"sort": "potential", "dir": sens})
        noms = [r[0] for r in base.execute(f"SELECT b.name FROM businesses b {clause}")]
        ordres[sens] = {"clause": clause, "ordre": noms}
    base.close()
    return {
        "expression": queries.SORTABLE["potential"],
        "lignes": [{"nom": n, "potentiel": p, "priorite": pr} for n, p, pr in lignes],
        "resultats": ordres,
    }


def generer(dest: Path) -> None:
    from prospection import sync

    donnees = {
        "priorites": _priorites(),
        "raisons_courtes": _raisons_courtes(),
        "potentiel": {
            "remarque": "Le potentiel n'est jamais calculé : il est saisi à la main dans la fiche ou dans Notion.",
            "valeurs": list(sync.POTENTIALS),
            "proprietes_notion": _proprietes_notion(),
            "tri": _tri(),
        },
    }
    texte = json.dumps(donnees, ensure_ascii=False, indent=2) + "\n"
    (Path(dest) / "priorite.json").write_text(texte, encoding="utf-8", newline="\n")
