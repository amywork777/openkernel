"""Classical Cartesian Coons oracle from independent SciPy boundary splines."""
import argparse
import json
import math
from functools import lru_cache
from pathlib import Path

import numpy as np
from scipy.interpolate import BSpline
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.BRep import BRep_Tool
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.TopAbs import TopAbs_FACE, TopAbs_SOLID, TopAbs_EDGE
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Pnt, gp_Vec


def spline(points, weights):
    points, weights = np.asarray(points), np.asarray(weights)
    degree = len(points) - 1
    knots = [0.] * (degree + 1) + [1.] * (degree + 1)
    n = BSpline(knots, points * weights[:, None], degree)
    w = BSpline(knots, weights, degree)
    dn, dw = n.derivative(), w.derivative()

    def jet(t):
        numerator, denominator = n(t), w(t)
        return numerator / denominator, (dn(t) * denominator - numerator * dw(t)) / denominator**2
    return jet


@lru_cache(None)
def boundaries(mode):
    centre, a, b = {
        0: ([0, 0, 3], [1, 0, 0], [0, 1, 0]),
        1: ([0, 0, 3], [1.4, 0, 0], [0, 1.4, 0]),
        2: ([.2, -.1, 3], [1.2, .1, .05], [-.1, .9, 0]),
    }[mode]
    centre, a, b = map(np.array, (centre, a, b))
    height = .8 if mode == 2 else 1.
    conic_weights = [1., math.sqrt(.5), 1.]
    bottom = spline([[1, 0, 0], [1, height, 0], [0, height, 0]], conic_weights)
    top = spline([centre + a, centre + a + b, centre + b], [1., .9 if mode == 1 else .55, 1.])
    if mode == 0:
        bottom = spline([[0,0,0],[.5,0,0],[1,0,0]], [1.,.7,1.])
        top = spline([[0,2,0],[.5,2,0],[1,2,0]], [1.,.9,1.])

    def side(t, bow):
        p, q = bottom(t)[0], top(t)[0]
        if mode == 2:
            return spline([p, (p + q) / 2 + np.array(bow), q], [1., .85 if t == 0 else .65, 1.])
        return spline([p, q], [1., 1.])
    return bottom, top, side(0, [.12, -.08, .1]), side(1, [-.08, .1, -.05])


axis = np.array([1., 2., 3.]) / math.sqrt(14.)
cross = np.array([[0, -axis[2], axis[1]], [axis[2], 0, -axis[0]], [-axis[1], axis[0], 0]])
rotation = np.eye(3) * math.cos(.7) + (1 - math.cos(.7)) * np.outer(axis, axis) + math.sin(.7) * cross


def expected(row, u, v):
    x = 1 - u if row["reverse"] else u
    bottom, top, left, right = boundaries(row["mode"])
    b, bu = bottom(x)
    t, tu = top(x)
    l, lv = left(v)
    r, rv = right(v)
    p00, p10, p01, p11 = bottom(0)[0], bottom(1)[0], top(0)[0], top(1)[0]
    corner = (1 - x) * (1 - v) * p00 + x * (1 - v) * p10 + (1 - x) * v * p01 + x * v * p11
    corner_u = (1 - v) * (p10 - p00) + v * (p11 - p01)
    corner_v = (1 - x) * (p01 - p00) + x * (p11 - p10)
    point = (1 - v) * b + v * t + (1 - x) * l + x * r - corner
    du = (1 - v) * bu + v * tu - l + r - corner_u
    dv = -b + t + (1 - x) * lv + x * rv - corner_v
    values = np.array([point, du * (-1 if row["reverse"] else 1), dv]) * row["scale"]
    if row["posed"]:
        values = values @ rotation.T
        values[0] += np.array([3., -2., 1.]) * row["scale"]
    return values


def integrate(row, order):
    nodes, weights = np.polynomial.legendre.leggauss(order)
    area = 0.
    for i, u in enumerate((1 + nodes) / 2):
        for j, v in enumerate((1 + nodes) / 2):
            _, a, b = expected(row, float(u), float(v))
            area += weights[i] * weights[j] / 4 * np.linalg.norm(np.cross(a, b))
    return area


def read(out, key):
    reader = STEPControl_Reader()
    assert reader.ReadFile(str(out / f"{key}.step")) == IFSelect_RetDone
    reader.SetSystemLengthUnit(1000.)  # exported metres, retained as metres
    assert reader.TransferRoots() > 0
    shape = reader.OneShape()
    assert BRepCheck_Analyzer(shape).IsValid(), key
    exp = TopExp_Explorer(shape, TopAbs_FACE)
    assert exp.More()
    face = TopoDS.Face_s(exp.Current())
    exp.Next()
    assert not exp.More()
    assert not TopExp_Explorer(shape, TopAbs_SOLID).More()
    exp = TopExp_Explorer(face, TopAbs_EDGE)
    count = 0
    while exp.More():
        assert not BRep_Tool.IsClosed_s(TopoDS.Edge_s(exp.Current()), face)
        count += 1
        exp.Next()
    assert count == 4, (key, "boundary edges", count)
    surface = BRep_Tool.Surface_s(face)
    while hasattr(surface, "BasisSurface"):
        surface = surface.BasisSurface()
    return shape, surface


def jet(surface, u, v):
    p, a, b = gp_Pnt(), gp_Vec(), gp_Vec()
    surface.D1(u, v, p, a, b)
    return np.array([[q.X(), q.Y(), q.Z()] for q in (p, a, b)])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", default=".referee/unpaired-rational-coons")
    parser.add_argument("--analytic-only", action="store_true")
    args = parser.parse_args()
    out = Path(args.output)
    rows = json.loads((out / "cases.json").read_text())
    assert len(rows) == 24
    report = []
    for row in rows:
        area, confirm = integrate(row, 12), integrate(row, 16)
        convergence = abs(area - confirm) / confirm
        assert convergence < 1e-9, (row["key"], "quadrature", convergence)
        if row["mode"] == 0:
            exact = 2 * row["scale"]**2
            assert abs(confirm - exact) / exact < 1e-9
        entry = dict(key=row["key"], reference_area=confirm, quadrature_relative_delta=convergence)
        if not args.analytic_only:
            assert row["accepted"]
            shape, surface = read(out, row["key"])
            position = derivative = 0.
            for u in sorted(set(np.linspace(0, 1, 65).tolist() + [.23, .61])):
                for v in sorted(set(np.linspace(0, 1, 17).tolist() + [.23, .61])):
                    target = expected(row, float(u), float(v))
                    actual = jet(surface, float(u), float(v))
                    position = max(position, float(np.linalg.norm(actual[0] - target[0])))
                    derivative = max(derivative, float(np.max(np.linalg.norm(actual[1:] - target[1:], axis=1))) / row["scale"])
            assert position < 1e-6, (row["key"], "position", position)
            assert derivative < 1e-7, (row["key"], "jets", derivative)
            props = GProp_GProps()
            BRepGProp.SurfaceProperties_s(shape, props, 1e-10, False)
            relative = abs(props.Mass() - confirm) / confirm
            native = abs(row["native_area"] - confirm) / confirm
            assert max(relative, native) < 1e-7, (row["key"], "area", relative, native)
            entry.update(valid=True, max_position_error=position,
                         normalized_derivative_error=derivative,
                         relative_area_error=relative, native_relative_area_error=native)
        report.append(entry)
        print("PASS", row["key"], entry, flush=True)
    filename = "analytic-baseline.json" if args.analytic_only else "referee.json"
    (out / filename).write_text(json.dumps(report, indent=2) + "\n")
    print("Passed 24 independent unpaired rational Coons cases", flush=True)


if __name__ == "__main__":
    main()
