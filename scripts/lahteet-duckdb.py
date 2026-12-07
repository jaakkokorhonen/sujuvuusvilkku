"""Rakennuksen lähdetietokanta lahteet.duckdb, issue 40 ja tietomalli.md Rakennuksen lähdetietokanta.
Lukee OSM:n tiet ja niiden solmut Geofabrikin pbf:stä, Digiroadin linkit, leveydet, nopeusrajoitukset ja
liikennemerkit, taajama-alueet, Helsingin kevytliikennealueet sekä postinumero- ja kuntarajat.
Ajo: uv run --no-project --with duckdb python -I scripts/lahteet-duckdb.py LAHDE_KANSIO RAJAKANSIO ULOS.duckdb [TEMP_KANSIO]
  LAHDE_KANSIO  geofabrik/finland-latest.osm.pbf ja tieverkko-lahteet/ (digiroad, liikennemerkit, taajama.json, helsinki-kevytliikenne.json)
  RAJAKANSIO    postinumerot/*.geojson ja kunnat/*.geojson
OSM:n aikaleima luetaan pbf:n otsakkeesta komennolla osmium fileinfo tauluun lahde_meta.
ST_Read ei hyväksy tähtipolkuja, joten tiedostot luetellaan yksitellen.
"""
import sys, glob, subprocess, time
from pathlib import Path
import duckdb

LAHDE, RAJAT, OUT = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
TMP = sys.argv[4] if len(sys.argv) > 4 else str(OUT.parent / 'duck-tmp')
PBF = LAHDE / 'geofabrik' / 'finland-latest.osm.pbf'
TV = LAHDE / 'tieverkko-lahteet'
# Sama highway-lista kuin scripts/rakenna-alueet.sh osmium tags-filter
HW = 'motorway motorway_link trunk trunk_link primary primary_link secondary secondary_link tertiary tertiary_link unclassified residential living_street service track path steps pedestrian platform footway cycleway bridleway winter_road ice_road'.split()
# Solmujen rajaussuorakulmio lon_min,lon_max,lat_min,lat_max. Oletus on Uudenmaan ja Varsinais-Suomen
# suorakulmio, latauskoe 6.12.2026 issue 40. Muut alueet antavat ympäristömuuttujan LAHDE_BBOX, esimerkiksi Rovaniemi 24.2,27.9,65.9,67.5.
import os
BBOX = tuple(float(x) for x in os.environ.get('LAHDE_BBOX', '20.9,26.7,59.7,61.2').split(','))

def q(s): return "'" + str(s).replace("'", "''") + "'"
def read_all(files):
    if not files: sys.exit('tiedostoja ei löytynyt')
    return ' UNION ALL BY NAME '.join(f'SELECT * FROM ST_Read({q(f)})' for f in files)

T0 = time.time()
def run(con, name, sql):
    t = time.time(); con.execute(sql); print(f'{name} {time.time() - t:.1f} s', flush=True)

if OUT.exists(): OUT.unlink()
con = duckdb.connect(str(OUT))
con.execute('INSTALL spatial; LOAD spatial')
con.execute(f'SET temp_directory={q(TMP)}; SET preserve_insertion_order=false')
ts = subprocess.run(['osmium', 'fileinfo', '-g', 'header.option.osmosis_replication_timestamp', str(PBF)], capture_output=True, text=True, check=True).stdout.strip()
con.execute('CREATE TABLE lahde_meta (key VARCHAR PRIMARY KEY, value VARCHAR)')
con.execute('INSERT INTO lahde_meta VALUES (?, ?)', ['osm_base', ts])
# Tieverkkotiedoston meta-rivit area ja digiroad kertovat OSM-otteen rajauksen ja Digiroadin maakuntapaketit. Alueen raja on rivillä polygon.
paketit = sorted({Path(f).parts[-3] for f in glob.glob(str(TV / 'digiroad' / '*' / '*' / 'DR_LINKKI.shp'))})
con.execute('INSERT INTO lahde_meta VALUES (?, ?)', ['area', 'Geofabrik finland-latest rajattuna postinumeroalueen rajaan'])
con.execute('INSERT INTO lahde_meta VALUES (?, ?)', ['digiroad', 'Digiroad 2/2026, R-irrotus, maakuntapaketit ' + ', '.join(p + '.zip' for p in paketit) + ', https://tie.digitraffic.fi/roadnetwork/#/digiroad/2026_02/'])
hw = ','.join(q(h) for h in HW)
run(con, 'osm_way', f"CREATE TABLE osm_way AS SELECT id, refs AS nodes, tags FROM ST_ReadOSM({q(PBF)}) WHERE kind='way' AND tags['highway'] IS NOT NULL AND tags['highway'] IN ({hw})")
run(con, 'osm_node', f"""CREATE TABLE osm_node AS SELECT n.id, n.lon, n.lat FROM ST_ReadOSM({q(PBF)}) n
  WHERE n.kind='node' AND n.lon BETWEEN {BBOX[0]} AND {BBOX[1]} AND n.lat BETWEEN {BBOX[2]} AND {BBOX[3]}
  AND n.id IN (SELECT DISTINCT unnest(nodes) FROM osm_way)""")
run(con, 'osm_way rajaus', 'DELETE FROM osm_way WHERE NOT EXISTS (SELECT 1 FROM osm_node WHERE osm_node.id = nodes[1]) AND NOT EXISTS (SELECT 1 FROM osm_node WHERE osm_node.id = nodes[len(nodes)])')
# Maanmittauslaitoksen maastotietokannan polut ja ajopolut, tietomalli.md Maastotietokannan polut ja ajopolut.
# Kohde jää pois, kun OSM-tie on enintään 8 m kohteen keskipisteestä ja suuntaero on enintään 30°. Muut kohteet
# lisätään OSM-teiksi: polku highway=path ja ajopolku highway=track. Päätepiste liitetään lähimpään OSM-solmuun
# 8 m:n sisältä, muuten pisteet saavat uuden tunnisteen. Samassa koordinaatissa olevat pisteet ovat sama solmu.
# Tunnisteet johdetaan kentästä mtk_id, päätös 7.12.2026 tietomallissa: tie MML_WAY + mtk_id ja solmu
# MML_NODE + mtk_id * MML_PISTEET + pisteen järjestysnumero. Saman koordinaatin pisteistä solmu saa pienimmän luvun.
MML_WAY, MML_NODE, MML_PISTEET = 10**15, 2 * 10**15, 10**4
mml = sorted(glob.glob(str(TV / 'mml' / '*-tieviiva.json')))
if mml:
    P = "ST_Transform({}, 'EPSG:4326', 'EPSG:3067', always_xy := true)"
    run(con, 'mml', f"""CREATE TEMP TABLE mml AS SELECT row_number() OVER (ORDER BY mtk_id, kohdeluokka) rid, mtk_id, kohdeluokka kl, ST_Force2D(geom) g FROM ({read_all(mml)})
      WHERE kohdeluokka IN (12313, 12316) AND ST_X(ST_StartPoint(ST_Force2D(geom))) BETWEEN {BBOX[0]} AND {BBOX[1]} AND ST_Y(ST_StartPoint(ST_Force2D(geom))) BETWEEN {BBOX[2]} AND {BBOX[3]}""")
    run(con, 'mml osm-viivat', f"""CREATE TEMP TABLE ow AS SELECT w.id, {P.format('ST_MakeLine(list(ST_Point(n.lon, n.lat) ORDER BY u.i))')} g
      FROM osm_way w, unnest(w.nodes) WITH ORDINALITY u(nid, i) JOIN osm_node n ON n.id = u.nid GROUP BY w.id HAVING count(*) > 1""")
    run(con, 'mml vertailu', f"""CREATE TEMP TABLE mml_pois AS
      WITH m AS (SELECT rid, {P.format('g')} g FROM mml),
      m2 AS (SELECT rid, ST_LineInterpolatePoint(g, 0.5) p, atan2(ST_Y(ST_EndPoint(g)) - ST_Y(ST_StartPoint(g)), ST_X(ST_EndPoint(g)) - ST_X(ST_StartPoint(g))) a FROM m),
      c AS (SELECT m2.rid, m2.a, ow.g og, ST_LineLocatePoint(ow.g, m2.p) t, 5 / ST_Length(ow.g) d FROM m2 JOIN ow ON ST_DWithin(ow.g, m2.p, 8)),
      c2 AS (SELECT rid, a, ST_LineInterpolatePoint(og, greatest(t - d, 0)) p0, ST_LineInterpolatePoint(og, least(t + d, 1)) p1 FROM c),
      c3 AS (SELECT rid, abs(a - atan2(ST_Y(p1) - ST_Y(p0), ST_X(p1) - ST_X(p0))) * 180 / pi() e FROM c2)
      SELECT DISTINCT rid FROM c3 WHERE least(e % 180, 180 - e % 180) <= 30""")
    # Tunnisteiden välit eivät mene päällekkäin, kun mtk_id < 10^11 ja pisteitä on alle MML_PISTEET.
    raja = con.execute(f'SELECT coalesce(max(mtk_id), 0), coalesce(max(ST_NPoints(g)), 0), count(*) - count(DISTINCT mtk_id) FROM mml').fetchone()
    if raja[0] >= 10**11 or raja[1] >= MML_PISTEET or raja[2]: sys.exit(f'mtk_id-tunnisteet eivät mahdu väliin: {raja}')
    run(con, 'mml pisteet', """CREATE TEMP TABLE mp AS SELECT m.rid, u.i, len(ST_Dump(ST_Points(m.g))) n, ST_X(u.p) lon, ST_Y(u.p) lat FROM
      (SELECT rid, g FROM mml WHERE rid NOT IN (SELECT rid FROM mml_pois)) m,
      unnest([x.geom FOR x IN ST_Dump(ST_Points(m.g))]) WITH ORDINALITY u(p, i)""")
    run(con, 'mml solmut', f"""CREATE TEMP TABLE mp2 AS WITH
      pt AS (SELECT *, round(lon, 7) rx, round(lat, 7) ry FROM mp),
      paa AS (SELECT DISTINCT rx, ry, lon, lat FROM pt WHERE i = 1 OR i = n),
      osmn AS (SELECT id, {P.format('ST_Point(lon, lat)')} g FROM osm_node),
      kiinni AS (SELECT rx, ry, arg_min(o.id, ST_Distance(o.g, q.g)) oid FROM (SELECT rx, ry, {P.format('ST_Point(lon, lat)')} g FROM paa) q
        JOIN osmn o ON ST_DWithin(o.g, q.g, 8) GROUP BY rx, ry),
      uudet AS (SELECT rx, ry, {MML_NODE} + min(m.mtk_id * {MML_PISTEET} + pt.i) nid FROM pt JOIN mml m ON m.rid = pt.rid WHERE (rx, ry) NOT IN (SELECT rx, ry FROM kiinni) GROUP BY rx, ry)
      SELECT pt.rid, pt.i, pt.lon, pt.lat, coalesce(k.oid, u.nid) nid, k.oid IS NULL uusi FROM pt
      LEFT JOIN kiinni k ON k.rx = pt.rx AND k.ry = pt.ry LEFT JOIN uudet u ON u.rx = pt.rx AND u.ry = pt.ry""")
    run(con, 'mml osm_node', "INSERT INTO osm_node SELECT DISTINCT nid, any_value(lon) OVER (PARTITION BY nid), any_value(lat) OVER (PARTITION BY nid) FROM mp2 WHERE uusi")
    # Peräkkäiset pisteet, jotka liittyvät samaan solmuun, ovat yksi solmu, muuten syntyisi nollan mittainen silmukka.
    run(con, 'mml osm_way', f"""INSERT INTO osm_way SELECT {MML_WAY} + mtk_id, list_filter(l, lambda x, i: i = 1 OR x <> l[i - 1]), t FROM (SELECT m.rid, m.mtk_id, list(p.nid ORDER BY p.i) l,
      MAP {{'highway': CASE m.kl WHEN 12313 THEN 'path' ELSE 'track' END, 'source': 'Maanmittauslaitos maastotietokanta', 'mml:mtk_id': m.mtk_id::VARCHAR}}
      t FROM mml m JOIN mp2 p ON p.rid = m.rid GROUP BY m.rid, m.kl, m.mtk_id HAVING count(DISTINCT p.nid) > 1)""")
    con.execute('INSERT INTO lahde_meta VALUES (?, ?)', ['mml', 'Maanmittauslaitos, maastotietokanta, tieviiva kohdeluokat 12313 ja 12316, CC BY 4.0, https://avoin-paikkatieto.maanmittauslaitos.fi/maastotiedot/features/v1'])
    print('mml pois', con.execute('SELECT count(*) FROM mml_pois').fetchone()[0], 'lisätty', con.execute(f'SELECT count(*) FROM osm_way WHERE id >= {MML_WAY}').fetchone()[0], flush=True)
for table, sub, name in [('dr_linkki', 'digiroad', 'DR_LINKKI'), ('dr_leveys', 'digiroad', 'DR_LEVEYS'),
                         ('dr_nopeusrajoitus', 'digiroad', 'DR_NOPEUSRAJOITUS'), ('dr_liikennemerkit', 'liikennemerkit', 'DR_LIIKENNEMERKIT')]:
    run(con, table, f'CREATE TABLE {table} AS ' + read_all(sorted(glob.glob(str(TV / sub / '*' / '*' / f'{name}.shp')))))
run(con, 'taajama', f'CREATE TABLE taajama AS ' + read_all([TV / 'taajama.json']))
run(con, 'hki_kevytliikenne', f'CREATE TABLE hki_kevytliikenne AS ' + read_all([TV / 'helsinki-kevytliikenne.json']))
run(con, 'postinumeroalue', 'CREATE TABLE postinumeroalue AS ' + read_all(sorted(glob.glob(str(RAJAT / 'postinumerot' / '*.geojson')))))
run(con, 'kunta', 'CREATE TABLE kunta AS ' + read_all(sorted(glob.glob(str(RAJAT / 'kunnat' / '*.geojson')))))
for t in ['osm_way', 'osm_node', 'dr_linkki', 'dr_leveys', 'dr_nopeusrajoitus', 'dr_liikennemerkit', 'taajama', 'hki_kevytliikenne', 'postinumeroalue', 'kunta']:
    print(t, con.execute(f'SELECT count(*) FROM {t}').fetchone()[0])
con.close()
print(f'valmis {time.time() - T0:.0f} s')
