"""Vertaa kahden rakennuksen aluetiedostot ALUE.db toisiinsa. Ei käytä kielimallia.
Ajo: python3 -I scripts/vertaa-alueet.py VANHA_KANSIO UUSI_KANSIO [TULOS.csv]
Tulostaa yhteenvedon, kulkutapojen segmenttimäärät ja kymmenen suurinta eroa.
CSV:ssä on rivi alueittain: alue, vanha, uusi, solmuparit vain vanhassa ja vain uudessa,
sekä segmentit kulkutavoittain car, bicycle, walk vanhassa ja uudessa.
Solmupari on start_node end_node; sama pari voi esiintyä usean alueen tiedostossa.
"""
import sqlite3, sys, glob, os, collections
OLD, NEW = sys.argv[1], sys.argv[2]
MODES = ('car', 'bicycle', 'walk')

def lue(p):
    c = sqlite3.connect(f'file:{p}?mode=ro', uri=True)
    pairs = collections.Counter(); modes = collections.Counter()
    for s, e, tags in c.execute('SELECT start_node, end_node, tags FROM segment'):
        pairs[(s, e)] += 1; t = tags.split(',')
        for m in MODES:
            if m in t: modes[m] += 1
    c.close(); return pairs, modes

rows, puuttuu = [], []
for f in sorted(glob.glob(os.path.join(OLD, '*.db'))):
    a = os.path.basename(f)[:-3]; nf = os.path.join(NEW, a + '.db')
    if not os.path.exists(nf): puuttuu.append(a); continue
    (o, om), (n, nm) = lue(f), lue(nf)
    rows.append([a, sum(o.values()), sum(n.values()), len(set(o) - set(n)), len(set(n) - set(o))] + [om[m] for m in MODES] + [nm[m] for m in MODES])
uudet = sorted({os.path.basename(f)[:-3] for f in glob.glob(os.path.join(NEW, '*.db'))} - {r[0] for r in rows} - set(puuttuu))

print('alueita verrattu', len(rows), 'puuttuu uudesta', len(puuttuu), 'vain uudessa', len(uudet))
if puuttuu: print('  puuttuu uudesta:', ' '.join(puuttuu[:20]))
if uudet: print('  vain uudessa:', ' '.join(uudet[:20]))
print('täsmälleen samat', sum(1 for r in rows if r[1] == r[2] and r[3] == 0 and r[4] == 0))
print('segmenttejä vanha', sum(r[1] for r in rows), 'uusi', sum(r[2] for r in rows))
for i, m in enumerate(MODES):
    print(f'  {m} vanha {sum(r[5 + i] for r in rows)} uusi {sum(r[8 + i] for r in rows)}')
print('suurimmat erot: alue vanha uusi vain_vanhassa vain_uudessa')
for r in sorted(rows, key=lambda r: -abs(r[2] - r[1]))[:10]: print(' ', *r[:5])
if len(sys.argv) > 3:
    with open(sys.argv[3], 'w') as out:
        out.write('alue,vanha,uusi,vain_vanhassa,vain_uudessa,' + ','.join(f'{m}_vanha' for m in MODES) + ',' + ','.join(f'{m}_uusi' for m in MODES) + '\n')
        for r in rows: out.write(','.join(map(str, r)) + '\n')
sys.exit(1 if puuttuu else 0)
