// Visualisointien vienti ⋮-valikosta. Speksi: sessiorepon loydokset/reitti-pr/vienti-kayttajapolut.md,
// päätökset ja hyväksytyt ratkaisuehdotukset 7.12.2026.
//
// Kartalla näkyvät postinumeroalueet, joilla on vietäviä segmenttejä. Aluksi kaikki alueet ovat
// valittuina, paitsi alue, jolla käyttäjä on viennin avaushetkellä: se on aina valitsematta. Jos sijaintia
// ei saada, vienti avautuu silti eikä mitään aluetta jätetä automaattisesti pois. Klikkaus
// vaihtaa alueen valinnan, ja valinnat muistetaan. Kartta näyttää täsmälleen viennin sisällön.
// Tiedosto tallennetaan Lataukset-kansioon, ja sitten selaimessa avataan sujuvuuskartta-repon latussivu.
import { Capacitor } from '@capacitor/core';
import { Directory, Encoding, Filesystem } from '@capacitor/filesystem';
import { Preferences } from '@capacitor/preferences';
import { segmentCoordinates, vientiKohde, yhdistaVientiin, type CompactNetwork, type Store } from '../src/index';
import type { createMap } from './map';
import { segmentinAlue } from './network';
import { lahialueet, type Alue } from './postinumerot';
import { t } from './kieli';

/**
 * Vanha globaali raja, joka kuittasi myös valitsemattomien alueiden rivit. Sitä ei enää lueta: alueet, joilla
 * ei ole omaa rajaa, saavat rajan 0, joten vanhan rajan kuittaamat rivit tarjotaan uudelleen eikä mitään häviä.
 */
const EDELLINEN_KEY = 'vienti.edellinen';
/** Aluekohtaiset rajat, JSON-olio postinumero → viimeisimmän viennin raja millisekunteina. */
const RAJAT_KEY = 'vienti.rajat';
/** Käyttäjän klikkaamat aluevalinnat, JSON-olio postinumero → valittu. Muut alueet ovat valittuina. */
const VALINNAT_KEY = 'vienti.valinnat';
const LATAUSSIVU = 'https://github.com/jaakkokorhonen/sujuvuuskartta/upload/main/data';

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

export interface VientiYhteys {
  store: () => Store;
  network: () => CompactNetwork;
  map: () => Awaited<ReturnType<typeof createMap>>;
  alueet: () => Map<string, Alue>;
  /** Tallennuksen viimeisin sijainti, jos tallennus on päällä. */
  sijainti: () => { longitude: number; latitude: number } | null;
  status: (text: string | (() => string), isError?: boolean) => void;
  /** Palauttaa kartan tavalliseen näkymään. */
  lopetus: () => Promise<void>;
  /** Vanhimman muistissa odottavan, tallentamattoman segmentin loppuaika, tai undefined. */
  vanhinTallentamaton: () => number | undefined;
}

/** Puhelimen sijainti viennin avaushetkellä. */
async function nykyinenSijainti(y: VientiYhteys): Promise<[number, number] | null> {
  const s = y.sijainti();
  if (s) return [s.longitude, s.latitude];
  return new Promise((resolve) =>
    navigator.geolocation.getCurrentPosition(
      (p) => resolve([p.coords.longitude, p.coords.latitude]),
      () => resolve(null),
      { enableHighAccuracy: true, timeout: 15000, maximumAge: 60000 },
    ),
  );
}

async function tallennetutValinnat(): Promise<Record<string, boolean>> {
  try {
    return JSON.parse((await Preferences.get({ key: VALINNAT_KEY })).value ?? '{}') as Record<string, boolean>;
  } catch {
    return {};
  }
}

export function lueRajat(arvo: string | null | undefined): Record<string, number> {
  try {
    const o = JSON.parse(arvo ?? '{}') as unknown;
    if (!o || typeof o !== 'object' || Array.isArray(o)) return {};
    return Object.fromEntries(Object.entries(o).filter(([, v]) => typeof v === 'number' && Number.isFinite(v))) as Record<string, number>;
  } catch {
    return {};
  }
}

/**
 * Vietävät rivit: alueen rivi on vietävä, kun sen loppuaika on alueen rajan jälkeen ja enintään raja.
 * Rivi, jonka aluetta ei tunneta, ei ole vietävä eikä kuittaudu, joten se tulee vientiin kun aluetiedosto on puhelimessa.
 */
export function vietavatRivit<R extends { end: { timestamp: number } }>(
  rivit: { rivi: R; alue: string | null }[],
  rajat: Record<string, number>,
  raja: number,
): { rivi: R; alue: string }[] {
  return rivit.filter((r): r is { rivi: R; alue: string } =>
    r.alue !== null && r.rivi.end.timestamp > (rajat[r.alue] ?? 0) && r.rivi.end.timestamp <= raja);
}

/** Kuittaa vain viedyt alueet. Valitsemattomien alueiden rajat pysyvät, joten niiden rivit tulevat myöhempään vientiin. */
export function kuittaa(rajat: Record<string, number>, viedyt: Iterable<string>, raja: number): Record<string, number> {
  const uudet = { ...rajat };
  for (const a of viedyt) uudet[a] = Math.max(uudet[a] ?? 0, raja);
  return uudet;
}

/**
 * Viennin kohteet kartan viivoiksi: average_speed m/s muutetaan km/h, ja kartta piirtää ne samalla
 * createMap().showViivat-polulla kuin esikatselu. Käyttää myös katselin kehitys-verkko.html.
 */
export function esikatseluViivat<F extends { properties: { average_speed: number } }>(kohteet: F[]) {
  return kohteet.map((f) => ({ ...f, properties: { ...f.properties, speedKmh: f.properties.average_speed * 3.6 } }));
}

/** Tiedoston nimi. Satunnainen tunniste, jotta nimi ei kerro aikaa eikä korvaa toisen lähettäjän tiedostoa. */
const tiedostonNimi = () => `sujuvuus-${crypto.randomUUID().slice(0, 8)}.geojson`;

/**
 * Kirjoittaa tiedoston Lataukset-kansioon. Androidissa Directory.ExternalStorage on jaetun tallennustilan juuri,
 * ja liitännäinen ilmoittaa tiedoston MediaStorelle, jotta selaimen tiedostovalitsin löytää sen. iOS:ssä
 * tiedosto menee sovelluksen Documents-kansioon, joka näkyy Tiedostot-sovelluksessa Info.plistin
 * UIFileSharingEnabled- ja LSSupportsOpeningDocumentsInPlace-avaimilla.
 */
/**
 * Android 9 ja 10 vaativat jaettuun tallennustilaan kirjoittamiseen WRITE_EXTERNAL_STORAGE-luvan. Liitännäinen
 * vastaa Android 11:stä alkaen aina granted, joten uudemmissa versioissa lupaa ei kysytä.
 */
async function tallennuslupa(): Promise<boolean> {
  if (Capacitor.getPlatform() !== 'android') return true;
  if ((await Filesystem.checkPermissions()).publicStorage === 'granted') return true;
  return (await Filesystem.requestPermissions()).publicStorage === 'granted';
}

async function tallenna(sisalto: string): Promise<string> {
  const nimi = tiedostonNimi();
  const android = Capacitor.getPlatform() === 'android';
  const path = android ? `Download/${nimi}` : nimi;
  await Filesystem.writeFile({ path, data: sisalto, directory: android ? Directory.ExternalStorage : Directory.Documents, encoding: Encoding.UTF8, recursive: true });
  return path;
}

export function setupVienti(y: VientiYhteys) {
  const paneeli = $('vienti');
  const maara = $('vienti-maara');
  const pois = $('vienti-pois');
  const tallennaNappi = $<HTMLButtonElement>('vienti-tallenna');
  let sulje: (() => Promise<void>) | null = null;

  const avaa = async () => {
    const rajat = lueRajat((await Preferences.get({ key: RAJAT_KEY })).value);
    // Raja kiinnitetään ennen lukua, jotta paneelin ollessa auki valmistuvat segmentit tulevat seuraavaan vientiin.
    // Jakso tallentaa segmenttinsä vasta valmistuessaan. Raja asetetaan vanhimman tallentamattoman segmentin
    // loppuajan alle, jotta myöhemmin tallentuva jakso tulee seuraavaan vientiin. Codexin katselmointi 7.12.2026.
    const odottava = y.vanhinTallentamaton();
    const raja = odottava === undefined ? Date.now() : Math.min(Date.now(), odottava - 1);
    const net = y.network();
    const kaikki = y.alueet();
    // Yhdistetyt kohteet alueittain. Segmentti, jonka aluetiedostoa ei ole puhelimessa, jää pois eikä kuittaudu.
    // Tallennus kuittaa vain viedyt alueet: niiden rivit, joiden loppuaika on enintään raja. Valitsematta
    // jätetyn alueen rivit tulevat seuraavaan vientiin.
    const alueelliset = (await y.store().getAll()).map((rivi) => ({ rivi, alue: segmentinAlue(net, rivi.start.node, rivi.end.node, rivi.mode) }));
    const puuttuvat = alueelliset.filter((r) => r.alue === null && r.rivi.end.timestamp <= raja).length;
    const rivit = vietavatRivit(alueelliset, rajat, raja).map((r) => r.rivi);
    if (!rivit.length) return y.status(() => t('vienti.eiUusia'));
    const yhdistetty = yhdistaVientiin(rivit, 0);
    const kohteet = yhdistetty.rivit.flatMap((r) => {
      const alue = segmentinAlue(net, r.startNode, r.endNode, r.mode);
      const coords = segmentCoordinates(net, r.startNode, r.endNode, r.mode);
      return alue && coords && kaikki.has(alue) ? [{ alue, kohde: vientiKohde(r, coords) }] : [];
    });
    const sijainti = await nykyinenSijainti(y);
    // Ilman sijaintia vienti avautuu silti, mutta nykyistä aluetta ei tunneta eikä sitä jätetä pois.
    const nykyiset = new Set(sijainti ? lahialueet(sijainti[0], sijainti[1], kaikki.values(), 0) : []);
    const valinnat = await tallennetutValinnat();
    const alueet = [...new Set(kohteet.map((k) => k.alue))];
    // Nykyinen alue on aina valitsematta, kunnes käyttäjä klikkaa sen tässä viennissä mukaan.
    const valittu = new Map(alueet.map((n) => [n, nykyiset.has(n) ? false : (valinnat[n] ?? true)]));
    const map = y.map();

    const piirra = () => {
      const mukana = kohteet.filter((k) => valittu.get(k.alue)).map((k) => k.kohde);
      map.showVientiAlueet(
        alueet.map((n) => ({ feature: kaikki.get(n)!.feature, valittu: valittu.get(n)! })),
        async (n) => {
          if (!valittu.has(n)) return;
          valittu.set(n, !valittu.get(n));
          valinnat[n] = valittu.get(n)!;
          await Preferences.set({ key: VALINNAT_KEY, value: JSON.stringify(valinnat) });
          piirra();
        },
      );
      // Esikatselu piirtää samat kohteet kuin tiedostoon tulee.
      map.showViivat(esikatseluViivat(mukana));
      maara.textContent = t('vienti.maara', { kohteet: mukana.length });
      tallennaNappi.disabled = !mukana.length;
      return mukana;
    };
    piirra();
    const selitykset = [
      puuttuvat ? t('vienti.pois', { maara: puuttuvat }) : '',
      yhdistetty.hitaita ? t('vienti.hitaat', { maara: yhdistetty.hitaita }) : '',
      sijainti ? '' : t('vienti.sijaintiaEiSaatu'),
    ].filter(Boolean);
    pois.hidden = !selitykset.length;
    pois.textContent = selitykset.join(' ');
    paneeli.hidden = false;

    sulje = async () => {
      sulje = null;
      paneeli.hidden = true;
      map.showVientiAlueet(null);
      await y.lopetus();
    };
    tallennaNappi.onclick = async () => {
      const mukana = piirra();
      if (!mukana.length) return;
      if (!(await tallennuslupa())) return y.status(() => t('vienti.eiLupaa'), true);
      try {
        const polku = await tallenna(JSON.stringify({ type: 'FeatureCollection', features: mukana }));
        const viedyt = alueet.filter((n) => valittu.get(n));
        await Preferences.set({ key: RAJAT_KEY, value: JSON.stringify(kuittaa(rajat, viedyt, raja)) });
        await Preferences.remove({ key: EDELLINEN_KEY });
        await sulje?.();
        y.status(() => t('vienti.tallennettu', { polku }));
        window.open(LATAUSSIVU, '_blank');
      } catch (e) {
        y.status(() => t('vienti.tallennusEpaonnistui', { virhe: (e as Error).message }), true);
      }
    };
  };

  $('vienti-nappi').addEventListener('click', () => void avaa().catch((e) => y.status((e as Error).message, true)));
  $('vienti-peru').addEventListener('click', () => void sulje?.());
}
