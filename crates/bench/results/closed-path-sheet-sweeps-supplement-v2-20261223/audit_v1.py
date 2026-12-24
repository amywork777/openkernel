"""How far the mislabelled AP242 files of version 1 reach. argv: baseline archive, supplement archive, output JSON.
Reads the pinned archives and the committed v1 results; changes neither."""
import collections,hashlib,json,re,sys,tarfile
from pathlib import Path
from headers import claimed,declared
HERE=Path(__file__).resolve().parent;V1=HERE.parent/'closed-path-sheet-sweeps-supplement-20261223';FROZEN=HERE.parent/'closed-path-sheet-sweeps-20261223'
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
def main():
 pins=[json.loads((d/'freeze.json').read_text())['raw_archive'] for d in(FROZEN,V1)];files=[];twins=collections.Counter()
 for archive,pin in zip(sys.argv[1:3],pins):
  assert sha(archive)==pin['sha256'],'archive changed'
  with tarfile.open(archive) as tar:
   for m in tar:
    if re.search(r'-(Ap214|Ap242)\.step$',m.name):
     data=tar.extractfile(m).read()
     # macOS tar keeps each file's extended attributes in a twin called ._name: not a STEP file.
     if m.name.rsplit('/',1)[-1].startswith('._') and data[:4]==b'\0\5\x16\7':twins[pin['name']]+=1;continue
     files.append(dict(archive=pin['name'],run=m.name.split('/')[1],file=m.name,claimed=claimed(m.name),declared=declared(data),sha256=hashlib.sha256(data).hexdigest(),writer='original OCCT' if b"Open CASCADE" in data[:4000] else 'kernel'))
 wrong={f['file']:f for f in files if f['claimed']!=f['declared']}
 by=collections.Counter((f['archive'],f['writer'],f['claimed'],f['declared']) for f in files)
 # The committed records that were judged on such a file.
 rounded=json.loads((V1/'results/rounded.json').read_text());nonplanar=json.loads((V1/'results/nonplanar.json').read_text());top='forge-closed-path-supplement/final-0/';records=[]
 for part in('positives','negatives'):
  for r in nonplanar[part]:
   folder=('positive-' if part=='positives' else f"negative-{r['kind']}-")+r['stem'];name=f"{top}nonplanar/{folder}/{r['stem']}-{r['schema']}.step";records.append(dict(group='non-planar '+part,schema=r['schema'],accepted=r['accepted'],mislabelled=name in wrong))
 for r in rounded['results']:
  schema=re.search(r'original OCCT, (Ap\d+)|kernel, (Ap\d+)',r['seen_by'])
  if not schema:continue
  schema=schema[1] or schema[2];name=f"{top}out/{r['stem']}-{schema}.step" if r['group']=='kernel' else f"{top}rounded/{r['group'].replace(' ','-')}/{r['stem']}/{r['stem']}-{schema}.step"
  records.append(dict(group=f"rounded, {r['group']}"+(f" {r['kind']}" if r['group']!='OCCT ring' else ''),schema=schema,accepted=r['accepted'],mislabelled=name in wrong))
 names={f['file'] for f in files};table=collections.OrderedDict()
 for r in records:
  t=table.setdefault(r['group'],dict(records=0,labelled_ap242=0,labelled_ap242_but_ap214=0));t['records']+=1;t['labelled_ap242']+=r['schema']=='Ap242';t['labelled_ap242_but_ap214']+=r['mislabelled']
 result=dict(cause='one STEPControl_Writer was transferred before the loop over schemas, so the loop changed only the file name',archives=pins,script_sha256=sha(__file__),macos_metadata_twins_skipped=dict(twins),step_files_read=len(files),files_by_archive_writer_claimed_declared=[dict(zip(('archive','writer','claimed','declared'),k),files=v) for k,v in sorted(by.items())],mislabelled_files=len(wrong),mislabelled_by_run=dict(collections.Counter(f['run'] for f in wrong.values())),committed_v1_records=table,committed_v1_records_mislabelled=sum(t['labelled_ap242_but_ap214'] for t in table.values()),files=wrong)
 Path(sys.argv[3]).write_text(json.dumps(result,indent=1)+'\n');print('RESULT',json.dumps({k:v for k,v in result.items() if k not in('files','archives')},indent=1))
if __name__=='__main__':main()
