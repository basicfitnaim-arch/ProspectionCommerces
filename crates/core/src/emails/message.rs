//! Le message envoyé : texte, HTML, en-têtes, identité de l'expéditeur et désinscription (ID-1 à ID-6).

use lettre::Address;
use lettre::message::header::{HeaderName, HeaderValue};
use lettre::message::{Mailbox, Message, MultiPart};
use url::form_urlencoded;

use super::choix::adresse_email;
use crate::reglages::Reglages;
use crate::texte::a_un_caractere_de_controle;
use crate::{Erreur, NOM_APP, Res};

const STOP: &str = "Si vous ne souhaitez plus recevoir de message de ma part, répondez simplement STOP";

/// À qui et comment écrire.
#[derive(Debug, Clone, Copy)]
pub struct Contenu<'a> {
    pub objet: &'a str,
    pub corps: &'a str,
    /// Adresse du commerce.
    pub commerce: &'a str,
    /// L'adresse vient d'OpenStreetMap, et non d'une saisie de l'utilisateur.
    pub osm: bool,
    /// Adresse qui reçoit à la place du commerce, en mode test.
    pub test: Option<&'a str>,
}

/// Un message prêt à partir.
#[derive(Debug, Clone)]
pub struct Courriel {
    pub de: Address,
    pub a: Address,
    pub octets: Vec<u8>,
    /// Sans les chevrons.
    pub message_id: String,
    /// Version texte entière, gardée dans l'historique.
    pub texte: String,
}

/// Lignes d'identité ajoutées à chaque email.
fn identite(r: &Reglages) -> Vec<&str> {
    let lignes = [&r.nom, &r.entreprise, &r.adresse, &r.telephone, &r.site];
    lignes.into_iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect()
}

fn reponse(r: &Reglages) -> &str {
    let e = &r.emails;
    if e.adresse_reponse.trim().is_empty() { e.adresse.trim() } else { e.adresse_reponse.trim() }
}

/// Lien de désinscription : la page de l'utilisateur, sinon un email déjà rempli.
/// L'objet cite l'adresse du commerce, car la réponse peut venir d'une autre boîte.
pub fn lien_desinscription(r: &Reglages, commerce: &str) -> String {
    let page = r.emails.desinscription_url.trim();
    if page.starts_with("https://") {
        return page.into();
    }
    let objet = format!("STOP {commerce}");
    let objet: String = form_urlencoded::byte_serialize(objet.trim().as_bytes()).collect();
    format!("mailto:{}?subject={}", reponse(r), objet.replace('+', "%20"))
}

/// Fin de chaque email. L'utilisateur la voit sous le brouillon, sans pouvoir la modifier (ID-1).
pub fn pied(r: &Reglages, commerce: &str, osm: bool) -> String {
    let mut pied = format!("-- \n{}\n\n", identite(r).join("\n"));
    if osm {
        pied.push_str("Votre adresse est publiée sur OpenStreetMap.\n");
    }
    pied.push_str(&format!("{STOP}, ou utilisez ce lien : {}", lien_desinscription(r, commerce)));
    pied
}

fn echapper(texte: &str) -> String {
    texte.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Une version HTML sans image ni style : seul le lien en a besoin (ID-2).
fn html(r: &Reglages, corps: &str, commerce: &str, osm: bool) -> String {
    let lignes = |texte: &str| echapper(texte).lines().map(str::trim_end).collect::<Vec<_>>().join("<br>\n");
    let mut html = String::from("<!DOCTYPE html>\n<html lang=\"fr\">\n<body>\n");
    for paragraphe in corps.split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
        html.push_str(&format!("<p>{}</p>\n", lignes(paragraphe)));
    }
    let origine = if osm { "Votre adresse est publiée sur OpenStreetMap.<br>\n" } else { "" };
    html.push_str(&format!(
        "<p>{}</p>\n<p><small>{origine}{STOP}, ou utilisez <a href=\"{}\">ce lien de désinscription</a>.</small></p>\n\
         </body>\n</html>\n",
        lignes(&identite(r).join("\n")),
        echapper(&lien_desinscription(r, commerce)),
    ));
    html
}

fn adresse(texte: &str, nom: &str) -> Res<Address> {
    let texte = texte.trim();
    // Beaucoup de serveurs refusent encore un accent : le domaine est écrit en ASCII, le reste n'est pas accepté.
    let ascii = if texte.is_ascii() { Some(texte.to_string()) } else { adresse_email(texte) };
    let refus = || Erreur::Saisie(format!("{nom} : « {texte} » n'est pas une adresse email."));
    ascii.and_then(|t| t.parse().ok()).ok_or_else(refus)
}

/// Construit le message. Une erreur ne concerne que cet email (B94).
pub fn construire(r: &Reglages, c: &Contenu<'_>) -> Res<Courriel> {
    let objet = c.objet.trim();
    if objet.is_empty() || c.corps.trim().is_empty() {
        return Err(Erreur::saisie("L'objet et le texte ne peuvent pas être vides."));
    }
    if a_un_caractere_de_controle(objet) {
        return Err(Erreur::saisie("L'objet doit tenir sur une seule ligne."));
    }
    let corps = c.corps.replace("\r\n", "\n");
    let corps = corps.trim_end();
    let texte = format!("{corps}\n\n{}\n", pied(r, c.commerce, c.osm));
    let html = html(r, corps, c.commerce, c.osm);
    adresse(c.commerce, "Adresse du commerce")?;
    let objet = match c.test {
        Some(_) => format!("[TEST → {}] {objet}", c.commerce),
        None => objet.into(),
    };
    assembler(r, c.test.unwrap_or(c.commerce), &objet, texte, html, Some(&lien_desinscription(r, c.commerce)))
}

/// Email de contrôle envoyé à l'utilisateur depuis les Réglages (MAIL-3).
pub fn essai(r: &Reglages, vers: &str) -> Res<Courriel> {
    let texte = format!(
        "Bonjour,\n\nCet email a été envoyé par {NOM_APP} pour vérifier vos réglages. L'envoi fonctionne.\n\n-- \n{}\n",
        identite(r).join("\n")
    );
    let html = format!("<!DOCTYPE html>\n<html lang=\"fr\">\n<body>\n<p>{}</p>\n</body>\n</html>\n", {
        echapper(texte.trim_end()).replace('\n', "<br>\n")
    });
    assembler(r, vers, "Essai d'envoi réussi", texte, html, None)
}

fn assembler(
    r: &Reglages,
    vers: &str,
    objet: &str,
    texte: String,
    html: String,
    desinscription: Option<&str>,
) -> Res<Courriel> {
    let de = adresse(&r.emails.adresse, "Adresse d'envoi")?;
    let a = adresse(vers, "Destinataire")?;
    let noms: Vec<&str> = [r.nom.trim(), r.entreprise.trim()].into_iter().filter(|n| !n.is_empty()).collect();
    let nom = Some(noms.join(" — ")).filter(|n| !n.is_empty());
    let message_id = format!("{:032x}@{}", rand::random::<u128>(), de.domain());
    let entete = |nom: &'static str, valeur: &str| HeaderValue::new(HeaderName::new_from_ascii_str(nom), valeur.into());
    let mut message = Message::builder()
        .from(Mailbox::new(nom.clone(), de.clone()))
        .reply_to(Mailbox::new(nom, adresse(reponse(r), "Adresse de réponse")?))
        .to(Mailbox::new(None, a.clone()))
        .subject(objet)
        .date_now()
        .message_id(Some(format!("<{message_id}>")))
        .raw_header(entete("Content-Language", "fr"));
    if let Some(lien) = desinscription {
        message = message.raw_header(entete("List-Unsubscribe", &format!("<{lien}>")));
        // Un clic suffit seulement avec une page prévue pour cela (ID-3).
        if r.emails.desinscription_un_clic && lien.starts_with("https://") {
            message = message.raw_header(entete("List-Unsubscribe-Post", "List-Unsubscribe=One-Click"));
        }
    }
    let message = message
        .multipart(MultiPart::alternative_plain_html(texte.clone(), html))
        .map_err(|e| Erreur::Interne(format!("Le message n'a pas pu être préparé : {e}")))?;
    Ok(Courriel { de, a, octets: message.formatted(), message_id, texte })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reglages::Emails;

    fn reglages() -> Reglages {
        Reglages {
            nom: "Camille Exemple".into(),
            entreprise: "Atelier Exemple".into(),
            telephone: "01 23 45 67 89".into(),
            emails: Emails { adresse: "camille@atelier.test".into(), ..Default::default() },
            ..Default::default()
        }
    }

    fn contenu() -> Contenu<'static> {
        Contenu { objet: "Une question", corps: "Bonjour,\n\n1 < 2", commerce: "a@fournil.test", osm: true, test: None }
    }

    fn entete(c: &Courriel, nom: &str) -> Option<String> {
        let texte = String::from_utf8(c.octets.clone()).unwrap();
        let tete = texte.split("\r\n\r\n").next().unwrap().replace("\r\n ", " ");
        tete.lines().find_map(|l| l.strip_prefix(&format!("{nom}: ")).map(String::from))
    }

    #[test]
    fn id1_id2_id6_pied_ajoute_par_l_app() {
        let c = construire(&reglages(), &contenu()).unwrap();
        assert_eq!(
            c.texte,
            "Bonjour,\n\n1 < 2\n\n-- \nCamille Exemple\nAtelier Exemple\n01 23 45 67 89\n\n\
             Votre adresse est publiée sur OpenStreetMap.\n\
             Si vous ne souhaitez plus recevoir de message de ma part, répondez simplement STOP, ou utilisez ce lien : \
             mailto:camille@atelier.test?subject=STOP%20a%40fournil.test\n"
        );
        let page = html(&reglages(), "1 < 2", "a@fournil.test", true);
        assert!(page.contains("<p>1 &lt; 2</p>"));
        assert!(page.contains("<a href=\"mailto:camille@atelier.test?subject=STOP%20a%40fournil.test\">"));
        // Une adresse saisie à la main ne vient pas d'OpenStreetMap.
        assert!(!pied(&reglages(), "a@fournil.test", false).contains("OpenStreetMap"));
        assert!(c.octets.is_ascii());
    }

    #[test]
    fn b103_en_tetes_du_message() {
        let c = construire(&reglages(), &contenu()).unwrap();
        assert_eq!(entete(&c, "Content-Language").as_deref(), Some("fr"));
        assert_eq!(entete(&c, "To").as_deref(), Some("a@fournil.test"));
        assert_eq!(entete(&c, "Message-ID").unwrap(), format!("<{}>", c.message_id));
        assert!(c.message_id.ends_with("@atelier.test"));
        assert!(entete(&c, "Reply-To").unwrap().contains("<camille@atelier.test>"));
        assert!(entete(&c, "Content-Type").unwrap().starts_with("multipart/alternative"));
        assert!(entete(&c, "Date").is_some());
        let essai = construire(&reglages(), &Contenu { test: Some("moi@atelier.test"), ..contenu() }).unwrap();
        assert_eq!(essai.a.to_string(), "moi@atelier.test");
        assert!(essai.texte.contains("STOP%20a%40fournil.test"));
    }

    #[test]
    fn id3_desinscription_en_un_clic_seulement_avec_une_page() {
        let c = construire(&reglages(), &contenu()).unwrap();
        assert_eq!(
            entete(&c, "List-Unsubscribe").as_deref(),
            Some("<mailto:camille@atelier.test?subject=STOP%20a%40fournil.test>")
        );
        assert_eq!(entete(&c, "List-Unsubscribe-Post"), None);
        let mut r = reglages();
        r.emails.desinscription_url = "https://atelier.test/stop".into();
        let c = construire(&r, &contenu()).unwrap();
        assert_eq!(entete(&c, "List-Unsubscribe").as_deref(), Some("<https://atelier.test/stop>"));
        assert_eq!(entete(&c, "List-Unsubscribe-Post"), None);
        r.emails.desinscription_un_clic = true;
        let c = construire(&r, &contenu()).unwrap();
        assert_eq!(entete(&c, "List-Unsubscribe-Post").as_deref(), Some("List-Unsubscribe=One-Click"));
    }

    #[test]
    fn b94_un_saut_de_ligne_est_refuse() {
        for (objet, commerce) in [
            ("Bonjour\r\nBcc: x@y.test", "a@fournil.test"),
            ("Objet", "a@fournil.test\nb@c.test"),
            ("Objet", "é@fournil.test"),
        ] {
            assert!(construire(&reglages(), &Contenu { objet, commerce, ..contenu() }).is_err());
        }
    }
}
