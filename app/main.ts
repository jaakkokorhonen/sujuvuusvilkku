// Sujuvuusvilkku: käyttöliittymä, joka yhdistää ytimen ja laitekerroksen.
//
// Tallennetaan vain tunnistetut tieosuudet, ei matkoja. Käyttäjä kytkee
// tallennuksen kerran päälle, ja se pysyy päällä, myös sovelluksen
// uudelleenkäynnistyksen yli, kunnes käyttäjä kytkee sen pois.
import { Capacitor } from '@capacitor/core';
import {
  computeFluency,
  createStore,
  MIN_FLUENCY_LENGTH_M,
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
  { mode: 'foot', label: 'Kävely' },
  { mode: 'bicycle', label: 'Pyöräily' },
  { mode: 'car', label: 'Autoilu' },
];
const DEFAULT_CENTER: [number, number] = [24.94, 60.17];
/** Tallennuksen tila säilyy sovelluksen uudelleenkäynnistyksen yli. */
const RECORDING_KEY = 'tallennus';

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const kmh = (mps: number) => Math.round(mps * 36) / 10;

let store: Store;
let network: CompactNetwork;
let selectedMode: Mode = 'bicycle';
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
  $('tallennus').textContent = 'Lopeta tallennus';
  setModeButtonsDisabled(true);
  status(`${MODES.find((m) => m.mode === selectedMode)!.label}: tallennus päällä.`);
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
  $('tallennus').textContent = 'Aloita tallennus';
  setModeButtonsDisabled(false);
  status('Tallennus pois päältä.');
  await showFluency();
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
  const traversals = await store.traversals();
  const lines = MODES.flatMap(({ mode }) =>
    [...computeFluency(traversals, mode)].map(([wayId, e]) => ({ wayId, mode, speedKmh: kmh(e.meanSpeedMps), count: e.count })),
  );
  map.show(lines, network);
  const counts = MODES.map(({ mode, label }) => `${label} ${lines.filter((l) => l.mode === mode).length}`).join(', ');
  $('nakyma').textContent = `Oma sujuvuus: ${counts} tieosuutta`;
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
    const line = mode === 'foot' ? 'dotted' : style.dash ? 'dashed' : 'solid';
    return `<span><span class="viiva" style="border-top-style:${line}"></span>${style.label}</span>`;
  }).join('');
  $('selite').innerHTML =
    `<div class="asteikko-otsikko">Nopeus, km/h</div>` +
    `<div class="asteikko" style="background:linear-gradient(to right, ${gradient})"></div>` +
    `<div class="merkit">${ticks}</div>` +
    `<div class="kulkutavat">${modes}</div>`;
  $('lyhyet').textContent = `Alle ${MIN_FLUENCY_LENGTH_M} metrin tieosuudet eivät kerry sujuvuuskarttaan.`;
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
  map = await createMap($('kartta'), DEFAULT_CENTER);
  if (!map.hasBase) $('nakyma').textContent = 'Pohjakarttaa ei ole asennettu';

  button.disabled = false;
  button.addEventListener('click', () => (recorder ? stopRecording() : startRecording()));
  $('sujuvuus').addEventListener('click', showFluency);
  $('asetukset').addEventListener('click', () => openLocationSettings().catch(() => status('Asetuksia ei voitu avata.', true)));
  $('poista-kaikki').addEventListener('click', () =>
    confirmAction('Poistetaanko kaikki tallennetut tieosuudet? Poistoa ei voi perua.', async () => {
      await store.deleteAll();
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
