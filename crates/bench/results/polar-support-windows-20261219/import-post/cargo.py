import fcntl
import os
from pathlib import Path
import shutil
import subprocess
import sys

floor = 20 * 1024**3
with open('/tmp/openkernel-cargo-amy.lock', 'a') as lock:
    print('Waiting for shared Cargo lock', flush=True)
    fcntl.flock(lock, fcntl.LOCK_EX)
    free = lambda: shutil.disk_usage('.').free
    if free() <= floor + 1024**3:
        raise SystemExit('Insufficient free disk above the strict 20 GiB floor')
    cargo = shutil.which('cargo') or str(Path.home()/'.cargo/bin/cargo')
    env = dict(os.environ, CARGO_BUILD_JOBS='4', CARGO_INCREMENTAL='0',
               RUST_TEST_THREADS='4', PATH=str(Path(cargo).parent)+os.pathsep+os.environ['PATH'])
    with subprocess.Popen([cargo, *sys.argv[1:]], env=env, start_new_session=True) as child:
        while True:
            try:
                raise SystemExit(child.wait(timeout=0.25))
            except subprocess.TimeoutExpired:
                if free() <= floor + 512*1024**2:
                    os.killpg(child.pid, 15)
                    child.wait()
                    raise SystemExit('Stopped owned build at disk safety buffer')
