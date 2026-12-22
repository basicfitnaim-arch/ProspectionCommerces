"""Cas de référence de l'analyseur de sites, produits par le vrai `prospection.analyzer.analyze`.

`generer(dest)` écrit `dest/analyseur/pages/*.html` et `dest/analyseur/attendus.json`.

Deux sortes de cas :
- `simule: false` : la page est servie par un petit serveur HTTP local, appelé comme un vrai site.
  L'adresse du serveur est remplacée par `{SERVEUR}` dans les attendus. Ces sites sont en HTTP simple,
  donc tous portent le problème « pas de HTTPS » (-20).
- `simule: true` : le site a un vrai nom (`https://boulangerie.test/`). Un transport de test sert les
  mêmes fichiers depuis le serveur local, sans DNS ni TLS, et lève les erreurs réseau demandées.

La date est figée à `DATE_REFERENCE` et l'horloge n'avance que de la latence indiquée dans le cas.
Un cas dont le résultat actuel est un bug garde ce résultat dans `attendu` et porte en plus
`bug` (identifiant) et `attendu_rust` (résultat voulu).
"""

from __future__ import annotations

import datetime
import http.server
import json
import threading
from contextlib import contextmanager
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

DATE_REFERENCE = datetime.date(2026, 7, 1)
HTML = {"Content-Type": "text/html; charset=utf-8"}
SITE = "https://boulangerie.test/"

# --- Phrases du barème (points, phrase), recopiées de la spécification pour écrire les `attendu_rust`.
P_LIEN_MORT = (5, "Le lien du site indiqué dans les annuaires (OpenStreetMap) mène à une page qui n'existe plus.")
P_HTTPS = (20, "Le site n'est pas sécurisé (pas de HTTPS) : Chrome affiche « Non sécurisé » à côté de l'adresse.")
P_MOBILE = (
    20,
    (
        "Le site n'est pas adapté aux téléphones : il s'affiche en tout petit sur mobile, alors que la majorité des clients "
        "cherchent sur leur téléphone."
    ),
)
P_CADRES = (
    15,
    "Le site est construit avec des « cadres » (technique des années 2000), mal lus par Google et les téléphones.",
)
P_DESCRIPTION = (
    5,
    "Pas de description pour Google : le texte affiché sous le lien dans les résultats est choisi au hasard.",
)
P_JQUERY = (
    5,
    "Le site utilise des briques techniques très anciennes (jQuery 1.12.4), signe qu'il n'a pas été modernisé.",
)
P_TEL = (
    5,
    "Pas de numéro de téléphone cliquable : sur mobile, le client ne peut pas appeler d'un simple toucher.",
)
P_CONTACT = (5, "Pas de page ni de formulaire de contact : le client ne peut pas écrire facilement.")
P_RESTAURANT = (
    10,
    "Ni carte ni réservation en ligne : c'est ce que les clients cherchent en premier pour un restaurant.",
)
P_COPYRIGHT_2015 = (
    15,
    "Le bas de page indique « © 2015 » : le site semble ne plus être mis à jour depuis 11 ans.",
)
PAS_EN_LIGNE = "Le site n'est pas en ligne : page « en construction », « domaine à vendre » ou page par défaut de l'hébergeur."
VERS_RESEAU_SOCIAL = "L'adresse indiquée renvoie vers un réseau social : nous n'avons pas trouvé de vrai site à son nom."
RESEAU_EN_PANNE = "Le site n'a pas pu être vérifié : la connexion internet ou le DNS de ce poste n'a pas répondu. À relancer."


def lourde(taille: str) -> tuple[int, str]:
    return (5, f"La page d'accueil est très lourde ({taille} de code) : lente à charger sur mobile.")


def voulu(url_finale: str | None, *problemes: tuple[int, str]) -> dict:
    """Résultat voulu : problèmes donnés dans l'ordre des règles, triés par points décroissants (tri stable)."""
    score = max(0, 100 - sum(points for points, _ in problemes))
    return {
        "score": score,
        "etat": "Correct" if score >= 70 else "Faible",
        "problemes": [phrase for _, phrase in sorted(problemes, key=lambda p: -p[0])],
        "url_finale": url_finale,
    }


def voulu_sans_score(etat: str, phrase: str, url_finale: str | None) -> dict:
    return {"score": 0 if etat == "Cassé" else None, "etat": etat, "problemes": [phrase], "url_finale": url_finale}


# --- Pages
TEXTE = "Notre boulangerie artisanale propose des pains au levain, des viennoiseries pur beurre et des gâteaux. " * 4
VIEWPORT = '<meta name="viewport" content="width=device-width, initial-scale=1">'
DESCRIPTION = '<meta name="description" content="Boulangerie artisanale à Testville : pains au levain et gâteaux.">'
TEL = '<a href="tel:+33400000000">Appeler la boutique</a>'
MENTIONS = '<a href="/mentions-legales">Mentions légales</a>'
CONTACT = '<a href="/contact">Contact</a>'


def page(
    *,
    titre: str | None = "Boulangerie Martin à Testville",
    viewport: str = VIEWPORT,
    description: str = DESCRIPTION,
    tete: str = "",
    texte: str = TEXTE,
    corps: str = "",
    tel: str = TEL,
    mentions: str = MENTIONS,
    contact: str = CONTACT,
    pied: str = "© 2026 Boulangerie Martin",
) -> str:
    lignes = [
        "<!DOCTYPE html>",
        '<html lang="fr">',
        "<head>",
        '<meta charset="utf-8">',
        f"<title>{titre}</title>" if titre is not None else "",
        viewport,
        description,
        tete,
        "</head>",
        "<body>",
        f"<p>{texte.strip()}</p>" if texte else "",
        corps,
        tel,
        contact,
        mentions,
        f"<footer>{pied}</footer>" if pied else "",
        "</body>",
        "</html>",
    ]
    return "\n".join(ligne for ligne in lignes if ligne) + "\n"


def nu(titre: str, corps: str) -> str:
    return f"<!DOCTYPE html>\n<html><head><title>{titre}</title></head><body>{corps}</body></html>\n"


def texte_de(longueur: int) -> str:
    """Page dont le texte visible (titre compris, espaces réduits) fait exactement `longueur` caractères."""
    reste = longueur - len("Boulangerie Appeler la boutique Contact Mentions légales ")
    mots = ("pain " * reste)[: reste - 1] + "s"
    return page(titre="Boulangerie", texte=mots, pied="")


CADRES = """<html><head><title>Garage Dupont à Testville</title></head>
<frameset cols="20%,80%"><frame src="menu.html"><frame src="accueil.html"></frameset></html>
"""
APPLICATION_JS = f"""<!DOCTYPE html>
<html lang="fr"><head><meta charset="utf-8"><title>Le Bistrot de Testville</title>{VIEWPORT}
<meta name="description" content="Le Bistrot de Testville : cuisine de saison et produits locaux.">
</head><body><div id="root"></div><script src="/assets/index.js"></script></body></html>
"""
VIEUX_SITE = """<html><head><title>Accueil</title><script src="js/jquery-1.4.2.min.js"></script></head>
<body><embed src="intro.swf"><p>Bienvenue</p><p>Copyright 2009 Garage Dupont</p></body></html>
"""

PAGES: dict[str, str | bytes] = {
    "reference": page(),
    "mobile_absent": page(viewport=""),
    "mobile_initial_scale_seul": page(viewport='<meta name="viewport" content="initial-scale=1">'),
    "mobile_en_commentaire": page(viewport=f"<!-- {VIEWPORT} -->"),
    "copyright_absent": page(pied=""),
    "copyright_1_an": page(pied="© 2025 Boulangerie Martin"),
    "copyright_2_ans": page(pied="© 2024 Boulangerie Martin"),
    "copyright_3_ans": page(pied="Copyright Boulangerie Martin 2023"),
    "copyright_intervalle": page(pied="© 2015-2026 Boulangerie Martin"),
    "copyright_intervalle_cadratin": page(pied="© 2015 — 2026 Boulangerie Martin"),
    "copyright_code_postal": page(pied="© Boulangerie Martin, 20200 Bastia"),
    "flash": page(corps='<object type="application/x-shockwave-flash" data="intro.swf"></object>'),
    "flash_en_commentaire": page(corps='<!-- ancienne intro : <embed src="intro.swf"> -->'),
    "cadres": CADRES,
    "jquery_1": page(tete='<script src="/js/jquery-1.12.4.min.js"></script>'),
    "jquery_1_cdn": page(
        tete='<script src="https://ajax.googleapis.com/ajax/libs/jquery/1.12.4/jquery.min.js"></script>'
    ),
    "jquery_3": page(tete='<script src="/js/jquery-3.7.1.min.js"></script>'),
    "texte_249": texte_de(249),
    "texte_250": texte_de(250),
    "application_js": APPLICATION_JS,
    "titre_absent": page(titre=None),
    "titre_generique": page(titre=" ACCUEIL "),
    "description_absente": page(description=""),
    "description_29": page(description=f'<meta name="Description" content="{"b" * 29}">'),
    "description_30": page(description=f'<meta name="Description" content="{"b" * 30}">'),
    "telephone_absent": page(tel=""),
    "telephone_non_cliquable": page(tel="<p>Tel: 04 00 00 00 00</p>"),
    "mentions_absentes": page(mentions=""),
    "mentions_autre_libelle": page(mentions='<a href="/page-12">Informations légales</a>'),
    "contact_absent": page(contact=""),
    "contact_formulaire": page(contact='<form action="/envoi" method="post"><textarea name="message"></textarea></form>'),
    "contact_recherche_seule": page(contact='<form role="search" action="/"><input type="search" name="s"></form>'),
    "restaurant_avec_carte": page(corps='<a href="/carte.html">Notre carte</a>'),
    "restaurant_droits_reserves": page(pied="© 2026 Le Bistrot. Tous droits réservés."),
    "en_construction": nu("boulangerie.test", "<h1>Site en construction</h1>"),
    "a_vendre_entites": nu("boulangerie.test", "<h1>Ce nom de domaine est &agrave; vendre</h1>"),
    "faux_en_construction": page(corps='<script>var textes = {"bientot": "Coming soon"};</script>'),
    "coming_soon_texte_long": page(texte=TEXTE * 4, corps="<p>Notre nouveau rayon : coming soon.</p>"),
    "page_vide": "",
    "redirection_html": '<html><head><meta http-equiv="refresh" content="0; url=/reference"></head><body></body></html>\n',
    "cumul": VIEUX_SITE,
    "seuil_70": page(mentions=""),
    "seuil_65": page(mentions="", tel=""),
    "encodage_latin1_entete": page(mentions='<a href="/page-12">Mentions légales</a>')
    .replace('<meta charset="utf-8">\n', "")
    .encode("iso-8859-1"),
    "encodage_windows1252_meta": page(mentions='<a href="/page-12">Mentions légales</a>', pied="© 2015 Chez Rémi – l’artisan")
    .replace('<meta charset="utf-8">', '<meta http-equiv="Content-Type" content="text/html; charset=windows-1252">')
    .encode("cp1252"),
    "encodage_utf8_octet_invalide": page(
        mentions='<a href="/page-12">Mentions légales</a>', corps="<p>Café gourm#</p>", pied="© 2015 Boulangerie Martin"
    )
    .encode("utf-8")
    .replace(b"#", b"\xc3"),
}
SANS_CHARSET = {"Content-Type": "text/html"}


# --- Cas servis en HTTP réel. Le corps est la page du même nom, sauf si `corps` est donné (None : corps vide).
def reel(nom: str, regle: str, description: str, **options) -> dict:
    return {"nom": nom, "regle": regle, "description": description, "corps": nom} | options


LOCAL = "http://{SERVEUR}/"
CAS_REELS = [
    reel("reference", "https", "Page complète en HTTP simple : seul le HTTPS manque."),
    reel("mobile_absent", "mobile", "Pas de balise viewport."),
    reel(
        "mobile_initial_scale_seul",
        "mobile",
        "viewport avec initial-scale=1 seulement : les téléphones adaptent la page.",
        bug="B126",
        attendu_rust=voulu(LOCAL + "mobile_initial_scale_seul", P_HTTPS),
    ),
    reel("mobile_en_commentaire", "mobile", "viewport présent seulement dans un commentaire HTML : il ne compte pas."),
    reel("copyright_absent", "copyright", "Aucune année : la règle ne s'applique pas."),
    reel("copyright_1_an", "copyright", "Année de référence moins 1 : pas de problème."),
    reel("copyright_2_ans", "copyright", "Année de référence moins 2 : -5."),
    reel("copyright_3_ans", "copyright", "Année de référence moins 3, écrite « Copyright … 2023 » : -15."),
    reel("copyright_intervalle", "copyright", "Intervalle « 2015-2026 » : l'année la plus récente compte."),
    reel(
        "copyright_intervalle_cadratin",
        "copyright",
        "Intervalle avec un tiret cadratin « 2015 — 2026 ».",
        bug="B49",
        attendu_rust=voulu(LOCAL + "copyright_intervalle_cadratin", P_HTTPS),
    ),
    reel(
        "copyright_code_postal",
        "copyright",
        "Code postal corse 20200 après le ©, sans année.",
        bug="B49",
        attendu_rust=voulu(LOCAL + "copyright_code_postal", P_HTTPS),
    ),
    reel("flash", "flash", "Objet Flash dans la page."),
    reel(
        "flash_en_commentaire",
        "flash",
        "Fichier .swf cité seulement dans un commentaire HTML.",
        bug="B127",
        attendu_rust=voulu(LOCAL + "flash_en_commentaire", P_HTTPS),
    ),
    reel(
        "cadres",
        "cadres",
        "Page en frameset : le contenu est dans d'autres pages, non lues.",
        bug="B46",
        attendu_rust=voulu(LOCAL + "cadres", P_HTTPS, P_MOBILE, P_CADRES, P_DESCRIPTION),
    ),
    reel("jquery_1", "jquery", "Fichier jquery-1.12.4.min.js."),
    reel(
        "jquery_1_cdn",
        "jquery",
        "jQuery 1.12.4 chargé depuis le CDN Google (jquery/1.12.4/jquery.min.js).",
        bug="B124",
        attendu_rust=voulu(LOCAL + "jquery_1_cdn", P_HTTPS, P_JQUERY),
    ),
    reel("jquery_3", "jquery", "jQuery 3 : pas de problème."),
    reel("texte_249", "texte", "249 caractères de texte visible : -10."),
    reel("texte_250", "texte", "250 caractères de texte visible : pas de problème."),
    reel(
        "application_js",
        "texte",
        "Restaurant dont la page est construite en JavaScript : le HTML reçu est vide.",
        categorie_groupe="restaurants",
        bug="B46",
        attendu_rust=voulu(LOCAL + "application_js", P_HTTPS),
    ),
    reel("titre_absent", "titre", "Pas de balise title."),
    reel("titre_generique", "titre", "Titre « ACCUEIL », comparé sans casse ni espaces."),
    reel("description_absente", "description", "Pas de meta description."),
    reel("description_29", "description", "Description de 29 caractères : trop courte."),
    reel("description_30", "description", "Description de 30 caractères : suffisante."),
    reel("telephone_absent", "telephone", "Aucun lien tel:."),
    reel(
        "telephone_non_cliquable",
        "telephone",
        "« Tel: 04 … » en simple texte, sans lien.",
        bug="B128",
        attendu_rust=voulu(LOCAL + "telephone_non_cliquable", P_HTTPS, P_TEL),
    ),
    reel("mentions_absentes", "mentions", "Aucun lien ni texte légal."),
    reel(
        "mentions_autre_libelle",
        "mentions",
        "Lien « Informations légales » vers une adresse sans le mot « legal ».",
        bug="B129",
        attendu_rust=voulu(LOCAL + "mentions_autre_libelle", P_HTTPS),
    ),
    reel("contact_absent", "contact", "Ni formulaire ni lien de contact."),
    reel("contact_formulaire", "contact", "Formulaire de contact sans lien « contact »."),
    reel(
        "contact_recherche_seule",
        "contact",
        "Le seul formulaire de la page est le champ de recherche.",
        bug="B130",
        attendu_rust=voulu(LOCAL + "contact_recherche_seule", P_HTTPS, P_CONTACT),
    ),
    reel(
        "restaurant_sans_carte",
        "restaurant",
        "Même page que « reference », pour un restaurant.",
        corps="reference",
        categorie_groupe="restaurants",
    ),
    reel("restaurant_avec_carte", "restaurant", "Lien « Notre carte ».", categorie_groupe="restaurants"),
    reel(
        "restaurant_droits_reserves",
        "restaurant",
        "Ni carte ni réservation, mais « Tous droits réservés » en bas de page.",
        categorie_groupe="restaurants",
        bug="B47",
        attendu_rust=voulu(LOCAL + "restaurant_droits_reserves", P_HTTPS, P_RESTAURANT),
    ),
    reel("page_1500000_octets", "poids", "1 500 000 octets exactement : pas de problème.", corps="reference", taille=1_500_000),
    reel(
        "page_1500001_octets",
        "poids",
        "1 500 001 octets : -5.",
        corps="reference",
        taille=1_500_001,
        bug="B135",
        attendu_rust=voulu(LOCAL + "page_1500001_octets", P_HTTPS, lourde("1,5 Mo")),
    ),
    reel(
        "page_4000000_octets",
        "poids",
        "4 000 000 octets : la lecture s'arrête après 3 000 000.",
        corps="reference",
        taille=4_000_000,
        bug="B135",
        attendu_rust=voulu(LOCAL + "page_4000000_octets", P_HTTPS, lourde("plus de 3 Mo")),
    ),
    reel("en_construction", "hors ligne", "Page « Site en construction »."),
    reel(
        "a_vendre_entites",
        "hors ligne",
        "« domaine est &agrave; vendre » écrit avec une entité HTML.",
        bug="B139",
        attendu_rust=voulu_sans_score("Cassé", PAS_EN_LIGNE, LOCAL + "a_vendre_entites"),
    ),
    reel(
        "faux_en_construction",
        "hors ligne",
        "Vrai site de moins de 1 500 caractères, « Coming soon » seulement dans un script.",
        bug="B45",
        attendu_rust=voulu(LOCAL + "faux_en_construction", P_HTTPS),
    ),
    reel("coming_soon_texte_long", "hors ligne", "« coming soon » dans une page de plus de 1 500 caractères : ignoré."),
    reel("page_vide", "texte", "Réponse 200 avec un corps de 0 octet."),
    reel(
        "redirection_html",
        "redirection",
        "Redirection par balise meta refresh vers /reference.",
        bug="B138",
        attendu_rust=voulu(LOCAL + "reference", P_HTTPS),
    ),
    reel("redirection_interne", "redirection", "Redirection 302 vers /reference, même site.", corps=None, statut=302,
         en_tetes={"Location": "/reference"}),
    reel("redirection_en_boucle", "redirection", "Redirection 302 vers elle-même.", corps=None, statut=302,
         en_tetes={"Location": "/redirection_en_boucle"}),
    reel("contenu_pdf", "type de contenu", "Fichier PDF au lieu d'une page.", corps=None,
         en_tetes={"Content-Type": "application/pdf"}),
    reel("sans_content_type", "type de contenu", "Pas d'en-tête Content-Type : traité comme du HTML.", corps="reference",
         en_tetes={}),
    reel("encodage_latin1_entete", "encodage", "ISO-8859-1 annoncé par l'en-tête.",
         en_tetes={"Content-Type": "text/html; charset=ISO-8859-1"}),
    reel("encodage_windows1252_meta", "encodage", "windows-1252 annoncé seulement par la balise meta.",
         en_tetes=SANS_CHARSET),
    reel(
        "encodage_utf8_octet_invalide",
        "encodage",
        "UTF-8 annoncé seulement par la balise meta, avec un octet invalide dans le texte.",
        en_tetes=SANS_CHARSET,
        bug="B134",
        attendu_rust=voulu(LOCAL + "encodage_utf8_octet_invalide", P_HTTPS, P_COPYRIGHT_2015),
    ),
    reel("cumul", "score", "Vieux site qui cumule plus de 100 points : le score s'arrête à 0."),
    reel("seuil_70", "score", "Score 70 : Correct."),
    reel("seuil_65", "score", "Score 65 : Faible."),
]


# --- Cas simulés : adresses à vrai nom, sans DNS ni TLS
def ok(url: str, corps: str = "reference", **plus) -> dict:
    return {"url": url, "statut": 200, "en_tetes": HTML, "corps": corps, **plus}


def vers(url: str, cible: str, statut: int = 301) -> dict:
    return {"url": url, "statut": statut, "en_tetes": {"Location": cible}, "corps": None}


def statut(url: str, code: int, **en_tetes) -> dict:
    return {"url": url, "statut": code, "en_tetes": HTML | en_tetes, "corps": None}


def erreur(url: str, nom: str) -> dict:
    return {"url": url, "erreur": nom}


def simule(nom: str, regle: str, description: str, url: str | None, *reponses: dict, **options) -> dict:
    return {"nom": nom, "regle": regle, "description": description, "url": url, "reponses": list(reponses), **options}


HTTP_SITE = "http://boulangerie.test/"
CAS_SIMULES = [
    simule("site_parfait", "score", "Page complète en HTTPS : 100.", SITE, ok(SITE)),
    simule("sans_adresse", "adresse", "Aucune adresse de site.", None),
    simule("adresse_invalide", "adresse", "Adresse sans nom d'hôte.", "http://"),
    simule("adresse_reseau_social", "réseau social", "L'adresse est une page Instagram : aucun appel réseau.",
           "https://www.instagram.com/boulangerie.martin/"),
    simule("redirection_https", "redirection", "http redirigé vers https, même domaine.", HTTP_SITE,
           vers(HTTP_SITE, "https://www.boulangerie.test/"), ok("https://www.boulangerie.test/")),
    simule("redirection_autre_domaine", "redirection", "Redirection vers un autre domaine : -5.", SITE,
           vers(SITE, "https://maison-martin.test/"), ok("https://maison-martin.test/")),
    simule("redirection_domaine_accentue", "redirection", "Domaine accentué : l'adresse finale est en punycode.",
           "https://pâtisserie-martin.test/", ok("https://xn--ptisserie-martin-wmb.test/"),
           bug="B133", attendu_rust=voulu("https://xn--ptisserie-martin-wmb.test/")),
    simule("redirection_reseau_social", "réseau social", "Le domaine redirige vers Facebook.", SITE,
           vers(SITE, "https://www.facebook.com/boulangerie"), ok("https://www.facebook.com/boulangerie")),
    simule("redirection_reseau_social_en_erreur", "réseau social", "Le domaine redirige vers Facebook, qui répond 400 au robot.",
           SITE, vers(SITE, "https://www.facebook.com/boulangerie"), statut("https://www.facebook.com/boulangerie", 400),
           bug="B131", attendu_rust=voulu_sans_score("Site non trouvé (à vérifier)", VERS_RESEAU_SOCIAL,
                                                      "https://www.facebook.com/boulangerie")),
    simule("redirection_accent_latin1", "redirection", "En-tête Location avec un accent en latin-1 (vieux serveurs).", SITE,
           vers(SITE, "/présentation.html"), ok(SITE + "pr%E9sentation.html"),
           bug="B35", attendu_rust=voulu(SITE + "pr%E9sentation.html")),
    simule("certificat_invalide", "certificat", "Certificat refusé ; la page est relue sans vérification.", SITE,
           ok(SITE, certificat="invalide")),
    simule("tls_en_echec_http_ok", "https", "TLS impossible sur les deux adresses https, le site répond en http.", SITE,
           erreur(SITE, "tls_echec"), erreur("https://www.boulangerie.test/", "tls_echec"), ok(HTTP_SITE)),
    simule("tls_en_echec_partout", "certificat", "TLS impossible et http fermé.", SITE,
           erreur(SITE, "tls_echec"), erreur("https://www.boulangerie.test/", "tls_echec")),
    simule("https_non_redirige", "https", "Adresse OSM en http ; le site répond aussi en https mais ne redirige pas.", HTTP_SITE,
           ok(HTTP_SITE), ok(SITE), bug="B48", attendu_rust=voulu(SITE)),
    simule("http_ferme_https_ok", "https", "Adresse OSM en http ; seul https répond.", HTTP_SITE, ok(SITE),
           bug="B48", attendu_rust=voulu(SITE)),
    simule("www_seulement", "variantes d'adresse", "Seule l'adresse avec www. répond.", SITE,
           ok("https://www.boulangerie.test/")),
    simule("sans_www_seulement", "variantes d'adresse", "Seule l'adresse sans www. répond.", "https://www.boulangerie.test/",
           ok(SITE)),
    simule("adresse_en_majuscules", "variantes d'adresse", "Adresse OSM en majuscules ; seule l'adresse sans www. répond.",
           "https://WWW.Boulangerie.test/", ok(SITE), bug="B132", attendu_rust=voulu(SITE)),
    simule("http_www_seulement", "variantes d'adresse", "Adresse OSM en https sans www ; seul http://www. répond.", SITE,
           ok("http://www.boulangerie.test/"), bug="B132", attendu_rust=voulu("http://www.boulangerie.test/", P_HTTPS)),
    simule("page_morte_accueil_ok", "page introuvable", "La page indiquée est en 404, l'accueil répond : -5.",
           SITE + "ancienne-page.html", statut(SITE + "ancienne-page.html", 404), ok(SITE)),
    simule("page_morte_accueil_ko", "page introuvable", "La page indiquée et l'accueil sont en 404.",
           SITE + "ancienne-page.html", statut(SITE + "ancienne-page.html", 404), statut(SITE, 404)),
    simule("page_morte_via_www", "page introuvable", "Seul www. répond : la page est en 404 mais l'accueil existe.",
           SITE + "ancienne-page.html", statut("https://www.boulangerie.test/ancienne-page.html", 404),
           ok("https://www.boulangerie.test/"),
           bug="B132", attendu_rust=voulu("https://www.boulangerie.test/", P_LIEN_MORT)),
    simule("hebergeur_gratuit", "adresse gratuite", "Site hébergé sur wixsite.com.", "https://martin.wixsite.com/pain",
           ok("https://martin.wixsite.com/pain")),
    simule("hebergeur_gratuit_vers_domaine_propre", "adresse gratuite", "L'adresse gratuite redirige vers le vrai domaine.",
           "https://martin.wixsite.com/pain", vers("https://martin.wixsite.com/pain", SITE), ok(SITE),
           bug="B125", attendu_rust=voulu(SITE, (5, "L'adresse du site renvoie vers un autre domaine (boulangerie.test)."))),
    simule("lenteur_3_0", "lenteur", "Exactement 3 secondes : pas de problème.", SITE, ok(SITE, latence_s=3.0)),
    simule("lenteur_3_5", "lenteur", "3,5 secondes : -10.", SITE, ok(SITE, latence_s=3.5)),
    simule("lenteur_6_0", "lenteur", "Exactement 6 secondes : -10.", SITE, ok(SITE, latence_s=6.0)),
    simule("lenteur_7_2", "lenteur", "7,2 secondes : -15.", SITE, ok(SITE, latence_s=7.2)),
    simule("domaine_introuvable", "injoignable", "Le nom de domaine n'existe pas (réponse ferme du DNS).", SITE,
           erreur(SITE, "dns_introuvable"), erreur("https://www.boulangerie.test/", "dns_introuvable"),
           erreur(HTTP_SITE, "dns_introuvable")),
    simule("dns_en_panne", "injoignable", "Le DNS du poste ne répond pas : on ne sait rien du site.", SITE,
           erreur(SITE, "dns_temporaire"), erreur("https://www.boulangerie.test/", "dns_temporaire"),
           erreur(HTTP_SITE, "dns_temporaire"),
           bug="B44", attendu_rust=voulu_sans_score("Non vérifiable (à regarder)", RESEAU_EN_PANNE, SITE)),
    simule("connexion_refusee", "injoignable", "Aucune adresse ne répond.", SITE),
    simule("delai_depasse", "injoignable", "Le serveur accepte la connexion mais ne répond pas.", SITE,
           erreur(SITE, "delai_lecture"), erreur(HTTP_SITE, "delai_lecture")),
    simule("trop_de_redirections", "injoignable", "Plus de 30 redirections.", SITE,
           erreur(SITE, "trop_de_redirections"), erreur(HTTP_SITE, "trop_de_redirections")),
]

ERREURS = {
    "connexion_refusee": "Connexion refusée ou coupée. C'est aussi ce que donne toute adresse absente de `reponses`.",
    "dns_introuvable": "Le DNS répond que le nom n'existe pas (Windows 11001).",
    "dns_temporaire": "Le DNS ne répond pas (Windows 11002).",
    "delai_lecture": "Connexion établie, pas de réponse avant le délai.",
    "tls_echec": "Négociation TLS impossible, même sans vérifier le certificat.",
    "trop_de_redirections": "Plus de 30 redirections de suite.",
}

SANS_FIXTURE = [
    {"regle": "certificat réel", "raison": "Il faudrait un vrai serveur TLS avec des certificats expirés. Le cas "
     "« certificat_invalide » simule le refus. À vérifier à la main dans la version Rust sur expired.badssl.com, "
     "self-signed.badssl.com et incomplete-chain.badssl.com."},
    {"regle": "durée totale bornée (B136)", "raison": "Le Python ne s'arrête jamais. Voir tests/audit/test_analyseur.py."},
    {"regle": "adresses locales refusées (B137)", "raison": "Le Python les accepte, et les cas réels d'ici sont servis sur "
     "127.0.0.1. La version Rust doit avoir une option de test qui autorise {SERVEUR}. "
     "Voir tests/audit/test_analyseur.py."},
]


# --- Serveur local et transport de test
class Site:
    """Serveur HTTP local. `routes[chemin] = (statut, en-têtes, corps)`."""

    def __init__(self):
        self.routes: dict[str, tuple[int, dict, bytes]] = {}
        self.en_tetes_recus: dict[str, str] = {}
        site = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                site.en_tetes_recus = dict(self.headers)
                code, en_tetes, corps = site.routes[self.path]
                self.send_response_only(code)
                for cle, valeur in en_tetes.items():
                    self.send_header(cle, valeur)
                self.send_header("Content-Length", str(len(corps)))
                self.end_headers()
                try:
                    self.wfile.write(corps)
                except OSError:
                    pass  # l'analyseur coupe la lecture des grosses pages

            def log_message(self, *a):
                pass

        self.http = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.adresse = f"127.0.0.1:{self.http.server_port}"
        threading.Thread(target=self.http.serve_forever, daemon=True).start()

    def fermer(self) -> None:
        self.http.shutdown()
        self.http.server_close()


def octets(corps: str | None, taille: int | None = None) -> bytes:
    if corps is None:
        return b""
    contenu = PAGES[corps]
    brut = contenu if isinstance(contenu, bytes) else contenu.encode("utf-8")
    return brut.ljust(taille, b" ") if taille else brut


def session_simulee(site: Site, cas: dict, horloge: SimpleNamespace):
    """Session `requests` dont les adresses à vrai nom sont servies par le serveur local."""
    import requests
    from requests import exceptions as exc

    fabriques = {
        "connexion_refusee": lambda: exc.ConnectionError("Failed to establish a new connection: [WinError 10061]"),
        "dns_introuvable": lambda: exc.ConnectionError("Failed to resolve 'boulangerie.test' ([Errno 11001] getaddrinfo failed)"),
        "dns_temporaire": lambda: exc.ConnectionError("Failed to resolve 'boulangerie.test' ([Errno 11002] getaddrinfo failed)"),
        "delai_lecture": lambda: exc.ReadTimeout("Read timed out."),
        "tls_echec": lambda: exc.SSLError("[SSL: SSLV3_ALERT_HANDSHAKE_FAILURE] handshake failure"),
        "trop_de_redirections": lambda: exc.TooManyRedirects("Exceeded 30 redirects."),
    }
    reponses = {r["url"]: r for r in cas["reponses"]}

    class Aiguillage(requests.adapters.HTTPAdapter):
        def send(self, request, verify=True, **options):
            reponse = reponses.get(request.url, {"erreur": "connexion_refusee"})
            if "erreur" in reponse:
                raise fabriques[reponse["erreur"]]()
            if reponse.get("certificat") == "invalide" and verify:
                raise exc.SSLError("certificate verify failed: certificate has expired")
            horloge.maintenant += reponse.get("latence_s", 0.0)
            chemin = f"/simule/{cas['nom']}/{list(reponses).index(request.url)}"
            site.routes[chemin] = (reponse["statut"], reponse["en_tetes"], octets(reponse["corps"]))
            locale = request.copy()
            locale.url = f"http://{site.adresse}{chemin}"
            reelle = super().send(locale, verify=verify, **options)
            reelle.url, reelle.request = request.url, request
            return reelle

    session = requests.Session()
    session.trust_env = False
    for schema in ("http://", "https://"):
        session.mount(schema, Aiguillage())
    return session


@contextmanager
def temps_fige(analyzer):
    """Date de référence et horloge manuelle dans le module `analyzer`."""

    class DateFigee(datetime.date):
        @classmethod
        def today(cls):
            return DATE_REFERENCE

    horloge = SimpleNamespace(maintenant=0.0)
    with (
        mock.patch.object(analyzer, "date", DateFigee),
        mock.patch.object(analyzer, "time", SimpleNamespace(monotonic=lambda: horloge.maintenant)),
    ):
        yield horloge


def resultat(appel, site: Site) -> dict:
    """Résultat de `analyze` en JSON, ou nom de l'exception qui en sort."""

    def stable(texte: str | None) -> str | None:
        return texte and texte.replace(site.adresse, "{SERVEUR}")

    try:
        r = appel()
    except ValueError as e:  # une exception qui sort de `analyze` est un bug à consigner
        return {"exception": type(e).__name__}
    return {
        "score": r.score,
        "etat": r.state,
        "problemes": [stable(p) for p in r.problems],
        "url_finale": stable(r.final_url),
    }


def suite(cas: dict, attendu: dict) -> dict:
    """Clés finales d'un cas : résultat actuel, puis bug et résultat voulu s'il y en a un."""
    if "bug" not in cas:
        return {"attendu": attendu}
    assert cas["attendu_rust"] != attendu, f"{cas['nom']} : le bug {cas['bug']} n'est plus reproduit"
    return {"attendu": attendu, "bug": cas["bug"], "attendu_rust": cas["attendu_rust"]}


def _fichier(corps: str | None) -> str | None:
    return f"pages/{corps}.html" if corps is not None else None


def _cas_reels(analyzer, site: Site) -> list[dict]:
    for cas in CAS_REELS:
        corps = octets(cas["corps"], cas.get("taille"))
        site.routes[f"/{cas['nom']}"] = (cas.get("statut", 200), cas.get("en_tetes", HTML), corps)
    sortie = []
    for cas in CAS_REELS:
        groupe = cas.get("categorie_groupe")
        url = f"http://{site.adresse}/{cas['nom']}"
        reponse = {
            "url": LOCAL + cas["nom"],
            "statut": cas.get("statut", 200),
            "en_tetes": cas.get("en_tetes", HTML),
            "corps": _fichier(cas["corps"]),
        }
        if "taille" in cas:
            reponse["complete_avec_des_espaces_jusqu_a"] = cas["taille"]
        with temps_fige(analyzer):
            attendu = resultat(lambda url=url, groupe=groupe: analyzer.analyze(url, category_group=groupe), site)
        sortie.append(
            {
                "nom": cas["nom"],
                "regle": cas["regle"],
                "description": cas["description"],
                "simule": False,
                "appel": {"url": LOCAL + cas["nom"], "categorie_groupe": groupe},
                "reponses": [reponse],
                **suite(cas, attendu),
            }
        )
    return sortie


def _cas_simules(analyzer, site: Site) -> list[dict]:
    sortie = []
    for cas in CAS_SIMULES:
        with temps_fige(analyzer) as horloge:
            session = session_simulee(site, cas, horloge)
            attendu = resultat(lambda cas=cas, session=session: analyzer.analyze(cas["url"], session), site)
        sortie.append(
            {
                "nom": cas["nom"],
                "regle": cas["regle"],
                "description": cas["description"],
                "simule": True,
                "appel": {"url": cas["url"], "categorie_groupe": None},
                "reponses": [r | {"corps": _fichier(r["corps"])} if "corps" in r else r for r in cas["reponses"]],
                **suite(cas, attendu),
            }
        )
    return sortie


def _statuts(analyzer, site: Site) -> list[dict]:
    """État et phrase pour chaque code HTTP d'erreur, à la racine du site."""
    codes = [(c, "") for c in (400, 401, 403, 404, 405, 406, 410, 429, 500, 502, 503, 504)] + [(503, "cloudflare")]
    sortie = []
    for code, serveur in codes:
        en_tetes = {"Server": serveur} if serveur else {}
        cas = {"nom": f"statut_{code}{serveur}", "reponses": [statut(SITE, code, **en_tetes)]}
        with temps_fige(analyzer) as horloge:
            session = session_simulee(site, cas, horloge)
            attendu = resultat(lambda session=session: analyzer.analyze(SITE, session), site)
        sortie.append({"statut": code, "en_tete_server": serveur or None, "attendu": attendu})
    return sortie


def _hebergeurs(analyzer, site: Site) -> list[dict]:
    """Phrase obtenue pour chaque hébergeur gratuit reconnu, dans l'ordre de la table."""
    sortie = []
    for domaine in analyzer.FREE_HOSTS:
        url = f"https://martin.{domaine}/"
        cas = {"nom": f"hebergeur_{domaine}", "reponses": [ok(url)]}
        with temps_fige(analyzer) as horloge:
            session = session_simulee(site, cas, horloge)
            attendu = resultat(lambda url=url, session=session: analyzer.analyze(url, session), site)
        sortie.append({"domaine": domaine, "url": url, "attendu": attendu})
    return sortie


def _marqueurs(analyzer, site: Site) -> list[str]:
    """Marqueurs de page hors ligne, chacun vérifié sur une page courte."""
    for i, marqueur in enumerate(analyzer.PARKING_MARKERS):
        chemin = f"/marqueur/{i}"
        site.routes[chemin] = (200, HTML, nu("x", marqueur.upper()).encode("utf-8"))
        etat = analyzer.analyze(f"http://{site.adresse}{chemin}").state
        assert etat == "Cassé", f"marqueur non reconnu : {marqueur}"
    return list(analyzer.PARKING_MARKERS)


def generer(dest: Path) -> None:
    from prospection import analyzer

    racine = Path(dest) / "analyseur"
    (racine / "pages").mkdir(parents=True, exist_ok=True)
    for nom in PAGES:
        (racine / "pages" / f"{nom}.html").write_bytes(octets(nom))

    site = Site()
    try:
        cas = _cas_reels(analyzer, site)
        en_tetes = {k: site.en_tetes_recus[k] for k in ("User-Agent", "Accept", "Accept-Language")}
        cas += _cas_simules(analyzer, site)
        donnees = {
            "date_reference": DATE_REFERENCE.isoformat(),
            "marqueur_serveur": "{SERVEUR} remplace l'adresse et le port du serveur local (127.0.0.1:port).",
            "methode_simulation": "simule: true — adresses à vrai nom servies par un transport de test, sans DNS ni TLS. "
            "`certificat: invalide` : refusé si le certificat est vérifié, accepté sinon. `latence_s` : avance de "
            "l'horloge pendant la réponse. Une adresse absente de `reponses` refuse la connexion.",
            "erreurs_simulees": ERREURS,
            "en_tetes_envoyes": en_tetes,
            "cas": cas,
            "statuts_http": _statuts(analyzer, site),
            "hebergeurs_gratuits": _hebergeurs(analyzer, site),
            "marqueurs_hors_ligne": _marqueurs(analyzer, site),
            "reseaux_sociaux": [
                {"url": f"https://{h}/martin", "phrase": analyzer.analyze(f"https://{h}/martin").problems[0]}
                for h in (*analyzer.SOCIAL_HOSTS, "www.fb.com")
            ],
            "sans_fixture": SANS_FIXTURE,
        }
    finally:
        site.fermer()
    noms = [c["nom"] for c in cas]
    assert len(noms) == len(set(noms)), "deux cas portent le même nom"
    texte = json.dumps(donnees, ensure_ascii=False, indent=2) + "\n"
    (racine / "attendus.json").write_text(texte, encoding="utf-8", newline="\n")
