// Raakadata: asetusten tallennus Preferencesillä ja natiivin Raakadata-liitännäisen TypeScript-kääre.
// Lähde: tietomalli.md, osio "Raakadata", ja issue 13 vaiheet 1 ja 2.
import { kieliMuuttui, t } from './kieli';
import { registerPlugin, type PluginListenerHandle } from '@capacitor/core';
import { Preferences } from '@capacitor/preferences';
import { Capacitor } from '@capacitor/core';
import type { Location } from '@capacitor-community/background-geolocation';
import { VIDEO_RETENTION_KEY, VIDEO_RETENTION_MAX, VIDEO_RETENTION_MIN, parseVideoRetention, AUDIO_RETENTION_KEY, AUDIO_RETENTION_MAX, AUDIO_RETENTION_MIN, parseAudioRetention, ageText, latestState, pruneSamples, rateFromSamples, rateText, type CounterSample, groupState, GROUPS, parseEnabled, parseRetention, RETENTION_KEY, RETENTION_MAX, RETENTION_MIN, formatRow, formatTime, LOG_BUFFER, tableColor, sourceKeyOf, SOURCES } from './raakadata-asetukset';

/** Natiivi liitännäinen tiedostossa android/app/src/main/java/fi/sujuvuusvilkku/app/RaakadataPlugin.java. */
export interface RaakadataPlugin {
  /** Poistaa kaikki raakadatarivit. */
  clear(): Promise<void>;
  /** Issue 27: paikallaan natiivi keruu ei kirjoita taulua location. */
  paikalla(options: { paikalla: boolean }): Promise<void>;
  /** Lisää rivin tauluun. Taulun sarakkeet, joita rivissä ei ole, jäävät NULLiksi. */
  add(options: { table: string; row: Record<string, unknown> }): Promise<void>;
  /** Läheisyys-näkymän data ajalta [from, to), issue 15. */
  laheisyys(options: { from: number; to: number }): Promise<unknown>;
  /**
   * Ilman from- ja to-arvoja taulun uusimmat rivit lokinäkymää varten. Niiden kanssa aikaväli [from, to) nousevassa
   * järjestyksessä, enintään 2000 riviä. Seuraava sivu: from = viimeisen rivin time, afterRowid = sen _rowid.
   */
  query(options: { table: string; limit: number; from?: number; to?: number; afterRowid?: number }): Promise<{ rows: Record<string, unknown>[] }>;
  /** Käynnistää keruun, kysyy luvat ACTIVITY_RECOGNITION ja BLUETOOTH_SCAN ja palauttaa, myönnettiinkö ne. */
  start(): Promise<{ activity: boolean; bluetooth: boolean }>;
  /** Kysyy mikrofonin luvan, kun äänen ruutu kytketään päälle, ja käynnistää mikrofonipalvelun luvan saatuaan. */
  microphone(): Promise<{ granted: boolean }>;
  /** Kojelautakamera, issue 24: on true autoilun alkaessa, false sen päättyessä. Vain kehitysversiossa. */
  kojelautakamera(options: { on: boolean }): Promise<void>;
  /** Nopeusrajoitusnäyttö, issue 25: on true autoilun alkaessa, false sen päättyessä. */
  nopeusnaytto(options: { on: boolean }): Promise<void>;
  /** Nopeusrajoitusnäytön arvot. Puuttuva arvo jää ennalleen. */
  nopeus(options: { rajoitus?: number; kmh?: number }): Promise<void>;
  /** Versio ja automaattipäivityksen tila ⋮-valikkoon. */
  paivitys(): Promise<{ versionName: string; testBuild: boolean; status: string }>;
  /** Lopettaa keruun. */
  /** syy kirjataan lokiin ja näkyy tiedotteena seuraavassa käynnistyksessä. */
  stop(options: { syy: string }): Promise<void>;
  /** Lisätty rivi tapahtumana lokinäkymän virtaa varten. BLOB-arvot ovat base64-muodossa. */
  addListener(
    event: 'row',
    listener: (e: { table: string; row: Record<string, unknown>; count: number }) => void,
  ): Promise<PluginListenerHandle>;
  /** Jokainen Activity Recognition -vaihdos, taulun activity_transition rivi. Vaihe 9 käyttää. */
  addListener(
    event: 'activity_transition',
    listener: (e: { time: number; elapsedRealTimeNanos: number; activityType: number; transitionType: number }) => void,
  ): Promise<PluginListenerHandle>;
  /** Automaattipäivityksen tilan muutos, esim. "Päivitetään versioon N…". */
  addListener(event: 'paivitys', listener: (e: { status: string; asennetaan: boolean }) => void): Promise<PluginListenerHandle>;
  /** Keruun ongelmat, aina koko nykytila. */
  addListener(event: 'sourceProblems', listener: (e: { ongelmat: Ongelma[] }) => void): Promise<PluginListenerHandle>;
  /** Nykyiset keruun ongelmat. */
  ongelmat(): Promise<{ ongelmat: Ongelma[] }>;
  /** Avaa ongelman korjaavan asetuksen. */
  avaaAsetus(options: { toiminto: string }): Promise<void>;
  /** Taustasijainnin lupa; etuala kertoo, onko käytön aikainen sijaintilupa myönnetty. */
  taustasijainti(): Promise<{ granted: boolean; etuala: boolean }>;
}

/**
 * Keruun ongelma tilarivin ongelma-alueelle. Tila "ei" kun lähde ei kerää, "rajoitettu" kun järjestelmä rajoittaa
 * keruuta ja "tiedote" kaatumistiedolle. Toiminto nimeää asetuksen, jonka painike avaa. Suunnitelma
 * tilarivi-ongelmat-suunnitelma.md.
 */
export interface Ongelma {
  lahde: string;
  tila: 'ei' | 'rajoitettu' | 'tiedote';
  syy: string;
  toiminto?: string;
}

export const Raakadata = registerPlugin<RaakadataPlugin>('Raakadata');

let problemsListener: PluginListenerHandle | null = null;

/** Teksti, jonka kaannaDom vaihtaa kielen vaihtuessa. */
function kaannettava(key: string) {
  const el = document.createElement('span');
  el.dataset.i18n = key;
  el.textContent = t(key);
  return el;
}

let natiiviOngelmat: Ongelma[] = [];
let lupaOngelmat: Ongelma[] = [];
/** Puuttuva taustasijainti: keruu ei käynnisty puhelimen käynnistyttyä ilman sovelluksen avaamista. */
let taustaOngelmat: Ongelma[] = [];
let kerataan = false;
/** Kuitatut tiedotteet istunnon ajan, jotta kaatumistieto ei palaa näkyviin. */
const kuitatut = new Set<string>();

/** Ongelman teksti käännöksistä: "Sijainti: kerätään rajoitetusti, virransäästö sammuttaa GPS:n…". */
export function ongelmaTeksti(o: Ongelma) {
  const lahde = t(`ongelma.lahde.${o.lahde}`, { defaultValue: o.lahde });
  const syy = o.syy ? t(`ongelma.syy.${o.syy}`, { defaultValue: o.syy }) : '';
  if (o.tila === 'tiedote') return `${lahde}: ${syy}`;
  const tila = t(`ongelma.tila.${o.tila}`);
  return syy ? `${lahde}: ${tila}, ${syy}` : `${lahde}: ${tila}`;
}

/** Ongelma-alue tilarivin alla. Tilarivin muut viestit eivät koske tähän alueeseen. */
function piirraOngelmat() {
  const alue = document.getElementById('ongelmat');
  if (!alue) return;
  alue.replaceChildren();
  const kaikki = kerataan ? [...lupaOngelmat, ...taustaOngelmat, ...natiiviOngelmat] : natiiviOngelmat.filter((o) => o.tila === 'tiedote');
  for (const o of kaikki) {
    const avain = `${o.lahde}/${o.syy}`;
    if (o.tila === 'tiedote' && kuitatut.has(avain)) continue;
    const rivi = document.createElement('p');
    rivi.className = o.tila === 'rajoitettu' ? 'ongelma rajoitettu' : 'ongelma';
    rivi.textContent = ongelmaTeksti(o);
    const painike = (label: string, run: () => void) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'tila-painike';
      b.textContent = label;
      b.addEventListener('click', run);
      rivi.append(' ', b);
    };
    if (o.toiminto) painike(t(`ongelma.toiminto.${o.toiminto}`), () => void Raakadata.avaaAsetus({ toiminto: o.toiminto! }));
    if (o.tila === 'tiedote') painike(t('ongelma.toiminto.kuittaa'), () => { kuitatut.add(avain); piirraOngelmat(); });
    alue.append(rivi);
  }
}

// Ongelmarivit muodostetaan käännöksistä, joten kielen vaihto piirtää ne uudelleen.
kieliMuuttui(piirraOngelmat);

/** Hakee nykytilan natiivipuolelta, kun näkymä latautuu tai sovellus palaa etualalle. */
export async function paivitaOngelmat() {
  if (!Capacitor.isNativePlatform()) return;
  natiiviOngelmat = (await Raakadata.ongelmat()).ongelmat;
  const tausta = await Raakadata.taustasijainti();
  taustaOngelmat = tausta.granted ? [] : [{ lahde: 'taustasijainti', tila: 'rajoitettu', syy: t('ongelma.syy.taustasijainti'), toiminto: 'taustasijainti' }];
  piirraOngelmat();
}

/**
 * Raakadatan keruu tallennuksen ajan, issue 13 vaiheet 5–7. Evätyt luvat ja keräämättömät tai rajoitetut
 * lähteet näkyvät ongelma-alueella, ja ongelma poistuu, kun sen syy poistuu.
 */
export async function startCollection() {
  if (!Capacitor.isNativePlatform()) return;
  problemsListener ??= await Raakadata.addListener('sourceProblems', ({ ongelmat }) => {
    natiiviOngelmat = ongelmat;
    piirraOngelmat();
  });
  const granted = await Raakadata.start();
  kerataan = true;
  const denied = [];
  if (!granted.activity) denied.push(t('lupa.liikkuminen'));
  if (!granted.bluetooth) denied.push(t('lupa.bluetooth'));
  lupaOngelmat = denied.length > 0 ? [{ lahde: 'luvat', tila: 'ei', syy: denied.join(', '), toiminto: 'luvat' }] : [];
  await paivitaOngelmat();
}

/** Kojelautakamera tallentaa niin kauan kuin autoilu on päällä ja pysähtyy, kun autoilu pysähtyy, issue 24. Päätös 5.12.2026. */
let dashcamOn = false;
export function setDashcam(on: boolean) {
  if (!Capacitor.isNativePlatform() || on === dashcamOn) return;
  dashcamOn = on;
  void Raakadata.kojelautakamera({ on }).catch(() => undefined);
}

export async function stopCollection(syy: string) {
  if (!Capacitor.isNativePlatform()) return;
  kerataan = false;
  lupaOngelmat = [];
  taustaOngelmat = [];
  piirraOngelmat();
  await Raakadata.stop({ syy });
}

async function get(key: string) {
  return (await Preferences.get({ key })).value;
}

/**
 * Tallentaa taustasijaintiliitännäisen pisteen tauluun fused, kun lähde fused on valittu.
 * Kaikki taulun sarakkeet tulevat liitännäisen Location-oliosta sellaisenaan. Issue 13 vaihe 3.
 */
export async function storeFused(location: Location) {
  if (!Capacitor.isNativePlatform() || !parseEnabled(await get('fused'), 'fused')) return;
  const { time, latitude, longitude, accuracy, altitude, altitudeAccuracy, speed, bearing, simulated } = location;
  await Raakadata.add({ table: 'fused', row: { time, latitude, longitude, accuracy, altitude, altitudeAccuracy, speed, bearing, simulated } });
}

/**
 * Tallentaa kulkutavan vaihdon tauluun mode_switch, issue 20. Kaikki vaihdot tallennetaan metadatana, niin käyttäjän
 * kuin puhelimen tunnistamat. Päätös 5.12.2026, tietomalli.md, osio Osamatkat ja kulkutavan vaihdot. source on 'user' painikkeesta ja 'activity_recognition'
 * puhelimen tunnistuksesta.
 */
export async function storeModeSwitch(mode: string, source: 'user' | 'activity_recognition') {
  if (!Capacitor.isNativePlatform() || !parseEnabled(await get('mode_switch'), 'mode_switch')) return;
  await Raakadata.add({ table: 'mode_switch', row: { time: Date.now(), mode, source } });
}

let logList: HTMLOListElement | null = null;
let logContainer: HTMLElement | null = null;
let logEnabled = new Set<string>();
let listening = false;
/** Rivit, jotka odottavat seuraavaa sekunnin erää. Uusin viimeisenä. */
let pending: { table: string; row: Record<string, unknown> }[] = [];
/** Pysäytettynä lisätyt rivit, joita ei ole vielä nähty. */
let unseen = 0;
let batchTimer: ReturnType<typeof setInterval> | null = null;
let newButton: HTMLButtonElement | null = null;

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

/** Virtaus on pysähdyksissä, kun käyttäjä on vierittänyt alas. Tietomalli, Lokinäkymä kohta 1. */
function isPaused() {
  return (logContainer?.scrollTop ?? 0) > 1;
}

function updateControls() {
  if (newButton) {
    newButton.hidden = unseen === 0;
    newButton.textContent = t('raakadata.uudetRivit', { n: unseen });
  }
}

function resume() {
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
 * natiivin liitännäisen "row"-tapahtumasta kerran sekunnissa eränä. Ylärivillä "Näytetään: N/20 lähdettä · Muuta"
 * avaa Raakadata-ikkunan, ja alas vieritys pysäyttää virtauksen. Tietomalli, osio "Raakadata", Käyttöliittymä ja Lokinäkymä.
 */
export async function renderLog(container: HTMLElement) {
  const enabled = [];
  for (const s of SOURCES) if (parseEnabled(await get(s.key), s.key)) enabled.push(s);
  logEnabled = new Set(enabled.map((s) => s.key));
  const head = document.createElement('div');
  head.className = 'loki-otsake';
  const change = document.createElement('button');
  change.type = 'button';
  change.textContent = t('raakadata.muuta');
  change.addEventListener('click', () => (document.getElementById('raakadata-ikkuna') as HTMLDialogElement).showModal());
  const info = document.createElement('p');
  info.append(t('raakadata.naytetaan', { n: enabled.length, kaikki: SOURCES.length }), change);
  newButton = document.createElement('button');
  newButton.type = 'button';
  newButton.className = 'loki-uudet';
  newButton.addEventListener('click', resume);
  head.append(info, newButton);
  const list = document.createElement('ol');
  list.className = 'loki-rivit';
  container.replaceChildren(head, list);
  if (logContainer !== container) container.addEventListener('scroll', () => {
    if (container.scrollTop <= 1) unseen = 0;
    updateControls();
  }, { passive: true });
  logContainer = container;
  unseen = 0;
  pending = [];
  const rows: { table: string; row: Record<string, unknown> }[] = [];
  if (Capacitor.isNativePlatform()) {
    for (const table of new Set(enabled.map((s) => s.table))) {
      const res = await Raakadata.query({ table, limit: LOG_BUFFER });
      for (const row of res.rows) if (logEnabled.has(sourceKeyOf(table, row))) rows.push({ table, row });
    }
    await listenRows();
  }
  // time on kaikissa tauluissa Unix-millisekunteja, joten taulujen rivit voi järjestää yhteen.
  // Uudempi kutsu on jo korvannut tämän listan, joten tämä haku jätetään kesken.
  if (!list.isConnected) return;
  rows.sort((x, y) => Number(y.row.time) - Number(x.row.time));
  list.append(...rows.slice(0, LOG_BUFFER).map(({ table, row }) => logItem(table, row)));
  logList = list;
  container.scrollTop = 0;
  updateControls();
  startBatches();
}

/** Lähteen uusin rivi ja rivilaskurin näytteet näkymää Viimeisimmät varten. Avain on lähteen avain. */
const latest = new Map<string, { table: string; row: Record<string, unknown> }>();
const counterSamples = new Map<string, CounterSample[]>();

/** Yksi "row"-kuuntelija palvelee sekä Virtaa että Viimeisimpiä. */
async function listenRows() {
  if (listening) return;
  listening = true;
  await Raakadata.addListener('row', ({ table, row, count }) => {
    const key = sourceKeyOf(table, row);
    latest.set(key, { table, row });
    if (typeof count === 'number') {
      const now = Date.now();
      const samples = counterSamples.get(key) ?? [];
      samples.push({ at: now, count });
      counterSamples.set(key, pruneSamples(samples, now));
    }
    if (!logList?.isConnected || !logEnabled.has(key)) return;
    pending.push({ table, row });
    if (pending.length > LOG_BUFFER) pending.shift();
  });
}

let latestTimer: ReturnType<typeof setInterval> | null = null;

/**
 * Viimeisimmät: 17 kiinteää riviä Raakadata-ikkunan järjestyksessä. Ylärivillä lähteen nimi ryhmän värillä
 * ja ikä ja nopeus, alarivillä uusimman rivin kentät. Rivit päivittyvät paikallaan kerran sekunnissa.
 * Tietomalli, osio "Raakadata", Viimeisimmät.
 */
export async function renderLatest(container: HTMLElement) {
  const enabled = new Map<string, boolean>();
  for (const s of SOURCES) enabled.set(s.key, parseEnabled(await get(s.key), s.key));
  if (Capacitor.isNativePlatform()) {
    for (const table of new Set(SOURCES.map((s) => s.table))) {
      const res = await Raakadata.query({ table, limit: 1 });
      for (const row of res.rows) {
        const key = sourceKeyOf(table, row);
        const known = latest.get(key);
        if (!known || Number(known.row.time) < Number(row.time)) latest.set(key, { table, row });
      }
    }
    await listenRows();
  }
  const list = document.createElement('ol');
  list.className = 'viimeisimmat-rivit';
  const items = SOURCES.map((source) => {
    const li = document.createElement('li');
    const name = span('v-nimi', t(`lahde.${source.key}`));
    name.style.color = tableColor(source.table);
    const info = span('v-tila', '');
    const top = document.createElement('div');
    top.className = 'v-yla';
    top.append(name, info);
    const fields = document.createElement('div');
    fields.className = 'v-kentat';
    li.append(top, fields);
    let shown: Record<string, unknown> | null = null;
    const fill = (force = false) => {
      const entry = latest.get(source.key);
      const on = enabled.get(source.key) ?? true;
      const now = Date.now();
      const state = latestState(on, entry ? Number(entry.row.time) : null, now, source.key);
      li.classList.toggle('pois', state === 'off');
      info.classList.toggle('vanha', state === 'stale');
      info.textContent =
        state === 'off'
          ? t('raakadata.eiKerata')
          : state === 'empty'
            ? t('raakadata.eiRiveja')
            : `${ageText(now, Number(entry!.row.time))} · ${rateText(rateFromSamples(counterSamples.get(source.key) ?? [], now))}`;
      const row = state === 'off' ? null : (entry?.row ?? null);
      if (row === shown && !force) return;
      shown = row;
      const open = li.classList.contains('auki');
      const parts: (Node | string)[] = [];
      if (row) {
        if (row.time != null) parts.push(span('loki-aika', formatTime(Number(row.time))));
        for (const f of formatRow(source.table, row, open ? {} : { decimals: 3 }))
          parts.push(' ', span('loki-kentta', f.name), ' ', span(f.kind === 'null' ? 'loki-tyhja' : 'loki-arvo', f.text));
      }
      fields.replaceChildren(...parts);
    };
    li.addEventListener('click', () => {
      li.classList.toggle('auki');
      fill(true);
    });
    fill(true);
    list.append(li);
    return fill;
  });
  container.replaceChildren(list);
  if (latestTimer) clearInterval(latestTimer);
  latestTimer = setInterval(() => {
    if (!list.isConnected || container.hidden) return;
    for (const fill of items) fill();
  }, 1000);
}

/** Rakentaa Raakadata-ikkunan sisällön ja kytkee sen. Muutokset tallentuvat heti. */
export async function setupRaakadataDialog(onClear: () => void, onStatus: (text: string) => void) {
  // Mikrofonin lupa kysytään, kun äänen ruutu kytketään päälle (tietomalli.md "Katselmoinnin korjaukset 5.12.2026").
  // Evätty lupa palauttaa ruudut pois päältä.
  const AUDIO_KEYS = ['audio_classifier', 'audio_record'];
  const askMicrophone = async (turnedOn: { key: string; box: HTMLInputElement }[], sync: () => void) => {
    const audio = turnedOn.filter((t) => AUDIO_KEYS.includes(t.key));
    if (audio.length === 0 || !Capacitor.isNativePlatform()) return;
    const { granted } = await Raakadata.microphone();
    if (granted) return;
    for (const t of audio) {
      t.box.checked = false;
      await Preferences.set({ key: t.key, value: 'false' });
    }
    sync();
    onStatus(t('tila.mikrofoninLupaEvatty'));
  };

  const retention = document.getElementById('sailytysaika') as HTMLInputElement;
  retention.min = String(RETENTION_MIN);
  retention.max = String(RETENTION_MAX);
  retention.value = String(parseRetention(await get(RETENTION_KEY)));
  retention.addEventListener('change', () => {
    const days = parseRetention(retention.value);
    retention.value = String(days);
    void Preferences.set({ key: RETENTION_KEY, value: String(days) });
  });

  // Äänitallenteen säilytys tunteina, issue 19.
  const audioRetention = document.getElementById('aanen-sailytysaika') as HTMLInputElement;
  audioRetention.min = String(AUDIO_RETENTION_MIN);
  audioRetention.max = String(AUDIO_RETENTION_MAX);
  audioRetention.value = String(parseAudioRetention(await get(AUDIO_RETENTION_KEY)));
  audioRetention.addEventListener('change', () => {
    const hours = parseAudioRetention(audioRetention.value);
    audioRetention.value = String(hours);
    void Preferences.set({ key: AUDIO_RETENTION_KEY, value: String(hours) });
  });

  // Kojelautakameran videon säilytys tunteina, issue 24.
  // Asetus näkyy vain kehitysversiossa, jossa kamera on käytössä.
  const videoLabel = document.getElementById('videon-sailytys')!;
  videoLabel.hidden = true;
  if (Capacitor.isNativePlatform()) void Raakadata.paivitys().then((p) => (videoLabel.hidden = !p.testBuild)).catch(() => undefined);
  const videoRetention = document.getElementById('videon-sailytysaika') as HTMLInputElement;
  videoRetention.min = String(VIDEO_RETENTION_MIN);
  videoRetention.max = String(VIDEO_RETENTION_MAX);
  videoRetention.value = String(parseVideoRetention(await get(VIDEO_RETENTION_KEY)));
  videoRetention.addEventListener('change', () => {
    const hours = parseVideoRetention(videoRetention.value);
    videoRetention.value = String(hours);
    void Preferences.set({ key: VIDEO_RETENTION_KEY, value: String(hours) });
  });

  const groups = document.getElementById('raakadata-ryhmat')!;
  const fieldsets: HTMLFieldSetElement[] = [];
  for (const group of GROUPS) {
    const fs = document.createElement('fieldset');
    const legend = document.createElement('legend');
    const groupBox = document.createElement('input');
    groupBox.type = 'checkbox';
    const legendLabel = document.createElement('label');
    legendLabel.append(groupBox, ' ', kaannettava(`ryhma.${group.label}`));
    legend.append(legendLabel);
    fs.append(legend);
    const boxes: HTMLInputElement[] = [];
    for (const source of group.sources) {
      const box = document.createElement('input');
      box.type = 'checkbox';
      box.checked = parseEnabled(await get(source.key), source.key);
      const label = document.createElement('label');
      const code = document.createElement('code');
      code.textContent = source.table;
      label.append(box, ' ', kaannettava(`lahde.${source.key}`), ' ', code);
      fs.append(label);
      boxes.push(box);
      box.addEventListener('change', () => {
        void Preferences.set({ key: source.key, value: String(box.checked) });
        sync();
        if (box.checked) void askMicrophone([{ key: source.key, box }], sync);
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
      if (groupBox.checked) void askMicrophone(group.sources.map((source, i) => ({ key: source.key, box: boxes[i] })), sync);
    });
    sync();
    fieldsets.push(fs);
  }
  groups.replaceChildren(...fieldsets);

  const dlg = document.getElementById('raakadata-ikkuna') as HTMLDialogElement;
  document.getElementById('raakadata')!.addEventListener('click', () => dlg.showModal());
  document.getElementById('poista-raakadata')!.addEventListener('click', onClear);
}
