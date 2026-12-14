// Sujuvuusvilkku: käyttöliittymä, joka yhdistää ytimen ja laitekerroksen.
//
// Tallennetaan vain tunnistetut segmentit, ei matkoja. Käyttäjä kytkee
// tallennuksen kerran päälle, ja se pysyy päällä, myös sovelluksen
// uudelleenkäynnistyksen yli, kunnes käyttäjä kytkee sen pois.
import { Capacitor, type PluginListenerHandle } from '@capacitor/core';
import {
  computeFluency,
  createStore,
  startRecorder,
  type CompactNetwork,
  type Fix,
  type Mode,
  type Recorder,
  type Store,
} from '../src/index';
import { watchLocation, openLocationSettings, updateNotification } from './location';
import { createMap, MODE_STYLE, scalePosition, SPEED_SCALE } from './map';
import { loadNetwork, type AlueTiedosto } from './network';
import { alueRivi, lahialueet, loadAlueet, parsePostinumerot, savePostinumerot, savedPostinumerot, type Alue } from './postinumerot';
import { puuttuvat, synkronoi, tiedosto } from './alueet';
import { createSqliteStore } from './sqlite-store';
import { Preferences } from '@capacitor/preferences';
import { renderLaheisyys } from './laheisyys';
import { parseView, VIEW_KEY, VIEWS, type View } from './raakadata-asetukset';
import { Raakadata, setDashcam, storeFused, renderLatest, renderLog, setupRaakadataDialog, startCollection, stopCollection, storeModeSwitch, paivitaOngelmat } from './raakadata';
import { naytaSegmentti, setNopeusnaytto, setNopeusrajoitukset } from './nopeusnaytto';
import { alustaKieli, kieliMuuttui, KIELET, nykyinenKieli, t, valitseKieli } from './kieli';
import { setupVienti } from './vienti';
import './style.css';

const MODES: { mode: Mode }[] = [{ mode: 'walk' }, { mode: 'running' }, { mode: 'bicycle' }, { mode: 'car' }];
/** Paikallaan-tila, issue 27: viides painike ensimmäisenä vasemmalla. Ei kulkutapa, joten segmenttejä ei tallennu. */
type Choice = Mode | 'still';
const BUTTONS: { mode: Choice }[] = [{ mode: 'still' }, ...MODES];
/** Tallennuksen tila säilyy sovelluksen uudelleenkäynnistyksen yli. */
const RECORDING_KEY = 'tallennus';

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const kmh = (mps: number) => Math.round(mps * 36) / 10;

let store: Store;
let network: CompactNetwork;
let selectedMode: Choice = 'walk';
/** Tallennus päällä. Paikallaan recorder on null, mutta tallennus on päällä. */
let recording = false;
let recorder: Recorder | null = null;
let stopWatching: (() => Promise<void>) | null = null;
let map: Awaited<ReturnType<typeof createMap>>;

// Odottava automaattipäivitys voittaa muut tilaviestit, jotta esim. tieverkon lataus ei peitä sitä.
let updateStatus = '';

// Käännetty viesti annetaan funktiona, jotta kielenvaihto voi kirjoittaa sen uudelleen uudella kielellä.
// Poikkeuksen viesti annetaan tekstinä, koska sille ei ole käännöstä.
let viimeTila: { text: string | (() => string); isError: boolean } = { text: '', isError: false };

function status(text: string | (() => string), isError = false) {
  viimeTila = { text, isError };
  const el = $('tila');
  el.textContent = updateStatus && !isError ? updateStatus : typeof text === 'function' ? text() : text;
  el.classList.toggle('virhe', isError);
}

function saveRecordingState(on: boolean) {
  try {
    if (on) localStorage.setItem(RECORDING_KEY, selectedMode);
    else localStorage.removeItem(RECORDING_KEY);
  } catch {
    // Tila jää muistamatta, mutta tallennus toimii.
  }
}

function savedRecordingMode(): Choice | null {
  try {
    const m = localStorage.getItem(RECORDING_KEY);
    return BUTTONS.some((x) => x.mode === m) ? (m as Choice) : null;
  } catch {
    return null;
  }
}

/** Sijaintipisteet ja kulkutavan vaihto käsitellään yhdessä jonossa, jotta ne tapahtuvat järjestyksessä. */
let queue: Promise<unknown> = Promise.resolve();

/** Paikallaan tallenninta ei ajeta. */
const newRecorder = (mode: Choice) =>
  mode === 'still'
    ? null
    : startRecorder(store, network, mode, (segment) => {
        void naytaSegmentti(segment);
        // Rajakatkaisu antaa postinumeroalueen rajasolmulle negatiivisen tunnisteen, tieverkko/src/alueet.rs.
        // Rajan ylitys käynnistää alueiden tarkistuksen kaikissa kulkutavoissa, päätös 7.12.2026.
        if (segment.start.node.startsWith('-') || segment.end.node.startsWith('-')) tarkistaSijainnista();
      });

async function startRecording() {
  recording = true;
  recorder = newRecorder(selectedMode);
  saveRecordingState(true);
  setRecordingUi(true);
  // Tallennuksen tila näkyy otsikkorivin punaisena pisteenä ja kulkutapa alareunassa.
  status('');
  try {
    stopWatching = await watchLocation(
      (fix, location) => {
        viimeSijainti = location;
        // Issue 27: paikallaan GPS-pisteitä ei kirjoiteta eikä anneta tallentimelle.
        if (selectedMode === 'still') return;
        // Raakadata: piste tauluun fused, jos lähde on valittu. Segmenttien tallennus ei riipu tästä.
        storeFused(location).catch((e) => console.error('fused', e));
        // Pisteet käsitellään järjestyksessä, koska tallennus on asynkronista.
        queue = queue.then(() => recorder?.push(fix)).catch((e) => status((e as Error).message, true));
      },
      (message) => status(message, true),
    );
    await refreshNotification();
    if (Capacitor.isNativePlatform()) transitionListener = await Raakadata.addListener('activity_transition', onActivityTransition);
    try {
      await startCollection();
      await setPaikalla();
      // Issue 24: tallennus alkaa autoilulla, joten kamera käynnistyy. Luvat kysytään keruun käynnistyksessä.
      setDashcam(selectedMode === 'car');
      setNopeusnaytto(selectedMode === 'car');
    } catch (e) {
      status(() => t('tila.keruuEiKaynnistynyt', { virhe: (e as Error).message }), true);
    }
  } catch (e) {
    status(() => t('tila.sijaintiaEiSaatu', { virhe: (e as Error).message }), true);
    await stopRecording(`sijaintia ei saatu: ${(e as Error).message}`);
  }
}

async function stopRecording(syy: string) {
  if (stopWatching) await stopWatching();
  stopWatching = null;
  await transitionListener?.remove();
  transitionListener = null;
  recognized = null;
  if ($('tila').textContent === t(STILL_TEXT)) status('');
  renderModes();
  setDashcam(false);
  setNopeusnaytto(false);
  await stopCollection(syy);
  // Odotetaan jonossa olevat pisteet ennen tallennuksen lopettamista.
  await queue;
  await recorder?.stop();
  recorder = null;
  recording = false;
  saveRecordingState(false);
  setRecordingUi(false);
  status(() => t('tila.tallennusPois'));
  await showFluency();
}

/** Valikon tallennuskohta ja yläpalkin punainen piste "Tallennus päällä". */
function setRecordingUi(on: boolean) {
  // Sama punainen pallo kuin otsikkorivin tallennuksen tilassa.
  const dot = document.createElement('span');
  dot.className = 'tallennus-piste';
  dot.setAttribute('aria-hidden', 'true');
  $('tallennus').replaceChildren(dot, t(on ? 'valikko.lopeta' : 'valikko.aloita'));
  $('tallennus-tila').hidden = !on;
}

let setMenuOpen: (open: boolean, focusFirst?: boolean) => void = () => {};

/** Kun tallennus ei ole päällä, valikko avautuu sovellusta avattaessa ja siihen palattaessa. */
function openMenuIfIdle() {
  if (!recording) setMenuOpen(true, true);
}

function renderModes() {
  $('kulkutapa').replaceChildren(
    ...BUTTONS.map(({ mode }) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.textContent = t(`kulkutapa.${mode}`);
      b.setAttribute('aria-pressed', String(mode === selectedMode));
      if (mode === recognized) {
        b.classList.add('tunnistettu');
        b.setAttribute('aria-description', t('kulkutapa.tunnistettu'));
      }
      b.addEventListener('click', () => {
        if (mode !== selectedMode) switchMode(mode, 'user');
      });
      return b;
    }),
  );
}

/**
 * Kulkutavan vaihto tallennuksen aikana: uusi tallennus uudella kulkutavalla.
 * Vanha tallennus tallentaa keskeneräisen jaksonsa vanhalla kulkutavalla.
 * Sama kulkutapa tallentaa keskeneräisen jakson ja jatkaa samalla kulkutavalla.
 */
/** Natiivi keruu ei kirjoita taulua location paikallaan, issue 27. */
const setPaikalla = () => (Capacitor.isNativePlatform() ? Raakadata.paikalla({ paikalla: selectedMode === 'still' }).catch(() => undefined) : Promise.resolve());

function switchMode(mode: Choice, source?: 'user' | 'activity_recognition') {
  // Issue 20: kulkutavan vaihdot tallennetaan tekijän kanssa. Saman kulkutavan uudelleenkäynnistys ei ole vaihto.
  if (source && mode !== selectedMode) void storeModeSwitch(mode, source).catch(() => undefined);
  selectedMode = mode;
  renderModes();
  // Issue 24: kojelautakamera autoilun ajan.
  if (recording) setDashcam(selectedMode === 'car');
  if (recording) setNopeusnaytto(selectedMode === 'car');
  // Kulkutavan vaihto käynnistää alueiden tarkistuksen, päätös 7.12.2026.
  if (recording) tarkistaSijainnista();
  if (recording) {
    void setPaikalla();
    // Tallennin luetaan vasta jonossa. Muuten kaksi peräkkäistä vaihtoa pysäyttäisi saman vanhan tallentimen,
    // ja välissä luodun tallentimen jakso jäisi tallentamatta. Issue 4.
    queue = queue
      .then(async () => {
        const old = recorder;
        await old?.stop();
        recorder = newRecorder(mode);
        saveRecordingState(true);
        status('');
        // Paikallaan kartta näyttää keskeneräisen jakson tallennuksen jälkeen tuloksen lopullisena.
        if (mode === 'still') await showFluency();
      })
      .catch((e) => status((e as Error).message, true));
  }
}

/** Activity Recognitionin tyypit kulkutavoiksi, tietomalli.md. STILL (3) ei ole kulkutapa. */
const ACTIVITY_MODE: Record<number, Mode> = { 0: 'car', 1: 'bicycle', 7: 'walk', 8: 'running' };
const STILL = 3;
const ENTER = 0;
const EXIT = 1;
/** Puhelimen tunnistama kulkutapa. Pieni piste painikkeen alareunassa, paikallaan ei pistettä. */
let recognized: Mode | null = null;
const STILL_TEXT = 'tila.paikallaan';
let transitionListener: PluginListenerHandle | null = null;

/** Puhelimen tunnistus vaihtaa kulkutavan kuten painike. EXIT tai STILL tallentaa keskeneräisen jakson. */
function onActivityTransition(e: { activityType: number; transitionType: number }) {
  if (!recording) return;
  const mode = ACTIVITY_MODE[e.activityType];
  if (e.transitionType === ENTER) {
    if (e.activityType === STILL) {
      recognized = null;
      // Issue 27: tunnistus valitsee Paikalla-painikkeen.
      if (selectedMode !== 'still') switchMode('still', 'activity_recognition');
      // switchMode tyhjentää tilarivin jonossa, joten teksti asetetaan sen jälkeen.
      queue = queue.then(() => {
        if (recognized === null) status(() => t(STILL_TEXT));
      });
      return;
    }
    if (!mode) return;
    recognized = mode;
    if ($('tila').textContent === t(STILL_TEXT)) status('');
    // Saman kulkutavan ENTER ei tee mitään, kuten saman painikkeen painallus.
    if (mode !== selectedMode) switchMode(mode, 'activity_recognition');
    else renderModes();
  } else if (e.transitionType === EXIT && mode === selectedMode) {
    switchMode(selectedMode);
  }
}

async function fluencyLines() {
  const segments = await store.getAll();
  return MODES.flatMap(({ mode }) =>
    computeFluency(segments, mode).map(({ startNode, endNode, entry }) => ({ startNode, endNode, mode, speedKmh: kmh(entry.speed), count: entry.count })),
  );
}

// Esimerkiksi "Kävely 0, Pyöräily 0, Autoilu 0 segmenttiä".
function countsText(lines: Awaited<ReturnType<typeof fluencyLines>>) {
  return t('segmentit.maarat', { maarat: MODES.map(({ mode }) => `${t(`kulkutapa.${mode}`)} ${lines.filter((l) => l.mode === mode).length}`).join(', ') });
}

// Tallennuksen ilmoitus näyttää samat segmenttimäärät kuin näkymä.
async function refreshNotification(lines?: Awaited<ReturnType<typeof fluencyLines>>) {
  if (!stopWatching && !recorder) return;
  await updateNotification(countsText(lines ?? (await fluencyLines()))).catch(() => undefined);
}

async function showFluency() {
  // Kaikki kulkutavat samalla kartalla, ja kartalla näytetään oma data kaikista liikkumistavoista.
  // Päätös 4.12.2026, kayttajapolut.md, osio Oman sujuvuuden katselu.
  const lines = await fluencyLines();
  map.show(lines, network);
  $('nakyma').textContent = countsText(lines);
  await refreshNotification(lines);
}

function confirmAction(question: string, action: () => Promise<void>) {
  const dlg = $<HTMLDialogElement>('vahvistus');
  $('vahvistus-teksti').textContent = question;
  const yes = $('vahvistus-kylla');
  const handler = async () => {
    yes.removeEventListener('click', handler);
    dlg.close();
    await action();
  };
  yes.addEventListener('click', handler);
  dlg.addEventListener('close', () => yes.removeEventListener('click', handler), { once: true });
  dlg.showModal();
}

function renderLegend() {
  const gradient = SPEED_SCALE.map((s) => `${s.color} ${scalePosition(s.kmh).toFixed(1)}%`).join(', ');
  const ticks = SPEED_SCALE.map(
    (s, i) => `<span class="merkki${i % 2 ? ' ala' : ''}" style="left:${scalePosition(s.kmh).toFixed(1)}%">${s.kmh}</span>`,
  ).join('');
  const modes = MODES.map(({ mode }) => {
    const style = MODE_STYLE[mode];
    if (style.dash?.includes(0) && style.round && style.dash.length > 2) {
      // CSS-reunaviivalla ei saa viiva-pistettä, joten viiva-pisteen selitemerkki on SVG samalla dasharraylla (leveys 3 px).
      const dash = style.dash!.map((d) => d * 3).join(' ');
      return `<span><svg class="viiva-kuva" width="24" height="6" aria-hidden="true"><line x1="1.5" y1="3" x2="22.5" y2="3" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-dasharray="${dash}"/></svg>${t(`kulkutapa.${mode}`)}</span>`;
    }
    const line = mode === 'walk' ? 'dotted' : style.dash ? 'dashed' : 'solid';
    return `<span><span class="viiva" style="border-top-style:${line}"></span>${t(`kulkutapa.${mode}`)}</span>`;
  }).join('');
  $('selite').innerHTML =
    `<div class="asteikko-otsikko">${t('selite.nopeus')}</div>` +
    `<div class="asteikko" style="background:linear-gradient(to right, ${gradient})"></div>` +
    `<div class="merkit">${ticks}</div>` +
    `<div class="kulkutavat">${modes}</div>`;
}

/** Versio ja päivityksen tila valikon alareunaan, esim. "Versio 0.1.0-testi.1 · päivitys ladattu". */
async function showVersion() {
  if (!Capacitor.isNativePlatform()) return;
  const { versionName, status } = await Raakadata.paivitys();
  const versio = t('valikko.versio', { versio: versionName });
  $('versio').textContent = status ? `${versio} · ${status}` : versio;
}

/**
 * Lukee valittujen alueiden tieverkon ja pohjakartat puhelimessa olevista tiedostoista, issue 29.
 * Sovelluksen avaus ei lataa mitään, päätös 7.12.2026.
 */
async function loadSelectedAreas(alueet: Alue[]) {
  const numerot = alueet.map((a) => a.postiAlue);
  const dbs: AlueTiedosto[] = [];
  const pohjakartat: { postinumero: string; bytes: Uint8Array }[] = [];
  for (const n of numerot) {
    const db = await tiedosto(n, '.db');
    const pm = await tiedosto(n, '.pmtiles');
    if (db) dbs.push({ postinumero: n, bytes: db });
    if (pm) pohjakartat.push({ postinumero: n, bytes: pm });
  }
  const net = await loadNetwork(dbs, (text) => status(text));
  setNopeusrajoitukset(dbs.map((d) => d.bytes));
  return { net, pohjakartat };
}

let kaikkiAlueet: Map<string, Alue>;

/**
 * Tallentaa valinnan, lataa alueet ja ottaa uuden tieverkon käyttöön, issue 29.
 * Käynnissä oleva tallennus jatkuu uudella tieverkolla kuten kulkutavan vaihdossa.
 */
async function applySelection(numerot: string[], paivitettavat = numerot) {
  await savePostinumerot(numerot);
  const alueet = numerot.map((n) => kaikkiAlueet.get(n)!);
  // Valinnan tallennus lataa alueet, joilla ei ole nykyisen version tiedostoa. Lähialueen tarkistus
  // päivittää vain lähialueet, ja muut valitut alueet ladataan vain, jos niiltä puuttuu tiedosto. Päätökset 7.12.2026.
  const virheet = await synkronoi(numerot, paivitettavat, (n) => status(() => t('tila.ladataanAluetta', { numero: n })));
  const { net, pohjakartat } = await loadSelectedAreas(alueet);
  network = net;
  map.showPohjakartat(pohjakartat);
  if (recorder) {
    queue = queue
      .then(async () => {
        const old = recorder;
        if (!old) return;
        await old.stop();
        recorder = newRecorder(selectedMode);
      })
      .catch((e) => status((e as Error).message, true));
    await queue;
  }
  await showFluency();
  showAlueet(alueet);
  if (virheet.length) status(() => t('tila.latausEpaonnistui', { numerot: virheet.join(', ') }), true);
  else status(() => (alueet.length ? t('tila.alueetLadattu', { numerot: numerot.join(', ') }) : t('tila.valitseAlueet')));
}

let lahiLataus = false;
/** Tallennuksen viimeisin sijainti alueiden tarkistusta varten. */
let viimeSijainti: { longitude: number; latitude: number } | null = null;

const tarkistaSijainnista = () => {
  if (viimeSijainti) void tarkistaAlueet(viimeSijainti.longitude, viimeSijainti.latitude).catch((e) => status((e as Error).message, true));
};

/**
 * Lataa nykyisen alueen ja alueet, joiden rajasta sijainti on alle 1 km, jos niiltä puuttuu sovelluksen
 * nykyisen version tiedosto, issue 29. Kulkutavan vaihto ja rajasolmu käynnistävät tarkistuksen,
 * päätökset 6.12. ja 7.12.2026, kayttotapaukset.md, kohdat Lähialueen automaattinen lataus ja
 * Alueiden päivitys. Ladattu alue lisätään valintaan, ja muita valittuja alueita ei päivitetä.
 */
async function tarkistaAlueet(lon: number, lat: number) {
  if (lahiLataus || !kaikkiAlueet) return;
  lahiLataus = true;
  try {
    const lahella = await puuttuvat(lahialueet(lon, lat, kaikkiAlueet.values(), 1));
    if (!lahella.length) return;
    const valitut = await savedPostinumerot();
    const virheet = await synkronoi([...new Set([...valitut, ...lahella])], lahella, (n) => status(() => t('tila.ladataanAluetta', { numero: n })));
    // Lataamaton alue lisätään valintaan vasta onnistuneen latauksen jälkeen. Epäonnistunut yritetään uudelleen seuraavassa tarkistuksessa.
    const lisattavat = lahella.filter((n) => !virheet.includes(n) && !valitut.includes(n));
    if (virheet.length) status(() => t('tila.latausEpaonnistui', { numerot: virheet.join(', ') }), true);
    if (lisattavat.length || virheet.length < lahella.length) await applySelection([...valitut, ...lisattavat], lahella);
  } finally {
    lahiLataus = false;
  }
}

function showAlueet(alueet: Alue[]) {
  if (!alueet.length) return map.showAlueet([], null);
  const b = alueet.reduce<[number, number, number, number]>(
    (acc, a) => [Math.min(acc[0], a.bbox[0]), Math.min(acc[1], a.bbox[1]), Math.max(acc[2], a.bbox[2]), Math.max(acc[3], a.bbox[3])],
    [Infinity, Infinity, -Infinity, -Infinity],
  );
  map.showAlueet(alueet.map((a) => a.feature), b);
}

/** Postinumeroalueet-ikkuna: kentän alle tulevat alueiden nimet, ja tuntematon numero saa virheilmoituksen. */
async function setupPostinumeroDialog() {
  const all = await loadAlueet();
  const dlg = $<HTMLDialogElement>('postinumero-ikkuna');
  const input = $<HTMLInputElement>('postinumerot');
  const list = $('postinumero-alueet');
  const error = $('postinumero-virhe');
  const check = () => {
    const numerot = parsePostinumerot(input.value);
    const tuntemattomat = numerot.filter((n) => !all.has(n));
    list.replaceChildren(
      ...numerot.filter((n) => all.has(n)).map((n) => Object.assign(document.createElement('li'), { textContent: alueRivi(all.get(n)!) })),
    );
    error.hidden = !tuntemattomat.length;
    error.textContent = tuntemattomat.length ? t('postinumero.tuntematon', { numerot: tuntemattomat.join(', ') }) : '';
    return { numerot, ok: !tuntemattomat.length };
  };
  input.addEventListener('input', check);
  $('postinumerot-nappi').addEventListener('click', async () => {
    input.value = (await savedPostinumerot()).join(', ');
    check();
    dlg.showModal();
  });
  $('postinumero-valmis').addEventListener('click', async () => {
    const { numerot, ok } = check();
    if (!ok) return;
    dlg.close();
    await applySelection(numerot);
  });
}

/**
 * Kielivalinta valikosta, issue 12. Kielen nimi näkyy kielellä itsellään, ja valinta vaihtaa tekstit heti.
 * Koodissa rakennetut tekstit piirretään uudelleen. Tilarivin viimeisin viesti jää vanhalle kielelle seuraavaan viestiin asti.
 */
function setupKieli() {
  const dlg = $<HTMLDialogElement>('kieli-ikkuna');
  const form = $('kielet');
  const render = () =>
    form.replaceChildren(
      ...KIELET.map(({ koodi, nimi }) => {
        const b = document.createElement('button');
        b.value = koodi;
        b.lang = koodi;
        b.textContent = nimi;
        b.setAttribute('aria-pressed', String(koodi === nykyinenKieli()));
        return b;
      }),
    );
  $('kieli-nappi').addEventListener('click', () => {
    render();
    dlg.showModal();
  });
  dlg.addEventListener('close', () => {
    const valinta = KIELET.find((k) => k.koodi === dlg.returnValue);
    if (valinta && valinta.koodi !== nykyinenKieli()) void valitseKieli(valinta.koodi);
  });
  kieliMuuttui(() => {
    renderModes();
    renderLegend();
    setRecordingUi(recording);
    void showVersion();
    if (map) void showFluency();
    status(viimeTila.text, viimeTila.isError);
  });
}

/** Yläpalkin valikko (⋮): avautuu painikkeesta, sulkeutuu valinnasta, Escistä tai ohi napautuksesta. */
function setupMenu() {
  const btn = $('valikko-nappi');
  const list = $('valikko');
  const setOpen = (open: boolean, focusFirst = false) => {
    list.hidden = !open;
    btn.setAttribute('aria-expanded', String(open));
    if (open && focusFirst) list.querySelector<HTMLButtonElement>('button:not(:disabled)')?.focus();
  };
  setMenuOpen = setOpen;
  btn.addEventListener('click', (e) => {
    e.stopPropagation();
    setOpen(list.hidden === true);
    if (!list.hidden) void showVersion();
  });
  list.addEventListener('click', () => setOpen(false));
  document.addEventListener('click', (e) => {
    if (!list.hidden && !list.contains(e.target as Node)) setOpen(false);
  });
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && !list.hidden) {
      setOpen(false);
      btn.focus();
    }
  });
}

async function main() {
  await alustaKieli();
  // Tilarivi ei ole kaannaDomin listalla, koska sen viesti vaihtuu. Käynnistysteksti käännetään tässä kerran.
  status(() => t('tila.kaynnistetaan'));
  setupKieli();
  renderLegend();
  void showVersion();
  // Automaattipäivityksen asennus sovelluksen avautuessa näkyy tilarivillä, esim. "Päivitetään versioon 0.1.0-testi.2…".
  if (Capacitor.isNativePlatform()) {
    void Raakadata.addListener('paivitys', ({ status: text, asennetaan }) => {
      if (asennetaan) {
        updateStatus = text;
        status(text);
      } else if (updateStatus) {
        updateStatus = '';
        status('');
      }
    });
  }
  const saved = savedRecordingMode();
  if (saved) selectedMode = saved;
  renderModes();
  // Valikon tallennuskohta on pois käytöstä, kunnes tieverkko on ladattu.
  const button = $<HTMLButtonElement>('tallennus');
  // Painikkeen teksti valitulla kielellä, koska index.html:n teksti on suomeksi.
  setRecordingUi(recording);
  button.disabled = true;
  status(() => t('tila.ladataanTieverkkoa'));
  const kaikki = await loadAlueet();
  kaikkiAlueet = kaikki;
  const valitut = (await savedPostinumerot()).flatMap((n) => kaikki.get(n) ?? []);
  const { net, pohjakartat } = await loadSelectedAreas(valitut);
  network = net;
  store = Capacitor.isNativePlatform() ? await createSqliteStore(() => refreshNotification()) : createStore();
  map = await createMap($('kartta'));
  map.showPohjakartat(pohjakartat);
  if (!valitut.length) status(() => t('tila.valitseAlueet'));

  button.disabled = false;
  button.addEventListener('click', () => (recording ? stopRecording('tallennuspainike') : startRecording()));
  setupMenu();
  await setupPostinumeroDialog();
  setupVienti({
    store: () => store,
    network: () => network,
    map: () => map,
    alueet: () => kaikkiAlueet,
    sijainti: () => viimeSijainti,
    status,
    vanhinTallentamaton: () => recorder?.oldestUnsaved(),
    lopetus: async () => {
      await showFluency();
      showAlueet((await savedPostinumerot()).flatMap((n) => kaikkiAlueet.get(n) ?? []));
    },
  });
  $('asetukset').addEventListener('click', () => openLocationSettings().catch(() => status(() => t('tila.asetuksiaEiAvattu'), true)));
  // Poista segmentit tyhjentää vain taulun segment. Raakadata ja asetukset säilyvät.
  $('poista-segmentit').addEventListener('click', () =>
    confirmAction(t('vahvistus.poistaSegmentit'), async () => {
      await store.clear();
      await showFluency();
      status(() => t('tila.segmentitPoistettu'));
    }),
  );
  await setupRaakadataDialog(() =>
    confirmAction(t('vahvistus.poistaRaakadata'), async () => {
      if (Capacitor.isNativePlatform()) await Raakadata.clear();
      status(() => t('tila.raakadataPoistettu'));
    }),
    (text) => status(text, true),
  );
  // Näkymävalitsin Kartta | Virta | Viimeisimmät | Läheisyys. Valinta säilyy uudelleenkäynnistyksen yli, ja kulkutapapainikkeet
  // näkyvät kaikissa näkymissä. Tietomalli, osio "Raakadata", Näkymät.
  const panes: Record<View, HTMLElement | null> = { Kartta: null, Virta: $('lokinakyma'), Viimeisimmät: $('viimeisimmat'), Läheisyys: $('laheisyys') };
  let view: View = parseView((await Preferences.get({ key: VIEW_KEY })).value);
  const viewButtons = VIEWS.map((v) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.textContent = t(`nakyma.${v}`);
    b.addEventListener('click', () => void showView(v, true));
    return b;
  });
  $('nakymavalitsin').replaceChildren(...viewButtons);
  kieliMuuttui(() => VIEWS.forEach((v, i) => (viewButtons[i].textContent = t(`nakyma.${v}`))));
  // Näkyvyys johdetaan aina muuttujasta view, ja jokainen asynkroninen vaihe tarkistaa sen uudelleen, joten
  // myöhässä valmistuva vanhan valinnan tallennus tai haku ei voi näyttää tai piilottaa väärää osiota.
  const applyView = () => {
    VIEWS.forEach((name, i) => viewButtons[i].setAttribute('aria-pressed', String(name === view)));
    for (const name of VIEWS) if (panes[name]) panes[name]!.hidden = name !== view;
    // Kartan selitteet ja ohjaimet piilotetaan muissa näkymissä CSS:llä.
    $('kartta').parentElement?.classList.toggle('lokissa', view !== 'Kartta');
  };
  const refreshView = async () => {
    const v = view;
    const pane = panes[v];
    if (!pane) return;
    try {
      await (v === 'Virta' ? renderLog(pane) : v === 'Läheisyys' ? renderLaheisyys(pane) : renderLatest(pane));
    } catch (e) {
      status((e as Error).message, true);
    }
    applyView();
  };
  const showView = async (v: View, save: boolean) => {
    view = v;
    applyView();
    if (save) await Preferences.set({ key: VIEW_KEY, value: v });
    if (view !== v) return;
    await refreshView();
  };
  await showView(view, false);
  // Suodattimen muutos näkyy, kun Raakadata-ikkuna suljetaan.
  $('raakadata-ikkuna').addEventListener('close', () => void refreshView());
  await showFluency();
  showAlueet(valitut);
  // Tallennus jatkuu, jos se oli päällä, kun sovellus viimeksi suljettiin.
  if (saved) await startRecording();
  else status(() => t('tila.valmis'));
  openMenuIfIdle();
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState !== 'visible') return;
    openMenuIfIdle();
    paivitaOngelmat().catch((e) => console.error('ongelmat', e));
  });
}

main().catch((e) => status(() => t('tila.kaynnistysEpaonnistui', { virhe: (e as Error).message }), true));
