// Sujuvuusvilkku: käyttöliittymä, joka yhdistää ytimen ja laitekerroksen.
//
// Tallennetaan vain tunnistetut tieosuudet, ei matkoja. Käyttäjä kytkee
// tallennuksen kerran päälle, ja se pysyy päällä, myös sovelluksen
// uudelleenkäynnistyksen yli, kunnes käyttäjä kytkee sen pois.
import { Capacitor } from '@capacitor/core';
import {
  computeFluency,
  createStore,
  startRecorder,
  type CompactNetwork,
  type Mode,
  type Recorder,
  type Store,
} from '../src/index';
import { watchLocation, openLocationSettings } from './location';
import { createMap, MODE_STYLE, scalePosition, SPEED_SCALE } from './map';
import { loadNetwork } from './network';
import { createSqliteStore } from './sqlite-store';
import './style.css';

const MODES: { mode: Mode; label: string }[] = [
  { mode: 'walk', label: 'Kävely' },
  { mode: 'bicycle', label: 'Pyöräily' },
  { mode: 'car', label: 'Autoilu' },
];
/** Tallennuksen tila säilyy sovelluksen uudelleenkäynnistyksen yli. */
const RECORDING_KEY = 'tallennus';

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const kmh = (mps: number) => Math.round(mps * 36) / 10;

let store: Store;
let network: CompactNetwork;
let selectedMode: Mode = 'walk';
let recorder: Recorder | null = null;
let stopWatching: (() => Promise<void>) | null = null;
let map: Awaited<ReturnType<typeof createMap>>;

function status(text: string, isError = false) {
  const el = $('tila');
  el.textContent = text;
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

function savedRecordingMode(): Mode | null {
  try {
    const m = localStorage.getItem(RECORDING_KEY);
    return MODES.some((x) => x.mode === m) ? (m as Mode) : null;
  } catch {
    return null;
  }
}

async function startRecording() {
  const rec = startRecorder(store, network, selectedMode);
  recorder = rec;
  saveRecordingState(true);
  setRecordingUi(true);
  status(`${MODES.find((m) => m.mode === selectedMode)!.label}: Tallennus päällä`);
  let queue = Promise.resolve();
  try {
    stopWatching = await watchLocation(
      (fix) => {
        // Pisteet käsitellään järjestyksessä, koska tallennus on asynkronista.
        queue = queue.then(() => rec.push(fix)).catch((e) => status((e as Error).message, true));
      },
      (message) => status(message, true),
    );
  } catch (e) {
    status(`Sijaintia ei saatu: ${(e as Error).message}`, true);
    await stopRecording();
  }
}

async function stopRecording() {
  if (stopWatching) await stopWatching();
  stopWatching = null;
  recorder?.stop();
  recorder = null;
  saveRecordingState(false);
  setRecordingUi(false);
  status('Tallennus pois päältä.');
  await showFluency();
}

/** Tallennuspainike: punainen piste ja teksti "Tallennus päällä", kun tallennus on käynnissä. */
function setRecordingUi(on: boolean) {
  const b = $('tallennus');
  b.classList.toggle('paalla', on);
  b.setAttribute('aria-label', on ? 'Tallennus päällä, lopeta tallennus' : 'Aloita tallennus');
  $('tallennus-teksti').textContent = on ? 'Tallennus päällä' : 'Aloita tallennus';
  setModeButtonsDisabled(on);
}

function setModeButtonsDisabled(disabled: boolean) {
  for (const b of document.querySelectorAll<HTMLButtonElement>('#kulkutapa button')) b.disabled = disabled;
}

function renderModes() {
  $('kulkutapa').replaceChildren(
    ...MODES.map(({ mode, label }) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.textContent = label;
      b.setAttribute('aria-pressed', String(mode === selectedMode));
      b.addEventListener('click', () => {
        selectedMode = mode;
        renderModes();
      });
      return b;
    }),
  );
}

async function showFluency() {
  // Kaikki kulkutavat samalla kartalla. Käyttäjän päätös 4.12.2026:
  // "ei vaan näytetään itsellä oleva data kaikista liikkumistavoista".
  const segments = await store.getAll();
  const lines = MODES.flatMap(({ mode }) =>
    computeFluency(segments, mode).map(({ startNode, endNode, entry }) => ({ startNode, endNode, mode, speedKmh: kmh(entry.speed), count: entry.count })),
  );
  map.show(lines, network);
  const counts = MODES.map(({ mode, label }) => `${label} ${lines.filter((l) => l.mode === mode).length}`).join(', ');
  $('nakyma').textContent = `${counts} segmenttiä`;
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
    const line = mode === 'walk' ? 'dotted' : style.dash ? 'dashed' : 'solid';
    return `<span><span class="viiva" style="border-top-style:${line}"></span>${style.label}</span>`;
  }).join('');
  $('selite').innerHTML =
    `<div class="asteikko-otsikko">Nopeus, km/h</div>` +
    `<div class="asteikko" style="background:linear-gradient(to right, ${gradient})"></div>` +
    `<div class="merkit">${ticks}</div>` +
    `<div class="kulkutavat">${modes}</div>`;
}

/** Yläpalkin valikko (⋮): avautuu painikkeesta, sulkeutuu valinnasta, Escistä tai ohi napautuksesta. */
function setupMenu() {
  const btn = $('valikko-nappi');
  const list = $('valikko');
  const setOpen = (open: boolean) => {
    list.hidden = !open;
    btn.setAttribute('aria-expanded', String(open));
  };
  btn.addEventListener('click', (e) => {
    e.stopPropagation();
    setOpen(list.hidden === true);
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
  renderLegend();
  const saved = savedRecordingMode();
  if (saved) selectedMode = saved;
  renderModes();
  // Tallennuspainike on pois käytöstä, kunnes tieverkko on ladattu.
  const button = $<HTMLButtonElement>('tallennus');
  button.disabled = true;
  status('Ladataan tieverkkoa…');
  const net = await loadNetwork((text) => status(text));
  if (!net) {
    status('Tieverkkoa ei löytynyt.', true);
    $<HTMLButtonElement>('tallennus').disabled = true;
    return;
  }
  network = net;
  store = Capacitor.isNativePlatform() ? await createSqliteStore() : createStore();
  map = await createMap($('kartta'));
  if (!map.hasBase) $('nakyma').textContent = 'Pohjakarttaa ei ole asennettu';

  button.disabled = false;
  button.addEventListener('click', () => (recorder ? stopRecording() : startRecording()));
  setupMenu();
  $('asetukset').addEventListener('click', () => openLocationSettings().catch(() => status('Asetuksia ei voitu avata.', true)));
  $('poista-kaikki').addEventListener('click', () =>
    confirmAction('Poistetaanko kaikki tallennetut tieosuudet? Poistoa ei voi perua.', async () => {
      await store.clear();
      await showFluency();
      status('Kaikki data poistettu.');
    }),
  );
  await showFluency();
  // Tallennus jatkuu, jos se oli päällä, kun sovellus viimeksi suljettiin.
  if (saved) await startRecording();
  else status('Valmis.');
}

main().catch((e) => status(`Käynnistys epäonnistui: ${(e as Error).message}`, true));
