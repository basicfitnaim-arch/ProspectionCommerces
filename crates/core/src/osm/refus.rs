//! Refus d'un service (403 ou 429) : l'app attend le délai demandé avant de le rappeler (OSM-8).

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use reqwest::header::{HeaderMap, RETRY_AFTER};

/// Attente quand le service n'en demande pas.
const PAR_DEFAUT: Duration = Duration::from_secs(60);
const AU_PLUS: Duration = Duration::from_secs(24 * 3600);

static REFUS: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);

/// Délai demandé par `Retry-After`, en secondes ou sous forme de date.
pub fn delai_demande(entetes: &HeaderMap) -> Option<Duration> {
    let texte = entetes.get(RETRY_AFTER)?.to_str().ok()?.trim();
    if let Ok(secondes) = texte.parse::<u64>() {
        return Some(Duration::from_secs(secondes).min(AU_PLUS));
    }
    let date = chrono::DateTime::parse_from_rfc2822(texte).ok()?;
    (date.to_utc() - chrono::Utc::now()).to_std().ok().map(|d| d.min(AU_PLUS))
}

/// Note un refus et rend l'attente avant un nouvel essai.
pub fn noter(service: &str, entetes: &HeaderMap) -> Duration {
    let attente = delai_demande(entetes).unwrap_or(PAR_DEFAUT);
    REFUS.lock().unwrap_or_else(PoisonError::into_inner).insert(service.into(), Instant::now() + attente);
    attente
}

/// Attente qui reste avant de pouvoir rappeler ce service.
pub fn attente(service: &str) -> Option<Duration> {
    let refus = REFUS.lock().unwrap_or_else(PoisonError::into_inner);
    refus.get(service)?.checked_duration_since(Instant::now())
}

/// `dans 45 secondes`, `dans 3 minutes`.
pub fn en_phrase(attente: Duration) -> String {
    let secondes = attente.as_secs().max(1);
    let (nombre, mot) = match secondes {
        ..=90 => (secondes, "seconde"),
        91..=5400 => (secondes.div_ceil(60), "minute"),
        _ => (secondes.div_ceil(3600), "heure"),
    };
    format!("dans {}", crate::texte::pluriel(usize::try_from(nombre).unwrap_or(usize::MAX), mot))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn osm8_le_delai_demande_est_respecte() {
        let entete = |v: &str| HeaderMap::from_iter([(RETRY_AFTER, v.parse().unwrap())]);
        assert_eq!(delai_demande(&entete("120")), Some(Duration::from_secs(120)));
        let date = (chrono::Utc::now() + chrono::Duration::seconds(100)).to_rfc2822();
        assert!(delai_demande(&entete(&date)).is_some_and(|d| (95..=100).contains(&d.as_secs())));
        assert_eq!(delai_demande(&entete("plus tard")), None);
        assert_eq!(noter("http://essai.test", &entete("120")), Duration::from_secs(120));
        assert!(attente("http://essai.test").is_some_and(|d| d.as_secs() > 110));
        assert_eq!(attente("http://autre.test"), None);
        for (s, texte) in
            [(1, "dans 1 seconde"), (90, "dans 90 secondes"), (120, "dans 2 minutes"), (7200, "dans 2 heures")]
        {
            assert_eq!(en_phrase(Duration::from_secs(s)), texte);
        }
    }
}
