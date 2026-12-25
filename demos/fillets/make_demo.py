"""Builds the fillet demo: the teddy bear both ways, and the hard cases.

Everything drawn or measured here comes from a STEP file. OpenKernel's are
written by its `teddy_bear` example and by its brep-bench adapter; Open
CASCADE's by `occt_teddy.py` and its brep-bench adapter. Open CASCADE reads
every file back, so both kernels are measured and meshed by the same code,
and a refusal is shown as a refusal.

    .referee/venv/bin/python -B demos/fillets/make_demo.py \\
        --probe target/release/examples/teddy_bear \\
        --bench RESULTS_DIR [--before EARLIER_RESULTS_DIR] \\
        --out OUT_DIR [--ffmpeg FFMPEG] [--frames 60]

RESULTS_DIR holds `fillet-baseline.json` and `artifacts/<kernel>/<case>.step`
from a brep-bench run of the fillet category (see README.md). Without
`--bench` only the teddy bear is made, and without ffmpeg only the frames.
"""
import argparse
import json
import math
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import occt_check_step  # noqa: E402
import render  # noqa: E402

# Worked out without either kernel by teddy_exact_volume.py.
HOLLOW, RAISED = 31.658983701650, 32.341016298350
PAPER = np.array([246, 246, 244], dtype=np.uint8)
INK = (20, 22, 28)
GOOD, BAD, QUIET = (20, 110, 60), (170, 40, 30), (110, 112, 120)


def sheet(height, width):
    return np.tile(PAPER, (height, width, 1))


def wrap(text, columns):
    lines, line = [], ""
    for word in text.split():
        if line and len(line) + 1 + len(word) > columns:
            lines.append(line)
            line = word
        else:
            line = f"{line} {word}".strip()
    return lines + [line] if line else lines


def caption(width, lines, dot=2):
    """A strip of text: each line is (words, colour)."""
    strip = sheet(len(lines) * 9 * dot + 4 * dot, width)
    for i, (words, colour) in enumerate(lines):
        render.write(strip, words[: width // (6 * dot) - 1], 3 * dot, 2 * dot + i * 9 * dot, dot, colour)
    return strip


def refusal(size, kernel, why):
    panel = np.tile(np.array([232, 232, 230], dtype=np.uint8), (size, size, 1))
    render.write(panel, "no solid", size // 2 - render.width("no solid", 3) // 2, size // 2 - 40, 3, BAD)
    for i, line in enumerate(wrap(why, size // 12 - 2)[:6]):
        render.write(panel, line, 12, size // 2 + i * 18, 2, QUIET)
    return panel


def beside(panels, gap=8):
    height = max(p.shape[0] for p in panels)
    out = []
    for p in panels:
        if p.shape[0] < height:
            p = np.vstack([p, sheet(height - p.shape[0], p.shape[1])])
        out += [p, sheet(height, gap)]
    return np.hstack(out[:-1])


def stack(rows, gap=8):
    width = max(r.shape[1] for r in rows)
    out = []
    for r in rows:
        if r.shape[1] < width:
            r = np.hstack([r, sheet(r.shape[0], width - r.shape[1])])
        out += [r, sheet(gap, width)]
    return np.vstack(out[:-1])


def run(command, **kwargs):
    print("+", " ".join(str(c) for c in command), flush=True)
    return subprocess.run([str(c) for c in command], check=True, text=True, capture_output=True, **kwargs)


# ------------------------------------------------------------- the bear


def teddy(args, out):
    work = out / "work"
    (work / "openkernel").mkdir(parents=True, exist_ok=True)
    (work / "occt").mkdir(parents=True, exist_ok=True)
    probe = run([args.probe, work / "openkernel"])
    (work / "openkernel" / "probe.txt").write_text(probe.stdout)
    occt = run([sys.executable, "-B", HERE / "occt_teddy.py", work / "occt"])
    occt_rows = [json.loads(line) for line in occt.stdout.splitlines() if line.startswith("{")]
    (work / "occt" / "rows.json").write_text(json.dumps(occt_rows, indent=1))

    columns = [
        ("OpenKernel, convex first", "hollow middle (female)", work / "openkernel" / "teddy-female-convex-first.step", HOLLOW),
        ("OpenKernel, concave first", "raised middle (male)", work / "openkernel" / "teddy-male-concave-first.step", RAISED),
        ("Open CASCADE 8.0, all six", "its one answer", work / "occt" / "teddy-all-six.step", None),
    ]
    if args.parasolid:
        # Parasolid's own solid, exported from Onshape as STEP: see onshape_teddy.py.
        columns.append(("Parasolid (Onshape), all six", "hollow middle (female)", Path(args.parasolid), HOLLOW))
    results, models = [], []
    for title, kind, path, exact in columns:
        measured = occt_check_step.measure(str(path))
        model = render.load(path)
        unit = model["size"] / math.sqrt(48.0)  # the bear is 4 across each way
        volume = measured["volume"] / unit**3
        row = {
            "title": title,
            "kind": kind,
            "file": path.name,
            "valid": measured["valid"],
            "solids": measured["solids"],
            "faces": measured["faces"],
            "volume": volume,
            "exact_volume": exact,
            "smooth_edges": measured["smooth_edges"],
            "worst_smooth_edge_degrees": measured["worst_smooth_edge_degrees"],
        }
        results.append(row)
        models.append(model)

    def words(row):
        ok = row["valid"] and row["solids"] == 1
        lines = [
            (row["title"], INK),
            (row["kind"], QUIET),
            (f"valid solid: {'yes' if ok else 'NO'}   faces: {row['faces']}", GOOD if ok else BAD),
            (f"volume {row['volume']:.9f}", INK),
        ]
        if row["exact_volume"]:
            off = abs(row["volume"] - row["exact_volume"]) / row["exact_volume"]
            lines.append((f"exact  {row['exact_volume']:.9f}  off {off:.0e}", GOOD if off < 1e-6 else BAD))
        else:
            lines.append((f"neither {HOLLOW:.3f} nor {RAISED:.3f}", QUIET))
        kink = row["worst_smooth_edge_degrees"]
        lines.append((f"kink at smooth edges {kink:.1e} deg", GOOD if kink < 1e-4 else BAD))
        return lines

    def frame(size, azimuth, elevation, labelled):
        view = render.camera(azimuth, elevation)
        rows = []
        for look in ("faces", "zebra"):
            rows.append(beside([render.draw(m, size, view, span=0.80, look=look) for m in models]))
        if labelled:
            rows.insert(0, beside([caption(size, words(r)) for r in results]))
        return stack(rows)

    still = frame(480, 45.0, 33.0, True)
    footer = caption(
        still.shape[1],
        [
            ("The teddy bear round test: legs 2 square and 2 long, radius 1, six edges at one vertex.", INK),
            ("Top: faces and edges. Bottom: zebra stripes, which break where faces meet at an angle.", QUIET),
            ("Every number is measured from the STEP file each kernel wrote, by Open CASCADE.", QUIET),
        ],
    )
    render.save(out / "teddy-bear.png", stack([still, footer]))

    staged = [r for r in occt_rows if "then" in r["case"]]
    summary = {
        "exact": {"hollow_convex_first": HOLLOW, "raised_concave_first": RAISED},
        "columns": results,
        "openkernel_probe": probe.stdout.splitlines(),
        "occt_rows": occt_rows,
        "occt_two_steps_by_hand": staged,
    }

    frames = out / "work" / "frames"
    if frames.exists():
        shutil.rmtree(frames)
    frames.mkdir(parents=True)
    for i in range(args.frames):
        turn = 2.0 * math.pi * i / args.frames
        image = frame(420, 45.0 + 38.0 * math.sin(turn), 31.0 + 9.0 * math.sin(2.0 * turn), True)
        image = image[: image.shape[0] // 2 * 2, : image.shape[1] // 2 * 2]
        render.save(frames / f"frame-{i:04d}.png", image)
        print(f"frame {i + 1}/{args.frames}", flush=True)
    ffmpeg = args.ffmpeg or shutil.which("ffmpeg")
    if ffmpeg:
        run([ffmpeg, "-y", "-loglevel", "error", "-framerate", "20", "-i", frames / "frame-%04d.png",
             "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "24", "-movflags", "+faststart", out / "teddy-bear.mp4"])
        summary["video"] = "teddy-bear.mp4"
    else:
        print("no ffmpeg: frames are in", frames)
    return summary


# ------------------------------------------------------- the hard cases


def describe(record):
    outcome = record["outcome"]
    if outcome == "pass":
        return [("pass", GOOD), (f"volume off {record['rel_err_volume']:.0e}, area off {record['rel_err_area']:.0e}", QUIET)]
    if outcome == "wrong":
        return [("WRONG", BAD), (f"volume off {record['rel_err_volume']:.1e}, area off {record['rel_err_area']:.1e}", BAD)]
    return [(outcome, BAD), ((record.get("why") or "")[:70], QUIET)]


def gallery(out, name, heading, cases, columns, size=300):
    """One row a case, one picture a column: (label, results directory,
    records of that run, kernel)."""
    wide = len(columns) * size + (len(columns) - 1) * 8
    rows = [caption(wide, [(heading, INK)], 2)]
    for case in cases:
        panels = []
        for label, bench, records, kernel in columns:
            record = records[(kernel, case)]
            step = bench / "artifacts" / kernel / f"{case.split('/')[-1]}.step"
            if step.exists() and record["outcome"] in ("pass", "wrong", "built"):
                picture = render.draw(render.load(step), size, render.camera(38.0, 28.0))
            else:
                picture = refusal(size, label, record.get("why") or record["outcome"])
            panels.append(stack([picture, caption(size, [(label, INK)] + describe(record), 1)], 0))
        title = caption(wide, [(case.split("/")[-1], INK), (columns[0][2][(columns[0][3], case)]["title"], QUIET)], 1)
        rows.append(stack([title, beside(panels)], 0))
    render.save(out / name, stack(rows, 14))


def read(bench):
    data = json.loads((bench / "fillet-baseline.json").read_text())
    return data, {(r["kernel"], r["case"]): r for r in data["records"]}


def hard_cases(args, out):
    bench = Path(args.bench)
    data, records = read(bench)
    cases = sorted({case for _, case in records})
    kind = {case: (records[("openkernel", case)]["outcome"], records[("occt", case)]["outcome"]) for case in cases}
    adapter_gap = lambda case: "not yet implemented in this adapter" in (records[("openkernel", case)].get("why") or "")
    ahead = [c for c in cases if kind[c][0] == "pass" and kind[c][1] != "pass"]
    wrong = [c for c in cases if kind[c][0] == "wrong"]
    behind = [c for c in cases if kind[c][0] != "pass" and kind[c][1] == "pass" and not adapter_gap(c)]
    both = [("OpenKernel", bench, records, "openkernel"), ("Open CASCADE", bench, records, "occt")]
    gallery(out, "openkernel-passes-occt-does-not.png", "OpenKernel passes, Open CASCADE does not", ahead, both)
    gallery(out, "openkernel-wrong.png", "OpenKernel is wrong (kept on show until fixed)", wrong, both)
    gallery(out, "occt-passes-openkernel-refuses.png", "Open CASCADE passes, OpenKernel refuses", behind, both)
    summary = {
        "source": str(bench),
        "kernel_commit": data["provenance"].get("kernel_commit"),
        "tally": data["tally"],
        "openkernel_passes_occt_does_not": ahead,
        "openkernel_wrong": wrong,
        "occt_passes_openkernel_refuses": behind,
        "occt_passes_adapter_has_no_constructor": [c for c in cases if kind[c][1] == "pass" and adapter_gap(c)],
        "table": [
            {"case": c, "openkernel": kind[c][0], "occt": kind[c][1], "openkernel_why": records[("openkernel", c)].get("why", ""),
             "occt_why": records[("occt", c)].get("why", "")}
            for c in cases
        ],
    }
    if args.before:
        before = Path(args.before)
        earlier, old = read(before)
        moved = [c for c in cases if old[("openkernel", c)]["outcome"] != kind[c][0]]
        columns = [("OpenKernel before", before, old, "openkernel"), ("OpenKernel now", bench, records, "openkernel"),
                   ("Open CASCADE", bench, records, "occt")]
        gallery(out, "openkernel-before-and-now.png", "Cases whose OpenKernel outcome changed", moved, columns)
        summary["before"] = {
            "source": str(before),
            "kernel_commit": earlier["provenance"].get("kernel_commit"),
            "tally": earlier["tally"],
            "changed": [{"case": c, "before": old[("openkernel", c)]["outcome"], "now": kind[c][0]} for c in moved],
        }
    return summary


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--probe", required=True, help="the built teddy_bear example")
    parser.add_argument("--bench", help="a brep-bench fillet results directory")
    parser.add_argument("--before", help="an earlier results directory, to show what changed")
    parser.add_argument("--parasolid", help="Parasolid's all-six solid as STEP (from onshape_teddy.py), for a fourth column")
    parser.add_argument("--out", required=True)
    parser.add_argument("--ffmpeg")
    parser.add_argument("--frames", type=int, default=60)
    args = parser.parse_args()
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    summary = {"teddy_bear": teddy(args, out)}
    if args.bench:
        summary["brep_bench_fillets"] = hard_cases(args, out)
    (out / "results.json").write_text(json.dumps(summary, indent=1))
    print("wrote", out / "results.json")


if __name__ == "__main__":
    main()
