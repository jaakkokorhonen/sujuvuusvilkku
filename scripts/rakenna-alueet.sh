#!/bin/sh
# Rakentaa postinumeroalueittain pohjakartan (pmtiles) ja tieverkon (db).
# Ajo: scripts/rakenna-alueet.sh LAHDEKANSIO RAJAKANSIO ULOSKANSIO [ALUE ...]
#   LAHDEKANSIO  kansio, jossa geofabrik/ ja tieverkko-lahteet/ (digiroad, liikennemerkit, taajama.json, helsinki-kevytliikenne.json)
#   RAJAKANSIO   Paavo-postinumerorajat, yksi ALUE.geojson per alue, ominaisuudet posti_alue ja kunta
#   ULOSKANSIO   valmiit ALUE.db ja ALUE.pmtiles, työtiedostot kansiossa ULOSKANSIO/tyo
#   ALUE         rakennettavat postinumerot, oletuksena kaikki rajakansion alueet
# Lähde on Geofabrikin Suomen pbf. Tie mukaan kokonaan, jos se ylittää rajan (osmium complete_ways).
# Kunnan raja on sen postinumeroalueiden yhdiste. Kunnat rajataan kuuden erissä, koska 53 kuntaa
# kerralla loppui muistiin (osmium Killed: 9).
# Ympäristö: PROTOMAPS_URL (oletus 20261203), MAXZOOM (oletus 12), ERAKOKO (oletus 6).
set -e
[ $# -ge 3 ] || { sed -n '2,13p' "$0"; exit 2; }
LAHDE=$(cd "$1" && pwd); RAJAT=$(cd "$2" && pwd); mkdir -p "$3"; OUT=$(cd "$3" && pwd); shift 3
HERE=$(cd "$(dirname "$0")" && pwd)
PROTOMAPS_URL=${PROTOMAPS_URL:-https://build.protomaps.com/20261203.pmtiles}
MAXZOOM=${MAXZOOM:-12}; ERAKOKO=${ERAKOKO:-6}
G=$LAHDE/geofabrik; PBF=$G/finland-latest.osm.pbf
TYO=$OUT/tyo; mkdir -p "$TYO/kunnat" "$TYO/rajat" "$TYO/lahteet/osm"
if [ ! -s "$PBF" ]; then
  mkdir -p "$G"
  curl -fL -o "$PBF" https://download.geofabrik.de/europe/finland-latest.osm.pbf
  curl -fL -o "$PBF.md5" https://download.geofabrik.de/europe/finland-latest.osm.pbf.md5
fi
[ "$(md5 -q "$PBF" 2>/dev/null || md5sum "$PBF" | cut -d' ' -f1)" = "$(cut -d' ' -f1 "$PBF.md5")" ] || { echo md5-virhe; exit 1; }
TS=$(osmium fileinfo -g header.option.osmosis_replication_timestamp "$PBF"); echo "OSM $TS"
HW=motorway,motorway_link,trunk,trunk_link,primary,primary_link,secondary,secondary_link,tertiary,tertiary_link,unclassified,residential,living_street,service,track,path,steps,pedestrian,platform,footway,cycleway,bridleway,winter_road,ice_road
[ "$TYO/tiet.pbf" -nt "$PBF" ] || osmium tags-filter -O -o "$TYO/tiet.pbf" "$PBF" w/highway=$HW
# Alueet, niiden kunnat ja kuntarajat. Tulostaa rivit "ALUE KUNTA".
uv run -q --no-project --with shapely python -I - "$RAJAT" "$TYO" "$ERAKOKO" "$@" > "$TYO/alueet.txt" <<'PY'
import json, glob, sys, collections, os
from shapely.geometry import shape, mapping
from shapely.ops import unary_union
R, T, N = sys.argv[1], sys.argv[2], int(sys.argv[3]); want = set(sys.argv[4:])
NIMET = {'091': 'Helsinki', '049': 'Espoo', '092': 'Vantaa', '322': 'Kemionsaari'}
def feat(f):
    d = json.load(open(f)); return d['features'][0] if d['type'] == 'FeatureCollection' else d
g = collections.defaultdict(list); alueet = []
for f in sorted(glob.glob(R + '/*.geojson')):
    ft = feat(f); p = ft['properties']; k = p['kunta']; a = p['posti_alue']
    g[k].append(shape(ft['geometry']))
    if not want or a in want:
        alueet.append((a, NIMET.get(k, 'k' + k), k))
        json.dump({'type': 'Feature', 'properties': p, 'geometry': ft['geometry']}, open(f"{T}/rajat/{a}.geojson", 'w'))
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
for c in "$TYO"/kunnat/era*.json; do osmium extract -O -s complete_ways -c "$c" "$TYO/tiet.pbf"; echo "rajattu $(basename "$c")"; done
# build-network.py lukee LAHDE/osm, digiroad ym.: linkitetään lähteet ja kirjoitetaan osm omaan kansioon.
for x in "$LAHDE"/tieverkko-lahteet/*; do [ "$(basename "$x")" = osm ] || ln -sfn "$x" "$TYO/lahteet/$(basename "$x")"; done
for m in $(cut -d' ' -f2 "$TYO/alueet.txt" | sort -u); do
  uv run -q --no-project --with osmium python -I "$HERE/osm2json.py" "$TYO/kunnat/$m.osm.pbf" "$TYO/lahteet/osm/$m.json" "$TS"
done
while read -r a m; do
  MUNIS=$m uv run -q --no-project --with pyshp --with shapely --with pyproj python -I "$HERE/build-network.py" "$TYO/lahteet" "$OUT/$a.db" --polygon "$TYO/rajat/$a.geojson" > "$TYO/$a.db.log" 2>&1 && echo "valmis $a.db" || { echo "virhe $a.db, katso $TYO/$a.db.log"; exit 1; }
  pmtiles extract "$PROTOMAPS_URL" "$OUT/$a.pmtiles" --region="$TYO/rajat/$a.geojson" --maxzoom="$MAXZOOM" > "$TYO/$a.pmtiles.log" 2>&1 && echo "valmis $a.pmtiles" || { echo "virhe $a.pmtiles, katso $TYO/$a.pmtiles.log"; exit 1; }
done < "$TYO/alueet.txt"
