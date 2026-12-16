"""Export genuine benchmark meshes without editing the workspace or kernel.
Requires Cargo; writes a disposable standalone crate and target in /tmp.
"""
import json, pathlib, shutil, subprocess, tempfile
ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / 'demos/public/meshes'
CASES = 'bracket heatsink impeller pins molded clevis coupling grille'.split()
with tempfile.TemporaryDirectory(prefix='openkernel-demo-export-') as tmp:
    tmp = pathlib.Path(tmp)
    src = tmp / 'src'
    shutil.copytree(ROOT / 'crates/bench/examples/mechanical_perf', src / 'mechanical_perf')
    shutil.copytree(ROOT / 'crates/bench/examples/common', src / 'common')
    code = (ROOT / 'crates/bench/examples/mechanical_perf.rs').read_text()
    code = code.replace('for _ in 0..5 {', 'for _ in 0..0 {').replace('    let props = properties(b);', '    let _props = properties(b);')
    start = code.index('    for i in 0..if mode.is_some()')
    code = code[:start] + '''
    let mesh = tessellate(b, &opts).unwrap();
    assert!(mesh.is_closed());
    let points: Vec<_> = mesh.points.iter().map(|p| [p.x,p.y,p.z]).collect();
    let normals: Vec<_> = mesh.normals.iter().map(|ns| ns.map(|n| [n.x,n.y,n.z])).collect();
    fs::write(dir.join("mesh.json"), format!("{{\\"points\\":{:?},\\"triangles\\":{:?},\\"normals\\":{:?}}}", points, mesh.triangles, normals)).unwrap();
}
'''
    (src / 'main.rs').write_text(code)
    deps = '\n'.join(f'openkernel-{name} = {{path="{ROOT}/crates/{name}"}}' for name in ['math','model','topo','step'])
    (tmp / 'Cargo.toml').write_text('[package]\nname="demo-export"\nversion="0.0.0"\nedition="2021"\n[workspace]\n[dependencies]\n' + deps)
    cargo = pathlib.Path.home() / '.cargo/bin/cargo'
    subprocess.run([str(cargo), 'build', '--release', '--offline', '-j', '4', '--manifest-path', str(tmp / 'Cargo.toml')], check=True)
    OUT.mkdir(parents=True, exist_ok=True)
    for case in CASES:
        dest = tmp / case
        dest.mkdir()
        result = subprocess.run([str(tmp / 'target/release/demo-export'), case, str(dest)], check=True, capture_output=True, text=True)
        shutil.copyfile(dest / 'mesh.json', OUT / f'{case}.json')
        print(case, len(json.loads((dest/'mesh.json').read_text())['triangles']), flush=True)
