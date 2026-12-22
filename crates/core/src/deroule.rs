//! Enchaînement des travaux longs : régions, recherche, sites inconnus, analyse, Notion.

use std::sync::Arc;

use serde_json::{Value, json};

use crate::app::App;
use crate::base::commerces;
use crate::base::filtres::Filtres;
use crate::osm::regions;
use crate::recherche::{self, Contexte, Criteres, Resultat};
use crate::reglages::Reglages;
use crate::taches::{Genre, Tache};
use crate::texte::pluriel;
use crate::{Erreur, Res, analyse, notion, temps, trouver_site};

/// Une recherche demandée par l'utilisateur, ou une zone suivie à relancer.
#[derive(Clone, Copy)]
pub enum Depart<'a> {
    Demande(&'a Criteres),
    ZoneSuivie(&'a str),
}

pub fn contexte<'a>(app: &'a App, reglages: &'a Reglages) -> Contexte<'a> {
    Contexte {
        base: &app.base,
        chemins: &app.chemins,
        reseau: &app.reseau,
        reglages,
        secrets: &app.secrets,
        memoire: &app.memoire,
    }
}

/// Télécharge les régions qui manquent pour cette recherche. À n'appeler qu'avec l'accord de l'utilisateur.
pub async fn telecharger_regions(app: &App, tache: &Tache, criteres: &Criteres) -> Res<()> {
    let r = app.reglages.lire();
    let voulues = tache.ou_annuler(recherche::regions_necessaires(contexte(app, &r), criteres)).await??;
    for region in voulues {
        regions::telecharger(&app.base, &app.chemins, &app.reseau, &r, tache, &region.id).await?;
    }
    Ok(())
}

/// Cherche les commerces, puis leurs sites, puis analyse ceux-ci. `tout` : analyser aussi les sites déjà vus.
pub async fn rechercher(app: &App, tache: &Tache, depart: Depart<'_>, tout: bool) -> Res<Resultat> {
    let r = app.reglages.lire();
    let cx = contexte(app, &r);
    let resultat = match depart {
        Depart::Demande(criteres) => recherche::rechercher(cx, tache, criteres).await?,
        Depart::ZoneSuivie(zone) => recherche::relancer(cx, tache, zone).await?,
    };
    if let Value::Object(champs) = serde_json::to_value(&resultat)? {
        for (cle, valeur) in champs {
            tache.resultat(&cle, valeur);
        }
    }
    let fin = match analyser(app, &r, tache, &resultat.gardes, tout).await {
        // Sans internet, les commerces trouvés restent (OSM-5). Leurs sites attendent la reprise de l'analyse.
        Err(Erreur::Service(message)) => {
            tache.noter(&message);
            tache.resultat("analyse_error", message);
            Ok(())
        }
        fin => fin,
    };
    recherche::clore(&app.base, resultat.historique, fin.as_ref().copied())?;
    fin?;
    Ok(resultat)
}

/// Cherche le site de ces commerces quand il est inconnu, puis analyse ce qui doit l'être.
pub async fn analyser(app: &App, r: &Reglages, tache: &Tache, ids: &[String], tout: bool) -> Res<()> {
    let sites = trouver_site::lot(&app.base, &app.reseau, r, tache, ids).await?;
    if !sites.adoptes.is_empty() || sites.possibles > 0 {
        let (trouves, possibles) = (pluriel(sites.adoptes.len(), "site"), pluriel(sites.possibles, "site possible"));
        tache.noter(format!("{trouves} en plus, {possibles} à confirmer."));
    }
    tache.resultat("sites_trouves", sites.adoptes.len());
    tache.resultat("sites_possibles", sites.possibles);
    let a_voir = app.base.lire(|c| {
        let mut voulus = Vec::new();
        for id in ids {
            let Some(b) = commerces::lire(c, id)? else { continue };
            let demande = tout && !b.website.is_empty() && !b.is_chain;
            if demande || analyse::est_a_analyser(&b, r.analyse.reanalyse_apres_jours) {
                voulus.push(b.osm_id);
            }
        }
        Ok(voulus)
    })?;
    let bilan = analyse::lot(&app.base, &app.reseau, r, tache, &a_voir).await?;
    tache.resultat("analysed", bilan.analyses);
    tache.resultat("par_etat", &bilan.par_etat);
    Ok(())
}

/// Envoie ces commerces à Notion après une recherche. Un échec se lit dans le résultat, sans annuler la recherche.
pub async fn envoyer_a_notion(app: &App, tache: &Tache, ids: Vec<String>) -> Res<()> {
    let filtres = Filtres { ids: Some(ids), ..Default::default() };
    let options = notion::Options { filtres, recreer: false };
    let essai = async {
        notion::synchroniser(&app.base, &app.reglages, &notion::client(app)?, tache, &options).await.map(|_| ())
    };
    match essai.await {
        Err(Erreur::Annule) => Err(Erreur::Annule),
        Err(e) => {
            app.journal.erreur(&format!("Notion après la recherche : {e}"));
            tache.noter(format!("Notion n'a pas été mis à jour. {e}"));
            tache.resultat("notion_error", e.to_string());
            Ok(())
        }
        Ok(()) => Ok(()),
    }
}

/// Lance la mise à jour des zones suivies.
pub fn lancer_hebdomadaire(app: &Arc<App>) -> Res<u64> {
    let app_ = app.clone();
    app.taches.lancer(Genre::Weekly, |t| async move {
        let fin = hebdomadaire(&app_, &t).await;
        // Arrêtée à la main, elle attend le prochain créneau. Coupée par la fermeture de l'app, elle repart ensuite.
        if fin.is_ok() || (matches!(fin, Err(Erreur::Annule)) && !app_.se_ferme()) {
            app_.reglages.modifier(|r| {
                r.hebdo.dernier_passage = temps::maintenant();
                Ok(())
            })?;
        }
        fin
    })
}

/// Rafraîchit les régions de plus de 30 jours, puis chaque zone avec ses derniers critères. Une zone en échec
/// n'arrête pas les autres. Nominatim n'est jamais appelé (OSM-4).
async fn hebdomadaire(app: &App, tache: &Tache) -> Res<()> {
    let r = app.reglages.lire();
    let zones = &r.hebdo.zones;
    let mut echecs: Vec<String> = Vec::new();
    let mut noter = |quoi: &str, e: Erreur| match e {
        Erreur::Annule => Err(Erreur::Annule),
        e => {
            app.journal.erreur(&format!("Mise à jour hebdomadaire, {quoi} : {e}"));
            tache.noter(format!("{quoi} : {e}"));
            echecs.push(format!("{quoi} : {e}"));
            Ok(())
        }
    };
    for region in app.base.lire(|c| recherche::regions_a_rafraichir(c, zones, r.analyse.rayon_quartier_m))? {
        let essai = regions::telecharger(&app.base, &app.chemins, &app.reseau, &r, tache, &region.id).await;
        if let Err(e) = essai {
            noter(&region.nom, e)?;
        }
    }
    let (mut faites, mut a_envoyer, mut nouveaux) = (0, Vec::new(), 0);
    for zone in zones {
        tache.noter(format!("Zone suivie : {zone}"));
        match rechercher(app, tache, Depart::ZoneSuivie(zone), false).await {
            Ok(resultat) => {
                faites += 1;
                nouveaux += resultat.new;
                if resultat.auto_notion {
                    a_envoyer.extend(resultat.gardes);
                }
            }
            Err(e) => noter(zone, e)?,
        }
    }
    if faites == 0 {
        return Err(Erreur::Service(echecs.join(" ")));
    }
    if !a_envoyer.is_empty() {
        envoyer_a_notion(app, tache, a_envoyer).await?;
    }
    tache.resultat("errors", &echecs);
    tache.resultat("zones", json!(zones));
    if !echecs.is_empty() {
        app.avertir(format!("La mise à jour hebdomadaire est incomplète. {}", echecs.join(" ")));
    }
    let bilan = format!("{} à jour, {}.", pluriel(faites, "zone"), pluriel(nouveaux, "nouveau commerce"));
    app.journal.info(&format!("Mise à jour hebdomadaire : {bilan}"));
    tache.noter(bilan);
    Ok(())
}
