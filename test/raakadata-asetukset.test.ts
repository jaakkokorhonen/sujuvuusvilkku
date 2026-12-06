// Raakadatan asetukset. Testit on johdettu tiedoston tietomalli.md osiosta "Raakadata".
import { describe, expect, it } from 'vitest';
import { parseVideoRetention, parseAudioRetention, formatRow, formatTime, tableColor, GROUPS, groupState, parseEnabled, parseRetention, sourceKeyOf, SOURCES } from '../app/raakadata-asetukset';

describe('Raakadatan asetukset', () => {
  it('suodattimessa on 20 lähdettä seitsemässä ryhmässä, issues 18–20 lisäsivät äänen, osamatkat ja vaihdot ja Laite-ryhmä akun ja lämpökuristuksen', () => {
    expect(GROUPS).toHaveLength(7);
    expect(SOURCES).toHaveLength(20);
    expect(new Set(SOURCES.map((s) => s.key)).size).toBe(20);
  });

  it('säilytysaika on oletuksena 30 päivää ja rajattu välille 1–730', () => {
    expect(parseRetention(null)).toBe(30);
    expect(parseRetention('abc')).toBe(30);
    expect(parseRetention('0')).toBe(1);
    expect(parseRetention('731')).toBe(730);
    expect(parseRetention('45')).toBe(45);
  });

  it('lähde on oletuksena päällä ja pois vain valinnalla', () => {
    expect(parseEnabled(null)).toBe(true);
    expect(parseEnabled('false')).toBe(false);
    // Issue 18: äänen luokittelu on oletuksena pois, vain "true" kytkee päälle.
    expect(parseEnabled(null, 'audio_classifier')).toBe(false);
    expect(parseEnabled('true', 'audio_classifier')).toBe(true);
    expect(parseEnabled(null, 'audio_record')).toBe(false);
  });

  it('äänitallenteen säilytys on 1–720 tuntia, oletus 72, issue 19', () => {
    expect(parseAudioRetention(null)).toBe(72);
    expect(parseAudioRetention('0')).toBe(1);
    expect(parseAudioRetention('1000')).toBe(720);
    expect(parseAudioRetention('48')).toBe(48);
  });

  it('kojelautakameran säilytys on 1–730 tuntia, oletus 72, issue 24', () => {
    expect(parseVideoRetention(null)).toBe(72);
    expect(parseVideoRetention('0')).toBe(1);
    expect(parseVideoRetention('1000')).toBe(730);
    expect(parseVideoRetention('730')).toBe(730);
  });

  it('ryhmän ruutu on merkitty vain, kun kaikki sen lähteet ovat päällä', () => {
    expect(groupState([true, true])).toEqual({ checked: true, indeterminate: false });
    expect(groupState([true, false])).toEqual({ checked: false, indeterminate: true });
    expect(groupState([false, false])).toEqual({ checked: false, indeterminate: false });
  });
});

describe('lokinäkymän rivit', () => {
  it('näyttää BLOB-arvon heksoina', () => {
    const fields = formatRow('ble_record', { address: 'AA', bytes: btoa('\x01\xff\x10\x20\x30') });
    expect(fields).toEqual([
      { name: 'address', text: 'AA', kind: 'value' },
      { name: 'bytes', text: '01ff 1020 30', kind: 'value' },
    ]);
  });
  it('jättää ajan pois kentistä ja merkitsee puuttuvan arvon', () => {
    expect(formatRow('fused', { time: 5, speed: null })).toEqual([{ name: 'speed', text: 'null', kind: 'null' }]);
  });
  it('suljettu rivi näyttää desimaaliluvut kolmella desimaalilla ja avattu rivi koko arvon', () => {
    const row = { latitude: 60.123456789, satellites: 7, provider: 'gps' };
    expect(formatRow('location', row, { decimals: 3 }).map((f) => f.text)).toEqual(['60.123', '7', 'gps']);
    expect(formatRow('location', row).map((f) => f.text)).toEqual(['60.123456789', '7', 'gps']);
  });
  it('näyttää ajan paikallisena kellonaikana pilkkuerottimella', () => {
    const d = new Date(2026, 11, 5, 9, 8, 7, 6);
    expect(formatTime(d.getTime())).toBe('09.08.07,006');
  });
  it('värittää taulun nimen ryhmän värillä', () => {
    expect(tableColor('fused')).toBe('#56B4E9');
    expect(tableColor('sensor_event')).toBe('#009E73');
    expect(tableColor('activity_recognition')).toBe('#F0E442');
  });
  it('erottaa sensor_event-rivit anturityypin mukaan', () => {
    expect(sourceKeyOf('sensor_event', { sensorType: 4 })).toBe('sensor_event TYPE_GYROSCOPE');
    expect(sourceKeyOf('fused', {})).toBe('fused');
  });
});

import { ageText, latestState, parseView, pruneSamples, rateFromSamples, rateText } from '../app/raakadata-asetukset';

describe('Näkymät ja Viimeisimmät', () => {
  it('valittu näkymä palautuu tallennetusta arvosta, oletuksena Kartta', () => {
    expect(parseView('Viimeisimmät')).toBe('Viimeisimmät');
    expect(parseView('Virta')).toBe('Virta');
    expect(parseView(null)).toBe('Kartta');
    expect(parseView('Loki')).toBe('Kartta');
  });

  it('ikä ja nopeus näkyvät muodossa "0,4 s sitten · 18,0/s"', () => {
    expect(`${ageText(10_400, 10_000)} · ${rateText(18)}`).toBe('0,4 s sitten · 18,0/s');
  });

  it('nopeus on viimeisen 10 sekunnin rivimäärä jaettuna kymmenellä', () => {
    const samples = [
      { at: 0, count: 100 },
      { at: 5_000, count: 150 },
      { at: 12_000, count: 280 },
    ];
    // Lähtötaso on uusin näyte hetkellä 2 000 tai ennen: count 100.
    expect(rateFromSamples(samples, 12_000)).toBe(18);
    expect(rateFromSamples([], 0)).toBe(0);
    // Ilman uusia rivejä 10 sekuntiin nopeus on nolla.
    expect(rateFromSamples([{ at: 0, count: 50 }], 20_000)).toBe(0);
  });

  it('vanhat näytteet karsitaan, mutta lähtötaso säilyy', () => {
    const samples = [
      { at: 0, count: 1 },
      { at: 1_000, count: 2 },
      { at: 9_000, count: 3 },
    ];
    expect(pruneSamples(samples, 12_000)).toEqual(samples.slice(1));
  });

  it('tila on ei kerätä, ei rivejä, tuore tai yli 10 sekuntia vanha', () => {
    expect(latestState(false, 0, 0)).toBe('off');
    expect(latestState(true, null, 0)).toBe('empty');
    expect(latestState(true, 0, 10_000)).toBe('fresh');
    expect(latestState(true, 0, 10_001)).toBe('stale');
  });

  it('tapahtumista rivejä tuottavien lähteiden ikää ei näytetä oranssina', () => {
    for (const key of ['step_detector', 'step_counter', 'activity_transition', 'activity_recognition'])
      expect(latestState(true, 0, 3_600_000, key)).toBe('fresh');
    expect(latestState(true, 0, 10_001, 'fused')).toBe('stale');
  });

  it('yli minuutin ikä näytetään minuutteina tai tunteina ja minuutteina', () => {
    expect(ageText(59_900, 0)).toBe('59,9 s sitten');
    expect(ageText(60_000, 0)).toBe('1 min sitten');
    expect(ageText(59 * 60_000 + 59_000, 0)).toBe('59 min sitten');
    expect(ageText((6 * 60 + 33) * 60_000 + 20_000, 0)).toBe('6 h 33 min sitten');
  });
});
