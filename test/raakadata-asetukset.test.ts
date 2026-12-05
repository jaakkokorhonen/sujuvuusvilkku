// Raakadatan asetukset. Testit on johdettu tiedoston tietomalli.md osiosta "Raakadata".
import { describe, expect, it } from 'vitest';
import { formatRow, formatTime, tableColor, GROUPS, groupState, parseEnabled, parseRetention, sourceKeyOf, SOURCES } from '../app/raakadata-asetukset';

describe('Raakadatan asetukset', () => {
  it('suodattimessa on 13 lähdettä viidessä ryhmässä', () => {
    expect(GROUPS).toHaveLength(5);
    expect(SOURCES).toHaveLength(13);
    expect(new Set(SOURCES.map((s) => s.key)).size).toBe(13);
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
