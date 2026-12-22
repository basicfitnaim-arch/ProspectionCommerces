//! Ce que les emails demandent à Notion. Le module `notion` le fournit, l'envoi ne connaît que ce contrat.

use std::collections::HashMap;

use futures::future::BoxFuture;

use crate::suivi::Statut;

/// La fiche d'un commerce, relue à l'instant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fiche {
    pub statut: Statut,
    /// Colonne « Email envoyé le ».
    pub email_envoye_le: Option<String>,
}

/// Fiches relues, par commerce. Absent : aucune fiche, le suivi de l'app fait foi. Une erreur dit pourquoi
/// une fiche ne se lit pas : statut absent, d'un type inattendu ou inconnu (B27).
pub type Lues = HashMap<String, Result<Fiche, String>>;

/// Fiches Notion, quand Notion est configuré.
///
/// Une erreur veut dire que Notion ne répond pas ou refuse la connexion : inutile d'insister (B97).
pub trait Fiches: Send + Sync {
    /// Relit les fiches de ces commerces, cherchées par leur « ID OSM » (B10).
    fn relire<'a>(&'a self, osm_ids: &'a [String]) -> BoxFuture<'a, Result<Lues, String>>;

    /// Écrit la date d'envoi avant que l'email parte : un autre poste voit que le commerce est pris (B11).
    fn reserver<'a>(&'a self, osm_id: &'a str, date: &'a str) -> BoxFuture<'a, Result<(), String>>;

    /// Remet la date d'avant quand l'email n'est pas parti.
    fn liberer<'a>(&'a self, osm_id: &'a str, avant: Option<&'a str>) -> BoxFuture<'a, Result<(), String>>;

    /// Pourquoi aucun envoi réel n'est possible, par exemple un statut bloquant sans équivalent (OPT-5).
    fn blocage(&self) -> Option<String>;
}
