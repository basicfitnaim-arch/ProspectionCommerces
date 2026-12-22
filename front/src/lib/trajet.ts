/** Ordre de visite à pied : toujours le commerce le plus proche, puis des croisements défaits (2-opt). */
type Arret = { lat: number | null; lon: number | null };

export function ordonner<A extends Arret>(arrets: readonly A[]): A[] {
  const places = arrets.filter((a) => a.lat !== null && a.lon !== null), sans = arrets.filter((a) => a.lat === null || a.lon === null);
  if (places.length < 3) return [...places, ...sans];
  const echelle = Math.cos((places[0]!.lat! * Math.PI) / 180);
  const d = (a: A, b: A) => Math.hypot(a.lat! - b.lat!, (a.lon! - b.lon!) * echelle);
  // Départ au plus à l'ouest : un bout de la zone, pas son milieu.
  const reste = [...places].sort((a, b) => a.lon! - b.lon!);
  const chemin = [reste.shift()!];
  while (reste.length) {
    const ici = chemin.at(-1)!;
    let mieux = 0;
    for (let i = 1; i < reste.length; i++) if (d(ici, reste[i]!) < d(ici, reste[mieux]!)) mieux = i;
    chemin.push(reste.splice(mieux, 1)[0]!);
  }
  for (let tour = 0, change = true; change && tour < 30; tour++) {
    change = false;
    for (let i = 1; i < chemin.length - 1; i++)
      for (let j = i + 1; j < chemin.length; j++) {
        const apres = chemin[j + 1];
        const avant = d(chemin[i - 1]!, chemin[i]!) + (apres ? d(chemin[j]!, apres) : 0);
        const croise = d(chemin[i - 1]!, chemin[j]!) + (apres ? d(chemin[i]!, apres) : 0);
        if (croise < avant - 1e-9) {
          chemin.splice(i, j - i + 1, ...chemin.slice(i, j + 1).reverse());
          change = true;
        }
      }
  }
  return [...chemin, ...sans];
}

/** Longueur du chemin en mètres, à vol d'oiseau. */
export function longueur(arrets: readonly Arret[]): number {
  const places = arrets.filter((a) => a.lat !== null && a.lon !== null), radian = Math.PI / 180;
  return places.slice(1).reduce((somme, a, i) => {
    const b = places[i]!;
    return somme + 6_371_000 * Math.hypot((a.lat! - b.lat!) * radian, (a.lon! - b.lon!) * radian * Math.cos(a.lat! * radian));
  }, 0);
}
