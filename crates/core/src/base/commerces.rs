//! Lecture et enregistrement des commerces, avec leur suivi.

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use serde::{Deserialize, Serialize};

use crate::analyse::{EtatSite, Probleme};
use crate::categories::Etiquettes;
use crate::potentiel::Potentiel;
use crate::suivi::Statut;
use crate::texte::{cle_zone, plier};
use crate::{Erreur, Res};

/// Un commerce, son site et son suivi.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Commerce {
    pub osm_id: String,
    pub name: String,
    pub category_group: String,
    pub category: String,
    pub osm_tag: String,
    pub address: String,
    pub street: String,
    pub housenumber: String,
    pub postcode: String,
    pub city: String,
    pub phone: String,
    pub email: String,
    pub website: String,
    /// `osm`, `app` (trouvé par l'app) ou `manuel`.
    pub website_source: String,
    pub social: String,
    pub opening_hours: String,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub is_chain: bool,
    pub brand: String,
    pub first_seen: String,
    pub last_seen: String,
    pub gone: bool,

    pub site_state: Option<EtatSite>,
    pub score: Option<i64>,
    pub problems: Vec<Probleme>,
    pub infos: Vec<String>,
    pub final_url: String,
    pub analyzed_at: Option<String>,
    pub analyzed_url: String,
    pub load_seconds: Option<f64>,
    pub pagespeed: Option<serde_json::Value>,

    pub site_possible: String,
    pub site_possible_preuve: String,
    pub sites_rejetes: Vec<String>,
    pub site_cherche_le: Option<String>,
    pub sans_site_verifie_le: Option<String>,

    pub priority: i64,
    pub priority_reason: String,
    pub potential_auto: Option<Potentiel>,
    pub potential_reason: String,

    pub status: Statut,
    pub relance: Option<String>,
    pub note: String,
    /// Choix fait à la main. Vide : le potentiel calculé s'applique.
    pub potential_manuel: Option<Potentiel>,
    pub contact_name: String,
    pub rdv_at: Option<String>,
    pub assigned: String,
    pub last_contact_at: Option<String>,
    pub email_sent_at: Option<String>,
    pub notion_page_id: Option<String>,
}

impl Commerce {
    /// Le potentiel affiché : le choix de l'utilisateur, sinon celui de l'app.
    pub fn potentiel(&self) -> Potentiel {
        self.potential_manuel.or(self.potential_auto).unwrap_or(Potentiel::Faible)
    }

    pub fn osm_url(&self) -> String {
        format!("https://www.openstreetmap.org/{}", self.osm_id)
    }
}

/// Ce qu'OpenStreetMap dit d'un commerce.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DonneesOsm {
    pub osm_id: String,
    pub name: String,
    pub category_group: String,
    pub category: String,
    pub osm_tag: String,
    pub address: String,
    pub street: String,
    pub housenumber: String,
    pub postcode: String,
    pub city: String,
    pub phone: String,
    pub email: String,
    pub website: String,
    pub social: String,
    pub opening_hours: String,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub is_chain: bool,
    pub brand: String,
    pub tags: Etiquettes,
}

const COLONNES: &str = "b.osm_id, b.name, b.category_group, b.category, b.osm_tag, b.address, b.street, b.housenumber,
    b.postcode, b.city, b.phone, b.email, b.website, b.website_source, b.social, b.opening_hours, b.lat, b.lon,
    b.is_chain, b.brand, b.first_seen, b.last_seen, b.gone, b.site_state, b.score, b.problems, b.infos, b.final_url,
    b.analyzed_at, b.analyzed_url, b.load_seconds, b.pagespeed, b.site_possible, b.site_possible_preuve,
    b.sites_rejetes, b.site_cherche_le, b.sans_site_verifie_le, b.priority, b.priority_reason, b.potential_auto,
    b.potential_reason, f.status, f.relance, f.note, f.potential, f.contact_name, f.rdv_at, f.assigned,
    f.last_contact_at, f.email_sent_at, n.page_id";

/// Tables à joindre pour lire un commerce entier. `b`, `f` et `n` servent aussi aux filtres.
pub const JOINTURES: &str = "businesses b LEFT JOIN followups f ON f.osm_id=b.osm_id
    LEFT JOIN notion_links n ON n.osm_id=b.osm_id";

fn json<T: Default + for<'a> Deserialize<'a>>(texte: Option<String>) -> T {
    texte.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn commerce(l: &Row<'_>) -> rusqlite::Result<Commerce> {
    let etat: Option<String> = l.get("site_state")?;
    let potentiel: Option<String> = l.get("potential_auto")?;
    let manuel: Option<String> = l.get("potential")?;
    let statut: Option<String> = l.get("status")?;
    Ok(Commerce {
        osm_id: l.get("osm_id")?,
        name: l.get("name")?,
        category_group: l.get("category_group")?,
        category: l.get("category")?,
        osm_tag: l.get("osm_tag")?,
        address: l.get("address")?,
        street: l.get("street")?,
        housenumber: l.get("housenumber")?,
        postcode: l.get("postcode")?,
        city: l.get("city")?,
        phone: l.get("phone")?,
        email: l.get("email")?,
        website: l.get("website")?,
        website_source: l.get("website_source")?,
        social: l.get("social")?,
        opening_hours: l.get("opening_hours")?,
        lat: l.get("lat")?,
        lon: l.get("lon")?,
        is_chain: l.get("is_chain")?,
        brand: l.get("brand")?,
        first_seen: l.get("first_seen")?,
        last_seen: l.get("last_seen")?,
        gone: l.get("gone")?,
        site_state: etat.as_deref().and_then(EtatSite::lire),
        score: l.get("score")?,
        problems: json(l.get("problems")?),
        infos: json(l.get("infos")?),
        final_url: l.get("final_url")?,
        analyzed_at: l.get("analyzed_at")?,
        analyzed_url: l.get("analyzed_url")?,
        load_seconds: l.get("load_seconds")?,
        pagespeed: json(l.get("pagespeed")?),
        site_possible: l.get("site_possible")?,
        site_possible_preuve: l.get("site_possible_preuve")?,
        sites_rejetes: json(l.get("sites_rejetes")?),
        site_cherche_le: l.get("site_cherche_le")?,
        sans_site_verifie_le: l.get("sans_site_verifie_le")?,
        priority: l.get("priority")?,
        priority_reason: l.get("priority_reason")?,
        potential_auto: potentiel.as_deref().and_then(Potentiel::lire),
        potential_reason: l.get("potential_reason")?,
        status: statut.as_deref().and_then(Statut::lire).unwrap_or_default(),
        relance: l.get("relance")?,
        note: l.get::<_, Option<String>>("note")?.unwrap_or_default(),
        potential_manuel: manuel.as_deref().and_then(Potentiel::lire),
        contact_name: l.get::<_, Option<String>>("contact_name")?.unwrap_or_default(),
        rdv_at: l.get("rdv_at")?,
        assigned: l.get::<_, Option<String>>("assigned")?.unwrap_or_default(),
        last_contact_at: l.get("last_contact_at")?,
        email_sent_at: l.get("email_sent_at")?,
        notion_page_id: l.get("page_id")?,
    })
}

/// Commerces choisis par une suite SQL (`WHERE … ORDER BY …`). Le texte ne vient jamais de l'utilisateur.
pub fn choisir(c: &Connection, suite: &str, valeurs: &[&dyn rusqlite::ToSql]) -> Res<Vec<Commerce>> {
    let mut requete = c.prepare_cached(&format!("SELECT {COLONNES} FROM {JOINTURES} {suite}"))?;
    let lignes = requete.query_map(valeurs, commerce)?;
    Ok(lignes.collect::<Result<_, _>>()?)
}

pub fn lire(c: &Connection, osm_id: &str) -> Res<Option<Commerce>> {
    Ok(choisir(c, "WHERE b.osm_id=?", &[&osm_id])?.pop())
}

/// Comme [`lire`], avec l'erreur affichée quand le commerce n'existe pas.
pub fn exiger(c: &Connection, osm_id: &str) -> Res<Commerce> {
    lire(c, osm_id)?.ok_or_else(|| Erreur::Introuvable("Commerce inconnu.".into()))
}

pub fn tous(c: &Connection) -> Res<Vec<Commerce>> {
    choisir(c, "", &[])
}

/// Zones d'un commerce, de la plus ancienne à la plus récente.
pub fn zones_de(c: &Connection, osm_id: &str) -> Res<Vec<String>> {
    let mut requete = c.prepare_cached(
        "SELECT z.nom FROM business_zones l JOIN zones z ON z.cle=l.zone WHERE l.osm_id=? ORDER BY l.first_seen, z.nom",
    )?;
    let noms = requete.query_map([osm_id], |l| l.get(0))?;
    Ok(noms.collect::<Result<_, _>>()?)
}

/// Crée la zone si besoin et rend sa clé. La première écriture est gardée pour l'affichage (B143).
pub fn zone(tx: &Transaction<'_>, nom: &str) -> Res<String> {
    let cle = cle_zone(nom);
    tx.prepare_cached("INSERT OR IGNORE INTO zones (cle, nom) VALUES (?,?)")?.execute([cle.as_str(), nom.trim()])?;
    Ok(cle)
}

/// Texte où chercher : nom, adresse et site, sans accents ni majuscules.
fn texte_cherche(nom: &str, adresse: &str, site: &str) -> String {
    plier(&format!("{nom}\n{adresse}\n{site}"))
}

/// Enregistre un commerce vu dans une zone. Rend vrai s'il est nouveau dans la base.
///
/// Ce que l'utilisateur a saisi l'emporte sur OpenStreetMap : site, téléphone, email.
/// Un site changé efface l'ancienne analyse, qui parlait d'un autre site.
pub fn enregistrer(tx: &Transaction<'_>, d: &DonneesOsm, cle_zone: &str, instant: &str) -> Res<bool> {
    let ancien: Option<(String, String)> = tx
        .prepare_cached("SELECT website, website_source FROM businesses WHERE osm_id=?")?
        .query_row([&d.osm_id], |l| Ok((l.get(0)?, l.get(1)?)))
        .optional()?;
    let nouveau = ancien.is_none();
    let (site, source) = match &ancien {
        Some((site, source)) if source == "manuel" || (source == "app" && d.website.is_empty()) => {
            (site.as_str(), source.as_str())
        }
        _ => (d.website.as_str(), "osm"),
    };
    let tags = serde_json::to_string(&d.tags)?;
    tx.prepare_cached(
        "INSERT INTO businesses (osm_id, name, category_group, category, osm_tag, address, street, housenumber, postcode,
            city, phone, email, website, website_source, social, opening_hours, lat, lon, is_chain, brand, tags,
            first_seen, last_seen, nom_plie, recherche)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?22,?23,?24)
         ON CONFLICT(osm_id) DO UPDATE SET name=excluded.name, category_group=excluded.category_group,
            category=excluded.category, osm_tag=excluded.osm_tag, address=excluded.address, street=excluded.street,
            housenumber=excluded.housenumber, postcode=excluded.postcode, city=excluded.city,
            phone=CASE WHEN phone_manuel<>'' THEN phone_manuel ELSE excluded.phone END,
            email=CASE WHEN email_manuel<>'' THEN email_manuel ELSE excluded.email END,
            social=excluded.social, opening_hours=excluded.opening_hours, lat=excluded.lat, lon=excluded.lon,
            is_chain=excluded.is_chain, brand=excluded.brand, tags=excluded.tags, last_seen=excluded.last_seen, gone=0,
            nom_plie=excluded.nom_plie, recherche=excluded.recherche, website_source=excluded.website_source",
    )?
    .execute(params![
        d.osm_id,
        d.name,
        d.category_group,
        d.category,
        d.osm_tag,
        d.address,
        d.street,
        d.housenumber,
        d.postcode,
        d.city,
        d.phone,
        d.email,
        site,
        source,
        d.social,
        d.opening_hours,
        d.lat,
        d.lon,
        d.is_chain,
        d.brand,
        tags,
        instant,
        plier(&d.name),
        texte_cherche(&d.name, &d.address, site),
    ])?;
    if ancien.as_ref().is_some_and(|(avant, _)| avant != site) {
        changer_site(tx, &d.osm_id, site, source)?;
    }
    lier_zone(tx, &d.osm_id, cle_zone, instant)?;
    Ok(nouveau)
}

pub fn lier_zone(tx: &Transaction<'_>, osm_id: &str, cle_zone: &str, instant: &str) -> Res<()> {
    tx.prepare_cached(
        "INSERT INTO business_zones (osm_id, zone, first_seen, last_seen) VALUES (?1,?2,?3,?3)
         ON CONFLICT(osm_id, zone) DO UPDATE SET last_seen=excluded.last_seen",
    )?
    .execute([osm_id, cle_zone, instant])?;
    Ok(())
}

/// Change le site d'un commerce et oublie l'analyse de l'ancien. `site` vide : il n'en a plus.
pub fn changer_site(tx: &Transaction<'_>, osm_id: &str, site: &str, source: &str) -> Res<()> {
    let (nom, adresse): (String, String) =
        tx.query_row("SELECT name, address FROM businesses WHERE osm_id=?", [osm_id], |l| Ok((l.get(0)?, l.get(1)?)))?;
    tx.prepare_cached(
        "UPDATE businesses SET website=?2, website_source=?3, recherche=?4, site_state=NULL, score=NULL, problems='[]',
            infos='[]', final_url='', analyzed_at=NULL, analyzed_url='', load_seconds=NULL, pagespeed=NULL,
            site_possible='', site_possible_preuve=''
         WHERE osm_id=?1",
    )?
    .execute(params![osm_id, site, source, texte_cherche(&nom, &adresse, site)])?;
    Ok(())
}

/// Nombre de commerces par valeur d'une colonne de `businesses`, sans les disparus.
pub fn compter_par(c: &Connection, expression: &'static str, condition: &'static str) -> Res<BTreeMap<String, i64>> {
    let sql = format!("SELECT COALESCE({expression},''), count(*) FROM {JOINTURES} WHERE {condition} GROUP BY 1");
    let mut requete = c.prepare_cached(&sql)?;
    let lignes = requete.query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?;
    Ok(lignes.collect::<Result<_, _>>()?)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::base::Base;

    pub fn donnees(osm_id: &str, nom: &str) -> DonneesOsm {
        DonneesOsm {
            osm_id: osm_id.into(),
            name: nom.into(),
            category_group: "boutiques".into(),
            category: "Boulangerie".into(),
            osm_tag: "shop=bakery".into(),
            lat: Some(45.44),
            lon: Some(4.387),
            ..Default::default()
        }
    }

    pub fn ajouter(base: &Base, d: &DonneesOsm, nom_zone: &str) -> bool {
        base.ecrire(|tx| {
            let cle = zone(tx, nom_zone)?;
            enregistrer(tx, d, &cle, "2026-07-01T08:00:00+00:00")
        })
        .unwrap()
    }

    pub fn relire(base: &Base, osm_id: &str) -> Commerce {
        base.lire(|c| exiger(c, osm_id)).unwrap()
    }

    #[test]
    fn b143_la_meme_ville_ecrite_autrement_est_la_meme_zone() {
        let (_d, base) = Base::d_essai();
        assert!(ajouter(&base, &donnees("node/1", "A"), "Saint-Étienne"));
        assert!(!ajouter(&base, &donnees("node/1", "A"), " saint-étienne "));
        base.lire(|c| {
            assert_eq!(zones_de(c, "node/1")?, ["Saint-Étienne"]);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn une_saisie_de_l_utilisateur_survit_a_une_recherche() {
        let (_d, base) = Base::d_essai();
        ajouter(&base, &donnees("node/1", "A"), "Lyon");
        base.ecrire(|tx| {
            changer_site(tx, "node/1", "https://a.test", "manuel")?;
            tx.execute("UPDATE businesses SET phone='01', phone_manuel='01'", [])?;
            Ok(())
        })
        .unwrap();
        ajouter(
            &base,
            &DonneesOsm { phone: "02".into(), website: "https://b.test".into(), ..donnees("node/1", "A") },
            "Lyon",
        );
        let c = relire(&base, "node/1");
        assert_eq!(
            (c.website.as_str(), c.phone.as_str(), c.website_source.as_str()),
            ("https://a.test", "01", "manuel")
        );
    }

    #[test]
    fn un_site_change_efface_l_ancienne_analyse() {
        let (_d, base) = Base::d_essai();
        ajouter(&base, &DonneesOsm { website: "https://a.test".into(), ..donnees("node/1", "A") }, "Lyon");
        base.ecrire(|tx| {
            tx.execute("UPDATE businesses SET site_state='Cassé', analyzed_at='x', analyzed_url='https://a.test'", [])?;
            Ok(())
        })
        .unwrap();
        ajouter(&base, &DonneesOsm { website: "https://a.test".into(), ..donnees("node/1", "A") }, "Lyon");
        assert_eq!(relire(&base, "node/1").site_state, Some(EtatSite::Casse));
        ajouter(&base, &DonneesOsm { website: "https://b.test".into(), ..donnees("node/1", "A") }, "Lyon");
        let c = relire(&base, "node/1");
        assert_eq!((c.site_state, c.analyzed_at, c.website.as_str()), (None, None, "https://b.test"));
    }
}
