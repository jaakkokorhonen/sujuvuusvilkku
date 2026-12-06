"""Tieverkon rakennus: suunnatut segmentit tieverkossa neljän kunnan alueelle.
Spec: tietomalli.md osiot Segmentti tieverkossa, Tagit, Nopeusrajoitus, Rakennuksen
lähdetietokanta, Segmenttien rakennussäännöt, Liikkumismuodot tageista ja Oletukset,
joita kalibroidaan myöhemmin. Lähteet haetaan skriptillä scripts/hae-lahteet.py.
Ajo: uv run --no-project --with pyshp --with shapely --with pyproj python -I scripts/build-network.py LAHDE_KANSIO [ULOS.db] [--polygon RAJAUS.geojson]
Ajo lähdetietokannasta, issue 40: uv run --no-project --with duckdb --with pyshp --with shapely --with pyproj python -I scripts/build-network.py --duckdb lahteet.duckdb ULOS.db
  Tekee koko alueen segmenttitaulun kerralla; aluetiedostot tekee scripts/jaa-alueet.py. Tietokannan tekee scripts/lahteet-duckdb.py.
Rajaus: mukaan tulevat tiet, joiden jokin solmu on rajauksen sisällä.
LAHDE_KANSIO: osm/<kunta>.json, digiroad/<maakuntapaketti>/<alue>/DR_*.shp, liikennemerkit/<maakuntapaketti>/<alue>/DR_LIIKENNEMERKIT.*, taajama.json ja helsinki-kevytliikenne.json.
"""
import json, math, re, glob, collections, sqlite3, struct, time, os, hashlib
from pathlib import Path
import shapefile
from shapely.geometry import LineString, Point, shape, box
from shapely.strtree import STRtree
from shapely.ops import unary_union, substring
from pyproj import Transformer

T0 = time.time()
def log(*a): print(f'[{time.time()-T0:7.1f}s]', *a, flush=True)
import sys
REPO = Path(__file__).resolve().parent.parent
_args = sys.argv[1:]
POLYGON = None
DUCK = None
if '--duckdb' in _args:  # lähdetietokanta, issue 40
    i = _args.index('--duckdb'); DUCK = Path(_args[i + 1]); del _args[i:i + 2]
    import duckdb
    con = duckdb.connect(str(DUCK), read_only=True); con.execute('LOAD spatial')
    _args.insert(0, '')
if '--polygon' in _args:  # rajaus, esimerkiksi scripts/kehitys-alue.geojson, issue 29
    i = _args.index('--polygon'); POLYGON = Path(_args[i + 1]); del _args[i:i + 2]
SRC = Path(_args[0])
OUT_DB = Path(_args[1]) if len(_args) > 1 else REPO / 'test/tieverkkoSQLite.db'
OSMDIR = str(SRC / 'osm') + '/'
DRS = [] if DUCK else sorted(glob.glob(str(SRC / 'digiroad' / '*' / '*') + '/'))
TAAJAMA = SRC / 'taajama.json'  # Digiroad WFS digiroad:dr_taajama_alueet, tietomalli.md Nopeusrajoitus
MUNIS = ['koko'] if DUCK else os.environ.get('MUNIS', 'Helsinki,Espoo,Vantaa,Kemionsaari').split(',')

# Oletuksia ilman lähdettä, samat kuin vedos.py
# Oletuksia, kalibroidaan myohemmin. Kayttaja 5.12.2026: "no niin, eli nailla", "kirjaa oletukset ja mainitse etta niita kalibroidaan myohemmin."
# Perustelut: side-session-notes katselmointi-liitos-ja-pientareet.md
TOL_M = 8.0
FOOT_DIST_M = 8.0  # residential ja unclassified
FOOT_DIST_BIG_M = 12.0  # muut ajoneuvotiet, tietomalli.md
FOOT_BEARING = 20.0
# Sivusiirto vain, kun leveys tunnetaan datasta. Päätös 5.12.2026, tietomalli.md, osio Segmenttien rakennussäännöt.
FOOT_SHARE = 0.6
BEARING_DEG = 30.0

fwd = Transformer.from_crs(4326, 3067, always_xy=True)
inv = Transformer.from_crs(3067, 4326, always_xy=True)

TAGS = set('motorway trunk primary secondary tertiary unclassified residential living_street pedestrian footway cycleway road path shoulder private service track steps bridleway busway via_ferrata motorway_link trunk_link primary_link secondary_link tertiary_link cycle_lane crossing'.split())
VEHICLE = set('motorway trunk primary secondary tertiary unclassified residential road service living_street motorway_link trunk_link primary_link secondary_link tertiary_link'.split())
NONMOTOR = set('footway cycleway path pedestrian steps track bridleway crossing platform'.split())
VEHICLE |= {'winter_road', 'ice_road'}
# Tieverkon sallitut tiet ja pääsysuodatin, tietomalli.md. OSRM-profiilit foot.lua,
# bicycle.lua ja car.lua. Kaikki kolme profiilia, yksi verkko. Päätös 5.12.2026.
ALLOWED_HIGHWAY = {
    'walk': set('primary primary_link secondary secondary_link tertiary tertiary_link unclassified residential living_street service track path steps pedestrian platform footway'.split()),
    'bicycle': set('cycleway primary primary_link secondary secondary_link tertiary tertiary_link residential unclassified living_street service track path footway pedestrian steps'.split()),
    'car': set('motorway motorway_link trunk trunk_link primary primary_link secondary secondary_link tertiary tertiary_link unclassified residential living_street service winter_road ice_road'.split()),
}
ACCESS_TAGS = {'walk': ('foot', 'access'), 'bicycle': ('bicycle', 'vehicle', 'access'), 'car': ('motorcar', 'motor_vehicle', 'vehicle', 'access')}
# private ei estä mitään kulkutapaa, päätös 6.12.2026, tietomalli.md, osio Tieverkon sallitut tiet ja pääsysuodatin.
_BLOCK_FOOT = {'no', 'agricultural', 'forestry', 'delivery', 'use_sidepath'}
# car.lua access_tag_blacklist
_BLOCK_CAR = {'no', 'agricultural', 'forestry', 'emergency', 'psv', 'taxi', 'share_taxi', 'minibus', 'bus', 'foot', 'emergency_vehicle', 'restricted', 'military', 'official', 'customers', 'delivery', 'destination', 'permit', 'residents'}
BLOCK = {'walk': _BLOCK_FOOT, 'bicycle': _BLOCK_FOOT, 'car': _BLOCK_CAR}
def allowed_modes(t):
    h = t.get('highway', ''); out = set()
    # Ristiriidassa osio Liikkumismuodot tageista voittaa. Päätös 5.12.2026, tietomalli.md,
    # osio Tieverkon sallitut tiet ja pääsysuodatin. Pyörätie tageilla foot=yes tai
    # designated sallii kävelyn, ja ratsastustie kävelyn sekä pyöräilyn tageilla
    # bicycle=yes tai designated, vaikka ne puuttuvat OSRM:n listoista.
    extra = set()
    if h == 'cycleway' and t.get('foot') in ('yes', 'designated'): extra.add('walk')
    if h == 'bridleway':
        extra.add('walk')
        if t.get('bicycle') in ('yes', 'designated'): extra.add('bicycle')
    for m in ('walk', 'bicycle', 'car'):
        if h not in ALLOWED_HIGHWAY[m] and m not in extra: continue
        v = next((t[k] for k in ACCESS_TAGS[m] if k in t), None)  # ensimmäinen osuma voittaa
        if v in BLOCK[m]: continue
        out.add(m)
    if 'walk' in out: out.add('running')
    return out
PEDESTRIAN = re.compile(r'^(footway|pedestrian|path|steps)$')

def oneway(t):  # sama kuin aiempi build-network.mjs ja src/network.ts fromGraph
    if PEDESTRIAN.match(t.get('highway', '')) or t.get('footway') == 'sidewalk': return 0
    if re.match(r'^(yes|1|true)$', t.get('oneway', '')): return 1
    if t.get('oneway') == '-1': return -1
    if t.get('junction') == 'roundabout' and t.get('oneway') != 'no': return 1
    return 0

def tag_of(t):
    if t.get('access') == 'private': return 'private'
    h = t.get('highway', '')
    if t.get('footway') == 'crossing' or t.get('cycleway') == 'crossing' or t.get('path') == 'crossing': return 'crossing'
    return h

# --- OSM, kunnittain haetut vastaukset yhdistetään; raja-alueen tie kuuluu ensimmäiseen kuntaan ---
lonlat, ways, way_muni, osm_base = {}, {}, {}, {}
if DUCK:
    _r = con.execute("SELECT value FROM lahde_meta WHERE key = 'osm_base'").fetchone() if con.execute("SELECT count(*) FROM information_schema.tables WHERE table_name = 'lahde_meta'").fetchone()[0] else None
    osm_base['koko'] = _r[0] if _r else os.environ.get('OSM_BASE')  # vanha tietokanta ilman lahde_meta-taulua
    _n = con.execute('SELECT id, lon, lat FROM osm_node').fetchnumpy()
    lonlat = dict(zip(_n['id'].tolist(), zip(_n['lon'].tolist(), _n['lat'].tolist()))); del _n
    for _id, _nodes, _tags in con.execute('SELECT id, nodes, tags FROM osm_way ORDER BY id').fetchall():
        ways[_id] = {'type': 'way', 'id': _id, 'nodes': _nodes, 'tags': dict(_tags)}; way_muni[_id] = 'koko'
for mu in ([] if DUCK else MUNIS):
    d = json.load(open(OSMDIR + mu + '.json'))
    osm_base[mu] = d['osm3s']['timestamp_osm_base']
    for e in d['elements']:
        if e['type'] == 'node': lonlat[e['id']] = (e['lon'], e['lat'])
        elif e['type'] == 'way' and e['id'] not in ways: ways[e['id']] = e; way_muni[e['id']] = mu
    del d
ways = list(ways.values())
# Risteykset lasketaan kaikista teistä ennen rajausta, jotta tie katkeaa samoista
# solmuista jokaisen alueen tiedostossa. Segmentti on risteysväli, eikä sitä katkaista
# alueen rajalla, tietomalli.md Segmentti tieverkossa, issue 29.
uses = collections.Counter()
for w in ways:
    for n in set(w['nodes']): uses[n] += 1
if POLYGON:
    from shapely.geometry import shape as _shape
    from shapely.prepared import prep as _p
    _gj = json.load(open(POLYGON)); _area = _p(_shape(_gj['geometry'] if 'geometry' in _gj else _gj['features'][0]['geometry']))
    _inside = {}
    def _in(n):
        if n not in _inside: _inside[n] = n in lonlat and _area.contains(Point(lonlat[n]))
        return _inside[n]
    ways = [w for w in ways if any(_in(n) for n in w['nodes'])]
    log('rajaus', POLYGON.name, 'teita', len(ways))
ids_ = list(lonlat); xs, ys = fwd.transform([lonlat[i][0] for i in ids_], [lonlat[i][1] for i in ids_])
nodes = dict(zip(ids_, zip(xs, ys))); del ids_, xs, ys
log('OSM ways', len(ways), 'nodes', len(nodes))
pieces = []
for w in ways:
    ids = [n for n in w['nodes'] if n in nodes]
    if len(ids) < 2: continue
    cur = [ids[0]]
    for k in range(1, len(ids)):
        cur.append(ids[k])
        if k == len(ids) - 1 or uses[ids[k]] > 1:
            pieces.append((w, cur)); cur = [ids[k]]
n_pieces_before = len(pieces)
# Renkaiden ja silmukoiden katkaisu, sama sääntö kuin src/network.ts fromGraph (pituus ETRS-TM35FIN-metreinä)
def pkey(s): a, b = s[0], s[-1]; return (a, b) if a < b else (b, a)
split_count = 0; prev = -1
while prev != split_count:
    prev = split_count
    pc = collections.Counter(pkey(s) for _, s in pieces)
    new = []
    for w, s in pieces:
        loop = s[0] == s[-1]
        if len(s) < 3 or not (loop or pc[pkey(s)] > 1): new.append((w, s)); continue
        cum = [0.0]
        for k in range(1, len(s)): cum.append(cum[-1] + math.dist(nodes[s[k-1]], nodes[s[k]]))
        tot = cum[-1]
        def nearest(tg, a, b):
            best = a
            for k in range(a + 1, b + 1):
                if abs(cum[k] - tg) < abs(cum[best] - tg): best = k
            return best
        if loop and len(s) >= 4:
            b1 = nearest(tot / 3, 1, len(s) - 3); b2 = nearest(2 * tot / 3, b1 + 1, len(s) - 2)
            new += [(w, s[:b1 + 1]), (w, s[b1:b2 + 1]), (w, s[b2:])]
        else:
            b = nearest(tot / 2, 1, len(s) - 2); new += [(w, s[:b + 1]), (w, s[b:])]
        split_count += 1
    pieces = new
pc = collections.Counter(pkey(s) for _, s in pieces)
dup_left = sum(1 for _, s in pieces if pc[pkey(s)] > 1 or s[0] == s[-1])
log('palat', n_pieces_before, '-> katkaisun jälkeen', len(pieces), 'katkaisuja', split_count, 'jäljelle saman solmuparin/silmukan paloja', dup_left)

# --- Digiroad, linkit kuntien rajaavien suorakulmioiden sisältä ---
areas, links = [], {}
if DUCK:  # kuntien rajaavat suorakulmiot kuntarajoista, 100 m reunus kuten alla
    for (_w,) in con.execute('SELECT ST_AsWKB(ST_Transform(ST_Envelope(geom), \'EPSG:4326\', \'EPSG:3067\', always_xy := true)) FROM kunta').fetchall():
        from shapely import wkb as _wkb
        _b = _wkb.loads(bytes(_w)).bounds; areas.append(box(_b[0] - 100, _b[1] - 100, _b[2] + 100, _b[3] + 100))
    from shapely import wkb as _wkb
    for _lid, _aj, _ty, _nm, _g in con.execute('SELECT LINK_ID, AJOSUUNTA, LINKKITYYP, TIENIMI_SU, ST_AsWKB(ST_Force2D(geom)) FROM dr_linkki ORDER BY OGC_FID').fetchall():
        if _lid in links: continue
        g = _wkb.loads(bytes(_g))
        if g.geom_type != 'LineString': g = LineString([c for q in g.geoms for c in q.coords])
        if any(g.intersects(ar) for ar in areas): links[_lid] = (g, _aj, _ty, _nm)
for mu in ([] if DUCK else MUNIS):
    pts = [nodes[n] for w in ways if way_muni[w['id']] == mu for n in (w['nodes'][0], w['nodes'][-1]) if n in nodes]
    if not pts: continue  # rajauksen ulkopuolinen kunta
    xx = [p[0] for p in pts]; yy = [p[1] for p in pts]
    areas.append(box(min(xx) - 100, min(yy) - 100, max(xx) + 100, max(yy) + 100))
for d in DRS:
    r = shapefile.Reader(d + 'DR_LINKKI')
    for ar in areas:
        for sr in r.iterShapeRecords(bbox=ar.bounds, fields=['LINK_ID', 'AJOSUUNTA', 'LINKKITYYP', 'TIENIMI_SU']):
            if sr.record['LINK_ID'] in links: continue
            g = LineString([p[:2] for p in sr.shape.points])
            if g.intersects(ar): links[sr.record['LINK_ID']] = (g, sr.record['AJOSUUNTA'], sr.record['LINKKITYYP'], sr.record['TIENIMI_SU'])
log('Digiroad-linkkejä', len(links))
def linear(name, fields):
    rows = collections.defaultdict(list)
    if DUCK:
        for rec in con.execute(f'SELECT LINK_ID, {", ".join(fields)} FROM {name.lower()} ORDER BY OGC_FID').fetchall():
            if rec[0] in links: rows[rec[0]].append(list(rec[1:]))
    for d in DRS:
        r = shapefile.Reader(d + name)
        for rec in r.iterRecords(fields=['LINK_ID'] + fields):
            if rec['LINK_ID'] in links: rows[rec['LINK_ID']].append([rec[f] for f in fields])
    return rows
LEV = linear('DR_LEVEYS', ['ALKU_M', 'LOPPU_M', 'ARVO'])
NOP = linear('DR_NOPEUSRAJOITUS', ['ALKU_M', 'LOPPU_M', 'VAIK_SUUNT', 'ARVO'])
log('Leveys-linkkejä', len(LEV), 'nopeusrajoitus-linkkejä', len(NOP))
# Nopeusrajoitusalueet, tietomalli.md Nopeusrajoitus: merkistä C34 alue etenee vain
# merkin takana linkeille, joiden Digiroad-nopeusrajoitus on merkin arvo, eikä etene
# linkille, jolla on päättymismerkki C35 tai toisen arvon C34 (skenaario 2).
# LIIKSUUNTA 4 = kohti linkin loppua, 3 = kohti alkua (oletus, Tietolajien kuvaus
# 2/2026 ajosuuntataulukko).
AREA = {}
_signs = []
if DUCK:
    for _r in con.execute("SELECT LINK_ID, TYYPPI, ARVO, LIIKSUUNTA FROM dr_liikennemerkit WHERE TYYPPI IN ('C34', 'C35') ORDER BY OGC_FID").fetchall():
        if _r[0] in links: _signs.append(dict(zip(['LINK_ID', 'TYYPPI', 'ARVO', 'LIIKSUUNTA'], _r)))
for d in ([] if DUCK else sorted(glob.glob(str(SRC / 'liikennemerkit' / '*' / '*') + '/'))):
    for rec in shapefile.Reader(d + 'DR_LIIKENNEMERKIT').iterRecords(fields=['LINK_ID', 'TYYPPI', 'ARVO', 'LIIKSUUNTA']):
        if rec['TYYPPI'] in ('C34', 'C35') and rec['LINK_ID'] in links: _signs.append(rec.as_dict())
_val = collections.defaultdict(set)
for lid, rows in NOP.items():
    for r in rows: _val[lid].add(r[3])
_key = lambda p: (round(p[0], 1), round(p[1], 1))
_at = collections.defaultdict(list)
for lid, L in links.items():
    c = L[0].coords; _at[_key(c[0])].append(lid); _at[_key(c[-1])].append(lid)
_c35 = {x['LINK_ID'] for x in _signs if x['TYYPPI'] == 'C35'}
_c34 = collections.defaultdict(set)
for x in _signs:
    if x['TYYPPI'] == 'C34' and x['ARVO']: _c34[x['LINK_ID']].add(int(x['ARVO']))
for x in _signs:
    if x['TYYPPI'] != 'C34' or not x['ARVO']: continue
    v = int(x['ARVO']); l0 = x['LINK_ID']; c = links[l0][0].coords
    seen = {l0}; q = [c[-1] if x['LIIKSUUNTA'] == 4 else c[0]]
    while q:
        e = q.pop()
        for n in _at[_key(e)]:
            if n in seen or v not in _val[n]: continue
            seen.add(n)
            if n in _c35 or (_c34[n] and v not in _c34[n]): continue
            cc = links[n][0].coords; q.append(cc[-1] if _key(cc[0]) == _key(e) else cc[0])
    for n in seen: AREA[n] = v
log('nopeusrajoitusalueiden merkit', len(_signs), 'aluelinkit', len(AREA))
lids = list(links); tree = STRtree([links[i][0] for i in lids])
foot_lines = [LineString([nodes[n] for n in w['nodes'] if n in nodes]) for w in ways
              if (w.get('tags', {}).get('highway') == 'footway' and w['tags'].get('footway') != 'crossing'
              or (w.get('tags', {}).get('highway') == 'cycleway' and w['tags'].get('foot') in ('designated', 'yes')))
              and sum(n in nodes for n in w['nodes']) >= 2]  # lähdetietokannan suorakulmion reunalla tiestä voi jäädä yksi solmu
foot_tree = STRtree(foot_lines)
# Ajoneuvoteiden keskiviivat erotellun pyörätien kadun puolen päättelyyn, tietomalli.md, osio Segmenttien rakennussäännöt.
veh_ways = [(LineString([nodes[n] for n in w['nodes'] if n in nodes]), w['tags']) for w in ways
            if w.get('tags', {}).get('highway') in VEHICLE and sum(n in nodes for n in w['nodes']) > 1]
veh_tree = STRtree([q[0] for q in veh_ways])
# Helsingin kevytliikenteen alueet, kentta osan_leveys (Helsinki YLRE_Katu_ja_viherosat_kevytliikenne_alue, CC BY 4.0).
# Kaytetaan, kun OSM width puuttuu. Alue, jonka sisalla on yli puolet viivasta (0,5 oletus ilman lahdetta).
from shapely.validation import make_valid
if DUCK:
    from shapely import wkb as _wkb
    HKI = [(make_valid(_wkb.loads(bytes(g))), w) for g, w in con.execute('SELECT ST_AsWKB(geom), osan_leveys FROM hki_kevytliikenne WHERE geom IS NOT NULL AND coalesce(osan_leveys, 0) > 0 ORDER BY OGC_FID').fetchall()]
else:
    HKI = [(make_valid(shape(f['geometry'])), f['properties']['osan_leveys']) for f in json.load(open(SRC / 'helsinki-kevytliikenne.json'))['features'] if f['geometry'] and (f['properties']['osan_leveys'] or 0) > 0]
hki_tree = STRtree([q[0] for q in HKI])
def hki_width(g):
    best = None
    for i in hki_tree.query(g):
        sh = g.intersection(HKI[i][0]).length / g.length
        if sh > 0.5 and (best is None or sh > best[0]): best = (sh, HKI[i][1])
    return best[1] if best else None

def street_side(g):
    # Kadun puoli OSM-järjestyksessä kulkevalle viivalle g: 1 vasemmalla, -1 oikealla, 0 ei rinnakkaista katua.
    # Katu on rinnakkainen, kun sen ajoradan reuna on enintään FOOT_DIST_BIG_M päässä ja suuntaero
    # enintään FOOT_BEARING, samat rajat kuin rinnakkaisen jalkakäytävän tunnistuksessa.
    L = g.length
    if L == 0: return 0
    votes = 0
    for i in range(max(2, int(L // 5) + 1)):
        d = L * i / max(1, int(L // 5)); d = min(d, L); pt = g.interpolate(d); gb = bearing_at(g, d)
        best = None
        for j in veh_tree.query(pt.buffer(FOOT_DIST_BIG_M + 15)):
            vl, vt = veh_ways[j]
            try: half = float(vt['width'].replace(',', '.').split()[0]) / 2
            except (KeyError, ValueError, IndexError): half = 0.0
            edge = vl.distance(pt) - half
            if edge > FOOT_DIST_BIG_M: continue
            vb = bearing_at(vl, vl.project(pt)); diff = abs((gb - vb + 180) % 360 - 180)
            if min(diff, 180 - diff) > FOOT_BEARING: continue
            if best is None or edge < best[0]: best = (edge, vl.interpolate(vl.project(pt)))
        if best:
            q = best[1]; b = math.radians(gb)
            votes += 1 if math.sin(b) * (q.y - pt.y) - math.cos(b) * (q.x - pt.x) > 0 else -1
    return (votes > 0) - (votes < 0)

def parallel_footway(centre, shoulder_line, FOOT_DIST_M=FOOT_DIST_M):
    # centre ja shoulder_line kulkusuunnassa; piennar on kulkusuunnan oikealla puolella
    L = shoulder_line.length
    if L == 0: return False
    k = max(2, int(L // 5) + 1); hit = 0
    for i in range(k):
        d = L * i / (k - 1); pt = shoulder_line.interpolate(d); sb = bearing_at(shoulder_line, d)
        for j in foot_tree.query(pt, predicate='dwithin', distance=FOOT_DIST_M):
            fl = foot_lines[j]
            if fl.distance(pt) > FOOT_DIST_M: continue
            q = fl.interpolate(fl.project(pt)); fb = bearing_at(fl, fl.project(pt))
            diff = abs((sb - fb + 180) % 360 - 180); und = min(diff, 180 - diff)
            if und > FOOT_BEARING: continue
            c = centre.interpolate(centre.project(q)); cb = math.radians(bearing_at(centre, centre.project(q)))
            # oikealla: ristitulo negatiivinen (suunta (sin,cos))
            cross = math.sin(cb) * (q.y - c.y) - math.cos(cb) * (q.x - c.x)
            if cross < 0: hit += 1; break
    return hit / k >= FOOT_SHARE
if DUCK:
    from shapely import wkb as _wkb
    taajama = unary_union([_wkb.loads(bytes(g)) for (g,) in con.execute('SELECT ST_AsWKB(geom) FROM taajama ORDER BY OGC_FID').fetchall()])
else:
    taajama = unary_union([shape(f['geometry']) for f in json.load(open(TAAJAMA))['features']])
taajama = shape(json.loads(json.dumps(taajama.__geo_interface__)))
from shapely.ops import transform as stransform
taajama = stransform(lambda x, y, z=None: fwd.transform(x, y), taajama)
from shapely.prepared import prep
taajama = prep(taajama)

def bearing_at(g, dist):
    a = g.interpolate(max(0, dist - 2)); b = g.interpolate(min(g.length, dist + 2))
    return math.degrees(math.atan2(b.x - a.x, b.y - a.y)) % 360

# Virheellinen data, josta ei rakenneta jalkakaytavia. Tietomalli.md, kayttaja 5.12.2026:
# "pudotetaan tama data vaan aineistosta, nelja viivaa ei vaikuta meihin" (Minervankatu).
NO_SIDEWALK_WAYS = {8034120}
VEH_TYPES = {1, 2, 3, 4, 5, 6, 7, 10, 11, 12}  # Digiroad LINKKITYYP, autotiet
NONMOTOR_TYPES = {8, 9}  # pyoratie tai yhdistetty, jalankulkualue
def whole_bearing(a, b):
    return math.degrees(math.atan2(b.x - a.x, b.y - a.y)) % 360
def match(g, t):
    h = t.get('highway', '')
    types = VEH_TYPES if h in VEHICLE else NONMOTOR_TYPES if h in NONMOTOR else set()
    a, b = Point(g.coords[0]), Point(g.coords[-1])
    mid = g.interpolate(0.5, normalized=True); sb = whole_bearing(a, b)  # suunta koko palasta
    best = None
    for i in tree.query(mid.buffer(TOL_M)):
        lg, _, typ, name = links[lids[i]]
        if typ not in types: continue
        if h == 'service' and (not t.get('name') or t.get('name') != name): continue  # palvelutie vain samalla nimella
        dd = lg.distance(mid)
        if dd > TOL_M: continue
        m = lg.project(mid)
        ma, mb = lg.project(a), lg.project(b)
        if ma == mb: continue
        lb = whole_bearing(lg.interpolate(min(ma, mb)), lg.interpolate(max(ma, mb)))  # linkin digitointisuuntaan
        diff = abs((sb - lb + 180) % 360 - 180)
        und = min(diff, 180 - diff)
        if und > BEARING_DEG: continue
        if best is None or dd < best[1]: best = (lids[i], dd, m, diff < 90)
    return best

def at(rows, m):
    return [r for r in rows if r[0] - 0.5 <= m <= r[1] + 0.5]

stats = collections.Counter()
for _f in (OUT_DB,):
    if _f.exists(): _f.unlink()
db = sqlite3.connect(OUT_DB)
db.executescript('PRAGMA journal_mode=OFF; PRAGMA synchronous=OFF; CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL); CREATE TABLE segment (start_node INTEGER NOT NULL, end_node INTEGER NOT NULL, geometry BLOB NOT NULL, tags TEXT NOT NULL, nopeusrajoitus INTEGER);')
batch = []
C_TAG, C_MODE, C_SRC, C_TOT = collections.Counter(), collections.Counter(), collections.Counter(), collections.Counter()
match_by_muni = collections.defaultdict(lambda: [0, 0])
# Suojatien ylitykset: tie, jolla on footway=crossing, cycleway=crossing tai kevyen liikenteen
# tiellä crossing-tagi. Harmonisointi pitää ne omina segmentteinään pyörällä ja jalan.
CROSS_WAYS = {w['id'] for w in ways if w.get('tags', {}).get('footway') == 'crossing' or w.get('tags', {}).get('cycleway') == 'crossing'
              or (w.get('tags', {}).get('highway') in ('footway', 'cycleway', 'path') and 'crossing' in w.get('tags', {}))}
CROSS_PAIRS = set()
def _blob(ll): return struct.pack('<%di' % (2 * len(ll)), *[round(v * 1e7) for xy in ll for v in xy])
def osien_maara(pituus):
    """Taajaman yli 200 m osan tasajako, tietomalli.md Pilkkomissääntö, päätös 6.12.2026."""
    if pituus <= 200: return 1
    if pituus > 1000: return math.ceil(pituus / 200)
    for raja, osia in ((800, 6), (500, 5), (400, 4), (300, 3), (200, 2)):
        if pituus > raja: return osia
def valisolmu(a, b, i, k):
    """Tasajaon solmu: negatiivinen, alle 2^48 (JavaScriptin turvallinen kokonaisluku), sama molemmille ajosuunnille. i lasketaan solmusta a."""
    lo, hi, j = (a, b, i) if a <= b else (b, a, k - i)
    return -int.from_bytes(hashlib.blake2b(f'{lo} {hi} {j} {k}'.encode(), digest_size=6).digest(), 'big') - 1
def katkaisukohdat(line, seq):
    """Taajaman pitkän segmentin katkaisu OSM-välisolmuista noin 200 metrin välein, tietomalli.md Pilkkomissääntö, päätös 6.12.2026.
    Palauttaa seq-listan indeksit, joista segmentti katkaistaan: kullekin kohdalle pituus kertaa i jaettuna k:lla lähin välisolmu."""
    k = math.ceil(line.length / 200)
    if k < 2 or len(seq) < 3: return []
    d = [line.project(Point(nodes[n])) for n in seq]
    out_ = []
    for i in range(1, k):
        j = min(range(1, len(seq) - 1), key=lambda m: abs(d[m] - line.length * i / k))
        if (not out_ or j > out_[-1]): out_.append(j)
    return out_
ROWS = []
def out(p, line, seq, changed):
    if p.get('osm_way') in CROSS_WAYS: CROSS_PAIRS.add((p['start_node'], p['end_node']))
    if changed and (line.is_empty or len(line.coords) < 2):
        stats['siirto tuotti tyhjän viivan, käytetty siirtämätöntä'] += 1
        line = LineString([nodes[n] for n in seq]); changed = False
    # Päätös 6.12.2026, tietomalli.md kenttä tags: taajama-alueella olevan segmentin listan loppuun lisätään taajama.
    # Rivit kerätään muistiin, koska harmonisointi ajetaan ennen taajaman 200 metrin katkaisua.
    ROWS.append({'s': p['start_node'], 'e': p['end_node'], 'seq': list(seq), 'line': line, 'changed': changed,
                 'tag': p['tags'], 'modes': [q for q in p['liikkumismuodot'].split(',') if q], 'lim': p['nopeusrajoitus'],
                 'taaj': taajama.contains(line.interpolate(0.5, normalized=True)), 'alive': True})
    C_TAG[(MUNI, p['tags'])] += 1; C_MODE[(MUNI, p['liikkumismuodot'])] += 1; C_TOT[MUNI] += 1
    if p['nopeusrajoitus_lahde']: C_SRC[(MUNI, p['nopeusrajoitus_lahde'])] += 1
def write_row(r):
    """Taajaman pitkän segmentin katkaisu ja kirjoitus, tietomalli.md Pilkkomissääntö. Ajetaan harmonisoinnin jälkeen,
    jotta katkaisu ei tee uusia lyhyitä pätkiä. Käyttäjä 6.12.2026: "taajaman 200 metrin katkaisu tarvitaan tietenkin mukaan"."""
    line, seq, changed, p = r['line'], r['seq'], r['changed'], {'start_node': r['s'], 'end_node': r['e'], 'nopeusrajoitus': r['lim']}
    taaj = ['taajama'] if r['taaj'] else []
    tags = ','.join([r['tag']] + r['modes'] + taaj)
    cut = katkaisukohdat(line, seq) if taaj and line.length > 200 else []
    if cut: stats['taajaman pitkä segmentti katkaistu välisolmuista'] += 1
    rajat = [0] + cut + [len(seq) - 1]
    for x, y in zip(rajat, rajat[1:]):
        if changed:
            pala = line if not cut else substring(line, line.project(Point(nodes[seq[x]])) if x else 0, line.project(Point(nodes[seq[y]])) if y < len(seq) - 1 else line.length)
            ll = list(zip(*inv.transform(*zip(*pala.coords))))
        else:
            pala = LineString([nodes[n] for n in seq[x:y + 1]]) if cut else line
            ll = [lonlat[n] for n in seq[x:y + 1]]
        k = osien_maara(pala.length) if taaj else 1
        if k == 1:
            batch.append((seq[x] if cut else p['start_node'], seq[y] if cut else p['end_node'], _blob(ll), tags, p['nopeusrajoitus'])); continue
        # Päätös 6.12.2026: välisolmuista katkaisun jälkeen yli 200 m jäänyt taajaman osa jaetaan tasan.
        stats['taajaman pitkä osa jaettu tasan'] += 1
        a_, b_ = (seq[x], seq[y]) if cut else (p['start_node'], p['end_node'])
        ends = [a_] + [valisolmu(a_, b_, i, k) for i in range(1, k)] + [b_]
        for i in range(k):
            q = substring(pala, pala.length * i / k, pala.length * (i + 1) / k)
            batch.append((ends[i], ends[i + 1], _blob(list(zip(*inv.transform(*zip(*q.coords))))), tags, p['nopeusrajoitus']))
    if len(batch) >= 50000: db.executemany('INSERT INTO segment VALUES (?,?,?,?,?)', batch); batch.clear()
match_by_tag = collections.defaultdict(lambda: [0, 0])
# Alueen rajoitus Digiroadiin liittymättömälle ajoneuvotielle, kuten pihatielle, joka
# alkaa tai päättyy alueen kadulle liittyvän palan solmuun. OSM auttaa tulkitsemaan, mille kadulle rajoitusta
# sovelletaan. Päätös 5.12.2026, tietomalli.md, osio Segmentti tieverkossa.
MATCHES = []
NODE_AREA = {}
for w, ids in pieces:
    t = w.get('tags', {}); g = LineString([nodes[n] for n in ids])
    mt = match(g, t) if g.length > 0 else None
    MATCHES.append(mt)
    if mt and mt[0] in AREA:
        for n in (ids[0], ids[-1]): NODE_AREA[n] = AREA[mt[0]]
for _pi, (w, ids) in enumerate(pieces):
    if _pi % 50000 == 0: log('pala', _pi, '/', len(pieces))
    MUNI = way_muni[w['id']]
    t = w.get('tags', {}); tag = tag_of(t); h = t.get('highway', '')
    ALLOWED = allowed_modes(t)
    if tag not in TAGS: stats[f'tag ei taulukossa: {tag}'] += 1
    g = LineString([nodes[n] for n in ids])
    mt = MATCHES[_pi]
    match_by_tag[tag][0 if mt else 1] += 1; match_by_muni[MUNI][0 if mt else 1] += 1
    lid, m, agree = (mt[0], mt[2], mt[3]) if mt else (None, None, None)
    width = None
    if mt:
        lv = at(LEV.get(lid, []), m)
        if lv: width = lv[0][2]
    def emit(direction, kind, offset_frac, rakennettu=None, modes=(), keep_right=0.0, shift=0.0):
        # direction 1 = OSM-järjestys, -1 = vastaan
        modes = [m for m in modes if m in ALLOWED]
        if not modes: stats['ei sallittua kulkutapaa, ei segmenttiä'] += 1; return
        seq = ids if direction == 1 else ids[::-1]
        line = LineString([nodes[n] for n in seq])
        if offset_frac and width:
            line = line.offset_curve(-width / 100 * offset_frac)  # negatiivinen = oikealle
            if line.geom_type != 'LineString':
                stats['siirto hajosi moniosaiseksi, pisin osa otettu'] += 1
                line = max(line.geoms, key=lambda q: q.length)
        elif offset_frac and not width and False:
            pass
        if offset_frac and not width:
            stats[f'leveys puuttuu, ei siirtoa ({rakennettu or kind})'] += 1
        if shift:  # siirto metreinä OSM-järjestyksen vasemmalle, erotellun pyörätien puolet
            line = line.offset_curve(shift if direction == 1 else -shift)
            if line.geom_type != 'LineString': line = max(line.geoms, key=lambda q: q.length)
        if keep_right:  # jalankulkijat väistävät toisiaan oikealta, tietomalli.md, osio Segmenttien rakennussäännöt
            line = line.offset_curve(-keep_right)
            if line.geom_type != 'LineString': line = max(line.geoms, key=lambda q: q.length)
        p = dict(start_node=seq[0], end_node=seq[-1], tags=kind, nopeusrajoitus=None,
                 nopeusrajoitus_lahde=None, leveys_cm=width, LINK_ID=lid, osm_way=w['id'], rakennettu=rakennettu, liikkumismuodot=','.join(modes))
        if kind not in ('shoulder',) and not rakennettu and h in VEHICLE:
            lim = None
            if mt:
                dirv = agree if direction == 1 else not agree
                want = 2 if dirv else 3
                ok = [r for r in at(NOP.get(lid, []), m) if r[2] in (1, want)]
                if ok: lim = ok[0][3]
            if lim: p['nopeusrajoitus'], p['nopeusrajoitus_lahde'] = lim, 'digiroad'
            elif not mt and (NODE_AREA.get(ids[0]) or NODE_AREA.get(ids[-1])): p['nopeusrajoitus'], p['nopeusrajoitus_lahde'] = NODE_AREA.get(ids[0]) or NODE_AREA.get(ids[-1]), 'alue'
            elif h in ('living_street', 'pedestrian'): p['nopeusrajoitus'], p['nopeusrajoitus_lahde'] = 20, 'laki20'
            elif taajama.contains(g.interpolate(0.5, normalized=True)): p['nopeusrajoitus'], p['nopeusrajoitus_lahde'] = 50, 'taajama50'
            else: p['nopeusrajoitus'], p['nopeusrajoitus_lahde'] = 80, 'ulko80'
        out(p, line, seq, bool(offset_frac and width) or bool(keep_right) or bool(shift))
    if h in VEHICLE:
        # Segmenttien rakennussäännöt, tietomalli.md
        ow = oneway(t)
        if ow == 0 and mt and links[lid][1] in (3, 4):
            ow = (1 if agree else -1) if links[lid][1] == 4 else (-1 if agree else 1)
            stats['ajosuunta Digiroadista'] += 1
        dirs = [ow] if ow else [1, -1]
        no_foot = t.get('foot') in ('no', 'use_sidepath') or h == 'motorway'
        no_bike = t.get('bicycle') in ('no', 'use_sidepath') or h == 'motorway'
        # piennar vain OSM shoulder -tagista, kulkusuunnan oikealle
        sh = t.get('shoulder', '')
        shoulder_dirs = []
        if sh in ('yes', 'both', 'left', 'right') and h != 'motorway' or (h == 'motorway' and sh in ('yes', 'both', 'left', 'right')):
            for dv in dirs:
                side = 'right' if dv == 1 else 'left'
                if sh in ('yes', 'both') or sh == side:
                    shoulder_dirs.append(dv)
        # jalkakäytävät
        walk_elsewhere = False
        built_sides = []
        # sidewalk=yes ilman puolitageja: puoli ei ole tiedossa (OSM wiki Key:sidewalk,
        # "Either both sides or one side"), joten yksi kaksisuuntainen kävelysegmentti
        # ilman sivusiirtoa. Viivoja ei siirretä sattumanvaraisesti. Päätös 5.12.2026, tietomalli.md, osio Segmenttien rakennussäännöt.
        sidewalk_unknown_side = (t.get('sidewalk') == 'yes' and not any(k.startswith('sidewalk:') for k in t)
                                 and not no_foot and w['id'] not in NO_SIDEWALK_WAYS)
        if sidewalk_unknown_side: walk_elsewhere = True
        for side in (() if sidewalk_unknown_side else ('right', 'left')):
            sw = t.get(f'sidewalk:{side}') or t.get('sidewalk:both') or t.get('sidewalk', '')
            if w['id'] in NO_SIDEWALK_WAYS: break
            if sw in ('both', 'yes', side) or t.get('sidewalk', '') in ('both', side):
                if no_foot: stats['jalkakaytava estetty: foot=no/use_sidepath/motorway'] += 1; continue
                seq = ids if True else None; cl = LineString([nodes[n] for n in ids])
                if width:
                    sl = cl.offset_curve((-1 if side == 'right' else 1) * width / 200)
                    if sl.geom_type != 'LineString': sl = max(sl.geoms, key=lambda q: q.length)
                else:
                    sl = cl
                # Jos sillä puolella on jo erikseen piirretty rinnakkainen jalkakäytävä, sitä ei
                # generoida toista kertaa. OSM:ssä erillinen jalkakäytävä pitäisi merkitä tagilla
                # sidewalk:<puoli>=separate, mutta usein tie on tagattu sidewalk=<puoli>. Rinnakkaisuus
                # samoilla rajoilla kuin tagittomalla tiellä. Käyttäjä 6.12.2026: "kumpikin".
                test_line = sl if side == 'right' else LineString(sl.coords[::-1])
                test_centre = cl if side == 'right' else LineString(cl.coords[::-1])
                if parallel_footway(test_centre, test_line, FOOT_DIST_M if h in ('residential', 'unclassified') else FOOT_DIST_BIG_M):
                    walk_elsewhere = True; stats['jalkakaytava tagattu ja piirretty erikseen, ei generoida'] += 1; continue
                built_sides.append(side); walk_elsewhere = True
            elif sw == 'separate':
                walk_elsewhere = True
            elif 'sidewalk' not in t and not any(k.startswith('sidewalk:') for k in t):
                cl = LineString([nodes[n] for n in ids])
                if width:
                    sl = cl.offset_curve((-1 if side == 'right' else 1) * width / 200)
                    if sl.geom_type != 'LineString': sl = max(sl.geoms, key=lambda q: q.length)
                    test_line = sl if side == 'right' else LineString(sl.coords[::-1])
                    test_centre = cl if side == 'right' else LineString(cl.coords[::-1])
                    if parallel_footway(test_centre, test_line, FOOT_DIST_M if h in ('residential', 'unclassified') else FOOT_DIST_BIG_M):
                        walk_elsewhere = True; stats['rinnakkainen piirretty footway, ei rakenneta'] += 1
        # Autosegmentiltä poistetaan bicycle, kun vieressä on pyöräkaista, tietomalli.md, osio Segmenttien rakennussäännöt
        lane_dirs_all = set()
        for side in ('right', 'left'):
            v = t.get(f'cycleway:{side}') or t.get('cycleway:both') or (t.get('cycleway') if side == 'right' or not ow else None)
            if v in ('lane', 'track'): lane_dirs_all.update([ow] if ow else [1 if side == 'right' else -1])
        for dv in dirs:
            modes = ['car']
            if not no_bike and dv not in shoulder_dirs and dv not in lane_dirs_all: modes.append('bicycle')
            elif dv in lane_dirs_all and not no_bike: stats['autosegmentilta bicycle pois: pyorakaista vieressa'] += 1
            if not no_foot and not walk_elsewhere and dv not in shoulder_dirs and h != 'living_street': modes += ['walk', 'running']
            if h == 'living_street': modes = ['car', 'bicycle', 'walk', 'running']
            emit(dv, tag, 0.25 if not ow else 0, modes=modes)
        for dv in shoulder_dirs:
            emit(dv, 'shoulder', 0.5, modes=['bicycle'] + ([] if no_foot else ['walk', 'running']))
        # pyöräkaista ja pyörätie tien ominaisuutena, Segmenttien rakennussäännöt
        for side in ('right', 'left'):
            v = t.get(f'cycleway:{side}') or t.get('cycleway:both') or (t.get('cycleway') if side == 'right' or not ow else None)
            if v not in ('lane', 'track'): continue
            ktag = 'cycle_lane' if v == 'lane' else 'cycleway'
            if ow: lane_dirs = [ow]
            else: lane_dirs = [1 if side == 'right' else -1]
            for dv in lane_dirs:
                right_of_travel = (side == 'right') == (dv == 1)
                stats[f'rakennettu {ktag} ({v}) tiella {tag}'] += 1
                emit(dv, ktag, 0.5 if right_of_travel else -0.5, rakennettu=f'cycleway:{side}={v}', modes=['bicycle'])
        if sidewalk_unknown_side:
            stats[f'rakennettu jalkakaytava, puoli tuntematon: {tag}'] += 2
            for dv in (1, -1): emit(dv, 'footway', 0, rakennettu='sidewalk', modes=['walk', 'running'])
        for side in built_sides:
            stats[f'rakennettu jalkakaytava: {tag}'] += 2
            for dv in (1, -1):
                right_of_travel = (side == 'right') == (dv == 1)
                emit(dv, 'footway', 0.5 if right_of_travel else -0.5, rakennettu='sidewalk', modes=['walk', 'running'])
    elif h in NONMOTOR or tag in NONMOTOR:
        # Liikkumismuodot tageista, tietomalli.md
        bike_no = t.get('bicycle') in ('no', 'use_sidepath')
        if t.get('surface') == 'woodchips':
            modes = ['running']  # pururata
        elif h == 'cycleway':
            modes = ['bicycle'] + (['walk', 'running'] if t.get('foot') in ('designated', 'yes') else [])
        elif h in ('path', 'pedestrian'):
            modes = ([] if bike_no else ['bicycle']) + ['walk', 'running']
        elif h == 'footway':
            modes = (['bicycle'] if t.get('bicycle') in ('yes', 'designated') else []) + ['walk', 'running']
        elif h == 'track':
            modes = ([] if bike_no else ['bicycle']) + ['walk', 'running']
        elif h == 'bridleway':
            modes = (['bicycle'] if t.get('bicycle') in ('yes', 'designated') else []) + ['walk', 'running']
        else:
            modes = ['walk', 'running']
        kr = 0.0  # ei siirtoa ilman tunnettua leveyttä
        try: kr = float(t['width'].replace(',', '.').split()[0]) / 4
        except (KeyError, ValueError, IndexError):
            hw = hki_width(g) if g.length > 0 else None
            if hw: kr = hw / 4
        stats['oikealle siirto OSM width/4' if 'width' in t else ('oikealle siirto Helsinki osan_leveys/4' if kr else 'leveys tuntematon, ei siirtoa')] += 2
        bow = 0
        if h == 'cycleway':
            if re.match(r'^(yes|1|true)$', t.get('oneway', '')) or t.get('oneway:bicycle') == 'yes': bow = 1
            elif t.get('oneway') == '-1' or t.get('oneway:bicycle') == '-1': bow = -1
            if t.get('oneway:bicycle') == 'no': bow = 0
        if bow:
            stats['yksisuuntainen pyoratie: pyorailysegmentteja poistettu'] += 1
            emit(bow, tag, 0, modes=['bicycle'])
            if 'walk' in modes:
                emit(1, tag, 0, modes=['walk', 'running'], keep_right=kr); emit(-1, tag, 0, modes=['walk', 'running'], keep_right=kr)
        elif h == 'cycleway' and t.get('segregated') == 'yes' and 'walk' in modes and kr and street_side(g):
            # Eroteltu pyörätie: pyöräily kadun puoleiselle puolikkaalle ja kävely kadusta poispäin, kumpikin
            # kahteen suuntaan oman puolikkaansa oikealle. Ilman tunnettua leveyttä ei siirretä.
            # Käyttäjä 6.12.2026: "pyörätie on aina kadun puolella".
            ss = street_side(g); half = kr  # kr on neljännes leveydestä eli puolikkaan keskiviivan etäisyys
            stats['eroteltu pyoratie: kavely omalle viivalle kadusta poispain'] += 1
            for dv in (1, -1):
                emit(dv, tag, 0, modes=['bicycle'], keep_right=half / 2, shift=ss * half)
                emit(dv, 'footway', 0, rakennettu='segregated', modes=['walk', 'running'], keep_right=half / 2, shift=-ss * half)
        else:
            if h == 'cycleway' and t.get('segregated') == 'yes': stats['eroteltu pyoratie ilman leveytta tai katua, yhteinen viiva'] += 1
            emit(1, tag, 0, modes=modes, keep_right=kr); emit(-1, tag, 0, modes=modes, keep_right=kr)
    else:
        stats[f'ohitettu highway={h}'] += 1

# Alueet area=yes kuten OpenTripPlannerin areaVisibility, tietomalli.md: reuna on jo
# segmentteina, ja lisaksi suorat segmentit kumpaankin suuntaan niiden reunasolmujen
# valille, jotka ovat yhteisia muiden teiden kanssa, kun suora pysyy alueen sisalla.
# Yli MAX_AREA_NODES solmun alueille ei poikittaisia segmentteja (OTP maxAreaNodes).
MAX_AREA_NODES = 200
from shapely.geometry import Polygon
from shapely.prepared import prep as _prep
edge_pairs = {(ids[0], ids[-1]) for _, ids in pieces}
for w in ways:
    t = w.get('tags', {}); h = t.get('highway', '')
    ring = [n for n in w['nodes'] if n in nodes]
    if t.get('area') != 'yes' or len(ring) < 4 or ring[0] != ring[-1]: continue
    if h not in NONMOTOR: stats[f'alue ohitettu, highway={h}'] += 1; continue
    if len(ring) - 1 > MAX_AREA_NODES: stats['alue yli 200 solmua, ei poikittaisia'] += 1; continue
    poly = Polygon([nodes[n] for n in ring])
    if not poly.is_valid or poly.area == 0: stats['alue virheellinen, ei poikittaisia'] += 1; continue
    inside = _prep(poly.buffer(0.01))
    MUNI = way_muni[w['id']]
    bike_no = t.get('bicycle') in ('no', 'use_sidepath')
    if h in ('path', 'pedestrian'): modes = ([] if bike_no else ['bicycle']) + ['walk', 'running']
    elif h == 'footway': modes = (['bicycle'] if t.get('bicycle') in ('yes', 'designated') else []) + ['walk', 'running']
    elif h == 'cycleway': modes = ['bicycle'] + (['walk', 'running'] if t.get('foot') in ('designated', 'yes') else [])
    else: modes = ['walk', 'running']
    modes = [m for m in modes if m in allowed_modes(t)]
    if not modes: continue
    shared = list(dict.fromkeys(n for n in ring[:-1] if uses[n] > 1))
    for i, a_ in enumerate(shared):
        for b_ in shared[i + 1:]:
            if (a_, b_) in edge_pairs or (b_, a_) in edge_pairs: continue
            line = LineString([nodes[a_], nodes[b_]])
            if not inside.covers(line): continue
            for seq in ([a_, b_], [b_, a_]):
                p = dict(start_node=seq[0], end_node=seq[1], tags=tag_of(t), nopeusrajoitus=None, nopeusrajoitus_lahde=None, liikkumismuodot=','.join(modes))
                out(p, line, seq, False)
                stats['alueen poikittainen segmentti'] += 1


# Kulkutieverkon harmonisointi, tietomalli.md osio Segmenttien rakennussäännöt ja suunnitelma
# autotieverkko-harmonisointi.md. Kunkin kulkutaparyhmän segmentit yhdistetään vähintään ryhmän
# pituisiksi, kun tieverkko sen sallii. Muiden ryhmien rivit pitävät solmunsa: kun rivillä on muitakin
# kulkutapoja, ryhmän kulkutavat erotetaan omalle rivilleen. Käyttäjä 6.12.2026: "katsotaan miten
# saadaan yhdisteltyä kartalla autotiet vähintään 30 metrin pätkiin" ja "kokeillaan näitä".
# Raja on kulkutavan ohitusarvion interpolointi-ikkunan matka: auto 5 pistettä 31 km/h nopeudella
# (mitattu 5.12.), pyöräily 7 pistettä 15 km/h, juoksu 9 pistettä 10 km/h (oletuksia). Kävely ja
# juoksu harmonisoidaan yhdessä samalle kulkuverkolle juoksun rajalla. Käyttäjä 6.12.2026: "Kävely ja
# juoksu yhdessä ja samalla kulkuverkolla."
HARMONIZE_GROUPS = [(('car',), 30.0), (('bicycle',), 25.0), (('walk', 'running'), 22.0)]
def harmonize_segments(group, min_len):
    rows = ROWS
    def length(r): return r['line'].length
    def gm(r): return [m for m in r['modes'] if m in group]
    def in_group(r): return r['alive'] and bool(gm(r))
    # Suojatien ylitys on oma segmenttinsä pyörällä ja jalan, joten sitä ei yhdistetä eikä sen
    # solmuja poisteta. Käyttäjä 6.12.2026: "suojatien ylityksen pitää olla oma segmenttinsä niin
    # pyörällä kuin jalan".
    keep_crossing = 'car' not in group
    def fixed(r): return keep_crossing and (r['s'], r['e']) in CROSS_PAIRS
    protected = set()
    if keep_crossing:
        for r in rows:
            if (r['s'], r['e']) in CROSS_PAIRS: protected |= {r['s'], r['e']}
    # Umpipää on oma segmenttinsä eikä osa tietä. Umpipään haara kuljetaan päästä läpikulkusolmujen
    # kautta ensimmäiseen risteykseen. Jos risteys yhdistetään risteysryhmään, haaraa ei jatketa
    # ryhmän tunnistesolmuun, vaan se alkaa omasta solmustaan ryhmän reunalta pistokkeena.
    # Käyttäjä 6.12.2026: "umpipään pitää ainakin olla oma segmenttinsä, eikä osa tietä." ja
    # "umpipään alkuhan ei ole risteys vaan pistoke, että sillä tavalla menisi ihan oikein".
    nb0 = collections.defaultdict(set)
    for r in rows:
        if in_group(r): nb0[r['s']].add(r['e']); nb0[r['e']].add(r['s'])
    dead_branch = set()
    for d, ns in nb0.items():
        if len(ns) != 1: continue
        prev, cur = d, next(iter(ns))
        dead_branch.add(frozenset((prev, cur)))
        while len(nb0[cur]) == 2:
            nxt = next(iter(nb0[cur] - {prev}))
            prev, cur = cur, nxt
            dead_branch.add(frozenset((prev, cur)))
            if cur == d: break
        dead_branch.add(frozenset((d, cur)))  # läpikulkusolmujen poiston jälkeen haara on yksi rivi
    def take(r, s_, e_, seq, line, changed, tag, lim, modes, taaj):
        # Rivistä r erotetaan ryhmän kulkutavat; muut kulkutavat jäävät alkuperäiselle riville.
        others = [m for m in r['modes'] if m not in group]
        if others: r['modes'] = others
        else: r['alive'] = False
        return {'s': s_, 'e': e_, 'seq': seq, 'line': line, 'changed': changed, 'tag': tag, 'modes': modes, 'lim': lim, 'taaj': taaj, 'alive': True}
    def drop(r): take(r, 0, 0, [], None, False, '', None, [], False)
    # Vaihe 1: läpikulkusolmu eli solmu, jossa on tasan kaksi ryhmälle sallittua naapuria, poistetaan
    # ryhmän riveiltä. Yhdistetty rivi saa pidemmän osansa tagin ja nopeusrajoituksen.
    removed = 0
    changed = True
    while changed:
        changed = False
        into, outof, nb = collections.defaultdict(list), collections.defaultdict(list), collections.defaultdict(set)
        pairs = set()
        for i, r in enumerate(rows):
            if not in_group(r): continue
            into[r['e']].append(i); outof[r['s']].append(i); nb[r['s']].add(r['e']); nb[r['e']].add(r['s'])
            pairs.add((min(r['s'], r['e']), max(r['s'], r['e'])))
        done = set()
        for n, ns in nb.items():
            if len(ns) != 2 or n in done or n in protected: continue
            a_, b_ = ns
            if a_ == b_ or (min(a_, b_), max(a_, b_)) in pairs or a_ in done or b_ in done: continue
            plan = []
            for i in into[n]:
                m = [j for j in outof[n] if rows[j]['e'] != rows[i]['s']]
                if len(m) != 1: plan = None; break
                plan.append((i, m[0]))
            if not plan or len(plan) != len(outof[n]) or len({j for _, j in plan}) != len(plan): continue
            if any(fixed(rows[i]) or fixed(rows[j]) for i, j in plan): continue
            if any(not [m for m in gm(rows[i]) if m in gm(rows[j])] for i, j in plan): continue
            for i, j in plan:
                ri, rj = rows[i], rows[j]
                modes = [m for m in gm(ri) if m in gm(rj)]
                longer = ri if length(ri) >= length(rj) else rj
                line = LineString(list(ri['line'].coords) + list(rj['line'].coords)[1:])
                new = take(ri, ri['s'], rj['e'], ri['seq'] + rj['seq'][1:], line, ri['changed'] or rj['changed'],
                           longer['tag'], longer['lim'], modes, longer['taaj'])
                drop(rj)
                rows.append(new)
            done |= {n, a_, b_}; removed += 1; changed = True
    # Vaihe 2: ryhmän risteykset, joiden välinen segmentti on alle rajan, yhdistetään yhdeksi solmuksi.
    # Tunniste on ryhmän solmu, jossa on eniten ryhmälle sallittuja naapureita, joten uusia tunnisteita
    # ei synny. Sama periaate on OSMnx:n funktiossa consolidate_intersections.
    nb = collections.defaultdict(set)
    for r in rows:
        if in_group(r): nb[r['s']].add(r['e']); nb[r['e']].add(r['s'])
    parent = {}
    def find(x):
        while parent.get(x, x) != x: x = parent[x]
        return x
    for r in rows:
        if in_group(r) and not fixed(r) and r['s'] not in protected and r['e'] not in protected \
                and len(nb[r['s']]) >= 3 and len(nb[r['e']]) >= 3 and length(r) < min_len:
            a_, b_ = find(r['s']), find(r['e'])
            if a_ != b_: parent[a_] = b_
    groups = collections.defaultdict(list)
    for n in list(parent): groups[find(n)].append(n)
    for root in list(groups):
        if root not in groups[root]: groups[root].append(root)
    rep = {}
    for g in groups.values():
        r0 = max(g, key=lambda n: (len(nb[n]), -n))
        for n in g: rep[n] = r0
    # Ryhmän sisäiset rivit suunnattuna verkkona lyhimmän yhteyden hakuun ennen niiden poistoa.
    inner = collections.defaultdict(list)
    for r in rows:
        if in_group(r) and r['s'] in rep and r['e'] in rep and rep[r['s']] == rep[r['e']]:
            inner[r['s']].append(r)
    def shortest(a, b):
        # Lyhin suunnattu yhteys ryhmän sisällä solmusta a solmuun b sisäisiä rivejä pitkin, Dijkstra.
        import heapq
        dist, prev_row, heap = {a: 0.0}, {}, [(0.0, a)]
        while heap:
            d0, u = heapq.heappop(heap)
            if u == b: break
            if d0 > dist.get(u, 1e18): continue
            for r in inner[u]:
                nd = d0 + length(r)
                if nd < dist.get(r['e'], 1e18): dist[r['e']] = nd; prev_row[r['e']] = r; heapq.heappush(heap, (nd, r['e']))
        if b not in prev_row and a != b: return None
        path, x = [], b
        while x != a: path.append(prev_row[x]); x = prev_row[x]['s']
        return path[::-1]
    def chain(path):
        c, sq = [], []
        for r in path:
            pc, ps = list(r['line'].coords), list(r['seq'])
            c, sq = (c + pc[1:], sq + ps[1:]) if c else (pc, ps)
        return c, sq
    internal = 0
    for i in range(len(rows)):
        r = rows[i]
        if not in_group(r) or (r['s'] not in rep and r['e'] not in rep): continue
        if frozenset((r['s'], r['e'])) in dead_branch: continue  # umpipää jää pistokkeeksi
        s_, e_ = rep.get(r['s'], r['s']), rep.get(r['e'], r['e'])
        if s_ == e_:
            drop(r); internal += 1; continue
        c, sq = list(r['line'].coords), list(r['seq'])
        # Viiva jatketaan ryhmän tunnistesolmuun lyhintä yhteyttä ryhmän sisällä, ei suoraa viivaa.
        # Käyttäjä 6.12.2026: "korjaa viuhkat lyhimmällä yhteydellä ryhmän sisällä".
        if s_ != r['s']:
            path = shortest(s_, r['s'])
            if path: pc, ps = chain(path); c, sq = pc + c[1:], ps + sq[1:]
            else: c, sq = [nodes[s_]] + c, [s_] + sq
        if e_ != r['e']:
            path = shortest(r['e'], e_)
            if path: pc, ps = chain(path); c, sq = c + pc[1:], sq + ps[1:]
            else: c, sq = c + [nodes[e_]], sq + [e_]
        rows.append(take(r, s_, e_, sq, LineString(c), True, r['tag'], r['lim'], gm(r), r['taaj']))
    name = '+'.join(group)
    stats[f'harmonisointi {name}: läpikulkusolmuja poistettu'] += removed
    stats[f'harmonisointi {name}: risteysryhmiä yhdistetty'] += sum(1 for g in groups.values() if len(g) > 1)
    stats[f'harmonisointi {name}: ryhmän sisäisiä rivejä poistettu'] += internal
    lens = [length(r) for r in rows if in_group(r)]
    log(f'harmonisointi {name}: rivejä', len(lens), f'alle {min_len:.0f} m', sum(x < min_len for x in lens))
for _group, _min_len in HARMONIZE_GROUPS:
    harmonize_segments(_group, _min_len)
for _r in ROWS:
    if _r['alive']: write_row(_r)
if batch: db.executemany('INSERT INTO segment VALUES (?,?,?,?,?)', batch)
meta = {
    'polygon': str(POLYGON.name) if POLYGON else 'ei rajausta',
    'area': 'Helsinki r34914, Espoo r36097, Vantaa r34920, Kemiönsaari r20579739,20579740,20579742,20579743 (Overpass area, scripts/hae-lahteet.py)',
    'osm_base': json.dumps(osm_base),
    'digiroad': 'Digiroad 2/2026, R-irrotus, maakuntapaketit UUSIMAA.zip ja VARSINAIS-SUOMI.zip, https://tie.digitraffic.fi/roadnetwork/#/digiroad/2026_02/',
    'taajama': 'Digiroad WFS digiroad:dr_taajama_alueet, https://avoinapi.vaylapilvi.fi/vaylatiedot/digiroad/ows',
    'directed': 'true: rivi start_node -> end_node on yksi kulkusuunta',
    'geometry': 'little-endian Int32 lon,lat, kiintopiste 1e-7 astetta',
    'rules': 'scripts/build-network.py, tietomalli.md Segmenttien rakennussäännöt ja Liikkumismuodot tageista',
    'helsinki': 'Helsinki avoindata:YLRE_Katu_ja_viherosat_kevytliikenne_alue osan_leveys, CC BY 4.0',
    'attribution': '© OpenStreetMapin tekijät, ODbL\nSource: Fintraffic, digitraffic.fi, license CC 4.0 BY\nHelsingin kaupunki, CC BY 4.0',
}
db.executemany('INSERT INTO meta VALUES (?,?)', meta.items()); db.commit()
db.execute('VACUUM'); db.close()
log('DB valmis', os.path.getsize(OUT_DB))

L = [f'OSM ways {len(ways)}, paloja ennen katkaisua {n_pieces_before}, katkaisun jälkeen {len(pieces)}, segmenttejä {sum(C_TOT.values())}',
     f'renkaita ja silmukoita katkaistu {split_count}, saman solmuparin tai silmukan paloja jäljellä {dup_left}',
     f'Digiroad-linkkejä {len(links)}', f'osm_base {osm_base}', '', 'Segmentit kunnittain:']
L += [f'  {m}: {C_TOT[m]}' for m in MUNIS]
def table(title, C):
    keys = sorted({k for (_, k) in C}, key=lambda k: -sum(C[(m, k)] for m in MUNIS))
    r = ['', title, '  ' + 'arvo'.ljust(34) + ''.join(m[:11].rjust(12) for m in MUNIS) + 'YHT'.rjust(10)]
    for k in keys: r.append('  ' + str(k).ljust(34) + ''.join(str(C[(m, k)]).rjust(12) for m in MUNIS) + str(sum(C[(m, k)] for m in MUNIS)).rjust(10))
    return r
L += table('Segmentit tageittain:', C_TAG)
L += table('Liikkumismuodot:', C_MODE)
L += table('Nopeusrajoituksen lähde (autosegmentit):', C_SRC)
L += ['', f'Liitos (tol {TOL_M} m, suuntima {BEARING_DEG} astetta), palat matched/unmatched:']
tm = sum(v[0] for v in match_by_tag.values()); tu = sum(v[1] for v in match_by_tag.values())
L += [f'  YHT {tm}/{tu} ({100*tm/(tm+tu):.1f} %)'] + [f'  {m}: {v[0]}/{v[1]} ({100*v[0]/max(1,sum(v)):.1f} %)' for m, v in match_by_muni.items()]
L += ['  tageittain:'] + [f'    {k}: {v[0]}/{v[1]} ({100*v[0]/max(1,sum(v)):.0f} %)' for k, v in sorted(match_by_tag.items(), key=lambda kv: -sum(kv[1]))]
L += ['', 'Muut:'] + [f'  {k}: {v}' for k, v in stats.most_common()]
print('\n'.join(L))

log('valmis')
