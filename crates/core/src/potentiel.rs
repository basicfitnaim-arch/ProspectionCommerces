//! Potentiel : la seule notion montrée pour choisir qui contacter (P5).

use rusqlite::Transaction;
use serde::{Deserialize, Serialize};

use crate::analyse::EtatSite;
use crate::base::commerces::{self, Commerce};
use crate::suivi::Statut;
use crate::{Res, priorite, temps};

/// Une vérification « pas de site » vaut 180 jours (P2).
pub const DUREE_VERIFICATION: f64 = 180.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Potentiel {
    Aucun,
    Faible,
    Moyen,
    Fort,
}

impl Potentiel {
    pub const TOUS: [Self; 4] = [Self::Fort, Self::Moyen, Self::Faible, Self::Aucun];

    pub fn texte(self) -> &'static str {
        match self {
            Self::Aucun => "Aucun",
            Self::Faible => "Faible",
            Self::Moyen => "Moyen",
            Self::Fort => "Fort",
        }
    }

    pub fn lire(texte: &str) -> Option<Self> {
        Self::TOUS.into_iter().find(|p| p.texte() == texte)
    }
}

/// Où en est la question « ce commerce a-t-il un site ? » (P2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SituationSite {
    /// Un site est connu.
    Trouve,
    /// L'app propose un site, l'utilisateur n'a pas répondu.
    Possible,
    /// L'utilisateur a vérifié lui-même, il y a moins de 180 jours.
    VerifieSansSite,
    AVerifier,
}

pub fn situation(c: &Commerce) -> SituationSite {
    if !c.website.is_empty() {
        SituationSite::Trouve
    } else if !c.site_possible.is_empty() {
        SituationSite::Possible
    } else if c.sans_site_verifie_le.as_deref().and_then(temps::jours_depuis).is_some_and(|j| j < DUREE_VERIFICATION) {
        SituationSite::VerifieSansSite
    } else {
        SituationSite::AVerifier
    }
}

/// Potentiel calculé et sa raison. Le choix fait à la main n'entre pas ici : il l'emporte à l'affichage.
pub fn calculer(c: &Commerce) -> (Potentiel, String) {
    use Potentiel::{Aucun, Faible, Fort, Moyen};
    let rendre = |p: Potentiel, raison: String| (p, raison);
    match c.status {
        Statut::Client => return rendre(Aucun, "Déjà client".into()),
        Statut::PasInteresse => return rendre(Aucun, "Pas intéressé".into()),
        Statut::NePasContacter => return rendre(Aucun, "Ne pas contacter".into()),
        _ => {}
    }
    if c.gone {
        return rendre(Aucun, "N'apparaît plus dans OpenStreetMap".into());
    }
    if c.is_chain {
        return rendre(Faible, "Enseigne nationale : le site est géré par le siège".into());
    }
    let joindre = match (c.phone.is_empty(), c.email.is_empty()) {
        (false, _) => Some("joignable par téléphone"),
        (true, false) => Some("joignable par email"),
        (true, true) => None,
    };
    match c.site_state {
        Some(EtatSite::Correct) => rendre(Faible, "Son site est correct".into()),
        Some(EtatSite::NonVerifiable) => rendre(Faible, "Son site est à regarder à la main".into()),
        Some(etat @ (EtatSite::Casse | EtatSite::Faible)) => {
            let constat = if etat == EtatSite::Casse { "Site cassé" } else { "Site faible" };
            match joindre {
                Some(moyen) => rendre(Fort, format!("{constat}, {moyen}")),
                None => rendre(Moyen, format!("{constat}, mais ni téléphone ni email : passer le voir")),
            }
        }
        None if !c.website.is_empty() => rendre(Faible, "Site pas encore analysé".into()),
        // Avec une adresse, « non trouvé » veut dire qu'elle mène à un réseau social (B142).
        Some(EtatSite::NonTrouve) | None => {
            let social = !c.social.is_empty() || !c.website.is_empty();
            let (constat, sur) = match situation(c) {
                SituationSite::Possible => ("Un site possible est à confirmer", false),
                SituationSite::VerifieSansSite => ("Pas de site, vérifié", true),
                _ if social => ("Seulement une page sur un réseau social", true),
                _ => ("Site à chercher", false),
            };
            match joindre {
                Some(moyen) if sur && !c.phone.is_empty() => rendre(Fort, format!("{constat}, {moyen}")),
                Some(moyen) => rendre(Moyen, format!("{constat}, {moyen}")),
                None if social => rendre(Moyen, format!("{constat}, ni téléphone ni email")),
                None => rendre(Faible, format!("{constat}, ni téléphone ni email : à voir en tournée")),
            }
        }
    }
}

/// Recalcule la priorité et le potentiel de tous les commerces, ou d'un seul.
pub fn recalculer(tx: &Transaction<'_>, seulement: Option<&str>) -> Res<()> {
    let liste = match seulement {
        Some(id) => commerces::lire(tx, id)?.into_iter().collect(),
        None => commerces::tous(tx)?,
    };
    let mut maj = tx.prepare_cached(
        "UPDATE businesses SET priority=?1, priority_reason=?2, potential_auto=?3, potential_reason=?4
         WHERE osm_id=?5 AND (priority<>?1 OR priority_reason<>?2 OR potential_auto<>?3 OR potential_reason<>?4)",
    )?;
    for c in &liste {
        let (priorite, raison) = priorite::calculer(c);
        let (potentiel, pourquoi) = calculer(c);
        maj.execute((priorite, raison, potentiel.texte(), pourquoi, &c.osm_id))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commerce(changer: impl FnOnce(&mut Commerce)) -> Commerce {
        let mut c = Commerce { osm_id: "node/1".into(), name: "Essai".into(), ..Default::default() };
        changer(&mut c);
        c
    }

    #[test]
    fn p5_table_du_potentiel() {
        use Potentiel::{Aucun, Faible, Fort, Moyen};
        type Cas = (&'static str, Potentiel, fn(&mut Commerce));
        let cas: [Cas; 17] = [
            ("client", Aucun, |c| c.status = Statut::Client),
            ("disparu", Aucun, |c| c.gone = true),
            ("enseigne", Faible, |c| (c.is_chain, c.site_state) = (true, Some(EtatSite::Casse))),
            ("correct", Faible, |c| (c.site_state, c.phone) = (Some(EtatSite::Correct), "01".into())),
            ("pas analysé", Faible, |c| (c.website, c.phone) = ("http://a.test".into(), "01".into())),
            ("non vérifiable", Faible, |c| (c.site_state, c.phone) = (Some(EtatSite::NonVerifiable), "01".into())),
            ("cassé et téléphone", Fort, |c| (c.site_state, c.phone) = (Some(EtatSite::Casse), "01".into())),
            ("faible et email", Fort, |c| (c.site_state, c.email) = (Some(EtatSite::Faible), "a@b.test".into())),
            ("cassé sans contact", Moyen, |c| c.site_state = Some(EtatSite::Casse)),
            ("à vérifier et téléphone", Moyen, |c| c.phone = "01".into()),
            ("à vérifier et email", Moyen, |c| c.email = "a@b.test".into()),
            ("vérifié et téléphone", Fort, |c| {
                (c.phone, c.sans_site_verifie_le) = ("01".into(), Some(temps::maintenant()))
            }),
            ("vérifié et email", Moyen, |c| {
                (c.email, c.sans_site_verifie_le) = ("a@b.test".into(), Some(temps::maintenant()));
            }),
            ("vérification périmée", Moyen, |c| {
                (c.phone, c.sans_site_verifie_le) = ("01".into(), Some("2020-01-01T00:00:00+00:00".into()));
            }),
            ("réseau social et téléphone", Fort, |c| {
                (c.phone, c.social) = ("01".into(), "https://facebook.com/a".into())
            }),
            ("réseau social seul", Moyen, |c| c.social = "https://facebook.com/a".into()),
            ("rien", Faible, |_| {}),
        ];
        for (nom, attendu, changer) in cas {
            let (obtenu, raison) = calculer(&commerce(changer));
            assert_eq!(obtenu, attendu, "{nom}");
            assert!(!raison.is_empty());
        }
    }

    #[test]
    fn p1_un_site_possible_n_est_pas_une_absence_de_site() {
        let c = commerce(|c| {
            (c.phone, c.site_possible) = ("01".into(), "https://essai.test".into());
            c.social = "https://facebook.com/a".into();
        });
        assert_eq!(situation(&c), SituationSite::Possible);
        let (potentiel, raison) = calculer(&c);
        assert_eq!(potentiel, Potentiel::Moyen);
        assert!(raison.contains("à confirmer"));
    }
}
