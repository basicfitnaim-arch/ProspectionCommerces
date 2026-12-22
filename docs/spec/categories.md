# Module `categories`

Rôle : liste fermée des catégories commerciales et des types précis, avec leur traduction en tags OpenStreetMap.
Données constantes et trois fonctions pures. Aucune dépendance, aucun réseau, aucun fichier.

Cas de référence : `tests/fixtures/overpass.json`, sections `categories`, `types` et `classement`.

## Les 8 catégories

L'ordre du tableau est l'ordre d'affichage et l'ordre des requêtes.

| Clé | Libellé affiché | Icône | Libellé de repli |
|---|---|---|---|
| `boutiques` | Boutiques | 🛍️ | Boutique |
| `restaurants` | Restaurants, cafés, bars | 🍽️ | Restauration |
| `artisans` | Artisans & auto | 🔨 | Artisan |
| `beaute` | Beauté & bien-être | 💇 | Beauté |
| `sante` | Santé | ⚕️ | Santé |
| `services` | Services & bureaux | 💼 | Services |
| `hebergement` | Hôtels & hébergement | 🛏️ | Hébergement |
| `loisirs` | Loisirs & culture | 🎭 | Loisirs |

`group_options()` renvoie cette liste, dans cet ordre, sous la forme `[{"key", "label", "icon"}]`. Elle sert à l'interface et à la
validation des paramètres : une clé absente de cette liste est ignorée par les routes.

## Filtres et types par catégorie

Chaque filtre est un morceau de requête Overpass, recopié tel quel (voir `osm.md`). Un objet appartient au résultat dès qu'UN filtre
de la catégorie correspond. Les regex d'Overpass sont ancrées : `restaurant;bar` ne correspond pas à `^(restaurant|bar)$`.

Une clé absente satisfait `!~` : `["healthcare"]["amenity"!~"^(hospital)$"]` accepte un objet sans `amenity`.

Il y a 185 types. Chaque type est couvert par les filtres de sa catégorie, et d'elle seule (vérifié par
`test_chaque_type_est_trouve_par_sa_categorie`).

### `boutiques` — Boutiques (73 types)

```
["shop"]["shop"!~"^(vacant|hairdresser|beauty|cosmetics|massage|tattoo|optician|hearing_aids|medical_supply|car|car_repair|car_parts|motorcycle|tyres)$"]
```

| Tag | Libellé |
|---|---|
| `shop=bakery` | Boulangerie |
| `shop=pastry` | Pâtisserie |
| `shop=butcher` | Boucherie |
| `shop=cheese` | Fromagerie |
| `shop=greengrocer` | Primeur |
| `shop=deli` | Épicerie fine |
| `shop=convenience` | Épicerie |
| `shop=supermarket` | Supermarché |
| `shop=wine` | Caviste |
| `shop=alcohol` | Caviste |
| `shop=beverages` | Boissons |
| `shop=chocolate` | Chocolaterie |
| `shop=confectionery` | Confiserie |
| `shop=coffee` | Torréfacteur / café |
| `shop=tea` | Thé |
| `shop=seafood` | Poissonnerie |
| `shop=organic` | Bio |
| `shop=farm` | Produits de la ferme |
| `shop=clothes` | Vêtements |
| `shop=shoes` | Chaussures |
| `shop=boutique` | Boutique de mode |
| `shop=fashion_accessories` | Accessoires de mode |
| `shop=bag` | Maroquinerie |
| `shop=jewelry` | Bijouterie |
| `shop=watches` | Horlogerie |
| `shop=florist` | Fleuriste |
| `shop=gift` | Cadeaux |
| `shop=books` | Librairie |
| `shop=stationery` | Papeterie |
| `shop=newsagent` | Presse |
| `shop=tobacco` | Tabac |
| `shop=e-cigarette` | Cigarette électronique |
| `shop=furniture` | Meubles |
| `shop=interior_decoration` | Décoration |
| `shop=houseware` | Arts de la table |
| `shop=hardware` | Quincaillerie |
| `shop=doityourself` | Bricolage |
| `shop=garden_centre` | Jardinerie |
| `shop=electronics` | Électronique |
| `shop=mobile_phone` | Téléphonie |
| `shop=computer` | Informatique |
| `shop=sports` | Sport |
| `shop=bicycle` | Vélos |
| `shop=outdoor` | Plein air |
| `shop=toys` | Jouets |
| `shop=games` | Jeux |
| `shop=music` | Musique |
| `shop=musical_instrument` | Instruments de musique |
| `shop=art` | Galerie / art |
| `shop=craft` | Loisirs créatifs |
| `shop=frame` | Encadrement |
| `shop=photo` | Photo |
| `shop=pet` | Animalerie |
| `shop=second_hand` | Dépôt-vente / occasion |
| `shop=charity` | Boutique solidaire |
| `shop=antiques` | Antiquités |
| `shop=variety_store` | Bazar |
| `shop=dry_cleaning` | Pressing |
| `shop=laundry` | Laverie |
| `shop=tailor` | Retouches / couture |
| `shop=copyshop` | Reprographie |
| `shop=travel_agency` | Agence de voyages |
| `shop=funeral_directors` | Pompes funèbres |
| `shop=locksmith` | Serrurier |
| `shop=kitchen` | Cuisines |
| `shop=bed` | Literie |
| `shop=lighting` | Luminaires |
| `shop=fabric` | Tissus |
| `shop=perfumery` | Parfumerie |
| `shop=erotic` | Boutique érotique |
| `shop=video_games` | Jeux vidéo |
| `shop=ticket` | Billetterie |
| `shop=lottery` | Loterie |

### `restaurants` — Restaurants, cafés, bars (8 types)

```
["amenity"~"^(restaurant|cafe|fast_food|bar|pub|ice_cream|biergarten|food_court)$"]
```

| Tag | Libellé |
|---|---|
| `amenity=restaurant` | Restaurant |
| `amenity=cafe` | Café |
| `amenity=fast_food` | Restauration rapide |
| `amenity=bar` | Bar |
| `amenity=pub` | Pub |
| `amenity=ice_cream` | Glacier |
| `amenity=biergarten` | Brasserie |
| `amenity=food_court` | Aire de restauration |

### `artisans` — Artisans & auto (37 types)

```
["craft"]
["shop"~"^(car|car_repair|car_parts|motorcycle|tyres)$"]
```

| Tag | Libellé |
|---|---|
| `shop=car` | Concession auto |
| `shop=car_repair` | Garage |
| `shop=car_parts` | Pièces auto |
| `shop=motorcycle` | Moto |
| `shop=tyres` | Pneus |
| `craft=carpenter` | Menuisier |
| `craft=electrician` | Électricien |
| `craft=plumber` | Plombier |
| `craft=painter` | Peintre |
| `craft=builder` | Maçon / bâtiment |
| `craft=roofer` | Couvreur |
| `craft=hvac` | Chauffagiste |
| `craft=locksmith` | Serrurier |
| `craft=shoemaker` | Cordonnier |
| `craft=tailor` | Couturier |
| `craft=jeweller` | Bijoutier |
| `craft=watchmaker` | Horloger |
| `craft=photographer` | Photographe |
| `craft=gardener` | Paysagiste |
| `craft=glaziery` | Vitrier |
| `craft=key_cutter` | Clés minute |
| `craft=upholsterer` | Tapissier |
| `craft=metal_construction` | Métallier |
| `craft=stonemason` | Tailleur de pierre |
| `craft=confectionery` | Confiseur |
| `craft=brewery` | Brasseur |
| `craft=winery` | Viticulteur |
| `craft=caterer` | Traiteur |
| `craft=printer` | Imprimeur |
| `craft=sign_maker` | Enseignes |
| `craft=tiler` | Carreleur |
| `craft=floorer` | Poseur de sols |
| `craft=window_construction` | Menuiserie fenêtres |
| `craft=cabinet_maker` | Ébéniste |
| `craft=hairdresser` | Coiffeur |
| `craft=dressmaker` | Couturière |
| `craft=pottery` | Potier |

### `beaute` — Beauté & bien-être (7 types)

```
["shop"~"^(hairdresser|beauty|cosmetics|massage|tattoo)$"]
["leisure"~"^(fitness_centre|sauna)$"]
```

| Tag | Libellé |
|---|---|
| `shop=hairdresser` | Coiffeur |
| `shop=beauty` | Institut de beauté |
| `shop=cosmetics` | Cosmétiques |
| `shop=massage` | Massage |
| `shop=tattoo` | Tatouage |
| `leisure=fitness_centre` | Salle de sport |
| `leisure=sauna` | Sauna / spa |

### `sante` — Santé (19 types)

```
["amenity"~"^(pharmacy|dentist|doctors|clinic|veterinary)$"]
["healthcare"]["amenity"!~"^(hospital)$"]
["shop"~"^(optician|hearing_aids|medical_supply)$"]
```

| Tag | Libellé |
|---|---|
| `shop=optician` | Opticien |
| `shop=hearing_aids` | Audioprothésiste |
| `shop=medical_supply` | Matériel médical |
| `amenity=pharmacy` | Pharmacie |
| `amenity=dentist` | Dentiste |
| `amenity=doctors` | Cabinet médical |
| `amenity=clinic` | Clinique |
| `amenity=veterinary` | Vétérinaire |
| `healthcare=physiotherapist` | Kinésithérapeute |
| `healthcare=psychotherapist` | Psychothérapeute |
| `healthcare=podiatrist` | Podologue |
| `healthcare=optometrist` | Optométriste |
| `healthcare=nurse` | Infirmier |
| `healthcare=alternative` | Médecine douce |
| `healthcare=laboratory` | Laboratoire |
| `healthcare=speech_therapist` | Orthophoniste |
| `healthcare=dentist` | Dentiste |
| `healthcare=doctor` | Médecin |
| `healthcare=pharmacy` | Pharmacie |

### `services` — Services & bureaux (23 types)

```
["office"~"^(estate_agent|insurance|lawyer|accountant|architect|notary|tax_advisor|financial|travel_agent|employment_agency|it|company|consulting|graphic_design|photographer|coworking)$"]
["amenity"~"^(driving_school|car_wash|car_rental|bicycle_rental|language_school|music_school|dancing_school)$"]
```

| Tag | Libellé |
|---|---|
| `amenity=driving_school` | Auto-école |
| `amenity=car_wash` | Lavage auto |
| `amenity=car_rental` | Location de voitures |
| `amenity=bicycle_rental` | Location de vélos |
| `amenity=language_school` | École de langues |
| `amenity=music_school` | École de musique |
| `amenity=dancing_school` | École de danse |
| `office=estate_agent` | Agence immobilière |
| `office=insurance` | Assurance |
| `office=lawyer` | Avocat |
| `office=accountant` | Expert-comptable |
| `office=architect` | Architecte |
| `office=notary` | Notaire |
| `office=tax_advisor` | Conseil fiscal |
| `office=financial` | Conseil financier |
| `office=travel_agent` | Agence de voyages |
| `office=employment_agency` | Agence d'intérim |
| `office=it` | Informatique |
| `office=company` | Entreprise |
| `office=consulting` | Conseil |
| `office=graphic_design` | Graphiste |
| `office=photographer` | Photographe |
| `office=coworking` | Coworking |

### `hebergement` — Hôtels & hébergement (7 types)

```
["tourism"~"^(hotel|guest_house|hostel|motel|apartment|chalet|camp_site)$"]
```

| Tag | Libellé |
|---|---|
| `tourism=hotel` | Hôtel |
| `tourism=guest_house` | Chambre d'hôtes |
| `tourism=hostel` | Auberge de jeunesse |
| `tourism=motel` | Motel |
| `tourism=apartment` | Location meublée |
| `tourism=chalet` | Gîte |
| `tourism=camp_site` | Camping |

### `loisirs` — Loisirs & culture (11 types)

```
["amenity"~"^(cinema|theatre|nightclub|arts_centre|events_venue)$"]
["leisure"~"^(sports_centre|dance|escape_game|bowling_alley|amusement_arcade|trampoline_park)$"]
```

| Tag | Libellé |
|---|---|
| `amenity=cinema` | Cinéma |
| `amenity=theatre` | Théâtre |
| `amenity=nightclub` | Discothèque |
| `amenity=arts_centre` | Centre culturel |
| `amenity=events_venue` | Salle de réception |
| `leisure=sports_centre` | Centre sportif |
| `leisure=dance` | Salle de danse |
| `leisure=escape_game` | Escape game |
| `leisure=bowling_alley` | Bowling |
| `leisure=amusement_arcade` | Salle de jeux |
| `leisure=trampoline_park` | Trampoline park |

## Catégorie, libellé et tag d'un commerce

`classify(tags) -> (catégorie, libellé, tag principal)`, à partir des tags OSM de l'objet.

Ordre des clés : `shop`, `amenity`, `craft`, `tourism`, `leisure`, `office`, `healthcare`.

### 1. Tag principal

1. Première clé, dans l'ordre ci-dessus, dont `clé=valeur` figure dans la table des types. Une valeur vide compte comme absente.
2. Sinon, première clé présente et non vide, même si sa valeur est inconnue (`shop=yes`, `craft=basket_maker`).
3. Sinon, chaîne vide.

### 2. Libellé

1. Libellé du type s'il est dans la table.
2. Sinon `<libellé de repli de la catégorie> (<valeur>)`, où `_` devient une espace : `craft=basket_maker` → `Artisan (basket maker)`.
3. Sans tag principal : le libellé de repli seul (`Loisirs`). Le repli `Commerce` prévu pour une catégorie inconnue n'est jamais atteint.

### 3. Catégorie — comportement voulu

La catégorie se déduit du **tag principal**, jamais des autres tags ([B119](../audit/BUGS.md#b119)) :

1. tag présent dans la table : la catégorie de ce type ;
2. sinon : la première catégorie (ordre du premier tableau) dont un filtre correspond à ce seul tag ;
3. sinon : `loisirs`.

Exemples :

| Tags | Catégorie | Libellé | Tag principal |
|---|---|---|---|
| `shop=bakery`, `amenity=cafe` | `boutiques` | Boulangerie | `shop=bakery` |
| `amenity=theatre`, `tourism=attraction` | `loisirs` | Théâtre | `amenity=theatre` |
| `tourism=hotel`, `amenity=restaurant` | `restaurants` | Restaurant | `amenity=restaurant` |
| `shop=yes` | `boutiques` | Boutique (yes) | `shop=yes` |
| aucun | `loisirs` | Loisirs | (vide) |

### Comportement Python actuel (pour comprendre les données existantes)

La catégorie est calculée à part, sur l'ensemble des tags, avec le premier test vrai :

| Ordre | Test | Catégorie |
|---|---|---|
| 1 | `shop` ∈ hairdresser, beauty, cosmetics, massage, tattoo — ou `leisure` ∈ fitness_centre, sauna | `beaute` |
| 2 | `shop` ∈ optician, hearing_aids, medical_supply — ou `amenity` ∈ pharmacy, dentist, doctors, clinic, veterinary — ou `healthcare` non vide | `sante` |
| 3 | `shop` ∈ car, car_repair, car_parts, motorcycle, tyres — ou `craft` non vide | `artisans` |
| 4 | `amenity` ∈ restaurant, cafe, fast_food, bar, pub, ice_cream, biergarten, food_court | `restaurants` |
| 5 | `shop` non vide | `boutiques` |
| 6 | `tourism` non vide, quelle que soit la valeur | `hebergement` |
| 7 | `office` non vide, quelle que soit la valeur — ou `amenity` ∈ driving_school, car_wash, car_rental, bicycle_rental, language_school, music_school, dancing_school | `services` |
| 8 | sinon | `loisirs` |

Les bases existantes contiennent donc des commerces mal rangés. Au premier démarrage de la version Rust, recalculer
`category_group` à partir de `osm_tag`.

## Un commerce, plusieurs types

Un même commerce peut correspondre à plusieurs types et plusieurs catégories. La catégorie enregistrée ne suffit pas pour savoir si
une recherche aurait dû le trouver ([B34](../audit/BUGS.md#b34), [B120](../audit/BUGS.md#b120)). La version Rust doit garder en base les 7 tags bruts ci-dessus et offrir une
fonction « ce filtre accepte-t-il ces tags ? » (présence, `=`, `~`, `!~`), utilisée à la fois pour la recherche dans la base et pour
décider qu'un commerce a disparu.

## Particularités à connaître

- 8 libellés existent en double : Caviste (`shop=wine`, `shop=alcohol`), Informatique, Agence de voyages, Serrurier, Coiffeur,
  Pharmacie, Dentiste, Photographe. Caviste, Pharmacie et Dentiste apparaissent deux fois dans la même liste.
- `shop=no` et `shop=yes` passent le filtre des boutiques ; `shop=vacant` en est exclu.
- La case « Toute la catégorie (y compris les types non listés) » n'apporte des types non listés que pour `boutiques`, `artisans` et
  `sante`. Pour les cinq autres, les filtres sont des listes fermées, identiques aux types affichés.
