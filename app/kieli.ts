// Kielivalinta, issue 12. Käännökset ovat tiedostoissa app/kielet/*.json, ja i18next hakee puuttuvan
// tekstin suomesta. Savolla on oma tiedosto vain niille teksteille, jotka murteessa eroavat suomesta.
import i18next from 'i18next';
import { Preferences } from '@capacitor/preferences';
import fi from './kielet/fi.json';
import sv from './kielet/sv.json';
import en from './kielet/en.json';
import es from './kielet/es.json';
import savo from './kielet/fi-x-savo.json';

/** Kielet valikon järjestyksessä. Nimi on kielen omalla kielellä. Savon koodi on BCP 47 -yksityiskäyttöinen tarkenne. */
export const KIELET = [
  { koodi: 'fi', nimi: 'suomi' },
  { koodi: 'sv', nimi: 'svenska' },
  { koodi: 'en', nimi: 'English' },
  { koodi: 'es', nimi: 'español' },
  { koodi: 'fi-x-savo', nimi: 'savo' },
] as const;
export type Kieli = (typeof KIELET)[number]['koodi'];

/** Preferences-avain. Natiivikoodi lukee saman avaimen tiedostosta CapacitorStorage, Kieli.java. */
export const KIELI_KEY = 'kieli';

void i18next.init({
  lng: 'fi',
  fallbackLng: 'fi',
  initAsync: false,
  // Savon koodissa on väliviivoja, joten kieltä ei saa pilkkoa osiin eikä muuttaa pieniksi kirjaimiksi.
  load: 'currentOnly',
  interpolation: { escapeValue: false },
  resources: {
    fi: { translation: fi },
    sv: { translation: sv },
    en: { translation: en },
    es: { translation: es },
    'fi-x-savo': { translation: savo },
  },
});

export const t = (key: string, options?: Record<string, unknown>) => i18next.t(key, options ?? {}) as string;

export const nykyinenKieli = () => i18next.language as Kieli;

/** Kieli lukujen ja kellonaikojen muotoiluun. Savo muotoillaan kuten suomi. */
export const intlKieli = () => (nykyinenKieli() === 'fi-x-savo' ? 'fi' : nykyinenKieli());

const isKieli = (v: string | null | undefined): v is Kieli => KIELET.some((k) => k.koodi === v);

/** Oletuskieli ennen valintaa: laitteen kieli, jos se on fi, sv, en tai es, muuten suomi. */
export function laitteenKieli(languages: readonly string[]): Kieli {
  for (const l of languages) {
    const base = l.toLowerCase().split('-')[0];
    if (isKieli(base)) return base;
  }
  return 'fi';
}

const kuuntelijat: (() => void)[] = [];

/** Kutsutaan aina kielen vaihtuessa, jotta koodissa rakennetut tekstit piirretään uudelleen. */
export function kieliMuuttui(cb: () => void) {
  kuuntelijat.push(cb);
}

/** Kääntää elementit, joilla on data-i18n (teksti), data-i18n-aria, data-i18n-title tai data-i18n-placeholder. */
export function kaannaDom(root: ParentNode = document) {
  root.querySelectorAll<HTMLElement>('[data-i18n]').forEach((el) => {
    // Elementin alussa voi olla koriste, kuten tallennuksen punainen piste, joten vain viimeinen tekstisolmu vaihdetaan.
    const last = el.lastChild;
    if (last?.nodeType === Node.TEXT_NODE && el.childNodes.length > 1) last.textContent = t(el.dataset.i18n!);
    else el.textContent = t(el.dataset.i18n!);
  });
  root.querySelectorAll<HTMLElement>('[data-i18n-aria]').forEach((el) => el.setAttribute('aria-label', t(el.dataset.i18nAria!)));
  root.querySelectorAll<HTMLElement>('[data-i18n-title]').forEach((el) => (el.title = t(el.dataset.i18nTitle!)));
  root.querySelectorAll<HTMLInputElement>('[data-i18n-placeholder]').forEach((el) => (el.placeholder = t(el.dataset.i18nPlaceholder!)));
}

async function vaihda(kieli: Kieli) {
  await i18next.changeLanguage(kieli);
  document.documentElement.lang = kieli;
  kaannaDom();
  for (const cb of kuuntelijat) cb();
}

/** Käynnistyksessä: tallennettu valinta tai laitteen kieli. */
export async function alustaKieli() {
  const saved = (await Preferences.get({ key: KIELI_KEY })).value;
  await vaihda(isKieli(saved) ? saved : laitteenKieli(navigator.languages ?? [navigator.language]));
}

/** Käyttäjän valinta: vaihtuu heti ja säilyy seuraavaan käynnistykseen. */
export async function valitseKieli(kieli: Kieli) {
  await Preferences.set({ key: KIELI_KEY, value: kieli });
  await vaihda(kieli);
}
