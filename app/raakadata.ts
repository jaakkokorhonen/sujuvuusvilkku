// Raakadata: asetusten tallennus Preferencesillä ja natiivin Raakadata-liitännäisen TypeScript-kääre.
// Lähde: tietomalli.md, osio "Raakadata", ja issue 13 vaiheet 1 ja 2.
import { registerPlugin, type PluginListenerHandle } from '@capacitor/core';
import { Preferences } from '@capacitor/preferences';
import { Capacitor } from '@capacitor/core';
import type { Location } from '@capacitor-community/background-geolocation';
import { groupState, GROUPS, parseEnabled, parseRetention, RETENTION_KEY, RETENTION_MAX, RETENTION_MIN, formatRow, formatTime, tableColor, sourceKeyOf, SOURCES } from './raakadata-asetukset';

/** Natiivi liitännäinen tiedostossa android/app/src/main/java/fi/sujuvuusvilkku/app/RaakadataPlugin.java. */
export interface RaakadataPlugin {
  /** Poistaa kaikki raakadatarivit. */
  clear(): Promise<void>;
  /** Poistaa säilytysaikaa vanhemmat rivit. Säilytysaika luetaan SharedPreferencesistä. */
  deleteOlderThan(): Promise<void>;
  /** Lisää rivin tauluun. Taulun sarakkeet, joita rivissä ei ole, jäävät NULLiksi. */
  add(options: { table: string; row: Record<string, unknown> }): Promise<void>;
  /** Taulun uusimmat rivit lokinäkymää varten. */
  query(options: { table: string; limit: number }): Promise<{ rows: Record<string, unknown>[] }>;
  /** Käynnistää keruun, kysyy luvat ACTIVITY_RECOGNITION ja BLUETOOTH_SCAN ja palauttaa, myönnettiinkö ne. */
  start(): Promise<{ activity: boolean; bluetooth: boolean }>;
  /** Lopettaa keruun. */
  stop(): Promise<void>;
  /** Lisätty rivi tapahtumana lokinäkymän virtaa varten. BLOB-arvot ovat base64-muodossa. */
  addListener(event: 'row', listener: (e: { table: string; row: Record<string, unknown> }) => void): Promise<PluginListenerHandle>;
  /** Jokainen Activity Recognition -vaihdos, taulun activity_transition rivi. Vaihe 9 käyttää. */
  addListener(
    event: 'activity_transition',
    listener: (e: { time: number; elapsedRealTimeNanos: number; activityType: number; transitionType: number }) => void,
  ): Promise<PluginListenerHandle>;
  /** Lähteet, joiden keruu ei käynnistynyt. */
  addListener(event: 'sourceProblems', listener: (e: { sources: string[] }) => void): Promise<PluginListenerHandle>;
}

export const Raakadata = registerPlugin<RaakadataPlugin>('Raakadata');

let problemsListener: PluginListenerHandle | null = null;

/**
 * Raakadatan keruu tallennuksen ajan, issue 13 vaiheet 5–7. Evätyt luvat ja käynnistymättömät lähteet
 * kerrotaan funktiolle onProblem tilarivin tekstinä.
 */
export async function startCollection(onProblem: (text: string) => void) {
  if (!Capacitor.isNativePlatform()) return;
  problemsListener ??= await Raakadata.addListener('sourceProblems', ({ sources }) => {
    if (sources.length > 0) onProblem(`Raakadataa ei kerätä: ${sources.join(', ')}.`);
  });
  const granted = await Raakadata.start();
  const denied = [];
  if (!granted.activity) denied.push('liikkumisen tunnistus');
  if (!granted.bluetooth) denied.push('Bluetooth-skannaus');
  if (denied.length > 0) onProblem(`Lupa evätty: ${denied.join(', ')}.`);
}

export async function stopCollection() {
  if (Capacitor.isNativePlatform()) await Raakadata.stop();
}

async function get(key: string) {
  return (await Preferences.get({ key })).value;
}

/**
 * Tallentaa taustasijaintiliitännäisen pisteen tauluun fused, kun lähde fused on valittu.
 * Kaikki taulun sarakkeet tulevat liitännäisen Location-oliosta sellaisenaan. Issue 13 vaihe 3.
 */
export async function storeFused(location: Location) {
  if (!Capacitor.isNativePlatform() || !parseEnabled(await get('fused'))) return;
  const { time, latitude, longitude, accuracy, altitude, altitudeAccuracy, speed, bearing, simulated } = location;
  await Raakadata.add({ table: 'fused', row: { time, latitude, longitude, accuracy, altitude, altitudeAccuracy, speed, bearing, simulated } });
}

/**
 * Lokinäkymän rivimäärä: niin monta riviä kuin puhelimen näytölle mahtuu.
 * AVOIN: mittaus puhelimessa SM-S938B puuttuu, koska puhelin ei ollut yhteydessä. Siihen asti rivimäärä
 * lasketaan näkymää avattaessa: näkymän korkeus jaettuna yhden rivin korkeudella.
 */
let LOG_ROWS = 1;

function measureRows(container: HTMLElement, list: HTMLOListElement) {
  const probe = document.createElement('li');
  probe.textContent = 'x';
  list.append(probe);
  const rowHeight = probe.getBoundingClientRect().height;
  probe.remove();
  return rowHeight > 0 ? Math.max(1, Math.floor(container.clientHeight / rowHeight)) : 1;
}

let logList: HTMLOListElement | null = null;
let logEnabled = new Set<string>();
let listening = false;

function span(className: string, text: string) {
  const el = document.createElement('span');
  el.className = className;
  el.textContent = text;
  return el;
}

/** Rakentaa rivin DOM-solmuina ja textContentilla, jotta laitteen lähettämä teksti ei voi tuoda mukaan HTML:ää. */
function logItem(table: string, row: Record<string, unknown>) {
  const li = document.createElement('li');
  const name = span('loki-taulu', table);
  name.style.color = tableColor(table);
  li.append(name);
  if (row.time != null) li.append(' ', span('loki-aika', formatTime(Number(row.time))));
  for (const f of formatRow(table, row)) li.append(' ', span('loki-kentta', f.name), ' ', span(f.kind === 'null' ? 'loki-tyhja' : 'loki-arvo', f.text));
  return li;
}

/**
 * Lokinäkymä: valittujen lähteiden uusimmat rivit, uusin yläreunassa. Uudet rivit virtaavat
 * natiivin liitännäisen "row"-tapahtumasta listan alkuun. Yläreunan rivi "Näytetään: N/13 lähdettä · Muuta"
 * avaa Raakadata-ikkunan. Tietomalli, osio "Raakadata", Käyttöliittymä ja Lokinäkymä.
 */
export async function renderLog(container: HTMLElement) {
  const enabled = [];
  for (const s of SOURCES) if (parseEnabled(await get(s.key))) enabled.push(s);
  logEnabled = new Set(enabled.map((s) => s.key));
  const head = document.createElement('p');
  head.className = 'loki-otsake';
  const change = document.createElement('button');
  change.type = 'button';
  change.textContent = 'Muuta';
  change.addEventListener('click', () => (document.getElementById('raakadata-ikkuna') as HTMLDialogElement).showModal());
  head.append(`Näytetään: ${enabled.length}/${SOURCES.length} lähdettä · `, change);
  const list = document.createElement('ol');
  list.className = 'loki-rivit';
  container.replaceChildren(head, list);
  LOG_ROWS = measureRows(container, list);
  const rows: { table: string; row: Record<string, unknown> }[] = [];
  if (Capacitor.isNativePlatform()) {
    for (const table of new Set(enabled.map((s) => s.table))) {
      const res = await Raakadata.query({ table, limit: LOG_ROWS });
      for (const row of res.rows) if (logEnabled.has(sourceKeyOf(table, row))) rows.push({ table, row });
    }
    if (!listening) {
      listening = true;
      await Raakadata.addListener('row', ({ table, row }) => {
        if (!logList?.isConnected || !logEnabled.has(sourceKeyOf(table, row))) return;
        logList.prepend(logItem(table, row));
        while (logList.children.length > LOG_ROWS) logList.lastElementChild!.remove();
      });
    }
  }
  // time on kaikissa tauluissa Unix-millisekunteja, joten taulujen rivit voi järjestää yhteen.
  rows.sort((x, y) => Number(y.row.time) - Number(x.row.time));
  list.append(...rows.slice(0, LOG_ROWS).map(({ table, row }) => logItem(table, row)));
  logList = list;
}

/** Rakentaa Raakadata-ikkunan sisällön ja kytkee sen. Muutokset tallentuvat heti. */
export async function setupRaakadataDialog(onClear: () => void) {
  const retention = document.getElementById('sailytysaika') as HTMLInputElement;
  retention.min = String(RETENTION_MIN);
  retention.max = String(RETENTION_MAX);
  retention.value = String(parseRetention(await get(RETENTION_KEY)));
  retention.addEventListener('change', () => {
    const days = parseRetention(retention.value);
    retention.value = String(days);
    void Preferences.set({ key: RETENTION_KEY, value: String(days) });
  });

  const groups = document.getElementById('raakadata-ryhmat')!;
  const fieldsets: HTMLFieldSetElement[] = [];
  for (const group of GROUPS) {
    const fs = document.createElement('fieldset');
    const legend = document.createElement('legend');
    const groupBox = document.createElement('input');
    groupBox.type = 'checkbox';
    const legendLabel = document.createElement('label');
    legendLabel.append(groupBox, ` ${group.label}`);
    legend.append(legendLabel);
    fs.append(legend);
    const boxes: HTMLInputElement[] = [];
    for (const source of group.sources) {
      const box = document.createElement('input');
      box.type = 'checkbox';
      box.checked = parseEnabled(await get(source.key));
      const label = document.createElement('label');
      const code = document.createElement('code');
      code.textContent = source.table;
      label.append(box, ` ${source.label} `, code);
      fs.append(label);
      boxes.push(box);
      box.addEventListener('change', () => {
        void Preferences.set({ key: source.key, value: String(box.checked) });
        sync();
      });
    }
    const sync = () => {
      const s = groupState(boxes.map((b) => b.checked));
      groupBox.checked = s.checked;
      groupBox.indeterminate = s.indeterminate;
    };
    groupBox.addEventListener('change', () => {
      group.sources.forEach((source, i) => {
        boxes[i].checked = groupBox.checked;
        void Preferences.set({ key: source.key, value: String(groupBox.checked) });
      });
      sync();
    });
    sync();
    fieldsets.push(fs);
  }
  groups.replaceChildren(...fieldsets);

  const dlg = document.getElementById('raakadata-ikkuna') as HTMLDialogElement;
  document.getElementById('raakadata')!.addEventListener('click', () => dlg.showModal());
  document.getElementById('poista-raakadata')!.addEventListener('click', onClear);
}
