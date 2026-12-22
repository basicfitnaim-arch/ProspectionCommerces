//! Recherche des commerces d'une zone (P13).
//!
//! Aperçu et recherche partent du même ensemble : les commerces du fichier régional qui sont vraiment dans la
//! zone. Il est toujours complet, ce qui permet de dire sans se tromper qu'un commerce a disparu.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};

use crate::analyse::EtatSite;
use crate::base::Base;
use crate::base::commerces::{self, Commerce, DonneesOsm};
use crate::categories::{CLES, Etiquettes, GROUPES, Selection};
use crate::chemins::Chemins;
use crate::osm::convertir::convertir;
use crate::osm::geometrie::{Forme, distance_m};
use crate::osm::lieux::{self, Lieu, Niveau};
use crate::osm::overpass::{self, Memoire, Portee};
use crate::osm::regions::{self, Annonce, RegionLocale};
use crate::osm::{DefinitionZone, est_reseau_social};
use crate::reglages::Reglages;
use crate::reseau::Reseau;
use crate::secrets::{Cle, Secrets};
use crate::taches::Tache;
use crate::texte::{cle_zone, plier};
use crate::{Erreur, Res, analyse, potentiel, temps};

/// Un objet redessiné dans OpenStreetMap change de numéro, mais bouge peu (P13).
const DEPLACEMENT_M: f64 = 60.0;
/// Temps moyen pour analyser un site, en secondes.
const DUREE_ANALYSE_S: f64 = 4.0;
const RAYON_PAR_DEFAUT_M: u32 = 1000;

/// Ce dont une recherche a besoin.
#[derive(Clone, Copy)]
pub struct Contexte<'a> {
    pub base: &'a Base,
    pub chemins: &'a Chemins,
    pub reseau: &'a Reseau,
    pub reglages: &'a Reglages,
    pub secrets: &'a Secrets,
    /// Dernière réponse du serveur Overpass personnel.
    pub memoire: &'a Memoire,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Etendue {
    /// Tout le lieu trouvé.
    #[default]
    Zone,
    /// Un cercle autour de son centre.
    Radius,
}

/// Les quatre questions de l'assistant : où, quoi, lesquels garder, combien.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Criteres {
    pub zone: String,
    pub scope: Etendue,
    pub radius_m: Option<u32>,
    pub groups: Vec<String>,
    pub types: Vec<String>,
    pub require_phone: bool,
    pub exclude_chains: bool,
    pub only_no_site: bool,
    /// 0 : sans limite.
    pub max_results: usize,
    pub auto_notion: bool,
    /// Ne pas télécharger de région : chercher dans les commerces déjà connus.
    pub local_only: bool,
}

impl Default for Criteres {
    fn default() -> Self {
        Self {
            zone: String::new(),
            scope: Etendue::Zone,
            radius_m: None,
            groups: Vec::new(),
            types: Vec::new(),
            require_phone: false,
            exclude_chains: true,
            only_no_site: false,
            max_results: 0,
            auto_notion: false,
            local_only: false,
        }
    }
}

impl Criteres {
    pub fn selection(&self) -> Res<Selection> {
        Selection::nouvelle(&self.types, &self.groups)
    }

    /// Lieu et rayon demandés. Un nom affiché, « Jacquard (500 m) », se relit tel quel (B43).
    pub fn definition(&self) -> DefinitionZone {
        let lue = DefinitionZone::depuis_nom(&self.zone);
        let demande = match self.scope {
            Etendue::Radius => Some(self.radius_m.or(lue.rayon_m).filter(|r| *r > 0).unwrap_or(RAYON_PAR_DEFAUT_M)),
            Etendue::Zone => lue.rayon_m,
        };
        DefinitionZone { rayon_m: demande.map(|r| r.clamp(100, 5000)), ..lue }
    }
}

/// Une zone située : son nom, son lieu et sa forme exacte.
#[derive(Debug, Clone)]
pub struct Zone {
    pub definition: DefinitionZone,
    pub lieu: Lieu,
    pub forme: Forme,
    /// À dire à l'utilisateur, par exemple quand le lieu n'a pas de limites connues.
    pub remarque: String,
}

impl Zone {
    /// Le rayon est fixé ici, une fois pour toutes (B121).
    pub fn nouvelle(definition: DefinitionZone, lieu: Lieu, rayon_quartier_m: u32) -> Res<Self> {
        let cercle = |rayon_m| Forme::Cercle { lat: lieu.lat, lon: lieu.lon, rayon_m };
        let mut remarque = String::new();
        let forme = match definition.rayon_m {
            Some(rayon) => cercle(rayon),
            None if lieu.level == Niveau::TropGrand => {
                return Err(Erreur::saisie(format!(
                    "« {} » est trop grand (région, département ou pays). Choisissez une ville, un quartier, ou un \
                     rayon autour d'une adresse.",
                    definition.texte
                )));
            }
            None if lieu.contour.est_vide() => {
                if lieu.sans_limites() {
                    remarque = format!(
                        "Les limites de « {} » ne sont pas connues : la recherche se fait à {rayon_quartier_m} m autour \
                         de son centre.",
                        definition.texte
                    );
                }
                cercle(rayon_quartier_m)
            }
            None => Forme::Contour { centre: (lieu.lat, lieu.lon), contour: lieu.contour.clone() },
        };
        Ok(Self { definition, lieu, forme, remarque })
    }

    pub fn nom(&self) -> String {
        self.definition.nom()
    }

    fn portee(&self) -> Portee {
        match (&self.forme, self.lieu.area_id) {
            (Forme::Contour { .. }, Some(id)) => Portee::Surface(id),
            (Forme::Cercle { lat, lon, rayon_m }, _) => Portee::Cercle { lat: *lat, lon: *lon, rayon_m: *rayon_m },
            // Un contour vient toujours d'un objet numéroté. Par sûreté, un cercle large.
            (Forme::Contour { centre, .. }, None) => Portee::Cercle { lat: centre.0, lon: centre.1, rayon_m: 5000 },
        }
    }
}

/// Zone gardée en base, pour la relancer sans interroger Nominatim (OSM-4).
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct ZoneGardee {
    #[serde(flatten)]
    definition: DefinitionZone,
    lieu: Option<Lieu>,
}

/// Cherche un lieu et propose les réponses possibles. Seule la première garde son contour, pour la carte.
/// `refaire` : « Chercher à nouveau », sans le cache (D27).
pub async fn situer(cx: Contexte<'_>, texte: &str, refaire: bool) -> Res<Vec<Lieu>> {
    if refaire {
        cx.memoire.oublier();
    }
    let texte = DefinitionZone::depuis_nom(texte).texte;
    let mut lieux = lieux::chercher(cx.base, cx.reseau, cx.reglages, &texte, refaire).await?;
    lieux.iter_mut().skip(1).for_each(|l| *l = l.sans_contour());
    Ok(lieux)
}

async fn zone(cx: Contexte<'_>, criteres: &Criteres, connu: Option<Lieu>) -> Res<Zone> {
    let definition = criteres.definition();
    let lieu = match connu {
        Some(lieu) => lieu,
        None => lieux::chercher(cx.base, cx.reseau, cx.reglages, &definition.texte, false).await?.swap_remove(0),
    };
    Zone::nouvelle(definition, lieu, cx.reglages.analyse.rayon_quartier_m)
}

/// D'où viennent les commerces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// Fichier régional d'OpenStreetMap, sur le poste.
    Region,
    /// Serveur Overpass de l'utilisateur.
    Serveur,
    /// Commerces déjà connus de l'app : la liste peut être incomplète.
    Locale,
}

/// Commerces de la zone, avant les critères.
struct Trouves {
    commerces: Vec<DonneesOsm>,
    /// Commerces apparus dans OpenStreetMap depuis le premier fichier de la région, avec la date.
    apparus: HashMap<String, String>,
    source: Source,
    erreur: String,
    date: String,
    remarque: String,
    regions: Vec<RegionLocale>,
}

impl Trouves {
    fn de(source: Source, commerces: Vec<DonneesOsm>, date: String) -> Self {
        Self {
            commerces,
            apparus: HashMap::new(),
            source,
            erreur: String::new(),
            date,
            remarque: String::new(),
            regions: Vec::new(),
        }
    }
}

fn du_catalogue(c: &Connection, selection: &Selection, forme: &Forme, regions: Vec<RegionLocale>) -> Res<Trouves> {
    let cadre = forme.cadre();
    let dates: HashMap<&str, &str> = regions.iter().map(|r| (r.id.as_str(), r.donnees_du.as_str())).collect();
    let mut requete = c.prepare_cached(
        "SELECT osm_id, region, lat, lon, is_chain, vu_le, tags FROM catalogue
         WHERE lat BETWEEN ? AND ? AND lon BETWEEN ? AND ?",
    )?;
    let mut lignes = requete.query([cadre.sud, cadre.nord, cadre.ouest, cadre.est])?;
    // Deux régions voisines peuvent avoir le même commerce : les données les plus récentes l'emportent.
    let mut gardes: HashMap<String, (String, DonneesOsm)> = HashMap::new();
    let (mut apparus, mut anciens) = (HashMap::new(), HashSet::new());
    while let Some(l) = lignes.next()? {
        let (lat, lon): (f64, f64) = (l.get(2)?, l.get(3)?);
        if !forme.contient(lat, lon) {
            continue;
        }
        let tags: Etiquettes = serde_json::from_str(&l.get::<_, String>(6)?).unwrap_or_default();
        let id: String = l.get(0)?;
        let Some(mut commerce) = selection.accepte(&tags).then(|| convertir(&id, Some((lat, lon)), &tags)).flatten()
        else {
            continue;
        };
        commerce.is_chain = l.get(4)?;
        match l.get::<_, Option<String>>(5)? {
            Some(vu_le) => _ = apparus.insert(id.clone(), vu_le),
            None => _ = anciens.insert(id.clone()),
        }
        let region: String = l.get(1)?;
        let date = dates.get(region.as_str()).copied().unwrap_or_default();
        if gardes.get(&id).is_none_or(|(autre, _)| autre.as_str() < date) {
            gardes.insert(id, (date.to_string(), commerce));
        }
    }
    apparus.retain(|id, _| !anciens.contains(id));
    let date = regions.iter().map(|r| r.donnees_du.clone()).min().unwrap_or_default();
    let commerces = gardes.into_values().map(|(_, c)| c).collect();
    Ok(Trouves { apparus, regions, ..Trouves::de(Source::Region, commerces, date) })
}

/// Commerces déjà connus de l'app, quand OpenStreetMap ne répond pas (OSM-11).
fn deja_connus(c: &Connection, selection: &Selection, forme: &Forme, erreur: String) -> Res<Trouves> {
    let mut connus = connus(c, forme)?;
    connus.retain(|k| !k.gone && selection.accepte(&k.tags));
    if connus.is_empty() {
        let message = format!("{erreur} Aucun commerce correspondant n'est déjà dans la base locale.");
        return Err(Erreur::service(message.trim_start()));
    }
    let date = connus.iter().map(|k| k.last_seen.clone()).max().unwrap_or_default();
    let ids: Vec<String> = connus.into_iter().map(|k| k.osm_id).collect();
    let commerces = fiches(c, &ids)?.into_values().map(depuis_la_fiche).collect();
    Ok(Trouves { erreur, ..Trouves::de(Source::Locale, commerces, date) })
}

fn depuis_la_fiche(c: Commerce) -> DonneesOsm {
    DonneesOsm {
        osm_id: c.osm_id,
        name: c.name,
        category_group: c.category_group,
        category: c.category,
        osm_tag: c.osm_tag,
        phone: c.phone,
        email: c.email,
        website: c.website,
        social: c.social,
        lat: c.lat,
        lon: c.lon,
        is_chain: c.is_chain,
        brand: c.brand,
        ..Default::default()
    }
}

/// Régions à télécharger avant de chercher dans cette zone, avec leur taille. Vide : tout est là (OSM-10).
pub async fn regions_necessaires(cx: Contexte<'_>, criteres: &Criteres) -> Res<Vec<Annonce>> {
    if cx.secrets.present(Cle::Overpass) || criteres.local_only {
        return Ok(Vec::new());
    }
    let zone = zone(cx, criteres, None).await?;
    Ok(couverture(cx, &zone.forme).await?.a_telecharger)
}

struct Couverture {
    regions: Vec<RegionLocale>,
    a_telecharger: Vec<Annonce>,
    remarque: String,
}

/// Vrai si ces points sans données ne sont qu'au bord de la zone.
fn au_bord(points: &[(f64, f64)], forme: &Forme) -> bool {
    points.first() != Some(&forme.centre()) && points.len() * 4 <= forme.reperes().len()
}

/// Compare la zone aux régions du poste. Une région voisine qui ne touche que le bord n'est pas exigée.
async fn couverture(cx: Contexte<'_>, forme: &Forme) -> Res<Couverture> {
    let (regions, manquants) = regions::couverture(&cx.base.lire(regions::liste)?, forme);
    let mut resultat = Couverture { regions, a_telecharger: Vec::new(), remarque: String::new() };
    if manquants.is_empty() {
        return Ok(resultat);
    }
    let toutes = match regions::index(cx.chemins, cx.reseau, cx.reglages).await {
        // Sans réseau, le bord manquant n'empêche pas de chercher dans le reste (OSM-5).
        Err(Erreur::Service(_)) if au_bord(&manquants, forme) => {
            resultat.remarque = "Le bord de la zone dépasse les régions présentes sur ce poste.".into();
            return Ok(resultat);
        }
        autre => autre?,
    };
    let choisies = regions::choisir(&toutes, &manquants);
    if choisies.is_empty() {
        // Les points sans région sont en mer.
        return if resultat.regions.is_empty() {
            Err(Erreur::saisie("Aucune région d'OpenStreetMap ne correspond à cette zone."))
        } else {
            Ok(resultat)
        };
    }
    // La région du centre d'abord, puis d'autres tant que plus d'un quart du tour reste sans données.
    let dans = |r: &regions::Region, (lat, lon): (f64, f64)| r.contour.contient(lat, lon);
    let mut restants: Vec<_> = manquants.into_iter().filter(|p| choisies.iter().any(|r| dans(r, *p))).collect();
    let mut voulues = Vec::new();
    for region in &choisies {
        if au_bord(&restants, forme) {
            break;
        }
        restants.retain(|p| !dans(region, *p));
        voulues.push(*region);
    }
    if voulues.is_empty() {
        let noms: Vec<&str> = choisies.iter().map(|r| r.nom.as_str()).collect();
        resultat.remarque =
            format!("Le bord de la zone est dans une autre région, pas téléchargée : {}.", noms.join(", "));
    }
    for region in voulues {
        // Sans la taille, le choix reste possible : l'écran dit qu'elle est inconnue.
        let annonce = regions::annoncer(cx.chemins, cx.reseau, cx.reglages, region).await;
        resultat.a_telecharger.push(annonce.unwrap_or_else(|_| Annonce {
            id: region.id.clone(),
            nom: region.nom.clone(),
            octets: None,
            deja: 0,
            donnees_du: None,
        }));
    }
    Ok(resultat)
}

fn accord(annonces: &[Annonce]) -> Erreur {
    let noms: Vec<String> = annonces
        .iter()
        .map(|a| format!("{} ({})", a.nom, a.octets.map_or("taille inconnue".into(), regions::taille_en_phrase)))
        .collect();
    Erreur::Accord {
        code: "region".into(),
        message: format!(
            "Pour chercher ici, l'app doit d'abord télécharger les commerces d'OpenStreetMap de votre région : {}.",
            noms.join(", ")
        ),
    }
}

async fn obtenir(cx: Contexte<'_>, tache: &Tache, criteres: &Criteres, zone: &Zone) -> Res<Trouves> {
    let selection = criteres.selection()?;
    let locale = |erreur: String| cx.base.lire(|c| deja_connus(c, &selection, &zone.forme, erreur));
    if criteres.local_only {
        return locale(String::new());
    }
    let mut panne = String::new();
    if let Some(adresse) = cx.secrets.lire(Cle::Overpass) {
        let demande = (&selection, zone.portee());
        match overpass::chercher(cx.reseau, &cx.reglages.contact_osm, &adresse, tache, cx.memoire, demande).await {
            Ok(commerces) => return Ok(Trouves::de(Source::Serveur, commerces.to_vec(), temps::maintenant())),
            Err(Erreur::Service(e)) => panne = e,
            Err(e) => return Err(e),
        }
    }
    match tache.ou_annuler(couverture(cx, &zone.forme)).await? {
        Ok(c) if c.a_telecharger.is_empty() => {
            let trouves = cx.base.lire(|b| du_catalogue(b, &selection, &zone.forme, c.regions))?;
            Ok(Trouves { erreur: panne, remarque: c.remarque, ..trouves })
        }
        Ok(c) if panne.is_empty() => Err(accord(&c.a_telecharger)),
        Err(Erreur::Service(e)) if panne.is_empty() => locale(e),
        Ok(_) | Err(Erreur::Service(_)) => locale(panne),
        Err(e) => Err(e),
    }
}

/// Commerce déjà en base, réduit à ce qu'il faut pour le retrouver.
struct Connu {
    osm_id: String,
    nom: String,
    groupe: String,
    position: (f64, f64),
    gone: bool,
    last_seen: String,
    tags: Etiquettes,
}

impl Connu {
    /// Vrai si une réponse de ce serveur Overpass aurait contenu ce commerce. Ses filtres ne lisent pas les
    /// activités multiples (`shop=bakery;pastry`) : leur absence ne veut rien dire.
    fn attendu_du_serveur(&self, selection: &Selection) -> bool {
        let multiple = CLES.iter().any(|cle| self.tags.get(*cle).is_some_and(|v| v.contains(';')));
        !multiple && selection.accepte(&self.tags)
    }
}

fn connus(c: &Connection, forme: &Forme) -> Res<Vec<Connu>> {
    let cadre = forme.cadre();
    let mut requete = c.prepare_cached(
        "SELECT osm_id, nom_plie, category_group, lat, lon, gone, last_seen, tags FROM businesses
         WHERE lat BETWEEN ? AND ? AND lon BETWEEN ? AND ? ORDER BY osm_id",
    )?;
    let lignes = requete.query_map([cadre.sud, cadre.nord, cadre.ouest, cadre.est], |l| {
        Ok(Connu {
            osm_id: l.get(0)?,
            nom: l.get(1)?,
            groupe: l.get(2)?,
            position: (l.get(3)?, l.get(4)?),
            gone: l.get(5)?,
            last_seen: l.get(6)?,
            tags: serde_json::from_str(&l.get::<_, String>(7)?).unwrap_or_default(),
        })
    })?;
    let mut connus: Vec<Connu> = lignes.collect::<Result<_, _>>()?;
    connus.retain(|k| forme.contient(k.position.0, k.position.1));
    Ok(connus)
}

fn fiches(c: &Connection, ids: &[String]) -> Res<HashMap<String, Commerce>> {
    let json = serde_json::to_string(ids)?;
    let liste = commerces::choisir(c, "WHERE b.osm_id IN (SELECT value FROM json_each(?))", &[&json])?;
    Ok(liste.into_iter().map(|c| (c.osm_id.clone(), c)).collect())
}

/// Un commerce de la zone, avec ce que l'utilisateur en sait déjà.
struct Candidat {
    osm: DonneesOsm,
    site: String,
    telephone: String,
    a_analyser: bool,
    distance: f64,
}

fn candidats(c: &Connection, trouves: Vec<DonneesOsm>, centre: (f64, f64), jours: u32) -> Res<Vec<Candidat>> {
    let ids: Vec<String> = trouves.iter().map(|d| d.osm_id.clone()).collect();
    let mut connues = fiches(c, &ids)?;
    let mut requete = c.prepare_cached("SELECT osm_id, phone_manuel FROM businesses WHERE phone_manuel<>''")?;
    let saisis: HashMap<String, String> =
        requete.query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?.collect::<Result<_, _>>()?;
    let candidat = |osm: DonneesOsm| {
        let mut fiche = connues.remove(&osm.osm_id).unwrap_or_default();
        // La saisie de l'utilisateur l'emporte, comme à l'enregistrement.
        let garde = fiche.website_source == "manuel" || (fiche.website_source == "app" && osm.website.is_empty());
        if !garde {
            fiche.website.clone_from(&osm.website);
        }
        (fiche.is_chain, fiche.gone) = (osm.is_chain, false);
        Candidat {
            // La même question que l'analyse elle-même (B122).
            a_analyser: !fiche.website.is_empty() && analyse::est_a_analyser(&fiche, jours),
            site: fiche.website,
            telephone: saisis.get(&osm.osm_id).unwrap_or(&osm.phone).clone(),
            distance: osm.lat.zip(osm.lon).map_or(f64::MAX, |p| distance_m(centre, p)),
            osm,
        }
    };
    Ok(trouves.into_iter().map(candidat).collect())
}

/// Commerces écartés, chacun compté dans le premier motif qui le concerne.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Retires {
    pub enseignes: usize,
    pub sans_telephone: usize,
    pub ont_un_site: usize,
    pub au_dela_du_maximum: usize,
}

/// Garde les commerces qui répondent aux critères, les plus proches d'abord.
fn trier(candidats: Vec<Candidat>, criteres: &Criteres) -> (Vec<Candidat>, Retires) {
    let mut retires = Retires::default();
    let mut gardes: Vec<Candidat> = candidats
        .into_iter()
        .filter(|c| {
            let motif = if criteres.exclude_chains && c.osm.is_chain {
                &mut retires.enseignes
            } else if criteres.require_phone && c.telephone.is_empty() {
                &mut retires.sans_telephone
            } else if criteres.only_no_site && !c.site.is_empty() && !est_reseau_social(&c.site) {
                &mut retires.ont_un_site
            } else {
                return true;
            };
            *motif += 1;
            false
        })
        .collect();
    gardes.sort_by(|a, b| a.distance.total_cmp(&b.distance).then_with(|| a.osm.osm_id.cmp(&b.osm.osm_id)));
    if criteres.max_results > 0 && gardes.len() > criteres.max_results {
        retires.au_dela_du_maximum = gardes.len() - criteres.max_results;
        gardes.truncate(criteres.max_results);
    }
    (gardes, retires)
}

fn joindre(remarques: [String; 2]) -> String {
    remarques.into_iter().filter(|r| !r.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Résumé montré avant de lancer la recherche.
#[derive(Debug, Clone, Serialize)]
pub struct Apercu {
    /// Nom complet du lieu.
    pub zone: String,
    pub zone_name: String,
    pub found: usize,
    pub kept: usize,
    pub removed: Retires,
    pub to_analyze: usize,
    pub without_site: usize,
    /// Parmi ceux sans site, ceux qui ont une page sur un réseau social.
    pub social_only: usize,
    /// Durée estimée de l'analyse. 0 : moins d'une minute.
    pub minutes: usize,
    pub source: Source,
    pub source_error: String,
    /// Date des données d'OpenStreetMap.
    pub source_date: String,
    /// À dire à l'utilisateur, sinon vide.
    pub remarque: String,
    /// Régions utilisées, avec leur âge.
    pub regions: Vec<RegionLocale>,
}

/// Compte ce qu'une recherche garderait. N'enregistre rien. `tout` : elle analysera aussi les sites déjà vus.
pub async fn apercu(cx: Contexte<'_>, tache: &Tache, criteres: &Criteres, tout: bool) -> Res<Apercu> {
    tache.phase("overpass");
    criteres.selection()?;
    tache.noter("Recherche des commerces dans OpenStreetMap…");
    let zone = tache.ou_annuler(zone(cx, criteres, None)).await??;
    let trouves = obtenir(cx, tache, criteres, &zone).await?;
    let found = trouves.commerces.len();
    let analyse = &cx.reglages.analyse;
    let centre = zone.forme.centre();
    let tous = cx.base.lire(|c| candidats(c, trouves.commerces, centre, analyse.reanalyse_apres_jours))?;
    let (gardes, removed) = trier(tous, criteres);
    let to_analyze = gardes.iter().filter(|c| c.a_analyser || (tout && !c.site.is_empty() && !c.osm.is_chain)).count();
    tache.noter(format!("{found} commerces trouvés, {} gardés avec vos critères.", gardes.len()));
    let sans_site = || gardes.iter().filter(|c| c.site.is_empty());
    Ok(Apercu {
        zone: zone.lieu.label.clone(),
        zone_name: zone.nom(),
        found,
        kept: gardes.len(),
        removed,
        to_analyze,
        without_site: sans_site().count(),
        social_only: sans_site().filter(|c| !c.osm.social.is_empty()).count(),
        minutes: (to_analyze as f64 * DUREE_ANALYSE_S / analyse.concurrence.max(1) as f64 / 60.0).round() as usize,
        source: trouves.source,
        source_error: trouves.erreur,
        source_date: trouves.date,
        remarque: joindre([zone.remarque, trouves.remarque]),
        regions: trouves.regions,
    })
}

/// Ce qu'une recherche a enregistré.
#[derive(Debug, Clone, Serialize)]
pub struct Resultat {
    /// Ligne d'historique, encore ouverte : à fermer avec [`clore`] après l'analyse des sites.
    pub historique: i64,
    pub zone_name: String,
    pub zone_cle: String,
    /// Commerces gardés et enregistrés.
    pub found: usize,
    pub total_zone: usize,
    pub new: usize,
    pub gone: usize,
    /// Fiches retrouvées sous un nouveau numéro OpenStreetMap.
    pub rattaches: usize,
    pub removed: Retires,
    pub source: Source,
    pub source_error: String,
    pub source_date: String,
    pub remarque: String,
    /// Commerces gardés, du plus proche au plus lointain.
    #[serde(skip)]
    pub gardes: Vec<String>,
    /// Les envoyer ensuite à Notion.
    #[serde(skip)]
    pub auto_notion: bool,
}

/// Cherche et enregistre les commerces d'une zone. L'analyse des sites vient ensuite, avec `gardes`.
///
/// Sans la région nécessaire, rend `Erreur::Accord` (code `region`) et ne garde aucune trace.
pub async fn rechercher(cx: Contexte<'_>, tache: &Tache, criteres: &Criteres) -> Res<Resultat> {
    criteres.selection()?;
    historiser(cx, tache, criteres, None).await
}

/// Relance une zone suivie avec ses derniers critères, sans jamais appeler Nominatim (OSM-4, B43).
pub async fn relancer(cx: Contexte<'_>, tache: &Tache, cle: &str) -> Res<Resultat> {
    let (criteres, lieu) = cx.base.lire(|c| zone_gardee(c, cle))?;
    let definition = criteres.definition();
    let lieu = match lieu {
        Some(lieu) => lieu,
        None => lieux::connus(cx.base, &cx.reglages.pays, &definition.texte)?
            .and_then(|l| l.into_iter().next())
            .ok_or_else(|| {
                Erreur::saisie(format!(
                    "La zone « {} » n'a pas encore été située. Relancez une fois sa recherche à la main.",
                    definition.nom()
                ))
            })?,
    };
    historiser(cx, tache, &criteres, Some(lieu)).await
}

/// Critères et lieu d'une zone déjà cherchée. Sans critères connus, toutes les catégories (D19).
fn zone_gardee(c: &Connection, cle: &str) -> Res<(Criteres, Option<Lieu>)> {
    let ligne: Option<(String, String, String)> = c
        .prepare_cached("SELECT nom, lieu, criteres FROM zones WHERE cle=?")?
        .query_row([cle_zone(cle)], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))
        .optional()?;
    let (nom, lieu, criteres) =
        ligne.ok_or_else(|| Erreur::Introuvable(format!("La zone « {cle} » n'a jamais été cherchée.")))?;
    let gardee: ZoneGardee = serde_json::from_str(&lieu).unwrap_or_default();
    let mut criteres: Criteres = serde_json::from_str(&criteres).unwrap_or_default();
    if cle_zone(&criteres.definition().nom()) != cle_zone(&nom) {
        // Le nom affiché porte le lieu et le rayon : il suffit à retrouver la même zone.
        (criteres.zone, criteres.scope, criteres.radius_m) = (nom, Etendue::Zone, None);
    }
    criteres.local_only = false;
    if criteres.selection().is_err() {
        criteres.groups = GROUPES.iter().map(|g| g.cle.to_string()).collect();
    }
    Ok((criteres, gardee.lieu))
}

async fn historiser(cx: Contexte<'_>, tache: &Tache, criteres: &Criteres, connu: Option<Lieu>) -> Res<Resultat> {
    let id = ouvrir(cx.base, criteres)?;
    let resultat = chercher_et_enregistrer(cx, tache, criteres, connu, id).await;
    if let Err(e) = &resultat {
        clore(cx.base, id, Err(e))?;
    }
    resultat
}

async fn chercher_et_enregistrer(
    cx: Contexte<'_>,
    tache: &Tache,
    criteres: &Criteres,
    connu: Option<Lieu>,
    historique: i64,
) -> Res<Resultat> {
    tache.phase("overpass");
    tache.noter("Recherche des commerces dans OpenStreetMap…");
    let zone = tache.ou_annuler(zone(cx, criteres, connu)).await??;
    let trouves = obtenir(cx, tache, criteres, &zone).await?;
    tache.continuer()?;
    if trouves.source == Source::Locale {
        tache.noter(format!("Utilisation des commerces déjà dans la base locale. {}", trouves.erreur).trim_end());
    }
    let resultat = cx.base.ecrire(|tx| enregistrer(tx, cx.reglages, criteres, &zone, trouves, historique))?;
    if !resultat.remarque.is_empty() {
        tache.noter(resultat.remarque.clone());
    }
    tache.noter(format!(
        "{} commerces dans la zone, {} gardés selon vos critères ({} nouveaux).",
        resultat.total_zone, resultat.found, resultat.new
    ));
    Ok(resultat)
}

fn enregistrer(
    tx: &Transaction<'_>,
    reglages: &Reglages,
    criteres: &Criteres,
    zone: &Zone,
    trouves: Trouves,
    historique: i64,
) -> Res<Resultat> {
    let selection = criteres.selection()?;
    let instant = temps::maintenant();
    let nom = zone.nom();
    let cle = commerces::zone(tx, &nom)?;
    let premier: Option<String> =
        tx.query_row("SELECT min(first_seen) FROM business_zones WHERE zone=?", [&cle], |l| l.get(0))?;
    let avant: String = tx.query_row("SELECT criteres FROM zones WHERE cle=?", [&cle], |l| l.get(0))?;
    let avant: Criteres = serde_json::from_str(&avant).unwrap_or_default();
    let meme_demande = avant.types == criteres.types && avant.groups == criteres.groups;

    let (mut rattaches, mut perdus) = (0, Perdus::default());
    if trouves.source != Source::Locale {
        rattaches = rattacher(tx, &selection, &zone.forme, &trouves)?;
        perdus = marquer_disparus(tx, &selection, &zone.forme, &cle, &trouves)?;
    }
    let Trouves { commerces: tous, apparus, source, erreur, date, remarque, .. } = trouves;
    let total_zone = tous.len();
    let jours = reglages.analyse.reanalyse_apres_jours;
    let (gardes, removed) = trier(candidats(tx, tous, zone.forme.centre(), jours)?, criteres);
    let mut new = 0;
    for c in &gardes {
        let id = &c.osm.osm_id;
        let deja_lie: bool =
            tx.prepare_cached("SELECT 1 FROM business_zones WHERE osm_id=? AND zone=?")?.exists([id, &cle])?;
        if source == Source::Locale {
            commerces::lier_zone(tx, id, &cle, &instant)?;
        } else if commerces::enregistrer(tx, &c.osm, &cle, &instant)? {
            new += 1;
        }
        // « Nouveau dans la zone » veut dire apparu dans OpenStreetMap, pas trouvé avec d'autres critères (P13).
        if let Some(debut) = premier.as_deref().filter(|_| !deja_lie) {
            let apparu = match source {
                Source::Region => apparus.get(id).is_some_and(|vu_le| temps::lire(vu_le) > temps::lire(debut)),
                Source::Serveur => meme_demande,
                Source::Locale => false,
            };
            if !apparu {
                tx.prepare_cached("UPDATE business_zones SET first_seen=? WHERE osm_id=? AND zone=?")?
                    .execute([debut, id, &cle])?;
            }
        }
    }
    // L'absence de site est relue à chaque recherche : elle ne coûte aucune requête (B111).
    tx.execute(
        "UPDATE businesses SET site_state=?, score=NULL, problems='[]', infos='[]'
         WHERE website='' AND (site_state IS NULL OR problems<>'[]')",
        [EtatSite::NonTrouve.texte()],
    )?;
    let gardee = ZoneGardee { definition: zone.definition.clone(), lieu: Some(zone.lieu.clone()) };
    tx.execute(
        "UPDATE zones SET lieu=?, criteres=?, cherchee_le=? WHERE cle=?",
        [&serde_json::to_string(&gardee)?, &serde_json::to_string(criteres)?, &instant, &cle],
    )?;
    tx.execute(
        "UPDATE searches SET zone=?, found=?, new=?, gone=? WHERE id=?",
        params![nom, compte(gardes.len()), compte(new), compte(perdus.marques), historique],
    )?;
    potentiel::recalculer(tx, None)?;
    Ok(Resultat {
        historique,
        zone_name: nom,
        zone_cle: cle,
        found: gardes.len(),
        total_zone,
        new,
        gone: perdus.marques,
        rattaches,
        removed,
        source,
        source_error: erreur,
        source_date: date,
        remarque: joindre([joindre([zone.remarque.clone(), remarque]), perdus.remarque]),
        auto_notion: criteres.auto_notion,
        gardes: gardes.into_iter().map(|c| c.osm.osm_id).collect(),
    })
}

fn compte(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// Numéros des commerces trouvés.
fn numeros(trouves: &Trouves) -> HashSet<&str> {
    trouves.commerces.iter().map(|c| c.osm_id.as_str()).collect()
}

/// Vrai si OpenStreetMap a encore ce commerce, quel que soit son type ou sa place (B34).
fn existe(tx: &Transaction<'_>, trouves: &Trouves, ids: &HashSet<&str>, osm_id: &str) -> Res<bool> {
    Ok(ids.contains(osm_id)
        || (trouves.source == Source::Region
            && tx.prepare_cached("SELECT 1 FROM catalogue WHERE osm_id=?")?.exists([osm_id])?))
}

/// Rend sa fiche à un commerce qui a changé de numéro : même nom, même famille, moins de 60 m (P13).
fn rattacher(tx: &Transaction<'_>, selection: &Selection, forme: &Forme, trouves: &Trouves) -> Res<usize> {
    let ids = numeros(trouves);
    let mut par_nom: HashMap<String, Vec<&DonneesOsm>> = HashMap::new();
    for c in &trouves.commerces {
        par_nom.entry(plier(&c.name)).or_default().push(c);
    }
    let mut nombre = 0;
    for ancien in connus(tx, forme)? {
        let Some(voisins) = par_nom.get_mut(&ancien.nom) else {
            continue;
        };
        // Un serveur ne parle que des types demandés : l'absence des autres ne veut rien dire.
        let hors_sujet = trouves.source == Source::Serveur && !ancien.attendu_du_serveur(selection);
        if hors_sujet || existe(tx, trouves, &ids, &ancien.osm_id)? {
            continue;
        }
        let distance = |c: &DonneesOsm| c.lat.zip(c.lon).map_or(f64::MAX, |p| distance_m(ancien.position, p));
        let proche = (0..voisins.len())
            .filter(|i| voisins[*i].category_group == ancien.groupe && distance(voisins[*i]) < DEPLACEMENT_M)
            .min_by(|a, b| distance(voisins[*a]).total_cmp(&distance(voisins[*b])));
        if let Some(i) = proche
            && renommer(tx, &ancien, &voisins[i].osm_id)?
        {
            voisins.swap_remove(i);
            nombre += 1;
        }
    }
    Ok(nombre)
}

/// Donne à une fiche son nouveau numéro. Une fiche déjà suivie sous ce numéro n'est jamais remplacée.
fn renommer(tx: &Transaction<'_>, ancien: &Connu, nouveau: &str) -> Res<bool> {
    let suivi: bool = tx
        .prepare_cached(
            "SELECT 1 FROM followups WHERE osm_id=?1 UNION ALL SELECT 1 FROM interactions WHERE osm_id=?1
             UNION ALL SELECT 1 FROM notion_links WHERE osm_id=?1 UNION ALL SELECT 1 FROM email_drafts WHERE osm_id=?1",
        )?
        .exists([nouveau])?;
    let vu_le: Option<String> = tx
        .prepare_cached("SELECT first_seen FROM businesses WHERE osm_id=?")?
        .query_row([nouveau], |l| l.get(0))
        .optional()?;
    // Deux fiches vues en même temps sont deux commerces du même nom.
    let voisins = vu_le.is_some_and(|vu| temps::lire(&vu) <= temps::lire(&ancien.last_seen));
    if suivi || voisins {
        return Ok(false);
    }
    tx.execute("DELETE FROM businesses WHERE osm_id=?", [nouveau])?;
    for table in ["businesses", "followups", "interactions", "notion_links", "email_drafts"] {
        tx.execute(&format!("UPDATE {table} SET osm_id=?1 WHERE osm_id=?2"), [nouveau, &ancien.osm_id])?;
    }
    tx.execute("UPDATE OR REPLACE business_zones SET osm_id=?1 WHERE osm_id=?2", [nouveau, &ancien.osm_id])?;
    // La fiche Notion porte l'ancien numéro : elle sera réécrite à la prochaine synchro.
    tx.execute("UPDATE notion_links SET hash='' WHERE osm_id=?", [nouveau])?;
    Ok(true)
}

#[derive(Default)]
struct Perdus {
    marques: usize,
    remarque: String,
}

/// Marque disparus les commerces que cette recherche aurait dû trouver.
///
/// Conditions : dans la zone, du type demandé (B34, B109), absents de données plus récentes que leur dernière
/// observation. Si plus de la moitié des commerces connus manquent, rien n'est marqué (P13, D26).
fn marquer_disparus(
    tx: &Transaction<'_>,
    selection: &Selection,
    forme: &Forme,
    cle: &str,
    trouves: &Trouves,
) -> Res<Perdus> {
    let ids = numeros(trouves);
    let mut requete = tx.prepare_cached("SELECT osm_id FROM business_zones WHERE zone=?")?;
    let lies: HashSet<String> = requete.query_map([cle], |l| l.get(0))?.collect::<Result<_, _>>()?;
    let (mut total, mut absents, mut a_marquer) = (0_usize, 0_usize, Vec::new());
    for k in connus(tx, forme)?.into_iter().filter(|k| !k.gone) {
        let demande = selection.accepte(&k.tags);
        let juge = match trouves.source {
            Source::Region => trouves.regions.iter().any(|r| {
                r.contour.contient(k.position.0, k.position.1) && temps::lire(&r.donnees_du) > temps::lire(&k.last_seen)
            }),
            // Un serveur ne dit rien des autres types ni des autres zones.
            Source::Serveur => k.attendu_du_serveur(selection) && lies.contains(&k.osm_id),
            Source::Locale => false,
        };
        if !juge {
            continue;
        }
        total += 1;
        if !existe(tx, trouves, &ids, &k.osm_id)? {
            absents += 1;
            if demande {
                a_marquer.push(k.osm_id);
            }
        }
    }
    if absents * 2 > total {
        let remarque = format!(
            "{absents} commerces connus sur {total} manquent dans ces données. Par prudence, aucun n'est marqué disparu."
        );
        return Ok(Perdus { marques: 0, remarque });
    }
    for id in &a_marquer {
        tx.prepare_cached("UPDATE businesses SET gone=1 WHERE osm_id=?")?.execute([id])?;
    }
    Ok(Perdus { marques: a_marquer.len(), remarque: String::new() })
}

fn ouvrir(base: &Base, criteres: &Criteres) -> Res<i64> {
    let etiquettes = criteres.selection()?.etiquettes();
    base.ecrire(|tx| {
        tx.execute(
            "INSERT INTO searches (zone, groups, criteres, started_at, status) VALUES (?,?,?,?,'en cours')",
            params![
                criteres.definition().nom(),
                serde_json::to_string(&etiquettes)?,
                serde_json::to_string(criteres)?,
                temps::maintenant()
            ],
        )?;
        Ok(tx.last_insert_rowid())
    })
}

/// Ferme une ligne d'historique, une fois les sites analysés. Les nombres déjà connus restent (B110).
/// Une recherche qui attend l'accord de l'utilisateur n'a pas commencé : sa ligne disparaît.
pub fn clore(base: &Base, historique: i64, resultat: Result<(), &Erreur>) -> Res<()> {
    let (statut, message) = match resultat {
        Ok(()) => ("terminée", String::new()),
        Err(Erreur::Annule) => ("annulée", String::new()),
        Err(Erreur::Accord { .. }) => {
            return base.ecrire(|tx| Ok(tx.execute("DELETE FROM searches WHERE id=?", [historique]).map(|_| ())?));
        }
        Err(e) => ("erreur", e.to_string()),
    };
    base.ecrire(|tx| {
        tx.execute(
            "UPDATE searches SET status=?, message=?, finished_at=? WHERE id=?",
            params![statut, message, temps::maintenant(), historique],
        )?;
        Ok(())
    })
}

/// Recherches ouvertes en ce moment.
pub(crate) fn ouvertes(base: &Base) -> Res<Vec<i64>> {
    base.lire(|c| {
        let mut requete = c.prepare("SELECT id FROM searches WHERE status='en cours'")?;
        Ok(requete.query_map([], |l| l.get(0))?.collect::<Result<_, _>>()?)
    })
}

/// La fermeture de l'app n'est pas une annulation : ces recherches seront proposées à la prochaine ouverture (D44).
pub(crate) fn a_reprendre(base: &Base, ids: &[i64]) -> Res<()> {
    base.ecrire(|tx| {
        for id in ids {
            tx.execute(
                "UPDATE searches SET status='en cours', finished_at=NULL WHERE id=? AND status='annulée'",
                [id],
            )?;
        }
        Ok(())
    })
}

/// Au démarrage : ferme les recherches que la dernière fermeture a coupées et rend leurs critères.
/// L'app propose de les reprendre, avec leurs options (D44).
pub fn interrompues(base: &Base) -> Res<Vec<Criteres>> {
    base.ecrire(|tx| {
        let mut requete = tx.prepare("SELECT criteres FROM searches WHERE status='en cours' ORDER BY id")?;
        let textes: Vec<String> = requete.query_map([], |l| l.get(0))?.collect::<Result<_, _>>()?;
        tx.execute(
            "UPDATE searches SET status='interrompue', finished_at=?, message='app fermée pendant la recherche'
             WHERE status='en cours'",
            [temps::maintenant()],
        )?;
        let criteres = textes.iter().filter_map(|t| serde_json::from_str::<Criteres>(t).ok());
        Ok(criteres.filter(|c| !c.zone.is_empty()).collect())
    })
}

/// Une zone déjà cherchée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ZoneCherchee {
    pub cle: String,
    pub nom: String,
    /// Commerces encore présents dans OpenStreetMap.
    pub commerces: i64,
    pub cherchee_le: Option<String>,
}

/// Zones déjà cherchées, dans l'ordre alphabétique.
pub fn zones(c: &Connection) -> Res<Vec<ZoneCherchee>> {
    let mut requete = c.prepare_cached(
        "SELECT z.cle, z.nom, count(b.osm_id), z.cherchee_le FROM zones z
         LEFT JOIN business_zones l ON l.zone=z.cle LEFT JOIN businesses b ON b.osm_id=l.osm_id AND b.gone=0
         GROUP BY z.cle",
    )?;
    let lignes = requete.query_map([], |l| {
        Ok(ZoneCherchee { cle: l.get(0)?, nom: l.get(1)?, commerces: l.get(2)?, cherchee_le: l.get(3)? })
    })?;
    let mut zones: Vec<ZoneCherchee> = lignes.collect::<Result<_, _>>()?;
    zones.sort_by_cached_key(|z| plier(&z.nom));
    Ok(zones)
}

/// Dernière zone cherchée qui a encore au moins un commerce (D40).
pub fn derniere_zone(c: &Connection) -> Res<Option<ZoneCherchee>> {
    let cherchees = zones(c)?.into_iter().filter(|z| z.commerces > 0 && z.cherchee_le.is_some());
    Ok(cherchees.max_by_key(|z| z.cherchee_le.as_deref().and_then(temps::lire)))
}

/// Régions de plus de 30 jours dont ces zones ont besoin, à rafraîchir avant la mise à jour hebdomadaire (OSM-10).
pub fn regions_a_rafraichir(c: &Connection, cles: &[String], rayon_quartier_m: u32) -> Res<Vec<RegionLocale>> {
    let locales = regions::liste(c)?;
    let mut vieilles: Vec<RegionLocale> = Vec::new();
    for cle in cles {
        let Ok((criteres, Some(lieu))) = zone_gardee(c, cle) else {
            continue;
        };
        let Ok(zone) = Zone::nouvelle(criteres.definition(), lieu, rayon_quartier_m) else {
            continue;
        };
        let utiles = regions::couverture(&locales, &zone.forme).0;
        vieilles.extend(utiles.into_iter().filter(|r| r.vieille));
    }
    vieilles.sort_by(|a, b| a.id.cmp(&b.id));
    vieilles.dedup_by(|a, b| a.id == b.id);
    Ok(vieilles)
}

#[cfg(test)]
mod tests;
