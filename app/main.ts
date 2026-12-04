// Sujuvuusvilkku: käyttöliittymä, joka yhdistää ytimen ja laitekerroksen.
import { Capacitor } from '@capacitor/core';
import {
  computeFluency,
  createStore,
  MIN_FLUENCY_LENGTH_M,
  recoverUnfinished,
  startSession,
  toGeoJson,
  toGpx,
  type Fix,
  type Graph,
  type Mode,
  type Session,
  type Store,
} from '../src/index';
import { distanceM } from '../src/geo';
import { watchLocation, openLocationSettings } from './location';
import { createMap, MODE_STYLE, scalePosition, SPEED_SCALE } from './map';
import { openNetwork, type NetworkSource } from './network';
import { shareFile } from './share';
import { createSqliteStore } from './sqlite-store';
import './style.css';

const MODES: { mode: Mode; label: string }[] = [
  { mode: 'foot', label: 'Kävely' },
  { mode: 'bicycle', label: 'Pyöräily' },
  { mode: 'car', label: 'Autoilu' },
];
/** Tiet ladataan tältä säteeltä. Kun liikutaan latausalueen reunalle, alue ladataan uudelleen. */
const LOAD_RADIUS_M = 15_000;
const RELOAD_AT_M = 12_000;
const DEFAULT_CENTER: [number, number] = [24.94, 60.17];

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const kmh = (mps: number) => Math.round(mps * 36) / 10;
const fmtTime = (t: number) => new Date(t).toLocaleString('fi-FI', { dateStyle: 'short', timeStyle: 'short' });
const modeLabel = (m: Mode) => MODES.find((x) => x.mode === m)?.label ?? m;

let store: Store;
let network: NetworkSource;
let selectedMode: Mode = 'bicycle';
let session: Session | null = null;
let sessionGraph: Graph | null = null;
let loadCenter: Fix | null = null;
let stopWatching: (() => Promise<void>) | null = null;
let fixCount = 0;
let map: Awaited<ReturnType<typeof createMap>>;

function status(text: string, isError = false) {
  const el = $('tila');
  el.textContent = text;
  el.classList.toggle('virhe', isError);
}

async function graphAround(lon: number, lat: number) {
  return network.around(lon, lat, LOAD_RADIUS_M);
}

/** Aloittaa uuden matkan annetun pisteen ympäristön tieverkolla. */
async function beginSession(first: Fix) {
  sessionGraph = await graphAround(first.lon, first.lat);
  loadCenter = first;
  session = await startSession(store, sessionGraph, selectedMode, first.t);
}

async function onFix(fix: Fix) {
  fixCount += 1;
  $('pisteet').textContent = `${fixCount} sijaintia`;
  if (!session) await beginSession(fix);
  else if (loadCenter && distanceM(fix, loadCenter) > RELOAD_AT_M) {
    // Latausalueen reuna: matka päätetään ja uusi alkaa uudella alueella.
    // Rajan kohdalla keskeneräinen tieosuus jää tallentamatta.
    await session.finish();
    await beginSession(fix);
  }
  const over = await session!.push(fix);
  if (over) {
    await stopRecording(false);
    status('Matka päättyi, koska olit pysähtynyt yli viisi minuuttia.');
  }
}

async function startRecording() {
  fixCount = 0;
  $('tallennus').textContent = 'Lopeta tallennus';
  setModeButtonsDisabled(true);
  status(`${modeLabel(selectedMode)}: tallennus käynnissä. Matkan alku ja loppu eivät tallennu.`);
  let queue = Promise.resolve();
  try {
    stopWatching = await watchLocation(
      (fix) => {
        // Pisteet käsitellään järjestyksessä, koska tallennus on asynkronista.
        queue = queue.then(() => onFix(fix)).catch((e) => status((e as Error).message, true));
      },
      (message) => status(message, true),
    );
  } catch (e) {
    status(`Sijaintia ei saatu: ${(e as Error).message}`, true);
    await stopRecording(true);
  }
}

async function stopRecording(finish = true) {
  if (stopWatching) await stopWatching();
  stopWatching = null;
  if (session && finish) await session.finish();
  session = null;
  loadCenter = null;
  $('tallennus').textContent = 'Aloita tallennus';
  $('pisteet').textContent = '';
  setModeButtonsDisabled(false);
  if (finish) status('Tallennus lopetettu.');
  await renderJourneys();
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
      b.addEventListener('click', async () => {
        selectedMode = mode;
        renderModes();
      });
      return b;
    }),
  );
}

async function renderJourneys() {
  const list = $('matkat');
  const ids = await store.journeys();
  if (ids.length === 0) {
    list.innerHTML = '<li class="tyhja">Ei vielä matkoja.</li>';
    return;
  }
  const items = await Promise.all(
    ids.map(async (id) => {
      const info = await store.journeyInfo(id);
      const trs = await store.traversals(id);
      const length = trs.reduce((s, t) => s + t.lengthM, 0);
      const secs = trs.reduce((s, t) => s + (t.endT - t.startT) / 1000, 0);
      return { id, mode: info?.mode ?? 'bicycle', startedAt: info?.startedAt ?? 0, km: length / 1000, speed: secs ? kmh(length / secs) : null };
    }),
  );
  list.replaceChildren(
    ...items.map((j) => {
      const li = document.createElement('li');
      const show = document.createElement('button');
      show.className = 'matka';
      show.textContent = `${modeLabel(j.mode)} · ${fmtTime(j.startedAt)} · ${j.km.toFixed(1)} km${j.speed ? ` · ${j.speed} km/h` : ''}`;
      show.addEventListener('click', () => showJourney(j.id));
      const del = document.createElement('button');
      del.className = 'poista';
      del.textContent = 'Poista';
      del.setAttribute('aria-label', `Poista matka ${fmtTime(j.startedAt)}`);
      del.addEventListener('click', () => confirmAction(`Poistetaanko matka ${fmtTime(j.startedAt)}? Poistoa ei voi perua.`, async () => {
        await store.deleteJourney(j.id);
        await renderJourneys();
        await showFluency();
      }));
      li.append(show, del);
      return li;
    }),
  );
}

async function showJourney(id: string) {
  const trs = await store.traversals(id);
  const fixes = await store.fixes(id);
  const [lon, lat] = fixes.length ? [fixes[0].lon, fixes[0].lat] : map.center();
  map.show(trs.map((t) => ({ wayId: t.wayId, mode: t.mode, speedKmh: kmh(t.speedMps) })), await graphAround(lon, lat));
  $('nakyma').textContent = 'Valittu matka';
}

async function showFluency() {
  // Kaikki kulkutavat samalla kartalla. Käyttäjän päätös 4.12.2026:
  // "ei vaan näytetään itsellä oleva data kaikista liikkumistavoista".
  const traversals = await store.traversals();
  const lines = MODES.flatMap(({ mode }) =>
    [...computeFluency(traversals, mode)].map(([wayId, e]) => ({ wayId, mode, speedKmh: kmh(e.meanSpeedMps), count: e.count })),
  );
  const [lon, lat] = map.center();
  map.show(lines, await graphAround(lon, lat));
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

async function exportGpx() {
  const journeys = await Promise.all((await store.journeys()).map(async (id) => ({ id, fixes: await store.fixes(id) })));
  await shareFile('sujuvuusvilkku-matkat.gpx', toGpx(journeys), 'Matkat GPX-muodossa');
}

async function exportGeoJson() {
  const traversals = await store.traversals();
  const byMode = Object.fromEntries(MODES.map(({ mode }) => [mode, computeFluency(traversals, mode)]));
  // Vientiin tarvitaan kaikkien kuljettujen teiden geometria, joten haetaan koko latausalue kartan keskeltä.
  const [lon, lat] = map.center();
  await shareFile('sujuvuusvilkku-sujuvuus.geojson', toGeoJson(byMode, await graphAround(lon, lat)), 'Sujuvuuskartta GeoJSON-muodossa');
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
  renderModes();
  const net = await openNetwork();
  if (!net) {
    status('Tieverkkoa ei löytynyt.', true);
    $<HTMLButtonElement>('tallennus').disabled = true;
    return;
  }
  network = net;
  store = Capacitor.isNativePlatform() ? await createSqliteStore() : createStore();
  map = await createMap($('kartta'), DEFAULT_CENTER);
  // Keskeneräiset matkat päätetään niiden ensimmäisen pisteen ympäristön tieverkolla.
  const unfinished = await store.unfinishedJourneys();
  for (const id of unfinished) {
    const [first] = await store.fixes(id);
    if (first) await recoverUnfinished(store, await graphAround(first.lon, first.lat));
  }
  if (!map.hasBase) $('nakyma').textContent = 'Pohjakarttaa ei ole asennettu';
  status(unfinished.length ? 'Keskeneräinen matka päätettiin, ja sen alku ja loppu poistettiin.' : 'Valmis.');

  $('tallennus').addEventListener('click', () => (stopWatching ? stopRecording() : startRecording()));
  $('sujuvuus').addEventListener('click', showFluency);
  $('vie-gpx').addEventListener('click', () => exportGpx().catch((e) => status(e.message, true)));
  $('vie-geojson').addEventListener('click', () => exportGeoJson().catch((e) => status(e.message, true)));
  $('asetukset').addEventListener('click', () => openLocationSettings().catch(() => status('Asetuksia ei voitu avata.', true)));
  $('poista-kaikki').addEventListener('click', () =>
    confirmAction('Poistetaanko kaikki matkat ja sujuvuuskartat? Poistoa ei voi perua.', async () => {
      await store.deleteAll();
      await renderJourneys();
      await showFluency();
      status('Kaikki data poistettu.');
    }),
  );
  await renderJourneys();
  await showFluency();
}

main().catch((e) => status(`Käynnistys epäonnistui: ${(e as Error).message}`, true));
