//! Filtres et tri des commerces. Les mêmes servent au tableau, à la carte, à l'export, à la tournée,
//! aux emails et à Notion.
//!
//! Toutes les valeurs passent par des paramètres SQL, et les colonnes viennent d'une liste fermée.

use rusqlite::{Connection, ToSql};
use serde::{Deserialize, Deserializer, Serialize};

use crate::analyse::{EtatSite, Probleme};
use crate::base::commerces::{self, Commerce, JOINTURES};
use crate::potentiel::Potentiel;
use crate::suivi::Statut;
use crate::texte::{cle_zone, plier};
use crate::{Res, temps};

/// Relit un jeu enregistré. Ce qui ne se lit pas est laissé de côté.
pub fn relire(texte: &str) -> Filtres {
    if let Ok(f) = serde_json::from_str(texte) {
        return f;
    }
    let mut f = Filtres::default();
    let choix: serde_json::Map<String, serde_json::Value> = serde_json::from_str(texte).unwrap_or_default();
    for (cle, valeur) in choix {
        let mut essai = serde_json::to_value(&f).unwrap_or_default();
        essai[cle] = valeur;
        f = serde_json::from_value(essai).unwrap_or(f);
    }
    f
}

/// Valeur de filtre qui désigne une case vide (D80).
pub const VIDE: &str = "(vide)";
/// Libellé des commerces dont le site n'a pas encore été analysé.
pub const NON_ANALYSE: &str = "Non analysé";

/// Choix de l'utilisateur. Un champ absent n'agit pas, sauf les trois masquages du départ.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Filtres {
    #[serde(deserialize_with = "texte")]
    pub q: String,
    #[serde(deserialize_with = "liste")]
    pub states: Vec<String>,
    #[serde(deserialize_with = "liste")]
    pub cats: Vec<String>,
    #[serde(deserialize_with = "liste")]
    pub groups: Vec<String>,
    /// Rôles de statut, par exemple `contacte`.
    #[serde(deserialize_with = "liste")]
    pub statuses: Vec<String>,
    #[serde(deserialize_with = "liste")]
    pub potentials: Vec<String>,
    #[serde(deserialize_with = "liste")]
    pub zones: Vec<String>,
    #[serde(deserialize_with = "liste")]
    pub assigned: Vec<String>,
    #[serde(deserialize_with = "entier")]
    pub smin: Option<i64>,
    #[serde(deserialize_with = "entier")]
    pub smax: Option<i64>,
    #[serde(deserialize_with = "entier")]
    pub pmin: Option<i64>,
    #[serde(deserialize_with = "drapeau")]
    pub phone: bool,
    #[serde(deserialize_with = "drapeau")]
    pub email: bool,
    #[serde(deserialize_with = "drapeau")]
    pub nophone: bool,
    #[serde(deserialize_with = "drapeau")]
    pub hide_chains: bool,
    /// Masquer « Ne pas contacter ».
    #[serde(deserialize_with = "drapeau")]
    pub hide_dnc: bool,
    #[serde(deserialize_with = "drapeau")]
    pub show_gone: bool,
    /// Rappels dus aujourd'hui ou avant (P6).
    #[serde(deserialize_with = "drapeau")]
    pub relance_due: bool,
    /// Commerces apparus depuis la première recherche de leur zone (P13).
    #[serde(deserialize_with = "drapeau")]
    pub nouveaux: bool,
    #[serde(deserialize_with = "drapeau")]
    pub in_notion: bool,
    /// Seulement ces commerces.
    pub ids: Option<Vec<String>>,
    pub sort: Tri,
    pub dir: Sens,
}

impl Default for Filtres {
    fn default() -> Self {
        Self {
            q: String::new(),
            states: Vec::new(),
            cats: Vec::new(),
            groups: Vec::new(),
            statuses: Vec::new(),
            potentials: Vec::new(),
            zones: Vec::new(),
            assigned: Vec::new(),
            smin: None,
            smax: None,
            pmin: None,
            phone: false,
            email: false,
            nophone: false,
            hide_chains: true,
            hide_dnc: true,
            show_gone: false,
            relance_due: false,
            nouveaux: false,
            in_notion: false,
            ids: None,
            sort: Tri::default(),
            dir: Sens::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tri {
    #[default]
    Potential,
    Priority,
    Name,
    Category,
    SiteState,
    Score,
    #[serde(alias = "notion_status")]
    Status,
    Relance,
    FirstSeen,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sens {
    Asc,
    #[default]
    Desc,
}

/// Les anciens jeux de filtres sont en texte (`"a|b"`, `"1"`) : les deux écritures sont acceptées.
#[derive(Deserialize)]
#[serde(untagged)]
enum Valeur {
    Vide(()),
    Booleen(bool),
    Nombre(f64),
    Texte(String),
    Liste(Vec<String>),
}

fn refus<E: serde::de::Error>(attendu: &str) -> E {
    E::custom(format!("Filtre illisible : {attendu} attendu."))
}

fn texte<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    match Valeur::deserialize(d).map_err(|_| refus("un texte"))? {
        Valeur::Vide(()) => Ok(String::new()),
        Valeur::Texte(t) => Ok(t),
        _ => Err(refus("un texte")),
    }
}

fn liste<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let brute = match Valeur::deserialize(d).map_err(|_| refus("une liste"))? {
        Valeur::Vide(()) => Vec::new(),
        Valeur::Texte(t) => t.split('|').map(String::from).collect(),
        Valeur::Liste(l) => l,
        _ => return Err(refus("une liste")),
    };
    Ok(brute.into_iter().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect())
}

fn entier<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
    // Les bornes évitent toute valeur trop grande pour SQLite. Un texte qui n'est pas un entier ne filtre pas.
    match Valeur::deserialize(d).map_err(|_| refus("un nombre"))? {
        Valeur::Vide(()) => Ok(None),
        Valeur::Nombre(n) if n.is_finite() => Ok(Some(n.clamp(-1e6, 1e6) as i64)),
        Valeur::Texte(t) => Ok(t.trim().parse::<i64>().ok().map(|n| n.clamp(-1_000_000, 1_000_000))),
        _ => Err(refus("un nombre")),
    }
}

fn drapeau<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    match Valeur::deserialize(d).map_err(|_| refus("oui ou non"))? {
        Valeur::Vide(()) => Ok(false),
        Valeur::Booleen(b) => Ok(b),
        Valeur::Texte(t) => Ok(matches!(t.trim().to_lowercase().as_str(), "1" | "true" | "on" | "oui" | "yes")),
        _ => Err(refus("oui ou non")),
    }
}

const POTENTIEL: &str = "COALESCE(f.potential, b.potential_auto)";
const RANG: &str = "CASE COALESCE(f.potential, b.potential_auto)
    WHEN 'Fort' THEN 3 WHEN 'Moyen' THEN 2 WHEN 'Faible' THEN 1 ELSE 0 END";

/// Conditions SQL et leurs valeurs, construites ensemble pour rester alignées.
#[derive(Default)]
struct Conditions {
    textes: Vec<String>,
    valeurs: Vec<Box<dyn ToSql>>,
}

impl Conditions {
    fn si(&mut self, vrai: bool, texte: &str) {
        if vrai {
            self.textes.push(texte.into());
        }
    }

    fn avec(&mut self, texte: &str, valeur: impl ToSql + 'static) {
        self.textes.push(texte.into());
        self.valeurs.push(Box::new(valeur));
    }

    /// `colonne IN (…)`, où les valeurs vides désignent une case vide.
    fn parmi(&mut self, colonne: &str, choix: &[String], vides: &[&str]) {
        if choix.is_empty() {
            return;
        }
        let (vide, pleins): (Vec<&String>, Vec<&String>) = choix.iter().partition(|v| vides.contains(&v.as_str()));
        let mut parties = Vec::new();
        if !pleins.is_empty() {
            parties.push(format!("{colonne} IN ({})", vec!["?"; pleins.len()].join(",")));
            self.valeurs.extend(pleins.into_iter().map(|v| Box::new(v.clone()) as Box<dyn ToSql>));
        }
        if !vide.is_empty() {
            parties.push(format!("{colonne} IS NULL OR {colonne}=''"));
        }
        self.textes.push(format!("({})", parties.join(" OR ")));
    }
}

impl Filtres {
    fn conditions(&self) -> Conditions {
        let mut c = Conditions::default();
        let cherche = plier(self.q.trim());
        if !cherche.is_empty() {
            let motif = cherche.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
            c.avec("b.recherche LIKE ? ESCAPE '\\'", format!("%{motif}%"));
        }
        c.parmi("b.site_state", &self.states, &[VIDE, NON_ANALYSE]);
        c.parmi("b.category", &self.cats, &[VIDE]);
        c.parmi("b.category_group", &self.groups, &[VIDE]);
        c.parmi("COALESCE(f.status,'a_contacter')", &self.statuses, &[]);
        c.parmi(POTENTIEL, &self.potentials, &[VIDE]);
        c.parmi("f.assigned", &self.assigned, &[VIDE]);
        if !self.zones.is_empty() {
            let places = vec!["?"; self.zones.len()].join(",");
            c.textes.push(format!("b.osm_id IN (SELECT osm_id FROM business_zones WHERE zone IN ({places}))"));
            c.valeurs.extend(self.zones.iter().map(|z| Box::new(cle_zone(z)) as Box<dyn ToSql>));
        }
        for (texte, borne) in [("b.score >= ?", self.smin), ("b.score <= ?", self.smax), ("b.priority >= ?", self.pmin)]
        {
            if let Some(n) = borne {
                c.avec(texte, n);
            }
        }
        c.si(self.phone, "b.phone<>''");
        c.si(self.email, "b.email<>''");
        c.si(self.nophone, "b.phone=''");
        c.si(self.hide_chains, "b.is_chain=0");
        // Demander ce statut, c'est vouloir le voir.
        let demande = self.statuses.iter().any(|s| s == Statut::NePasContacter.cle());
        c.si(self.hide_dnc && !demande, "COALESCE(f.status,'')<>'ne_pas_contacter'");
        c.si(!self.show_gone, "b.gone=0");
        if self.relance_due {
            c.avec("f.relance IS NOT NULL AND f.relance<>'' AND f.relance<=?", temps::aujourdhui().to_string());
        }
        c.si(
            self.nouveaux,
            "b.osm_id IN (SELECT l.osm_id FROM business_zones l
                JOIN (SELECT zone, min(first_seen) AS debut FROM business_zones GROUP BY zone) d ON d.zone=l.zone
                WHERE julianday(l.first_seen) > julianday(d.debut) + 0.5)",
        );
        c.si(self.in_notion, "n.page_id IS NOT NULL");
        if let Some(ids) = &self.ids {
            let json = serde_json::to_string(ids).unwrap_or_else(|_| "[]".into());
            c.avec("b.osm_id IN (SELECT value FROM json_each(?))", json);
        }
        c
    }

    fn ordre(&self) -> String {
        let colonne = match self.sort {
            Tri::Potential => RANG,
            Tri::Priority => "b.priority",
            Tri::Name => "b.nom_plie",
            Tri::Category => "b.category",
            Tri::SiteState => "b.site_state",
            Tri::Score => "b.score",
            Tri::Status => {
                "CASE COALESCE(f.status,'a_contacter') WHEN 'a_contacter' THEN 0 WHEN 'contacte' THEN 1
                 WHEN 'relance' THEN 2 WHEN 'interesse' THEN 3 WHEN 'client' THEN 4 WHEN 'pas_interesse' THEN 5 ELSE 6 END"
            }
            Tri::Relance => "f.relance",
            Tri::FirstSeen => "b.first_seen",
        };
        let sens = if self.dir == Sens::Asc { "ASC" } else { "DESC" };
        format!("ORDER BY {colonne} {sens} NULLS LAST, b.priority DESC, b.nom_plie, b.osm_id")
    }

    /// Suite SQL et valeurs : `WHERE …`, puis le tri si demandé.
    fn sql(&self, trie: bool) -> (String, Vec<Box<dyn ToSql>>) {
        let c = self.conditions();
        let mut suite = if c.textes.is_empty() { String::new() } else { format!("WHERE {}", c.textes.join(" AND ")) };
        if trie {
            suite.push(' ');
            suite.push_str(&self.ordre());
        }
        (suite, c.valeurs)
    }
}

/// Une ligne du tableau des résultats.
#[derive(Debug, Clone, Serialize)]
pub struct Ligne {
    pub osm_id: String,
    pub name: String,
    pub category: String,
    pub category_group: String,
    pub address: String,
    pub phone: String,
    pub email: String,
    pub website: String,
    pub social: String,
    pub site_state: Option<EtatSite>,
    pub score: Option<i64>,
    pub priority: i64,
    pub priority_reason: String,
    pub potential: String,
    pub potential_reason: String,
    pub potential_manuel: bool,
    pub problems: Vec<Probleme>,
    pub is_chain: bool,
    pub gone: bool,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub status: Statut,
    pub relance: Option<String>,
    pub rdv_at: Option<String>,
    pub assigned: String,
    pub note: String,
    pub site_possible: String,
    pub verifie: bool,
    pub notion_page_id: Option<String>,
}

const COLONNES_LIGNE: &str = "b.osm_id, b.name, b.category, b.category_group, b.address, b.phone, b.email, b.website,
    b.social, b.site_state, b.score, b.priority, b.priority_reason, COALESCE(f.potential, b.potential_auto),
    b.potential_reason, f.potential IS NOT NULL, b.problems, b.is_chain, b.gone, b.lat, b.lon, f.status, f.relance,
    f.rdv_at, COALESCE(f.assigned,''), COALESCE(f.note,''), b.site_possible,
    b.sans_site_verifie_le IS NOT NULL AND julianday('now')-julianday(b.sans_site_verifie_le)<180, n.page_id";

#[derive(Debug, Serialize)]
pub struct Page {
    /// Nombre de commerces qui répondent aux filtres.
    pub total: usize,
    /// Nombre par état du site, sur tout le résultat.
    pub states: std::collections::BTreeMap<String, usize>,
    pub rows: Vec<Ligne>,
}

/// Résultat filtré et trié, en une seule lecture (D38). `limite` à 0 : tout.
pub fn page(c: &Connection, filtres: &Filtres, debut: usize, limite: usize) -> Res<Page> {
    let (suite, valeurs) = filtres.sql(true);
    let mut requete = c.prepare_cached(&format!("SELECT {COLONNES_LIGNE} FROM {JOINTURES} {suite}"))?;
    let parametres: Vec<&dyn ToSql> = valeurs.iter().map(AsRef::as_ref).collect();
    let mut lignes = requete.query(parametres.as_slice())?;
    let mut page = Page { total: 0, states: std::collections::BTreeMap::new(), rows: Vec::new() };
    while let Some(l) = lignes.next()? {
        let etat = l.get_ref(9)?.as_str_or_null().ok().flatten();
        match page.states.get_mut(etat.unwrap_or(NON_ANALYSE)) {
            Some(n) => *n += 1,
            None => {
                page.states.insert(etat.unwrap_or(NON_ANALYSE).to_string(), 1);
            }
        }
        page.total += 1;
        if page.total <= debut || (limite > 0 && page.rows.len() >= limite) {
            continue;
        }
        let site_state = etat.and_then(EtatSite::lire);
        let problemes = l.get_ref(16)?.as_str().unwrap_or("[]");
        let statut: Option<String> = l.get(21)?;
        page.rows.push(Ligne {
            osm_id: l.get(0)?,
            name: l.get(1)?,
            category: l.get(2)?,
            category_group: l.get(3)?,
            address: l.get(4)?,
            phone: l.get(5)?,
            email: l.get(6)?,
            website: l.get(7)?,
            social: l.get(8)?,
            site_state,
            score: l.get(10)?,
            priority: l.get(11)?,
            priority_reason: l.get(12)?,
            potential: l.get(13)?,
            potential_reason: l.get(14)?,
            potential_manuel: l.get(15)?,
            problems: if problemes == "[]" { Vec::new() } else { serde_json::from_str(problemes).unwrap_or_default() },
            is_chain: l.get(17)?,
            gone: l.get(18)?,
            lat: l.get(19)?,
            lon: l.get(20)?,
            status: statut.as_deref().and_then(Statut::lire).unwrap_or_default(),
            relance: l.get(22)?,
            rdv_at: l.get(23)?,
            assigned: l.get(24)?,
            note: l.get(25)?,
            site_possible: l.get(26)?,
            verifie: l.get(27)?,
            notion_page_id: l.get(28)?,
        });
    }
    Ok(page)
}

/// Commerces entiers, filtrés et triés.
pub fn commerces(c: &Connection, filtres: &Filtres) -> Res<Vec<Commerce>> {
    let (suite, valeurs) = filtres.sql(true);
    let parametres: Vec<&dyn ToSql> = valeurs.iter().map(AsRef::as_ref).collect();
    commerces::choisir(c, &suite, &parametres)
}

pub fn identifiants(c: &Connection, filtres: &Filtres) -> Res<Vec<String>> {
    let (suite, valeurs) = filtres.sql(true);
    let mut requete = c.prepare_cached(&format!("SELECT b.osm_id FROM {JOINTURES} {suite}"))?;
    let parametres: Vec<&dyn ToSql> = valeurs.iter().map(AsRef::as_ref).collect();
    let ids = requete.query_map(parametres.as_slice(), |l| l.get(0))?;
    Ok(ids.collect::<Result<_, _>>()?)
}

/// Un point de la carte : identifiant, latitude, longitude, état du site, potentiel, nom.
#[derive(Debug, Serialize)]
pub struct Point(pub String, pub f64, pub f64, pub Option<EtatSite>, pub Option<Potentiel>, pub String);

pub fn points(c: &Connection, filtres: &Filtres) -> Res<Vec<Point>> {
    let (suite, valeurs) = filtres.sql(false);
    let lien = if suite.is_empty() { "WHERE" } else { "AND" };
    let mut requete = c.prepare_cached(&format!(
        "SELECT b.osm_id, round(b.lat,6), round(b.lon,6), b.site_state, {POTENTIEL}, b.name
         FROM {JOINTURES} {suite} {lien} b.lat IS NOT NULL AND b.lon IS NOT NULL"
    ))?;
    let parametres: Vec<&dyn ToSql> = valeurs.iter().map(AsRef::as_ref).collect();
    let lignes = requete.query_map(parametres.as_slice(), |l| {
        let etat: Option<String> = l.get(3)?;
        let potentiel: Option<String> = l.get(4)?;
        Ok(Point(
            l.get(0)?,
            l.get(1)?,
            l.get(2)?,
            etat.as_deref().and_then(EtatSite::lire),
            potentiel.as_deref().and_then(Potentiel::lire),
            l.get(5)?,
        ))
    })?;
    Ok(lignes.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::Base;
    use crate::base::commerces::DonneesOsm;
    use crate::base::commerces::tests::{ajouter, donnees};

    fn base_avec(noms: &[&str]) -> (tempfile::TempDir, Base) {
        let (d, base) = Base::d_essai();
        for (i, nom) in noms.iter().enumerate() {
            ajouter(&base, &donnees(&format!("node/{i}"), nom), "Lyon");
        }
        (d, base)
    }

    fn noms(base: &Base, filtres: &Filtres) -> Vec<String> {
        base.lire(|c| page(c, filtres, 0, 0)).unwrap().rows.into_iter().map(|l| l.name).collect()
    }

    fn cherche(q: &str) -> Filtres {
        Filtres { q: q.into(), ..Default::default() }
    }

    #[test]
    fn b53_la_recherche_ignore_accents_et_majuscules() {
        let (_d, base) = base_avec(&["Épicerie du Marché", "Le Fournil"]);
        for q in ["épicerie", "epicerie", "ÉPICERIE", " marche "] {
            assert_eq!(noms(&base, &cherche(q)), ["Épicerie du Marché"], "{q}");
        }
    }

    #[test]
    fn b152_pourcent_et_souligne_sont_des_caracteres_ordinaires() {
        let (_d, base) = base_avec(&["100 % Bio", "100 Bio", "A_B", "AxB", "C\\D"]);
        assert_eq!(noms(&base, &cherche("100 %")), ["100 % Bio"]);
        assert_eq!(noms(&base, &cherche("a_b")), ["A_B"]);
        assert_eq!(noms(&base, &cherche("c\\d")), ["C\\D"]);
    }

    #[test]
    fn b151_le_tri_par_nom_ignore_les_accents() {
        let (_d, base) = base_avec(&["Zoé", "Épicerie", "Fleurs", "Dupont", "épices"]);
        let f = Filtres { sort: Tri::Name, dir: Sens::Asc, ..Default::default() };
        assert_eq!(noms(&base, &f), ["Dupont", "Épicerie", "épices", "Fleurs", "Zoé"]);
    }

    #[test]
    fn les_masquages_du_depart() {
        let (_d, base) = base_avec(&["Normal", "Stop", "Disparu"]);
        ajouter(&base, &DonneesOsm { is_chain: true, ..donnees("node/9", "Chaîne") }, "Lyon");
        base.ecrire(|tx| {
            tx.execute(
                "INSERT INTO followups (osm_id,status,updated_at) VALUES ('node/1','ne_pas_contacter','x')",
                [],
            )?;
            tx.execute("UPDATE businesses SET gone=1 WHERE osm_id='node/2'", [])?;
            Ok(())
        })
        .unwrap();
        assert_eq!(noms(&base, &Filtres::default()), ["Normal"]);
        // Sauf si l'utilisateur demande justement ce statut.
        let stop = Filtres { statuses: vec!["ne_pas_contacter".into()], ..Default::default() };
        assert_eq!(noms(&base, &stop), ["Stop"]);
        let tout = Filtres { hide_chains: false, hide_dnc: false, show_gone: true, ..Default::default() };
        assert_eq!(noms(&base, &tout).len(), 4);
    }

    #[test]
    fn b147_a_relancer_ne_montre_que_les_rappels_dus() {
        let (_d, base) = base_avec(&["Hier", "Demain", "Stop", "Sans"]);
        let jour = |n: i64| (temps::aujourdhui() + chrono::Duration::days(n)).to_string();
        base.ecrire(|tx| {
            let mut r = tx.prepare("INSERT INTO followups (osm_id,status,relance,updated_at) VALUES (?,?,?,'x')")?;
            r.execute(("node/0", "contacte", jour(-1)))?;
            r.execute(("node/1", "contacte", jour(1)))?;
            r.execute(("node/2", "ne_pas_contacter", jour(-1)))?;
            Ok(())
        })
        .unwrap();
        assert_eq!(noms(&base, &Filtres { relance_due: true, ..Default::default() }), ["Hier"]);
    }

    #[test]
    fn b71_un_filtre_mal_ecrit_ne_plante_pas() {
        let lire = |t: &str| serde_json::from_str::<Filtres>(t);
        let ancien = lire(r#"{"states":"Cassé|Faible","hide_chains":"0","smin":"40","pmin":""}"#).unwrap();
        assert_eq!(ancien.states, ["Cassé", "Faible"]);
        assert_eq!((ancien.hide_chains, ancien.smin, ancien.pmin), (false, Some(40), None));
        assert_eq!(lire(r#"{"smin": 1e300, "smax": "99999999999999999999"}"#).unwrap().smin, Some(1_000_000));
        for mauvais in [r#"{"states": 12}"#, r#"{"phone": 3}"#, r#"{"q": ["a"]}"#, r#"{"sort": "drop"}"#] {
            assert!(lire(mauvais).is_err(), "{mauvais}");
        }
    }

    #[test]
    fn valeurs_vides_zones_et_nouveaux() {
        let (_d, base) = base_avec(&["Ancien"]);
        base.ecrire(|tx| {
            let cle = crate::base::commerces::zone(tx, "Lyon")?;
            commerces::enregistrer(tx, &donnees("node/7", "Récent"), &cle, "2026-08-01T08:00:00+00:00")?;
            Ok(())
        })
        .unwrap();
        assert_eq!(noms(&base, &Filtres { nouveaux: true, ..Default::default() }), ["Récent"]);
        assert_eq!(noms(&base, &Filtres { zones: vec!["LYON".into()], ..Default::default() }).len(), 2);
        assert_eq!(noms(&base, &Filtres { states: vec![NON_ANALYSE.into()], ..Default::default() }).len(), 2);
        assert!(noms(&base, &Filtres { ids: Some(vec![]), ..Default::default() }).is_empty());
        assert_eq!(base.lire(|c| points(c, &Filtres::default())).unwrap().len(), 2);
    }
}
