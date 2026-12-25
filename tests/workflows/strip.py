"""The thin wall in Open CASCADE, and where its solids may have corners."""
import math
from pathlib import Path

import numpy as np
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
from OCP.BRepPrimAPI import BRepPrimAPI_MakePrism
from OCP.gp import gp_Dir, gp_Pln, gp_Pnt, gp_Vec

import s_curve
from s_curve import corner, edge_of, end, fillet, flat_at, middle, nearest, sample

FILE = Path(__file__).resolve().parent / "strip_cases.txt"


def load():
    text, cases = FILE.read_text(), {}
    for block in text.split("\ncase ")[1:]:
        name, *lines = block.splitlines()
        case = s_curve.read("case " + block)[name.strip()]
        case["picks"] = []
        for words in map(str.split, lines):
            if words and words[0] == "fillet":
                case["r"] = float(words[1])
            elif words and words[0] == "pick":
                case["picks"].append((words[1], [int(w) for w in words[2:]]))
        cases[case["id"]] = case
    return cases


def build(case):
    outline, h = case["outline"], case["h"]
    wire = BRepBuilderAPI_MakeWire()
    for i, side in enumerate(outline):
        wire.Add(edge_of(corner(outline, i), side))
    face = BRepBuilderAPI_MakeFace(gp_Pln(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1)), wire.Wire()).Face()
    solid = BRepPrimAPI_MakePrism(face, gp_Vec(0, 0, h)).Shape()
    edges = []
    for where, run in case["picks"]:
        z = h if where == "top" else 0.0
        level = flat_at(solid, z)
        edges += [nearest(level, (*middle(corner(outline, i), outline[i]), z)) for i in run]
    return fillet(solid, edges, case["r"])


def may_be_sharp(case):
    """The wall's own edges that were not rounded, all that lies in its flat
    ends, and the creases of a loop where two rounds meet at an upright."""
    outline, h = case["outline"], case["h"]
    n, picks = len(outline), {("bottom", i) for w, run in case["picks"] if w == "bottom" for i in run}
    picks |= {("top", i) for w, run in case["picks"] if w == "top" for i in run}
    drawn = []
    for i, side in enumerate(outline):
        a, b = corner(outline, i), end(side)
        drawn.append(np.array([a, b]) if side[0] == "line" else np.array(sample(edge_of(None, side), 1500))[:, :2])

    def apart(p, i):
        a, b = drawn[i][:-1], drawn[i][1:]
        d = b - a
        t = np.clip(np.sum((p - a) * d, axis=1) / np.sum(d * d, axis=1), 0, 1)
        return float(np.sqrt(np.min(np.sum((a + d * t[:, None] - p) ** 2, axis=1))))

    def off(p, i):
        """How far from the whole straight line of a side."""
        a, b = drawn[i][0], drawn[i][-1]
        d = (b - a) / np.linalg.norm(b - a)
        return abs(d[0] * (p[1] - a[1]) - d[1] * (p[0] - a[0]))

    ends = [i for i in (3, 7) if ("bottom", i) not in picks]
    met = [i for i in range(n) if ("bottom", i) in picks and ("bottom", (i - 1) % n) in picks
           and i in (0, 3, 4, 7)]

    def test(points):
        at = [np.array(p[:2]) for p in points]
        for where, z in (("bottom", 0.0), ("top", h)):
            if all(abs(p[2] - z) < 1e-5 for p in points):
                for i in range(n):
                    if (where, i) not in picks and all(apart(q, i) < 1e-3 for q in at):
                        return True
        if any(all(off(q, i) < 1e-5 for q in at) for i in ends):
            return True
        if all(math.dist(q, at[0]) < 1e-6 for q in at):
            return any(math.dist(at[0], corner(outline, i)) < 1e-5 for i in (0, 3, 4, 7))
        # Over a corner of a loop: as far in from the one side as the other.
        return any(all(abs(off(q, i) - off(q, i - 1)) < 1e-4 and math.dist(q, corner(outline, i)) < 1.6 * case["r"]
                       for q in at) for i in met)

    return test
