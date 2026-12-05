// Raakadata: asetusten tallennus Preferencesillä ja natiivin Raakadata-liitännäisen TypeScript-kääre.
// Lähde: tietomalli.md, osio "Raakadata", ja issue 13 vaiheet 1 ja 2.
import { registerPlugin } from '@capacitor/core';
import { Preferences } from '@capacitor/preferences';
import { groupState, GROUPS, parseEnabled, parseRetention, RETENTION_KEY, RETENTION_MAX, RETENTION_MIN } from './raakadata-asetukset';

/** Natiivi liitännäinen tiedostossa android/app/src/main/java/fi/sujuvuusvilkku/app/RaakadataPlugin.java. */
export interface RaakadataPlugin {
  /** Poistaa kaikki raakadatarivit. */
  clear(): Promise<void>;
  /** Poistaa säilytysaikaa vanhemmat rivit. Säilytysaika luetaan SharedPreferencesistä. */
  deleteOlderThan(): Promise<void>;
  /** Taulun uusimmat rivit lokinäkymää varten. */
  query(options: { table: string; limit: number }): Promise<{ rows: Record<string, unknown>[] }>;
}

export const Raakadata = registerPlugin<RaakadataPlugin>('Raakadata');

async function get(key: string) {
  return (await Preferences.get({ key })).value;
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
