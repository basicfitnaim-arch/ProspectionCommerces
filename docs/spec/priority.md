# priority — ordre de démarchage

## Rôle

Donner à chaque commerce une priorité de 0 à 100 et une raison sur une ligne. Fonction pure : ni réseau, ni base, ni date.

`jobs` la recalcule pour **tous** les commerces à la fin d'une recherche ou d'une analyse, et pour un seul après « Réanalyser ». Le résultat va dans `businesses.priority` et `businesses.priority_reason`, puis dans Notion.

Cas de référence : `tests/fixtures/priorite.json`. Un cas avec une clé `bug` se compare à `attendu_rust`, les autres à `attendu`.

## Entrées

Les champs de la fiche : `site_state`, `score`, `problems`, `phone`, `email`, `gone`, `is_chain`, `brand`, `social`, `category_group`, `website` (voulu, voir plus bas). Un champ absent, NULL ou vide se vaut.

Les textes des états sont dans analyzer.md.

## Calcul

### 1. Cas fermés

Testés dans cet ordre. Le résultat est immédiat : ni contact, ni bonus.

| Condition | Priorité | Raison exacte |
|---|---|---|
| `gone` | 0 | `N'apparaît plus dans OpenStreetMap (fermé ou déplacé ?)` |
| `is_chain` | 2 | `Enseigne nationale ({brand, ou « chaîne »}) : le site est géré par le siège` |

### 2. Base selon l'état du site

| État | Base | Début de la raison |
|---|---|---|
| `Cassé` | 85 | `Site cassé`, puis ` ({libellé court du premier problème})` s'il y en a un |
| `Non vérifiable (à regarder)` | 30 | `Site non vérifiable automatiquement (à regarder à la main)` |
| `Site non trouvé (à vérifier)` avec `social` | 75 | `Pas de site, seulement une page sur les réseaux sociaux` |
| `Site non trouvé (à vérifier)` sans `social` | 70 | `Aucun site trouvé dans OSM (à vérifier)` |
| Aucun état | comme « non trouvé » | idem |
| `Faible` | `arrondi(50 + max(0, 70 − score) × 0,6)` | `Site faible ({score}/100)`, puis ` : ` et les libellés courts des deux premiers problèmes, séparés par `, ` |
| `Correct`, ou tout autre texte | `arrondi((100 − score) × 0,4)` | `Site correct ({score}/100)` |

Score absent : 50 pour `Faible`, 100 pour `Correct`. La partie décimale n'est jamais 0,5 : le mode d'arrondi n'a pas d'effet.

Voulu [B50](../audit/BUGS.md#b50) : aucun état **mais** `website` rempli veut dire « pas encore analysé ». Base 30, raison `Site pas encore analysé`.

Voulu [B142](../audit/BUGS.md#b142) : état `Site non trouvé (à vérifier)` avec `website` rempli veut dire que le site redirige vers un réseau social. Même ligne que `social` : base 75.

### 3. Contact

| Condition | Points | Ajout à la raison |
|---|---|---|
| `phone` rempli | +10 | `téléphone dispo` |
| sinon `email` rempli | +3 | `email seulement` |
| sinon | −15 | `pas de téléphone ni email (passer en boutique)` |

Avec un téléphone, l'email n'est pas mentionné.

### 4. Bonus vitrine

+5 si l'état n'est pas `Correct` et si `category_group` est `boutiques`, `restaurants`, `beaute`, `artisans`, `loisirs` ou `hebergement`. Pas de bonus pour `sante` ni `services`. Le bonus n'apparaît pas dans la raison.

### 5. Résultat

La priorité est ramenée entre 0 et 100. La raison joint ses parties par ` · ` (espace, point médian, espace).

Exemple : état `Faible`, score 60, téléphone, boutique, problèmes HTTPS et mobile. 50 + 10 × 0,6 = 56, + 10, + 5 = **71**.
Raison : `Site faible (60/100) : pas de HTTPS, pas adapté au mobile · téléphone dispo`.

## Libellés courts

Pour une phrase de problème, dans cet ordre :

1. `« © (\d{4}) »` trouvé : `copyright de {année}`.
2. `erreur \((\d{3})` trouvé : `erreur {code}`.
3. Premier texte de ce tableau contenu dans la phrase, majuscules comprises :

| Texte cherché | Libellé | Texte cherché | Libellé |
|---|---|---|---|
| `pas sécurisé` | `pas de HTTPS` | `description` | `pas de description` |
| `certificat` | `certificat invalide` | `cliquable` | `pas de tél. cliquable` |
| `adapté aux téléphones` | `pas adapté au mobile` | `jQuery` | `technique ancienne` |
| `Flash` | `utilise Flash` | `Facebook` | `page Facebook au lieu d'un site` |
| `cadres` | `technique obsolète` | `Instagram` | `page Instagram au lieu d'un site` |
| `adresse gratuite` | `adresse gratuite` | `erreur` | `erreur` |
| `très lent` | `très lent` | `n'existe plus` | `domaine expiré` |
| `est lent` | `lent` | `ne répond pas` | `ne répond pas` |
| `presque pas de texte` | `presque vide` | `injoignable` | `injoignable` |
| `pas de titre` | `pas de titre` | `en construction` | `pas en ligne` |
| | | `boucle` | `redirections infinies` |
| | | `autre domaine` | `redirige ailleurs` |

L'ordre se lit colonne de gauche, puis colonne de droite.

4. Sinon : les 40 premiers caractères de la phrase.

Voulu [B140](../audit/BUGS.md#b140) : chaque phrase de l'analyseur a son libellé, donc plus de texte coupé.

| Phrase | Libellé à ajouter |
|---|---|
| `Aucun lien vers les mentions légales…` | `pas de mentions légales` |
| `Pas de page ni de formulaire de contact…` | `pas de contact` |
| `Ni carte ni réservation en ligne…` | `ni carte ni réservation` |
| `La page d'accueil est très lourde…` | `page très lourde` |
| `L'adresse ne mène pas à une page web…` | `pas une page web` |
| `L'adresse du site indiquée est invalide.` | `adresse invalide` |

Voulu [B141](../audit/BUGS.md#b141) : `Le lien du site indiqué dans les annuaires (OpenStreetMap) mène à une page qui n'existe plus.` donne `lien périmé dans OSM`, pas `domaine expiré`.

En Rust, un code de règle porté par chaque problème évite cette recherche dans le texte.

## Potentiel : une saisie, pas un calcul

Le « Potentiel » n'est **jamais calculé**. C'est l'avis de l'équipe après un contact. Il n'entre pas dans la priorité, et la priorité ne le modifie pas.

### Valeurs et stockage

| Valeur | Couleur dans Notion | Rang de tri |
|---|---|---|
| `Fort` | vert | 3 |
| `Moyen` | jaune | 2 |
| `Faible` | gris | 1 |
| vide | — | 0 |

`Faible` est aussi un état du site : ne pas confondre les deux champs.

| Colonne de `businesses` | Contenu |
|---|---|
| `potential` | La valeur, ou NULL |
| `potential_note` | Note libre, ou NULL |
| `potential_dirty` | 1 : saisie pas encore envoyée à Notion |

Dans Notion : `Potentiel` (liste) et `Note potentiel` (texte).

### Écriture depuis l'app

`POST /api/potential` avec `osm_id`, `potential` et `note`. La note est coupée à 2 000 caractères, espaces des bords retirés. L'interface limite la saisie à 300.

- Autre valeur que les trois : 400, `Potentiel inconnu.`
- Commerce inconnu : 404, `Commerce inconnu.`
- Fiche Notion connue et jeton présent : écriture dans Notion **d'abord**, puis en base avec `potential_dirty=0`. Si Notion refuse, rien n'est enregistré : 502, `Potentiel non enregistré : …`.
- Sinon : écriture en base avec `potential_dirty=1`, envoyée à la prochaine synchronisation.

Propriétés envoyées : `Potentiel` = la valeur ou `null` ; `Note potentiel` = un bloc de texte de 2 000 caractères au plus, ou une liste vide.

### Lecture depuis Notion

Chaque synchronisation recopie `Potentiel` et `Note potentiel` de Notion vers la base. Elle ne doit pas écraser une saisie en attente ([B04](../audit/BUGS.md#b04), [B05](../audit/BUGS.md#b05), [B91](../audit/BUGS.md#b91) ; voir sync.md).

### Utilisation

- **Tri** `sort=potential` : par rang, puis priorité décroissante, puis nom sans tenir compte des majuscules (ASCII). Les vides ont le rang 0 : derniers en ordre décroissant, premiers en ordre croissant.
- **Filtre** `potentials` : une ou plusieurs valeurs séparées par `|`. `(vide)` désigne NULL ou chaîne vide.
- **Emails** : la sélection par défaut est `Fort` avec une adresse email.
- **Tableau de bord** et **export CSV** : voir web.md.

## Ce que la priorité ignore

Le statut Notion (`Client`, `Pas intéressé`, `Ne pas contacter`) et les emails déjà envoyés ne changent pas la priorité. Les filtres de la liste s'en chargent. Voir les comportements douteux de l'audit.
