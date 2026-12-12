// Postinumeroalueittainen pohjakartta ja tieverkko, issue 29. Kartta latautuu
// postinumeroalueittain, päätös 5.12.2026, kayttotapaukset.md, osio Päätetyt valinnat.
// Tiedostot rakentaa Rust-ohjelma, cd tieverkko && cargo run --release -- tieverkot ja pohjakartat, ja ne julkaistaan GitHub Releasen
// liitteinä, koska ne ovat tuotetta, päätös 6.12.2026. Yhteen releaseen mahtuu enintään
// 1000 liitettä, joten pohjakartat ja tieverkot ovat omissa releaseissaan, ja kumpikin jaetaan
// postinumeron ensimmäisen numeron mukaan kymmeneen releaseen, käyttäjä hyväksyi 8.12.2026 ehdotuksen 15:
// 3018 alueelle tulee yli 6000 tiedostoa. Suurin ryhmä, 9, on 425 aluetta, laskettu 8.12.2026
// sessiorepon kansiosta lahteet/rajat/postinumerot.
//
// Alueiden päivitys, päätökset 6.12. ja 7.12.2026: aluetiedoston versio on sama kuin sen
// sovelluksen versio, jonka mukana se on julkaistu ja testattu. Releaset ovat
// tieverkot-v<versio>-<0–9> ja pohjakartat-v<versio>-<0–9>, esimerkiksi alue 00430 on releasessa
// tieverkot-v0.1.0-0. Liitteen nimi on <postinumero>-<sha256>-v<versio>.db
// tai .pmtiles, käyttäjä 8.12.2026: "nimi on postinumero ja hashi. Ja sitten se sovelluksen versio,
// minkä kanssa se on yhteensopiva." Puhelin tallentaa tiedoston release-nimellään kansioon alueet. Uusi tiedosto otetaan käyttöön vasta
// onnistuneen latauksen jälkeen, ja sitten alueen vanha versio poistetaan. Siihen asti
// käytössä on vanha tiedosto. Lataus kertoo latauspalvelimelle valitun postinumeron.
import { Capacitor } from '@capacitor/core';
import { Directory, Filesystem } from '@capacitor/filesystem';

const KANSIO = 'alueet';
const PAATTEET = ['.pmtiles', '.db'] as const;
type Paate = (typeof PAATTEET)[number];
const LAJI: Record<Paate, string> = { '.pmtiles': 'pohjakartat', '.db': 'tieverkot' };
const RELEASE_API = 'https://api.github.com/repos/jaakkokorhonen/sujuvuusvilkku/releases/tags/';

const native = () => Capacitor.isNativePlatform();

/**
 * Sovelluksen versio, joka on myös aluetiedostojen versio. Julkaisutyönkulku antaa sen käännökselle
 * tagista samalla tavalla kuin Androidin ja iOS:n versionimen. Ilman sitä käytetään Androidin
 * kehitysversion nimeä, ja kehityksessä VITE_ALUEET_URL korvaa releaset.
 */
const VERSIO: string = import.meta.env.VITE_APP_VERSION ?? '0.1.0-dev';
const versio = async () => VERSIO;

/** Liitteen nimi ja latausosoite. */
interface Liite { nimi: string; url: string }

/**
 * Releasen liitteet GitHubin julkisesta API:sta. Sovellus ei voi muodostaa nimeä itse, koska ei tiedä
 * tiivistettä. Releasessa voi olla satoja liitteitä, joten ne haetaan releasen assets_url-osoitteesta sivuittain 100 kerrallaan, API:n suurin sivukoko.
 * Lista välimuistitetaan ajon ajaksi, koska kirjautumaton käyttäjä saa tehdä 60 pyyntöä tunnissa,
 * https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api.
 */
const liitteet = new Map<string, Promise<Liite[]>>();
function liitelista(tag: string): Promise<Liite[]> {
  let l = liitteet.get(tag);
  if (!l) {
    l = (async () => {
      // Tagin release antaa tunnisteen ja liitteiden sivutetun osoitteen assets_url.
      const rel = await fetch(RELEASE_API + tag);
      if (!rel.ok) throw new Error(`${tag}: ${rel.status}`);
      const { assets_url } = (await rel.json()) as { assets_url: string };
      const kaikki: Liite[] = [];
      for (let sivu = 1; ; sivu++) {
        const res = await fetch(`${assets_url}?per_page=100&page=${sivu}`);
        if (!res.ok) throw new Error(`${tag}: ${res.status}`);
        const osa = (await res.json()) as { name: string; browser_download_url: string }[];
        kaikki.push(...osa.map((a) => ({ nimi: a.name, url: a.browser_download_url })));
        if (osa.length < 100) return kaikki;
      }
    })();
    l.catch(() => liitteet.delete(tag));
    liitteet.set(tag, l);
  }
  return l;
}

/**
 * Alueen liite: nimi alkaa <postinumero>- ja päättyy -v<versio><pääte>. Kehityksessä VITE_ALUEET_URL
 * korvaa releaset, ja tiedosto on siellä nimellä <postinumero><pääte>.
 */
async function liite(n: string, p: Paate, v: string): Promise<Liite | null> {
  const kehitys = import.meta.env.VITE_ALUEET_URL;
  if (kehitys) return { nimi: `${n}-kehitys-v${v}${p}`, url: kehitys + n + p };
  const loppu = `-v${v}${p}`;
  // Release päätellään postinumeron ensimmäisestä numerosta, joten sovellus hakee vain sen liitelistan.
  return (await liitelista(releaseTag(n, p, v))).find((a) => a.nimi.startsWith(`${n}-`) && a.nimi.endsWith(loppu)) ?? null;
}

/** Alueen release: <laji>-v<versio>-<postinumeron ensimmäinen numero>. */
export const releaseTag = (n: string, p: Paate, v: string) => `${LAJI[p]}-v${v}-${n[0]}`;

/** Puhelimen aluetiedosto. Nimi ilman versiota on ennen versiointia ladattu tiedosto. */
interface Tiedosto { nimi: string; numero: string; paate: Paate; versio: string | null; osa: boolean }
const NIMI = /^(\d{5})(?:-(?:[0-9a-f]{64}|kehitys|pohjakartat|tieverkot)-v(.+?))?(\.pmtiles|\.db)(\.osa)?$/;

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
      const omat = kaikki.filter((f) => f.numero === n && f.paate === p && !f.osa);
      if (omat.some((f) => f.versio === v) || (omat.length && !paivitettavat.includes(n))) continue;
      onProgress?.(n);
      const l = await liite(n, p, v).catch(() => null);
      if (!l) { virheet.push(n); break; }
      const uusi = l.nimi;
      // Lataus väliaikaiseen nimeen, jotta keskeytynyt lataus ei jää näyttämään valmiilta.
      const osa = `${uusi}.osa`;
      try {
        await Filesystem.downloadFile({ url: l.url, path: `${KANSIO}/${osa}`, directory: Directory.Data });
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
  let src: string;
  if (!native()) {
    const l = await liite(n, p, v).catch(() => null);
    if (!l) return null;
    src = l.url;
  } else {
    const omat = (await tiedostot()).filter((f) => f.numero === n && f.paate === p && !f.osa);
    const f = omat.find((x) => x.versio === v) ?? omat[0];
    if (!f) return null;
    src = Capacitor.convertFileSrc((await Filesystem.getUri({ path: `${KANSIO}/${f.nimi}`, directory: Directory.Data })).uri);
  }
  const res = await fetch(src).catch(() => null);
  return res?.ok ? new Uint8Array(await res.arrayBuffer()) : null;
}
