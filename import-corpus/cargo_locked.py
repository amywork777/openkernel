"""Run Cargo under the cross-session lock and disk floor."""
import fcntl
import os
from pathlib import Path
import shutil
import subprocess
import sys

with open('/tmp/openkernel-cargo-amy.lock', 'a') as lock:
    print('Waiting for shared Cargo lock', flush=True)
    fcntl.flock(lock, fcntl.LOCK_EX)
    if shutil.disk_usage('.').free <= 10*1024**3:
        raise SystemExit('10 GiB disk floor reached')
    env = dict(os.environ, CARGO_BUILD_JOBS='4', CARGO_INCREMENTAL='0')
    cargo = shutil.which('cargo') or str(Path.home()/'.cargo/bin/cargo')
    env['PATH'] = str(Path(cargo).parent)+os.pathsep+env['PATH']
    raise SystemExit(subprocess.call([cargo, *sys.argv[1:]], env=env))
