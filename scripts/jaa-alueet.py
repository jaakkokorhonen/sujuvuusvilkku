"""Aluetiedostot koko alueen segmenttitaulusta, issue 40.
Segmentti kuuluu alueeseen, jos yksikin sen geometrian piste on postinumeroalueen sisällä.
Rajan ylittävä segmentti katkaistaan postinumeroalueen rajalla, ja kukin osa tallentuu vain sen alueen tiedostoon,
jonka sisällä osan keskipiste on. Päätös 6.12.2026, tietomalli.md Pilkkomissääntö.
Tiedosto <postinumero>.db saa saman skeeman ja meta-taulun kuin scripts/build-network.py --polygon.
Ajo: uv run --no-project --with duckdb --with shapely --with numpy python -I scripts/jaa-alueet.py KOKO.db lahteet.duckdb ULOSKANSIO [ALUE ...]
  KOKO.db        scripts/build-network.py --duckdb -ajon tulos
  lahteet.duckdb scripts/lahteet-duckdb.py, taulu postinumeroalue
"""
import sys, json, sqlite3, time, hashlib
from pathlib import Path
import numpy as np, shapely, shapely.ops, duckdb

T0 = time.time()
def log(*a): print(f'[{time.time()-T0:7.1f}s]', *a, flush=True)
KOKO, DUCK, OUT = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3]); want = set(sys.argv[4:])
OUT.mkdir(parents=True, exist_ok=True)
NIMET = {'091': 'Helsinki', '049': 'Espoo', '092': 'Vantaa', '322': 'Kemionsaari'}  # sama kuin scripts/rakenna-alueet.sh

con = duckdb.connect(str(DUCK), read_only=True); con.execute('LOAD spatial')
alueet = [(a, k, shapely.from_wkb(bytes(g))) for a, k, g in con.execute('SELECT posti_alue, kunta, ST_AsWKB(geom) FROM postinumeroalue ORDER BY posti_alue').fetchall() if not want or a in want]
con.close()
if want and {a for a, _, _ in alueet} != want: sys.exit('alueita ei löytynyt: ' + ' '.join(sorted(want - {a for a, _, _ in alueet})))

src = sqlite3.connect(KOKO)
meta = dict(src.execute('SELECT key, value FROM meta'))
osm_ts = next(iter(json.loads(meta['osm_base']).values()))
rowids, seg_of, xy = [], [], []
for rid, blob in src.execute('SELECT rowid, geometry FROM segment'):
    v = np.frombuffer(blob, dtype='<i4').reshape(-1, 2)
    rowids.append(rid); seg_of.append(np.full(len(v), len(rowids) - 1, dtype=np.int64)); xy.append(v)
src.close()
rowids = np.array(rowids); seg_of = np.concatenate(seg_of); xy = np.concatenate(xy) / 1e7
log('segmenttejä', len(rowids), 'pisteitä', len(xy))
# Sama piste kuuluu usean segmentin geometriaan; testataan kukin eri piste kerran.
uxy, inv = np.unique(xy, axis=0, return_inverse=True); inv = inv.ravel()
tree = shapely.STRtree([p for _, _, p in alueet])
pi, ai = tree.query(shapely.points(uxy), predicate='within')  # piste alueen sisällä, kuten build-network.py contains
log('eri pisteitä', len(uxy), 'piste-alue-osumia', len(pi))
hit = np.zeros(len(uxy), dtype=bool); hit[pi] = True
# piste -> segmentti -> alue
order = np.argsort(pi, kind='stable')
pairs = set()
area_of_point = {}
for p, a in zip(pi[order], ai[order]): area_of_point.setdefault(p, []).append(a)
sel = hit[inv]
for s, p in zip(seg_of[sel], inv[sel]):
    for a in area_of_point[p]: pairs.add((a, s))
# Segmentti on kokonaan yhdellä alueella, jos sillä on tasan yksi alue ja kaikki sen pisteet osuvat.
npts = np.bincount(seg_of, minlength=len(rowids)); nhit = np.bincount(seg_of[sel], minlength=len(rowids))
areas_of = {}
for a, s in pairs: areas_of.setdefault(s, []).append(a)
per_area = [[] for _ in alueet]; extra = [[] for _ in alueet]
cut_segs = {s: aa for s, aa in areas_of.items() if len(aa) > 1 or nhit[s] < npts[s]}
for s, aa in areas_of.items():
    if s not in cut_segs: per_area[aa[0]].append(rowids[s])
log('rajan ylittäviä segmenttejä katkaistavaksi', len(cut_segs))

def rajasolmu(a, b, j):
    """Rajasolmu: negatiivinen, alle 2^48, sama molemmille ajosuunnille. j on rajakohdan järjestys solmusta min(a, b)."""
    lo, hi = min(a, b), max(a, b)
    return -int.from_bytes(hashlib.blake2b(f'raja {lo} {hi} {j}'.encode(), digest_size=6).digest(), 'big') - 1

src = sqlite3.connect(KOKO); polys = [p for _, _, p in alueet]
n_osia = 0
for s, aa in cut_segs.items():
    a_, b_, blob, tags, nr = src.execute('SELECT start_node, end_node, geometry, tags, nopeusrajoitus FROM segment WHERE rowid=?', (int(rowids[s]),)).fetchone()
    line = shapely.LineString(np.frombuffer(blob, dtype='<i4').reshape(-1, 2) / 1e7); L = line.length
    if L == 0: per_area[aa[0]].append(rowids[s]); continue
    ds = set()
    for a in aa:
        x = line.intersection(polys[a].boundary)
        for g in getattr(x, 'geoms', [x]):
            if g.is_empty: continue
            for c in (g.coords if g.geom_type != 'Point' else [g.coords[0]]): ds.add(round(line.project(shapely.Point(c)), 12))
    ds = sorted(d for d in ds if 1e-9 < d < L - 1e-9)
    kohdat = [0.0] + ds + [L]
    # järjestysnumero solmusta min(a, b) lukien, jotta vastakkainen ajosuunta saa saman rajasolmun
    def solmu(i):
        if i == 0: return a_
        if i == len(kohdat) - 1: return b_
        return rajasolmu(a_, b_, i if a_ <= b_ else len(kohdat) - 1 - i)
    for i in range(len(kohdat) - 1):
        pala = shapely.ops.substring(line, kohdat[i], kohdat[i + 1]) if ds else line
        keski = pala.interpolate(0.5, normalized=True)
        ka = [a for a in aa if polys[a].contains(keski)]
        if not ka: continue  # osa on tutkittujen alueiden ulkopuolella
        ll = np.round(np.asarray(pala.coords) * 1e7).astype('<i4').tobytes()
        extra[ka[0]].append((solmu(i), solmu(i + 1), ll, tags, nr)); n_osia += 1
src.close()
log('rajalla katkaistuja osia', n_osia)
log('segmentti-alue-pareja', len(pairs))
for i, (a, k, _) in enumerate(alueet):
    f = OUT / f'{a}.db'
    if f.exists(): f.unlink()
    db = sqlite3.connect(f)
    db.executescript('PRAGMA journal_mode=OFF; PRAGMA synchronous=OFF; CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL); CREATE TABLE segment (start_node INTEGER NOT NULL, end_node INTEGER NOT NULL, geometry BLOB NOT NULL, tags TEXT NOT NULL, nopeusrajoitus INTEGER);')
    db.execute('ATTACH ? AS k', [str(KOKO)])
    db.execute('CREATE TEMP TABLE ids (r INTEGER PRIMARY KEY)')
    db.executemany('INSERT INTO ids VALUES (?)', [(int(r),) for r in per_area[i]])
    db.execute('INSERT INTO segment SELECT start_node, end_node, geometry, tags, nopeusrajoitus FROM k.segment WHERE rowid IN (SELECT r FROM ids) ORDER BY rowid')
    db.executemany('INSERT INTO segment VALUES (?,?,?,?,?)', extra[i])
    m = dict(meta, polygon=f'{a}.geojson', osm_base=json.dumps({NIMET.get(k, 'k' + k): osm_ts}))
    db.executemany('INSERT INTO meta VALUES (?,?)', m.items()); db.commit()
    db.execute('DETACH k'); db.execute('VACUUM'); db.close()
    if i % 100 == 0: log('valmis', a, len(per_area[i]) + len(extra[i]))
log('valmis', len(alueet), 'aluetta')
