"""Vertaa kahta aluetiedostoa segmentti segmentiltä, issue 42.
Ajo: python3 -I tieverkko/vertaa.py PYTHON.db RUST.db
Avain on (start_node, end_node, tags). Saman avaimen riveistä verrataan geometria ja nopeusrajoitus.
Geometriaeron mitta on suurin pisteen ero kiintopisteinä (1e-7 astetta), kun pisteitä on yhtä monta."""
import sqlite3, struct, sys, collections

def lue(p):
    d = collections.defaultdict(list)
    for s, e, g, t, n in sqlite3.connect(p).execute('SELECT start_node, end_node, geometry, tags, nopeusrajoitus FROM segment'):
        d[(s, e, t)].append((g, n))
    return d

def meta(p): return dict(sqlite3.connect(p).execute('SELECT key, value FROM meta'))

a, b = lue(sys.argv[1]), lue(sys.argv[2])
na, nb = sum(map(len, a.values())), sum(map(len, b.values()))
print(f'rivejä: python {na}, rust {nb}')
vain_a = [k for k in a if k not in b]; vain_b = [k for k in b if k not in a]
print(f'avaimia vain pythonissa {len(vain_a)}, vain rustissa {len(vain_b)}, yhteisiä {len(set(a) & set(b))}')
C = collections.Counter(); maxd = collections.Counter()
for k in set(a) & set(b):
    for (ga, na_), (gb, nb_) in zip(sorted(a[k]), sorted(b[k])):
        if na_ != nb_: C['nopeusrajoitus eri'] += 1
        if ga == gb: C['geometria sama'] += 1; continue
        va, vb = struct.unpack(f'<{len(ga)//4}i', ga), struct.unpack(f'<{len(gb)//4}i', gb)
        if len(va) != len(vb): C['geometria eri pistemäärä'] += 1; continue
        d = max(abs(x - y) for x, y in zip(va, vb))
        C['geometria eri, ero <= 1 (pyöristys)' if d <= 1 else 'geometria eri, ero <= 100 (~1 m)' if d <= 100 else 'geometria eri, ero > 100'] += 1
    if len(a[k]) != len(b[k]): C['rivimäärä avaimella eri'] += 1
for k, v in sorted(C.items()): print(f'  {k}: {v}')
def tagit(keys): return collections.Counter(k[2].split(',')[0] for k in keys).most_common(8)
print('vain pythonissa tageittain', tagit(vain_a)); print('vain rustissa tageittain', tagit(vain_b))
for k in vain_a[:5]: print('  esim. vain python', k)
for k in vain_b[:5]: print('  esim. vain rust', k)
ma, mb = meta(sys.argv[1]), meta(sys.argv[2])
print('meta eri:', [k for k in set(ma) | set(mb) if ma.get(k) != mb.get(k)])
