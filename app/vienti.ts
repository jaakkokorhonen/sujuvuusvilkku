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

/** Edellisen viennin aika millisekunteina. Vienti ottaa rivit, joiden end_timestamp on sitä myöhempi. */
const EDELLINEN_KEY = 'vienti.edellinen';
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
    const edellinen = Number((await Preferences.get({ key: EDELLINEN_KEY })).value ?? 0);
    // Raja kiinnitetään ennen lukua, jotta paneelin ollessa auki valmistuvat segmentit tulevat seuraavaan vientiin.
    // Jakso tallentaa segmenttinsä vasta valmistuessaan. Raja asetetaan vanhimman tallentamattoman segmentin
    // loppuajan alle, jotta myöhemmin tallentuva jakso tulee seuraavaan vientiin. Codexin katselmointi 7.12.2026.
    const odottava = y.vanhinTallentamaton();
    const raja = Math.max(edellinen, odottava === undefined ? Date.now() : Math.min(Date.now(), odottava - 1));
    const net = y.network();
    const kaikki = y.alueet();
    // Yhdistetyt kohteet alueittain. Segmentti, jonka aluetiedostoa ei ole puhelimessa, jää pois.
    // Raja kuittaa kaikki rivit, joiden loppuaika on enintään raja. Sitä uudemmat rivit tulevat seuraavaan
    // vientiin, joten sama rivi ei tule kahteen vientiin. Aluevalinta ei vaikuta kuittaukseen: valitsematta
    // jätetyn alueen rivit kuitataan samalla, kuten ennenkin.
    const rivit = (await y.store().getAll()).filter((r) => r.end.timestamp > edellinen && r.end.timestamp <= raja);
    if (!rivit.length) return y.status(() => t('vienti.eiUusia'));
    const puuttuvat = rivit.filter((r) => segmentinAlue(net, r.start.node, r.end.node, r.mode) === null).length;
    const yhdistetty = yhdistaVientiin(rivit, edellinen);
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
      map.showViivat(mukana.map((f) => ({ ...f, properties: { ...f.properties, speedKmh: f.properties.average_speed * 3.6 } })));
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
        await Preferences.set({ key: EDELLINEN_KEY, value: String(raja) });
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
