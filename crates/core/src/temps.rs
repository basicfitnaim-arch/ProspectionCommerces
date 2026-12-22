//! Dates et heures. Tout est gardé en temps universel, tout est affiché et compté en heure locale.

use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, SecondsFormat, TimeZone, Utc, Weekday};

/// Maintenant, au format de la base : `2026-07-01T08:00:00+00:00`.
pub fn maintenant() -> String {
    ecrire(Utc::now())
}

pub fn ecrire(instant: DateTime<Utc>) -> String {
    instant.to_rfc3339_opts(SecondsFormat::Secs, false)
}

/// Lit un instant. Accepte une date seule (minuit, heure du poste) et une heure sans fuseau (temps universel).
pub fn lire(texte: &str) -> Option<DateTime<Utc>> {
    let texte = texte.trim();
    if let Ok(instant) = DateTime::parse_from_rfc3339(texte) {
        return Some(instant.with_timezone(&Utc));
    }
    for format in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%dT%H:%M"] {
        if let Ok(naif) = NaiveDateTime::parse_from_str(texte, format) {
            return Some(Utc.from_utc_datetime(&naif));
        }
    }
    let jour = NaiveDate::parse_from_str(texte, "%Y-%m-%d").ok()?;
    Local.from_local_datetime(&jour.and_hms_opt(0, 0, 0)?).earliest().map(|d| d.with_timezone(&Utc))
}

/// Le jour d'un instant, à l'heure du poste.
pub fn jour_local(texte: &str) -> Option<NaiveDate> {
    if let Ok(jour) = NaiveDate::parse_from_str(texte.trim(), "%Y-%m-%d") {
        return Some(jour);
    }
    lire(texte).map(|d| d.with_timezone(&Local).date_naive())
}

pub fn aujourdhui() -> NaiveDate {
    Local::now().date_naive()
}

/// Début du jour local, en temps universel : borne pour compter « aujourd'hui ».
pub fn debut_du_jour(jour: NaiveDate) -> String {
    let minuit = jour.and_hms_opt(0, 0, 0).unwrap_or_default();
    let instant = Local
        .from_local_datetime(&minuit)
        .earliest()
        .map_or_else(|| Utc.from_utc_datetime(&minuit), |d| d.with_timezone(&Utc));
    ecrire(instant)
}

/// Nombre de jours écoulés depuis un instant. `None` si la date est illisible.
pub fn jours_depuis(texte: &str) -> Option<f64> {
    lire(texte).map(|d| (Utc::now() - d).num_seconds() as f64 / 86_400.0)
}

/// Ajoute des jours ouvrés, samedi et dimanche exclus.
pub fn plus_jours_ouvres(depart: NaiveDate, nombre: u32) -> NaiveDate {
    let mut jour = depart;
    let mut reste = nombre;
    while reste > 0 {
        jour += Duration::days(1);
        if !matches!(jour.weekday(), Weekday::Sat | Weekday::Sun) {
            reste -= 1;
        }
    }
    jour
}

/// `21/12/2026`.
pub fn en_francais(jour: NaiveDate) -> String {
    jour.format("%d/%m/%Y").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn d41_les_dates_se_comparent_comme_des_instants() {
        let a = lire("2026-12-21T10:00:00+01:00").unwrap();
        let b = lire("2026-12-21T09:00:00+00:00").unwrap();
        assert_eq!(a, b);
        assert_eq!(ecrire(a), "2026-12-21T09:00:00+00:00");
        assert_eq!(jour_local("2026-12-21"), NaiveDate::from_ymd_opt(2026, 12, 21));
        assert!(lire("pas une date").is_none());
    }

    #[test]
    fn jours_ouvres_sautent_le_week_end() {
        let vendredi = NaiveDate::from_ymd_opt(2026, 12, 18).unwrap();
        assert_eq!(plus_jours_ouvres(vendredi, 2), NaiveDate::from_ymd_opt(2026, 12, 22).unwrap());
    }
}
