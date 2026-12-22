# Prospection : système de design

Direction retenue le 21 décembre 2026 : **C, « verre liquide »**. C'est la direction B (aérée, façon Plans et Réglages Système), poussée vers les surfaces de verre flottantes et les mouvements à ressort des interfaces Apple de 2025-2026.

Ce dossier est la seule référence de design pour l'implémentation. En cas de doute, l'ordre de priorité est : ce fichier, puis `tokens.css`, puis les maquettes.

---

## 0. Contenu du dossier

| Fichier | Rôle |
|---|---|
| `DESIGN.md` | Ce document : principes, règles, composants, mouvement, écrans, états. |
| `tokens.css` | Toutes les variables CSS des deux thèmes : couleurs, typographie, espacements, rayons, ombres, verre, durées, courbes, ressorts. |
| `commun.css` | Feuille commune des maquettes : chaque composant et ses états. Elle n'utilise que les variables de `tokens.css`. |
| `commun.js` | Script commun des maquettes : thème, préférences système, icônes Lucide, barre latérale, contrôles segmentés, feuilles, popovers, toasts, barre « Maquette ». |
| `donnees.js` | Données d'exemple inventées (27 commerces détaillés, générateur de 15 000 lignes, 60 types en 8 catégories). |
| `maquettes/01-premier-lancement.html` à `08-reglages.html` | Une maquette par écran, cliquable. |
| `maquettes/composants.html` | Planche de tous les composants avec leurs états. |
| `reference/plan-C-clair.dc.html`, `reference/plan-C-sombre.dc.html` | Les deux plans C du canevas de design, tels que validés. Ils ne s'exécutent que dans le canevas (format « Design Component »). Leur équivalent exécutable est `maquettes/03-resultats.html`. |

### Ouvrir les maquettes

Double-cliquer sur un fichier de `maquettes/`. Une connexion internet charge Inter (Google Fonts), Leaflet et les tuiles OpenStreetMap ; sans connexion, la police de repli s'applique et la carte affiche son état « indisponible ».

En bas de chaque maquette, une barre en pointillés intitulée **Maquette** permet de :
- passer d'un état à l'autre (Normal, Vide, Chargement, Erreur réseau, Clé manquante, Liste longue, Textes longs, selon l'écran) ;
- basculer entre thème clair et sombre ;
- simuler « réduire les animations » et « réduire la transparence ».

Cette barre est un outil de revue : **elle ne fait pas partie de l'application**. Les mêmes réglages passent par l'adresse : `03-resultats.html?theme=dark&etat=longue&motion=reduce&transparency=reduce`.

---

## 1. Principes

1. **Le contenu d'abord, le verre autour.** Les données (le tableau, la fiche, les chiffres) sont posées à plat sur le fond. Le verre est réservé à ce qui flotte au-dessus : navigation, en-têtes, commandes, fiche, feuilles. Jamais une ligne de tableau ou un paragraphe en verre.
2. **Une seule couleur d'accent, le graphite.** L'accent est l'encre du texte (noir en clair, blanc en sombre). La couleur vraie est réservée à **l'état du site**. Le potentiel ne se lit que par la graisse.
3. **La hiérarchie par la typographie.** Taille, graisse et gris font la hiérarchie. Pas de cartes colorées, pas de badges multicolores, pas d'ombres lourdes, pas de dégradés de décor.
4. **Un mouvement qui répond.** Tout réagit à l'appui, tout part de la valeur affichée, tout peut être interrompu. Les ressorts servent ce qui suit un geste ; les fondus servent ce qui apparaît.
5. **Le calme quand on le demande.** Moins d'animations et moins de transparence au niveau du système coupent les mouvements et rendent le verre opaque, sans rien perdre d'autre.
6. **Dense mais lisible.** 15 000 lignes doivent défiler sans à-coup ; une ligne fait 36 px ; chaque chiffre est en chiffres tabulaires.
7. **Rien n'est envoyé sans confirmation.** Les garde-fous (mode test, plafond, exclusions) sont toujours visibles là où l'on envoie.

---

## 2. Gabarit et grille

### Fenêtre

- Taille minimale : **1100 × 700 px**. Taille de référence des maquettes : 1536 × 900 px (portable Windows réglé à 125 %).
- Fond de fenêtre : `--base`. Deux halos flous (§ 5.5) sont posés dessus, sous tout le reste.
- Les surfaces flottantes sont à **10 px** du bord (`--window-inset`).

### Colonnes

```
| 10 | barre latérale 220 | 10 | contenu (fluide) ............................ | fiche 396 | 10 |
     |<------ 240 = --content-left ------>|                                  |<-- 426 = --fiche-lane -->|
```

- **Barre latérale** : verre, 220 px, du haut au bas de la fenêtre, à 10 px des bords.
- **Contenu** : commence à 240 px. Marge intérieure gauche de **28 px** pour les titres (`--content-pad-x`) ; le tableau commence à 20 px pour que sa lentille de sélection déborde de 8 px à gauche du texte.
- **Fiche** : verre fort, 396 px, flotte à 10 px du haut, de la droite et du bas. Quand elle est ouverte, le contenu réserve **426 px** à droite (`--fiche-lane`). Quand elle est fermée, la réserve tombe à 24 px.
- Formulaires et réglages : largeur utile de **880 px** au plus (`--page-max-width`).

### Largeurs de fenêtre

| Largeur | Comportement |
|---|---|
| 1100 à 1279 px | La fiche passe en surimpression : le contenu ne lui réserve plus 426 px (la réserve reste à 24 px) et elle commence sous l'en-tête (à 196 px du haut au lieu de 10), pour laisser visibles les capsules et le bouton Filtres. Elle flotte au-dessus des dernières colonnes, la lentille de sélection passe toujours dessous, et on la ferme (croix ou Échap) pour voir ces colonnes. |
| 1280 à 1919 px | Gabarit de référence. |
| 1920 à 2560 px | Les colonnes du tableau s'élargissent (largeurs en %). Les formulaires restent à 880 px. Le contenu ne dépasse pas 1760 px de large entre la barre latérale et la fiche ; au-delà, l'espace va à droite du tableau. |

### Espacements

Grille de 4 px avec demi-pas de 2 px. Les valeurs sont dans `tokens.css` (`--space-0-5` à `--space-12`). Usages fixes :

| Usage | Valeur |
|---|---|
| Entre deux éléments de navigation | 2 px |
| Entre deux boutons d'une capsule | 2 px |
| Entre capsules de l'en-tête | 10 px |
| Entre un titre de groupe et son groupe | 7 px |
| Entre deux groupes de la fiche | 20 px |
| Entre deux sections d'une page | 28 px |
| Marge intérieure d'une ligne de groupe | 10 px en haut et en bas, 16 px à gauche et à droite |

### Rayons concentriques

Règle : **rayon intérieur = rayon extérieur − marge entre les deux**. Exemples : la fiche (26 px) contient des groupes à 10 px de son bord → 16 px ; la barre latérale (22 px) contient des éléments à 10 px → 12 px ; une capsule de 40 px de haut (20 px) contient des boutons à 4 px → 16 px.

| Élément | Rayon |
|---|---|
| Feuille modale | 28 px |
| Fiche | 26 px |
| Barre latérale | 22 px |
| Champ de recherche (42 px) | 21 px |
| Capsule (40 px) | 20 px |
| Groupe, tuile, popover, bouton de capsule | 16 px |
| Carte de tâche (barre latérale) | 14 px |
| Jeton, élément de navigation, lentille de ligne | 12 à 14 px |
| Champ de formulaire | 10 px |

---

## 3. Typographie

### Police

- **Inter** (licence SIL OFL), embarquée dans l'app en version variable avec l'axe `opsz` (14 à 32) et `font-optical-sizing: auto`. Les maquettes la chargent depuis Google Fonts ; l'app ne dépend d'aucun service.
- Pas de SF Pro ni de SF Symbols (licence réservée aux plateformes Apple).
- Pile de repli : `system-ui, -apple-system, "Segoe UI", Roboto, sans-serif`.
- Chiffres tabulaires (`font-variant-numeric: tabular-nums`, classe `.num`) pour tout ce qui se compare : téléphones, scores, compteurs, dates, montants.

### Échelle

| Style | Taille / interligne | Graisse | Approche | Usage |
|---|---|---|---|---|
| Grand titre | 30 / 33 | 700 | −0,026 em | Titre d'écran |
| Titre 2 | 24 / 28 | 700 | −0,022 em | Nom du commerce dans la fiche, titres de l'assistant |
| Titre 3 | 17 / 22 | 600 | −0,012 em | Titres de section, feuilles, états vides |
| Titre court | 15 / 20 | 600 | −0,006 em | Titre d'une carte de la planche, état dans la fiche |
| Navigation | 13,5 / 18 | 400, 500 si courant | 0 | Barre latérale |
| Corps | 13 / 18 | 400 | 0 | Tout le reste |
| Corps appuyé | 13 / 18 | 500 | 0 | Nom dans le tableau, libellés de boutons |
| Légende | 12 / 16 | 400 ou 500 | 0 | En-têtes de colonnes, aides, libellés de champs |
| Mini | 11 / 14 | 500 | +0,01 em | Étiquette « Test », compteurs de filtre |
| Score | 17 | 650 | −0,02 em | Chiffre dans l'anneau |

Règles : l'approche se resserre quand la taille grandit et reste à 0 pour le corps. La hiérarchie vient de l'ensemble taille, graisse et gris, pas de la taille seule. Pas plus de trois graisses sur un même écran (400, 500, 600 ou 700).

### Typographie française

- Espace insécable avant « : », « ? », « ! » et à l'intérieur des guillemets « ».
- Espace fine insécable (U+202F) comme séparateur de milliers : utiliser `Intl.NumberFormat("fr-FR")`, qui la produit.
- Apostrophe typographique ’ dans tous les textes de l'interface.
- Jamais de tiret cadratin dans les textes de l'interface.

---

## 4. Couleurs

Toutes les valeurs sont dans `tokens.css`. Le thème clair est sur `:root`, le sombre sur `:root[data-theme="dark"]`.

### Surfaces et texte

| Jeton | Clair | Sombre | Usage |
|---|---|---|---|
| `--base` | #f4f5f7 | #0e0f11 | Fond de fenêtre |
| `--text` | #1d1d1f | #f5f5f7 | Texte principal |
| `--text-2` | #5f5f64 | #a3a3a8 | Texte secondaire : 5,9:1 sur le fond clair, 7,6:1 sur le fond sombre |
| `--ink` / `--on-ink` | #1d1d1f / #fff | #f5f5f7 / #111113 | Accent unique : boutons principaux, cases cochées, interrupteurs, barre de progression, anneau de focus |
| `--sep` | gris 12 % | blanc 9 % | Filets entre lignes |
| `--sep-2` | gris 22 % | blanc 20 % | Bordures de champs, pistes |
| `--hover` | noir 3,5 % | blanc 4 % | Fond au survol |
| `--chip` | noir 6 % | blanc 10 % | Jetons, pistes de segments |

### Couleurs d'état (réservées à l'état du site)

| État | Clair | Sombre | Rendu |
|---|---|---|---|
| Site non trouvé | #5f5f64 | #a3a3a8 | Cercle vide + mot en gris |
| Cassé | #d1222b | #ff6b66 | Point plein + mot |
| Faible | #b45309 | #f2a33a | Point plein + mot |
| Correct | #1f7a3a | #3ccb6a | Point plein + mot |

- L'état n'est jamais transmis par la couleur seule : le mot est toujours écrit, et « Site non trouvé » a une forme différente (cercle vide).
- Ces couleurs apparaissent à quatre endroits : le badge d'état, l'arc de l'anneau de score, la barre de répartition du tableau de bord, le halo derrière la fiche et les points sur la carte.
- `--danger` reprend le rouge pour les erreurs et les actions destructrices.

### Potentiel

Pas de couleur. **Fort** en 600, **Moyen** en 400, **Faible** en 400 gris (`--text-2`).

### Mode test

Pas de couleur non plus : un **contour rayé** de 3 px (`--tape`, rayures à 135°) autour de la bannière du mode test, l'étiquette « Test » sur l'entrée Emails de la barre latérale, et la mention de l'adresse de redirection partout où un destinataire s'affiche.

---

## 5. Verre

### 5.1 Sur quels éléments

| Élément | Matière | Fond (clair / sombre) | Flou | Saturation |
|---|---|---|---|---|
| Barre latérale | Verre | `--glass-bg` : blanc 56 % / gris 50 % | 22 px | 1,9 |
| Capsules de l'en-tête, champ de recherche, bouton Filtres | Verre | `--glass-bg` | 22 px | 1,9 |
| Fiche, feuilles modales, popovers, toasts, regroupements de la carte, popups de la carte | Verre fort | `--glass-bg-strong` : blanc 72 % / gris 70 % | 22 px (12 px pour un regroupement) | 1,9 |
| Bandeau d'en-tête et en-têtes de colonnes (le contenu défile dessous) | Voile | `--veil-bg` : fond 80 % | 18 px | 1,6 |
| Groupes, tuiles, élément courant, pastille d'un segment, lentille de la ligne sélectionnée | Lentille (posée sur du verre ou sur le fond) | `--glass-bg-inner` : blanc 66 % / blanc 7 % | aucun | aucune |

Recette d'une surface de verre :

```css
background: var(--glass-bg);
backdrop-filter: blur(var(--glass-blur)) saturate(var(--glass-saturate));
box-shadow:
  inset 0 1px 0 var(--glass-rim),    /* reflet sur le bord haut */
  inset 0 0 0 1px var(--glass-edge), /* contour fin */
  var(--shadow-glass);               /* ombre portée douce */
```

Une lentille reprend le reflet et le contour, sans flou, avec `--shadow-lens` (0 1px 3px).

### 5.2 Ce qui n'est jamais en verre

Les lignes du tableau, le texte courant, les champs de formulaire (ils sont en lentille, sans flou), le fond de l'écran.

### 5.3 Règles de superposition

- **Pas de verre dans du verre.** Un élément avec `backdrop-filter` placé dans un parent qui a déjà un `backdrop-filter` ne floute que l'intérieur de ce parent. Les popovers, feuilles et toasts vivent donc au niveau de `<body>` et se positionnent par rapport à leur bouton (voir `togglePopover` dans `commun.js`).
- Sur du verre, on pose de la lentille (sans flou), jamais un second verre clair.
- Le texte posé sur du verre est en `--text` ou `--text-2`, jamais plus clair.

### 5.4 Budget

Au plus **six surfaces floutées** visibles en même temps (barre latérale, en-tête, deux capsules, champ de recherche, fiche). Les popovers et feuilles s'ajoutent temporairement. Aucune animation ne change la valeur du flou, sauf l'entrée des blocs de la fiche (`filter: blur`, voir § 6).

### 5.5 Halos

Deux disques flous de 560 px, `filter: blur(90px)`, opacité 0,22 en clair et 0,32 en sombre, posés sur le fond :
- en bas à gauche, une teinte froide neutre (`--glow-cool`), qui donne de la matière au verre de la barre latérale ;
- en haut à droite, derrière la fiche, la **couleur d'état du commerce sélectionné**. Elle change en 800 ms quand on change de commerce (§ 6, M6).

### 5.6 Moins de transparence

L'app copie la préférence système sur `<html data-transparency="reduce">` et la suit en direct (`matchMedia("(prefers-reduced-transparency: reduce)")`). Quand elle est active :
- verre et verre fort : fond opaque `--glass-opaque` (#fbfbfc / #1f2024), aucun flou ;
- voile et en-têtes de colonnes : fond `--base`, aucun flou ;
- lentilles : `--glass-opaque-inner` (#fff / #2a2b30) ;
- halos : masqués.

Tous les moteurs ne connaissent pas encore cette requête média : prévoir aussi un interrupteur « Réduire la transparence » dans Réglages, Apparence, qui pose le même attribut.

### 5.7 Contraste renforcé

Avec `prefers-contrast: more` (attribut `data-contrast="more"`), les filets, bordures et contours passent à 30-55 % d'opacité et `--text-2` se fonce (#48484c en clair, #c7c7cc en sombre).

---

## 6. Mouvement

### 6.1 Principes

- **Réponse à l'appui, pas au relâchement.** Un bouton s'enfonce en 80 ms dès le `pointerdown`.
- **Partir de la valeur affichée.** Toutes les animations d'état sont des transitions CSS : si l'état change en cours de route, la nouvelle transition repart de la valeur à l'écran. On ne bloque jamais la saisie pendant une animation.
- **Deux ressorts seulement**, exprimés avec la fonction CSS `linear()` (valeurs calculées, voir ci-dessous).
- **Pas d'animation sur ce qui n'a pas bougé** : un défilement dans une liste virtualisée ne fait entrer aucune ligne.
- **Trajet symétrique** : ce qui entre par la droite ressort par la droite (fiche), ce qui descend du haut remonte (feuille, popover).

### 6.2 Jetons

| Jeton | Valeur | Usage |
|---|---|---|
| `--ease-spring` + `--dur-spring` | Ressort vif : amortissement 0,78, réponse 0,42 s, dépassement 2 %, 620 ms | Ce qui suit un geste ou change de place : lentille de sélection, pastille de segment, anneau de score, fiche, feuille, popover, interrupteur, coche |
| `--ease-settle` + `--dur-settle` | Ressort posé : amortissement 0,95, réponse 0,38 s, sans dépassement, 500 ms | Entrées de contenu, retour après appui, chiffre du score, changements de largeur |
| `--ease-out` | cubic-bezier(0,2, 0,8, 0,2, 1) | Fondus, couleurs, voile |
| `--ease-in-out` | cubic-bezier(0,45, 0, 0,2, 1) | Reflet de la barre de progression |

Les deux `linear()` ont été échantillonnés depuis l'équation d'un ressort amorti, `x(t) = 1 − e^(−ζωt)(cos(ω_d t) + (ζω/ω_d) sin(ω_d t))`, avec ω = 2π / réponse. Pour une bibliothèque de ressorts (Motion, par exemple), les équivalents sont : ressort vif `bounce 0.2`, `visualDuration 0.42` ; ressort posé `bounce 0`, `visualDuration 0.38`.

| Jeton | Valeur |
|---|---|
| `--dur-press` | 80 ms |
| `--dur-release` | 350 ms |
| `--dur-hover` | 200 ms |
| `--dur-state` | 300 ms |
| `--dur-row-in` | 450 ms |
| `--stagger-row` / `--stagger-row-max` | 22 ms, plafonné à 14 lignes (308 ms) |
| `--dur-block-in` / `--stagger-block` | 550 ms, 45 ms entre blocs |
| `--dur-ring` | 900 ms |
| `--dur-glow` | 800 ms |
| `--dur-fade` | 200 ms |
| `--dur-toast` | 400 ms |
| `--dur-sheen` | 2400 ms |
| `--dur-shimmer` | 1600 ms |
| `--press-scale` | 0,96 |
| `--rise-row` / `--rise-block` / `--blur-block` | 6 px / 10 px / 6 px |

### 6.3 Catalogue

Chaque animation : déclencheur, propriétés animées, durée et courbe, décalage, comportement si elle est interrompue, comportement quand le système demande moins d'animations.

**M1. Appui**
- Déclencheur : `pointerdown` ou touche Espace / Entrée sur un bouton, une tuile, un élément de navigation, un filtre enregistré.
- Propriété : `transform: scale(0.96)`.
- Durée : 80 ms à l'enfoncement (`--dur-press`), 350 ms au relâchement avec `--ease-settle`.
- Interruption : un relâchement pendant l'enfoncement repart de l'échelle affichée.
- Moins d'animations : pas d'échelle. Le changement de fond au survol reste.

**M2. Survol**
- Déclencheur : survol d'un bouton discret, d'une ligne, d'un élément de navigation.
- Propriété : `background-color` vers `--hover`.
- Durée : 200 ms, `--ease-out`.
- Moins d'animations : changement instantané.

**M3. Lentille de sélection du tableau**
- Déclencheur : clic sur une ligne, flèche haut ou bas, clic sur un point de la carte.
- Propriété : `transform: translateY(y)` de la lentille, avec `y = 188 + 32 + index × 36` (hauteur de l'en-tête + en-tête de colonnes + lignes). `opacity` à 0 si la ligne choisie est filtrée.
- Durée : 620 ms, `--ease-spring` (léger dépassement).
- Géométrie : la lentille commence 8 px à gauche du texte et s'étend jusqu'au bord droit de la fenêtre, donc **sous la fiche**, où le verre la floute : la ligne choisie se prolonge visuellement dans sa fiche.
- Interruption : un nouveau choix en cours de glissement repart de la position affichée.
- Moins d'animations : saut direct à la ligne.

**M4. Entrée des blocs de la fiche**
- Déclencheur : changement de commerce sélectionné (pas la réouverture du même).
- Propriétés : `opacity` 0 → 1, `transform: translateY(10px)` → 0, `filter: blur(6px)` → 0.
- Durée : 550 ms, `--ease-settle`.
- Décalage : 45 ms par bloc, dans l'ordre : en-tête, tuiles, Site web, Démarchage, Fiche d'appel, Coordonnées, Note (0 à 270 ms).
- Technique : deux jeux de `@keyframes` identiques (`block-in-a`, `block-in-b`) ; on alterne la classe du conteneur (`blocks-a` / `blocks-b`) pour relancer l'animation sans recréer le DOM.
- Moins d'animations : contenu remplacé sans transition.

**M5. Anneau et chiffre du score**
- Déclencheur : changement de commerce, fin d'une réanalyse.
- Propriétés : `stroke-dashoffset` de l'arc (circonférence 150,8 pour un rayon de 24) et `stroke` (couleur d'état) ; propriété enregistrée `--n` (`@property`, entier) qui alimente `counter()` pour le chiffre.
- Durée : 900 ms ; arc en `--ease-spring`, chiffre en `--ease-settle`, couleur en 800 ms `--ease-out`.
- Interruption : part de la valeur affichée (34 → 48 ne repasse pas par 0).
- Accessibilité : le chiffre animé est `aria-hidden` ; un texte masqué donne « Score 34 sur 100 ».
- Moins d'animations : valeur finale immédiate.

**M6. Halo d'état**
- Déclencheur : changement de commerce.
- Propriété : `background-color` du halo derrière la fiche.
- Durée : 800 ms, `--ease-out`.
- Moins de transparence : halo masqué. Moins d'animations : changement instantané.

**M7. Ouverture et fermeture de la fiche**
- Déclencheur : clic sur une ligne quand la fiche est fermée ; croix de la fiche ou touche Échap.
- Propriétés : `transform: translateX(calc(100% + 24px))` → 0 pour la fiche ; la réserve de droite du contenu (`--lane`) passe de 24 à 426 px.
- Durée : fiche 620 ms `--ease-spring` ; réserve 500 ms `--ease-settle`.
- Trajet : entre et ressort par la droite.
- Implémentation : dans l'app, animer la réserve par une transition de `padding-right` est acceptable (le tableau est virtualisé et ses colonnes sont en %). Si le coût est visible, figer les largeurs de colonnes pendant la transition.
- Moins d'animations : apparition et disparition instantanées.

**M8. Entrée des lignes**
- Déclencheur : changement de filtre enregistré, application des filtres, saisie dans la recherche (après 120 ms sans frappe), arrivée de nouveaux résultats.
- Propriétés : `opacity` 0 → 1, `transform: translateY(6px)` → 0.
- Durée : 450 ms, `--ease-settle`.
- Décalage : 22 ms par ligne, plafonné à la 14ᵉ ligne (au plus 308 ms) : les lignes suivantes entrent en même temps que la 14ᵉ.
- Technique : `@keyframes` jumelés `row-in-a` / `row-in-b`, alternés sur `<tbody>`.
- Jamais pendant un défilement de liste virtualisée.
- Moins d'animations : lignes affichées directement.

**M9. Pastille d'un contrôle segmenté**
- Déclencheur : choix d'une option.
- Propriété : `transform: translateX(calc(100% × index))` de la pastille ; `color` du libellé en 300 ms.
- Durée : 620 ms, `--ease-spring`.
- Moins d'animations : saut direct.

**M10. Case à cocher et interrupteur**
- Case : la coche passe de `scale(0)` à `scale(1)` en 350 ms `--ease-spring` ; le fond passe à l'encre en 200 ms.
- Interrupteur : la pastille glisse de 16 px en 620 ms `--ease-spring` ; la piste change de couleur en 300 ms.
- Moins d'animations : instantané.

**M11. Feuille modale**
- Déclencheur : bouton qui demande une confirmation (envoyer, désactiver le mode test, enregistrer un filtre).
- Propriétés : feuille `opacity` 0 → 1 (200 ms `--ease-out`) et `transform: translate(-50%, -48%) scale(0.96)` → `translate(-50%, -50%) scale(1)` (620 ms `--ease-spring`, origine en haut au centre) ; voile `opacity` 0 → 1 en 200 ms.
- Fermeture : même trajet à l'envers.
- Focus : premier champ ou premier bouton à l'ouverture, retour au bouton d'origine à la fermeture, Tab piégé dans la feuille, Échap ferme.
- Moins d'animations : fondu seul (l'opacité reste, sans échelle ni déplacement) ; c'est le seul cas où un fondu est gardé.

**M12. Popover**
- Déclencheur : bouton Filtres, menus.
- Propriétés : `opacity` (200 ms) et `transform: translateY(-4px) scale(0.96)` → aucun (620 ms `--ease-spring`), origine au coin du bouton.
- Moins d'animations : apparition instantanée.

**M13. Toast**
- Entrée : `opacity` 0 → 1 et `transform: translateY(16px) scale(0.96)` → aucun, 400 ms `--ease-spring`.
- Sortie : `opacity` → 0 et `translateY(8px)`, 200 ms `--ease-out`. Durée d'affichage : 5 s, sauf survol.
- Région `aria-live="polite"`.
- Moins d'animations : apparition et disparition instantanées.

**M14. Barre de progression**
- Remplissage : `width` en 500 ms `--ease-settle` à chaque nouvelle valeur.
- Reflet : un dégradé blanc (noir léger en sombre) traverse la partie remplie de gauche à droite, en boucle, 2,4 s `--ease-in-out`. Il s'arrête quand la tâche est en pause.
- Indéterminée : un segment de 30 % traverse la piste en 1,4 s.
- Moins d'animations : pas de reflet ; la barre indéterminée devient une piste pleine à 40 % d'opacité.

**M15. Squelettes**
- Reflet qui traverse en 1,6 s, linéaire, en boucle. Moins d'animations : blocs gris fixes.
- Seuils de chargement : rien sous 100 ms ; une petite rotation dans le bouton de 100 ms à 1 s ; un squelette au-delà.

**M16. Étapes de l'assistant**
- Déclencheur : Continuer, Passer, Retour.
- Propriétés : `transform: translateX(-100% × étape)` du rail des étapes ; chaque segment de progression se remplit par `scaleX(0 → 1)` depuis la gauche.
- Durée : 620 ms, `--ease-spring`. Retour : même trajet en sens inverse.
- Moins d'animations : changement d'étape instantané.

**M17. Journal de recherche**
- Chaque nouvelle ligne entre comme un bloc de fiche (M4), sans décalage ; la liste défile pour garder la dernière ligne visible.
- Moins d'animations : lignes ajoutées sans transition.

**M18. Carte**
- Regroupement survolé : `scale(1.08)` en 350 ms `--ease-settle`.
- Point du commerce sélectionné : `scale(1.5)`.
- Les animations d'éclatement des regroupements sont celles de Leaflet.markercluster ; les couper quand le système demande moins d'animations (`animate: false`).

**M19. Rotation d'attente**
- 800 ms par tour, linéaire. Moins d'animations : cercle fixe à 50 % d'opacité, et le libellé « … en cours » reste.

### 6.4 Moins d'animations : règle générale

L'app copie la préférence sur `<html data-motion="reduce">` et la suit en direct. Toutes les durées tombent à 0,01 ms, sauf le fondu des feuilles modales (M11). Les boucles (reflet, squelette, rotation) s'arrêtent. Rien ne doit dépendre d'une animation pour être compris : chaque état final est complet sans elle.

---

## 7. Composants

Voir `maquettes/composants.html` pour tous les états côte à côte.

### Bouton

| Variante | Rendu | Usage |
|---|---|---|
| Principal | Fond `--ink`, texte `--on-ink`, ombre `--shadow-ink` | Une seule action principale par zone : Lancer la recherche, Synchroniser, Appeler |
| Secondaire (lentille) | `--glass-bg-inner`, reflet, contour | Actions secondaires : Voir l'aperçu, Tester, Réessayer |
| Discret | Sans fond, fond `--hover` au survol | Annuler, actions de ligne |
| Destructif | Texte `--danger` ; en principal : fond `--danger` | Retirer, Désactiver le mode test |
| Rond | 30 px, icône seule | Fermer (croix) |

Tailles : petit 26 px (rayon 13), normal 32 px (16), grand 42 px (21). Icône de 16 px, espace de 7 px avant le libellé.
États : normal, survol, appui (M1), focus clavier (anneau 2 px `--focus-ring`, décalage 2 px), désactivé (opacité 0,4, sans pointeur), en cours (rotation à la place de l'icône, libellé « … en cours », bouton inactif).
Libellés : un verbe à l'infinitif qui dit ce qui va se passer (« Envoyer 13 emails », pas « OK »). Les commandes universelles (fermer, annuler une tâche) sont des icônes avec `aria-label`.

### Champ

36 px, rayon 10, fond lentille, contour intérieur 1 px `--sep-2`.
États : normal ; survol (contour `--text-2`) ; focus (contour intérieur 2 px `--ink`) ; erreur (`aria-invalid="true"`, contour 1,5 px `--danger`, message sous le champ avec icône, relié par `aria-describedby`) ; désactivé (opacité 0,5).
Toujours un libellé visible au-dessus (légende 12 px, 500, gris). Le texte indicatif ne remplace jamais le libellé.
Mots de passe et clés : `type="password"`, jamais affichés en clair dans l'interface, gardés dans le trousseau du système.

### Champ de recherche

42 px, rayon 21, en verre. Contient l'icône, les jetons de filtre actifs (28 px, rayon 14, 300 px de large au plus avec points de suspension) et la saisie libre (nom, rue, téléphone).

### Case à cocher

18 px, rayon 5. Décochée : contour 1,5 px `--sep-2`. Cochée : fond `--ink`, coche `--on-ink` (M10). Partielle (`indeterminate`) : trait horizontal. Désactivée : opacité 0,4. Focus : anneau. Toujours dans un `<label>`.

### Interrupteur

38 × 22 px. Éteint : piste `--sep-2`, pastille blanche. Allumé : piste `--ink`, pastille `--on-ink`, décalée de 16 px (M10). Désactivé : opacité 0,4. Rôle natif `checkbox` ; l'effet est immédiat, sauf la désactivation du mode test qui ouvre une feuille de confirmation.

### Contrôle segmenté

32 px, piste `--chip`, pastille en lentille qui glisse (M9). Options de même largeur. Libellé choisi en `--text`, les autres en `--text-2`. Dans une capsule de verre : pas de piste, pastille de 32 px.
Clavier : Tab entre dans le groupe, flèches gauche et droite changent l'option (à implémenter dans l'app ; les maquettes gèrent la souris et Tab).

### Capsule

Conteneur de verre de 40 px (rayon 20, marge intérieure 4 px) qui groupe des boutons discrets ou un contrôle segmenté. Séparateur vertical de 1 × 18 px.

### Filtre enregistré

Bouton de 30 px, texte `--text-2`. Actif : lentille, texte `--text`, 500. Le dernier bouton de la rangée, « Enregistrer ce filtre », ouvre une feuille qui demande un nom.

### Ligne de tableau

- 36 px, texte 13 px, filet de 1 px `--sep` sous chaque cellule.
- En-tête de colonnes : 32 px, légende 12 px 500 gris, voile collant sous l'en-tête de l'écran ; la colonne triée est en `--text` avec une flèche.
- Nom : 500, bouton sans style (la ligne est sélectionnable au clavier) ; catégorie, adresse et statut en `--text-2` ; téléphone et score en chiffres tabulaires, score aligné à droite.
- Survol : fond `--hover`.
- Sélectionnée : lentille posée sous la ligne (M3), filets au-dessus et en dessous masqués.
- Focus clavier : anneau autour du nom ; un seul élément de la liste est dans l'ordre de tabulation (`tabindex` itinérant).
- Texte trop long : points de suspension ; le texte complet est dans l'attribut `title` et dans la fiche.
- Largeurs de colonnes (fiche ouverte) : Nom 21 %, Catégorie 11 %, Adresse 15 %, Téléphone 14 %, État du site 15 %, Score 5 %, Potentiel 8 %, Statut 11 %.

### Badge d'état

Point de 7 px (cercle vide de 1,5 px pour « Site non trouvé ») + mot, 500, dans la couleur d'état. Pas de fond, pas de bordure.

### Badge de potentiel

Le mot seul : Fort 600, Moyen 400, Faible 400 gris. Modifiable dans la fiche par un contrôle segmenté.

### Anneau de score

58 px, piste 5 px `--sep-2`, arc 5 px aux bouts arrondis dans la couleur d'état, chiffre au centre (17 px, 650). Sans site : cercle pointillé de 2 px avec l'icône globe.

### Panneau latéral (fiche)

- Verre fort, 396 px, rayon 26, à 10 px des bords (§ 2). Défile en entier ; l'en-tête défile avec le reste.
- En-tête : nom (titre 2, retour à la ligne autorisé), catégorie et adresse en gris, bouton rond Fermer.
- Tuiles d'action : 4 tuiles de 64 px, rayon 16. **Appeler** en principal ; Site web, Email, Réanalyser en lentille. Une tuile sans objet (pas de site, pas d'email, pas de clé) est désactivée à 0,4.
- Groupes, dans cet ordre : Site web (anneau, état, date d'analyse, problèmes en phrases), Démarchage (potentiel modifiable, statut Notion, personne assignée, date de relance), Fiche d'appel (Accroche, Constat, Question, bouton Copier), Coordonnées (téléphone, adresse, site), Note.
- Appeler : l'app ne compose pas ; elle copie le numéro et l'affiche (ou ouvre `tel:` si le système sait le traiter).
- Fermeture : croix, Échap (si aucune feuille ni aucun popover n'est ouvert). Ouverture : clic sur une ligne ou un point de la carte.
- Le panneau fermé est `inert`.

### Feuille modale

480 px au plus, rayon 28, marge intérieure 24 px, verre fort et `--shadow-sheet`, sur un voile `--scrim`. Titre 3, phrase d'explication en gris, corps, actions alignées à droite (Annuler à gauche de l'action). Pour une action irréversible ou risquée, l'action principale reprend le nombre et l'objet (« Envoyer 13 emails »). Animation M11.

### Popover

Verre fort, rayon 16, marge 14 px, à 8 px sous son bouton, aligné sur son bord droit (ou gauche avec `data-align="start"`). Se ferme au clic dehors et avec Échap. Animation M12.

### Toast

Capsule de verre fort, 44 px de haut, rayon 22, centrée en bas de la zone de contenu, à 24 px du bord. Icône (info, coche, alerte rouge), phrase, action facultative en bouton petit, bouton Fermer. Animation M13.

### Barre de progression

4 px (6 px dans les panneaux), piste `--sep-2`, remplissage `--ink`, reflet (M14). Toujours accompagnée d'un texte : « 86 sur 140, environ 1 min ». Rôle `progressbar` avec `aria-valuenow`.

### Élément de barre latérale

34 px, rayon 12, icône 16 px, texte 13,5 px. Courant : lentille et 500. Compteur à droite en gris (« 14 212 »), ou étiquette « Test » sur Emails tant que le mode test est actif. Lien réel (`<a href>`) avec `aria-current="page"`.
Bas de la barre latérale : carte de tâche en lentille (titre, croix Annuler, barre, texte de progression), puis le signal de mise à jour en une ligne grise (« Version 1.4 disponible, installer »).

### Bannière

Lentille, rayon 16, icône, texte (début en gras), action facultative. Erreur : icône rouge. Mode test : contour rayé (§ 4).

### État vide

Icône 22 px dans un rond de 56 px en lentille, titre 3, une phrase qui dit quoi faire, un seul bouton (grand, principal).

---

## 8. Règles par écran

Chaque écran a, au minimum, les états de § 9. La barre « Maquette » de chaque fichier montre ceux qui s'y appliquent.

### 1. Premier lancement (`01-premier-lancement.html`)

- Pas de barre latérale. Une carte de verre fort de 600 px, rayon 28, centrée sur le fond et ses halos.
- En haut : « Prospection, premier lancement », puis cinq segments de progression.
- Étapes, sur un rail qui glisse (M16) :
  1. Qui signe les emails ? Prénom, nom, entreprise, aperçu de la signature.
  2. Le compte qui envoie : serveur SMTP, port, adresse, mot de passe d'application. « Tester et continuer » envoie un email de test avant de passer.
  3. Rédaction des emails (facultatif) : clé API.
  4. Connexion à Notion (facultatif) : jeton d'intégration, lien de la base.
  5. Ville par défaut, et la liste des étapes passées « à reprendre plus tard dans Réglages ».
- Pied : Retour (masqué à l'étape 1), « Passer cette étape » (étapes facultatives seulement), action principale.
- Toujours visible en bas : icône cadenas + « Les mots de passe et les clés sont gardés dans le trousseau sécurisé du système, jamais dans un fichier de l'app. »
- États : chargement (test SMTP en cours, bouton inactif), erreur (serveur qui refuse le mot de passe : message sous le champ), textes longs.
- À la fin, ouvrir Recherche dans son état vide.

### 2. Recherche (`02-recherche.html`)

- Deux colonnes : les quatre questions à gauche ; à droite, une carte de verre fort collante (360 px) « Aperçu ».
- Questions numérotées dans des pastilles en lentille :
  1. **Où chercher ?** Contrôle segmenté Une ville / Un quartier / Autour d'une adresse, champs correspondants, curseur de rayon (0,5 à 10 km), bouton « Vérifier sur la carte » qui ouvre une petite carte (220 px) avec la zone tracée en trait d'encre.
  2. **Quels commerces ?** Les 8 catégories en groupes repliables, chacune avec une case de groupe (partielle si une partie est cochée) et son compteur ; les 60 types en trois colonnes. « Tout décocher » et le total « 3 types cochés sur 60 ».
  3. **Lesquels garder ?** Trois interrupteurs avec une phrase d'aide : seulement avec un téléphone, sans les enseignes nationales, seulement sans site.
  4. **Combien ?** Nombre maximum, interrupteur « Les plus proches d'abord ».
- Aperçu : résumé (zone, types, filtres), puis « Voir l'aperçu » qui compte sans rien lancer et affiche trois chiffres (commerces gardés, sites à analyser, durée estimée), puis « Lancer la recherche » (inactif tant que l'aperçu n'est pas à jour).
- Pendant la recherche, la carte Aperçu devient : titre, Annuler, étape (1 sur 2 : OpenStreetMap, 2 sur 2 : analyse), barre de progression, texte, et un **journal en direct** (heure + événement) ; la tâche apparaît aussi dans la barre latérale.
- En bas : Dernières recherches (date, zone, types, nombre gardé, Relancer).
- États : vide (aucune recherche passée), chargement, erreur réseau (OpenStreetMap ne répond pas, réglages gardés, Réessayer), textes longs (adresse longue, 60 types cochés).

### 3. Résultats (`03-resultats.html`) : l'écran de référence

- En-tête de 188 px sur voile, sous lequel le tableau défile :
  - grand titre et compteur (« 27 commerces sur 14 212, Saint-Étienne ») ;
  - capsule Tableau / Carte ; capsule Tournée terrain | Exporter en CSV ;
  - champ de recherche avec les filtres actifs en jetons ; bouton Filtres (avec le nombre de groupes de filtres actifs) qui ouvre un popover : Catégorie, État du site, Potentiel, Statut Notion, puis Tout réinitialiser / Appliquer ;
  - rangée des filtres enregistrés : Tous, Sans site, Fort potentiel, À relancer cette semaine, filtres créés, « Enregistrer ce filtre ».
- Tableau : § 7, Ligne de tableau. Tri par défaut : potentiel décroissant, puis score croissant.
- Clavier : flèches haut et bas pour changer de ligne (la fiche suit), Entrée pour ouvrir la fiche, Échap pour la fermer, Tab pour passer du tableau à la fiche.
- Carte : la carte occupe toute la fenêtre, **sous** la barre latérale, l'en-tête et la fiche, qui la floutent. Points de 12 px dans la couleur d'état (cercle vide pour « Site non trouvé »), bordure blanche de 2 px ; regroupements en verre fort de 34, 40 ou 48 px selon le nombre ; zoom en capsule de verre et attribution OpenStreetMap en bas à gauche, à 252 px du bord (à droite de la barre latérale). Tuiles désaturées (`saturate(0.5)`) en clair, inversées et assombries en sombre. Popup en verre fort : nom, catégorie, état, score. Un clic sur un point ouvre la fiche.
- Export CSV : exporte la liste filtrée en cours, confirme par un toast avec le nom du fichier.
- États :
  - vide : état vide « Aucun commerce pour l'instant » avec « Lancer une recherche » ; fiche fermée ;
  - chargement : 16 lignes squelettes, fiche squelette, tâche « Chargement de la base » ;
  - erreur réseau : bannière flottante en bas (« Analyse en pause, pas de connexion. 54 sites restent à analyser. Le tableau reste utilisable. » + Réessayer), tâche en pause ;
  - clé manquante : tuile Email désactivée, bannière dans la fiche « Clé API manquante » + Ajouter ;
  - liste longue : 15 000 lignes virtualisées (§ 9) ;
  - textes longs : nom de 63 caractères, zone longue dans le jeton, problèmes en phrases longues.

### 4. Tournée terrain (`04-tournee-terrain.html`)

- Ouverte depuis Résultats ; flèche Retour à gauche du titre. Liste des commerces **sans téléphone** de la zone filtrée, regroupés par rue (ordre des numéros) ou par trajet.
- Deux colonnes : la liste (une carte par rue, chaque arrêt numéroté avec nom, catégorie, adresse, deux lignes pour noter, case « Vu ») et une carte collante avec les arrêts numérotés en pastilles d'encre.
- Bouton principal Imprimer.
- **Impression** (A4 portrait, marges 14 mm) : titre, date, carte en tête (90 mm de haut), puis la liste sur deux colonnes ; aucun verre, aucune ombre, texte noir, filets gris ; une rue n'est jamais coupée entre deux colonnes.
- États : vide (aucun commerce sans téléphone : tous se démarchent par appel), textes longs.

### 5. Emails (`05-emails.html`)

- En-tête : capsule à quatre segments 1. Choisir / 2. Relire / 3. Envoyer / Historique.
- **Bannière du mode test** toujours visible sous l'en-tête tant qu'il est actif (contour rayé) : « Mode test activé. Tous les envois partent vers camille@example.com. Aucun commerce ne reçoit rien. » + « Désactiver… ».
- **Désactiver le mode test** ouvre une feuille qui demande de taper le mot **ENVOYER** ; l'action principale (destructive) reste inactive tant que le mot n'est pas exact. Le même verrou existe dans Réglages.
- 1. Choisir : tableau des commerces sélectionnés dans Résultats (case, nom, état, potentiel, adresse email) ; les exclus sont grisés, case inactive, avec la raison sous le nom (« Contacté il y a 12 jours », « Marqué « Ne pas contacter » »). À droite : trois chiffres (emails à rédiger, exclus, restants aujourd'hui), le groupe **Règles appliquées** (plafond par jour et déjà envoyés, exclusion des contactés depuis moins de 30 jours, « Ne pas contacter », mode test), lien vers Réglages, bouton « Rédiger 13 brouillons ».
- 2. Relire : liste des brouillons à gauche (280 px, avec le nombre d'avertissements), brouillon modifiable à droite : À (en mode test, l'adresse de redirection avec « au lieu de … » dans un cadre rayé), Objet, Message, avertissements en bannières, Régénérer, Retirer de l'envoi, Brouillon suivant.
- 3. Envoyer : chiffres, liste des destinataires (en mode test, l'adresse de redirection en face de chaque commerce), « Envoyer… » qui ouvre la **feuille de confirmation** : nombre d'envois, mode test, destinataires réels (0 en mode test), plafond après envoi, exclus, puis « Envoyer 13 emails ».
- Historique : date, commerce, objet, statut (Envoyé, Envoyé (test), Réponse reçue, Échec avec la raison en rouge).
- États : vide (aucun commerce avec email), chargement (rédaction en cours, brouillons à venir en squelette), erreur (serveur d'envoi qui refuse la connexion, aucun email parti, lien Vérifier), clé manquante (rédaction impossible, écrire à la main ou ajouter une clé), textes longs.

### 6. Tableau de bord (`06-tableau-de-bord.html`)

- Période en capsule : 7 jours / 30 jours / Depuis le début.
- Quatre chiffres en tête (32 px, 700) : Contactés, Intéressés, Clients, À relancer aujourd'hui, chacun avec une phrase de comparaison.
- Par statut : liste avec le nombre et une barre fine neutre proportionnelle (encre à 55 %).
- Par personne : tableau contactés, intéressés, clients.
- Par potentiel : trois lignes.
- Par catégorie : tableau (commerces, part sans site, contactés, intéressés).
- État des sites : **le seul graphique en couleur**, une barre de répartition de 10 px dans les couleurs d'état (gris pour « Site non trouvé »), puis la légende en lignes (badge, pourcentage, nombre).
- États : vide, chargement (chiffres en squelette), erreur (synchronisation Notion échouée : chiffres datés), textes longs.

### 7. Notion (`07-notion.html`)

- Groupe Base : nom de la base (lien vers Notion), colonnes reconnues (« 8 sur 8 »), dernière synchronisation ; renvoi vers Réglages pour mettre à jour les colonnes.
- Que synchroniser ? Deux grandes options radio (lentilles, l'option choisie cerclée d'encre) : tous les commerces, ou seulement les résultats filtrés (avec le filtre en clair).
- Synchroniser (principal). Pendant la synchronisation : barre, « 412 sur 1 284 », durée, Annuler.
- Bilan de la dernière synchronisation : quatre chiffres (créées, mises à jour, inchangées, erreurs), puis chaque erreur en une ligne avec le commerce et la cause en phrase.
- États : vide (jamais synchronisé), chargement, erreur réseau (arrêt à 412, reprise possible), clé manquante (Notion non connecté : état vide avec « Connecter Notion »), textes longs.

### 8. Réglages (`08-reglages.html`)

- Sommaire collant à gauche (200 px), sections à droite (720 px au plus), en listes groupées façon Réglages Système. Sous le titre : la phrase sur le trousseau.
- Sections : Compte et signature ; Envoi des emails (mode test avec verrou, plafond par jour en pas de 5, délai avant nouveau contact, serveur SMTP, adresse, mot de passe d'application, « Envoyer un email de test » et date du dernier test réussi) ; Clés et connexions (clé API masquée, état de la dernière connexion, « Tester la connexion ») ; Notion (jeton, lien, « Mettre à jour les colonnes ») ; Mise à jour automatique hebdomadaire (interrupteur, zones suivies en jetons, jour et heure) ; Apparence (thème Système / Clair / Sombre, réduire la transparence) ; Diagnostic (Lancer, résultats en lignes, Copier le rapport, sans secret dedans) ; Mises à jour de l'app (version, nouvelle version, installation automatique) ; Données (importer une base existante, exporter).
- États : clé manquante (champ vide en erreur avec la conséquence), erreur (test d'envoi refusé, message sous la ligne), textes longs.

---

## 9. États transverses

| État | Règle |
|---|---|
| Vide (premier usage) | État vide centré : icône, titre, une phrase qui dit quoi faire, un bouton qui y mène. Jamais un tableau vide avec ses en-têtes seuls. |
| Chargement | Moins de 100 ms : rien. 100 ms à 1 s : rotation dans le bouton ou la ligne concernée. Plus de 1 s : squelettes à la forme du contenu, et la tâche dans la barre latérale si elle dure. |
| Erreur réseau | Dire ce qui ne marche pas, ce qui est gardé, ce qui reste utilisable, et proposer Réessayer. Une tâche interrompue passe en pause (reflet arrêté) et reprend d'où elle était. |
| Clé manquante | La fonction concernée est désactivée, jamais cachée. Une phrase dit pourquoi et un bouton mène au bon endroit de Réglages. Le reste de l'écran fonctionne. |
| Très longue liste | Tableau virtualisé : hauteur de ligne fixe (36 px), seules les lignes visibles plus 10 au-dessus et 10 en dessous sont dans le DOM, deux lignes d'espacement donnent la hauteur totale. La lentille de sélection se place par l'index. Aucune animation d'entrée au défilement. Le tri et le filtrage se font sur les données, pas sur le DOM. La carte regroupe les points (`chunkedLoading`). |
| Textes longs | Une ligne de tableau ne passe jamais à la ligne : points de suspension et attribut `title`. La fiche, les feuilles et les bannières passent à la ligne (`overflow-wrap: anywhere` pour les adresses et domaines). Un jeton fait 300 px au plus. |

---

## 10. Accessibilité

- **Contraste AA** : texte principal ≥ 13:1, texte secondaire ≥ 5,9:1 en clair et 7,6:1 en sombre ; couleurs d'état ≥ 5:1 sur fond clair. Vérifier les mêmes rapports sur le verre : `--glass-bg-strong` (72 %) garde le texte au-dessus de 4,5:1 même sur un fond sombre de carte.
- **Focus visible** partout : anneau de 2 px `--focus-ring`, décalé de 2 px. Il ne s'affiche qu'au clavier (`:focus-visible`, et `data-input="pointer"` après un clic pour les focus donnés par le script).
- **Tout au clavier** : barre latérale (liens), tableau (Tab une fois, puis flèches), fiche (Tab), contrôles segmentés (flèches), feuilles (focus piégé, Échap), popovers (Échap), carte (marqueurs focusables de Leaflet, zoom au clavier).
- **Rôles** : `progressbar` avec valeurs, `aria-live="polite"` pour les toasts et le journal, `aria-sort` sur la colonne triée, `aria-current="page"` dans la navigation, `aria-modal` sur les feuilles, `inert` sur la fiche fermée.
- **Préférences système** suivies en direct : moins d'animations (§ 6.4), moins de transparence (§ 5.6), contraste renforcé (§ 5.7), thème.
- Cibles de clic : 26 px au moins dans les listes denses, 32 px pour les boutons ailleurs.

---

## 11. Textes de l'interface

- Vouvoiement, phrases courtes, des faits plutôt que des adjectifs.
- Boutons : un verbe et son objet (« Rédiger 13 brouillons », « Mettre à jour les colonnes »).
- Erreurs : la cause, puis ce qu'il faut faire, sans reproche (« smtp.example.com refuse ce mot de passe. Vérifiez qu'il s'agit d'un mot de passe d'application, pas de celui du compte. »).
- Les problèmes de site sont écrits pour être lus au commerçant : « Pas adapté au mobile », « Copyright de 2019 », « Site lent : 6,4 s pour s'afficher ».
- Typographie française : § 3. Pas de tiret cadratin, pas d'emoji.

---

## 12. Implémentation

- **Plateformes** : Tauri, WebView2 (Windows) d'abord, puis WKWebView (macOS), puis une version web. Rien ne dépend d'une plateforme ; aucune police ni icône Apple.
- **Fonctions CSS utilisées** : `backdrop-filter`, `linear()`, `@property`, `:has()`, `inert`, `color-scheme`, `prefers-reduced-motion`, `prefers-reduced-transparency`, `prefers-contrast`. Vérifier leur prise en charge sur les versions minimales visées de WebView2 et de WKWebView ; pour toute requête média non prise en charge, l'attribut correspondant sur `<html>` reste à `full` et l'interrupteur de Réglages prend le relais.
- `backdrop-filter` : écrire aussi la forme préfixée `-webkit-backdrop-filter` pour les anciennes versions de WebKit.
- **Icônes** : Lucide (licence ISC), trait 1,75, tailles 12, 14, 16, 19 et 22 px. Les noms utilisés sont dans `commun.js` (objet `P`).
- **Carte** : Leaflet avec les tuiles OpenStreetMap et l'attribution « © contributeurs OpenStreetMap » toujours visible. Les maquettes chargent Leaflet 1.9.4 et Leaflet.markercluster 1.5.3 ; Leaflet 2.0 est encore en préversion au 21 décembre 2026.
- **Fenêtre** : sous Windows, la barre de titre native reste au-dessus du contenu. Sous macOS, une barre de titre transparente (« overlay ») laisse la barre latérale monter jusqu'en haut, avec 28 px réservés aux boutons de fenêtre [à vérifier dans la configuration Tauri].
- **Thème** : `data-theme` sur `<html>`, choisi au démarrage selon `prefers-color-scheme`, puis selon Réglages, Apparence. Le passage clair ↔ sombre n'est pas animé.
- **Tableau** : composant virtualisé maison ou bibliothèque, à condition de garder la structure `<table>` (ou les rôles `grid` équivalents), la hauteur fixe de 36 px et la lentille positionnée par l'index.

---

## 13. Données d'exemple

Tout est inventé : noms de commerces, adresses (rues réelles de Saint-Étienne, numéros et commerces inventés), domaines. Les téléphones viennent des plages **01 99 00** et **06 39 98**, que l'Arcep réserve à la fiction : ils ne sonnent chez personne. L'utilisateur fictif est Camille Durand, Atelier Verso, `camille@example.com` (domaine réservé).

---

## 14. Écarts avec le brief d'origine

- Le brief écartait le « verre dépoli appuyé ». La direction choisie le 21 décembre 2026 en fait le cœur du design ; les règles de § 5 en limitent l'usage aux surfaces flottantes, avec un rendu opaque garanti.
- L'accent est graphite (l'encre), pas une couleur : la couleur est réservée à l'état du site.
- Le potentiel n'a pas de couleur, seulement une graisse.
- La fiche flotte au-dessus du contenu au lieu d'être collée au bord : c'est ce qui permet à la lentille de sélection de passer dessous.
