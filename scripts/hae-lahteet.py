"""Tieverkon rakennuksen lähteet kansioon LAHDE_KANSIO, katso scripts/lahteet-duckdb.py ja tieverkko/.
Ajo: python3 -I scripts/hae-lahteet.py LAHDE_KANSIO [kunta ...]
- osm/<kunta>.json: Overpass, kunnan relaatioiden alueelta, tiet, joiden highway on jonkin kulkutavan sallituissa arvoissa.
- taajama.json: Digiroad WFS, taso digiroad:dr_taajama_alueet, CC BY 4.0.
- helsinki-kevytliikenne.json: Helsingin avoin WFS, taso avoindata:YLRE_Katu_ja_viherosat_kevytliikenne_alue, CC BY 4.0.
Digiroad haetaan käsin: https://tie.digitraffic.fi/roadnetwork/#/digiroad/2026_02/, R-irrotus, maakuntapaketit
UUSIMAA.zip ja VARSINAIS-SUOMI.zip. Pura tietolajit DR_LINKKI, DR_LEVEYS ja DR_NOPEUSRAJOITUS kansioon
digiroad/<paketti>/<alue>/, tietolaji DR_LIIKENNEMERKIT kansioon liikennemerkit/<paketti>/<alue>/, ja poista zip.
- mml/<nimi>-tieviiva.json: Maanmittauslaitoksen maastotietokanta, OGC API Features kokoelma tieviiva,
  kohdeluokat 12313 polku ja 12316 ajopolku, CC BY 4.0. Haetaan, kun ympäristömuuttuja MML_BBOX on annettu muodossa
  nimi:lon_min,lat_min,lon_max,lat_max, esimerkiksi Rovaniemi:24.73,66.15,27.33,67.18. API-avain luetaan avainnipusta
  nimellä mml-api-key.
"""
import json, os, subprocess, sys, time, urllib.request, urllib.parse
from pathlib import Path

OUT = Path(sys.argv[1])
REL = {'Helsinki': [34914], 'Espoo': [36097], 'Vantaa': [34920], 'Kemionsaari': [20579739, 20579740, 20579742, 20579743]}
# Kaikkien kulkutapojen sallitut highway-arvot, tietomalli.md Tieverkon sallitut tiet ja
# pääsysuodatin. Pääsysuodatin tehdään rakennuksessa kulkutavoittain.
HIGHWAY = 'motorway|motorway_link|trunk|trunk_link|primary|primary_link|secondary|secondary_link|tertiary|tertiary_link|unclassified|residential|living_street|service|track|path|steps|pedestrian|platform|footway|cycleway|bridleway|winter_road|ice_road'
F = f'["highway"~"^({HIGHWAY})$"]'
EP = 'https://overpass-api.de/api/interpreter'
UA = {'User-Agent': 'sujuvuusvilkku-tieverkko'}

(OUT / 'osm').mkdir(parents=True, exist_ok=True)
if os.environ.get('MML_BBOX'):
    nimi, bbox = os.environ['MML_BBOX'].split(':')
    key = subprocess.run(['security', 'find-generic-password', '-s', 'mml-api-key', '-w'], capture_output=True, text=True, check=True).stdout.strip()
    base = 'https://avoin-paikkatieto.maanmittauslaitos.fi/maastotiedot/features/v1/collections/tieviiva/items'
    feats = []
    for kl in (12313, 12316):
        url = f'{base}?f=json&limit=10000&bbox={bbox}&kohdeluokka={kl}&api-key={key}'
        while url:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=900) as r: d = json.load(r)
            feats += d['features']
            url = next((l['href'] for l in d.get('links', []) if l.get('rel') == 'next'), None)
            if url and 'api-key=' not in url: url += f'&api-key={key}'
        print('MML tieviiva', kl, sum(1 for f in feats if f['properties']['kohdeluokka'] == kl), flush=True)
    (OUT / 'mml').mkdir(exist_ok=True)
    (OUT / 'mml' / f'{nimi}-tieviiva.json').write_text(json.dumps({'type': 'FeatureCollection', 'features': feats}))
    sys.exit(0)
for name in sys.argv[2:] or list(REL):
    ids = ','.join(str(3600000000 + r) for r in REL[name])
    q = f'[out:json][timeout:300];area(id:{ids})->.a;way{F}(area.a);(._;>;);out body;'
    for a in range(8):
        try:
            req = urllib.request.Request(EP, data=urllib.parse.urlencode({'data': q}).encode(), headers=UA)
            with urllib.request.urlopen(req, timeout=900) as r: body = r.read()
            d = json.loads(body)
            if not d.get('elements'): raise ValueError('tyhjä vastaus ' + str(d.get('remark')))
            (OUT / 'osm' / f'{name}.json').write_bytes(body)
            print(name, len(d['elements']), d['osm3s']['timestamp_osm_base'], flush=True); break
        except Exception as e:
            print(name, 'virhe', e, flush=True); time.sleep(10 * (a + 1))
    else: sys.exit('epäonnistui ' + name)
    time.sleep(5)

url = ('https://kartta.hel.fi/ws/geoserver/avoindata/wfs?service=WFS&version=2.0.0&request=GetFeature'
       '&typeNames=avoindata:YLRE_Katu_ja_viherosat_kevytliikenne_alue&outputFormat=application/json&srsName=EPSG:3067')
with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=900) as r: body = r.read()
print('Helsinki kevytliikenne', len(json.loads(body)['features']))
(OUT / 'helsinki-kevytliikenne.json').write_bytes(body)

url = ('https://avoinapi.vaylapilvi.fi/vaylatiedot/digiroad/ows?service=WFS&version=2.0.0&request=GetFeature'
       '&typeNames=digiroad:dr_taajama_alueet&outputFormat=application/json&srsName=EPSG:4326')
with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=900) as r: body = r.read()
print('Digiroad taajama-alueet', len(json.loads(body)['features']))
(OUT / 'taajama.json').write_bytes(body)
