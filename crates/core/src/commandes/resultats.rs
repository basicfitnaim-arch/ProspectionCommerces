//! Liste, carte, fiche, export et tournée.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::{Rien, UnCommerce};
use crate::app::App;
use crate::base::commerces::{self as table, Commerce};
use crate::base::filtres::{self, Filtres, NON_ANALYSE, Page, Point};
use crate::fiche::{self, Constat, Fiche};
use crate::potentiel::{Potentiel, SituationSite, situation};
use crate::suivi::{self, Interaction};
use crate::tournee::{self as feuille, Tournee};
use crate::{Erreur, Res, export, temps};

#[derive(Deserialize)]
pub(super) struct Liste {
    #[serde(default)]
    filtres: Filtres,
    #[serde(default)]
    debut: usize,
    /// 0 : tout.
    #[serde(default)]
    limite: usize,
}

pub(super) async fn commerces(app: &Arc<App>, a: Liste) -> Res<Page> {
    app.base.lire(|c| filtres::page(c, &a.filtres, a.debut, a.limite))
}

pub(super) async fn points(app: &Arc<App>, a: Liste) -> Res<Vec<Point>> {
    app.base.lire(|c| filtres::points(c, &a.filtres))
}

/// Valeurs proposées dans les filtres, avec leur nombre.
#[derive(Serialize)]
pub(super) struct Facettes {
    categories: Vec<(String, i64)>,
    zones: Vec<(String, i64)>,
    statuses: Vec<(String, i64)>,
    states: Vec<(String, i64)>,
    potentials: Vec<(String, i64)>,
    assigned: Vec<(String, i64)>,
}

pub(super) async fn facettes(app: &Arc<App>, _: Rien) -> Res<Facettes> {
    app.base.lire(|c| {
        let compter = |expression, condition| -> Res<Vec<(String, i64)>> {
            Ok(table::compter_par(c, expression, condition)?.into_iter().collect())
        };
        let mut states = compter("b.site_state", "b.gone=0")?;
        for (etat, _) in &mut states {
            if etat.is_empty() {
                *etat = NON_ANALYSE.into();
            }
        }
        let mut categories = compter("b.category", "b.gone=0")?;
        categories.sort_by_cached_key(|(nom, _)| crate::texte::plier(nom));
        let mut requete = c.prepare_cached(
            "SELECT z.nom, count(*) FROM zones z JOIN business_zones l ON l.zone=z.cle
             JOIN businesses b ON b.osm_id=l.osm_id AND b.gone=0 GROUP BY z.cle ORDER BY z.cherchee_le DESC, z.nom",
        )?;
        let zones = requete.query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?.collect::<Result<_, _>>()?;
        Ok(Facettes {
            categories,
            zones,
            statuses: compter("COALESCE(f.status,'a_contacter')", "b.gone=0")?,
            states,
            potentials: compter("COALESCE(f.potential, b.potential_auto)", "b.gone=0")?,
            assigned: compter("f.assigned", "f.assigned<>''")?,
        })
    })
}

/// Tout ce que montre la fiche d'un commerce.
#[derive(Serialize)]
pub(super) struct Detail {
    #[serde(flatten)]
    commerce: Commerce,
    potential: Potentiel,
    osm_url: String,
    zones: Vec<String>,
    situation: SituationSite,
    /// Jour de la vérification « Pas de site », en français.
    verifie_le: Option<String>,
    fiche: Fiche,
    /// Vrai si un constat peut être imprimé.
    constat_possible: bool,
    historique: Vec<Interaction>,
    /// Son adresse email est dans la liste d'exclusion.
    exclu: bool,
    /// Ce que l'app n'a pas pu faire, à dire à l'utilisateur. Vide sinon.
    avis: String,
}

impl Detail {
    pub(super) fn avec_avis(self, avis: &str) -> Self {
        Self { avis: avis.into(), ..self }
    }
}

/// Lit la fiche complète. Toutes les commandes qui changent un commerce la rendent.
pub(super) fn detail(app: &App, osm_id: &str) -> Res<Detail> {
    let r = app.reglages.lire();
    app.base.lire(|c| {
        let mut commerce = table::exiger(c, osm_id)?;
        let vue = situation(&commerce);
        if vue == SituationSite::VerifieSansSite {
            // « À vérifier » contredirait la réponse de l'utilisateur. La phrase revient quand elle expire.
            for p in commerce.problems.iter_mut().filter(|p| p.code == "aucun_site") {
                p.phrase = "Vous avez vérifié : pas de site trouvé.".into();
            }
        }
        let verifie = commerce.sans_site_verifie_le.as_deref().and_then(temps::jour_local).map(temps::en_francais);
        Ok(Detail {
            potential: commerce.potentiel(),
            osm_url: commerce.osm_url(),
            zones: table::zones_de(c, osm_id)?,
            situation: vue,
            verifie_le: verifie,
            fiche: fiche::fiche(&commerce, &r),
            constat_possible: fiche::constat(&commerce, &r).is_ok(),
            historique: suivi::historique(c, osm_id)?,
            exclu: suivi::est_exclue(c, &commerce.email)?,
            avis: String::new(),
            commerce,
        })
    })
}

pub(super) async fn commerce(app: &Arc<App>, a: UnCommerce) -> Res<Detail> {
    detail(app, &a.osm_id)
}

#[derive(Serialize)]
pub(super) struct Fichier {
    nom: String,
    contenu: String,
}

pub(super) async fn export_csv(app: &Arc<App>, a: Liste) -> Res<Fichier> {
    let libelles = app.reglages.lire().statuts;
    let contenu = app.base.lire(|c| export::csv(c, &a.filtres, &libelles))?;
    Ok(Fichier { nom: format!("prospection-{}.csv", temps::aujourdhui()), contenu })
}

#[derive(Deserialize)]
pub(super) struct DemandeTournee {
    #[serde(default)]
    filtres: Filtres,
    #[serde(default)]
    tous: bool,
}

pub(super) async fn tournee(app: &Arc<App>, a: DemandeTournee) -> Res<Tournee> {
    app.base.lire(|c| feuille::preparer(c, &a.filtres, a.tous))
}

pub(super) async fn constat(app: &Arc<App>, a: UnCommerce) -> Res<Constat> {
    let r = app.reglages.lire();
    fiche::constat(&app.base.lire(|c| table::exiger(c, &a.osm_id))?, &r)
}

#[derive(Serialize)]
pub(super) struct JeuDeFiltres {
    name: String,
    params: Filtres,
    saved_at: String,
}

pub(super) async fn filtres_enregistres(app: &Arc<App>, _: Rien) -> Res<Vec<JeuDeFiltres>> {
    app.base.lire(|c| {
        let mut requete = c.prepare_cached("SELECT name, params, saved_at FROM saved_filters ORDER BY name")?;
        let lignes = requete.query_map([], |l| {
            let params: String = l.get(1)?;
            Ok(JeuDeFiltres { name: l.get(0)?, params: filtres::relire(&params), saved_at: l.get(2)? })
        })?;
        Ok(lignes.collect::<Result<_, _>>()?)
    })
}

#[derive(Deserialize)]
pub(super) struct NouveauJeu {
    nom: String,
    filtres: Filtres,
}

pub(super) async fn enregistrer_filtres(app: &Arc<App>, a: NouveauJeu) -> Res<Vec<JeuDeFiltres>> {
    let nom = a.nom.trim();
    if nom.is_empty() || nom.chars().count() > 80 {
        return Err(Erreur::saisie("Donnez un nom au jeu de filtres, 80 caractères au plus."));
    }
    let texte = serde_json::to_string(&a.filtres)?;
    app.base.ecrire(|tx| {
        tx.execute(
            "INSERT OR REPLACE INTO saved_filters (name, params, saved_at) VALUES (?,?,?)",
            [nom, &texte, &temps::maintenant()],
        )?;
        Ok(())
    })?;
    filtres_enregistres(app, Rien {}).await
}

#[derive(Deserialize)]
pub(super) struct UnNom {
    nom: String,
}

pub(super) async fn supprimer_filtres(app: &Arc<App>, a: UnNom) -> Res<Vec<JeuDeFiltres>> {
    app.base.ecrire(|tx| {
        tx.execute("DELETE FROM saved_filters WHERE name=?", [&a.nom])?;
        Ok(())
    })?;
    filtres_enregistres(app, Rien {}).await
}

#[cfg(test)]
mod tests {
    use crate::app::{Adresses, App};
    use crate::base::commerces::tests::{ajouter, donnees};
    use crate::commandes::executer;
    use serde_json::{Value, json};

    #[tokio::test]
    async fn liste_fiche_et_filtres_enregistres() {
        let (_d, app) = App::d_essai(&[], Adresses::default());
        ajouter(&app.base, &donnees("node/1", "Le Fournil"), "Lyon");
        let page = executer(&app, "commerces", json!({"filtres": {"zones": ["Lyon"]}})).await.unwrap();
        assert_eq!((&page["total"], &page["rows"][0]["name"]), (&json!(1), &json!("Le Fournil")));
        let fiche = executer(&app, "commerce", json!({"osm_id": "node/1"})).await.unwrap();
        assert_eq!((&fiche["situation"], &fiche["zones"]), (&json!("a_verifier"), &json!(["Lyon"])));
        assert_eq!(fiche["constat_possible"], false);
        // B171 : un nom avec deux espaces se relit tel quel.
        let jeu = json!({"nom": "Mes  filtres", "filtres": {"q": "pain", "states": ["Cassé"]}});
        let jeux = executer(&app, "enregistrer_filtres", jeu).await.unwrap();
        assert_eq!((&jeux[0]["name"], &jeux[0]["params"]["states"]), (&json!("Mes  filtres"), &json!(["Cassé"])));
        assert_eq!(executer(&app, "supprimer_filtres", json!({"nom": "Mes  filtres"})).await.unwrap(), json!([]));
        // Un jeu repris de l'ancienne app avant cette correction : ses listes sont en texte.
        let ancien = r#"{"states":"Cassé|Faible","zones":"Lyon","sort":"inconnu","smin":"40"}"#;
        app.base.ecrire(|tx| Ok(tx.execute("INSERT INTO saved_filters VALUES ('Vieux',?,'x')", [ancien])?)).unwrap();
        let jeux = executer(&app, "filtres_enregistres", Value::Null).await.unwrap();
        let p = &jeux[0]["params"];
        assert_eq!((&p["states"], &p["zones"]), (&json!(["Cassé", "Faible"]), &json!(["Lyon"])));
        assert_eq!((&p["smin"], &p["sort"]), (&json!(40), &json!("potential")));
        assert_eq!(executer(&app, "facettes", Value::Null).await.unwrap()["zones"], json!([["Lyon", 1]]));
    }
}
