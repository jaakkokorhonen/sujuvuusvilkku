// Raakadata: asetusten tallennus Preferencesillä ja natiivin Raakadata-liitännäisen TypeScript-kääre.
// Lähde: tietomalli.md, osio "Raakadata", ja issue 13 vaiheet 1 ja 2.
import { registerPlugin, type PluginListenerHandle } from '@capacitor/core';
import { Preferences } from '@capacitor/preferences';
import { Capacitor } from '@capacitor/core';
import type { Location } from '@capacitor-community/background-geolocation';
import { groupState, GROUPS, parseEnabled, parseRetention, RETENTION_KEY, RETENTION_MAX, RETENTION_MIN, formatRow, formatTime, LOG_BUFFER, tableColor, sourceKeyOf, SOURCES } from './raakadata-asetukset';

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

let logList: HTMLOListElement | null = null;
let logContainer: HTMLElement | null = null;
let logEnabled = new Set<string>();
let listening = false;
/** Pysäytä-painikkeella pysäytetty. Vierittäminen alas pysäyttää myös, ks. isPaused. */
let manualPause = false;
/** Rivit, jotka odottavat seuraavaa sekunnin erää. Uusin viimeisenä. */
let pending: { table: string; row: Record<string, unknown> }[] = [];
/** Pysäytettynä lisätyt rivit, joita ei ole vielä nähty. */
let unseen = 0;
let batchTimer: ReturnType<typeof setInterval> | null = null;
let newButton: HTMLButtonElement | null = null;
let pauseButton: HTMLButtonElement | null = null;

function span(className: string, text: string) {
  const el = document.createElement('span');
  el.className = className;
  el.textContent = text;
  return el;
}

/** Rivin sisältö DOM-solmuina ja textContentilla, jotta laitteen lähettämä teksti ei voi tuoda mukaan HTML:ää. */
function fillItem(li: HTMLLIElement, table: string, row: Record<string, unknown>, open: boolean) {
  const name = span('loki-taulu', table);
  name.style.color = tableColor(table);
  li.replaceChildren(name);
  if (row.time != null) li.append(' ', span('loki-aika', formatTime(Number(row.time))));
  for (const f of formatRow(table, row, open ? {} : { decimals: 3 }))
    li.append(' ', span('loki-kentta', f.name), ' ', span(f.kind === 'null' ? 'loki-tyhja' : 'loki-arvo', f.text));
}

/** Yhden tekstirivin korkuinen rivi. Napautus avaa ja sulkee sen. Tietomalli, Lokinäkymä kohta 4. */
function logItem(table: string, row: Record<string, unknown>) {
  const li = document.createElement('li');
  fillItem(li, table, row, false);
  li.addEventListener('click', () => fillItem(li, table, row, li.classList.toggle('auki')));
  return li;
}

/** Virtaus on pysähdyksissä, kun käyttäjä painoi Pysäytä tai on vierittänyt alas. Tietomalli, Lokinäkymä kohta 1. */
function isPaused() {
  return manualPause || (logContainer?.scrollTop ?? 0) > 1;
}

function updateControls() {
  if (pauseButton) pauseButton.textContent = isPaused() ? 'Jatka' : 'Pysäytä';
  if (newButton) {
    newButton.hidden = unseen === 0;
    newButton.textContent = `↑ ${unseen} uutta riviä`;
  }
}

function resume() {
  manualPause = false;
  unseen = 0;
  if (logContainer) logContainer.scrollTop = 0;
  updateControls();
}

/**
 * Kerran sekunnissa lisättävä erä, tietomalli Lokinäkymä kohdat 2, 3 ja 5. Pysäytettynä rivit lisätään
 * alkuun näkymättömiin ja scrollTop korjataan lisätyn korkeuden verran, koska overflow-anchor ei
 * pidä paikkaa luotettavasti, kun lisäys on aivan yläreunassa.
 */
function applyBatch() {
  if (!logList?.isConnected || !logContainer || pending.length === 0) return;
  const items = pending.slice(-LOG_BUFFER).reverse().map(({ table, row }) => logItem(table, row));
  pending = [];
  const paused = isPaused();
  const firstOld = logList.firstElementChild as HTMLElement | null;
  const scrollBefore = logContainer.scrollTop;
  logList.prepend(...items);
  while (logList.children.length > LOG_BUFFER) logList.lastElementChild!.remove();
  if (paused) {
    const added = firstOld?.isConnected ? firstOld.getBoundingClientRect().top - items[0].getBoundingClientRect().top : 0;
    logContainer.scrollTop = scrollBefore + added;
    unseen = Math.min(LOG_BUFFER, unseen + items.length);
  } else {
    logContainer.scrollTop = 0;
  }
  updateControls();
}

function startBatches() {
  batchTimer ??= setInterval(() => requestAnimationFrame(applyBatch), 1000);
}

/**
 * Lokinäkymä: valittujen lähteiden viimeiset 1 000 riviä, uusin yläreunassa. Uudet rivit tulevat
 * natiivin liitännäisen "row"-tapahtumasta kerran sekunnissa eränä. Ylärivillä "Näytetään: N/13 lähdettä · Muuta"
 * avaa Raakadata-ikkunan, ja Pysäytä/Jatka pysäyttää virtauksen. Tietomalli, osio "Raakadata", Käyttöliittymä ja Lokinäkymä.
 */
export async function renderLog(container: HTMLElement) {
  const enabled = [];
  for (const s of SOURCES) if (parseEnabled(await get(s.key))) enabled.push(s);
  logEnabled = new Set(enabled.map((s) => s.key));
  const head = document.createElement('div');
  head.className = 'loki-otsake';
  const change = document.createElement('button');
  change.type = 'button';
  change.textContent = 'Muuta';
  change.addEventListener('click', () => (document.getElementById('raakadata-ikkuna') as HTMLDialogElement).showModal());
  pauseButton = document.createElement('button');
  pauseButton.type = 'button';
  pauseButton.addEventListener('click', () => {
    if (isPaused()) resume();
    else {
      manualPause = true;
      updateControls();
    }
  });
  const info = document.createElement('p');
  info.append(`Näytetään: ${enabled.length}/${SOURCES.length} lähdettä · `, change, ' ', pauseButton);
  newButton = document.createElement('button');
  newButton.type = 'button';
  newButton.className = 'loki-uudet';
  newButton.addEventListener('click', resume);
  head.append(info, newButton);
  const list = document.createElement('ol');
  list.className = 'loki-rivit';
  container.replaceChildren(head, list);
  if (logContainer !== container) container.addEventListener('scroll', () => {
    if (container.scrollTop <= 1 && !manualPause) unseen = 0;
    updateControls();
  }, { passive: true });
  logContainer = container;
  manualPause = false;
  unseen = 0;
  pending = [];
  const rows: { table: string; row: Record<string, unknown> }[] = [];
  if (Capacitor.isNativePlatform()) {
    for (const table of new Set(enabled.map((s) => s.table))) {
      const res = await Raakadata.query({ table, limit: LOG_BUFFER });
      for (const row of res.rows) if (logEnabled.has(sourceKeyOf(table, row))) rows.push({ table, row });
    }
    if (!listening) {
      listening = true;
      await Raakadata.addListener('row', ({ table, row }) => {
        if (!logList?.isConnected || !logEnabled.has(sourceKeyOf(table, row))) return;
        pending.push({ table, row });
        if (pending.length > LOG_BUFFER) pending.shift();
      });
    }
  }
  // time on kaikissa tauluissa Unix-millisekunteja, joten taulujen rivit voi järjestää yhteen.
  rows.sort((x, y) => Number(y.row.time) - Number(x.row.time));
  list.append(...rows.slice(0, LOG_BUFFER).map(({ table, row }) => logItem(table, row)));
  logList = list;
  container.scrollTop = 0;
  updateControls();
  startBatches();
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
