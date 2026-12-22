"""Bugs de l'analyseur de sites (ANA) et de la priorité (PRI).

Les sites sont simulés avec `responses` : toute adresse non déclarée refuse la connexion.
"""

from __future__ import annotations

import datetime
import socket
import time
from types import SimpleNamespace

import pytest
import responses

SITE = "https://boulangerie.test/"
HTML = "text/html; charset=utf-8"
TEXTE = "Notre boulangerie artisanale propose des pains au levain, des viennoiseries et des gâteaux. " * 5
VIEWPORT = '<meta name="viewport" content="width=device-width, initial-scale=1">'


def page(corps="", *, tete="", viewport=VIEWPORT, texte=TEXTE, tel=True, mentions=True, contact=True, pied=""):
    """Page sans défaut (100/100 en HTTPS), à laquelle chaque test change une chose."""
    return (
        '<!DOCTYPE html><html lang="fr"><head><meta charset="utf-8"><title>Boulangerie Martin à Testville</title>'
        '<meta name="description" content="Boulangerie artisanale à Testville : pains au levain et gâteaux.">'
        f"{viewport}{tete}</head><body><p>{texte}</p>{corps}"
        + ('<a href="tel:+33400000000">Appeler la boutique</a> ' if tel else "")
        + ('<a href="/contact">Contact</a> ' if contact else "")
        + ('<a href="/mentions-legales">Mentions légales</a> ' if mentions else "")
        + f"<footer>{pied}</footer></body></html>"
    )


APPLICATION_JS = (
    f'<!DOCTYPE html><html><head><title>Le Bistrot de Testville</title>{VIEWPORT}<meta name="description" '
    'content="Le Bistrot de Testville : cuisine de saison et produits locaux."></head>'
    '<body><div id="{racine}"></div><script src="/assets/index.js"></script></body></html>'
)


@pytest.fixture
def analyser():
    """`analyser({url: html ou options de responses}, url, groupe)` -> résultat de `analyze`."""
    from prospection import analyzer

    def lancer(sites, url=SITE, groupe=None):
        if isinstance(sites, str | bytes):
            sites = {url: sites}
        with responses.RequestsMock(assert_all_requests_are_fired=False) as reseau:
            for adresse, reponse in sites.items():
                options = reponse if isinstance(reponse, dict) else {"body": reponse}
                reseau.get(adresse, **{"content_type": HTML, **options})
            return analyzer.analyze(url, timeout=5, category_group=groupe)

    return lancer


def contient(resultat, extrait: str) -> bool:
    return any(extrait in p for p in resultat.problems)


# ------------------------------------------------------------------ règles à garder (tests qui passent)


def test_page_sans_defaut(analyser):
    r = analyser(page())
    assert (r.state, r.score, r.problems, r.final_url) == ("Correct", 100, [], SITE)


@pytest.mark.parametrize(("annee", "points"), [(2025, 0), (2024, 5), (2023, 15), (1995, 15), (1994, 0), (2027, 0)])
def test_age_du_copyright(analyser, monkeypatch, annee, points):
    from prospection import analyzer

    fige = type("DateFigee", (datetime.date,), {"today": classmethod(lambda cls: datetime.date(2026, 7, 1))})
    monkeypatch.setattr(analyzer, "date", fige)
    assert analyser(page(pied=f"© {annee} Boulangerie Martin")).score == 100 - points


@pytest.mark.parametrize(("duree", "points"), [(3.0, 0), (3.1, 10), (6.0, 10), (6.1, 15)])
def test_seuils_de_lenteur(analyser, monkeypatch, duree, points):
    from prospection import analyzer

    instants = iter([0.0, duree])
    monkeypatch.setattr(analyzer, "time", SimpleNamespace(monotonic=lambda: next(instants)))
    assert analyser(page()).score == 100 - points


@pytest.mark.parametrize(
    ("champs", "attendu"),
    [
        ({"site_state": "Cassé", "score": 0}, 100),
        ({"site_state": "Faible", "score": 60}, 71),
        ({"site_state": "Site non trouvé (à vérifier)", "website": ""}, 85),
        ({"site_state": "Site non trouvé (à vérifier)", "website": "", "social": "https://fb.me/x"}, 90),
        ({"site_state": "Non vérifiable (à regarder)"}, 45),
        ({"site_state": "Correct", "score": 100}, 10),
        ({"site_state": "Cassé", "score": 0, "is_chain": 1}, 2),
        ({"site_state": "Cassé", "score": 0, "is_chain": 1, "gone": 1}, 0),
        ({"site_state": "Cassé", "score": 0, "phone": "", "category_group": "services"}, 70),
    ],
)
def test_calcul_de_la_priorite(champs, attendu):
    from prospection import priority

    fiche = {"website": SITE, "phone": "04", "email": "", "category_group": "boutiques", "problems": []}
    assert priority.compute(fiche | champs)[0] == attendu


# ------------------------------------------------------------------ réseau, adresses, redirections


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B35 une redirection mal écrite fait planter l'analyse")
@pytest.mark.parametrize("cible", ["/pr\xe9sentation.html", "http://[boulangerie/"], ids=["accent latin-1", "adresse mal formée"])
def test_b35_redirection_mal_ecrite(analyser, cible):
    sites = {
        SITE: {"status": 302, "headers": {"Location": cible}},
        SITE + "pr%E9sentation.html": page(),
    }
    try:
        resultat = analyser(sites)
    except Exception as e:
        raise AssertionError(f"B35 : {type(e).__name__} au lieu d'un résultat pour ce site") from e
    assert resultat.state


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B44 panne du DNS prise pour un domaine expiré")
def test_b44_dns_en_panne(monkeypatch):
    from prospection import analyzer

    def en_panne(*a, **k):
        raise socket.gaierror(11002, "getaddrinfo failed")  # WSATRY_AGAIN : le serveur DNS n'a pas répondu

    monkeypatch.setattr(socket, "getaddrinfo", en_panne)
    r = analyzer.analyze(SITE, timeout=1)
    assert r.state != "Cassé", f"B44 : DNS muet, mais l'app affirme : {r.problems[0]}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B44 poste hors ligne : les bons sites deviennent « Cassé »")
def test_b44_poste_hors_ligne(db, client, commerce, monkeypatch):
    def hors_ligne(*a, **k):
        raise socket.gaierror(11001, "getaddrinfo failed")  # réponse de Windows sans connexion, pour tous les noms

    commerce(osm_id="node/1", website=SITE)
    db.save_analysis("node/1", "Correct", 95, [], SITE, SITE)
    monkeypatch.setattr(socket, "getaddrinfo", hors_ligne)
    client.post("/api/reanalyze", json={"osm_id": "node/1"})
    b = db.get("node/1")
    assert b["site_state"] != "Cassé", f"B44 : site noté 95 devenu {b['site_state']!r}, priorité {b['priority']}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B48 https jamais essayé quand l'adresse est en http")
def test_b48_https_disponible_sans_redirection(analyser):
    http = SITE.replace("https", "http")
    r = analyser({http: page(), SITE: page()}, http)
    assert not contient(r, "pas de HTTPS"), f"B48 : le site répond en https, mais : {r.problems}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B48 site en https seulement déclaré injoignable")
def test_b48_http_ferme(analyser):
    r = analyser({SITE: page()}, SITE.replace("https", "http"))
    assert r.state != "Cassé", f"B48 : le site répond en https, mais : {r.problems}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B125 vrai domaine déclaré « adresse gratuite » après redirection")
def test_b125_adresse_gratuite_redirigee(analyser):
    gratuite = "https://martin.wixsite.com/pain"
    r = analyser({gratuite: {"status": 301, "headers": {"Location": SITE}}, SITE: page()}, gratuite)
    assert r.final_url == SITE, "la redirection doit être suivie"
    assert not contient(r, "adresse gratuite"), f"B125 : {r.problems}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B131 domaine redirigé vers Facebook déclaré en erreur")
def test_b131_facebook_refuse_le_robot(analyser):
    facebook = "https://www.facebook.com/boulangerie"
    r = analyser({SITE: {"status": 302, "headers": {"Location": facebook}}, facebook: {"status": 400, "body": "x"}})
    assert r.state == "Site non trouvé (à vérifier)", f"B131 : {r.state!r}, {r.problems}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B132 variantes d'adresse oubliées, le site répond pourtant")
@pytest.mark.parametrize(
    ("url", "sites"),
    [
        ("https://WWW.Boulangerie.test/", {SITE: page()}),
        (SITE, {"http://www.boulangerie.test/": page()}),
        (
            SITE + "ancienne.html",
            {"https://www.boulangerie.test/ancienne.html": {"status": 404}, "https://www.boulangerie.test/": page()},
        ),
        (SITE + "?p=12", {SITE + "?p=12": {"status": 404}, SITE: page()}),
    ],
    ids=["majuscules", "http avec www", "accueil avec www", "page en ?p="],
)
def test_b132_variantes(analyser, url, sites):
    r = analyser(sites, url)
    assert r.state != "Cassé", f"B132 : {r.problems}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B133 domaine accentué pris pour un autre domaine")
def test_b133_domaine_accentue(analyser):
    r = analyser(page(), "https://pâtisserie-martin.test/")
    assert not contient(r, "autre domaine"), f"B133 : {r.problems}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B133 suffixe à deux niveaux : changement de domaine non vu")
def test_b133_suffixe_a_deux_niveaux(analyser):
    depart, arrivee = "https://boulangerie.asso.fr/", "https://garage.asso.fr/"
    r = analyser({depart: {"status": 301, "headers": {"Location": arrivee}}, arrivee: page()}, depart)
    assert contient(r, "autre domaine"), f"B133 : redirection vers {r.final_url} non signalée"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B136 durée d'analyse d'un site sans limite")
def test_b136_reponse_au_goutte_a_goutte(serveur):
    from prospection import analyzer

    def goutte(requete):
        requete.send_response(200)
        requete.send_header("Content-Type", "text/html")
        requete.end_headers()
        try:
            for _ in range(30):
                requete.wfile.write(b" ")
                time.sleep(0.1)
        except OSError:
            pass

    serveur.pages["/"] = goutte
    debut = time.monotonic()
    analyzer.analyze(serveur.url + "/", timeout=0.5)
    duree = time.monotonic() - debut
    assert serveur.recues, "le site doit être appelé"
    assert duree < 2, f"B136 : {duree:.1f} s pour un délai réglé à 0,5 s ; le serveur décide de la durée"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B137 adresse du réseau local appelée depuis une donnée OSM")
def test_b137_adresse_locale(serveur):
    from prospection import analyzer

    serveur.pages["*"] = "<p>page d'administration</p>"
    analyzer.analyze(f"{serveur.url}/reglages?redemarrer=1", timeout=2)
    appels = [f"{methode} {chemin}" for methode, chemin, *_ in serveur.recues]
    assert not appels, f"B137 : requête envoyée à ce poste : {appels}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B138 redirection par balise meta non suivie")
def test_b138_meta_refresh(analyser):
    accueil = '<html><head><meta http-equiv="refresh" content="0; url=/fr/"></head><body></body></html>'
    r = analyser({SITE: accueil, SITE + "fr/": page()})
    assert not contient(r, "presque pas de texte"), f"B138 : page de redirection notée {r.score}, {len(r.problems)} reproches"


# ------------------------------------------------------------------ lecture de la page


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B45 vrai site déclaré « pas en ligne » pour un mot du code")
@pytest.mark.parametrize(
    "tete",
    ['<script>var t = {"bientot": "Coming soon"};</script>', "<!-- menu mobile : under construction -->"],
    ids=["script", "commentaire"],
)
def test_b45_faux_site_en_construction(analyser, tete):
    r = analyser(page(tete=tete))
    assert r.state != "Cassé", f"B45 : site complet déclaré {r.state!r} : {r.problems}"


CADRES = '<html><head><title>Le Bistrot</title></head><frameset cols="20%,80%"><frame src="menu.html"><frame src="accueil.html"></frameset></html>'


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B46 contenu que l'app ne peut pas voir déclaré absent")
@pytest.mark.parametrize(
    "html",
    [APPLICATION_JS.replace("{racine}", "root"), APPLICATION_JS.replace("{racine}", "__nuxt"), CADRES],
    ids=["React", "Nuxt", "cadres"],
)
def test_b46_contenu_non_visible(analyser, html):
    r = analyser(html, groupe="restaurants")
    regles = ("mentions légales", "cliquable", "formulaire de contact", "Ni carte", "presque pas de texte")
    affirmes = [regle for regle in regles if contient(r, regle)]
    assert not affirmes, f"B46 : affirmé sans avoir vu le contenu : {affirmes}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B47 règle « restaurant » neutralisée par un texte courant")
@pytest.mark.parametrize(
    "corps",
    ["<p>© Le Bistrot. Tous droits réservés.</p>", '<button aria-label="Ouvrir">Menu</button>'],
    ids=["Tous droits réservés", "bouton Menu"],
)
def test_b47_restaurant_sans_carte(analyser, corps):
    assert contient(analyser(page(), groupe="restaurants"), "Ni carte"), "sans ce texte, la règle doit s'appliquer"
    r = analyser(page(corps), groupe="restaurants")
    assert contient(r, "Ni carte"), f"B47 : ni carte ni réservation, mais rien n'est signalé (score {r.score})"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B124 jQuery 1.x non reconnu depuis un CDN ou WordPress")
@pytest.mark.parametrize(
    "src",
    [
        "https://ajax.googleapis.com/ajax/libs/jquery/1.12.4/jquery.min.js",
        "https://cdnjs.cloudflare.com/ajax/libs/jquery/1.8.3/jquery.js",
        "/wp-includes/js/jquery/jquery.js?ver=1.12.4",
    ],
    ids=["Google", "cdnjs", "WordPress"],
)
def test_b124_jquery_1_non_vu(analyser, src):
    r = analyser(page(tete=f'<script src="{src}"></script>'))
    assert contient(r, "jQuery 1."), f"B124 : {src} non signalé"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B124 jQuery 1.x réservé à Internet Explorer reproché au site")
def test_b124_commentaire_conditionnel(analyser):
    tete = '<!--[if lt IE 9]><script src="/js/jquery-1.12.4.min.js"></script><![endif]--><script src="/js/jquery-3.7.1.min.js"></script>'
    r = analyser(page(tete=tete))
    assert not contient(r, "jQuery 1."), f"B124 : le site utilise jQuery 3.7.1, mais : {r.problems}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B49 mauvaise année de copyright")
@pytest.mark.parametrize(
    ("pied", "faux"),
    [
        ("© 2015 — 2026 Boulangerie Martin", 2015),
        ("2026 © Boulangerie Martin, fondée en 1998", 1998),
        ("© Boulangerie Martin, 20200 Bastia", 2020),
    ],
    ids=["tiret cadratin", "année avant le ©", "code postal"],
)
def test_b49_annee_du_copyright(analyser, pied, faux):
    r = analyser(page(pied=pied))
    assert not contient(r, f"« © {faux} »"), f"B49 : pied de page {pied!r}, reproche : {r.problems}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B126 viewport initial-scale=1 déclaré non adapté au mobile")
def test_b126_viewport_initial_scale(analyser):
    r = analyser(page(viewport='<meta name="viewport" content="initial-scale=1">'))
    assert not contient(r, "téléphones"), f"B126 : {r.problems}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B127 Flash reproché à un site qui ne l'utilise pas")
@pytest.mark.parametrize(
    "corps",
    ['<!-- ancienne intro : <embed src="intro.swf"> -->', '<script>lecteur({html5: true, repli: "/js/lecteur.swf"});</script>'],
    ids=["commentaire", "repli d'un lecteur vidéo"],
)
def test_b127_faux_flash(analyser, corps):
    r = analyser(page(corps))
    assert not contient(r, "Flash"), f"B127 : {r.problems}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B128 numéro écrit en texte pris pour un numéro cliquable")
@pytest.mark.parametrize("corps", ["<p>Tel: 04 00 00 00 00</p>", "<p>Hôtel: 12 chambres</p>"], ids=["Tel:", "Hôtel:"])
def test_b128_telephone_non_cliquable(analyser, corps):
    assert contient(analyser(page(tel=False)), "cliquable"), "sans ce texte, la règle doit s'appliquer"
    r = analyser(page(corps, tel=False))
    assert contient(r, "cliquable"), "B128 : aucun lien tel: dans la page, mais rien n'est signalé"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B129 mentions légales présentes sous un autre libellé")
@pytest.mark.parametrize("libelle", ["Informations légales", "Mention légale", "Notice légale"])
def test_b129_libelle_des_mentions(analyser, libelle):
    r = analyser(page(f'<a href="/page-12">{libelle}</a>', mentions=False))
    assert not contient(r, "mentions légales"), f"B129 : lien {libelle!r} présent, mais : {r.problems}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B130 champ de recherche pris pour un formulaire de contact")
@pytest.mark.parametrize(
    "corps",
    [
        '<form role="search" action="/"><input type="search" name="s"></form>',
        '<form action="/newsletter"><input type="email" name="email"><button>S\'abonner</button></form>',
    ],
    ids=["recherche", "lettre d'information"],
)
def test_b130_formulaire_sans_rapport(analyser, corps):
    r = analyser(page(corps, contact=False))
    assert contient(r, "formulaire de contact"), "B130 : aucun moyen d'écrire au commerce, mais rien n'est signalé"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B134 encodage deviné au lieu de lire celui de la page")
def test_b134_encodage_de_la_balise_meta(analyser):
    html = page('<a href="/page-12">Mentions légales</a><p>Café gourm#</p>', mentions=False).encode("utf-8")
    html = html.replace(b"#", b"\xc3")  # un seul octet invalide, par exemple un extrait coupé au milieu d'un accent
    r = analyser({SITE: {"body": html, "content_type": "text/html"}})
    assert not contient(r, "mentions légales"), f"B134 : page UTF-8 mal décodée, d'où : {r.problems}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B135 taille de page fausse")
@pytest.mark.parametrize(("octets", "faux"), [(1_900_000, "1 Mo"), (8_000_000, "(3 Mo")], ids=["1,9 Mo", "8 Mo"])
def test_b135_taille_annoncee(analyser, octets, faux):
    r = analyser(page().encode("utf-8").ljust(octets, b" "))
    assert contient(r, "très lourde"), "la règle de poids doit s'appliquer"
    assert not contient(r, faux), f"B135 : page de {octets / 1e6} Mo, phrase : {r.problems}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B139 page « à vendre » écrite avec des entités non reconnue")
def test_b139_domaine_a_vendre_avec_entites(analyser):
    r = analyser("<html><title>x</title><body><h1>Ce nom de domaine est &agrave; vendre</h1></body></html>")
    assert r.state == "Cassé", f"B139 : domaine à vendre noté {r.state!r} ({r.score}/100)"


# ------------------------------------------------------------------ priorité


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B50 site pas encore analysé présenté comme « Aucun site »")
def test_b50_site_non_analyse(db, commerce):
    from prospection.jobs import JobManager

    commerce(osm_id="node/1", website=SITE, phone="0400000000")
    JobManager(db).recompute_priorities()  # ce que fait l'app après une recherche annulée
    b = db.get("node/1")
    assert b["site_state"] is None and b["website"], "le commerce a un site qui n'est pas encore analysé"
    faux = "Aucun site trouvé" in b["priority_reason"]
    assert not faux, f"B50 : le site {SITE} est connu, raison : {b['priority_reason']!r}, priorité {b['priority']}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B140 raison coupée au milieu d'un mot")
def test_b140_raison_coupee(analyser):
    from prospection import priority

    r = analyser(page(mentions=False, viewport=""))
    assert contient(r, "mentions légales"), "le problème doit être détecté"
    fiche = {"site_state": "Faible", "score": 65, "problems": r.problems, "phone": "04", "website": SITE}
    raison = priority.compute(fiche)[1]
    assert "légales : e" not in raison, f"B140 : {raison!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B141 lien mort dans OSM annoncé comme « domaine expiré »")
def test_b141_lien_mort(analyser):
    from prospection import priority

    r = analyser({SITE + "vieux.html": {"status": 404}, SITE: page(viewport="", tel=False, contact=False)}, SITE + "vieux.html")
    fiche = {"site_state": r.state, "score": r.score, "problems": r.problems, "phone": "04", "website": SITE}
    assert (r.state, r.score) == ("Faible", 65), "le site répond, avec un score faible"
    raison = priority.compute(fiche)[1]
    assert "domaine expiré" not in raison, f"B141 : le domaine répond, raison : {raison!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B142 site redirigé vers un réseau social : « Aucun site trouvé dans OSM »")
def test_b142_redirection_reseau_social(analyser):
    from prospection import priority

    facebook = "https://www.facebook.com/boulangerie"
    r = analyser({SITE: {"status": 302, "headers": {"Location": facebook}}, facebook: page()})
    assert contient(r, "réseau social"), "la redirection doit être détectée"
    fiche = {"site_state": r.state, "score": r.score, "problems": r.problems, "phone": "04", "website": SITE, "social": ""}
    points, raison = priority.compute(fiche)
    assert "réseaux sociaux" in raison, f"B142 : raison {raison!r}, priorité {points}"
