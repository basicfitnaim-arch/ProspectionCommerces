//! Mise à jour hebdomadaire : quand la lancer (P11). Elle tourne dans l'app ouverte, sans tâche Windows.

use chrono::{DateTime, Datelike, Duration, Local, NaiveDateTime, NaiveTime};

use crate::reglages::Hebdo;
use crate::temps;

const JOURS: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];

/// Jour et heure au hasard, en journée : toutes les installations n'appellent pas les serveurs ensemble (OSM-6).
pub fn tirer_au_hasard(h: &mut Hebdo) {
    h.jour = rand::random_range(0..7);
    h.heure = rand::random_range(8..20);
    h.minute = rand::random_range(0..60);
}

/// Dernier créneau passé, en heure locale.
fn dernier_creneau(h: &Hebdo, maintenant: NaiveDateTime) -> Option<NaiveDateTime> {
    let heure = NaiveTime::from_hms_opt(h.heure.into(), h.minute.into(), 0)?;
    let recul = (maintenant.weekday().num_days_from_monday() + 7 - u32::from(h.jour)) % 7;
    let creneau = (maintenant.date() - Duration::days(recul.into())).and_time(heure);
    Some(if creneau > maintenant { creneau - Duration::days(7) } else { creneau })
}

/// Vrai si un créneau est passé sans mise à jour depuis.
pub fn est_due(h: &Hebdo, maintenant: DateTime<Local>) -> bool {
    if !h.actif || h.zones.is_empty() {
        return false;
    }
    let Some(creneau) = dernier_creneau(h, maintenant.naive_local()) else {
        return false;
    };
    // `dernier_passage` est rempli à l'activation : le premier passage attend le premier créneau.
    temps::lire(&h.dernier_passage).is_none_or(|p| p.with_timezone(&Local).naive_local() < creneau)
}

/// État affiché dans les Réglages.
pub fn etat(h: &Hebdo, maintenant: DateTime<Local>) -> String {
    if !h.actif {
        return "désactivée".into();
    }
    if h.zones.is_empty() {
        return "aucune zone suivie".into();
    }
    let jour = JOURS[usize::from(h.jour.min(6))];
    let creneau = format!("chaque {jour} à {} h {:02}, quand l'app est ouverte", h.heure, h.minute);
    if est_due(h, maintenant) { format!("{creneau} ; en attente") } else { creneau }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn le(jour: u32, heure: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, jour, heure, 0, 0).unwrap()
    }

    fn mercredi_10h(dernier: DateTime<Local>) -> Hebdo {
        Hebdo {
            actif: true,
            jour: 2,
            heure: 10,
            minute: 0,
            zones: vec!["Lyon".into()],
            dernier_passage: temps::ecrire(dernier.to_utc()),
        }
    }

    #[test]
    fn b56_p11_au_creneau_ou_a_l_ouverture_suivante() {
        // 23 décembre 2026 : un mercredi.
        let h = mercredi_10h(le(17, 12));
        assert!(!est_due(&h, le(23, 9)));
        assert!(est_due(&h, le(23, 10)));
        assert!(est_due(&h, le(26, 8)), "app ouverte le samedi");
        assert!(!est_due(&mercredi_10h(le(23, 11)), le(26, 8)), "déjà fait");
        assert!(!est_due(&Hebdo { actif: false, ..h.clone() }, le(26, 8)));
        assert!(!est_due(&Hebdo { zones: vec![], ..h.clone() }, le(26, 8)));
        assert!(etat(&h, le(22, 8)).starts_with("chaque mercredi à 10 h 00"));
    }

    #[test]
    fn osm6_desactivee_au_depart_puis_au_hasard() {
        assert!(!Hebdo::default().actif);
        let tirages: std::collections::HashSet<(u8, u8, u8)> = (0..10)
            .map(|_| {
                let mut h = Hebdo::default();
                tirer_au_hasard(&mut h);
                assert!(h.jour < 7 && (8..20).contains(&h.heure) && h.minute < 60);
                (h.jour, h.heure, h.minute)
            })
            .collect();
        assert!(tirages.len() > 5);
    }
}
