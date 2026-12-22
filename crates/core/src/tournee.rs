//! Tournée : les commerces à visiter, rangés par rue (P10).

use std::collections::BTreeMap;

use rusqlite::Connection;
use serde::Serialize;

use crate::base::filtres::{Filtres, Ligne, Sens, Tri, page};
use crate::texte::{plier, pluriel};
use crate::{Res, adresse};

pub const MAXIMUM: usize = 400;
const SANS_RUE: &str = "Adresse non renseignée";

#[derive(Debug, Serialize)]
pub struct Rue {
    pub rue: String,
    pub commerces: Vec<Ligne>,
}

#[derive(Debug, Serialize)]
pub struct Tournee {
    pub titre: String,
    pub total: usize,
    /// Commerces laissés de côté, au-delà de 400.
    pub restants: usize,
    pub rues: Vec<Rue>,
}

/// Un commerce et son numéro dans la rue.
type Rangee = (u32, Ligne);

/// Premier nombre du numéro, pour suivre la rue : 9 avant 12 bis.
fn rang(numero: &str) -> u32 {
    numero.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(u32::MAX)
}

/// `tous` : aussi les commerces qui ont un téléphone.
pub fn preparer(c: &Connection, filtres: &Filtres, tous: bool) -> Res<Tournee> {
    let filtres =
        Filtres { nophone: !tous || filtres.nophone, sort: Tri::Potential, dir: Sens::Desc, ..filtres.clone() };
    let resultat = page(c, &filtres, 0, MAXIMUM)?;
    let affiches = resultat.rows.len();
    let mut rues: BTreeMap<(bool, String), (String, Vec<Rangee>)> = BTreeMap::new();
    for ligne in resultat.rows {
        let texte = ligne.address.split(',').next().unwrap_or("");
        let (numero, rue) = adresse::numero_et_rue(texte);
        let rue = if rue.is_empty() { SANS_RUE.to_string() } else { rue };
        let cle = (rue == SANS_RUE, plier(&rue));
        rues.entry(cle).or_insert_with(|| (rue, Vec::new())).1.push((rang(&numero), ligne));
    }
    let rues = rues
        .into_values()
        .map(|(rue, mut lignes)| {
            lignes.sort_by_key(|(rang, _)| *rang);
            Rue { rue, commerces: lignes.into_iter().map(|(_, l)| l).collect() }
        })
        .collect();
    let precision = if filtres.nophone { ", sans téléphone" } else { "" };
    Ok(Tournee {
        titre: format!("Tournée : {}{precision}", pluriel(affiches, "commerce")),
        total: resultat.total,
        restants: resultat.total - affiches,
        rues,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::Base;
    use crate::base::commerces::DonneesOsm;
    use crate::base::commerces::tests::{ajouter, donnees};

    #[test]
    fn b76_d73_d74_par_rue_et_par_numero() {
        let (_d, base) = Base::d_essai();
        for (id, nom, adresse, telephone) in [
            ("node/1", "A", "12 Rue du 11 Novembre, 42000 Saint-Étienne", ""),
            ("node/2", "B", "9 bis Rue du 11 Novembre, 42000 Saint-Étienne", ""),
            ("node/3", "C", "", ""),
            ("node/4", "D", "1 Avenue Foch, 42000 Saint-Étienne", "04 77 00 00 00"),
        ] {
            let d = DonneesOsm { address: adresse.into(), phone: telephone.into(), ..donnees(id, nom) };
            ajouter(&base, &d, "Saint-Étienne");
        }
        let t = base.lire(|c| preparer(c, &Filtres::default(), false)).unwrap();
        assert_eq!((t.titre.as_str(), t.restants), ("Tournée : 3 commerces, sans téléphone", 0));
        assert_eq!(t.rues.iter().map(|r| r.rue.as_str()).collect::<Vec<_>>(), ["Rue du 11 Novembre", SANS_RUE]);
        assert_eq!(t.rues[0].commerces.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["B", "A"]);
        let tous = base.lire(|c| preparer(c, &Filtres::default(), true)).unwrap();
        assert_eq!((tous.titre.as_str(), tous.rues.len()), ("Tournée : 4 commerces", 3));
    }

    #[test]
    fn p10_quatre_cents_au_plus_et_le_reste_est_dit() {
        let (_d, base) = Base::d_essai();
        for i in 0..MAXIMUM + 3 {
            ajouter(&base, &donnees(&format!("node/{i}"), &format!("Commerce {i}")), "Lyon");
        }
        let t = base.lire(|c| preparer(c, &Filtres::default(), true)).unwrap();
        assert_eq!((t.total, t.restants), (MAXIMUM + 3, 3));
    }
}
