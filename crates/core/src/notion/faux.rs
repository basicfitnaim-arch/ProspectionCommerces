//! Une base Notion simulée sur `127.0.0.1`, pour les tests. Elle refuse ce que la vraie refuse.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::{Map, Value, json};
use url::Url;

use super::client::Client;
use super::colonnes::{COLONNES, definitions};
use crate::essais::{Reponse, Requete, Serveur};
use crate::reglages::Reglages;
use crate::reseau::Reseau;
use crate::secrets::Secret;

pub const BASE: &str = "0123abcd-4567-89ab-cdef-0123456789ab";
pub const PAGE_PARENTE: &str = "aaaabbbb-cccc-dddd-eeee-ffff00001111";
const SOURCE: &str = "99990000-1111-2222-3333-444455556666";
pub const CLE: &str = "ntn_factice_cle_de_test_1234567890";

#[derive(Clone)]
struct Fiche {
    id: String,
    creee: String,
    corbeille: bool,
    /// Valeur brute de chaque colonne, au format de l'API.
    valeurs: BTreeMap<String, Value>,
}

struct Panne {
    methode: String,
    debut: String,
    reste: usize,
    /// L'opération est faite, mais la réponse se perd.
    apres: bool,
    reponse: Reponse,
}

type Avant = Box<dyn FnMut(&mut Contenu, &str, &str) + Send>;

/// Contenu de la base.
#[derive(Default)]
pub struct Contenu {
    /// Nom, type et choix de chaque colonne.
    colonnes: Vec<(String, String, Vec<String>)>,
    fiches: Vec<Fiche>,
    bases: usize,
    limite: usize,
    compteur: usize,
    pannes: Vec<Panne>,
    appels: Vec<(String, String, Value)>,
}

pub struct FauxNotion {
    pub serveur: Serveur,
    contenu: Arc<Mutex<Contenu>>,
}

fn erreur(statut: u16, code: &str, message: &str) -> Reponse {
    Reponse::json(statut, &json!({ "object": "error", "status": statut, "code": code, "message": message }))
}

fn texte(genre: &str, brut: &Value) -> String {
    match genre {
        "title" | "rich_text" => {
            brut.as_array().into_iter().flatten().filter_map(|m| m["text"]["content"].as_str()).collect()
        }
        "select" | "status" => brut["name"].as_str().unwrap_or_default().into(),
        "date" => brut["start"].as_str().unwrap_or_default().into(),
        "people" => brut[0]["name"].as_str().unwrap_or_default().into(),
        "number" => brut.as_i64().map(|n| n.to_string()).unwrap_or_default(),
        _ => brut.as_str().unwrap_or_default().into(),
    }
}

fn brut(genre: &str, texte: &str) -> Value {
    if texte.is_empty() {
        return if matches!(genre, "title" | "rich_text" | "people") { json!([]) } else { Value::Null };
    }
    match genre {
        "title" | "rich_text" => json!([{ "type": "text", "text": { "content": texte }, "plain_text": texte }]),
        "select" | "status" => json!({ "name": texte }),
        "date" => json!({ "start": texte }),
        "people" => json!([{ "object": "user", "name": texte }]),
        "number" => json!(texte.parse::<i64>().unwrap_or_default()),
        _ => json!(texte),
    }
}

impl Contenu {
    fn definir(&mut self, proprietes: &Value) {
        for (nom, definition) in proprietes.as_object().into_iter().flatten() {
            let genre = definition.as_object().and_then(|d| d.keys().next().cloned()).unwrap_or_default();
            let options = definition[&genre]["options"].as_array().into_iter().flatten();
            let options = options.filter_map(|o| o["name"].as_str().map(String::from)).collect();
            self.colonnes.push((nom.clone(), genre, options));
        }
    }

    fn genre(&self, nom: &str) -> Option<String> {
        self.colonnes.iter().find(|(n, ..)| n == nom).map(|(_, g, _)| g.clone())
    }

    fn valeur(&self, fiche: &Fiche, nom: &str) -> String {
        match (self.genre(nom), fiche.valeurs.get(nom)) {
            (Some(genre), Some(v)) => texte(&genre, v),
            _ => String::new(),
        }
    }

    fn appliquer(&mut self, id: &str, proprietes: &Value) -> Result<(), Reponse> {
        let refus = |m: String| Err(erreur(400, "validation_error", &m));
        let mut nouvelles = Vec::new();
        for (nom, v) in proprietes.as_object().into_iter().flatten() {
            let Some(genre) = self.genre(nom) else { return refus(format!("{nom} is not a property that exists.")) };
            let Some(valeur) = v.get(&genre) else { return refus(format!("{nom} is expected to be {genre}.")) };
            let t = texte(&genre, valeur);
            let limite = match genre.as_str() {
                "select" | "status" => 100,
                "email" | "phone_number" => 200,
                _ => 2000,
            };
            if t.encode_utf16().count() > limite {
                return refus(format!("{nom}: length should be ≤ `{limite}`."));
            }
            if genre == "select" && t.contains(',') {
                return refus("Invalid select option, commas not allowed.".into());
            }
            let options = self.colonnes.iter_mut().find(|(n, ..)| n == nom).map(|(.., o)| o);
            if let Some(options) = options.filter(|o| !t.is_empty() && !o.contains(&t)) {
                if genre == "status" {
                    return refus(format!("Invalid status option. Status option \"{t}\" does not exist."));
                }
                if genre == "select" {
                    options.push(t.clone());
                }
            }
            nouvelles.push((nom.clone(), brut(&genre, &t)));
        }
        let fiche = self.fiches.iter_mut().find(|f| f.id == id).expect("fiche");
        fiche.valeurs.extend(nouvelles);
        Ok(())
    }

    fn creer(&mut self, proprietes: &Value) -> Result<String, Reponse> {
        self.compteur += 1;
        let n = self.compteur;
        let id = format!("{n:08x}-0000-4000-8000-000000000000");
        let creee = format!("2026-01-{:02}T{:02}:{:02}:00.000Z", 1 + n / 1440, n / 60 % 24, n % 60);
        self.fiches.push(Fiche { id: id.clone(), creee, corbeille: false, valeurs: BTreeMap::new() });
        self.appliquer(&id, proprietes).inspect_err(|_| {
            self.fiches.pop();
        })?;
        Ok(id)
    }

    /// Crée une fiche comme un associé, avec du texte dans des colonnes.
    pub fn ajouter(&mut self, valeurs: &[(&str, &str)]) -> String {
        let id = self.creer(&json!({})).unwrap_or_default();
        self.remplir(&id, valeurs);
        id
    }

    pub fn remplir(&mut self, id: &str, valeurs: &[(&str, &str)]) {
        for (nom, t) in valeurs {
            let genre = self.genre(nom).expect("colonne");
            let fiche = self.fiches.iter_mut().find(|f| f.id == id).expect("fiche");
            fiche.valeurs.insert((*nom).into(), brut(&genre, t));
        }
    }

    fn json(&self, fiche: &Fiche) -> Value {
        let mut proprietes = Map::new();
        for (i, (nom, genre, _)) in self.colonnes.iter().enumerate() {
            let id = format!("p%3A{i}");
            let valeur = fiche.valeurs.get(nom).cloned().unwrap_or_else(|| brut(genre, ""));
            let mut p = Map::new();
            p.insert("id".into(), id.into());
            p.insert("type".into(), genre.clone().into());
            p.insert(genre.clone(), valeur);
            proprietes.insert(nom.clone(), Value::Object(p));
        }
        json!({
            "object": "page", "id": fiche.id, "created_time": fiche.creee, "in_trash": fiche.corbeille,
            "url": format!("https://notion.test/{}", fiche.id), "properties": proprietes,
        })
    }

    fn garde(&self, fiche: &Fiche, filtre: &Value) -> bool {
        if let Some(tous) = filtre["and"].as_array() {
            return tous.iter().all(|f| self.garde(fiche, f));
        }
        if let Some(un) = filtre["or"].as_array() {
            return un.iter().any(|f| self.garde(fiche, f));
        }
        if let Some(date) = filtre["created_time"]["on_or_after"].as_str() {
            return fiche.creee.as_str() >= date;
        }
        match (filtre["property"].as_str(), filtre["rich_text"]["equals"].as_str()) {
            (Some(nom), Some(voulu)) => self.valeur(fiche, nom) == voulu,
            _ => true,
        }
    }

    fn chercher(&self, corps: &Value) -> Value {
        let toutes: Vec<&Fiche> =
            self.fiches.iter().filter(|f| !f.corbeille && self.garde(f, &corps["filter"])).collect();
        let fin = toutes.len().min(self.limite);
        let debut: usize = corps["start_cursor"].as_str().and_then(|c| c.parse().ok()).unwrap_or(0);
        let suite = (debut + 100).min(fin);
        let mut lot = json!({
            "results": toutes[debut.min(fin)..suite].iter().map(|f| self.json(f)).collect::<Vec<_>>(),
            "has_more": suite < fin,
            "next_cursor": (suite < fin).then(|| suite.to_string()),
        });
        if toutes.len() > self.limite {
            lot["request_status"] = json!({ "type": "incomplete", "incomplete_reason": "query_result_limit_reached" });
        }
        lot
    }

    fn traiter(&mut self, methode: &str, chemin: &str, corps: &Value) -> Reponse {
        let ok = |v: &Value| Reponse::json(200, v);
        let parties: Vec<&str> = chemin.trim_matches('/').split('/').collect();
        match (methode, parties.as_slice()) {
            ("GET", ["users", "me"]) => ok(&json!({ "object": "user", "name": "Robot" })),
            ("GET", ["databases", id]) if *id == BASE && self.bases > 0 => ok(&json!({
                "id": BASE, "title": [{ "plain_text": "Prospection" }], "url": "https://notion.test/base",
                "data_sources": [{ "id": SOURCE, "name": "Prospection" }],
            })),
            ("POST", ["databases"]) => {
                self.bases += 1;
                self.definir(&corps["initial_data_source"]["properties"]);
                ok(&json!({ "id": BASE, "data_sources": [{ "id": SOURCE }] }))
            }
            ("GET", ["pages", id]) if *id == PAGE_PARENTE => ok(&json!({ "object": "page", "id": PAGE_PARENTE })),
            ("GET", ["blocks", id, "children"]) if *id == PAGE_PARENTE => {
                let bases = (0..self.bases).map(
                    |_| json!({ "type": "child_database", "id": BASE, "child_database": { "title": "Prospection commerces" } }),
                );
                ok(&json!({ "results": bases.collect::<Vec<_>>(), "has_more": false, "next_cursor": null }))
            }
            ("GET" | "PATCH", ["data_sources", id]) if *id == SOURCE => {
                if methode == "PATCH" {
                    self.definir(&corps["properties"]);
                }
                let mut proprietes = Map::new();
                for (i, (nom, genre, options)) in self.colonnes.iter().enumerate() {
                    let options: Vec<Value> = options.iter().map(|o| json!({ "name": o })).collect();
                    let mut p = Map::new();
                    p.insert("id".into(), format!("p%3A{i}").into());
                    p.insert("type".into(), genre.clone().into());
                    p.insert(genre.clone(), json!({ "options": options }));
                    proprietes.insert(nom.clone(), Value::Object(p));
                }
                ok(&json!({ "id": SOURCE, "properties": proprietes }))
            }
            ("POST", ["data_sources", id, "query"]) if *id == SOURCE => ok(&self.chercher(corps)),
            ("POST", ["pages"]) => match self.creer(&corps["properties"]) {
                Ok(id) => {
                    let fiche = self.fiches.iter().find(|f| f.id == id).expect("fiche");
                    ok(&self.json(fiche))
                }
                Err(refus) => refus,
            },
            ("GET" | "PATCH", ["pages", id]) if self.fiches.iter().any(|f| f.id == *id) => {
                if let Err(refus) = self.appliquer(id, &corps["properties"]) {
                    return refus;
                }
                let fiche = self.fiches.iter_mut().find(|f| f.id == *id).expect("fiche");
                fiche.corbeille = corps["in_trash"].as_bool().unwrap_or(fiche.corbeille);
                let fiche = fiche.clone();
                ok(&self.json(&fiche))
            }
            _ => erreur(404, "object_not_found", &format!("Could not find {chemin}.")),
        }
    }

    fn panne(&mut self, methode: &str, chemin: &str, apres: bool) -> Option<Reponse> {
        let p = self
            .pannes
            .iter_mut()
            .find(|p| p.reste > 0 && p.apres == apres && p.methode == methode && chemin.starts_with(&p.debut))?;
        p.reste -= 1;
        Some(p.reponse.clone())
    }

    fn repondre(&mut self, requete: &Requete) -> Reponse {
        if requete.entetes.get("authorization").map(String::as_str) != Some(&format!("Bearer {CLE}")) {
            return erreur(401, "unauthorized", "API token is invalid.");
        }
        let url = Url::parse(&format!("http://notion.test{}", requete.chemin)).expect("adresse");
        let (methode, chemin) = (requete.methode.as_str(), url.path());
        self.appels.push((methode.into(), chemin.into(), requete.json()));
        if let Some(panne) = self.panne(methode, chemin, false) {
            return panne;
        }
        let reponse = self.traiter(methode, chemin, &requete.json());
        self.panne(methode, chemin, true).unwrap_or(reponse)
    }
}

impl FauxNotion {
    /// Une base avec toutes les colonnes de l'app.
    pub async fn nouveau() -> Self {
        let faux = Self::sans_base().await;
        let schema = definitions(&COLONNES.map(|c| c.nom), &Reglages::default());
        faux.contenu(|c| {
            c.bases = 1;
            c.definir(&schema);
        });
        faux
    }

    /// Une page partagée avec l'intégration, sans base.
    pub async fn sans_base() -> Self {
        Self::avec(Box::new(|_, _, _| ())).await
    }

    /// Une base complète. `avant` agit sur elle avant chaque demande : un associé travaille en même temps.
    pub async fn avec_un_associe(avant: impl FnMut(&mut Contenu, &str, &str) + Send + 'static) -> Self {
        let faux = Self::avec(Box::new(avant)).await;
        let schema = definitions(&COLONNES.map(|c| c.nom), &Reglages::default());
        faux.contenu(|c| {
            c.bases = 1;
            c.definir(&schema);
        });
        faux
    }

    async fn avec(avant: Avant) -> Self {
        let contenu = Arc::new(Mutex::new(Contenu { limite: 10_000, ..Default::default() }));
        let (partage, avant) = (contenu.clone(), Mutex::new(avant));
        let serveur = Serveur::nouveau(move |requete| {
            let mut contenu = partage.lock().unwrap_or_else(PoisonError::into_inner);
            let chemin = requete.chemin.split('?').next().unwrap_or_default();
            avant.lock().unwrap_or_else(PoisonError::into_inner)(&mut contenu, &requete.methode, chemin);
            contenu.repondre(requete)
        })
        .await;
        Self { serveur, contenu }
    }

    fn verrou(&self) -> MutexGuard<'_, Contenu> {
        self.contenu.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Agit sur la base comme un associé dans Notion.
    pub fn contenu<T>(&self, action: impl FnOnce(&mut Contenu) -> T) -> T {
        action(&mut self.verrou())
    }

    /// Client relié à cette base, sans attente entre deux demandes.
    pub fn client(&self) -> Client {
        Client::vers(&Reseau::d_essai(&[]), Secret::nouveau(CLE), &self.serveur.url()).sans_attente()
    }

    pub fn ajouter(&self, valeurs: &[(&str, &str)]) -> String {
        self.contenu(|c| c.ajouter(valeurs))
    }

    pub fn remplir(&self, id: &str, valeurs: &[(&str, &str)]) {
        self.contenu(|c| c.remplir(id, valeurs));
    }

    pub fn valeur(&self, id: &str, colonne: &str) -> String {
        let c = self.verrou();
        c.valeur(c.fiches.iter().find(|f| f.id == id).expect("fiche"), colonne)
    }

    /// Fiches d'un commerce, hors corbeille.
    pub fn de(&self, osm_id: &str) -> Vec<String> {
        let c = self.verrou();
        c.fiches.iter().filter(|f| !f.corbeille && c.valeur(f, "ID OSM") == osm_id).map(|f| f.id.clone()).collect()
    }

    /// Nombre de fiches, corbeille comprise.
    pub fn total(&self) -> usize {
        self.verrou().fiches.len()
    }

    pub fn mettre_a_la_corbeille(&self, id: &str) {
        self.contenu(|c| c.fiches.iter_mut().filter(|f| f.id == id).for_each(|f| f.corbeille = true));
    }

    pub fn colonnes(&self) -> Vec<String> {
        self.verrou().colonnes.iter().map(|(n, ..)| n.clone()).collect()
    }

    pub fn retirer_colonne(&self, nom: &str) {
        self.contenu(|c| c.colonnes.retain(|(n, ..)| n != nom));
    }

    /// Change le nom, le type ou les choix d'une colonne.
    pub fn changer_colonne(&self, nom: &str, nouveau: &str, genre: &str, options: &[&str]) {
        self.contenu(|c| {
            for colonne in c.colonnes.iter_mut().filter(|(n, ..)| n == nom) {
                *colonne = (nouveau.into(), genre.into(), options.iter().map(|o| (*o).to_string()).collect());
            }
        });
    }

    /// Nombre de résultats au-delà duquel une question est coupée.
    pub fn limiter(&self, limite: usize) {
        self.verrou().limite = limite;
    }

    /// Les `fois` prochaines demandes qui correspondent reçoivent cette réponse, sans rien faire.
    pub fn refuser(&self, methode: &str, debut: &str, fois: usize, reponse: Reponse) {
        let panne = Panne { methode: methode.into(), debut: debut.into(), reste: fois, apres: false, reponse };
        self.verrou().pannes.push(panne);
    }

    /// Les `fois` prochaines demandes sont faites, mais leur réponse est remplacée par celle-ci.
    pub fn perdre(&self, methode: &str, debut: &str, fois: usize, reponse: Reponse) {
        let panne = Panne { methode: methode.into(), debut: debut.into(), reste: fois, apres: true, reponse };
        self.verrou().pannes.push(panne);
    }

    /// Retire les pannes programmées.
    pub fn calmer(&self) {
        self.verrou().pannes.clear();
    }

    pub fn erreur(statut: u16, code: &str) -> Reponse {
        erreur(statut, code, "message de Notion")
    }

    /// Demandes reçues : méthode, chemin, corps.
    pub fn appels(&self, methode: &str, debut: &str) -> Vec<Value> {
        let c = self.verrou();
        c.appels.iter().filter(|(m, p, _)| m == methode && p.starts_with(debut)).map(|(.., v)| v.clone()).collect()
    }

    /// Écritures reçues, hors lectures.
    pub fn ecritures(&self) -> usize {
        let c = self.verrou();
        c.appels.iter().filter(|(m, p, _)| m == "PATCH" || (m == "POST" && !p.ends_with("/query"))).count()
    }

    pub fn oublier_les_appels(&self) {
        self.verrou().appels.clear();
    }
}
