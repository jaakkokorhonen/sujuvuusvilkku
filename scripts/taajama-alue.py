# /// script
# requires-python = ">=3.11"
# dependencies = ["pyshp", "shapely", "pyproj"]
# ///
"""Taajama-alue Digiroadin nopeusrajoituksista segmentin nopeusrajoituksen oletusarvoa varten.

Tieliikennelaki 729/2018 9 §: taajamassa 50 km/h ja taajaman ulkopuolella 80 km/h, jos
liikennemerkillä ei ole osoitettu muuta. Digiroadissa taajama on vain liikennemerkkeinä
E22 ja E23, joten alue muodostetaan teistä, joiden nopeusrajoitus on enintään 50 km/h.
Aluerajat piirretään geojsoneiksi ja tallennetaan käytettäväksi segmentti tieverkossa nopeusrajoituksien
populoimiseksi. Päätös 5.12.2026, tietomalli.md, osio Segmentti tieverkossa.

Ajo: uv run scripts/taajama-alue.py <Digiroad R -kansio>
Kansio on Digiroad 2/2026 R -irrotuksen maakuntapaketit UUSIMAA.zip ja VARSINAIS-SUOMI.zip
purettuina, https://tie.digitraffic.fi/roadnetwork/#/digiroad/2026_02/. Tarvitaan tiedostot
*/DR_NOPEUSRAJOITUS.*. Lisenssi CC BY 4.0, Source: Fintraffic, digitraffic.fi.
"""
import glob, json, sys
import shapefile
from shapely.geometry import LineString, MultiPolygon, Polygon, mapping
from shapely.ops import unary_union
from shapely import transform as stransform, orient_polygons
from pyproj import Transformer

KUNNAT = {91: "Helsinki", 49: "Espoo", 92: "Vantaa", 322: "Kemiönsaari"}
PUSKURI_M = 50  # oletus ilman lähdettä, tulos hyväksytty 5.12.2026
YKSINKERTAISTUS_M = 5  # oletus ilman lähdettä, pienentää tiedostoa
OUT = "scripts/taajama-alue.geojson"

tr = Transformer.from_crs(3067, 4326, always_xy=True)
lines = {k: [] for k in KUNNAT}
for f in glob.glob(f"{sys.argv[1]}/**/DR_NOPEUSRAJOITUS.shp", recursive=True):
    for sr in shapefile.Reader(f[:-4], encoding="utf-8").iterShapeRecords():
        d = sr.record.as_dict()
        if d["KUNTAKOODI"] in KUNNAT and d["ARVO"] <= 50 and len(sr.shape.points) > 1:
            lines[d["KUNTAKOODI"]].append(LineString([p[:2] for p in sr.shape.points]))
feats = []
for k, name in KUNNAT.items():
    g = unary_union([l.buffer(PUSKURI_M) for l in lines[k]])
    polys = [g] if isinstance(g, Polygon) else list(g.geoms)
    g = MultiPolygon([Polygon(p.exterior) for p in polys]).buffer(0).simplify(YKSINKERTAISTUS_M)
    w = stransform(g, lambda c: [[round(x, 6), round(y, 6)] for x, y in zip(*tr.transform(c[:, 0], c[:, 1]))])
    w = orient_polygons(w, exterior_cw=False)  # RFC 7946: ulkokehä vastapäivään
    feats.append({"type": "Feature", "geometry": mapping(w), "properties": {
        "kunta": name, "KUNTAKOODI": k, "nopeusrajoitus": 50}})
json.dump({"type": "FeatureCollection", "properties": {
    "kuvaus": f"Taajama-alue: Digiroad 2/2026 nopeusrajoitukset ARVO <= 50 km/h, puskuri {PUSKURI_M} m, aukot täytetty, yksinkertaistus {YKSINKERTAISTUS_M} m. Alueen ulkopuolella oletus 80 km/h, tieliikennelaki 9 §.",
    "lahde": "Source: Fintraffic, digitraffic.fi, license CC 4.0 BY"}, "features": feats},
    open(OUT, "w"), ensure_ascii=False)
print(OUT, {f["properties"]["kunta"]: len(f["geometry"]["coordinates"]) for f in feats})
