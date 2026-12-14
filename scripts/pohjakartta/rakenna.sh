#!/usr/bin/env bash
# Rakentaa sujuvuusvilkun pohjakartan alueelle 00430 omalla Planetiler-profiililla.
# Profiili on Protomaps basemaps v4.15.2, commit 42ffaaa4a85a41bfcb23e43cc0f5b492a5eca123,
# ja siihen on lisätty basemaps-v4.15.2-sujuvuusvilkku.patch.
#
# Ympäristömuuttujat.
#   KARTTADATA    datakansio, oletus ./karttadata
#   BASEMAPS_SRC  basemaps-kloonin paikka, oletus ./basemaps
#   OSM_PBF       Suomen OSM-ote, oletus $KARTTADATA/finland-latest.osm.pbf
#   JAVA_HOME     Java 21, oletus java PATHista
#   TMPDIR        väliaikaiskansion juuri, oletus /tmp
set -euo pipefail
KARTTADATA="${KARTTADATA:-./karttadata}"
BASEMAPS_SRC="${BASEMAPS_SRC:-./basemaps}"
OSM_PBF="${OSM_PBF:-$KARTTADATA/finland-latest.osm.pbf}"
SKRIPTI="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
P="$KARTTADATA/planetiler"
TMP="${TMPDIR:-/tmp}/planetiler-00430"
JAVA=java
MVN_ENV=()
if [ -n "${JAVA_HOME:-}" ]; then
  JAVA="$JAVA_HOME/bin/java"
  MVN_ENV=(env "JAVA_HOME=$JAVA_HOME")
fi

df -h / "$KARTTADATA"

# 1. Profiili. Klooni kannattaa pitää levyllä, jossa ei ole ._-tiedostoja, koska ne rikkovat gitin.
if [ ! -d "$BASEMAPS_SRC" ]; then
  git clone https://github.com/protomaps/basemaps.git "$BASEMAPS_SRC"
  git -C "$BASEMAPS_SRC" checkout 42ffaaa4a85a41bfcb23e43cc0f5b492a5eca123
  git -C "$BASEMAPS_SRC" apply "$SKRIPTI/basemaps-v4.15.2-sujuvuusvilkku.patch"
fi
(cd "$BASEMAPS_SRC/tiles" && ${MVN_ENV[@]+"${MVN_ENV[@]}"} mvn -q clean package -DskipTests)

# 2. Alueen 00430 raja ja OSM-ote.
mkdir -p "$P/data/sources" "$TMP"
cd "$P"
python3 -I -c '
import json,sys
d=json.load(open(sys.argv[1]))
f=[x for x in d["features"] if x["properties"]["posti_alue"]=="00430"][0]
json.dump({"type":"FeatureCollection","features":[f]},open("alue-00430.geojson","w"))' "$KARTTADATA/rajat/pno_2026.json"
osmium extract -p alue-00430.geojson -s smart --overwrite -o data/sources/alue-00430.osm.pbf "$OSM_PBF"

# 3. Tiilet. Kansiossa data/sources pitää olla natural_earth_vector.gpkg.zip,
#    daylight-landcover.gpkg, qrank.csv.gz ja pgf-encoding.zip.
"$JAVA" -Xmx4g -jar "$(cd "$BASEMAPS_SRC" && pwd)/tiles/target/protomaps-basemap-HEAD-with-deps.jar" \
  --area=alue-00430 \
  --bounds=24.87894836,60.23466878,24.91235936,60.27113447 \
  --clip=alue-00430.geojson --minzoom=11 --maxzoom=15 \
  --osm_water_path="$KARTTADATA/tiilipohja/osmdata/water-polygons-suomi.gpkg" \
  --osm_land_path="$KARTTADATA/tiilipohja/osmdata/land-polygons-suomi.gpkg" \
  --tmpdir="$TMP" --force > rakennus.log 2>&1
ls -la "$P/alue-00430.pmtiles"
