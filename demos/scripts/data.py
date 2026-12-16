"""Extract the demo's frozen measurements from the checked-in reports only."""
import csv, hashlib, json, pathlib, re, shutil, subprocess
root = pathlib.Path(__file__).resolve().parents[2]
public = root / 'demos/public'
bench = (root/'BENCHMARKS.md').read_text()
names = dict(zip('bracket heatsink impeller pins molded clevis coupling grille'.split(), ['Mounting bracket','Extruded heat sink','Curved impeller','Pin-fin cooler','Molded housing','Forked clevis','Keyed coupling','Fan grille']))
parts = []
for key, name in names.items():
    rows = re.findall(r'^\| '+key+r' \| (\d+) \| (build|mesh) \| ([\d.]+) \(([^)]+)\) \| ([\d.]+) \(([^)]+)\) \| ([^|]+) \|', bench, re.M)
    assert len(rows) == 2, key
    part = {'id':key,'name':name,'faces':int(rows[0][0]),'source':'BENCHMARKS.md'}
    for faces, task, ok, ok_range, occt, occt_range, tri in rows:
        part[task] = {'ok':float(ok),'occt':float(occt),'okRange':ok_range,'occtRange':occt_range}
        if task == 'mesh': part['triangles'] = list(map(int,tri.split('/')))
    parts.append(part)
noise = (root/'NOISE.md').read_text()
suites = []
for line in noise.splitlines():
    cells = [x.strip() for x in line.split('|')[1:-1]]
    if len(cells)==7 and cells[0] in ['Classic','Clearance','Contact','Extended','Machined','Oblique','Opposed','Production','Spherical']:
        suites.append(dict(zip(['name','n','exactStrict','exactCalibrated','strict','calibrated','boundary'], [cells[0]]+list(map(int,cells[1:])))))
with (root/'onshape-referee/parity-results.csv').open() as f:
    records = list(csv.DictReader(f))
files = ['BENCHMARKS.md','PARITY.md','NOISE.md','OFFLINE.md','onshape-referee/parity-results.csv']
sources = []
for f in files:
    data = (root/f).read_bytes()
    dest = public/'sources'/pathlib.Path(f).name
    dest.write_bytes(data)
    sources.append({'path':f,'url':'sources/'+dest.name,'sha256':hashlib.sha256(data).hexdigest()})
(public/'data.json').write_text(json.dumps({'revision':subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip(),'parts':parts,'suites':suites,'native':records,'sources':sources},indent=2)+'\n')
print('Extracted',len(parts),'parts,',len(suites),'suites,',len(records),'cached native comparisons')
