import fcntl, os, shutil, subprocess, sys
from pathlib import Path
with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
 print('Waiting for shared Cargo lock',flush=True)
 fcntl.flock(lock,fcntl.LOCK_EX)
 def disk_floor():
  root=Path.cwd().resolve()
  if shutil.disk_usage(root).free < 20*1024**3:
   for relative in ['target/debug/incremental','python/target/debug/incremental','target/debug','python/target/debug']:
    path=root/relative
    if path.exists() and not path.is_symlink() and root in path.resolve().parents:
     print('Cleaning owned build cache',path,flush=True)
     shutil.rmtree(path)
    if shutil.disk_usage(root).free >= 20*1024**3: break
  if shutil.disk_usage(root).free < 20*1024**3: raise SystemExit('20GiB disk floor reached')
 disk_floor()
 print('Acquired shared Cargo lock',flush=True)
 env=dict(os.environ,CARGO_BUILD_JOBS='4',PATH='/Users/amyzhou/.cargo/bin:'+os.environ['PATH'])
 for command in sys.argv[1:]:
  disk_floor()
  print(command,flush=True)
  subprocess.run(command,shell=True,env=env,check=True)
