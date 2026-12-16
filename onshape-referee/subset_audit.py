"""Offline diagnosis of measured subset only; never changes scoring or geometry."""
import argparse
from collections import Counter
import json
import math
from pathlib import Path
import noise
import sections
import trial

OBSERVABLES = ('counts', 'volume', 'area', 'centroid')


def failures(reference, reading, limits):
    checks = noise.checks(reference, reading, limits)
    if len(checks) != len(OBSERVABLES):
        raise ValueError('scoring schema changed')
    return [name for name, passed in zip(OBSERVABLES, checks, strict=True) if not passed]


def audit(plan, observed):
    scored = list(trial.compare(plan, observed))
    rows = list(trial.cases(plan))
    limits = noise.frozen()[0]
    details = []
    for row, obs, score in zip(rows, observed, scored, strict=True):
        native, forward, reverse, alt, moved, _ = obs[6:]
        strict = failures(native, row[8], noise.Thresholds())
        calibrated = failures(native, row[8], limits)
        if not strict and score['boundary']:
            continue
        d = dict(identity=row[:6], strict_failures=strict,
                 calibrated_failures=calibrated,
                 analytic_strict_failures=failures(native,row[7],noise.Thresholds()),
                 native_self_strict_failures=failures(native,moved,noise.Thresholds()),
                 native_self_calibrated_failures=failures(native,moved,limits),
                 local_native_drift=noise.drift(native,row[8]),
                 native_pose_drift=noise.drift(native,moved),
                 approximate_centroid_distance=math.dist(row[7][4:],alt),
                 forward_m=forward, reverse_m=reverse,
                 independent=None)
        # Independent generating-section integrals are diagnostics only.
        # Two resolutions check convergence; neither changes the benchmark.
        control = sections.properties(row[4],row[5],n=256)
        if control is not None:
            refined = sections.properties(row[4],row[5],n=512)
            a = native[:2]+control
            b = native[:2]+refined
            d['independent'] = dict(convergence=noise.drift(a,b),
                local_analytic_drift=noise.drift(b,row[7]),
                native_drift=noise.drift(b,native))
        details.append(d)
    return dict(denominator=len(rows),source='cached measured subset; not a fresh trial',
        strict_passes=sum(x['estimate_strict'] for x in scored),
        calibrated_passes=sum(x['estimate_calibrated'] for x in scored),
        strict_failure_categories=dict(Counter(','.join(d['strict_failures']) for d in details if d['strict_failures'])),
        calibrated_failure_categories=dict(Counter(','.join(d['calibrated_failures']) for d in details if d['calibrated_failures'])),
        count_matches=sum(x['counts'] for x in scored),
        boundary_passes=sum(x['boundary'] for x in scored),
        native_self_strict_passes=sum(x['self_strict'] for x in scored),
        native_self_calibrated_passes=sum(x['self_calibrated'] for x in scored),
        strict_misses_also_native_self_strict_misses=sum(bool(d['strict_failures']) and bool(d['native_self_strict_failures']) for d in details),
        cases=details)


if __name__ == '__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('plan',type=Path);p.add_argument('observations',type=Path);p.add_argument('output',type=Path)
    args=p.parse_args()
    result=audit(json.loads(args.plan.read_text()),list(noise.read(args.observations)))
    args.output.write_text(json.dumps(result,indent=2,allow_nan=False)+'\n')
    print(json.dumps({k:v for k,v in result.items() if k!='cases'},indent=2))
