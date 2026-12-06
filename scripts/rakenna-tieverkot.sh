#!/bin/sh
# Rakentaa postinumeroalueittaiset tieverkot DuckDB-lähdetietokannan kautta, issue 40.
# Ajo: scripts/rakenna-tieverkot.sh LAHDEKANSIO RAJAKANSIO ULOSKANSIO [ALUE ...]
#   LAHDEKANSIO  geofabrik/finland-latest.osm.pbf ja tieverkko-lahteet/ (digiroad, liikennemerkit, taajama.json, helsinki-kevytliikenne.json)
#   RAJAKANSIO   postinumerot/*.geojson ja kunnat/*.geojson, sessiorepon lahteet/rajat
#   ULOSKANSIO   valmiit ALUE.db, työtiedostot kansiossa ULOSKANSIO/tyo
#   ALUE         rakennettavat postinumerot, oletuksena kaikki
# Vaiheet: 1 lahteet-duckdb.py, 2 build-network.py --duckdb koko alueelle, 3 jaa-alueet.py.
# Mitattu 6.12.2026: 41 s ja 2,4 Gt, 643 s ja 5,2 Gt, 81 s ja 3,7 Gt muistia.
# Levyä tarvitaan noin 4 Gt. Pohjakartat tekee scripts/rakenna-alueet.sh.
set -e
[ $# -ge 3 ] || { sed -n '2,10p' "$0"; exit 2; }
LAHDE=$(cd "$1" && pwd); RAJAT=$(cd "$2" && pwd); mkdir -p "$3"; OUT=$(cd "$3" && pwd); shift 3
HERE=$(cd "$(dirname "$0")" && pwd)
TYO=$OUT/tyo; mkdir -p "$TYO"
PBF=$LAHDE/geofabrik/finland-latest.osm.pbf
if [ ! -s "$PBF" ]; then
  mkdir -p "$LAHDE/geofabrik"
  curl -fL -o "$PBF" https://download.geofabrik.de/europe/finland-latest.osm.pbf
  curl -fL -o "$PBF.md5" https://download.geofabrik.de/europe/finland-latest.osm.pbf.md5
fi
[ "$(md5 -q "$PBF" 2>/dev/null || md5sum "$PBF" | cut -d' ' -f1)" = "$(cut -d' ' -f1 "$PBF.md5")" ] || { echo md5-virhe; exit 1; }
echo "vapaata levyä: $(df -h "$OUT" | tail -1 | awk '{print $4}')"
uv run -q --no-project --with duckdb python -I "$HERE/lahteet-duckdb.py" "$LAHDE" "$RAJAT" "$TYO/lahteet.duckdb" "$TYO/duck-tmp"
uv run -q --no-project --with duckdb --with pyshp --with shapely --with pyproj python -I "$HERE/build-network.py" --duckdb "$TYO/lahteet.duckdb" "$TYO/koko.db"
uv run -q --no-project --with duckdb --with shapely --with numpy python -I "$HERE/jaa-alueet.py" "$TYO/koko.db" "$TYO/lahteet.duckdb" "$OUT" "$@"
rm -rf "$TYO/koko.db" "$TYO/duck-tmp"
echo "valmis: $(ls "$OUT"/*.db | wc -l | tr -d ' ') aluetta kansiossa $OUT"
