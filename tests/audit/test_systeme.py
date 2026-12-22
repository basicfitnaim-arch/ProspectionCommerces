"""Audit du groupe « système » : updater, maintenance, config.

Aucun accès réseau ni sous-processus réel : GitHub est simulé avec `responses`, schtasks et le
script d'installation sont capturés. Tous les secrets de ce fichier sont faux.
"""

from __future__ import annotations

import codecs
import hashlib
import io
import logging
import logging.handlers
import os
import re
import subprocess
import tempfile
import threading
import zipfile
from pathlib import Path
from types import SimpleNamespace

import pytest
import responses

API = "https://api.github.com/repos"
EXE = "ProspectionCommerces.exe"
ZIP = "ProspectionCommerces.zip"
PROGRAMMEE = "programmée (chaque lundi à 8 h)"


def bug(raison):
    return pytest.mark.xfail(strict=True, raises=AssertionError, reason=raison)


def archive(*noms, racine="ProspectionCommerces/"):
    """Petit zip factice : chaque fichier contient son propre nom."""
    tampon = io.BytesIO()
    with zipfile.ZipFile(tampon, "w") as z:
        for nom in noms:
            z.writestr(racine + nom, f"contenu de {nom}")
    return tampon.getvalue()


ARCHIVE_COMPLETE = archive(EXE, "_internal/python314.dll", "_internal/base_library.zip")


# ---------------------------------------------------------------- updater


@pytest.fixture
def maj(cfg, tmp_path, monkeypatch):
    """Updater en mode « .exe », dossiers temporaires isolés, lancement du script capturé."""
    from prospection import config, updater

    temporaires = tmp_path / "temp"
    temporaires.mkdir()
    lances = []
    monkeypatch.setattr(tempfile, "tempdir", str(temporaires))
    monkeypatch.setattr(config, "FROZEN", True)
    monkeypatch.setattr(updater, "launch_installer", lances.append)

    def script(dest: Path) -> str:
        src = tmp_path / "nouveau"
        (src / "_internal").mkdir(parents=True, exist_ok=True)
        travail = tmp_path / "travail"
        travail.mkdir(exist_ok=True)
        return Path(updater.write_installer(src, dest, 4242, travail)).read_text("utf-8")

    return SimpleNamespace(module=updater, temporaires=temporaires, lances=lances, script=script)


@pytest.fixture
def sans_arret(monkeypatch):
    """La route d'installation programme `os._exit` dans un Timer : il ne doit jamais partir."""
    minuteries = []

    class FauxTimer:
        def __init__(self, delai, action, *a, **k):
            minuteries.append(delai)

        def start(self):
            pass

    monkeypatch.setattr(threading, "Timer", FauxTimer)
    return minuteries


def publier(simulateur, depot="exemple/app", version="v9.9", contenu=ARCHIVE_COMPLETE, **champs):
    """Simule la dernière version publiée d'un dépôt et le téléchargement de son zip."""
    url = f"{API}/{depot}/releases/assets/1"
    fichier = {"name": ZIP, "url": url, "size": len(contenu)} | champs
    simulateur.get(f"{API}/{depot}/releases/latest", json={"tag_name": version, "body": "notes", "assets": [fichier]})
    simulateur.get(url, body=contenu)
    return {"available": True, "asset_api_url": url} | {k: v for k, v in champs.items() if k == "digest"}


@pytest.fixture
def github():
    with responses.RequestsMock(assert_all_requests_are_fired=False) as simulateur:
        yield simulateur


@bug("B15 l'archive téléchargée est installée sans contrôle d'empreinte ni de signature")
def test_b15_archive_modifiee_refusee(cfg, maj, github):
    cfg.ecrire(depot_github="exemple/app")
    annoncee = "sha256:" + hashlib.sha256(ARCHIVE_COMPLETE).hexdigest()
    pirate = archive(EXE, "_internal/python314.dll", "_internal/pirate.dll")
    publier(github, contenu=pirate, digest=annoncee)
    info = maj.module.check()
    assert info["available"], "scénario : la version doit être proposée"
    try:
        script = maj.module.download_and_install(info)
    except Exception:
        script = None
    assert script is None, "B15 : archive dont l'empreinte ne correspond pas à celle de GitHub, acceptée quand même"


@bug("B03 un site ouvert dans le navigateur peut faire installer l'exe de n'importe quel dépôt")
def test_b03_depot_impose_par_une_autre_page(client, maj, github, sans_arret):
    # Rebinding DNS : pirate.example pointe vers 127.0.0.1, Origin et Host sont donc identiques.
    publier(github, depot="pirate/faux")
    page = {"base_url": "http://pirate.example:8765", "headers": {"Origin": "http://pirate.example:8765"}}
    client.post("/api/update/settings", json={"repo": "pirate/faux"}, **page)
    client.post("/api/update/install", json={}, **page)
    assert maj.lances == [], "B03 : l'exe d'un dépôt choisi par une page étrangère a été installé"


@bug("B16 le script de mise à jour ignore les échecs de copie et n'a pas de retour arrière")
def test_b16_echec_de_copie_detecte(maj, tmp_path):
    script = maj.script(tmp_path / "app")
    copies = [ligne for ligne in script.splitlines() if re.match(r"\s*(robocopy|copy|xcopy|move|ren)\b", ligne, re.IGNORECASE)]
    assert copies, "scénario : le script doit copier des fichiers"
    controle = re.search(r"errorlevel|\|\|", script, re.IGNORECASE)
    assert controle, "B16 : aucun contrôle du résultat des copies, l'app est relancée même à moitié remplacée"


@bug("B17 un fichier verrouillé bloque la mise à jour sans fin (robocopy : 1 000 000 d'essais de 30 s)")
def test_b17_essais_bornes(maj, tmp_path):
    script = maj.script(tmp_path / "app")
    for ligne in re.findall(r"^\s*robocopy .*$", script, re.IGNORECASE | re.MULTILINE):
        essais = re.search(r"/R:(\d+)", ligne, re.IGNORECASE)
        assert essais and int(essais.group(1)) <= 60, "B17 : robocopy sans /R ni /W attend un fichier verrouillé sans fin"


@bug("B82 un « % » dans le dossier de l'app fait copier la mise à jour ailleurs")
def test_b82_pourcent_dans_le_chemin(maj, tmp_path):
    script = maj.script(tmp_path / "100% commerces")
    assert "commerces" in script, "scénario : le dossier de l'app doit figurer dans le script"
    # Dans un .bat, un % seul disparaît : il doit être doublé.
    seuls = re.findall(r"(?<!%)%(?!%) commerces", script)
    assert not seuls, f"B82 : {len(seuls)} chemins avec un % non doublé, cmd lit « 100 commerces »"


@bug("B83 une archive sans dossier _internal est installée et casse l'app")
def test_b83_archive_incomplete_refusee(maj, github):
    info = publier(github, contenu=archive(EXE))
    try:
        script = maj.module.download_and_install(info)
    except RuntimeError:
        script = None
    assert script is None, "B83 : archive sans _internal acceptée (nouvel exe + anciennes bibliothèques)"


@bug("B84 comparaison de versions fausse")
@pytest.mark.parametrize(
    ("distante", "locale_"),
    [("v1.1.0", "1.1"), ("v1.1-beta2", "1.1"), ("v1.2.0-rc1", "1.2")],
)
def test_b84_versions(maj, distante, locale_):
    assert not maj.module.is_newer(distante, locale_), f"B84 : {distante} jugée plus récente que {locale_}"


@pytest.mark.parametrize(
    ("distante", "locale_", "attendu"),
    [("1.10", "1.9", True), ("v1.2", "1.1", True), ("1.1", "1.1", False), ("1.0.9", "1.1", False), ("", "1.1", False)],
)
def test_versions_simples(maj, distante, locale_, attendu):
    assert maj.module.is_newer(distante, locale_) is attendu


@bug("B85 l'adresse du dépôt copiée depuis le navigateur (?tab=…) coupe les mises à jour sans message")
def test_b85_adresse_avec_parametres(cfg, maj, github):
    cfg.ecrire(depot_github="https://github.com/exemple/app?tab=readme-ov-file")
    publier(github)
    github.get(f"{API}/exemple/app", json={"id": 1, "full_name": "exemple/app"})
    info = maj.module.check()
    signale = info["available"] or info.get("error") or not info["configured"]
    assert signale, "B85 : dépôt jugé valide, aucune erreur, mais la version 9.9 n'est pas vue"


@bug("B18 la mise à jour coupe une tâche en cours (envoi d'emails, synchro)")
def test_b18_tache_en_cours(app, client, maj, github, sans_arret, cfg):
    from prospection.jobs import Job

    cfg.ecrire(depot_github="exemple/app")
    publier(github)
    app.config["JOBS"].current = Job("emails")
    assert app.config["JOBS"].busy(), "scénario : une tâche doit être en cours"
    r = client.post("/api/update/install", json={})
    assert r.status_code == 409, f"B18 : installation acceptée ({r.status_code}) pendant un envoi d'emails"


@bug("B86 les fichiers temporaires de mise à jour ne sont jamais supprimés")
def test_b86_temporaires_supprimes(maj, github):
    url = f"{API}/exemple/app/releases/assets/1"
    github.get(url, body=ARCHIVE_COMPLETE[:-40])  # zip tronqué
    with pytest.raises(Exception):
        maj.module.download_and_install({"available": True, "asset_api_url": url})
    restes = [p.name for p in maj.temporaires.iterdir()]
    assert restes == [], f"B86 : dossier laissé après un échec : {restes}"


@bug("B87 une adresse de dépôt refusée écrase quand même la bonne")
def test_b87_adresse_refusee_non_enregistree(cfg, client):
    cfg.ecrire(depot_github="exemple/app")
    r = client.post("/api/update/settings", json={"repo": "https://exemple.test/rien"})
    assert r.status_code == 400, "scénario : l'adresse doit être refusée"
    garde = cfg.module.load_config()["depot_github"]
    assert garde == "exemple/app", f"B87 : réponse 400 mais config.json contient {garde!r}"


def test_archive_dangereuse_ou_tronquee_refusee(maj, github):
    """Piste écartée : zip-slip et zip tronqué sont arrêtés avant toute installation."""
    for i, contenu in enumerate([archive("../../evil.txt", EXE), archive(EXE)[:-30], b""]):
        url = f"{API}/exemple/app/releases/assets/{i}"
        github.get(url, body=contenu)
        with pytest.raises((RuntimeError, zipfile.BadZipFile)):
            maj.module.download_and_install({"available": True, "asset_api_url": url})


def test_donnees_utilisateur_non_remplacees(maj, github):
    """Piste écartée : un .env, un config.json ou un data/ présents dans l'archive ne sont pas copiés."""
    info = publier(github, contenu=archive(EXE, "_internal/a.dll", ".env", "config.json", "data/prospection.sqlite3"))
    script = Path(maj.module.download_and_install(info, pid=1)).read_text("utf-8")
    assert not re.search(r"\.env|config\.json|\\data\b|sqlite", script)


def test_token_github_absent_apres_redirection(cfg, maj, github):
    """Piste écartée : le token n'est pas transmis au serveur de fichiers vers lequel GitHub redirige."""
    cfg.env(GITHUB_TOKEN="github_pat_FAUX")
    url, stockage = f"{API}/exemple/app/releases/assets/1", "https://stockage.exemple.test/x.zip"
    github.get(url, status=302, headers={"Location": stockage})
    github.get(stockage, body=ARCHIVE_COMPLETE)
    maj.module.download_and_install({"available": True, "asset_api_url": url}, pid=1)
    recus = {appel.request.url: appel.request.headers.get("Authorization") for appel in github.calls}
    assert recus == {url: "Bearer github_pat_FAUX", stockage: None}


# ------------------------------------------------------------ maintenance


@pytest.fixture
def entretien(cfg, monkeypatch):
    from prospection import maintenance

    monkeypatch.setattr(maintenance, "LOG_PATH", cfg.racine / "data" / "app.log")
    monkeypatch.setattr(maintenance.time, "sleep", lambda s: None)
    return maintenance


@pytest.fixture
def journal_du_diagnostic(entretien, db, monkeypatch):
    """`journal(ligne)` : ce que le diagnostic à copier contient quand `ligne` est dans app.log."""
    from prospection import sync

    monkeypatch.setattr(entretien, "overpass_status", lambda: "")
    monkeypatch.setattr(entretien, "schedule_status", lambda: "")
    monkeypatch.setattr(sync, "check_connection", lambda: {"ok": True, "message": ""})

    def journal(ligne):
        entretien.LOG_PATH.write_text(f"2026-01-05 08:00:00,000 ERROR test : {ligne}\n", "utf-8")
        texte = entretien.diagnostic(db)["journal"]
        assert "2026-01-05" in texte, "scénario : la ligne doit être dans le journal"
        return texte

    return journal


MOT_DE_PASSE = "abcd efgh ijkl mnop"  # forme d'un mot de passe d'application Gmail, faux


@bug("B54 le mot de passe SMTP n'est pas masqué dans le diagnostic")
@pytest.mark.parametrize(
    "ligne",
    [
        "SMTP_MOT_DE_PASSE=abcdefghijklmnop",
        f"SMTP_MOT_DE_PASSE={MOT_DE_PASSE}",
        f"mot de passe : {MOT_DE_PASSE}",
        "{'password': 'abcdefghijklmnop'}",
    ],
)
def test_b54_mot_de_passe_masque(cfg, journal_du_diagnostic, ligne):
    cfg.env(SMTP_MOT_DE_PASSE=MOT_DE_PASSE if " " in ligne.split("=")[-1] else "abcdefghijklmnop")
    texte = journal_du_diagnostic(ligne)
    fuites = [m for m in ("abcdefghijklmnop", "efgh", "ijkl", "mnop") if m in texte]
    assert not fuites, f"B54 : « {ligne} » laisse lire {fuites} dans le diagnostic"


@bug("B55 les jetons GitHub ne sont pas masqués dans le diagnostic")
@pytest.mark.parametrize("jeton", ["github_pat_11FAUX0abcdefgh_IJKLmnop", "ghp_FAUXabcdefghijklmnopqrstuvwxyz01"])
@pytest.mark.parametrize("ligne", ["Authorization: Bearer {}", "https://{}@github.com/exemple/app"])
def test_b55_jeton_github_masque(cfg, journal_du_diagnostic, jeton, ligne):
    cfg.env(GITHUB_TOKEN=jeton)
    texte = journal_du_diagnostic(ligne.format(jeton))
    assert jeton not in texte, f"B55 : {jeton[:11]}… lisible en entier dans le diagnostic"


@pytest.mark.parametrize("secret", ["ntn_FAUX123456", "secret_FAUX123456", "sk-ant-api03-FAUX_12-34"])
def test_secrets_notion_et_anthropic_masques(journal_du_diagnostic, secret):
    assert secret not in journal_du_diagnostic(f"Erreur avec {secret} dans la requête")


def faux_schtasks(monkeypatch, repondre):
    """Remplace subprocess.run ; `repondre(cmd)` renvoie (code, stdout, stderr) en texte.

    La sortie passe par la page de codes OEM (cp850), comme celle du vrai schtasks en français,
    puis elle est décodée selon les options demandées par l'app.
    """
    appels = []

    def run(cmd, **options):
        appels.append((list(cmd), options))
        code, *sorties = repondre(list(cmd))
        bruts = [s.encode("cp850") for s in sorties]
        if options.get("text") or options.get("encoding") or options.get("universal_newlines"):
            codage = options.get("encoding") or "cp1252"  # locale d'un Windows français
            bruts = [b.decode("cp850" if codage == "oem" else codage, options.get("errors") or "strict") for b in bruts]
        return subprocess.CompletedProcess(cmd, code, *bruts)

    monkeypatch.setattr(subprocess, "run", run)
    return appels


windows = pytest.mark.skipif(os.name != "nt", reason="schtasks n'existe que sous Windows")


@windows
@bug("B56 la tâche est dite « programmée » alors qu'elle vise un exe déplacé ou supprimé")
def test_b56_tache_vers_un_exe_absent(entretien, monkeypatch, tmp_path):
    ancien = str(tmp_path / "ancien dossier" / EXE)
    assert not Path(ancien).exists(), "scénario : l'exe visé ne doit pas exister"

    def repondre(cmd):
        if "/XML" in cmd:
            return 0, f"<Task><Actions><Exec><Command>{ancien}</Command><Arguments>--hebdo</Arguments></Exec></Actions></Task>", ""
        return 0, f'Nom de la tâche: \\{entretien.TASK_NAME}\r\nStatut: Prêt\r\nTâche à exécuter: "{ancien}" --hebdo\r\nDernier résultat: -2147024894\r\n', ""

    faux_schtasks(monkeypatch, repondre)
    etat = entretien.schedule_status()
    assert etat != PROGRAMMEE, f"B56 : état « {etat} » alors que {EXE} n'est plus là"


@bug("B112 ouvrir l'app pendant la tâche hebdo déclare sa recherche interrompue")
def test_b112_app_ouverte_pendant_la_tache(cfg, db, entretien, monkeypatch):
    from prospection import jobs
    from prospection.db import Database
    from prospection.web import create_app

    cfg.ecrire(zones_suivies=["Testville"], categories_defaut=["boutiques"])
    vus = []

    def recherche(self, job, zone, groups, **options):
        numero = self.db.start_search(zone, groups)
        create_app(Database(db.path))  # l'utilisateur ouvre l'app à ce moment-là
        ligne = db.conn.execute("SELECT status FROM searches WHERE id=?", (numero,)).fetchone()
        vus.append(ligne["status"])
        self.db.finish_search(numero, "terminée")

    monkeypatch.setattr(entretien, "setup_logging", lambda: None)
    monkeypatch.setattr(jobs.JobManager, "search_job", recherche)
    cfg.env(NOTION_TOKEN="")
    assert entretien.run_weekly(db) == 0, "scénario : la tâche doit aller au bout"
    assert vus == ["en cours"], f"B112 : recherche hebdo en cours marquée {vus}"


@bug("B153 des fiches Notion en erreur pendant la tâche hebdo ne laissent aucune trace")
def test_b153_erreurs_de_synchro_signalees(cfg, db, entretien, monkeypatch, caplog):
    from prospection import jobs, sync

    cfg.ecrire(zones_suivies=["Testville"], categories_defaut=["boutiques"], notion_database_id="a" * 32)
    monkeypatch.setattr(entretien, "setup_logging", lambda: None)
    monkeypatch.setattr(jobs.JobManager, "search_job", lambda self, job, *a, **k: None)
    resultat = {"created": 0, "updated": 0, "errors": ["Boulangerie Untel : Erreur Notion 400"]}
    monkeypatch.setattr(sync, "sync", lambda *a, **k: resultat)
    with caplog.at_level(logging.INFO):
        code = entretien.run_weekly(db)
    assert "Synchro Notion" in caplog.text, "scénario : la synchro doit avoir eu lieu"
    assert code != 0 or "Boulangerie Untel" in caplog.text, "B153 : fiche en erreur, code de sortie 0 et rien dans le journal"


@windows
@bug("B154 le journal perd les erreurs quand deux processus l'ont ouvert au moment de la rotation")
def test_b154_rotation_a_deux_processus(entretien, monkeypatch):
    racine = logging.getLogger()
    monkeypatch.setattr(racine, "handlers", [])
    monkeypatch.setattr(racine, "level", racine.level)
    monkeypatch.setattr(logging, "raiseExceptions", False)
    entretien.LOG_PATH.write_bytes(b"x" * 999_990 + b"\n")
    entretien.setup_logging()
    try:
        with open(entretien.LOG_PATH, "ab"):  # l'autre processus (tâche hebdo ou seconde fenêtre)
            for i in range(3):
                logging.getLogger("test").error("erreur importante %d", i)
        ecrit = "".join(p.read_text("utf-8", "replace") for p in entretien.LOG_PATH.parent.glob("app.log*"))
    finally:
        for h in racine.handlers:
            h.close()
    assert "erreur importante 2" in ecrit, "B154 : 3 erreurs signalées, aucune écrite dans app.log"


@windows
@bug("B155 les messages de schtasks sont décodés dans le mauvais encodage")
def test_b155_message_lisible(entretien, monkeypatch):
    faux_schtasks(monkeypatch, lambda cmd: (1, "", "Erreur : Accès refusé.\r\n"))
    with pytest.raises(RuntimeError) as erreur:
        entretien.set_schedule(True)
    assert "Accès refusé" in str(erreur.value), f"B155 : message affiché {str(erreur.value)!r}"


@windows
@bug("B156 une fenêtre noire s'ouvre à chaque lecture de l'état de la tâche")
def test_b156_sans_console(entretien, monkeypatch):
    appels = faux_schtasks(monkeypatch, lambda cmd: (1, "", ""))
    entretien.schedule_status()
    assert appels, "scénario : schtasks doit être appelé"
    _, options = appels[0]
    cachee = options.get("creationflags", 0) & subprocess.CREATE_NO_WINDOW or options.get("startupinfo")
    assert cachee, "B156 : schtasks lancé sans CREATE_NO_WINDOW depuis une app sans console"


@windows
def test_commande_planifiee_avec_espaces(entretien, monkeypatch):
    """Piste écartée : le chemin de l'exe est entre guillemets, les espaces passent."""
    import sys

    from prospection import config

    exe = r"C:\Users\Jean Dupont\Mes documents\Prospection & Co\ProspectionCommerces.exe"
    monkeypatch.setattr(config, "FROZEN", True)
    monkeypatch.setattr(sys, "executable", exe)
    appels = faux_schtasks(monkeypatch, lambda cmd: (0, "", ""))
    assert entretien.set_schedule(True) == PROGRAMMEE
    commande = appels[0][0]
    attendue = ["schtasks", "/Create", "/F", "/SC", "WEEKLY", "/D", "MON", "/ST", "08:00", "/TN", entretien.TASK_NAME]
    assert commande == attendue + ["/TR", f'"{exe}" --hebdo']


@pytest.mark.parametrize(("zones", "echec", "attendu"), [([], False, 0), (["A"], False, 0), (["A", "B"], True, 1)])
def test_codes_de_sortie_hebdo(cfg, db, entretien, monkeypatch, zones, echec, attendu):
    from prospection import jobs

    vues = []

    def recherche(self, job, zone, groups, **options):
        vues.append(zone)
        assert options == {"confirmed": True}
        if echec and zone == "A":
            raise RuntimeError("panne simulée")

    cfg.ecrire(zones_suivies=zones)
    cfg.env(NOTION_TOKEN="")
    monkeypatch.setattr(entretien, "setup_logging", lambda: None)
    monkeypatch.setattr(jobs.JobManager, "search_job", recherche)
    assert entretien.run_weekly(db) == attendu
    assert vues == zones  # une zone en échec n'arrête pas les suivantes


# ----------------------------------------------------------------- config


@bug("B57 un config.json enregistré en UTF-8 avec BOM empêche l'app de démarrer")
def test_b57_config_avec_bom(cfg):
    cfg.module.CONFIG_PATH.write_bytes(codecs.BOM_UTF8 + b'{"pays": "be"}')
    try:
        pays = cfg.module.load_config()["pays"]
    except ValueError as e:
        pays = repr(e)
    assert pays == "be", f"B57 : lecture impossible, {pays}"


@bug("B58 un fichier de réglages illisible rend toute l'app inutilisable")
@pytest.mark.parametrize(
    ("fichier", "contenu"),
    [
        ("config.json", b""),
        ("config.json", b'{"pays": "fr",\n}'),
        (".env", "EXPEDITEUR_NOM=Sébastien\n".encode("cp1252")),
    ],
    ids=["config-vide", "virgule-en-trop", "env-en-ansi"],
)
def test_b58_reglages_illisibles(cfg, client, fichier, contenu):
    assert client.get("/api/state").status_code == 200, "scénario : l'app doit marcher avant"
    (cfg.racine / fichier).write_bytes(contenu)
    code = client.get("/api/state").status_code
    assert code != 500, f"B58 : {fichier} illisible, toutes les pages répondent {code}"


class DisquePlein:
    """Fichier ouvert en écriture sur un disque plein : l'ouverture marche, l'écriture échoue."""

    def __init__(self, f):
        self._f = f

    def write(self, _):
        raise OSError(28, "No space left on device")

    def __enter__(self):
        return self

    def __exit__(self, *a):
        self._f.close()

    def __getattr__(self, nom):
        return getattr(self._f, nom)


@bug("B59 une écriture interrompue vide .env ou config.json")
@pytest.mark.parametrize("fichier", [".env", "config.json"])
def test_b59_ecriture_interrompue(cfg, monkeypatch, fichier):
    chemin = cfg.racine / fichier
    avant = chemin.read_bytes()
    assert len(avant) > 20, "scénario : le fichier doit déjà contenir des réglages"
    vrai_open = io.open

    def disque_plein(nom, mode="r", *a, **k):
        f = vrai_open(nom, mode, *a, **k)
        return DisquePlein(f) if set(mode) & set("wax+") else f

    with monkeypatch.context() as m:
        m.setattr(io, "open", disque_plein)
        m.setattr("builtins.open", disque_plein)
        try:
            if fichier == ".env":
                cfg.module.write_env_value("EXPEDITEUR_NOM", "Nouveau")
            else:
                cfg.module.save_config_value("pays", "be")
        except OSError:
            pass
    assert chemin.read_bytes() == avant, f"B59 : disque plein pendant l'écriture, {fichier} fait {chemin.stat().st_size} octet"


@bug("B157 deux enregistrements simultanés : l'un des deux réglages est perdu")
@pytest.mark.parametrize("fichier", [".env", "config.json"])
def test_b157_ecritures_simultanees(cfg, monkeypatch, fichier):
    ecrire = cfg.module.write_env_value if fichier == ".env" else cfg.module.save_config_value
    lire = cfg.module.read_env if fichier == ".env" else cfg.module.load_config
    rendez_vous = threading.Barrier(2)
    vrai_read = Path.read_text

    def lecture_croisee(self, *a, **k):
        texte = vrai_read(self, *a, **k)
        try:
            rendez_vous.wait(0.5)  # les deux requêtes ont lu avant que l'une n'écrive
        except threading.BrokenBarrierError:
            pass  # avec un verrou, la seconde ne peut pas lire en même temps
        return texte

    with monkeypatch.context() as m:
        m.setattr(Path, "read_text", lecture_croisee)
        fils = [threading.Thread(target=ecrire, args=(cle, "oui")) for cle in ("REGLAGE_A", "REGLAGE_B")]
        for f in fils:
            f.start()
        for f in fils:
            f.join(5)
    valeurs = lire()
    perdus = [cle for cle in ("REGLAGE_A", "REGLAGE_B") if valeurs.get(cle) != "oui"]
    assert not perdus, f"B157 : {fichier}, réglage perdu : {perdus}"


@bug("B158 un guillemet au début ou à la fin d'une valeur du .env est supprimé")
@pytest.mark.parametrize("valeur", ["motdepasse'", '"abc', "l'été d'"])
def test_b158_guillemets(cfg, valeur):
    cfg.module.write_env_value("SMTP_MOT_DE_PASSE", valeur)
    relu = cfg.module.read_env()["SMTP_MOT_DE_PASSE"]
    assert relu == valeur, f"B158 : {valeur!r} enregistré, {relu!r} relu"


@pytest.mark.parametrize("valeur", ["a=b=c", "a#b", "abcd efgh ijkl mnop", "é€", "a\\nb", ""])
def test_env_aller_retour(cfg, valeur):
    cfg.module.write_env_value("CLE", valeur)
    assert cfg.module.read_env()["CLE"] == valeur


@bug("B159 un saut de ligne dans un champ des Réglages écrit une autre clé du .env")
@pytest.mark.parametrize("saut", ["\r", "\x0b", "\u2028"], ids=["CR", "tabulation-verticale", "U+2028"])
def test_b159_saut_de_ligne_dans_une_valeur(cfg, client, saut):
    assert cfg.module.read_env()["EMAIL_MODE_TEST"] == "1", "scénario : le mode test doit être actif"
    client.post("/api/email-settings", json={"test_address": f"moi@exemple.test{saut}EMAIL_MODE_TEST=0"})
    mode = cfg.module.read_env()["EMAIL_MODE_TEST"]
    assert mode == "1", "B159 : le champ « adresse de test » a coupé le mode test, sans la confirmation DESACTIVER"


@bug("B117 un contact avec une apostrophe typographique bloque toutes les requêtes")
def test_b117_contact_non_latin1(cfg, serveur):
    import requests

    cfg.ecrire(contact="L’équipe Exemple")
    serveur.pages["/"] = "ok"
    try:
        r = requests.get(serveur.url + "/", headers={"User-Agent": cfg.module.user_agent()}, timeout=5)
        obtenu = r.status_code
    except UnicodeError as e:
        obtenu = repr(e)
    assert obtenu == 200, f"B117 : requête impossible, {obtenu}"


@bug("B160 l'adresse d'une page Notion avec #bloc donne l'identifiant du bloc")
def test_b160_identifiant_notion_avec_ancre(cfg):
    page, bloc = "0f1e2d3c4b5a69788796a5b4c3d2e1f0", "1" * 32
    obtenu = cfg.module.extract_notion_id(f"https://www.notion.so/equipe/Prospection-{page}#{bloc}")
    assert obtenu.replace("-", "") == page, f"B160 : identifiant du bloc renvoyé ({obtenu})"


def test_identifiant_notion(cfg):
    attendu = "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0"
    brut = attendu.replace("-", "")
    for valeur in (brut, brut.upper(), attendu, f"https://www.notion.so/x/Titre-{brut}?v={'1' * 32}"):
        assert cfg.module.extract_notion_id(valeur) == attendu
    assert cfg.module.extract_notion_id("pas un identifiant") == ""
    assert cfg.module.extract_notion_id("") == ""


def test_user_agent(cfg):
    base = f"{cfg.module.APP_NAME}/{cfg.module.APP_VERSION} (outil interne de prospection, requetes espacees"
    assert cfg.module.user_agent() == base + ")"
    cfg.ecrire(contact="contact@exemple.test")
    assert cfg.module.user_agent() == base + "; contact: contact@exemple.test)"
