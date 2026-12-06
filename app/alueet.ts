// Postinumeroalueittainen pohjakartta ja tieverkko, issue 29. Kartta latautuu
// postinumeroalueittain, päätös 5.12.2026, kayttotapaukset.md, osio Päätetyt valinnat.
// Tiedostot rakentaa scripts/rakenna-alueet.sh, ja ne julkaistaan GitHub Releasen
// liitteinä, koska ne ovat tuotetta, päätös 6.12.2026. Yhteen releaseen mahtuu enintään
// 1000 liitettä, joten pohjakartat ja tieverkot ovat omissa releaseissaan.
//
// Alueiden päivitys, päätökset 6.12. ja 7.12.2026: aluetiedoston versio on sama kuin sen
// sovelluksen versio, jonka mukana se on julkaistu ja testattu. Releaset ovat
// tieverkot-v<versio> ja pohjakartat-v<versio>, ja puhelimessa tiedoston nimessä on versio,
// esimerkiksi alueet/00430-tieverkot-v0.1.0.db. Uusi tiedosto otetaan käyttöön vasta
// onnistuneen latauksen jälkeen, ja sitten alueen vanha versio poistetaan. Siihen asti
// käytössä on vanha tiedosto. Lataus kertoo latauspalvelimelle valitun postinumeron.
import { Capacitor } from '@capacitor/core';
import { Directory, Filesystem } from '@capacitor/filesystem';

const KANSIO = 'alueet';
const PAATTEET = ['.pmtiles', '.db'] as const;
type Paate = (typeof PAATTEET)[number];
const LAJI: Record<Paate, string> = { '.pmtiles': 'pohjakartat', '.db': 'tieverkot' };
const RELEASES = 'https://github.com/jaakkokorhonen/sujuvuusvilkku/releases/download/';

const native = () => Capacitor.isNativePlatform();

/**
 * Sovelluksen versio, joka on myös aluetiedostojen versio. Julkaisutyönkulku antaa sen käännökselle
 * tagista samalla tavalla kuin Androidin ja iOS:n versionimen. Ilman sitä käytetään Androidin
 * kehitysversion nimeä, ja kehityksessä VITE_ALUEET_URL korvaa releaset.
 */
const VERSIO: string = import.meta.env.VITE_APP_VERSION ?? '0.0.0-dev';
const versio = async () => VERSIO;

/** Latausosoite. Kehityksessä VITE_ALUEET_URL korvaa releaset, esimerkiksi adb reverse -osoite koneen palvelimelle. */
const url = (n: string, p: Paate, v: string) => (import.meta.env.VITE_ALUEET_URL ?? `${RELEASES}${LAJI[p]}-v${v}/`) + n + p;
const nimi = (n: string, p: Paate, v: string) => `${n}-${LAJI[p]}-v${v}${p}`;

/** Puhelimen aluetiedosto. Nimi ilman versiota on ennen versiointia ladattu tiedosto. */
interface Tiedosto { nimi: string; numero: string; paate: Paate; versio: string | null; osa: boolean }
const NIMI = /^(\d{5})(?:-(?:pohjakartat|tieverkot)-v(.+?))?(\.pmtiles|\.db)(\.osa)?$/;

async function tiedostot(): Promise<Tiedosto[]> {
  await Filesystem.mkdir({ path: KANSIO, directory: Directory.Data, recursive: true }).catch(() => undefined);
  const { files } = await Filesystem.readdir({ path: KANSIO, directory: Directory.Data });
  return files.flatMap((f) => {
    const m = NIMI.exec(f.name);
    // Tyhjä tiedosto on keskeytynyt lataus kuten .osa.
    return m ? [{ nimi: f.name, numero: m[1], paate: m[3] as Paate, versio: m[2] ?? null, osa: !!m[4] || f.size === 0 }] : [];
  });
}

const poista = (nimi: string) => Filesystem.deleteFile({ path: `${KANSIO}/${nimi}`, directory: Directory.Data }).catch(() => undefined);

/** Alueet, joilta puuttuu nykyisen version pohjakartta tai tieverkko. */
export async function puuttuvat(numerot: string[]): Promise<string[]> {
  if (!native()) return [];
  const v = await versio();
  const on = new Set((await tiedostot()).filter((f) => !f.osa && f.versio === v).map((f) => f.numero + f.paate));
  return numerot.filter((n) => PAATTEET.some((p) => !on.has(n + p)));
}

/**
 * Lataa valituille alueille nykyisen version tiedoston, jos alueella ei ole tiedostoa lainkaan tai jos
 * alue on päivitettävissä, ja poistaa muiden alueiden tiedostot. Valinnan tallennus päivittää kaikki
 * valitut alueet, ja lähialueen tarkistus vain lähialueet, päätökset 7.12.2026. Onnistuneen latauksen jälkeen alueen vanha versio poistetaan. Palauttaa alueet,
 * joiden lataus epäonnistui. Niillä vanha tiedosto, jos sellainen on, pysyy käytössä.
 */
export async function synkronoi(numerot: string[], paivitettavat: string[], onProgress?: (n: string) => void): Promise<string[]> {
  if (!native()) return [];
  const v = await versio();
  const valitut = new Set(numerot);
  const kaikki = await tiedostot();
  for (const f of kaikki) if (!valitut.has(f.numero) || f.osa) await poista(f.nimi);
  const virheet: string[] = [];
  for (const n of numerot) {
    for (const p of PAATTEET) {
      const uusi = nimi(n, p, v);
      const omat = kaikki.filter((f) => f.numero === n && f.paate === p && !f.osa);
      if (omat.some((f) => f.nimi === uusi) || (omat.length && !paivitettavat.includes(n))) continue;
      onProgress?.(n);
      // Lataus väliaikaiseen nimeen, jotta keskeytynyt lataus ei jää näyttämään valmiilta.
      const osa = `${uusi}.osa`;
      try {
        await Filesystem.downloadFile({ url: url(n, p, v), path: `${KANSIO}/${osa}`, directory: Directory.Data });
        await Filesystem.rename({ from: `${KANSIO}/${osa}`, to: `${KANSIO}/${uusi}`, directory: Directory.Data, toDirectory: Directory.Data });
      } catch {
        await poista(osa);
        virheet.push(n);
        break;
      }
      for (const f of kaikki) if (f.numero === n && f.paate === p && f.nimi !== uusi) await poista(f.nimi);
    }
  }
  return virheet;
}

/**
 * Alueen tiedoston sisältö puhelimesta, tai selaimessa suoraan latausosoitteesta. Puhelimessa
 * luetaan nykyinen versio, tai sen puuttuessa vanha. Puuttuva tiedosto antaa null.
 */
export async function tiedosto(n: string, p: Paate): Promise<Uint8Array | null> {
  const v = await versio();
  let src = url(n, p, v);
  if (native()) {
    const omat = (await tiedostot()).filter((f) => f.numero === n && f.paate === p && !f.osa);
    const f = omat.find((x) => x.versio === v) ?? omat[0];
    if (!f) return null;
    src = Capacitor.convertFileSrc((await Filesystem.getUri({ path: `${KANSIO}/${f.nimi}`, directory: Directory.Data })).uri);
  }
  const res = await fetch(src).catch(() => null);
  return res?.ok ? new Uint8Array(await res.arrayBuffer()) : null;
}
