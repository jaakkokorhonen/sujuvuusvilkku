// Raakadatan asetukset. Testit on johdettu tiedoston tietomalli.md osiosta "Raakadata".
import { describe, expect, it } from 'vitest';
import { formatRow, GROUPS, groupState, parseEnabled, parseRetention, sourceKeyOf, SOURCES } from '../app/raakadata-asetukset';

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
    expect(formatRow('ble_record', { address: 'AA', bytes: btoa('\x01\xff') })).toBe('address=AA bytes=01ff');
  });
  it('erottaa sensor_event-rivit anturityypin mukaan', () => {
    expect(sourceKeyOf('sensor_event', { sensorType: 4 })).toBe('sensor_event TYPE_GYROSCOPE');
    expect(sourceKeyOf('fused', {})).toBe('fused');
  });
});
