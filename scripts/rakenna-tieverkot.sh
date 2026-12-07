#!/bin/sh
# Rakentaa postinumeroalueittaiset tieverkot DuckDB-lähdetietokannan kautta, issue 40.
# Ajo: scripts/rakenna-tieverkot.sh LAHDEKANSIO RAJAKANSIO ULOSKANSIO [ALUE ...]
#   LAHDEKANSIO  geofabrik/finland-latest.osm.pbf ja tieverkko-lahteet/ (digiroad, liikennemerkit, taajama.json, helsinki-kevytliikenne.json)
#   RAJAKANSIO   postinumerot/*.geojson ja kunnat/*.geojson, sessiorepon lahteet/rajat
#   ULOSKANSIO   valmiit ALUE.db, työtiedostot kansiossa ULOSKANSIO/tyo
#   ALUE         rakennettavat postinumerot, oletuksena kaikki
# Vaiheet: 1 lahteet-duckdb.py, 2 Rust-ohjelma tieverkko/ rakentaa koko alueen ja kirjoittaa ALUE.db-tiedostot, issue 42.
# Mitattu 7.12.2026, 580 aluetta: vaihe 1 noin 30 s, vaihe 2 102 s ja 4,8 Gt muistia.
# Rust-käännös tarvitsee DuckDB-kirjaston, macOS:llä brew install duckdb.
# Levyä tarvitaan noin 4 Gt. Pohjakartat tekee scripts/rakenna-alueet.sh.
set -e
[ $# -ge 3 ] || { sed -n '2,10p' "$0"; exit 2; }
LAHDE=$(cd "$1" && pwd); RAJAT=$(cd "$2" && pwd); mkdir -p "$3"; OUT=$(cd "$3" && pwd); shift 3
ls "$RAJAT"/postinumerot/*.geojson > /dev/null 2>&1 || { echo "rajoja ei löytynyt: $RAJAT/postinumerot/*.geojson" >&2; exit 1; }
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
LIB=$(brew --prefix 2>/dev/null)/lib
(cd "$HERE/../tieverkko" && DUCKDB_LIB_DIR=$LIB PKG_CONFIG_PATH=$LIB/pkgconfig cargo build -q --release)
if [ $# -eq 0 ]; then
  for f in "$RAJAT"/postinumerot/*.geojson; do n=${f##*/}; set -- "$@" "${n%%-*}"; done
fi
"$HERE/../tieverkko/target/release/tieverkko" "$TYO/lahteet.duckdb" "$RAJAT" "$OUT" "$@"
rm -rf "$TYO/duck-tmp"
n=0; for f in "$OUT"/*.db; do n=$((n + 1)); done
echo "valmis: $n aluetta kansiossa $OUT"
