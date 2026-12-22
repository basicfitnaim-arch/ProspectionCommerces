//! Lecture d'une page : encodage, texte visible, liens, balises utiles aux règles.

use std::sync::LazyLock;

use encoding_rs::Encoding;
use regex::Regex;
use scraper::{Html, Node};
use url::Url;

use crate::reseau::domaine_enregistrable;

/// Balises dont le contenu n'est pas du texte visible.
const INVISIBLES: [&str; 3] = ["style", "noscript", "template"];

#[derive(Debug, Clone, Default)]
pub struct Lien {
    /// Texte du lien, en minuscules.
    pub texte: String,
    pub href: String,
}

/// Ce que l'app retient d'une page. Aucun jugement ici.
#[derive(Debug, Clone, Default)]
pub struct Faits {
    /// Texte visible, titre compris, espaces réduites à une.
    pub texte: String,
    /// Le même en minuscules.
    pub texte_min: String,
    /// Nombre de caractères visibles hors du titre.
    pub longueur_hors_titre: usize,
    /// Page reçue en minuscules, scripts et commentaires compris.
    pub source: String,
    pub titre: Option<String>,
    /// Titres principaux, en minuscules.
    pub h1: Vec<String>,
    pub viewport: Option<String>,
    pub description: Option<String>,
    pub liens: Vec<Lien>,
    /// Adresse des scripts chargés.
    pub scripts: Vec<String>,
    /// Taille du JavaScript écrit dans la page.
    pub octets_de_script: usize,
    pub flash: bool,
    pub cadres: bool,
    /// Un formulaire où l'on peut écrire un message.
    pub formulaire: bool,
    /// Une image, une vidéo, un dessin ou une page incluse.
    pub images: bool,
    /// Une autre page incluse dans celle-ci : l'app ne lit pas son contenu.
    pub page_incluse: bool,
    /// Un conteneur vide qu'une application remplit dans le navigateur.
    pub conteneur_js: bool,
    /// Redirection écrite dans la page : délai en secondes et adresse.
    pub redirection: Option<(f64, String)>,
    /// Redirection prévue pour les navigateurs sans JavaScript.
    pub secours: Option<String>,
    /// Liens prévus pour ces mêmes navigateurs.
    pub liens_de_secours: Vec<String>,
}

/// Décode une page comme un navigateur (B134).
pub fn decoder(corps: &[u8], type_contenu: Option<&str>) -> String {
    static JEU: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?i)charset\s*=\s*["']?\s*([\w.:-]+)"#).expect("motif"));
    let trouver = |t: &str| Encoding::for_label(JEU.captures(t)?.get(1)?.as_str().as_bytes());
    let declare = type_contenu.and_then(trouver).or_else(|| {
        let debut = String::from_utf8_lossy(&corps[..corps.len().min(1024)]);
        // Une balise lue en ASCII ne peut pas annoncer de l'UTF-16 : les navigateurs y lisent UTF-8.
        trouver(&debut).map(|e| if e.is_ascii_compatible() { e } else { encoding_rs::UTF_8 })
    });
    let encodage = declare.unwrap_or_else(|| {
        if std::str::from_utf8(corps).is_ok() { encoding_rs::UTF_8 } else { encoding_rs::WINDOWS_1252 }
    });
    // Une marque BOM l'emporte. Un octet invalide est remplacé, il ne change pas l'encodage.
    encodage.decode(corps).0.into_owned()
}

fn serrer(texte: &str) -> String {
    texte.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Balise ouverte dont le texte est à garder : profondeur, début dans le texte, numéro du lien (sinon, un titre).
struct Ouverte {
    profondeur: usize,
    debut: usize,
    lien: Option<usize>,
}

impl Faits {
    /// Lit la page en un seul passage, en temps linéaire (D13).
    pub fn lire(html: &str) -> Self {
        let document = Html::parse_document(html);
        let mut f = Self { source: html.to_lowercase(), ..Self::default() };
        let (mut texte, mut titre_visible, mut profondeur) = (String::new(), 0, 0);
        let mut ouvertes: Vec<Ouverte> = Vec::new();
        let mut formulaires: Vec<usize> = Vec::new();
        let mut noeud = document.tree.root();
        'page: loop {
            let mut descendre = true;
            match noeud.value() {
                Node::Text(t) => {
                    texte.push_str(t);
                    texte.push(' ');
                }
                Node::Element(e) => {
                    let attribut = |nom: &str| e.attr(nom).unwrap_or_default();
                    let contenu = || -> String {
                        noeud.children().filter_map(|c| c.value().as_text().map(|t| t.to_string())).collect()
                    };
                    match e.name() {
                        "script" => {
                            descendre = false;
                            match e.attr("src") {
                                Some(src) => f.scripts.push(src.to_string()),
                                None => f.octets_de_script += contenu().trim().len(),
                            }
                        }
                        nom if INVISIBLES.contains(&nom) => {
                            descendre = false;
                            if nom == "noscript" {
                                f.lire_secours(&contenu());
                            }
                        }
                        "title" if f.titre.is_none() => {
                            let titre = contenu();
                            titre_visible = serrer(&titre).chars().count();
                            f.titre = Some(titre.trim().to_string());
                        }
                        "a" => {
                            f.liens.push(Lien { texte: String::new(), href: attribut("href").trim().to_string() });
                            let lien = Some(f.liens.len() - 1);
                            ouvertes.push(Ouverte { profondeur, debut: texte.len(), lien });
                        }
                        "h1" => ouvertes.push(Ouverte { profondeur, debut: texte.len(), lien: None }),
                        "meta" => f.lire_meta(attribut("name"), attribut("http-equiv"), attribut("content")),
                        "object" | "embed" | "param" => {
                            f.images = true;
                            f.flash |= e.attrs().any(|(_, v)| {
                                let v = v.to_lowercase();
                                v.contains(".swf") || v.contains("shockwave-flash") || v.contains("d27cdb6e")
                            });
                        }
                        "frameset" | "frame" => f.cadres = true,
                        "form" => formulaires.push(profondeur),
                        "textarea" if !formulaires.is_empty() => f.formulaire = true,
                        "img" | "svg" | "picture" | "video" | "canvas" => f.images = true,
                        "iframe" => (f.images, f.page_incluse) = (true, true),
                        "app-root" => f.conteneur_js = true,
                        _ => {}
                    }
                    f.conteneur_js |= matches!(e.id(), Some("root" | "app" | "__nuxt" | "___gatsby" | "__next"));
                }
                _ => {}
            }
            if descendre && let Some(enfant) = noeud.first_child() {
                profondeur += 1;
                noeud = enfant;
                continue;
            }
            // Remonte jusqu'à un voisin, en fermant les balises quittées.
            loop {
                while let Some(o) = ouvertes.pop_if(|o| o.profondeur == profondeur) {
                    let contenu = serrer(&texte[o.debut..]).to_lowercase();
                    match o.lien {
                        Some(i) => f.liens[i].texte = contenu,
                        None => f.h1.push(contenu),
                    }
                }
                formulaires.pop_if(|p| *p == profondeur);
                if let Some(voisin) = noeud.next_sibling() {
                    noeud = voisin;
                    break;
                }
                let Some(parent) = noeud.parent() else { break 'page };
                profondeur -= 1;
                noeud = parent;
            }
        }
        f.texte = serrer(&texte);
        f.texte_min = f.texte.to_lowercase();
        f.longueur_hors_titre = f.longueur().saturating_sub(titre_visible);
        f
    }

    fn lire_meta(&mut self, nom: &str, equivalent: &str, contenu: &str) {
        static REDIRECTION: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r#"(?i)^\s*(\d+(?:\.\d+)?)\s*[;,]\s*url\s*=\s*["']?\s*([^"']+?)\s*["']?\s*$"#).expect("motif")
        });
        match nom.trim().to_lowercase().as_str() {
            "viewport" if self.viewport.is_none() => self.viewport = Some(contenu.to_lowercase()),
            "description" if self.description.is_none() => self.description = Some(contenu.trim().to_string()),
            _ => {}
        }
        if equivalent.trim().eq_ignore_ascii_case("refresh")
            && self.redirection.is_none()
            && let Some(m) = REDIRECTION.captures(contenu)
        {
            self.redirection = m[1].parse().ok().map(|delai| (delai, m[2].to_string()));
        }
    }

    /// Nombre de caractères visibles.
    pub fn longueur(&self) -> usize {
        self.texte.chars().count()
    }

    /// Adresse d'une redirection écrite dans la page, si elle se fait en 5 secondes au plus (B138).
    pub fn redirection_vers(&self, ici: &Url) -> Option<Url> {
        let (delai, adresse) = self.redirection.as_ref()?;
        let cible = ici.join(adresse).ok()?;
        (*delai <= 5.0 && matches!(cible.scheme(), "http" | "https") && cible != *ici).then_some(cible)
    }

    fn lire_secours(&mut self, html: &str) {
        static REDIRECTION: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r#"(?i)content\s*=\s*["']\s*\d+\s*[;,]\s*url\s*=\s*([^"'>\s]+)"#).expect("motif")
        });
        static LIEN: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r#"(?i)<a\s[^>]*?href\s*=\s*["']?([^"'>\s]+)"#).expect("motif"));
        if let Some(m) = REDIRECTION.captures(html) {
            self.secours = Some(m[1].to_string());
        }
        self.liens_de_secours.extend(LIEN.captures_iter(html).take(10).map(|m| m[1].to_string()));
    }

    /// Page vide dont un script choisit la langue : la version française si la page y mène, sinon la redirection
    /// prévue pour les navigateurs sans JavaScript. Toujours sur le même domaine.
    pub fn secours_vers(&self, ici: &Url) -> Option<Url> {
        if !self.est_javascript() || self.longueur_hors_titre >= 100 {
            return None;
        }
        let domaine = |u: &Url| domaine_enregistrable(u.host_str().unwrap_or_default());
        let ouvrir = |adresse: &str| {
            let u = ici.join(adresse).ok()?;
            (matches!(u.scheme(), "http" | "https") && domaine(&u) == domaine(ici) && u != *ici).then_some(u)
        };
        let francaise = |u: &Url| {
            let debut = u.path_segments().and_then(|mut s| s.next()).unwrap_or_default().to_lowercase();
            matches!(debut.as_str(), "fr" | "fr-fr" | "fr_fr") || u.host_str().is_some_and(|h| h.starts_with("fr."))
        };
        let liens = self.liens_de_secours.iter().chain(self.liens.iter().map(|l| &l.href));
        let prevue = self.secours.as_deref().and_then(ouvrir);
        liens.filter_map(|a| ouvrir(a)).find(francaise).or(prevue)
    }

    /// La page se remplit dans le navigateur : ce que l'app n'y voit pas peut quand même exister (B46, P3).
    pub fn est_javascript(&self) -> bool {
        const MARQUEURS: [&str; 9] = [
            // Applications récentes : un seul script, qui construit toute la page.
            "type=\"module\"",
            "__next_data__",
            "ng-version",
            "data-reactroot",
            "wix.com",
            "squarespace",
            "window.location",
            "location.replace(",
            "location.href",
        ];
        !self.cadres
            && self.longueur() < 250
            && (self.conteneur_js
                || self.scripts.len() >= 3
                || self.octets_de_script > 5_000
                || MARQUEURS.iter().any(|m| self.source.contains(m)))
    }

    /// Ni texte, ni image, ni script (P4).
    pub fn est_blanche(&self) -> bool {
        self.longueur_hors_titre == 0
            && !self.images
            && !self.cadres
            && self.scripts.is_empty()
            && self.octets_de_script == 0
    }

    /// Texte et adresse de chaque lien, en minuscules.
    pub fn liens_en_texte(&self) -> String {
        self.liens.iter().map(|l| format!("{} {}", l.texte, l.href.to_lowercase())).collect::<Vec<_>>().join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texte_visible_liens_et_titres() {
        let f = Faits::lire(
            "<title> Chez  Paul </title><style>x</style><noscript><a href=/non>non</a></noscript>
             <h1>Notre\u{a0}<b>carte</b></h1><!-- caché --><a href=' /menu '>Voir <i>le</i> MENU</a><p>fin</p>",
        );
        assert_eq!(f.texte, "Chez Paul Notre carte Voir le MENU fin");
        assert_eq!((f.titre.as_deref(), f.h1.as_slice()), (Some("Chez  Paul"), &["notre carte".to_string()][..]));
        assert_eq!((f.liens.len(), f.liens[0].texte.as_str(), f.liens[0].href.as_str()), (1, "voir le menu", "/menu"));
        assert_eq!(f.longueur_hors_titre, f.longueur() - 9);
    }

    #[test]
    fn b134_encodage_dans_l_ordre_des_navigateurs() {
        let mut casse = "<meta charset=\"utf-8\"><p>été</p>".as_bytes().to_vec();
        casse.push(0xff);
        assert!(decoder(&casse, None).contains("été"), "un octet invalide ne change pas l'encodage");
        assert_eq!(decoder(b"caf\xe9", Some("text/html; charset=ISO-8859-1")), "café");
        assert_eq!(decoder(b"caf\xe9 \x80", None), "café €");
        assert_eq!(decoder("\u{feff}é".as_bytes(), Some("text/html; charset=latin1")), "é");
        assert_eq!(decoder("é".as_bytes(), Some("text/html")), "é");
    }

    #[test]
    fn b138_redirection_dans_la_page() {
        let ici = Url::parse("http://a.test/x").unwrap();
        let vers = |html: &str| Faits::lire(html).redirection_vers(&ici).map(String::from);
        assert_eq!(vers("<meta http-equiv=Refresh content='0; URL=/fr/'>").as_deref(), Some("http://a.test/fr/"));
        assert_eq!(
            vers("<meta http-equiv=refresh content=\"3;url='http://b.test'\">").as_deref(),
            Some("http://b.test/")
        );
        for sans in ["10; url=/fr/", "5", "0; url=javascript:x", "0; url=/x"] {
            assert_eq!(vers(&format!("<meta http-equiv=refresh content='{sans}'>")), None, "{sans}");
        }
        assert_eq!(vers("<noscript><meta http-equiv=refresh content='0; url=/nojs'></noscript>"), None);
    }

    #[test]
    fn d13_une_page_tres_longue_se_lit_vite() {
        let debut = std::time::Instant::now();
        let f = Faits::lire(&format!("{}fin", "<div><a href=/x>x</a></div><p>".repeat(60_000)));
        assert!(f.texte.ends_with("fin"));
        assert_eq!(f.liens.len(), 60_000);
        assert!(debut.elapsed().as_secs() < 10, "{:?}", debut.elapsed());
    }

    #[test]
    fn p3_une_page_qui_choisit_la_langue_mene_a_la_version_francaise() {
        let ici = |adresse: &str| Url::parse(adresse).unwrap();
        // Relevé sur prelle.fr et sur hotelfurania.com.
        let prelle = "<title>Redirecting...</title><script>window.location.replace('/' + lang + '/')</script>\
            <noscript><meta http-equiv=\"refresh\" content=\"0; url=/fr/\"></noscript></head>\
            <body><noscript><a href=\"/fr/\">French version</a></noscript></body>";
        let vers = Faits::lire(prelle).secours_vers(&ici("https://www.prelle.test/"));
        assert_eq!(vers.unwrap().as_str(), "https://www.prelle.test/fr/");
        let furania = "<script type=\"module\" src=a.js></script><h1>Redirection en cours…</h1>\
            <a href=\"https://en.furania.test\">Continue in English</a>\
            <noscript><a href=\"https://fr.furania.test\">Français</a></noscript>";
        let vers = Faits::lire(furania).secours_vers(&ici("https://www.furania.test/"));
        assert_eq!(vers.unwrap().as_str(), "https://fr.furania.test/");
        for sans in [
            // Un autre domaine, une page intérieure, une page déjà lisible, une page sans script.
            "<script>location.href='/x'</script><noscript><a href='https://autre.test/fr/'>Français</a></noscript>",
            "<script>location.href='/x'</script><noscript><a href='/contact'>Contact</a></noscript>",
            "<noscript><meta http-equiv=refresh content='0; url=/fr/'></noscript><p>Bonjour</p>",
        ] {
            assert_eq!(Faits::lire(sans).secours_vers(&ici("https://www.a.test/")), None, "{sans}");
        }
        let lisible = format!("{prelle}<p>{}</p>", "mot ".repeat(40));
        assert_eq!(Faits::lire(&lisible).secours_vers(&ici("https://www.a.test/")), None);
    }
}
