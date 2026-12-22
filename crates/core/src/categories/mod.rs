//! Catégories commerciales, types précis et leur traduction en étiquettes OpenStreetMap.
//!
//! Les filtres sont évalués sur le poste. La même fonction sert à chercher un commerce et à décider
//! qu'il a disparu : les deux réponses ne peuvent plus se contredire.

mod tables;

use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

use serde::Serialize;
pub use tables::{GROUPES, TYPES};

use crate::texte::plier;
use crate::{Erreur, Res};

/// Étiquettes OpenStreetMap d'un objet.
pub type Etiquettes = BTreeMap<String, String>;

/// Clés qui peuvent porter l'activité d'un commerce, de la plus parlante à la moins parlante.
pub const CLES: [&str; 7] = ["shop", "amenity", "craft", "tourism", "leisure", "office", "healthcare"];

#[derive(Debug)]
pub struct Groupe {
    pub cle: &'static str,
    pub libelle: &'static str,
    pub icone: &'static str,
    pub repli: &'static str,
    pub filtres: &'static [&'static [Condition]],
}

#[derive(Debug)]
pub struct TypeCommerce {
    pub tag: &'static str,
    pub libelle: &'static str,
    pub groupe: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct Condition {
    pub cle: &'static str,
    pub test: Test,
}

#[derive(Debug, Clone, Copy)]
pub enum Test {
    Present,
    Parmi(&'static [&'static str]),
    HorsDe(&'static [&'static str]),
}

/// Une étiquette peut porter plusieurs activités : `shop=bakery;pastry` (D30).
fn valeurs(valeur: &str) -> impl Iterator<Item = &str> {
    valeur.split(';').map(str::trim).filter(|v| !v.is_empty())
}

impl Condition {
    fn accepte(&self, etiquettes: &Etiquettes) -> bool {
        let valeur = etiquettes.get(self.cle).map(String::as_str);
        match self.test {
            Test::Present => valeur.is_some(),
            Test::Parmi(liste) => valeur.is_some_and(|v| valeurs(v).any(|v| liste.contains(&v))),
            Test::HorsDe(liste) => valeur.is_none_or(|v| valeurs(v).any(|v| !liste.contains(&v))),
        }
    }

    /// Écriture dans le langage d'Overpass.
    fn overpass(&self) -> String {
        match self.test {
            Test::Present => format!("[\"{}\"]", self.cle),
            Test::Parmi(liste) => format!("[\"{}\"~\"^({})$\"]", self.cle, liste.join("|")),
            Test::HorsDe(liste) => format!("[\"{}\"!~\"^({})$\"]", self.cle, liste.join("|")),
        }
    }
}

static PAR_TAG: LazyLock<HashMap<&'static str, &'static TypeCommerce>> =
    LazyLock::new(|| TYPES.iter().map(|t| (t.tag, t)).collect());

pub fn groupe(cle: &str) -> Option<&'static Groupe> {
    GROUPES.iter().find(|g| g.cle == cle)
}

pub fn type_connu(tag: &str) -> Option<&'static TypeCommerce> {
    PAR_TAG.get(tag).copied()
}

/// Ce que l'utilisateur veut chercher : des types précis, des catégories entières, ou les deux.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    types: Vec<&'static str>,
    groupes: Vec<&'static str>,
}

impl Selection {
    /// Les valeurs inconnues sont ignorées. Une sélection vide est refusée.
    pub fn nouvelle<T: AsRef<str>, G: AsRef<str>>(types: &[T], groupes: &[G]) -> Res<Self> {
        let mut selection = Self::default();
        for tag in types {
            if let Some(t) = type_connu(tag.as_ref())
                && !selection.types.contains(&t.tag)
            {
                selection.types.push(t.tag);
            }
        }
        for cle in groupes {
            if let Some(g) = groupe(cle.as_ref())
                && !selection.groupes.contains(&g.cle)
            {
                selection.groupes.push(g.cle);
            }
        }
        if selection.types.is_empty() && selection.groupes.is_empty() {
            return Err(Erreur::saisie("Choisissez au moins un type de commerce."));
        }
        Ok(selection)
    }

    pub fn accepte(&self, etiquettes: &Etiquettes) -> bool {
        self.types.iter().any(|tag| {
            tag.split_once('=')
                .is_some_and(|(cle, valeur)| etiquettes.get(cle).is_some_and(|v| valeurs(v).any(|v| v == valeur)))
        }) || self.groupes.iter().filter_map(|cle| groupe(cle)).any(|g| groupe_accepte(g, etiquettes))
    }

    /// Textes gardés dans l'historique des recherches.
    pub fn etiquettes(&self) -> Vec<String> {
        self.types.iter().chain(&self.groupes).map(|s| (*s).to_string()).collect()
    }

    /// Filtres d'une requête Overpass, un par ligne.
    pub fn filtres_overpass(&self) -> Vec<String> {
        let mut filtres = Vec::new();
        for tag in &self.types {
            if let Some((cle, valeur)) = tag.split_once('=') {
                filtres.push(format!("[\"{cle}\"=\"{valeur}\"]"));
            }
        }
        for g in self.groupes.iter().filter_map(|cle| groupe(cle)) {
            filtres.extend(g.filtres.iter().map(|f| f.iter().map(Condition::overpass).collect::<String>()));
        }
        filtres
    }

    pub fn types(&self) -> &[&'static str] {
        &self.types
    }

    pub fn groupes(&self) -> &[&'static str] {
        &self.groupes
    }
}

fn groupe_accepte(groupe: &Groupe, etiquettes: &Etiquettes) -> bool {
    groupe.filtres.iter().any(|filtre| filtre.iter().all(|c| c.accepte(etiquettes)))
}

/// Vrai si au moins une catégorie accepte cet objet : il peut entrer dans le catalogue.
pub fn est_un_commerce(etiquettes: &Etiquettes) -> bool {
    CLES.iter().any(|c| etiquettes.contains_key(*c))
        && !["no", "vacant"].contains(&etiquettes.get("shop").map_or("", String::as_str))
        && GROUPES.iter().any(|g| groupe_accepte(g, etiquettes))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Classement {
    pub category_group: String,
    pub category: String,
    pub osm_tag: String,
}

/// Catégorie, libellé et étiquette principale d'un commerce.
pub fn classer(etiquettes: &Etiquettes) -> Classement {
    let remplies =
        || CLES.iter().flat_map(|cle| etiquettes.get(*cle).into_iter().flat_map(|v| valeurs(v)).map(|v| (*cle, v)));
    if let Some(connu) = remplies().find_map(|(cle, valeur)| type_connu(&format!("{cle}={valeur}"))) {
        return Classement {
            category_group: connu.groupe.into(),
            category: connu.libelle.into(),
            osm_tag: connu.tag.into(),
        };
    }
    let Some((cle, valeur)) = remplies().next() else {
        return Classement { category_group: "loisirs".into(), category: "Loisirs".into(), osm_tag: String::new() };
    };
    let seule = Etiquettes::from([(cle.to_string(), valeur.to_string())]);
    let trouve =
        GROUPES.iter().find(|g| groupe_accepte(g, &seule)).or_else(|| groupe("loisirs")).unwrap_or(&GROUPES[0]);
    // « yes » ne dit rien de l'activité : le libellé de repli suffit (D29).
    let category = if valeur == "yes" {
        trouve.repli.to_string()
    } else {
        format!("{} ({})", trouve.repli, valeur.replace('_', " "))
    };
    Classement { category_group: trouve.cle.into(), category, osm_tag: format!("{cle}={valeur}") }
}

/// Catégorie déduite d'une étiquette seule, pour ranger une base existante (B119).
pub fn groupe_du_tag(osm_tag: &str) -> Option<&'static str> {
    if let Some(t) = type_connu(osm_tag) {
        return Some(t.groupe);
    }
    let (cle, valeur) = osm_tag.split_once('=')?;
    let seule = Etiquettes::from([(cle.to_string(), valeur.to_string())]);
    GROUPES.iter().find(|g| groupe_accepte(g, &seule)).map(|g| g.cle)
}

#[derive(Debug, Serialize)]
pub struct ChoixGroupe {
    pub key: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub types: Vec<ChoixType>,
}

#[derive(Debug, Serialize)]
pub struct ChoixType {
    pub label: &'static str,
    /// Un métier peut avoir plusieurs étiquettes : « Caviste » en a deux (D31).
    pub tags: Vec<&'static str>,
}

/// Les choix proposés à l'écran : un seul par métier dans chaque catégorie, dans l'ordre alphabétique.
pub fn choix() -> Vec<ChoixGroupe> {
    GROUPES
        .iter()
        .map(|g| {
            let mut types: Vec<ChoixType> = Vec::new();
            for t in TYPES.iter().filter(|t| t.groupe == g.cle) {
                match types.iter_mut().find(|c| c.label == t.libelle) {
                    Some(existant) => existant.tags.push(t.tag),
                    None => types.push(ChoixType { label: t.libelle, tags: vec![t.tag] }),
                }
            }
            types.sort_by_key(|t| plier(t.label));
            ChoixGroupe { key: g.cle, label: g.libelle, icon: g.icone, types }
        })
        .collect()
}
