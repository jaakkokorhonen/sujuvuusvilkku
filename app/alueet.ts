// Postinumeroalueittainen pohjakartta ja tieverkko, issue 29. Kartta latautuu
// postinumeroalueittain, päätös 5.12.2026, kayttotapaukset.md, osio Päätetyt valinnat. Kun valinta tallennetaan,
// puhelin lataa jokaiselle valitulle alueelle, jota puhelimessa ei vielä ole,
// tiedostot <postinumero>.pmtiles ja <postinumero>.db sovelluksen datakansioon.
// Ladatut alueet toimivat ilman verkkoa. Valinnasta poistetun alueen tiedostot
// poistetaan, ja tallennetut segmentit säilyvät.
//
// Tiedostot rakentaa scripts/rakenna-alueet.sh, ja ne julkaistaan GitHub Releasen
// liitteinä, koska ne ovat tuotetta, päätös 6.12.2026, kayttotapaukset.md. Yhteen releaseen
// mahtuu enintään 1000 liitettä, joten pohjakartat ja tieverkot ovat omissa
// releaseissaan. Lataus kertoo latauspalvelimelle valitun postinumeron.
import { Capacitor } from '@capacitor/core';
import { Directory, Filesystem } from '@capacitor/filesystem';

const KANSIO = 'alueet';
const PAATTEET = ['.pmtiles', '.db'] as const;
type Paate = (typeof PAATTEET)[number];
const RELEASES = 'https://github.com/jaakkokorhonen/sujuvuusvilkku/releases/download/';
/** Latausosoite tiedostotyypeittäin. Kehityksessä VITE_ALUEET_URL korvaa molemmat, esimerkiksi adb reverse -osoite koneen palvelimelle. */
const url = (n: string, p: Paate) =>
  (import.meta.env.VITE_ALUEET_URL ?? RELEASES + (p === '.pmtiles' ? 'pohjakartat-20261206/' : 'tieverkot-20261206/')) + n + p;

const native = () => Capacitor.isNativePlatform();
const polku = (n: string, p: Paate) => `${KANSIO}/${n}${p}`;

async function onPuhelimessa(path: string): Promise<boolean> {
  try {
    return (await Filesystem.stat({ path, directory: Directory.Data })).size > 0;
  } catch {
    return false;
  }
}

/**
 * Lataa valittujen alueiden puuttuvat tiedostot ja poistaa muiden alueiden tiedostot.
 * Palauttaa alueet, joiden lataus epäonnistui. Ne yritetään uudelleen seuraavassa tallennuksessa.
 */
export async function synkronoi(numerot: string[], onProgress?: (n: string) => void): Promise<string[]> {
  if (!native()) return [];
  await Filesystem.mkdir({ path: KANSIO, directory: Directory.Data, recursive: true }).catch(() => undefined);
  const valitut = new Set(numerot);
  const { files } = await Filesystem.readdir({ path: KANSIO, directory: Directory.Data });
  for (const f of files) {
    if (!valitut.has(f.name.replace(/\.(pmtiles|db|osa)$/, ''))) await Filesystem.deleteFile({ path: `${KANSIO}/${f.name}`, directory: Directory.Data });
  }
  const virheet: string[] = [];
  for (const n of numerot) {
    for (const p of PAATTEET) {
      if (await onPuhelimessa(polku(n, p))) continue;
      onProgress?.(n);
      // Lataus väliaikaiseen nimeen, jotta keskeytynyt lataus ei jää näyttämään valmiilta.
      const osa = `${KANSIO}/${n}${p}.osa`;
      try {
        await Filesystem.downloadFile({ url: url(n, p), path: osa, directory: Directory.Data });
        await Filesystem.rename({ from: osa, to: polku(n, p), directory: Directory.Data, toDirectory: Directory.Data });
      } catch {
        await Filesystem.deleteFile({ path: osa, directory: Directory.Data }).catch(() => undefined);
        virheet.push(n);
        break;
      }
    }
  }
  return virheet;
}

/** Alueen tiedoston sisältö puhelimesta, tai selaimessa suoraan latausosoitteesta. Puuttuva tiedosto antaa null. */
export async function tiedosto(n: string, p: Paate): Promise<Uint8Array | null> {
  let src = url(n, p);
  if (native()) {
    if (!(await onPuhelimessa(polku(n, p)))) return null;
    src = Capacitor.convertFileSrc((await Filesystem.getUri({ path: polku(n, p), directory: Directory.Data })).uri);
  }
  const res = await fetch(src).catch(() => null);
  return res?.ok ? new Uint8Array(await res.arrayBuffer()) : null;
}
