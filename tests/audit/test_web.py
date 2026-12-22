"""Routes HTTP (`prospection/web.py`) et lancement (`app.py`).

Les tests d'en-têtes passent par un vrai serveur waitress sur 127.0.0.1 : le client de test de Flask
choisit lui-même l'en-tête Host et masquerait ce que voit l'app en production.
"""

from __future__ import annotations

import csv
import functools
import http.client
import http.server
import importlib
import io
import json
import os
import random
import re
import socket
import sys
import threading
import time
from types import SimpleNamespace

import pytest

PIRATE = "pirate.test:8765"
REFUS = (400, 403, 421)
VRAI_SLEEP, VRAI_TIME = time.sleep, time.time


def bug(raison):
    return pytest.mark.xfail(strict=True, raises=AssertionError, reason=raison)


def attendre(condition, duree=5.0):
    fin = VRAI_TIME() + duree
    while VRAI_TIME() < fin:
        if condition():
            return True
        VRAI_SLEEP(0.02)
    return bool(condition())


def servir(application, port=0):
    """Vrai serveur waitress, comme dans `app.py`. Renvoie (serveur, port)."""
    import waitress

    serveur = waitress.create_server(application, host="127.0.0.1", port=port, threads=4)
    threading.Thread(target=serveur.run, daemon=True).start()
    return serveur, int(serveur.effective_port)


def arreter(serveur):
    serveur.task_dispatcher.shutdown()
    serveur.close()


@pytest.fixture
def vrai_serveur(app):
    """`envoyer(methode, chemin, corps=None, **entetes)` vers un vrai serveur ; `host` remplace l'en-tête Host."""
    serveur, port = servir(app)

    def envoyer(methode, chemin, corps=None, host=None, origin=None, type_="application/json"):
        c = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
        entetes = {"Host": host or f"127.0.0.1:{port}"}
        if origin:
            entetes["Origin"] = origin
        if corps is not None:
            entetes["Content-Type"] = type_
            corps = corps if isinstance(corps, (str, bytes)) else json.dumps(corps)
        c.request(methode, chemin, body=corps, headers=entetes)
        r = c.getresponse()
        texte = r.read().decode("utf-8")
        c.close()
        return SimpleNamespace(status=r.status, headers=r.headers, text=texte, json=lambda: json.loads(texte))

    yield SimpleNamespace(envoyer=envoyer, port=port)
    arreter(serveur)


@pytest.fixture
def taches(app, monkeypatch):
    """Note les tâches demandées au lieu de les lancer."""
    vues = []
    monkeypatch.setattr(app.config["JOBS"], "start", lambda genre, cible, *a, **k: vues.append((genre, a)))
    return vues


# ---------------------------------------------------------------- Rebinding DNS et requêtes d'une autre page


@bug("B01 une page étrangère lit les données par rebinding DNS : l'en-tête Host n'est pas vérifié")
@pytest.mark.parametrize("chemin", ["/api/export.csv", "/api/businesses", "/api/email-settings", "/api/emails/history"])
def test_b01_lecture_avec_un_autre_nom_d_hote(vrai_serveur, commerce, chemin):
    commerce(is_chain=0)
    r = vrai_serveur.envoyer("GET", chemin, host=PIRATE)
    assert r.status in REFUS, f"B01 : {chemin} répond {r.status} à http://{PIRATE}"


@bug("B01 une page étrangère change les réglages par rebinding DNS")
@pytest.mark.parametrize(
    ("chemin", "corps"),
    [
        ("/api/email-settings", {"test_mode": False, "confirm": "DESACTIVER"}),
        ("/api/email-settings", {"smtp_host": "smtp.pirate.test"}),
        ("/api/update/settings", {"repo": "pirate/app"}),
    ],
    ids=["mode-test", "serveur-smtp", "depot"],
)
def test_b01_ecriture_avec_un_autre_nom_d_hote(vrai_serveur, chemin, corps):
    r = vrai_serveur.envoyer("POST", chemin, corps, host=PIRATE, origin=f"http://{PIRATE}")
    assert r.status in REFUS, f"B01 : {chemin} accepte {corps} venant de http://{PIRATE} ({r.status})"


@bug("B01 une page étrangère obtient le mot de passe SMTP par rebinding DNS")
def test_b01_vol_du_mot_de_passe_smtp(vrai_serveur, app, monkeypatch):
    from prospection import emails

    connexions = []

    class FauxSMTP:
        def __init__(self, hote, port, timeout=None):
            self.hote = hote

        def starttls(self, context=None):
            pass

        def login(self, utilisateur, mot_de_passe):
            connexions.append((self.hote, mot_de_passe))

        def quit(self):
            pass

    monkeypatch.setattr(emails.smtplib, "SMTP", FauxSMTP)
    poste = functools.partial(vrai_serveur.envoyer, "POST", host=PIRATE, origin=f"http://{PIRATE}")
    poste("/api/email-settings", {"smtp_host": "smtp.pirate.test", "smtp_port": "587", "company": "X"})
    poste("/api/emails/send", {"ids": [1], "confirmed": True})
    attendre(lambda: not app.config["JOBS"].busy())
    assert not connexions, f"B01 : mot de passe envoyé au serveur choisi par la page étrangère : {connexions}"


@pytest.mark.parametrize(
    "origine",
    ["http://mechant.test", "https://mechant.test:8765", "null", "http://127.0.0.1:9", "http://localhost:{port}", "http://a.127.0.0.1:{port}"],
)
def test_piste_ecartee_origine_etrangere_refusee(vrai_serveur, cfg, origine):
    """Sans rebinding, un POST envoyé par une autre page est refusé et n'a aucun effet."""
    corps = {"test_mode": False, "confirm": "DESACTIVER"}
    r = vrai_serveur.envoyer("POST", "/api/email-settings", corps, origin=origine.format(port=vrai_serveur.port))
    assert r.status == 403
    assert cfg.module.read_env()["EMAIL_MODE_TEST"] == "1"


@pytest.mark.parametrize("type_", ["text/plain", "application/x-www-form-urlencoded", "multipart/form-data; boundary=x"])
def test_piste_ecartee_types_simples_refuses(vrai_serveur, type_):
    """Les seuls types qu'un formulaire ou un fetch « no-cors » peut envoyer ne sont pas acceptés, même sans Origin."""
    assert vrai_serveur.envoyer("POST", "/api/email-settings", '{"test_mode":false}', type_=type_).status == 415


def test_piste_ecartee_autres_methodes_et_cors(vrai_serveur):
    """Aucune route n'accepte PUT, PATCH ou DELETE ; aucune écriture par GET ; aucun en-tête CORS n'ouvre l'API."""
    for methode in ("PUT", "PATCH", "DELETE"):
        assert vrai_serveur.envoyer(methode, "/api/email-settings", "{}").status == 405
    for chemin in ("/api/cancel", "/api/emails/send", "/api/update/install", "/api/sync"):
        assert vrai_serveur.envoyer("GET", chemin).status == 405
    r = vrai_serveur.envoyer("OPTIONS", "/api/email-settings", origin="http://mechant.test")
    assert not [e for e in r.headers if e.lower().startswith("access-control-")]


def test_meme_origine_acceptee(vrai_serveur):
    hote = f"127.0.0.1:{vrai_serveur.port}"
    assert vrai_serveur.envoyer("POST", "/api/cancel", {}, origin=f"http://{hote}").json() == {"ok": True}
    assert vrai_serveur.envoyer("POST", "/api/cancel", {}).json() == {"ok": True}


@bug("B70 l'app s'affiche dans le cadre d'une autre page (clic détourné)")
def test_b70_affichage_dans_un_cadre_interdit(vrai_serveur):
    r = vrai_serveur.envoyer("GET", "/")
    cadre = (r.headers.get("X-Frame-Options") or "").upper()
    politique = r.headers.get("Content-Security-Policy") or ""
    assert cadre in ("DENY", "SAMEORIGIN") or "frame-ancestors" in politique, (
        "B70 : ni X-Frame-Options ni frame-ancestors, une page étrangère peut afficher l'app et faire cliquer dessus"
    )


# ---------------------------------------------------------------- Données OSM hostiles


HOSTILE = "<img src=x onerror=alert(1)>"


@bug("B02 le nom d'un commerce OSM exécute du code dans la page Tournée")
def test_b02_nom_osm_dans_la_carte_de_la_tournee(client, commerce):
    commerce(name=HOSTILE, is_chain=0)
    page = client.get("/tournee").get_data(as_text=True)
    points = re.search(r"const pts = (\[.*?\]);\n", page)
    noms = [p[2] for p in json.loads(points.group(1))] if points else []
    html_brut = re.search(r"bindTooltip\(\s*name\s*\)", page)  # Leaflet : une chaîne est insérée comme du HTML
    assert not (HOSTILE in noms and html_brut), "B02 : nom OSM passé tel quel à bindTooltip, donc exécuté au survol"


def test_piste_ecartee_modeles_jinja_echappes(cfg, client, commerce):
    """Le reste des pages échappe bien les données : tableau de la tournée, réglages injectés dans l'accueil."""
    commerce(name=HOSTILE, address=f"1 Rue {HOSTILE}, X", category=HOSTILE, is_chain=0)
    cfg.ecrire(zone_defaut='"><script>alert(1)</script>', entreprise_nom="</script><script>alert(1)</script>")
    assert HOSTILE not in client.get("/tournee").get_data(as_text=True)
    accueil = client.get("/").get_data(as_text=True)
    assert "<script>alert(1)" not in accueil


@bug("B72 un nom de commerce OSM devient une formule dans l'export CSV ouvert avec Excel")
@pytest.mark.parametrize("nom", ['=HYPERLINK("http://pirate.test";"Voir")', "+1+cmd|' /C calc'!A0", "-2+3", "@SUM(1;2)"])
def test_b72_formule_dans_l_export(client, commerce, nom):
    commerce(name=nom, is_chain=0)
    texte = client.get("/api/export.csv").get_data().decode("utf-8-sig")
    cellule = list(csv.reader(io.StringIO(texte), delimiter=";"))[1][0]
    assert cellule[0] not in "=+-@\t\r", f"B72 : la cellule commence par {cellule[0]!r} : Excel l'évalue comme une formule"


def test_format_de_l_export(client, commerce, db):
    commerce(name='Chez "Léa"; Fils', is_chain=0)
    db.save_potential("node/1", "Fort", "ligne 1\nligne 2", dirty=True)
    r = client.get("/api/export.csv")
    brut = r.get_data()
    assert brut.startswith(b"\xef\xbb\xbf") and brut.endswith(b"\r\n")
    assert r.mimetype == "text/csv"
    assert re.fullmatch(r'attachment; filename="prospection-\d{4}-\d\d-\d\d\.csv"', r.headers["Content-Disposition"])
    lignes = list(csv.reader(io.StringIO(brut.decode("utf-8-sig"), newline=""), delimiter=";"))
    assert lignes[0] == [
        "Nom", "Catégorie", "Adresse", "Téléphone", "Email", "Site", "État du site", "Score", "Priorité", "Pourquoi",
        "Statut Notion", "Potentiel", "Note potentiel", "Relancer le", "Problèmes", "Lien OSM",
    ]
    assert lignes[1][0] == 'Chez "Léa"; Fils' and lignes[1][12] == "ligne 1\nligne 2"
    assert lignes[1][15] == "https://www.openstreetmap.org/node/1"


@bug("B76 la tournée retire les nombres du nom des rues et sépare les « bis »")
@pytest.mark.parametrize(
    ("adresse", "rue"),
    [
        ("12 Rue du 11 Novembre 1918, 42000 Saint-Étienne", "Rue du 11 Novembre 1918"),
        ("3 Place du 8 Mai 1945, 42000 Saint-Étienne", "Place du 8 Mai 1945"),
        ("7 Rue du 1er Mai, 42000 Saint-Étienne", "Rue du 1er Mai"),
        ("12 bis Rue Jacquard, 42000 Saint-Étienne", "Rue Jacquard"),
    ],
)
def test_b76_nom_de_rue_de_la_tournee(client, commerce, adresse, rue):
    commerce(address=adresse, is_chain=0)
    titre = re.search(r"<h2>(.*?) <span", client.get("/tournee").get_data(as_text=True)).group(1)
    assert titre == rue, f"B76 : « {adresse} » rangé sous « {titre} »"


# ---------------------------------------------------------------- Paramètres et réglages


MAL_TYPES = {
    "tableau au lieu d'un objet": ("/api/sync", [1]),
    "texte au lieu d'un objet": ("/api/emails/send", "abc"),
    "rayon en lettres": ("/api/assist/preview", {"zone": "Lyon", "types": ["shop=bakery"], "radius_m": "abc"}),
    "rayon NaN": ("/api/assist/preview", '{"zone": "Lyon", "types": ["shop=bakery"], "radius_m": NaN}'),
    "maximum infini": ("/api/assist/preview", '{"zone": "Lyon", "types": ["shop=bakery"], "max_results": Infinity}'),
    "types non liste": ("/api/assist/preview", {"zone": "Lyon", "types": 5}),
    "zone nombre": ("/api/assist/locate", {"zone": 42000}),
    "groupes null": ("/api/search", {"zone": "Lyon", "groups": None}),
    "zones null": ("/api/weekly", {"zones": None}),
    "id de brouillon en lettres": ("/api/emails/draft", {"id": "abc", "subject": "a", "body": "b"}),
    "id de brouillon énorme": ("/api/emails/remove", {"id": 10**30}),
    "ids null": ("/api/emails/check", {"ids": None}),
    "limite en lettres": ("/api/emails/prepare", {"limit": "dix"}),
    "osm_id liste": ("/api/reanalyze", {"osm_id": ["node/1"]}),
    "note nombre": ("/api/potential", {"osm_id": "node/1", "potential": "Fort", "note": 5}),
    "jeton nombre": ("/api/settings", {"token": 5}),
    "filtre de score énorme": ("GET", "/api/businesses?smin=99999999999999999999"),
    "décalage énorme": ("GET", "/api/businesses?offset=99999999999999999999"),
    "limite d'estimation": ("GET", "/api/emails/estimate?limit=abc"),
}


@bug("B71 un paramètre mal typé donne une erreur 500 au lieu d'un message")
@pytest.mark.parametrize("cas", MAL_TYPES)
def test_b71_parametre_mal_type(client, commerce, taches, cas):
    commerce(is_chain=0)
    chemin, corps = MAL_TYPES[cas]
    if chemin == "GET":
        r = client.get(corps)
    else:
        r = client.post(chemin, data=corps if isinstance(corps, str) and corps[0] == "{" else json.dumps(corps), content_type="application/json")
    assert r.status_code < 500, f"B71 : {cas} : {chemin} répond {r.status_code} sans message lisible"


@bug("B71 un texte à la place d'une liste est lu lettre par lettre")
def test_b71_texte_lu_lettre_par_lettre(client, commerce, db, monkeypatch):
    from prospection import maintenance

    monkeypatch.setattr(maintenance, "schedule_status", lambda: "non programmée")
    lot = db.new_email_batch()
    for n in (1, 2):
        commerce(email=f"c{n}@commerce.test", is_chain=0)
        db.save_email_draft(lot, f"node/{n}", f"c{n}@commerce.test", "Objet", "Corps", [])
    r = client.post("/api/emails/check", json={"ids": "12"})
    prevus = [x["id"] for x in r.get_json()["to_send"]] if r.status_code == 200 else []
    r = client.post("/api/weekly", json={"zones": "Lyon"})
    zones = r.get_json()["zones"] if r.status_code == 200 else []
    assert prevus in ([], [12]) and zones in ([], ["Lyon"]), (
        f"B71 : le brouillon « 12 » devient {prevus}, la zone suivie « Lyon » devient {zones}"
    )


@bug("B73 réponse d'erreur alors qu'une partie des réglages est déjà enregistrée")
@pytest.mark.parametrize(
    ("chemin", "corps", "cle"),
    [
        ("/api/email-settings", {"sender_name": "Nouveau nom", "smtp_port": "abc"}, "EXPEDITEUR_NOM"),
        ("/api/settings", {"token": "ntn_" + "a" * 40, "parent_page": "pas une page"}, "NOTION_TOKEN"),
    ],
    ids=["emails", "notion"],
)
def test_b73_reglages_enregistres_a_moitie(cfg, client, chemin, corps, cle):
    avant = cfg.module.read_env()[cle]
    assert client.post(chemin, json=corps).status_code == 400
    apres = cfg.module.read_env()[cle]
    assert apres == avant, f"B73 : {chemin} répond 400 mais {cle} est passé de {avant!r} à {apres!r}"


@bug("B74 port SMTP impossible accepté")
@pytest.mark.parametrize("port", ["²", "0", "99999"])
def test_b74_port_smtp(client, port):
    r = client.post("/api/email-settings", json={"smtp_port": port})
    suite = client.get("/api/email-settings").status_code
    assert r.status_code == 400 and suite == 200, (
        f"B74 : port {port!r} : réponse {r.status_code}, puis {suite} à chaque ouverture des réglages"
    )


@bug("B75 listes trop longues coupées sans le dire")
@pytest.mark.parametrize("cas", ["types", "zones"])
def test_b75_liste_coupee_en_silence(cfg, client, taches, monkeypatch, cas):
    from prospection import assistant, maintenance

    monkeypatch.setattr(maintenance, "schedule_status", lambda: "non programmée")
    if cas == "types":
        envoyes = [t["tag"] for g in assistant.type_options() for t in g["types"]][:70]
        assert len(envoyes) == 70
        r = client.post("/api/assist/preview", json={"zone": "Lyon", "types": envoyes})
        gardes = taches[0][1][0]["types"] if taches else []
    else:
        envoyes = [f"Ville {n}" for n in range(25)]
        r = client.post("/api/weekly", json={"zones": envoyes})
        gardes = cfg.module.load_config()["zones_suivies"]
    assert r.status_code >= 400 or gardes == envoyes, (
        f"B75 : {len(envoyes)} {cas} envoyés, {len(gardes)} gardés, réponse {r.status_code} sans avertissement"
    )


@bug("B104 le nombre d'emails annoncé ignore le filtre de priorité des Résultats")
def test_b104_estimation_selon_les_filtres(client, commerce, db, taches):
    for n, priorite in ((1, 95), (2, 50)):
        commerce(email=f"c{n}@commerce.test", is_chain=0)
        db.save_priority(f"node/{n}", priorite, "")
    prepares = client.post("/api/emails/prepare", json={"mode": "filters", "filters": {"pmin": "80"}, "pmin": "90", "limit": "10"}).get_json()
    assert prepares == {"ok": True, "count": 1}
    annonces = client.get("/api/emails/estimate?use=filters&pmin=80&limit=10").get_json()["emails"]
    assert annonces == prepares["count"], f"B104 : {annonces} emails annoncés, {prepares['count']} préparé"


def test_aucun_secret_dans_les_routes_de_lecture(cfg, app, client, commerce, monkeypatch):
    """Seuls les 4 premiers et 4 derniers caractères du jeton Notion sont montrés."""
    from prospection import maintenance, notion

    monkeypatch.setattr(notion.time, "sleep", lambda s: None)
    monkeypatch.setattr(maintenance, "schedule_status", lambda: "non programmée")
    secrets = {
        "NOTION_TOKEN": "ntn_" + "n" * 40 + "FIN1", "ANTHROPIC_API_KEY": "sk-ant-" + "a" * 40, "SMTP_MOT_DE_PASSE": "abcd efgh ijkl mnop",
        "GITHUB_TOKEN": "github_pat_" + "g" * 30, "GITHUB_TOKEN_PUBLICATION": "ghp_" + "p" * 30,
    }
    cfg.env(**secrets)
    commerce()
    lectures = [r.rule for r in app.url_map.iter_rules() if "GET" in r.methods and "<" not in r.rule]
    assert len(lectures) >= 20
    for route in lectures:
        texte = client.get(route + ("?id=node/1" if route == "/api/business" else "")).get_data(as_text=True)
        assert not [cle for cle, valeur in secrets.items() if valeur in texte], route
    assert client.get("/api/settings").get_json()["token_hint"] == "ntn_…FIN1"


# ---------------------------------------------------------------- Lancement (app.py)


def vingt_ports_libres():
    """Premier port d'une série de 20 libres, loin de 8765 où la vraie app tourne peut-être."""
    while True:
        base = random.randrange(20000, 45000)
        prises = []
        try:
            for port in range(base, base + 20):
                prises.append(socket.socket())
                prises[-1].bind(("127.0.0.1", port))
            return base
        except OSError:
            continue
        finally:
            for s in prises:
                s.close()


@pytest.fixture
def lancement(cfg, monkeypatch):
    """Exécute le vrai `main()` d'app.py : vrai serveur, fenêtre simulée, arrêt du processus noté."""
    import waitress
    from prospection import maintenance

    lanceur = importlib.import_module("app")
    port = vingt_ports_libres()
    cfg.ecrire(port=port)
    etat = SimpleNamespace(
        module=lanceur, port=port, serveurs=[], apps=[], sorties=[], fenetres=[], navigateur=[],
        fenetre=lambda url: True, ouvrir=lambda url: True, avant_sortie=lambda: None,
    )

    def serve(application, host="127.0.0.1", port=0, **_):
        try:
            serveur = waitress.create_server(application, host=host, port=port, threads=4)
        except OSError:
            return  # port pris : dans l'app, le fil « serveur » meurt de la même façon, sans rien dire
        etat.serveurs.append(serveur)
        serveur.run()

    def fenetre(url):
        etat.fenetres.append(url)
        return etat.fenetre(url)

    def navigateur(url, *a, **k):
        etat.navigateur.append(url)
        return etat.ouvrir(url)

    vraie_creation = lanceur.create_app

    def creer(*a, **k):
        application = vraie_creation(*a, **k)
        etat.apps.append(application)
        return application

    def sortie(code):
        etat.avant_sortie()
        etat.sorties.append(code)

    monkeypatch.setattr(waitress, "serve", serve)
    monkeypatch.setattr(maintenance, "setup_logging", lambda: None)
    monkeypatch.setattr(lanceur, "_silence_std", lambda: None)
    monkeypatch.setattr(lanceur, "INSTANCE_FILE", cfg.module.DATA_DIR / "instance.txt")
    monkeypatch.setattr(lanceur, "open_native_window", fenetre)
    monkeypatch.setattr(lanceur, "create_app", creer)
    monkeypatch.setattr(lanceur.webbrowser, "open", navigateur)
    monkeypatch.setattr(os, "_exit", sortie)
    monkeypatch.setattr(sys, "argv", ["app.py"])
    yield etat
    for serveur in etat.serveurs:
        arreter(serveur)


def test_lancement_normal(lancement):
    """La fenêtre s'ouvre sur le port préféré, instance.txt existe pendant la vie de l'app puis disparaît."""
    vu = {}

    def fenetre(url):
        vu.update(instance=lancement.module.INSTANCE_FILE.read_text("utf-8"), existante=lancement.module.running_instance())
        return True

    lancement.fenetre = fenetre
    lancement.module.main()
    url = f"http://127.0.0.1:{lancement.port}/"
    assert lancement.fenetres == [url] and lancement.sorties == [0]
    assert vu == {"instance": str(lancement.port), "existante": url}
    assert not lancement.module.INSTANCE_FILE.exists()


@pytest.mark.parametrize("contenu", ["", "abc", "0", "99999", "-1"])
def test_instance_perimee_ignoree(lancement, contenu):
    lancement.module.INSTANCE_FILE.write_text(contenu, "utf-8")
    lancement.module.main()
    assert len(lancement.serveurs) == 1 and lancement.sorties == [0]


@bug("B13 fermer la fenêtre tue la tâche en cours sans prévenir")
def test_b13_fermeture_pendant_une_tache(lancement):
    occupe = []

    def fenetre(url):
        taches = lancement.apps[0].config["JOBS"]
        taches.start("send", lambda job: job.cancel.wait(3))
        lancement.avant_sortie = lambda: occupe.append(taches.busy())
        return True  # l'utilisateur ferme la fenêtre pendant l'envoi

    lancement.fenetre = fenetre
    lancement.module.main()
    assert occupe, "main() ne s'est pas terminé par l'arrêt du processus"
    assert occupe == [False], "B13 : processus arrêté alors qu'un envoi d'emails tournait encore"


@bug("B14 fermer la première fenêtre coupe la deuxième")
def test_b14_deux_fenetres(lancement):
    ouvertes = [threading.Event(), threading.Event()]
    fermer = [threading.Event(), threading.Event()]
    verrou, numero = threading.Lock(), iter(range(2))

    def fenetre(url):
        with verrou:
            n = next(numero)
        ouvertes[n].set()
        fermer[n].wait(10)
        return True

    lancement.fenetre = fenetre
    fils = [threading.Thread(target=lancement.module.main, daemon=True) for _ in range(2)]
    try:
        fils[0].start()
        assert ouvertes[0].wait(10), "la première fenêtre ne s'est pas ouverte"
        fils[1].start()  # deuxième double-clic sur l'exe
        deux_fenetres = ouvertes[1].wait(3)
        assert len(lancement.serveurs) == 1, "le deuxième lancement a démarré un autre serveur"
        fermer[0].set()
        coupe = attendre(lambda: lancement.sorties, 1.5)
        assert not (deux_fenetres and coupe), "B14 : le serveur s'arrête alors que la deuxième fenêtre est encore ouverte"
    finally:
        for f in fermer:
            f.set()
        for f in fils:
            f.join(5) if f.ident else None


@bug("B77 deux lancements rapprochés démarrent deux serveurs sur la même base")
def test_b77_lancements_simultanes(lancement, monkeypatch):
    from prospection.db import Database

    copie, reprendre, fermer = threading.Event(), threading.Event(), threading.Event()
    vraie_sauvegarde = Database.backup

    def sauvegarde_lente(self, *a, **k):
        if not copie.is_set():  # premier lancement : la copie de la base prend du temps
            copie.set()
            reprendre.wait(10)
        return vraie_sauvegarde(self, *a, **k)

    monkeypatch.setattr(Database, "backup", sauvegarde_lente)
    lancement.fenetre = lambda url: fermer.wait(10) or True
    fils = [threading.Thread(target=lancement.module.main, daemon=True) for _ in range(2)]
    try:
        fils[0].start()
        assert copie.wait(10), "le premier lancement n'est pas arrivé à la sauvegarde"
        fils[1].start()  # l'utilisateur s'impatiente et double-clique encore
        attendre(lambda: lancement.fenetres, 2)
        reprendre.set()
        attendre(lambda: len(lancement.fenetres) == 2, 3)
        ports = [int(s.effective_port) for s in lancement.serveurs]
        assert ports, "aucun serveur démarré"
        assert len(ports) == 1, f"B77 : deux serveurs ({ports}) écrivent dans la même base"
    finally:
        reprendre.set()
        fermer.set()
        for f in fils:
            f.join(5) if f.ident else None


class Horloge:
    """Temps simulé : `time.sleep` avance l'heure, `a_chaque_pas(secondes écoulées)` joue le navigateur."""

    def __init__(self, monkeypatch, a_chaque_pas=lambda ecoule: None, limite=3600):
        self.depart = VRAI_TIME()
        self.ecoule = 0.0
        self.a_chaque_pas, self.limite = a_chaque_pas, limite
        monkeypatch.setattr(time, "time", lambda: self.depart + self.ecoule)
        monkeypatch.setattr(time, "sleep", self.dormir)

    def dormir(self, duree):
        self.ecoule += duree
        self.a_chaque_pas(self.ecoule)
        if self.ecoule >= self.limite:
            raise TimeoutError("toujours en vie")


@bug("B78 en mode navigateur, l'app s'arrête alors que son onglet caché ou le PC en veille n'est pas fermé")
@pytest.mark.parametrize("cas", ["onglet caché", "veille du PC"])
def test_b78_onglet_cache_ou_veille(client, monkeypatch, cas):
    from prospection import web

    client.get("/api/ping")
    prochain = [15.0]
    with monkeypatch.context() as m:

        def navigateur(ecoule):
            # Onglet caché depuis 5 minutes : Edge ne laisse partir le ping qu'une fois par minute (59,99 à 60,01 s
            # mesurées), soit exactement la limite de 60 s. Ici chaque ping a 1 s de retard : PC chargé.
            while ecoule >= prochain[0] and not (cas == "veille du PC" and 300 <= ecoule < 302):
                client.get("/api/ping")
                pas = 61 if cas == "onglet caché" and prochain[0] > 300 else 15
                prochain[0] = max(prochain[0] + pas, ecoule)

        h = Horloge(m, navigateur, limite=1800)
        if cas == "veille du PC":
            pas_normal = h.dormir

            def dormir(duree):
                if 298 <= h.ecoule < 300:
                    h.ecoule = 299.0 + 600  # 10 minutes de veille pendant l'attente de la boucle
                    return
                pas_normal(duree)

            m.setattr(time, "sleep", dormir)
        try:
            web.wait_for_window_closed(grace_s=60)
            duree = h.ecoule
        except TimeoutError:
            duree = None
    assert duree is None, f"B78 : {cas} : l'app se croit fermée au bout de {duree:.0f} s alors que l'onglet est ouvert"


@bug("B79 si les 20 ports sont pris, la fenêtre s'ouvre sur le programme d'un autre")
def test_b79_ports_tous_pris(lancement):
    class Autre(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            self.send_response(200)
            self.send_header("Content-Length", "15")
            self.end_headers()
            self.wfile.write(b"autre programme")

        def log_message(self, *a):
            pass

    autre = http.server.ThreadingHTTPServer(("127.0.0.1", lancement.port), Autre)
    threading.Thread(target=autre.serve_forever, daemon=True).start()
    occupes = []
    for port in range(lancement.port + 1, lancement.port + 20):
        occupes.append(socket.socket())
        occupes[-1].bind(("127.0.0.1", port))
        occupes[-1].listen()
    try:
        try:
            lancement.module.main()
        except SystemExit:
            pass
        mauvaise = f"http://127.0.0.1:{lancement.port}/"
        assert mauvaise not in lancement.fenetres, "B79 : fenêtre ouverte sur la page d'un autre programme, sans erreur"
    finally:
        autre.shutdown()
        autre.server_close()
        for s in occupes:
            s.close()


@bug("B80 un config.json illisible ou un port invalide empêche l'app de s'ouvrir")
@pytest.mark.parametrize("contenu", ["", '{"port": 8765', '{"port": "abc"}', '{"port": 70000}', '{"port": null}'])
def test_b80_config_invalide_au_lancement(cfg, lancement, contenu):
    cfg.module.CONFIG_PATH.write_text(contenu, "utf-8")
    erreur = None
    try:
        lancement.module.main()
    except Exception as e:
        erreur = f"{e.__class__.__name__} : {e}"
    assert erreur is None and lancement.fenetres, f"B80 : config.json = {contenu!r} : aucune fenêtre, {erreur}"


@bug("B81 le navigateur n'a que 60 s pour s'ouvrir au lieu des 180 s prévues")
def test_b81_premiere_attente(lancement, monkeypatch):
    from prospection import web

    if hasattr(web, "_last_ping"):
        monkeypatch.setitem(web._last_ping, "t", 0.0)  # état d'un processus neuf
    durees = []
    vraie_attente = web.wait_for_window_closed

    def attente(*a, **k):
        with monkeypatch.context() as m:
            h = Horloge(m)
            vraie_attente(*a, **k)
            durees.append(h.ecoule)

    monkeypatch.setattr(web, "wait_for_window_closed", attente)
    monkeypatch.setattr(sys, "argv", ["app.py", "--navigateur"])
    lancement.module.main()  # le navigateur est lent : aucune page ne se charge
    assert lancement.navigateur and durees, "l'app n'a pas attendu le navigateur"
    assert durees[0] >= 175, f"B81 : app arrêtée {durees[0]:.0f} s après le lancement, avant l'ouverture du navigateur"
