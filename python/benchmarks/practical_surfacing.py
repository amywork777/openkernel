"""Repeatable native construction timings; run with the release OpenKernel wheel."""
import argparse, hashlib, json, platform, statistics, sys, time
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'examples'))
from practical_surfacing import guided_hood,twisted_blade,tangent_patch,curvature_bridge
from practical_surface_data import support_points
from openkernel import Sheet


def main(directory,repeats):
    directory.mkdir(parents=True,exist_ok=True)
    path=directory/'imported-source.step'
    Sheet.bezier_surface(support_points()).reversed().trim((.25,.75),(.25,.75)).export_step(path)
    source=Sheet.read_faces(path,[0])
    operations={'guided-hood':guided_hood,'twist-scale-sweep':twisted_blade,
                'adjacent-g1-fill':tangent_patch,'g2-face-bridge':curvature_bridge,
                'imported-untrim':source.untrim,
                'imported-window':lambda:source.extend((.1,.9),(.1,.9))}
    report={'python':sys.version,'platform':platform.platform(),'repeats':repeats,'cases':{}}
    for name,operation in operations.items():
        operation()  # untimed warm-up
        times=[]
        for _ in range(repeats):
            start=time.perf_counter();result=operation();times.append(1000*(time.perf_counter()-start))
        assert result.is_valid
        files={}
        for ext in ['step','x_t']:
            target=directory/f'native-{name}.{ext}'
            (result.export_step if ext=='step' else result.export_xt)(target)
            restored=Sheet.read(target)
            assert restored.is_valid and restored.counts==result.counts
            assert abs(restored.area-result.area)<=1e-7*max(1,result.area)
            files[target.name]=hashlib.sha256(target.read_bytes()).hexdigest()
        report['cases'][name]={'milliseconds':times,'median_ms':statistics.median(times),
                               'valid':result.is_valid,'area_mm2':result.area,'counts':result.counts,'exports':files}
        print(name,report['cases'][name]['median_ms'],flush=True)
    (directory/'native-benchmark.json').write_text(json.dumps(report,indent=2)+'\n')


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out',type=Path,default=Path('.referee/practical-surfacing'))
    parser.add_argument('--repeats',type=int,default=5)
    args=parser.parse_args()
    if args.repeats<1:parser.error('positive repeat count required')
    main(args.out,args.repeats)
