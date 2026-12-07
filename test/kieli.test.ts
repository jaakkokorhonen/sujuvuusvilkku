// Kielivalinta, issue 12: oletuskieli laitteen kielestä, savon paluu suomeen ja käännösten kattavuus.
import { describe, expect, it } from 'vitest';
import i18next from 'i18next';
import { laitteenKieli, t } from '../app/kieli';
import fi from '../app/kielet/fi.json';
import sv from '../app/kielet/sv.json';
import en from '../app/kielet/en.json';
import es from '../app/kielet/es.json';
import savo from '../app/kielet/fi-x-savo.json';

const avaimet = (o: object, p = ''): string[] =>
  Object.entries(o).flatMap(([k, v]) => (typeof v === 'object' ? avaimet(v, `${p}${k}.`) : [`${p}${k}`]));

describe('kielivalinta', () => {
  it('ottaa oletuskielen laitteesta, jos kieli on tuettu, muuten suomi', () => {
    expect(laitteenKieli(['sv-FI', 'fi-FI'])).toBe('sv');
    expect(laitteenKieli(['de-DE', 'en-GB'])).toBe('en');
    expect(laitteenKieli(['de-DE'])).toBe('fi');
  });

  it('ruotsissa, englannissa ja espanjassa on kaikki suomen tekstit, savossa vain suomen avaimia', () => {
    const kaikki = avaimet(fi).sort();
    for (const kieli of [sv, en, es]) expect(avaimet(kieli).sort()).toEqual(kaikki);
    expect(avaimet(savo).filter((k) => !kaikki.includes(k))).toEqual([]);
  });

  it('savo hakee puuttuvan tekstin suomesta', async () => {
    await i18next.changeLanguage('fi-x-savo');
    expect(t('valikko.kieli')).toBe('Kieli');
    expect(t('valikko.aloita')).toBe('Ruppeehan tallentammaa');
    await i18next.changeLanguage('fi');
  });
});
