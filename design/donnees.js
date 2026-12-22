/* ==========================================================================
   Prospection : données d'exemple des maquettes (toutes inventées)
   Téléphones : plages 01 99 00 et 06 39 98, réservées par l'Arcep à la fiction.
   Adresses e-mail : domaine réservé example.com pour l'utilisateur.
   ========================================================================== */
(function () {
  "use strict";

  /* Générateur pseudo-aléatoire déterministe : mêmes données à chaque ouverture */
  function prng(seed) { return function () { seed |= 0; seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; }
  const CENTRE = [45.4397, 4.3872]; /* Saint-Étienne, place Jean-Jaurès */

  const ETATS = { nt: "Site non trouvé", casse: "Cassé", faible: "Faible", ok: "Correct" };
  const ETAT_CLASSE = { nt: "state-none", casse: "state-broken", faible: "state-weak", ok: "state-ok" };
  const ETAT_COULEUR = { nt: "var(--state-none)", casse: "var(--state-broken)", faible: "var(--state-weak)", ok: "var(--state-ok)" };
  const POTENTIELS = { 3: "Fort", 2: "Moyen", 1: "Faible" };
  const STATUTS = ["À contacter", "Contacté", "À relancer", "Intéressé", "Client", "Pas intéressé", "Ne pas contacter"];

  const commerces = [
    { id: 1, n: "Boulangerie Ferrand", c: "Boulangerie", cat: "Boutiques", a: "14 rue Michelet", t: "01 99 00 41 27", e: "casse", s: 34, p: 3, st: "À contacter", w: "boulangerie-ferrand.fr", mail: "contact@boulangerie-ferrand.fr", pb: ["Pas adapté au mobile", "Pas de HTTPS", "Copyright de 2019", "Site lent : 6,4 s pour s’afficher"] },
    { id: 2, n: "Salon Atelier Nova", c: "Coiffeur", cat: "Beauté", a: "3 place Jean-Jaurès", t: "06 39 98 12 84", e: "nt", s: null, p: 3, st: "À contacter" },
    { id: 3, n: "Garage Delorme Auto", c: "Garagiste", cat: "Artisans", a: "118 rue Bergson", t: "01 99 00 55 02", e: "casse", s: 21, p: 3, st: "À relancer", w: "garage-delorme42.fr", mail: "garage.delorme@orange.example", pb: ["La page affiche une erreur 500", "Nom de domaine expire dans 12 jours"] },
    { id: 4, n: "Trattoria Gemma", c: "Restaurant", cat: "Restaurants", a: "8 place Fourneyron", t: "01 99 00 61 73", e: "casse", s: 18, p: 3, st: "À contacter", w: "trattoria-gemma.fr", mail: "ciao@trattoria-gemma.fr", pb: ["Page par défaut de l’hébergeur", "Pas de HTTPS"] },
    { id: 5, n: "Plomberie Arnaud Sabatier", c: "Plombier", cat: "Artisans", a: "33 rue Pierre-Bérard", t: "06 39 98 44 03", e: "nt", s: null, p: 3, st: "À contacter" },
    { id: 6, n: "Hôtel du Cours", c: "Hôtel", cat: "Hébergement", a: "25 cours Victor-Hugo", t: "01 99 00 50 37", e: "casse", s: 29, p: 3, st: "À relancer", w: "hotelducours-stetienne.fr", mail: "reception@hotelducours-stetienne.fr", pb: ["Certificat HTTPS expiré", "Pas adapté au mobile", "Copyright de 2016"] },
    { id: 7, n: "Épicerie Le Grenier Forézien", c: "Épicerie fine", cat: "Boutiques", a: "19 rue des Jardins", t: "01 99 00 35 94", e: "nt", s: null, p: 3, st: "À contacter" },
    { id: 8, n: "Caviste Le Gosier Sec", c: "Caviste", cat: "Boutiques", a: "6 rue Mi-Carême", t: "01 99 00 97 06", e: "casse", s: 26, p: 3, st: "Contacté", w: "legosiersec.fr", mail: "cave@legosiersec.fr", pb: ["Boutique en ligne hors service", "Pas adapté au mobile"] },
    { id: 9, n: "Le Petit Fauriel", c: "Restaurant", cat: "Restaurants", a: "52 cours Fauriel", t: "01 99 00 17 63", e: "faible", s: 48, p: 3, st: "Contacté", w: "lepetitfauriel.fr", mail: "bonjour@lepetitfauriel.fr", pb: ["Pas adapté au mobile", "Menu en PDF de 12 Mo", "Copyright de 2020"] },
    { id: 10, n: "Institut de beauté et d’esthétique Les Jardins de Marie-Clémence", c: "Institut de beauté", cat: "Beauté", a: "7 rue de la Résistance", t: "06 39 98 70 15", e: "faible", s: 52, p: 2, st: "À contacter", w: "jardins-marie-clemence-institut-beaute.fr", mail: "rendez-vous.institut.jardins.marie-clemence@jardins-marie-clemence-institut-beaute.fr", pb: ["Pas adapté au mobile", "Pas de prise de rendez-vous en ligne alors que la fiche Google en annonce une", "Images très lourdes : 14 Mo sur la page d’accueil"] },
    { id: 11, n: "Cordonnerie Peyron", c: "Cordonnier", cat: "Artisans", a: "9 rue des Martyrs-de-Vingré", t: "01 99 00 64 11", e: "nt", s: null, p: 2, st: "À contacter" },
    { id: 12, n: "Brasserie Carnot 1900", c: "Brasserie", cat: "Restaurants", a: "4 boulevard Jules-Janin", t: "01 99 00 88 21", e: "faible", s: 45, p: 2, st: "Intéressé", w: "brasserie-carnot1900.fr", mail: "contact@brasserie-carnot1900.fr", pb: ["Copyright de 2018", "Horaires différents de la fiche Google"] },
    { id: 13, n: "Chocolaterie Ollier", c: "Chocolatier", cat: "Boutiques", a: "11 rue Saint-Jean", t: "01 99 00 72 56", e: "faible", s: 57, p: 2, st: "À contacter", w: "chocolaterie-ollier.fr", mail: "boutique@chocolaterie-ollier.fr", pb: ["Pas adapté au mobile", "Images très lourdes : 9 Mo"] },
    { id: 14, n: "Boucherie Gauthier et Fils", c: "Boucherie", cat: "Boutiques", a: "68 rue de la République", t: "06 39 98 21 69", e: "nt", s: null, p: 2, st: "À contacter" },
    { id: 15, n: "Ongles et Cils Sana", c: "Onglerie", cat: "Beauté", a: "5 rue Brossard", t: "", e: "nt", s: null, p: 2, st: "À contacter" },
    { id: 16, n: "Auto-école Tarentaize", c: "Auto-école", cat: "Services", a: "12 rue Tarentaize", t: "01 99 00 46 92", e: "faible", s: 44, p: 2, st: "Contacté", w: "autoecole-tarentaize.fr", mail: "accueil@autoecole-tarentaize.fr", pb: ["Pas adapté au mobile", "Tarifs de 2021"] },
    { id: 17, n: "Menuiserie Charrin", c: "Menuisier", cat: "Artisans", a: "140 rue de Terrenoire", t: "06 39 98 93 28", e: "faible", s: 39, p: 2, st: "À contacter", w: "menuiserie-charrin.fr", mail: "atelier@menuiserie-charrin.fr", pb: ["Site lent : 5,1 s pour s’afficher", "Pas de HTTPS"] },
    { id: 18, n: "Studio Yoga Clairval", c: "Yoga", cat: "Loisirs", a: "15 rue Désiré-Claude", t: "06 39 98 31 22", e: "faible", s: 55, p: 2, st: "À contacter", w: "yoga-clairval.fr", mail: "namaste@yoga-clairval.fr", pb: ["Planning des cours en image", "Copyright de 2021"] },
    { id: 19, n: "Chambre d’hôtes Les Tilleuls", c: "Chambre d’hôtes", cat: "Hébergement", a: "48 rue de Valbenoîte", t: "06 39 98 74 96", e: "faible", s: 41, p: 2, st: "À contacter", w: "lestilleuls-chambres.fr", mail: "", pb: ["Pas adapté au mobile", "Réservation par email seulement"] },
    { id: 20, n: "Coiffure Studio 42", c: "Coiffeur", cat: "Beauté", a: "42 rue Badouillère", t: "06 39 98 08 77", e: "faible", s: 50, p: 2, st: "Contacté", w: "studio42-coiffure.fr", mail: "studio42@studio42-coiffure.fr", pb: ["Copyright de 2019"] },
    { id: 21, n: "Pressing de la Comète", c: "Pressing", cat: "Services", a: "23 rue Paul-Bert", t: "01 99 00 12 39", e: "nt", s: null, p: 2, st: "Ne pas contacter" },
    { id: 22, n: "Fleurs Mireille Royet", c: "Fleuriste", cat: "Boutiques", a: "21 rue Gambetta", t: "01 99 00 23 90", e: "ok", s: 81, p: 1, st: "Pas intéressé", w: "fleurs-royet.fr", mail: "fleurs@fleurs-royet.fr", pb: ["Images un peu lourdes"] },
    { id: 23, n: "Opticien Lumen", c: "Opticien", cat: "Santé", a: "40 avenue de la Libération", t: "01 99 00 19 84", e: "ok", s: 79, p: 1, st: "Contacté", w: "opticien-lumen.fr", mail: "", pb: ["Aucun problème majeur"] },
    { id: 24, n: "Librairie La Pente Douce", c: "Librairie", cat: "Boutiques", a: "30 rue Gérentet", t: "01 99 00 27 15", e: "ok", s: 84, p: 1, st: "À contacter", w: "lapentedouce.fr", mail: "lire@lapentedouce.fr", pb: ["Aucun problème majeur"] },
    { id: 25, n: "Pharmacie Vial-Berthon", c: "Pharmacie", cat: "Santé", a: "2 place du Peuple", t: "01 99 00 30 48", e: "ok", s: 88, p: 1, st: "Ne pas contacter", w: "pharmacie-vial-berthon.fr", mail: "", pb: ["Aucun problème majeur"] },
    { id: 26, n: "Cabinet de kinésithérapie Bellevue", c: "Kinésithérapeute", cat: "Santé", a: "2 rue Bellevue", t: "01 99 00 84 60", e: "ok", s: 76, p: 1, st: "Pas intéressé", w: "kine-bellevue42.fr", mail: "", pb: ["Copyright de 2022"] },
    { id: 27, n: "Serrurerie Rapide Furan", c: "Serrurier", cat: "Artisans", a: "77 boulevard Karl-Marx", t: "06 39 98 66 51", e: "ok", s: 72, p: 1, st: "Client", w: "serrurerie-furan.fr", mail: "", pb: ["Pas de mentions légales"] }
  ];
  const rnd = prng(42);
  commerces.forEach(function (c) {
    c.lat = +(CENTRE[0] + (rnd() - 0.5) * 0.026).toFixed(5);
    c.lng = +(CENTRE[1] + (rnd() - 0.5) * 0.036).toFixed(5);
    c.who = ["Inès M.", "Yanis B.", "Non assigné"][c.id % 3];
    c.rel = c.st === "À relancer" ? "8 janvier 2027" : "";
  });

  /* 15 000 commerces pour l'état « liste longue » */
  const PREFIXES = ["Boulangerie", "Coiffure", "Garage", "Restaurant", "Pharmacie", "Fleurs", "Boucherie", "Café", "Institut", "Plomberie", "Librairie", "Opticien", "Pizzeria", "Auto-école", "Pressing", "Caviste", "Menuiserie", "Studio", "Hôtel", "Épicerie"];
  const NOMS = ["Bernard", "Moulin", "du Parc", "Fauriel", "Les Tilleuls", "Carnot", "Saint-Roch", "Valbenoîte", "Bellevue", "de la Gare", "Chavanelle", "Jacquard", "Badouillère", "Tarentaize", "du Marché", "Royet", "Peyron", "Vial", "Delorme", "Ollier", "Charrin", "Gemma", "Nova", "Lumen", "Clairval"];
  const RUES = ["rue Michelet", "cours Fauriel", "rue de la République", "rue Gambetta", "boulevard Karl-Marx", "rue Saint-Jean", "rue Tarentaize", "cours Victor-Hugo", "rue Paul-Bert", "avenue de la Libération", "rue des Jardins", "rue Badouillère"];
  const CATS = { Boulangerie: "Boulangerie", Coiffure: "Coiffeur", Garage: "Garagiste", Restaurant: "Restaurant", Pharmacie: "Pharmacie", Fleurs: "Fleuriste", Boucherie: "Boucherie", "Café": "Café", Institut: "Institut de beauté", Plomberie: "Plombier", Librairie: "Librairie", Opticien: "Opticien", Pizzeria: "Pizzeria", "Auto-école": "Auto-école", Pressing: "Pressing", Caviste: "Caviste", Menuiserie: "Menuisier", Studio: "Photographe", "Hôtel": "Hôtel", "Épicerie": "Épicerie fine" };
  function genererCommerces(n) {
    const r = prng(7), out = [];
    const etats = ["nt", "nt", "casse", "faible", "faible", "ok"];
    for (let i = 0; i < n; i++) {
      const pre = PREFIXES[(r() * PREFIXES.length) | 0], e = etats[(r() * etats.length) | 0];
      const s = e === "nt" ? null : e === "casse" ? 10 + ((r() * 25) | 0) : e === "faible" ? 36 + ((r() * 30) | 0) : 70 + ((r() * 28) | 0);
      const p = e === "ok" ? 1 : e === "faible" ? 2 : r() < 0.6 ? 3 : 2;
      const tel = r() < 0.12 ? "" : (r() < 0.5 ? "01 99 00 " : "06 39 98 ") + String(10 + ((r() * 89) | 0)) + " " + String(10 + ((r() * 89) | 0));
      out.push({ id: 1000 + i, n: pre + " " + NOMS[(r() * NOMS.length) | 0], c: CATS[pre], cat: "Boutiques", a: (1 + ((r() * 160) | 0)) + " " + RUES[(r() * RUES.length) | 0], t: tel, e: e, s: s, p: p, st: STATUTS[(r() * 4) | 0], w: e === "nt" ? "" : "exemple-" + i + ".fr", pb: e === "nt" ? [] : ["Pas adapté au mobile", "Copyright de 2019"], who: ["Inès M.", "Yanis B.", "Non assigné"][i % 3], rel: "", lat: +(CENTRE[0] + (r() - 0.5) * 0.09).toFixed(5), lng: +(CENTRE[1] + (r() - 0.5) * 0.12).toFixed(5) });
    }
    return out;
  }

  /* Types de commerces : 60 types en 8 catégories */
  const categories = [
    { nom: "Boutiques", types: ["Boulangerie", "Pâtisserie", "Boucherie", "Fromagerie", "Épicerie fine", "Caviste", "Chocolatier", "Fleuriste", "Librairie", "Vêtements", "Bijouterie"] },
    { nom: "Restaurants", types: ["Restaurant", "Pizzeria", "Brasserie", "Café", "Bar", "Restauration rapide", "Traiteur", "Salon de thé"] },
    { nom: "Artisans", types: ["Plombier", "Électricien", "Menuisier", "Serrurier", "Peintre", "Couvreur", "Chauffagiste", "Maçon", "Cordonnier", "Garagiste"] },
    { nom: "Beauté", types: ["Coiffeur", "Barbier", "Institut de beauté", "Onglerie", "Esthéticienne", "Tatoueur", "Spa"] },
    { nom: "Santé", types: ["Pharmacie", "Opticien", "Kinésithérapeute", "Dentiste", "Ostéopathe", "Podologue", "Vétérinaire"] },
    { nom: "Services", types: ["Auto-école", "Pressing", "Agence immobilière", "Photographe", "Imprimerie", "Réparation de téléphones", "Toiletteur"] },
    { nom: "Hébergement", types: ["Hôtel", "Chambre d’hôtes", "Gîte", "Camping"] },
    { nom: "Loisirs", types: ["Salle de sport", "Yoga", "École de danse", "Escape game", "Bowling", "École de musique"] }
  ];

  const recherches = [
    { date: "18 déc. 2026", zone: "Saint-Étienne, centre-ville", types: "Boulangeries, pâtisseries, cavistes", gardes: 312, analyses: 140 },
    { date: "11 déc. 2026", zone: "Saint-Étienne, Fauriel", types: "Restaurants (8 types)", gardes: 208, analyses: 171 },
    { date: "4 déc. 2026", zone: "2 km autour du 12 rue Michelet", types: "Coiffeurs, barbiers, instituts", gardes: 96, analyses: 64 },
    { date: "27 nov. 2026", zone: "Lyon, 7ᵉ arrondissement", types: "Artisans (10 types)", gardes: 668, analyses: 233 }
  ];

  const envois = [
    { date: "Aujourd’hui, 10:42", commerce: "Le Petit Fauriel", objet: "Votre site sur téléphone", statut: "Envoyé (test)" },
    { date: "Aujourd’hui, 10:41", commerce: "Caviste Le Gosier Sec", objet: "La boutique en ligne ne répond plus", statut: "Envoyé (test)" },
    { date: "Hier, 16:05", commerce: "Brasserie Carnot 1900", objet: "Horaires de la brasserie", statut: "Réponse reçue" },
    { date: "Hier, 16:04", commerce: "Auto-école Tarentaize", objet: "Vos tarifs en ligne", statut: "Envoyé" },
    { date: "15 déc., 09:30", commerce: "Coiffure Studio 42", objet: "Votre site", statut: "Échec : adresse refusée" }
  ];

  const utilisateur = { prenom: "Camille", nom: "Durand", entreprise: "Atelier Verso", email: "camille@example.com", ville: "Saint-Étienne" };

  window.DONNEES = {
    commerces: commerces, genererCommerces: genererCommerces, categories: categories, recherches: recherches, envois: envois,
    utilisateur: utilisateur, ETATS: ETATS, ETAT_CLASSE: ETAT_CLASSE, ETAT_COULEUR: ETAT_COULEUR, POTENTIELS: POTENTIELS, STATUTS: STATUTS, CENTRE: CENTRE
  };
})();
