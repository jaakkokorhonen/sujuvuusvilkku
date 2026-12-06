"""Piirtää kahden rakennuksen eroavat segmentit alueittain GeoJSONiksi ja PNG-kuvaksi. Ei käytä kielimallia.
Ajo: uv run --no-project --with matplotlib python -I scripts/piirra-erot.py VANHA_KANSIO UUSI_KANSIO ULOSKANSIO ALUE [ALUE ...]
Segmentti tunnistetaan parista start_node end_node. Tiedosto ULOS/ALUE.geojson sisältää segmentit,
jotka ovat vain vanhassa tai vain uudessa, ominaisuuksina puoli, start_node, end_node, tags ja pisteitä
alueen sisällä. ULOS/ALUE.png näyttää alueen rajan mustalla, vain vanhan punaisella ja vain uuden sinisellä.
Rajat luetaan tiedostosta public/postinumerot.geojson.
"""
import sqlite3, sys, json, os, struct
import matplotlib; matplotlib.use('Agg'); import matplotlib.pyplot as plt
from matplotlib.path import Path as MPath
OLD, NEW, OUT, alueet = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
os.makedirs(OUT, exist_ok=True)
REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
rajat = {f['properties']['posti_alue']: f for f in json.load(open(os.path.join(REPO, 'public/postinumerot.geojson')))['features']}

def coords(blob):  # sama koodaus kuin src/network.ts decodeGeometry
    v = struct.unpack(f'<{len(blob) // 4}i', blob); return [(v[i] / 1e7, v[i + 1] / 1e7) for i in range(0, len(v), 2)]
def lue(p):
    c = sqlite3.connect(f'file:{p}?mode=ro', uri=True)
    r = {(s, e): (coords(g), t) for s, e, g, t in c.execute('SELECT start_node, end_node, geometry, tags FROM segment')}
    c.close(); return r
def rings(f):
    g = f['geometry']; polys = [g['coordinates']] if g['type'] == 'Polygon' else g['coordinates']
    return [p[0] for p in polys]

yht = []
for a in alueet:
    o, n = lue(f'{OLD}/{a}.db'), lue(f'{NEW}/{a}.db')
    paths = [MPath(r) for r in rings(rajat[a])]
    inside = lambda pts: sum(any(p.contains_point(q) for p in paths) for q in pts)
    feats = []
    for puoli, src, other in (('vain_vanhassa', o, n), ('vain_uudessa', n, o)):
        for k in sorted(set(src) - set(other)):
            pts, tags = src[k]
            feats.append({'type': 'Feature', 'geometry': {'type': 'LineString', 'coordinates': pts},
                          'properties': {'puoli': puoli, 'start_node': k[0], 'end_node': k[1], 'tags': tags, 'pisteita': len(pts), 'pisteita_alueella': inside(pts)}})
    json.dump({'type': 'FeatureCollection', 'features': feats}, open(f'{OUT}/{a}.geojson', 'w'))
    fig, ax = plt.subplots(figsize=(10, 10))
    for r in rings(rajat[a]): ax.plot(*zip(*r), color='black', lw=1)
    for f in feats:
        ax.plot(*zip(*f['geometry']['coordinates']), color='red' if f['properties']['puoli'] == 'vain_vanhassa' else 'blue', lw=1.2)
    vv = sum(f['properties']['puoli'] == 'vain_vanhassa' for f in feats)
    ax.set_title(f'{a}: vain vanhassa {vv} punainen, vain uudessa {len(feats) - vv} sininen'); ax.set_aspect(2)
    fig.savefig(f'{OUT}/{a}.png', dpi=110, bbox_inches='tight'); plt.close(fig)
    nolla = sum(1 for f in feats if f['properties']['pisteita_alueella'] == 0)
    yht.append((a, vv, len(feats) - vv, nolla)); print(a, 'vain vanhassa', vv, 'vain uudessa', len(feats) - vv, 'ei pisteitä alueella', nolla)
