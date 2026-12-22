-- Première version de la base.

-- Commerces suivis par l'utilisateur.
CREATE TABLE businesses (
    osm_id TEXT PRIMARY KEY,                    -- node/123, way/123 ou relation/123
    name TEXT NOT NULL,
    category_group TEXT NOT NULL,
    category TEXT NOT NULL,
    osm_tag TEXT NOT NULL,
    address TEXT NOT NULL DEFAULT '',
    street TEXT NOT NULL DEFAULT '',            -- rue sans le numéro
    housenumber TEXT NOT NULL DEFAULT '',
    postcode TEXT NOT NULL DEFAULT '',
    city TEXT NOT NULL DEFAULT '',
    phone TEXT NOT NULL DEFAULT '',
    email TEXT NOT NULL DEFAULT '',
    phone_manuel TEXT NOT NULL DEFAULT '',      -- complété par l'utilisateur ou lu dans Notion : l'emporte sur OSM
    email_manuel TEXT NOT NULL DEFAULT '',
    website TEXT NOT NULL DEFAULT '',
    website_source TEXT NOT NULL DEFAULT 'osm', -- osm, app (trouvé par l'app) ou manuel
    social TEXT NOT NULL DEFAULT '',
    opening_hours TEXT NOT NULL DEFAULT '',
    lat REAL,
    lon REAL,
    is_chain INTEGER NOT NULL DEFAULT 0,
    brand TEXT NOT NULL DEFAULT '',
    tags TEXT NOT NULL DEFAULT '{}',            -- étiquettes OSM utiles, en JSON
    first_seen TEXT NOT NULL,
    last_seen TEXT NOT NULL,
    gone INTEGER NOT NULL DEFAULT 0,            -- 1 = n'apparaît plus dans OSM

    site_state TEXT,                            -- voir analyse::EtatSite ; nul = pas encore analysé
    score INTEGER,
    problems TEXT NOT NULL DEFAULT '[]',        -- [{code, phrase, court}]
    infos TEXT NOT NULL DEFAULT '[]',           -- phrases sans jugement
    final_url TEXT NOT NULL DEFAULT '',
    analyzed_at TEXT,
    analyzed_url TEXT NOT NULL DEFAULT '',
    load_seconds REAL,
    pagespeed TEXT,                             -- mesure de Google, en JSON (P12)

    site_possible TEXT NOT NULL DEFAULT '',     -- site proposé, pas encore confirmé (P1)
    site_possible_preuve TEXT NOT NULL DEFAULT '',
    sites_rejetes TEXT NOT NULL DEFAULT '[]',
    site_cherche_le TEXT,
    sans_site_verifie_le TEXT,                  -- « Pas de site, vérifié » (P2)

    priority INTEGER NOT NULL DEFAULT 0,
    priority_reason TEXT NOT NULL DEFAULT '',
    potential_auto TEXT NOT NULL DEFAULT 'Faible',
    potential_reason TEXT NOT NULL DEFAULT '',

    nom_plie TEXT NOT NULL DEFAULT '',          -- sans accents ni majuscules, pour trier
    recherche TEXT NOT NULL DEFAULT ''          -- nom, adresse et site sans accents, pour chercher
);
CREATE INDEX idx_business_tri ON businesses(gone, is_chain, priority DESC, nom_plie);
CREATE INDEX idx_business_position ON businesses(lat, lon);

-- Zones cherchées. La clé ignore la casse et les espaces.
CREATE TABLE zones (
    cle TEXT PRIMARY KEY,
    nom TEXT NOT NULL,
    lieu TEXT NOT NULL DEFAULT '{}',            -- lieu, étendue et rayon, en JSON
    criteres TEXT NOT NULL DEFAULT '{}',        -- derniers critères, en JSON
    cherchee_le TEXT
);
CREATE TABLE business_zones (
    osm_id TEXT NOT NULL,
    zone TEXT NOT NULL,
    first_seen TEXT NOT NULL,
    last_seen TEXT NOT NULL,
    PRIMARY KEY (osm_id, zone)
) WITHOUT ROWID;
CREATE INDEX idx_bz_zone ON business_zones(zone, osm_id);

-- Suivi commercial de l'utilisateur. Il survit au commerce.
CREATE TABLE followups (
    osm_id TEXT PRIMARY KEY,
    status TEXT NOT NULL DEFAULT 'a_contacter', -- voir suivi::Statut
    relance TEXT,                               -- jour du rappel, AAAA-MM-JJ
    note TEXT NOT NULL DEFAULT '',
    potential TEXT,                             -- choisi à la main ; nul = automatique
    contact_name TEXT NOT NULL DEFAULT '',
    rdv_at TEXT,
    assigned TEXT NOT NULL DEFAULT '',
    last_contact_at TEXT,
    email_sent_at TEXT,
    updated_at TEXT NOT NULL,
    dirty INTEGER NOT NULL DEFAULT 0            -- 1 = pas encore envoyé à Notion
) WITHOUT ROWID;
CREATE INDEX idx_followups_relance ON followups(relance);

-- Appels, visites et emails. Une ligne ne change plus, elle peut seulement être annulée.
CREATE TABLE interactions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    osm_id TEXT NOT NULL,
    at TEXT NOT NULL,
    canal TEXT NOT NULL,                        -- appel, visite ou email
    resultat TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    avant TEXT NOT NULL DEFAULT '',             -- suivi avant cette ligne, pour annuler
    annulee_le TEXT
);
CREATE INDEX idx_interactions_commerce ON interactions(osm_id, id);
CREATE INDEX idx_interactions_date ON interactions(at);

CREATE TABLE notion_links (
    osm_id TEXT PRIMARY KEY,
    page_id TEXT NOT NULL,
    hash TEXT NOT NULL DEFAULT '',
    synced_at TEXT,
    lu TEXT NOT NULL DEFAULT '{}'               -- dernières valeurs lues dans Notion, en JSON
) WITHOUT ROWID;

CREATE TABLE searches (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    zone TEXT NOT NULL,
    groups TEXT NOT NULL DEFAULT '[]',
    criteres TEXT NOT NULL DEFAULT '{}',
    started_at TEXT NOT NULL,
    finished_at TEXT,
    status TEXT NOT NULL,                       -- en cours, terminée, annulée, erreur, interrompue
    found INTEGER,                              -- nul = pas connu
    new INTEGER,
    gone INTEGER,
    message TEXT NOT NULL DEFAULT ''
);
CREATE TABLE geocode_cache (query TEXT PRIMARY KEY, result TEXT NOT NULL, cached_at TEXT NOT NULL);

-- Table sans usage, gardée pour ne pas changer une version déjà publiée du schéma.
CREATE TABLE coverage (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT, lat REAL, lon REAL, radius_m REAL,
    south REAL, north REAL, west REAL, east REAL,
    tags TEXT, seen_at TEXT
);

-- Régions dont le fichier OpenStreetMap a été lu, et tous leurs commerces.
CREATE TABLE regions (
    id TEXT PRIMARY KEY,
    nom TEXT NOT NULL,
    url TEXT NOT NULL,
    telechargee_le TEXT NOT NULL,
    donnees_du TEXT NOT NULL DEFAULT '',
    commerces INTEGER NOT NULL DEFAULT 0,
    contour TEXT NOT NULL DEFAULT '[]'          -- limites du fichier, en JSON
);
-- Deux régions voisines se recouvrent un peu : un commerce peut être dans les deux.
CREATE TABLE catalogue (
    osm_id TEXT NOT NULL,
    region TEXT NOT NULL,
    lat REAL NOT NULL,
    lon REAL NOT NULL,
    is_chain INTEGER NOT NULL DEFAULT 0,
    vu_le TEXT,                                 -- apparu lors d'une mise à jour ; nul = là depuis le premier fichier
    tags TEXT NOT NULL,
    PRIMARY KEY (region, osm_id)
) WITHOUT ROWID;
CREATE INDEX idx_catalogue_position ON catalogue(lat, lon);
CREATE INDEX idx_catalogue_commerce ON catalogue(osm_id);

CREATE TABLE email_drafts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    batch INTEGER NOT NULL,
    osm_id TEXT NOT NULL,
    to_email TEXT NOT NULL,
    subject TEXT NOT NULL,
    body TEXT NOT NULL,
    warnings TEXT NOT NULL DEFAULT '[]',        -- [{code, texte, bloquant}]
    origine TEXT NOT NULL DEFAULT 'modele',     -- claude ou modele
    status TEXT NOT NULL DEFAULT 'brouillon',   -- brouillon, retiré, en cours, envoyé, incertain
    created_at TEXT NOT NULL,
    sent_at TEXT, sent_from TEXT, sent_to TEXT, sent_text TEXT,
    test_mode INTEGER NOT NULL DEFAULT 0,
    message_id TEXT NOT NULL DEFAULT '',
    error TEXT NOT NULL DEFAULT ''
);
CREATE INDEX idx_drafts_status ON email_drafts(status, sent_at);
CREATE INDEX idx_drafts_commerce ON email_drafts(osm_id);

-- Envois du poste, un par message parti ou peut-être parti : sert au plafond du jour.
CREATE TABLE envois (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at TEXT NOT NULL,
    sent_from TEXT NOT NULL,
    test_mode INTEGER NOT NULL,
    draft_id INTEGER
);
CREATE INDEX idx_envois_date ON envois(at);

-- Adresses à ne plus contacter. Jamais effacées par une recherche, une synchro ou un import.
CREATE TABLE exclusions (
    email TEXT PRIMARY KEY,                     -- en minuscules
    raison TEXT NOT NULL DEFAULT '',
    ajoutee_le TEXT NOT NULL
) WITHOUT ROWID;

CREATE TABLE saved_filters (name TEXT PRIMARY KEY, params TEXT NOT NULL, saved_at TEXT NOT NULL);
CREATE TABLE meta (cle TEXT PRIMARY KEY, valeur TEXT NOT NULL) WITHOUT ROWID;
