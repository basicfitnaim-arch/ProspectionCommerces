//! Réglages de l'utilisateur, dans un fichier JSON lisible. Aucune clé ni mot de passe.
//!
//! Un fichier abîmé n'arrête jamais l'app : il est mis de côté, la dernière copie valide reprend.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use crate::analyse::EtatSite;
use crate::chemins::ecrire_atomique;
use crate::suivi::Statut;
use crate::texte::{a_un_caractere_de_controle, plier};
use crate::{Erreur, Res};

pub const NOMINATIM: &str = "https://nominatim.openstreetmap.org";
pub const TUILES: &str = "https://tile.openstreetmap.org/{z}/{x}/{y}.png";
pub const GEOFABRIK: &str = "https://download.geofabrik.de";
pub const MODELE_CLAUDE: &str = "claude-haiku-5-5";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reglages {
    /// Nom de l'utilisateur, qui signe les emails.
    pub nom: String,
    pub entreprise: String,
    /// Ce que vend l'utilisateur, en une phrase.
    pub activite: String,
    pub adresse: String,
    pub telephone: String,
    pub site: String,
    pub offres: Offres,
    pub ville: String,
    /// Code du pays à deux lettres.
    pub pays: String,
    /// Adresse ou page envoyée à OpenStreetMap avec chaque recherche de lieu.
    pub contact_osm: String,
    pub analyse: Analyse,
    pub notion: Notion,
    pub claude_modele: String,
    pub emails: Emails,
    pub services: Services,
    pub hebdo: Hebdo,
    pub statuts: Libelles,
    /// « Je travaille à plusieurs » : fait apparaître « Assigné à » (TXT-1).
    pub a_plusieurs: bool,
    /// Chercher une nouvelle version au démarrage (ANO-3). L'installation demande toujours un accord.
    pub maj_auto: bool,
    pub assistant: Assistant,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Offres {
    pub pas_de_site: String,
    pub casse: String,
    pub faible: String,
    pub correct: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Analyse {
    /// Sites analysés en même temps, tous hébergeurs confondus.
    pub concurrence: usize,
    /// Attente entre deux requêtes au même hébergeur, en secondes.
    pub delai_hote_s: f64,
    pub timeout_site_s: f64,
    pub reanalyse_apres_jours: u32,
    /// Chercher le site des commerces qui n'en ont pas (P1).
    pub chercher_sites: bool,
    pub rayon_quartier_m: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notion {
    pub base_id: String,
    pub page_parente_id: String,
    pub synchro_auto: bool,
    /// Nom de la colonne de l'utilisateur pour chaque propriété de l'app, si elle est différente.
    pub colonnes: std::collections::BTreeMap<String, String>,
    /// Colonnes manquantes que l'utilisateur a choisi de ne pas ajouter.
    pub colonnes_refusees: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Securite {
    /// TLS dès la connexion, port 465 en général.
    Tls,
    /// Connexion claire puis chiffrée avant tout identifiant, port 587 en général.
    #[default]
    Starttls,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Emails {
    pub hote: String,
    pub port: u16,
    pub securite: Securite,
    pub identifiant: String,
    pub adresse: String,
    pub adresse_reponse: String,
    pub mode_test: bool,
    pub adresse_test: String,
    pub delai_s: f64,
    pub max_par_jour: u32,
    /// Rappel créé après un envoi réel, en jours. 0 : aucun.
    pub rappel_jours: u32,
    /// Page de désinscription de l'utilisateur, en HTTPS. Vide : lien `mailto:`.
    pub desinscription_url: String,
    /// La page accepte la désinscription en un clic (RFC 8058).
    pub desinscription_un_clic: bool,
    pub modele_objet: String,
    pub modele_corps: String,
}

/// Adresses choisies par l'utilisateur. Vide : celle par défaut.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Services {
    pub nominatim: String,
    pub tuiles: String,
    pub geofabrik: String,
    /// Adresses par défaut publiées par l'éditeur dans un fichier signé (OSM-3).
    pub publiees: AdressesPubliees,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AdressesPubliees {
    pub nominatim: String,
    pub tuiles: String,
    pub geofabrik: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hebdo {
    pub actif: bool,
    /// 0 = lundi.
    pub jour: u8,
    pub heure: u8,
    pub minute: u8,
    pub zones: Vec<String>,
    pub dernier_passage: String,
}

/// Libellé de chaque statut, modifiable par l'utilisateur (OPT-4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Libelles {
    pub a_contacter: String,
    pub contacte: String,
    pub relance: String,
    pub interesse: String,
    pub client: String,
    pub pas_interesse: String,
    pub ne_pas_contacter: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Assistant {
    pub termine: bool,
    /// Dernière étape ouverte, de 1 à 7.
    pub etape: u8,
}

impl Default for Reglages {
    fn default() -> Self {
        Self {
            nom: String::new(),
            entreprise: String::new(),
            activite: String::new(),
            adresse: String::new(),
            telephone: String::new(),
            site: String::new(),
            offres: Offres::default(),
            ville: String::new(),
            pays: "fr".into(),
            contact_osm: String::new(),
            analyse: Analyse::default(),
            notion: Notion::default(),
            claude_modele: MODELE_CLAUDE.into(),
            emails: Emails::default(),
            services: Services::default(),
            hebdo: Hebdo::default(),
            statuts: Libelles::default(),
            a_plusieurs: false,
            maj_auto: true,
            assistant: Assistant::default(),
        }
    }
}

impl Default for Analyse {
    fn default() -> Self {
        Self {
            concurrence: 16,
            delai_hote_s: 1.5,
            timeout_site_s: 15.0,
            reanalyse_apres_jours: 7,
            chercher_sites: true,
            rayon_quartier_m: 700,
        }
    }
}

impl Default for Emails {
    fn default() -> Self {
        Self {
            hote: String::new(),
            port: 587,
            securite: Securite::Starttls,
            identifiant: String::new(),
            adresse: String::new(),
            adresse_reponse: String::new(),
            mode_test: true,
            adresse_test: String::new(),
            delai_s: 20.0,
            max_par_jour: 40,
            rappel_jours: 7,
            desinscription_url: String::new(),
            desinscription_un_clic: false,
            modele_objet: "{nom} : une question sur votre présence en ligne".into(),
            modele_corps: "Bonjour,\n\nJe vous écris au sujet de {nom}, à {ville}. {constat}\n\n{activite}\n\n\
                           Est-ce que quelques minutes au téléphone vous conviendraient ?\n\nBonne journée,"
                .into(),
        }
    }
}

impl Default for Libelles {
    fn default() -> Self {
        Self {
            a_contacter: "À contacter".into(),
            contacte: "Contacté".into(),
            relance: "Relancé".into(),
            interesse: "Intéressé".into(),
            client: "Client".into(),
            pas_interesse: "Pas intéressé".into(),
            ne_pas_contacter: "Ne pas contacter".into(),
        }
    }
}

impl Libelles {
    pub fn de(&self, statut: Statut) -> &str {
        match statut {
            Statut::AContacter => &self.a_contacter,
            Statut::Contacte => &self.contacte,
            Statut::Relance => &self.relance,
            Statut::Interesse => &self.interesse,
            Statut::Client => &self.client,
            Statut::PasInteresse => &self.pas_interesse,
            Statut::NePasContacter => &self.ne_pas_contacter,
        }
    }

    /// Statut correspondant à un libellé lu dans Notion ou dans une ancienne base.
    pub fn statut(&self, libelle: &str) -> Option<Statut> {
        let cherche = plier(libelle.trim());
        Statut::TOUS.into_iter().find(|s| plier(self.de(*s).trim()) == cherche)
    }
}

fn choisir<'a>(choix: &'a str, publiee: &'a str, defaut: &'a str) -> &'a str {
    [choix, publiee].into_iter().find(|v| !v.trim().is_empty()).unwrap_or(defaut).trim_end_matches('/')
}

impl Services {
    pub fn nominatim(&self) -> &str {
        choisir(&self.nominatim, &self.publiees.nominatim, NOMINATIM)
    }

    pub fn tuiles(&self) -> &str {
        choisir(&self.tuiles, &self.publiees.tuiles, TUILES)
    }

    pub fn geofabrik(&self) -> &str {
        choisir(&self.geofabrik, &self.publiees.geofabrik, GEOFABRIK)
    }
}

impl Reglages {
    /// L'offre écrite pour cette situation, sinon l'activité. Vide : aucune offre n'est citée (ID-7).
    pub fn offre(&self, etat: Option<EtatSite>) -> &str {
        let propre = match etat {
            Some(EtatSite::NonTrouve) => &self.offres.pas_de_site,
            Some(EtatSite::Casse) => &self.offres.casse,
            Some(EtatSite::Faible) => &self.offres.faible,
            Some(EtatSite::Correct) => &self.offres.correct,
            Some(EtatSite::NonVerifiable) | None => &self.activite,
        };
        if propre.trim().is_empty() { self.activite.trim() } else { propre.trim() }
    }

    /// Vérifie tous les champs d'un coup. Rien n'est enregistré si l'un d'eux est refusé (B73).
    pub fn verifier(&self) -> Res<()> {
        self.verifier_textes()?;
        self.verifier_emails()?;
        self.verifier_analyse()?;
        self.verifier_statuts()
    }

    fn verifier_textes(&self) -> Res<()> {
        let e = &self.emails;
        let courts = [
            ("Votre nom", &self.nom),
            ("Entreprise", &self.entreprise),
            ("Activité", &self.activite),
            ("Adresse", &self.adresse),
            ("Téléphone", &self.telephone),
            ("Site", &self.site),
            ("Ville", &self.ville),
            ("Contact pour OpenStreetMap", &self.contact_osm),
            ("Offre sans site", &self.offres.pas_de_site),
            ("Offre pour un site cassé", &self.offres.casse),
            ("Offre pour un site faible", &self.offres.faible),
            ("Offre pour un site correct", &self.offres.correct),
            ("Serveur SMTP", &e.hote),
            ("Identifiant SMTP", &e.identifiant),
            ("Adresse d'envoi", &e.adresse),
            ("Adresse de réponse", &e.adresse_reponse),
            ("Adresse de test", &e.adresse_test),
            ("Page de désinscription", &e.desinscription_url),
            ("Objet du modèle", &e.modele_objet),
            ("Modèle Claude", &self.claude_modele),
        ];
        for (nom, valeur) in courts {
            if a_un_caractere_de_controle(valeur) {
                return Err(Erreur::Saisie(format!("{nom} : une seule ligne, sans caractère invisible.")));
            }
            if valeur.chars().count() > 300 {
                return Err(Erreur::Saisie(format!("{nom} : 300 caractères au plus.")));
            }
        }
        if self.pays.len() != 2 || !self.pays.bytes().all(|b| b.is_ascii_lowercase()) {
            return Err(Erreur::saisie("Le pays s'écrit en deux lettres, par exemple « fr »."));
        }
        for (nom, adresse) in [
            ("Recherche de lieux", &self.services.nominatim),
            ("Fond de carte", &self.services.tuiles),
            ("Fichiers régionaux", &self.services.geofabrik),
        ] {
            if !adresse.is_empty() && !(adresse.starts_with("https://") || adresse.starts_with("http://")) {
                return Err(Erreur::Saisie(format!("{nom} : l'adresse doit commencer par « https:// ».")));
            }
        }
        if !self.services.tuiles.is_empty() && !["{z}", "{x}", "{y}"].iter().all(|v| self.services.tuiles.contains(v)) {
            return Err(Erreur::saisie("Fond de carte : l'adresse doit contenir {z}, {x} et {y}."));
        }
        Ok(())
    }

    fn verifier_emails(&self) -> Res<()> {
        let e = &self.emails;
        if e.port == 0 {
            return Err(Erreur::saisie("Le port SMTP doit être un nombre entre 1 et 65535 (587 ou 465 en général)."));
        }
        for (nom, adresse) in [
            ("Adresse d'envoi", &e.adresse),
            ("Adresse de réponse", &e.adresse_reponse),
            ("Adresse de test", &e.adresse_test),
        ] {
            if !adresse.is_empty() && !adresse_plausible(adresse) {
                return Err(Erreur::Saisie(format!("{nom} : « {adresse} » n'est pas une adresse email.")));
            }
        }
        if !e.desinscription_url.is_empty() && !e.desinscription_url.starts_with("https://") {
            return Err(Erreur::saisie("La page de désinscription doit commencer par « https:// »."));
        }
        if e.desinscription_un_clic && e.desinscription_url.is_empty() {
            return Err(Erreur::saisie("La désinscription en un clic demande une page en « https:// »."));
        }
        if !(0.0..=3600.0).contains(&e.delai_s) {
            return Err(Erreur::saisie("Le délai entre deux emails va de 0 à 3600 secondes."));
        }
        if !(1..=500).contains(&e.max_par_jour) {
            return Err(Erreur::saisie("Le nombre d'emails par jour va de 1 à 500."));
        }
        if e.rappel_jours > 365 {
            return Err(Erreur::saisie("Le rappel après un email va de 0 à 365 jours."));
        }
        Ok(())
    }

    fn verifier_analyse(&self) -> Res<()> {
        let a = &self.analyse;
        if !(1..=64).contains(&a.concurrence) {
            return Err(Erreur::saisie("Le nombre de sites analysés en même temps va de 1 à 64."));
        }
        if !(0.2..=60.0).contains(&a.delai_hote_s) || !(2.0..=60.0).contains(&a.timeout_site_s) {
            return Err(Erreur::saisie("Analyse : l'attente ou le délai par site est hors limites."));
        }
        if !(100..=5000).contains(&a.rayon_quartier_m) {
            return Err(Erreur::saisie("Le rayon d'un quartier va de 100 à 5000 mètres."));
        }
        if self.hebdo.jour > 6 || self.hebdo.heure > 23 || self.hebdo.minute > 59 {
            return Err(Erreur::saisie("Mise à jour hebdomadaire : jour ou heure impossible."));
        }
        Ok(())
    }

    fn verifier_statuts(&self) -> Res<()> {
        let libelles: Vec<String> = Statut::TOUS.into_iter().map(|s| plier(self.statuts.de(s).trim())).collect();
        if libelles.iter().any(String::is_empty) {
            return Err(Erreur::saisie("Chaque statut doit avoir un libellé."));
        }
        if (1..libelles.len()).any(|i| libelles[..i].contains(&libelles[i])) {
            return Err(Erreur::saisie("Deux statuts ne peuvent pas porter le même libellé."));
        }
        Ok(())
    }

    /// Ce qui manque pour un envoi réel (ID-1).
    pub fn identite_incomplete(&self) -> Option<&'static str> {
        if self.nom.trim().is_empty() {
            Some("votre nom")
        } else if self.entreprise.trim().is_empty() {
            Some("votre entreprise")
        } else if [&self.adresse, &self.telephone, &self.site].iter().all(|v| v.trim().is_empty()) {
            Some("un moyen de contact (adresse, téléphone ou site)")
        } else {
            None
        }
    }
}

/// Contrôle simple : un seul `@`, un point dans le domaine, ni espace ni séparateur.
pub fn adresse_plausible(adresse: &str) -> bool {
    let Some((nom, domaine)) = adresse.split_once('@') else {
        return false;
    };
    let interdit =
        |c: char| c.is_whitespace() || c.is_control() || matches!(c, ',' | ';' | '<' | '>' | '"' | '(' | ')');
    !nom.is_empty()
        && adresse.len() <= 254
        && !adresse.chars().any(interdit)
        && !domaine.contains('@')
        && domaine.contains('.')
        && domaine.split('.').all(|partie| !partie.is_empty())
}

/// Réglages en mémoire et sur le disque. Une seule écriture à la fois (B157).
#[derive(Clone)]
pub struct Magasin {
    interieur: Arc<Mutex<Interieur>>,
}

struct Interieur {
    chemin: PathBuf,
    valeur: Reglages,
    avertissement: Option<String>,
}

impl Magasin {
    pub fn ouvrir(chemin: &Path) -> Self {
        let (valeur, avertissement) = charger(chemin);
        Self { interieur: Arc::new(Mutex::new(Interieur { chemin: chemin.into(), valeur, avertissement })) }
    }

    fn verrou(&self) -> MutexGuard<'_, Interieur> {
        self.interieur.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn lire(&self) -> Reglages {
        self.verrou().valeur.clone()
    }

    /// Message à montrer si le fichier était abîmé au démarrage.
    pub fn avertissement(&self) -> Option<String> {
        self.verrou().avertissement.clone()
    }

    /// Modifie, vérifie, puis enregistre. En cas de refus ou de panne, rien ne change.
    pub fn modifier<T>(&self, changer: impl FnOnce(&mut Reglages) -> Res<T>) -> Res<T> {
        let mut verrou = self.verrou();
        let mut nouveau = verrou.valeur.clone();
        let resultat = changer(&mut nouveau)?;
        nouveau.verifier()?;
        let mut texte = serde_json::to_string_pretty(&nouveau)?;
        texte.push('\n');
        if verrou.chemin.exists() {
            let _ = std::fs::copy(&verrou.chemin, copie(&verrou.chemin));
        }
        ecrire_atomique(&verrou.chemin, texte.as_bytes())?;
        verrou.valeur = nouveau;
        Ok(resultat)
    }

    /// Oublie tout, y compris les copies (DON-3).
    pub fn effacer(&self) -> Res<()> {
        let mut verrou = self.verrou();
        for chemin in [verrou.chemin.clone(), copie(&verrou.chemin), abime(&verrou.chemin)] {
            if chemin.exists() {
                std::fs::remove_file(chemin)?;
            }
        }
        verrou.valeur = Reglages::default();
        verrou.avertissement = None;
        Ok(())
    }
}

fn copie(chemin: &Path) -> PathBuf {
    chemin.with_extension("json.copie")
}

fn abime(chemin: &Path) -> PathBuf {
    chemin.with_extension("json.abime")
}

fn lire_fichier(chemin: &Path) -> Option<Reglages> {
    let octets = std::fs::read(chemin).ok()?;
    let sans_bom = octets.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&octets);
    // Un tableau vide passerait pour des réglages par défaut : il faut un objet.
    let objet: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(sans_bom).ok()?;
    let reglages: Reglages = serde_json::from_value(objet.into()).ok()?;
    reglages.verifier().ok().map(|()| reglages)
}

fn charger(chemin: &Path) -> (Reglages, Option<String>) {
    if !chemin.exists() {
        return (Reglages::default(), None);
    }
    if let Some(reglages) = lire_fichier(chemin) {
        return (reglages, None);
    }
    let garde = abime(chemin);
    let _ = std::fs::rename(chemin, &garde);
    let (reglages, suite) = match lire_fichier(&copie(chemin)) {
        Some(ancien) => (ancien, "Les réglages précédents ont été repris."),
        None => (Reglages::default(), "Les réglages de départ ont été repris."),
    };
    let message =
        format!("Le fichier des réglages était illisible. {suite} L'ancien fichier est gardé : {}", garde.display());
    (reglages, Some(message))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier() -> (tempfile::TempDir, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let chemin = d.path().join("reglages.json");
        (d, chemin)
    }

    fn ville(magasin: &Magasin, ville: &str) -> Res<()> {
        magasin.modifier(|r| {
            r.ville = ville.into();
            Ok(())
        })
    }

    fn nom(magasin: &Magasin, nom: &str) -> Res<()> {
        magasin.modifier(|r| {
            r.nom = nom.into();
            Ok(())
        })
    }

    #[test]
    fn b57_un_bom_en_tete_est_ignore() {
        let (_d, chemin) = dossier();
        std::fs::write(&chemin, b"\xef\xbb\xbf{\"ville\": \"Lyon\"}").unwrap();
        let magasin = Magasin::ouvrir(&chemin);
        assert_eq!(magasin.lire().ville, "Lyon");
        assert!(magasin.avertissement().is_none());
    }

    #[test]
    fn ano3_un_ancien_fichier_cherche_les_mises_a_jour_et_un_refus_est_garde() {
        let (_d, chemin) = dossier();
        std::fs::write(&chemin, "{\"ville\": \"Lyon\"}").unwrap();
        let magasin = Magasin::ouvrir(&chemin);
        assert!(magasin.lire().maj_auto && magasin.avertissement().is_none());
        magasin
            .modifier(|r| {
                r.maj_auto = false;
                Ok(())
            })
            .unwrap();
        assert!(!Magasin::ouvrir(&chemin).lire().maj_auto);
    }

    #[test]
    fn b58_b80_un_fichier_illisible_reprend_la_derniere_copie() {
        for contenu in ["", "{\"ville\": \"Lyon\",}", "[]", "{\"emails\": {\"port\": \"abc\"}}", "\u{0}"] {
            let (_d, chemin) = dossier();
            let magasin = Magasin::ouvrir(&chemin);
            ville(&magasin, "Lyon").unwrap();
            nom(&magasin, "Camille").unwrap();
            std::fs::write(&chemin, contenu).unwrap();
            let relu = Magasin::ouvrir(&chemin);
            assert_eq!(relu.lire().ville, "Lyon", "{contenu}");
            assert!(relu.avertissement().unwrap().contains("illisible"));
            assert!(abime(&chemin).exists());
        }
    }

    #[test]
    fn b59_une_ecriture_interrompue_garde_l_ancien_fichier() {
        let (_d, chemin) = dossier();
        let magasin = Magasin::ouvrir(&chemin);
        ville(&magasin, "Lyon").unwrap();
        let avant = std::fs::read(&chemin).unwrap();
        // Un dossier à la place du fichier provisoire fait échouer l'écriture, comme un disque plein.
        std::fs::create_dir(chemin.with_extension("nouveau")).unwrap();
        assert!(ville(&magasin, "Brest").is_err());
        assert_eq!(std::fs::read(&chemin).unwrap(), avant);
        assert_eq!(magasin.lire().ville, "Lyon");
    }

    #[test]
    fn b157_deux_enregistrements_simultanes_gardent_les_deux_reglages() {
        let (_d, chemin) = dossier();
        let magasin = Magasin::ouvrir(&chemin);
        std::thread::scope(|s| {
            s.spawn(|| nom(&magasin, "Camille").unwrap());
            s.spawn(|| ville(&magasin, "Lyon").unwrap());
        });
        let relu = Magasin::ouvrir(&chemin).lire();
        assert_eq!((relu.nom.as_str(), relu.ville.as_str()), ("Camille", "Lyon"));
    }

    #[test]
    fn b73_b87_un_champ_refuse_n_enregistre_rien() {
        let (_d, chemin) = dossier();
        let magasin = Magasin::ouvrir(&chemin);
        let refus = magasin.modifier(|r| {
            r.nom = "Nouveau".into();
            r.emails.adresse = "pas une adresse".into();
            Ok(())
        });
        assert!(matches!(refus, Err(Erreur::Saisie(_))));
        assert_eq!(magasin.lire().nom, "");
        assert!(!chemin.exists());
    }

    #[test]
    fn b74_port_smtp_impossible() {
        for port in ["0", "99999", "\"²\"", "-1", "1.5"] {
            let lu: Result<Emails, _> = serde_json::from_str(&format!("{{\"port\": {port}}}"));
            let accepte = lu.is_ok_and(|emails| Reglages { emails, ..Default::default() }.verifier().is_ok());
            assert!(!accepte, "{port}");
        }
    }

    #[test]
    fn b101_vider_un_reglage_l_efface() {
        let (_d, chemin) = dossier();
        let magasin = Magasin::ouvrir(&chemin);
        nom(&magasin, "Camille").unwrap();
        nom(&magasin, "").unwrap();
        assert_eq!(Magasin::ouvrir(&chemin).lire().nom, "");
    }

    #[test]
    fn b159_un_saut_de_ligne_est_refuse() {
        for valeur in ["a\nb", "a\u{2028}b", "a\u{85}b"] {
            let reglages = Reglages { nom: valeur.into(), ..Default::default() };
            assert!(reglages.verifier().is_err());
        }
    }

    #[test]
    fn pl3_aucune_valeur_preremplie_avec_une_donnee_d_equipe() {
        let r = Reglages::default();
        let champs =
            [&r.nom, &r.entreprise, &r.activite, &r.ville, &r.contact_osm, &r.emails.adresse, &r.notion.base_id];
        assert!(champs.iter().all(|c| c.is_empty()));
        assert!(r.emails.mode_test && !r.hebdo.actif && !r.a_plusieurs && r.maj_auto);
        assert_eq!(r.emails.max_par_jour, 40);
        r.verifier().unwrap();
    }

    #[test]
    fn opt4_les_libelles_de_statut_se_changent() {
        let mut r = Reglages::default();
        r.statuts.ne_pas_contacter = "Stop".into();
        r.verifier().unwrap();
        assert_eq!(r.statuts.statut(" stop "), Some(Statut::NePasContacter));
        assert_eq!(r.statuts.statut("Contacte"), Some(Statut::Contacte));
        r.statuts.client = "Stop".into();
        assert!(r.verifier().is_err());
    }
}
