//! Fabrique de petits fichiers `.osm.pbf`, pour les tests et les mesures. Aucune donnée réelle n'est nécessaire.

use std::collections::HashMap;
use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;

type Etiquettes<'a> = &'a [(&'a str, &'a str)];

/// Numéro, latitude et longitude en dix millionièmes de degré, étiquettes par rang de texte.
type Noeud = (i64, i64, i64, Vec<(u64, u64)>);

/// Objets d'un bloc de fichier.
#[derive(Default)]
struct Bloc {
    textes: Vec<Vec<u8>>,
    rangs: HashMap<Vec<u8>, u64>,
    noeuds: Vec<Noeud>,
    chemins: Vec<Vec<u8>>,
    relations: Vec<Vec<u8>>,
}

/// Écrit un fichier bloc par bloc : nœuds, puis chemins, puis relations, comme Geofabrik.
pub struct Fabrique<W: Write> {
    sortie: W,
    bloc: Bloc,
    nombre: usize,
}

fn varint(sortie: &mut Vec<u8>, mut n: u64) {
    while n >= 0x80 {
        sortie.push((n as u8 & 0x7f) | 0x80);
        n >>= 7;
    }
    sortie.push(n as u8);
}

fn zigzag(n: i64) -> u64 {
    ((n << 1) ^ (n >> 63)) as u64
}

fn entier(sortie: &mut Vec<u8>, champ: u64, n: u64) {
    varint(sortie, champ << 3);
    varint(sortie, n);
}

fn octets(sortie: &mut Vec<u8>, champ: u64, contenu: &[u8]) {
    varint(sortie, champ << 3 | 2);
    varint(sortie, contenu.len() as u64);
    sortie.extend_from_slice(contenu);
}

fn liste(sortie: &mut Vec<u8>, champ: u64, valeurs: impl IntoIterator<Item = u64>) {
    let mut contenu = Vec::new();
    valeurs.into_iter().for_each(|v| varint(&mut contenu, v));
    if !contenu.is_empty() {
        octets(sortie, champ, &contenu);
    }
}

fn ecarts(valeurs: impl IntoIterator<Item = i64>) -> impl Iterator<Item = u64> {
    let mut avant = 0;
    valeurs.into_iter().map(move |v| {
        let ecart = zigzag(v - avant);
        avant = v;
        ecart
    })
}

impl Bloc {
    fn texte(&mut self, texte: &str) -> u64 {
        if self.textes.is_empty() {
            self.textes.push(Vec::new()); // le rang 0 est réservé
        }
        if let Some(rang) = self.rangs.get(texte.as_bytes()) {
            return *rang;
        }
        let rang = self.textes.len() as u64;
        self.textes.push(texte.as_bytes().to_vec());
        self.rangs.insert(texte.as_bytes().to_vec(), rang);
        rang
    }

    fn etiquettes(&mut self, tags: Etiquettes<'_>) -> Vec<(u64, u64)> {
        tags.iter().map(|(c, v)| (self.texte(c), self.texte(v))).collect()
    }

    fn objet(&mut self, id: i64, tags: Etiquettes<'_>) -> Vec<u8> {
        let tags = self.etiquettes(tags);
        let mut objet = Vec::new();
        entier(&mut objet, 1, id as u64);
        liste(&mut objet, 2, tags.iter().map(|t| t.0));
        liste(&mut objet, 3, tags.iter().map(|t| t.1));
        objet
    }

    fn encoder(&mut self) -> Vec<u8> {
        self.texte("");
        let mut textes = Vec::new();
        self.textes.iter().for_each(|t| octets(&mut textes, 1, t));
        let mut bloc = Vec::new();
        octets(&mut bloc, 1, &textes);
        if !self.noeuds.is_empty() {
            let mut dense = Vec::new();
            liste(&mut dense, 1, ecarts(self.noeuds.iter().map(|n| n.0)));
            liste(&mut dense, 8, ecarts(self.noeuds.iter().map(|n| n.1)));
            liste(&mut dense, 9, ecarts(self.noeuds.iter().map(|n| n.2)));
            if self.noeuds.iter().any(|n| !n.3.is_empty()) {
                let paires = |n: &Noeud| n.3.iter().flat_map(|(c, v)| [*c, *v]).chain([0]).collect::<Vec<_>>();
                liste(&mut dense, 10, self.noeuds.iter().flat_map(paires));
            }
            let mut groupe = Vec::new();
            octets(&mut groupe, 2, &dense);
            octets(&mut bloc, 2, &groupe);
        }
        for (champ, objets) in [(3, &self.chemins), (4, &self.relations)] {
            if !objets.is_empty() {
                let mut groupe = Vec::new();
                objets.iter().for_each(|o| octets(&mut groupe, champ, o));
                octets(&mut bloc, 2, &groupe);
            }
        }
        bloc
    }
}

impl<W: Write> Fabrique<W> {
    /// `date` : date des données, en secondes depuis 1970.
    pub fn nouvelle(sortie: W, date: i64) -> std::io::Result<Self> {
        let mut entete = Vec::new();
        octets(&mut entete, 4, b"OsmSchema-V0.6");
        octets(&mut entete, 4, b"DenseNodes");
        entier(&mut entete, 32, date as u64);
        let mut fabrique = Self { sortie, bloc: Bloc::default(), nombre: 0 };
        fabrique.blob("OSMHeader", &entete)?;
        Ok(fabrique)
    }

    fn blob(&mut self, sorte: &str, contenu: &[u8]) -> std::io::Result<()> {
        let mut presse = ZlibEncoder::new(Vec::new(), Compression::fast());
        presse.write_all(contenu)?;
        let mut blob = Vec::new();
        entier(&mut blob, 2, contenu.len() as u64);
        octets(&mut blob, 3, &presse.finish()?);
        let mut entete = Vec::new();
        octets(&mut entete, 1, sorte.as_bytes());
        entier(&mut entete, 3, blob.len() as u64);
        self.sortie.write_all(&(entete.len() as u32).to_be_bytes())?;
        self.sortie.write_all(&entete)?;
        self.sortie.write_all(&blob)
    }

    /// Ferme le bloc en cours. À appeler entre deux sortes d'objets.
    pub fn couper(&mut self) -> std::io::Result<()> {
        if self.nombre > 0 {
            let contenu = std::mem::take(&mut self.bloc).encoder();
            self.nombre = 0;
            self.blob("OSMData", &contenu)?;
        }
        Ok(())
    }

    fn compter(&mut self) -> std::io::Result<()> {
        self.nombre += 1;
        if self.nombre >= 8000 { self.couper() } else { Ok(()) }
    }

    pub fn noeud(&mut self, id: i64, lat: f64, lon: f64, tags: Etiquettes<'_>) -> std::io::Result<()> {
        let tags = self.bloc.etiquettes(tags);
        let unites = |degres: f64| (degres * 1e7).round() as i64;
        self.bloc.noeuds.push((id, unites(lat), unites(lon), tags));
        self.compter()
    }

    pub fn chemin(&mut self, id: i64, noeuds: &[i64], tags: Etiquettes<'_>) -> std::io::Result<()> {
        let mut objet = self.bloc.objet(id, tags);
        liste(&mut objet, 8, ecarts(noeuds.iter().copied()));
        self.bloc.chemins.push(objet);
        self.compter()
    }

    /// Relation dont les membres sont des chemins.
    pub fn relation(&mut self, id: i64, chemins: &[i64], tags: Etiquettes<'_>) -> std::io::Result<()> {
        let mut objet = self.bloc.objet(id, tags);
        let role = self.bloc.texte("outer");
        liste(&mut objet, 8, chemins.iter().map(|_| role));
        liste(&mut objet, 9, ecarts(chemins.iter().copied()));
        liste(&mut objet, 10, chemins.iter().map(|_| 1));
        self.bloc.relations.push(objet);
        self.compter()
    }

    pub fn finir(mut self) -> std::io::Result<W> {
        self.couper()?;
        self.sortie.flush()?;
        Ok(self.sortie)
    }
}

/// Un commerce posé sur un nœud : numéro, latitude, longitude, étiquettes.
pub type Commerce<'a> = (i64, f64, f64, Etiquettes<'a>);

/// Petit fichier : des commerces sur des nœuds.
pub fn fichier(date: i64, commerces: &[Commerce<'_>]) -> Vec<u8> {
    let ecrire = || -> std::io::Result<Vec<u8>> {
        let mut f = Fabrique::nouvelle(Vec::new(), date)?;
        for (id, lat, lon, tags) in commerces {
            f.noeud(*id, *lat, *lon, tags)?;
        }
        f.finir()
    };
    ecrire().expect("écriture en mémoire")
}

/// Index comme celui de Geofabrik, avec une seule région rectangulaire (sud, nord, ouest, est).
pub fn index(id: &str, nom: &str, [sud, nord, ouest, est]: [f64; 4]) -> serde_json::Value {
    let anneau = [[ouest, sud], [est, sud], [est, nord], [ouest, nord], [ouest, sud]];
    serde_json::json!({"type": "FeatureCollection", "features": [{
        "type": "Feature",
        "properties": {"id": id, "name": nom,
            "urls": {"pbf": format!("https://download.geofabrik.de/europe/{id}-latest.osm.pbf")}},
        "geometry": {"type": "MultiPolygon", "coordinates": [[anneau]]}
    }]})
}
