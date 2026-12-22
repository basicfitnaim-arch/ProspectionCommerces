//! Appels à l'API de Notion : rythme, nouveaux essais, pagination, erreurs en français.

use std::collections::HashSet;
use std::time::Duration;

use reqwest::Method;
use serde_json::{Value, json};
use url::Url;

use crate::reseau::{Politesse, Reseau, cause};
use crate::secrets::Secret;
use crate::texte::couper;
use crate::{Erreur, Res};

/// Adresse de l'API.
pub const ADRESSE: &str = "https://api.notion.com/v1";
const VERSION: &str = "2026-03-11";
/// Au moins 0,35 s entre deux départs : Notion accepte 3 requêtes par seconde.
const PAUSE: Duration = Duration::from_millis(350);
const DELAI: Duration = Duration::from_secs(30);
/// Au-delà, en secondes, l'app rend la main au lieu d'attendre.
const ATTENTE_MAX: f64 = 300.0;
const ATTENTE_MAX_PRESSE: f64 = 10.0;

/// Pourquoi Notion n'a pas fait ce qui était demandé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Echec {
    /// 0 : aucune réponse.
    pub statut: u16,
    pub code: String,
    pub message: String,
    /// La demande a pu être exécutée quand même : une création ne doit pas être rejouée à l'aveugle.
    pub incertain: bool,
}

impl Echec {
    fn nouveau(statut: u16, code: &str, message: impl Into<String>) -> Self {
        Self { statut, code: code.into(), message: message.into(), incertain: false }
    }

    pub fn est_reseau(&self) -> bool {
        self.statut == 0
    }

    /// Recommencer avec un autre commerce donnerait la même erreur.
    pub fn est_definitif(&self) -> bool {
        matches!(self.statut, 401 | 403) || matches!(self.code.as_str(), "forfait" | "bloque")
    }
}

impl std::fmt::Display for Echec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let phrase = match (self.statut, self.code.as_str()) {
            (0, _) => "Notion est injoignable : vérifiez la connexion internet.",
            (_, "forfait") => {
                "L'espace Notion a atteint la limite de son forfait gratuit : il n'accepte plus de nouvelle fiche. \
                 Changez de forfait dans Notion, ou envoyez moins de commerces."
            }
            (_, "bloque") => "Notion a bloqué l'accès de cette intégration. Contactez l'assistance de Notion.",
            (_, "quota") => "Notion reçoit trop de demandes. Réessayez dans quelques minutes.",
            (_, "epuise") => "Notion ne répond pas correctement, réessayez plus tard.",
            (_, "illisible") => "La réponse de Notion est illisible, réessayez plus tard.",
            (401, _) => "Clé Notion refusée : vérifiez qu'elle est copiée en entier dans les Réglages.",
            (404, _) | (_, "object_not_found") => {
                "Notion ne trouve pas la page ou la base. Ouvrez-la dans Notion, menu « ••• », « Connexions », puis \
                 ajoutez votre intégration."
            }
            (403, _) => {
                "L'intégration Notion n'a pas les droits nécessaires : lecture, modification et création de contenu."
            }
            _ => return write!(f, "Erreur Notion {} ({}) : {}", self.statut, self.code, self.message),
        };
        f.write_str(phrase)
    }
}

impl From<Echec> for Erreur {
    fn from(e: Echec) -> Self {
        Self::Service(e.to_string())
    }
}

type Reponse = Result<Value, Echec>;

/// Une demande peut-elle être rejouée sans risque ?
#[derive(Clone, Copy, PartialEq, Eq)]
enum Rejeu {
    /// Lecture, ou écriture qui donne le même résultat deux fois.
    Libre,
    /// Création : deux demandes font deux objets (B25).
    Creation,
}

/// Client de l'API Notion. Toutes ses copies partagent le même rythme.
#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    politesse: Politesse,
    adresse: String,
    jeton: Secret,
    pause: Duration,
    /// Durée d'une « seconde » d'attente entre deux essais.
    seconde: Duration,
    essais: u32,
    attente_max: f64,
}

impl Client {
    pub fn nouveau(reseau: &Reseau, jeton: Secret) -> Self {
        Self::vers(reseau, jeton, ADRESSE)
    }

    /// Client vers une autre adresse que celle de Notion.
    pub fn vers(reseau: &Reseau, jeton: Secret, adresse: &str) -> Self {
        Self {
            http: reseau.services.clone(),
            politesse: reseau.politesse.clone(),
            adresse: adresse.trim_end_matches('/').into(),
            jeton,
            pause: PAUSE,
            seconde: Duration::from_secs(1),
            essais: 5,
            attente_max: ATTENTE_MAX,
        }
    }

    /// Même client, sans attente, pour les tests.
    #[cfg(any(test, feature = "essais"))]
    #[must_use]
    pub fn sans_attente(mut self) -> Self {
        self.pause = Duration::ZERO;
        self.seconde = Duration::from_millis(1);
        self
    }

    /// Même client, qui renonce vite. Pour un contrôle que l'utilisateur attend (B97).
    #[must_use]
    pub fn presse(&self) -> Self {
        Self { essais: 2, attente_max: ATTENTE_MAX_PRESSE, ..self.clone() }
    }

    /// Attend avant l'essai suivant : 1, 2, 4, 8 s, avec un peu de hasard pour ne pas suivre un autre poste.
    pub async fn patienter(&self, essai: u32) {
        self.dormir(f64::from(2_u32.saturating_pow(essai).min(30)) + rand::random::<f64>() / 2.0).await;
    }

    async fn dormir(&self, secondes: f64) {
        tokio::time::sleep(self.seconde.mul_f64(secondes)).await;
    }

    async fn demander(
        &self,
        methode: Method,
        chemin: &str,
        parametres: &[(&str, &str)],
        corps: Option<&Value>,
        rejeu: Rejeu,
    ) -> Reponse {
        let mut essai = 0;
        loop {
            let (echec, attente) = match self.un_essai(methode.clone(), chemin, parametres, corps).await {
                Ok(v) => return Ok(v),
                Err(e) => e,
            };
            // Notion n'a rien fait : rejouer est sans risque, même pour une création.
            let sans_effet = matches!(echec.statut, 409 | 429 | 529) || echec.code == "connexion";
            let passager = matches!(echec.statut, 0 | 409 | 429 | 500..) && echec.code != "bloque";
            if rejeu == Rejeu::Creation && !sans_effet && (passager || echec.code == "illisible") {
                return Err(Echec { incertain: true, ..echec });
            }
            if !passager {
                return Err(echec);
            }
            if essai + 1 >= self.essais || attente.is_some_and(|s| s > self.attente_max) {
                let code = match echec.statut {
                    0 => "reseau",
                    429 => "quota",
                    _ => "epuise",
                };
                return Err(Echec { code: code.into(), ..echec });
            }
            match attente {
                Some(secondes) => self.dormir(secondes + rand::random::<f64>() / 2.0).await,
                None => self.patienter(essai).await,
            }
            essai += 1;
        }
    }

    /// Un seul aller-retour. L'erreur vient avec l'attente demandée par Notion, en secondes.
    async fn un_essai(
        &self,
        methode: Method,
        chemin: &str,
        parametres: &[(&str, &str)],
        corps: Option<&Value>,
    ) -> Result<Value, (Echec, Option<f64>)> {
        // Le tour est rendu aussitôt : la pause sépare deux départs, pas deux réponses.
        drop(self.politesse.tour("api.notion.com", self.pause).await);
        let adresse = format!("{}{chemin}", self.adresse);
        let adresse =
            if parametres.is_empty() { Url::parse(&adresse) } else { Url::parse_with_params(&adresse, parametres) };
        let adresse = adresse.map_err(|_| (Echec::nouveau(0, "reseau", "adresse impossible"), None))?;
        let mut requete = self
            .http
            .request(methode, adresse)
            .bearer_auth(self.jeton.reveler())
            .header("Notion-Version", VERSION)
            .timeout(DELAI);
        if let Some(corps) = corps {
            requete = requete.json(corps);
        }
        let reseau = |e: &reqwest::Error| {
            (Echec::nouveau(0, if e.is_connect() { "connexion" } else { "reseau" }, cause(e)), None)
        };
        let reponse = requete.send().await.map_err(|e| reseau(&e))?;
        let statut = reponse.status().as_u16();
        let attente = reponse
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok()?.trim().parse::<f64>().ok())
            .filter(|s| s.is_finite() && *s >= 0.0);
        let octets = reponse.bytes().await.map_err(|e| reseau(&e))?;
        let contenu: Option<Value> = serde_json::from_slice(&octets).ok().filter(Value::is_object);
        if statut < 400 {
            // Une réponse vide ferait croire à une base vide, et recréer toutes les fiches.
            return contenu.ok_or_else(|| (Echec::nouveau(statut, "illisible", "réponse illisible"), None));
        }
        let contenu = contenu.unwrap_or_default();
        let code = contenu["code"].as_str().unwrap_or_default();
        let raison = contenu["additional_data"]["rate_limit_reason"].as_str().unwrap_or_default();
        let code = if !contenu["additional_data"]["block_limit"].is_null() {
            "forfait"
        } else if [code, raison].contains(&"public_api_request_blocked") {
            "bloque"
        } else {
            code
        };
        let message = match contenu["message"].as_str() {
            Some(m) => m.to_string(),
            None => String::from_utf8_lossy(&octets).into_owned(),
        };
        let message = couper(&message, 300).replace(self.jeton.reveler(), "…");
        Err((Echec::nouveau(statut, code, message), attente))
    }

    async fn lire(&self, chemin: &str, parametres: &[(&str, &str)]) -> Reponse {
        self.demander(Method::GET, chemin, parametres, None, Rejeu::Libre).await
    }

    /// Nom de l'intégration.
    pub async fn moi(&self) -> Result<String, Echec> {
        let moi = self.lire("/users/me", &[]).await?;
        Ok(moi["name"].as_str().unwrap_or("intégration").to_string())
    }

    pub async fn base(&self, id: &str) -> Reponse {
        self.lire(&format!("/databases/{}", segment(id)), &[]).await
    }

    pub async fn page(&self, id: &str) -> Reponse {
        self.lire(&format!("/pages/{}", segment(id)), &[]).await
    }

    /// Colonnes de la base : dans l'API, elles appartiennent à la « source de données ».
    pub async fn source(&self, id: &str) -> Reponse {
        self.lire(&format!("/data_sources/{}", segment(id)), &[]).await
    }

    pub async fn ajouter_colonnes(&self, source: &str, colonnes: &Value) -> Reponse {
        let corps = json!({ "properties": colonnes });
        self.demander(Method::PATCH, &format!("/data_sources/{}", segment(source)), &[], Some(&corps), Rejeu::Libre)
            .await
    }

    /// Bases placées directement dans une page : identifiant et titre.
    pub async fn bases_de_la_page(&self, page: &str) -> Result<Vec<(String, String)>, Echec> {
        let chemin = format!("/blocks/{}/children", segment(page));
        let mut bases = Vec::new();
        let mut curseur: Option<String> = None;
        loop {
            let mut parametres = vec![("page_size", "100")];
            if let Some(c) = &curseur {
                parametres.push(("start_cursor", c));
            }
            let lot = self.lire(&chemin, &parametres).await?;
            for bloc in resultats(&lot)? {
                if let (Some(id), Some(titre)) = (bloc["id"].as_str(), bloc["child_database"]["title"].as_str()) {
                    bases.push((id.to_string(), titre.to_string()));
                }
            }
            curseur = suite(&lot)?;
            if curseur.is_none() {
                return Ok(bases);
            }
        }
    }

    /// Crée une base. Un échec `incertain` oblige à regarder si elle existe avant de recommencer.
    pub async fn creer_base(&self, page: &str, titre: &str, colonnes: &Value) -> Reponse {
        let corps = json!({
            "parent": { "type": "page_id", "page_id": page },
            "title": [{ "type": "text", "text": { "content": titre } }],
            "icon": { "type": "emoji", "emoji": "🎯" },
            "initial_data_source": { "properties": colonnes },
        });
        self.demander(Method::POST, "/databases", &[], Some(&corps), Rejeu::Creation).await
    }

    /// Fiches d'une base, sans la corbeille. Une lecture incomplète est une erreur, jamais une liste partielle.
    ///
    /// Notion s'arrête à 10 000 résultats par question : la suite est demandée à partir de la dernière date lue.
    pub async fn fiches(
        &self,
        source: &str,
        filtre: Option<&Value>,
        avancement: &(dyn Fn(usize) + Sync),
    ) -> Result<Vec<Value>, Echec> {
        let chemin = format!("/data_sources/{}/query", segment(source));
        let (mut fiches, mut vues) = (Vec::new(), HashSet::new());
        let mut depuis: Option<String> = None;
        loop {
            let borne =
                depuis.as_ref().map(|d| json!({ "timestamp": "created_time", "created_time": { "on_or_after": d } }));
            let mut corps =
                json!({ "page_size": 100, "sorts": [{ "timestamp": "created_time", "direction": "ascending" }] });
            match (filtre, borne) {
                (Some(f), Some(b)) => corps["filter"] = json!({ "and": [f, b] }),
                (Some(f), None) => corps["filter"] = f.clone(),
                (None, Some(b)) => corps["filter"] = b,
                (None, None) => {}
            }
            let mut derniere: Option<String> = None;
            let mut coupee = false;
            loop {
                let lot = self.demander(Method::POST, &chemin, &[], Some(&corps), Rejeu::Libre).await?;
                for fiche in resultats(&lot)? {
                    derniere = fiche["created_time"].as_str().map(String::from).or(derniere);
                    let corbeille = ["in_trash", "archived"].iter().any(|c| fiche[*c] == true);
                    let neuve = fiche["id"].as_str().is_some_and(|id| vues.insert(id.to_string()));
                    if neuve && !corbeille {
                        fiches.push(fiche.clone());
                    }
                }
                coupee |= lot["request_status"]["type"] == "incomplete";
                avancement(fiches.len());
                match suite(&lot)? {
                    Some(curseur) => corps["start_cursor"] = curseur.into(),
                    None => break,
                }
            }
            if !coupee {
                return Ok(fiches);
            }
            if derniere.is_none() || derniere == depuis {
                return Err(Echec::nouveau(200, "illisible", "lecture incomplète"));
            }
            depuis = derniere;
        }
    }

    /// Crée une fiche. Un échec `incertain` oblige à la chercher avant de recommencer.
    pub async fn creer_fiche(&self, source: &str, proprietes: &Value) -> Reponse {
        let corps =
            json!({ "parent": { "type": "data_source_id", "data_source_id": source }, "properties": proprietes });
        self.demander(Method::POST, "/pages", &[], Some(&corps), Rejeu::Creation).await
    }

    pub async fn modifier_fiche(&self, id: &str, proprietes: &Value) -> Reponse {
        let corps = json!({ "properties": proprietes });
        self.demander(Method::PATCH, &format!("/pages/{}", segment(id)), &[], Some(&corps), Rejeu::Libre).await
    }

    pub async fn mettre_a_la_corbeille(&self, id: &str) -> Reponse {
        let corps = json!({ "in_trash": true });
        self.demander(Method::PATCH, &format!("/pages/{}", segment(id)), &[], Some(&corps), Rejeu::Libre).await
    }
}

fn resultats(lot: &Value) -> Result<&Vec<Value>, Echec> {
    lot["results"].as_array().ok_or_else(|| Echec::nouveau(200, "illisible", "liste absente"))
}

/// Curseur de la page suivante. « Il y en a d'autres » sans curseur est une erreur, pas une fin.
fn suite(lot: &Value) -> Result<Option<String>, Echec> {
    if lot["has_more"] != true {
        return Ok(None);
    }
    let curseur = lot["next_cursor"].as_str().ok_or_else(|| Echec::nouveau(200, "illisible", "curseur absent"))?;
    Ok(Some(curseur.to_string()))
}

/// Un identifiant ne contient que des lettres, des chiffres et des tirets : rien ne peut changer le chemin.
fn segment(id: &str) -> String {
    id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect()
}

/// Identifiant d'une page ou d'une base, tapé tel quel ou extrait de son adresse.
pub fn identifiant(texte: &str) -> Res<String> {
    let texte = texte.trim();
    let chemin = match Url::parse(texte) {
        // Le paramètre `v` désigne une vue : seul le chemin compte.
        Ok(url) => {
            url.path_segments().and_then(|mut s| s.rfind(|p| !p.is_empty()).map(String::from)).unwrap_or_default()
        }
        Err(_) => texte.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/').to_string(),
    };
    let sans_tirets: String = chemin.chars().filter(|c| *c != '-').collect();
    let debut = sans_tirets.len().checked_sub(32).filter(|d| sans_tirets.is_char_boundary(*d));
    let id = debut.map(|d| &sans_tirets[d..]).filter(|id| id.bytes().all(|b| b.is_ascii_hexdigit()));
    let id = id.ok_or_else(|| Erreur::saisie("Cette adresse n'est pas celle d'une page ou d'une base Notion."))?;
    let id = id.to_lowercase();
    Ok(format!("{}-{}-{}-{}-{}", &id[..8], &id[8..12], &id[12..16], &id[16..20], &id[20..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b160_identifiant_d_une_adresse() {
        let attendu = "0123abcd-4567-89ab-cdef-0123456789ab";
        for texte in [
            "0123abcd456789abcdef0123456789ab",
            "0123ABCD-4567-89ab-cdef-0123456789ab",
            "https://www.notion.so/equipe/Prospection-2027-0123abcd456789abcdef0123456789ab?v=ffffffffffffffffffffffffffffffff",
            " https://exemple.notion.site/0123abcd456789abcdef0123456789ab/ ",
            "https://app.notion.com/p/0123abcd456789abcdef0123456789ab#titre",
        ] {
            assert_eq!(identifiant(texte).unwrap(), attendu, "{texte}");
        }
        for faux in ["", "Prospection", "https://www.notion.so/", "0123abcd", "é0123abcd456789abcdef0123456789a"] {
            assert!(matches!(identifiant(faux), Err(Erreur::Saisie(_))), "{faux}");
        }
    }

    #[test]
    fn b93_messages_en_francais() {
        let phrase = |statut, code: &str| Echec::nouveau(statut, code, "détail technique").to_string();
        assert_eq!(phrase(0, "reseau"), "Notion est injoignable : vérifiez la connexion internet.");
        assert!(phrase(401, "unauthorized").starts_with("Clé Notion refusée"));
        assert!(phrase(404, "object_not_found").contains("« Connexions »"));
        assert!(phrase(403, "restricted_resource").contains("droits nécessaires"));
        assert!(phrase(403, "forfait").contains("forfait gratuit"));
        assert_eq!(phrase(400, "validation_error"), "Erreur Notion 400 (validation_error) : détail technique");
    }
}
