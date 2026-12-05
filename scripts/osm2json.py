"""Muuntaa osmiumin kuntaotteen Overpassin JSON-muotoon, jota scripts/build-network.py lukee.
Ajo: uv run -q --no-project --with osmium python -I scripts/osm2json.py KUNTA.osm.pbf ULOS.json OSM_AIKALEIMA
"""
import json, sys, osmium
src, out, ts = sys.argv[1:4]
nodes, ways = [], []
class H(osmium.SimpleHandler):
    def node(self, n):
        if n.location.valid(): nodes.append({'type': 'node', 'id': n.id, 'lat': n.location.lat, 'lon': n.location.lon})
    def way(self, w):
        ways.append({'type': 'way', 'id': w.id, 'nodes': [r.ref for r in w.nodes], 'tags': {t.k: t.v for t in w.tags}})
H().apply_file(src)
json.dump({'osm3s': {'timestamp_osm_base': ts}, 'elements': nodes + ways}, open(out, 'w'))
print(out, len(nodes), len(ways))
