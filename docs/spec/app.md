# `app` : lancement et arrêt

## Rôle

Point d'entrée de l'exe. Prépare le dossier, démarre le serveur local, ouvre la fenêtre, arrête tout quand la fenêtre se ferme.
Un seul processus : serveur, tâche de fond et fenêtre vivent et meurent ensemble.

Dépendances : `config`, `maintenance`, `db`, `web`, un serveur HTTP (waitress, 8 fils), WebView2 par pywebview.

## Constantes

| Nom | Valeur |
|---|---|
| Titre de la fenêtre | `Prospection commerces — Atelier Exemple` |
| Port préféré | réglage `port` de `config.json`, 8765 par défaut |
| Ports essayés | 20, à partir du port préféré |
| Adresse d'écoute | `127.0.0.1`, jamais une autre |
| Fichier d'instance | `data/instance.txt` : le port, en texte, sans retour à la ligne |
| Sauvegardes | `data/sauvegardes`, 5 gardées |
| Profil de la fenêtre | `data/fenetre` (WebView2), `data/edge-profil` (repli Edge) |

## Options de ligne de commande

Cherchées n'importe où dans les arguments. Une option inconnue est ignorée.

| Option | Effet |
|---|---|
| aucune | fenêtre native |
| `--navigateur` | ouvre le navigateur par défaut au lieu de la fenêtre |
| `--no-browser` | serveur seul : affiche `Serveur de l'app : http://127.0.0.1:<port>/` et tourne jusqu'à ce qu'on l'arrête. Ne cherche pas d'app déjà ouverte, n'écrit pas `instance.txt` |
| `--hebdo` | tâche hebdomadaire sans fenêtre ni serveur, puis fin avec son code de sortie (voir `maintenance.md`). Prioritaire sur les autres |

## Démarrage, pas à pas

1. Remplace les sorties standard absentes (exe sans console) par un puits.
2. Crée les fichiers utilisateur manquants (`config.md`), ouvre le journal, y écrit `Démarrage de l'app <version> (exe : <True|False>)`.
3. `--hebdo` : lance la tâche et quitte.
4. Lit le port préféré.
5. Sauf `--no-browser` : cherche une app déjà ouverte (ci-dessous). Si elle existe, ouvre une fenêtre dessus, ou le navigateur si la fenêtre est
   impossible, puis quitte quand cette fenêtre se ferme. Pas de deuxième serveur. `--navigateur` n'est pas regardé dans ce cas.
6. Choisit un port.
7. Ouvre la base, puis fait la sauvegarde. Un échec de sauvegarde est journalisé (`Sauvegarde de la base impossible : <erreur>`) et n'arrête rien.
8. Crée l'application web avec reprise des analyses interrompues (`web.md`).
9. `--no-browser` : sert les requêtes, fin.
10. Lance le serveur dans un fil, attend qu'il réponde, écrit `instance.txt` (échec ignoré).
11. Ouvre la fenêtre et attend sa fermeture.
12. Supprime `instance.txt` (échec ignoré) et arrête le processus tout de suite, code 0, sans attendre les tâches.

### Chercher une app déjà ouverte

Lit `instance.txt`. Absent, vide ou non numérique → aucune. Sinon `GET http://127.0.0.1:<port>/api/ping`, délai 1 s. L'app est reconnue si la réponse est
un succès et si `app` vaut `ProspectionCommerces`. Toute erreur → aucune. Un fichier périmé (après un arrêt brutal) est donc sans effet.

Une réponse JSON qui n'est pas un objet fait planter le lancement aujourd'hui ; voulu : aucune app.

### Choisir un port

Essaie d'ouvrir `127.0.0.1:<port>` pour chaque port, garde le premier libre, puis **referme** la socket. Si les 20 sont pris, renvoie le port
préféré, donc occupé [B79](../audit/BUGS.md#b79). Le serveur rouvre le port plus tard, avec `SO_REUSEADDR` : sous Windows, deux serveurs peuvent alors
partager le même port, et seul le premier reçoit les requêtes [B77](../audit/BUGS.md#b77).

### Attendre le serveur

`GET /api/ping` toutes les 0,2 s, délai 1 s par essai, 20 s au total. N'importe quelle réponse de succès suffit, même d'un autre programme.
Passé 20 s, continue sans rien signaler.

## Fenêtre

| Réglage | Valeur |
|---|---|
| Taille | 1400 × 900, minimum 1000 × 650 |
| Texte sélectionnable | oui |
| Téléchargements | permis (export CSV) |
| Liens externes et `target="_blank"` | ouverts dans le navigateur par défaut, `/tournee` compris |
| Mode privé | non : cookies et stockage local gardés dans `data/fenetre` |

La fenêtre se ferme → l'app s'arrête.

### Repli

Si la fenêtre native échoue (journal : `pywebview indisponible` ou `Fenêtre native impossible, repli sur Edge`) :

1. Cherche `msedge` dans le PATH, puis `Microsoft\Edge\Application\msedge.exe` sous `ProgramFiles(x86)`, puis `ProgramFiles`.
2. Trouvé : `msedge --app=<url> --user-data-dir=<data/edge-profil> --window-size=1400,900`.
3. Sinon : navigateur par défaut.
4. Attend la fermeture par le signal de vie.

En Rust : si WebView2 manque, le dire à l'utilisateur, puis utiliser le même repli.

### Signal de vie (repli et `--navigateur`)

La page appelle `/api/ping` au chargement puis toutes les 15 s. Le lanceur :

1. attend le premier signal, 180 s au plus, en regardant chaque seconde ;
2. puis s'arrête quand le dernier signal date de 60 s ou plus, en regardant toutes les 2 s.

Trois défauts :

- `/api/ping` sert aussi au lanceur pour attendre le serveur. Cet appel compte comme premier signal, donc le navigateur n'a que 60 s pour s'ouvrir [B81](../audit/BUGS.md#b81).
- Un onglet caché depuis 5 minutes n'émet plus qu'un signal par minute, pile la limite [B78](../audit/BUGS.md#b78).
- Après une veille du PC, l'heure a sauté : l'app peut s'arrêter avant le premier signal de la page [B78](../audit/BUGS.md#b78).

## Comportement voulu en Rust

| Sujet | Règle |
|---|---|
| Une seule app par dossier | Prendre un verrou (mutex nommé d'après le dossier, ou fichier verrouillé) **avant** d'ouvrir la base. Verrou pris : attendre `instance.txt` et le ping jusqu'à 20 s, puis montrer la fenêtre existante [B77](../audit/BUGS.md#b77) |
| Deuxième lancement | Demander à l'app ouverte de mettre sa fenêtre au premier plan, puis quitter. Pas de deuxième fenêtre dépendante de la première [B14](../audit/BUGS.md#b14) |
| Port | Ouvrir la socket une fois, en mode exclusif (`SO_EXCLUSIVEADDRUSE`), et la **garder** pour le serveur. 20 ports pris : laisser Windows en choisir un (port 0) [B79](../audit/BUGS.md#b79) |
| Port invalide, `config.json` illisible | Prendre 8765 ou les valeurs par défaut, ouvrir l'app et afficher un message [B80](../audit/BUGS.md#b80), [B57](../audit/BUGS.md#b57), [B58](../audit/BUGS.md#b58) |
| Serveur prêt | Vérifier que la réponse vient de cette app et de ce processus. Échec : message d'erreur, pas de fenêtre blanche |
| Erreur au démarrage | Toujours une boîte de message avec la cause et le chemin du journal, et la même erreur dans le journal |
| Fermeture pendant une tâche | Demander confirmation : `Une tâche est en cours (<nom>). Fermer quand même ?` Si oui : demander l'annulation, attendre la fin de l'étape (30 s au plus), puis quitter [B13](../audit/BUGS.md#b13) |
| Mise à jour | Même arrêt propre [B18](../audit/BUGS.md#b18) |
| Signal de vie | Route séparée de celle du lanceur, délai de 180 s, horloge qui ne compte pas la veille [B78](../audit/BUGS.md#b78), [B81](../audit/BUGS.md#b81) |

L'arrêt brutal laisse la recherche à l'état `en cours` ; elle passe à `interrompue` au lancement suivant et les sites restants sont analysés.
Pour un envoi d'emails, un message parti mais pas encore enregistré reste un brouillon et peut repartir [B30](../audit/BUGS.md#b30).

## Codes de sortie

| Cas | Code |
|---|---|
| Fermeture normale, ou app déjà ouverte | 0 |
| `--hebdo` | celui de la tâche (`maintenance.md`) |
| Erreur non prévue au démarrage | différent de 0. Le code actuel ne l'écrit pas dans le journal |
