//! Colonnes de la base Notion : leur schéma, leur association à celles de l'utilisateur, leurs valeurs.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::reglages::{Libelles, Reglages};
use crate::suivi::Statut;
use crate::texte::{couper, plier};
use crate::{Erreur, Res, temps};

pub const TITRE_BASE: &str = "Prospection commerces";

/// Ce qu'une colonne contient, et les types de Notion qui peuvent le porter. Le premier sert à la création.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Genre {
    Titre,
    Texte,
    Choix,
    Statut,
    Nombre,
    Date,
    Url,
    Telephone,
    Email,
    Personnes,
}

impl Genre {
    pub fn types(self) -> &'static [&'static str] {
        match self {
            Self::Titre => &["title"],
            Self::Texte => &["rich_text"],
            Self::Choix => &["select", "rich_text"],
            Self::Statut => &["select", "status"],
            Self::Nombre => &["number"],
            Self::Date => &["date"],
            Self::Url => &["url", "rich_text"],
            Self::Telephone => &["phone_number", "rich_text"],
            Self::Email => &["email", "rich_text"],
            Self::Personnes => &["people", "rich_text", "select"],
        }
    }
}

/// Nom français d'un type de colonne, tel que Notion l'affiche.
fn nom_du_type(genre: &str) -> &str {
    match genre {
        "title" => "Titre",
        "rich_text" => "Texte",
        "select" => "Sélection",
        "multi_select" => "Sélection multiple",
        "status" => "Statut",
        "number" => "Nombre",
        "date" => "Date",
        "url" => "URL",
        "phone_number" => "Téléphone",
        "email" => "Email",
        "people" => "Personne",
        "checkbox" => "Case à cocher",
        autre => autre,
    }
}

pub struct Colonne {
    pub nom: &'static str,
    pub genre: Genre,
    /// Choix proposés à la création, avec leur couleur.
    pub options: &'static [(&'static str, &'static str)],
}

const fn colonne(nom: &'static str, genre: Genre) -> Colonne {
    Colonne { nom, genre, options: &[] }
}

/// Couleur de chaque statut, dans l'ordre de [`Statut::TOUS`]. Le libellé vient des réglages.
const COULEURS_STATUT: [&str; 7] = ["blue", "yellow", "orange", "purple", "green", "gray", "red"];

/// Toutes les colonnes, dans l'ordre de création.
pub const COLONNES: [Colonne; 20] = [
    colonne("Nom", Genre::Titre),
    colonne("ID OSM", Genre::Texte),
    colonne("Catégorie", Genre::Choix),
    colonne("Adresse", Genre::Texte),
    colonne("Téléphone", Genre::Telephone),
    colonne("Email", Genre::Email),
    colonne("Site", Genre::Url),
    Colonne {
        nom: "État du site",
        genre: Genre::Choix,
        options: &[
            ("Site non trouvé (à vérifier)", "purple"),
            ("Cassé", "red"),
            ("Faible", "orange"),
            ("Correct", "green"),
            ("Non vérifiable (à regarder)", "gray"),
        ],
    },
    colonne("Score", Genre::Nombre),
    colonne("Priorité", Genre::Nombre),
    colonne("Raison priorité", Genre::Texte),
    colonne("Problèmes", Genre::Texte),
    colonne("Lien OSM", Genre::Url),
    colonne("Dernière analyse", Genre::Date),
    colonne(STATUT, Genre::Statut),
    colonne(ASSIGNE, Genre::Personnes),
    colonne(RELANCE, Genre::Date),
    Colonne {
        nom: POTENTIEL,
        genre: Genre::Choix,
        options: &[("Fort", "green"), ("Moyen", "yellow"), ("Faible", "gray")],
    },
    colonne(NOTE, Genre::Texte),
    colonne(EMAIL_ENVOYE, Genre::Date),
];

pub const ID_OSM: &str = "ID OSM";
pub const STATUT: &str = "Statut";
pub const ASSIGNE: &str = "Assigné à";
pub const RELANCE: &str = "Relancer le";
pub const POTENTIEL: &str = "Potentiel";
pub const NOTE: &str = "Note potentiel";
pub const EMAIL_ENVOYE: &str = "Email envoyé le";

/// Contenu d'une case, sans le détail de l'API.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Valeur {
    #[default]
    Vide,
    Texte(String),
    Nombre(f64),
}

impl Valeur {
    pub fn texte(t: &str) -> Self {
        if t.trim().is_empty() { Self::Vide } else { Self::Texte(t.into()) }
    }

    pub fn option(t: Option<&str>) -> Self {
        t.map_or(Self::Vide, Self::texte)
    }

    pub fn nombre(n: Option<i64>) -> Self {
        n.map_or(Self::Vide, |n| Self::Nombre(n as f64))
    }

    pub fn est_vide(&self) -> bool {
        *self == Self::Vide
    }

    pub fn lue(&self) -> Option<&str> {
        match self {
            Self::Texte(t) => Some(t),
            _ => None,
        }
    }

    /// Même contenu ? Deux dates à moins d'une minute sont égales : Notion peut les arrondir.
    pub fn egale(&self, autre: &Self, genre: Genre) -> bool {
        match (genre, self, autre) {
            (Genre::Date, Self::Texte(a), Self::Texte(b)) => {
                let ecart = temps::lire(a).zip(temps::lire(b)).map(|(a, b)| (a - b).num_seconds().abs());
                a == b || ecart.is_some_and(|s| s < 60)
            }
            _ => self == autre,
        }
    }
}

/// Coupe un texte à `n` unités UTF-16, sans casser un caractère : c'est la plus prudente des façons de compter.
fn couper_utf16(texte: &str, n: usize) -> String {
    let mut reste = n;
    texte
        .chars()
        .take_while(|c| {
            let place = c.len_utf16() <= reste;
            reste = reste.saturating_sub(c.len_utf16());
            place
        })
        .collect()
}

/// Met une valeur aux limites de Notion pour ce type de colonne.
fn ajuster(valeur: Valeur, genre: &str) -> Valeur {
    match valeur {
        Valeur::Texte(t) => Valeur::Texte(match genre {
            "select" | "status" => couper(&t, 100).replace(',', " "),
            "phone_number" | "email" => couper_utf16(&t, 200),
            "date" => t,
            _ => couper_utf16(&t, 2000),
        }),
        autre => autre,
    }
}

/// Valeur au format de l'API, pour une colonne de ce type.
fn en_json(valeur: &Valeur, genre: &str) -> Value {
    let contenu = match (genre, valeur) {
        ("title" | "rich_text", Valeur::Texte(t)) => json!([{ "type": "text", "text": { "content": t } }]),
        ("title" | "rich_text", _) => json!([]),
        ("select" | "status", Valeur::Texte(t)) => json!({ "name": t }),
        ("date", Valeur::Texte(t)) => json!({ "start": t }),
        (_, Valeur::Texte(t)) => json!(t),
        (_, Valeur::Nombre(n)) if n.fract() == 0.0 => json!(*n as i64),
        (_, Valeur::Nombre(n)) => json!(n),
        (_, Valeur::Vide) => Value::Null,
    };
    let mut objet = Map::new();
    objet.insert(genre.into(), contenu);
    Value::Object(objet)
}

/// Lit une case renvoyée par l'API.
fn depuis_json(propriete: &Value) -> Valeur {
    let genre = propriete["type"].as_str().unwrap_or_default();
    let brut = &propriete[genre];
    let texte = match genre {
        "title" | "rich_text" => brut
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m["plain_text"].as_str().or_else(|| m["text"]["content"].as_str()))
            .collect(),
        "select" | "status" => brut["name"].as_str().unwrap_or_default().to_string(),
        "date" => brut["start"].as_str().unwrap_or_default().to_string(),
        "people" => {
            let noms = brut.as_array().into_iter().flatten().map(|p| p["name"].as_str().unwrap_or("?"));
            noms.collect::<Vec<_>>().join(", ")
        }
        "number" => return brut.as_f64().map_or(Valeur::Vide, Valeur::Nombre),
        _ => brut.as_str().unwrap_or_default().to_string(),
    };
    Valeur::texte(&texte)
}

/// Une colonne de la base de l'utilisateur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ColonneNotion {
    pub nom: String,
    pub id: String,
    #[serde(rename = "type")]
    pub genre: String,
    pub options: Vec<String>,
}

/// La base de l'utilisateur, et la colonne qui correspond à chacune de celles de l'app.
#[derive(Debug, Clone, Default)]
pub struct Structure {
    pub source: String,
    pub toutes: Vec<ColonneNotion>,
    associees: BTreeMap<&'static str, ColonneNotion>,
    /// Colonnes absentes, sans celles que l'utilisateur a refusées.
    pub manquantes: Vec<&'static str>,
    pub mauvais_types: Vec<String>,
}

impl Structure {
    /// Lit la réponse de `GET /data_sources/{id}`.
    pub fn lire(source: &str, reponse: &Value, reglages: &Reglages) -> Res<Self> {
        let proprietes = reponse["properties"]
            .as_object()
            .ok_or_else(|| Erreur::service("La réponse de Notion est illisible, réessayez plus tard."))?;
        let toutes: Vec<ColonneNotion> = proprietes
            .iter()
            .map(|(nom, p)| {
                let genre = p["type"].as_str().unwrap_or_default();
                let options = p[genre]["options"].as_array().into_iter().flatten();
                ColonneNotion {
                    nom: nom.clone(),
                    id: p["id"].as_str().unwrap_or(nom).to_string(),
                    genre: genre.into(),
                    options: options.filter_map(|o| o["name"].as_str().map(String::from)).collect(),
                }
            })
            .collect();
        let mut structure = Self { source: source.into(), toutes, ..Default::default() };
        for c in &COLONNES {
            let voulu = nom_voulu(c.nom, reglages);
            let trouvee = structure.toutes.iter().find(|t| match c.genre {
                Genre::Titre => t.genre == "title",
                _ => t.nom == voulu,
            });
            match trouvee {
                Some(t) if c.genre.types().contains(&t.genre.as_str()) => {
                    structure.associees.insert(c.nom, t.clone());
                }
                Some(t) => structure.mauvais_types.push(format!(
                    "La colonne « {} » est de type « {} » dans Notion, l'app attend « {} ».",
                    t.nom,
                    nom_du_type(&t.genre),
                    nom_du_type(c.genre.types()[0])
                )),
                None if reglages.notion.colonnes_refusees.iter().any(|r| r == c.nom) => {}
                None => structure.manquantes.push(c.nom),
            }
        }
        Ok(structure)
    }

    pub fn colonne(&self, nom: &str) -> Option<&ColonneNotion> {
        self.associees.get(nom)
    }

    /// Valeur d'une fiche, vide si la colonne n'existe pas.
    pub fn valeur(&self, fiche: &Value, nom: &str) -> Valeur {
        self.colonne(nom).map_or(Valeur::Vide, |c| depuis_json(&fiche["properties"][&c.nom]))
    }

    /// Met une valeur aux limites de sa colonne. `None` si la colonne n'existe pas.
    pub fn ajuster(&self, nom: &str, valeur: Valeur) -> Option<Valeur> {
        self.colonne(nom).map(|c| ajuster(valeur, &c.genre))
    }

    /// Objet `properties` à envoyer.
    pub fn proprietes<'a>(&self, valeurs: impl IntoIterator<Item = (&'a &'static str, &'a Valeur)>) -> Value {
        let mut objet = Map::new();
        for (nom, valeur) in valeurs {
            if let Some(c) = self.colonne(nom).filter(|c| c.genre != "people") {
                objet.insert(c.nom.clone(), en_json(valeur, &c.genre));
            }
        }
        Value::Object(objet)
    }

    /// Filtre « ID OSM est l'un de ceux-ci ».
    pub fn filtre_ids(&self, ids: &[String]) -> Option<Value> {
        let colonne = &self.colonne(ID_OSM)?.nom;
        let conditions: Vec<Value> =
            ids.iter().map(|id| json!({ "property": colonne, "rich_text": { "equals": id } })).collect();
        Some(json!({ "or": conditions }))
    }

    /// Libellé exact d'un statut dans Notion : la casse et les accents peuvent différer de ceux des réglages.
    pub fn libelle(&self, statut: Statut, libelles: &Libelles) -> Option<String> {
        let options = &self.colonne(STATUT)?.options;
        options.iter().find(|o| role(o, libelles) == Some(statut)).cloned()
    }

    /// Statuts dont le libellé n'est pas un choix de la colonne de Notion.
    pub fn roles_absents(&self, libelles: &Libelles) -> Vec<Statut> {
        Statut::TOUS.into_iter().filter(|s| self.libelle(*s, libelles).is_none()).collect()
    }

    /// Choix de Notion que l'app ne sait pas lire.
    pub fn libelles_inconnus(&self, libelles: &Libelles) -> Vec<String> {
        let options = self.colonne(STATUT).map(|c| c.options.as_slice()).unwrap_or_default();
        options.iter().filter(|o| role(o, libelles).is_none()).cloned().collect()
    }

    /// Pourquoi un envoi réel d'emails est interdit : l'app ne saurait pas lire un refus (OPT-5).
    pub fn envoi_bloque(&self, libelles: &Libelles) -> Option<String> {
        if self.colonne(STATUT).is_none() {
            return Some(
                "Envoi réel bloqué : la colonne « Statut » de Notion n'est pas associée. Choisissez-la dans les Réglages."
                    .into(),
            );
        }
        let absents: Vec<String> = self
            .roles_absents(libelles)
            .into_iter()
            .filter(|s| s.est_ferme())
            .map(|s| format!("« {} »", libelles.de(s)))
            .collect();
        (!absents.is_empty()).then(|| {
            format!(
                "Envoi réel bloqué : {} n'existe pas parmi les statuts de Notion. Ajoutez ce choix dans Notion, ou changez \
                 le libellé dans les Réglages.",
                absents.join(", ")
            )
        })
    }

    /// Refuse d'écrire tant que les colonnes ne conviennent pas (B23, OPT-5).
    pub fn exiger(&self) -> Res<()> {
        if !self.mauvais_types.is_empty() {
            return Err(Erreur::Accord {
                code: "notion_types".into(),
                message: format!(
                    "{} Changez le type dans Notion, ou associez une autre colonne dans les Réglages.",
                    self.mauvais_types.join(" ")
                ),
            });
        }
        if !self.manquantes.is_empty() {
            let noms: Vec<String> = self.manquantes.iter().map(|n| format!("« {n} »")).collect();
            return Err(Erreur::Accord {
                code: "notion_colonnes".into(),
                message: format!("Il manque des colonnes dans votre base Notion : {}. Les ajouter ?", noms.join(", ")),
            });
        }
        if self.colonne(ID_OSM).is_none() {
            return Err(Erreur::Accord {
                code: "notion_id_osm".into(),
                message:
                    "La colonne « ID OSM » est nécessaire : elle évite les fiches en double. Ajoutez-la, ou associez \
                          une colonne de type « Texte » dans les Réglages."
                        .into(),
            });
        }
        Ok(())
    }
}

/// Nom de la colonne dans la base de l'utilisateur.
fn nom_voulu<'a>(nom: &'a str, reglages: &'a Reglages) -> &'a str {
    reglages.notion.colonnes.get(nom).map(|n| n.trim()).filter(|n| !n.is_empty()).unwrap_or(nom)
}

/// Définition de colonnes à créer, au format de l'API.
pub fn definitions(noms: &[&str], reglages: &Reglages) -> Value {
    let mut objet = Map::new();
    for c in COLONNES.iter().filter(|c| noms.contains(&c.nom)) {
        let genre = c.genre.types()[0];
        let choix: Vec<(String, &str)> = if c.genre == Genre::Statut {
            let libelles = Statut::TOUS.into_iter().map(|s| reglages.statuts.de(s).trim().replace(',', " "));
            libelles.zip(COULEURS_STATUT).collect()
        } else {
            c.options.iter().map(|(nom, couleur)| ((*nom).to_string(), *couleur)).collect()
        };
        let contenu = match genre {
            "select" => {
                let options: Vec<Value> = choix.iter().map(|(n, c)| json!({ "name": n, "color": c })).collect();
                json!({ "options": options })
            }
            "number" => json!({ "format": "number" }),
            _ => json!({}),
        };
        let mut definition = Map::new();
        definition.insert(genre.into(), contenu);
        objet.insert(nom_voulu(c.nom, reglages).into(), Value::Object(definition));
    }
    Value::Object(objet)
}

pub fn genre(nom: &str) -> Genre {
    COLONNES.iter().find(|c| c.nom == nom).map_or(Genre::Texte, |c| c.genre)
}

/// Statut d'un choix de Notion. Notion refuse les virgules : un libellé qui en contient s'y écrit sans.
pub fn role(option: &str, libelles: &Libelles) -> Option<Statut> {
    let sans_virgule = |s: &Statut| plier(&libelles.de(*s).trim().replace(',', " ")) == plier(option.trim());
    libelles.statut(option).or_else(|| Statut::TOUS.into_iter().find(sans_virgule))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limites_de_notion() {
        let long = "é🎯".repeat(2000);
        for (genre, limite) in
            [("rich_text", 2000), ("title", 2000), ("url", 2000), ("phone_number", 200), ("email", 200)]
        {
            let Valeur::Texte(t) = ajuster(Valeur::Texte(long.clone()), genre) else { panic!("{genre}") };
            assert!(t.encode_utf16().count() <= limite && t.encode_utf16().count() > limite - 2, "{genre}");
        }
        assert_eq!(ajuster(Valeur::texte("Bar, tabac"), "select"), Valeur::texte("Bar  tabac"));
        assert_eq!(en_json(&Valeur::Nombre(12.0), "number"), json!({ "number": 12 }));
        assert_eq!(en_json(&Valeur::Vide, "rich_text"), json!({ "rich_text": [] }));
        assert_eq!(en_json(&Valeur::Vide, "date"), json!({ "date": null }));
    }

    #[test]
    fn deux_ecritures_d_un_meme_instant() {
        let (a, b) = (Valeur::texte("2026-07-01T08:00:00+00:00"), Valeur::texte("2026-07-01T10:00:00.000+02:00"));
        assert!(a.egale(&b, Genre::Date) && !a.egale(&b, Genre::Texte));
        assert!(!a.egale(&Valeur::Vide, Genre::Date));
    }

    #[test]
    fn le_schema_reprend_les_libelles_de_l_utilisateur() {
        let mut r = Reglages::default();
        r.statuts.contacte = "Appelé".into();
        r.notion.colonnes.insert(STATUT.into(), "Étape".into());
        let d = definitions(&[STATUT, "Score"], &r);
        assert_eq!(d["Étape"]["select"]["options"][1], json!({ "name": "Appelé", "color": "yellow" }));
        assert_eq!(d["Score"], json!({ "number": { "format": "number" } }));
        assert_eq!(definitions(&COLONNES.map(|c| c.nom), &r).as_object().unwrap().len(), 20);
    }
}
