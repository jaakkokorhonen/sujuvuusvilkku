#!/bin/sh
# Rakentaa postinumeroalueittain pohjakartan (pmtiles). Tieverkot tekee scripts/rakenna-tieverkot.sh.
# Ajo: scripts/rakenna-alueet.sh LAHDEKANSIO RAJAKANSIO ULOSKANSIO [ALUE ...]
#   LAHDEKANSIO  ei käytössä, sama kutsu kuin scripts/rakenna-tieverkot.sh
#   RAJAKANSIO   sama kuin scripts/rakenna-tieverkot.sh: postinumerot/*.geojson, Paavo-postinumerorajat, ominaisuudet posti_alue ja kunta
#   ULOSKANSIO   valmiit ALUE.pmtiles, työtiedostot kansiossa ULOSKANSIO/tyo
#   ALUE         rakennettavat postinumerot, oletuksena kaikki rajakansion alueet
# Ympäristö: PROTOMAPS_URL (oletus 20261203), MAXZOOM (oletus 12), ERAKOKO (oletus 6).
set -e
[ $# -ge 3 ] || { sed -n '2,8p' "$0"; exit 2; }
RAJAT=$(cd "$2" && pwd); mkdir -p "$3"; OUT=$(cd "$3" && pwd); shift 3
TYO=$OUT/tyo; mkdir -p "$TYO/kunnat" "$TYO/rajat"
PROTOMAPS_URL=${PROTOMAPS_URL:-https://build.protomaps.com/20261203.pmtiles}
MAXZOOM=${MAXZOOM:-12}; ERAKOKO=${ERAKOKO:-6}
# Alueet, niiden kunnat ja kuntarajat. Tulostaa rivit "ALUE KUNTA".
uv run -q --no-project --with shapely python -I - "$RAJAT" "$TYO" "$ERAKOKO" "$@" > "$TYO/alueet.txt" <<'PY'
import json, glob, sys, collections, os
from shapely.geometry import shape, mapping
from shapely.ops import unary_union
R, T, N = sys.argv[1], sys.argv[2], int(sys.argv[3]); want = set(sys.argv[4:])
NIMET = {'091': 'Helsinki', '049': 'Espoo', '092': 'Vantaa', '322': 'Kemionsaari', '698': 'Rovaniemi'}
def feat(f):
    d = json.load(open(f)); return d['features'][0] if d['type'] == 'FeatureCollection' else d
g = collections.defaultdict(list); alueet = []
for f in sorted(glob.glob(R + '/postinumerot/*.geojson')):
    ft = feat(f); p = ft['properties']; k = p['kunta']; a = p['posti_alue']
    g[k].append(shape(ft['geometry']))
    if not want or a in want:
        alueet.append((a, NIMET.get(k, 'k' + k), k))
        json.dump({'type': 'Feature', 'properties': p, 'geometry': ft['geometry']}, open(f"{T}/rajat/{a}.geojson", 'w'))
if not alueet: sys.exit('rajoja ei löytynyt: ' + R + '/postinumerot/*.geojson')
if want and {a for a, _, _ in alueet} != want: sys.exit('alueita ei löytynyt: ' + ' '.join(sorted(want - {a for a, _, _ in alueet})))
kunnat = sorted({k for _, _, k in alueet}); ex = []
for k in kunnat:
    name = NIMET.get(k, 'k' + k); p = f'{T}/kunnat/{name}.geojson'
    json.dump({'type': 'Feature', 'properties': {}, 'geometry': mapping(unary_union(g[k]))}, open(p, 'w'))
    ex.append({'output': f'{name}.osm.pbf', 'polygon': {'file_name': p, 'file_type': 'geojson'}})
for i in range(0, len(ex), N):
    json.dump({'directory': f'{T}/kunnat', 'extracts': ex[i:i+N]}, open(f'{T}/kunnat/era{i//N:02d}.json', 'w'))
for a, m, k in alueet: print(a, m)
PY
[ -s "$TYO/alueet.txt" ] || { echo "yhtään aluetta ei löytynyt" >&2; exit 1; }
while read -r a _; do
  if pmtiles extract "$PROTOMAPS_URL" "$OUT/$a.pmtiles" --region="$TYO/rajat/$a.geojson" --maxzoom="$MAXZOOM" > "$TYO/$a.pmtiles.log" 2>&1; then echo "valmis $a.pmtiles"; else echo "virhe $a.pmtiles, katso $TYO/$a.pmtiles.log"; exit 1; fi
done < "$TYO/alueet.txt"
