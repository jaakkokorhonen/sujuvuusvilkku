// Käyttötapaus: sovellus hakee alueen tiedoston oikeasta releasesta, joka päätellään postinumeron
// ensimmäisestä numerosta, ehdotus 15 hyväksytty 8.12.2026. Esimerkki 00430 on käyttäjän esimerkki.
import { describe, expect, it } from 'vitest';
import { releaseTag } from '../app/alueet';

describe('aluetiedoston release', () => {
  it('alue 00430 on releaseissa tieverkot-v0.1.0-0 ja pohjakartat-v0.1.0-0', () => {
    expect(releaseTag('00430', '.db', '0.1.0')).toBe('tieverkot-v0.1.0-0');
    expect(releaseTag('00430', '.pmtiles', '0.1.0')).toBe('pohjakartat-v0.1.0-0');
  });
});
