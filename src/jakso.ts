// Jakso: peräkkäin kuljetut segmentit yhtenä tallennettavana sarjana.
// kayttotapaukset.md, osio Osuuksien muodostus segmenteistä, kohdat 8–9, ja
// tietomalli.md, "Jakso".

/**
 * Nopeusluokkien rajat, km/h. Luokat ovat askelten välit ja yli 140 km/h.
 * Samat askeleet ovat kartan väriasteikon merkit tiedostossa app/map.ts.
 * Päätös: kayttotapaukset.md, osio Osuuksien muodostus segmenteistä, kohta Jakso. Ensimmäinen askel 3 km/h on
 * hitain tallennettava nopeus. Kotipiha ei tallennu, kun siinä ei ole OSM-tietä, ja kaksi tuntia kotona on
 * alle 3 km/h. Päätös 4.12.2026, tietomalli.md, osio Jakso.
 */
export const SPEED_STEPS_KMH = [3, 6, 8, 12, 15, 18, 25, 30, 40, 50, 60, 70, 80, 100, 120, 140] as const;

/**
 * Jakso jätetään tallentamatta, jos se kuljettiin alle tämän ajan. Lyhyen
 * keston ohitusaikojen epävarmuus vääristää nopeuden. Raja validoidaan oikealla
 * datalla. Kolmen sekunnin raja, käyttäjän päätös 6.12.2026: "kokeile muuttaa 6 sekunnin sääntö kolmeksi sekunniksi".
 * Sääntö koskee koko tallennettavaa sarjaa way-elementtejä, päätös 5.12.2026, kayttotapaukset.md,
 * osio Osuuksien muodostus segmenteistä, kohta Kolmen sekunnin sääntö.
 */
const MIN_FLUENCY_DURATION_S = 3;

/**
 * Nopeusluokka: askelvälin indeksi, 0 on 3–6 km/h ja viimeinen yli 140 km/h.
 * Alle 3 km/h on luokka -1.
 */
function speedClass(speedMps: number): number {
  const kmh = speedMps * 3.6;
  let c = -1;
  for (let i = 0; i < SPEED_STEPS_KMH.length; i++) if (kmh >= SPEED_STEPS_KMH[i]) c = i;
  return c;
}

/**
 * Kerää kuljettuja segmenttejä jaksoon. add palauttaa tallennettavat rivit,
 * kun jakso valmistuu eli segmentin nopeusluokka eroaa edellisen segmentin luokasta.
 */
export function createJakso<T>(speedOf: (row: T) => number, startOf: (row: T) => number, endOf: (row: T) => number) {
  let rows: T[] = [];
  const finish = (): T[] => {
    const done = rows;
    rows = [];
    if (!done.length) return [];
    // Alle 3 km/h on oma luokkansa, joka päättää jakson, eikä sen jaksoa
    // tallenneta. Tarkoituksellinen, päätös 5.12.2026.
    if (speedClass(speedOf(done[done.length - 1])) < 0) return [];
    const seconds = (endOf(done[done.length - 1]) - startOf(done[0])) / 1000;
    return seconds >= MIN_FLUENCY_DURATION_S ? done : [];
  };
  return {
    add(row: T): T[] {
      const c = speedClass(speedOf(row));
      // Jakso katkeaa, kun luokka eroaa edellisen segmentin luokasta. Käyttäjä 6.12.2026: "no pitäiskö se kahdeksas poistaa?".
      const out = rows.length && c !== speedClass(speedOf(rows[rows.length - 1])) ? finish() : [];
      rows.push(row);
      return out;
    },
    /** Päättää keskeneräisen jakson, esimerkiksi tallennuksen loppuessa. */
    finish,
    /** Keskeneräisen jakson ensimmäinen segmentti, jota ei ole vielä tallennettu. */
    first: (): T | undefined => rows[0],
  };
}
