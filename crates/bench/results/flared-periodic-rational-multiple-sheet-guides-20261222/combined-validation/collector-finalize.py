from pathlib import Path
import json,hashlib,tarfile,shutil
root=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel')
stage=Path('/Users/amyzhou/.openkernel-evidence/flared-periodic-rational-multiple-guides-final-20261222')
archive=stage.parent/(stage.name+'-evidence.tar.gz')
receipt=root/'crates/bench/results/flared-periodic-rational-multiple-sheet-guides-20261222/combined-validation'
def sha(p):
 h=hashlib.sha256()
 with Path(p).open('rb') as f:
  for c in iter(lambda:f.read(1024*1024),b''):h.update(c)
 return h.hexdigest()
def write(p,d):p.write_text(json.dumps(d,indent=2)+'\n')
assert not receipt.exists()
hashes=json.loads((stage/'evidence-sha256.json').read_text())
for p,h in hashes.items():assert sha(stage/p)==h,p
with tarfile.open(archive,'r:gz') as tf:
 members=tf.getmembers();assert len(members)==len(hashes)+1
 for member in members:
  expected=sha(stage/'evidence-sha256.json') if member.name=='evidence-sha256.json' else hashes[member.name]
  h=hashlib.sha256();stream=tf.extractfile(member)
  for c in iter(lambda:stream.read(1024*1024),b''):h.update(c)
  assert h.hexdigest()==expected,member.name
receipt.mkdir(parents=True);chunks=[]
with archive.open('rb') as f:
 i=0
 while True:
  data=f.read(48*1024**2)
  if not data:break
  assert shutil.disk_usage(root).free>15*1024**3
  p=receipt/('evidence.tar.gz.part%03d'%i);p.write_bytes(data);chunks.append(dict(file=p.name,bytes=len(data),sha256=sha(p)));i+=1
h=hashlib.sha256()
for c in chunks:
 with (receipt/c['file']).open('rb') as f:
  for b in iter(lambda:f.read(1024*1024),b''):h.update(b)
assert h.hexdigest()==sha(archive)
for n in ['validation.json','evidence-sha256.json','report-index.json']:shutil.copy2(stage/n,receipt/n)
write(receipt/'archive-sha256.json',dict(format='Ordered gzip tar chunks. Concatenate in listed order before reading.',sha256=sha(archive),bytes=archive.stat().st_size,verified_members=len(hashes),parts=chunks))
shutil.copy2('/tmp/forge-flared-periodic-rational-multiple-guides-collect.log',receipt/'collector-original-failure.log')
shutil.copy2(__file__,receipt/'collector-finalize.py')
write(receipt/'collector-recovery.json',dict(original_failure='Missing new campaign parent directory when creating receipt. Full immutable stage and archive already existed. No gate/test/referee failed or was repeated.',repair='Separate continuation reverified every staged file and archive member, created the missing parent, and finished only receipt chunk copying.',original_failure_log_sha256=sha(receipt/'collector-original-failure.log'),continuation_sha256=sha(receipt/'collector-finalize.py'),source_and_frozen_inputs_unchanged=True))
print(json.dumps(dict(receipt=str(receipt),files=len(hashes),archive_bytes=archive.stat().st_size,parts=len(chunks)),indent=2))
