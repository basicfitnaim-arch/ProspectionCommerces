//! Distances et contours.

use serde::{Deserialize, Serialize};
use serde_json::Value;

const RAYON_TERRE_M: f64 = 6_371_000.0;

/// Distance en mètres entre deux points, à vol d'oiseau.
pub fn distance_m(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (lat1, lat2) = (a.0.to_radians(), b.0.to_radians());
    let (dlat, dlon) = (lat2 - lat1, (b.1 - a.1).to_radians());
    let h = (dlat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (dlon / 2.0).sin().powi(2);
    2.0 * RAYON_TERRE_M * h.sqrt().min(1.0).asin()
}

/// Rectangle, pour lire vite les commerces proches avant le contrôle exact.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cadre {
    pub sud: f64,
    pub nord: f64,
    pub ouest: f64,
    pub est: f64,
}

impl Cadre {
    pub const VIDE: Self = Self { sud: f64::MAX, nord: f64::MIN, ouest: f64::MAX, est: f64::MIN };

    pub fn etendre(&mut self, lat: f64, lon: f64) {
        self.sud = self.sud.min(lat);
        self.nord = self.nord.max(lat);
        self.ouest = self.ouest.min(lon);
        self.est = self.est.max(lon);
    }

    pub fn contient(&self, lat: f64, lon: f64) -> bool {
        (self.sud..=self.nord).contains(&lat) && (self.ouest..=self.est).contains(&lon)
    }

    pub fn centre(&self) -> Option<(f64, f64)> {
        (self.sud <= self.nord).then(|| (f64::midpoint(self.sud, self.nord), f64::midpoint(self.ouest, self.est)))
    }

    /// Rectangle qui contient un cercle.
    pub fn autour(lat: f64, lon: f64, rayon_m: f64) -> Self {
        let dlat = (rayon_m / RAYON_TERRE_M).to_degrees() * 1.001;
        let dlon = dlat / lat.to_radians().cos().max(0.01);
        Self { sud: lat - dlat, nord: lat + dlat, ouest: lon - dlon, est: lon + dlon }
    }

    fn surface(&self) -> f64 {
        (self.nord - self.sud) * (self.est - self.ouest)
    }
}

/// Contour d'un lieu : des polygones, chacun avec ses trous, en points `[longitude, latitude]` comme dans GeoJSON.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Contour(Vec<Vec<Vec<[f64; 2]>>>);

impl Contour {
    /// Lit une géométrie GeoJSON. Un point ou une ligne n'a pas de contour.
    pub fn lire(geometrie: &Value) -> Self {
        let coordonnees = geometrie["coordinates"].clone();
        let lu = match geometrie["type"].as_str() {
            Some("Polygon") => serde_json::from_value(coordonnees).map(|p| vec![p]),
            Some("MultiPolygon") => serde_json::from_value(coordonnees),
            _ => return Self::default(),
        };
        let mut polygones: Vec<Vec<Vec<[f64; 2]>>> = lu.unwrap_or_default();
        polygones.retain(|p| p.first().is_some_and(|anneau| anneau.len() >= 4));
        Self(polygones)
    }

    pub fn est_vide(&self) -> bool {
        self.0.is_empty()
    }

    /// Vrai si le point est à l'intérieur : dans un polygone et hors de ses trous.
    pub fn contient(&self, lat: f64, lon: f64) -> bool {
        self.0.iter().any(|polygone| {
            let mut dedans = false;
            for anneau in polygone {
                let mut precedent = anneau.last();
                for point in anneau {
                    if let Some(p) = precedent {
                        let traverse = (point[1] > lat) != (p[1] > lat);
                        if traverse && lon < (p[0] - point[0]) * (lat - point[1]) / (p[1] - point[1]) + point[0] {
                            dedans = !dedans;
                        }
                    }
                    precedent = Some(point);
                }
            }
            dedans
        })
    }

    pub fn cadre(&self) -> Cadre {
        let mut cadre = Cadre::VIDE;
        for [lon, lat] in self.0.iter().flatten().flatten() {
            cadre.etendre(*lat, *lon);
        }
        cadre
    }

    /// Au plus `n` sommets environ, répartis sur tout le contour, en `(latitude, longitude)`.
    pub fn echantillon(&self, n: usize) -> Vec<(f64, f64)> {
        let sommets: Vec<&[f64; 2]> = self.0.iter().filter_map(|p| p.first()).flatten().collect();
        let pas = sommets.len().div_ceil(n.max(1)).max(1);
        sommets.into_iter().step_by(pas).map(|[lon, lat]| (*lat, *lon)).collect()
    }

    /// Ordre de grandeur de l'étendue, pour comparer deux régions.
    pub fn etendue(&self) -> f64 {
        self.0
            .iter()
            .filter_map(|p| p.first())
            .map(|anneau| {
                let mut cadre = Cadre::VIDE;
                anneau.iter().for_each(|[lon, lat]| cadre.etendre(*lat, *lon));
                cadre.surface()
            })
            .sum()
    }
}

/// La zone cherchée, telle qu'elle est comparée à la position des commerces.
#[derive(Debug, Clone, PartialEq)]
pub enum Forme {
    Cercle { lat: f64, lon: f64, rayon_m: u32 },
    Contour { centre: (f64, f64), contour: Contour },
}

impl Forme {
    pub fn centre(&self) -> (f64, f64) {
        match self {
            Self::Cercle { lat, lon, .. } => (*lat, *lon),
            Self::Contour { centre, .. } => *centre,
        }
    }

    pub fn cadre(&self) -> Cadre {
        match self {
            Self::Cercle { lat, lon, rayon_m } => Cadre::autour(*lat, *lon, f64::from(*rayon_m)),
            Self::Contour { contour, .. } => contour.cadre(),
        }
    }

    pub fn contient(&self, lat: f64, lon: f64) -> bool {
        match self {
            Self::Cercle { lat: a, lon: b, rayon_m } => distance_m((*a, *b), (lat, lon)) <= f64::from(*rayon_m),
            Self::Contour { contour, .. } => contour.contient(lat, lon),
        }
    }

    /// Points qui disent dans quelles régions tombe la zone : son centre d'abord, puis son tour.
    /// Le tour est resserré d'un dixième : une commune qui touche une frontière n'est pas dans deux régions.
    pub fn reperes(&self) -> Vec<(f64, f64)> {
        let centre = self.centre();
        let mut points = vec![centre];
        match self {
            Self::Contour { contour, .. } => points.extend(contour.echantillon(200)),
            Self::Cercle { lat, lon, .. } => {
                let c = self.cadre();
                let (dlat, dlon) = (c.nord - lat, c.est - lon);
                points.extend((0..16).map(|i| {
                    let angle = f64::from(i) * std::f64::consts::TAU / 16.0;
                    (lat + dlat * angle.sin(), lon + dlon * angle.cos())
                }));
            }
        }
        for (lat, lon) in points.iter_mut().skip(1) {
            *lat += (centre.0 - *lat) * 0.1;
            *lon += (centre.1 - *lon) * 0.1;
        }
        points
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn carre_troue() -> Contour {
        Contour::lire(&json!({"type": "Polygon", "coordinates": [
            [[4.0, 45.0], [5.0, 45.0], [5.0, 46.0], [4.0, 46.0], [4.0, 45.0]],
            [[4.4, 45.4], [4.6, 45.4], [4.6, 45.6], [4.4, 45.6], [4.4, 45.4]]]}))
    }

    #[test]
    fn contour_et_trou() {
        let c = carre_troue();
        for (lat, lon, attendu) in [(45.1, 4.1, true), (45.5, 4.5, false), (45.5, 4.7, true), (46.1, 4.5, false)] {
            assert_eq!(c.contient(lat, lon), attendu, "{lat} {lon}");
        }
        assert_eq!(c.cadre(), Cadre { sud: 45.0, nord: 46.0, ouest: 4.0, est: 5.0 });
        for sans in [json!({"type": "Point", "coordinates": [4.0, 45.0]}), Value::Null, json!({"type": "Polygon"})] {
            assert!(Contour::lire(&sans).est_vide());
        }
    }

    #[test]
    fn distances_et_cercle() {
        // Lyon Part-Dieu, Saint-Étienne Châteaucreux : 50 km environ à vol d'oiseau.
        let d = distance_m((45.7605, 4.8596), (45.4434, 4.3997));
        assert!((49_000.0..51_500.0).contains(&d), "{d}");
        let cercle = Forme::Cercle { lat: 45.44, lon: 4.387, rayon_m: 500 };
        assert!(cercle.contient(45.4444, 4.387) && !cercle.contient(45.4446, 4.387));
        let cadre = cercle.cadre();
        assert!(cercle.reperes().iter().all(|(lat, lon)| cadre.contient(*lat, *lon)));
        assert!(cadre.contient(45.44, 4.387 + 0.0063));
    }
}
