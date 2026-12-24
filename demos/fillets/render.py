"""A small software renderer for STEP solids, for the fillet demo.

Open CASCADE reads and meshes each STEP file, whichever kernel wrote it, so
both kernels' answers are drawn from the same mesher. The picture is made
with numpy alone: every triangle is sampled more finely than the pixels,
the nearest sample at each pixel wins, and the image is shaded from the
surface normals kept there. No graphics library, fonts or image library is
needed; PNG files are written with zlib.

Two looks are offered. "faces" tints each face of the solid its own colour
and draws the edges, so the layout of the patches can be read. "zebra"
reflects stripes in the surface, the usual test of smoothness: stripes that
break across an edge mean the faces meet at an angle there.

Run with the referee's Python, which has Open CASCADE and numpy:

    .referee/venv/bin/python -B demos/fillets/render.py IN.step OUT.png [faces|zebra]
"""
import math
import struct
import sys
import zlib

import numpy as np

# ---------------------------------------------------------------- meshing


def load(path, deflection=0.002):
    """Triangles, their normals and faces, and edge polylines, of a STEP file.

    Lengths come back scaled so that the solid's bounding box has unit
    diagonal and is centred on the origin; the scale and centre are returned
    so that a caller can aim at a place given in the file's own units.
    """
    from OCP.BRep import BRep_Tool
    from OCP.BRepAdaptor import BRepAdaptor_Curve
    from OCP.BRepMesh import BRepMesh_IncrementalMesh
    from OCP.Bnd import Bnd_Box
    from OCP.BRepBndLib import BRepBndLib
    from OCP.GeomLProp import GeomLProp_SLProps
    from OCP.IFSelect import IFSelect_RetDone
    from OCP.STEPControl import STEPControl_Reader
    from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_REVERSED
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopLoc import TopLoc_Location
    from OCP.TopoDS import TopoDS

    reader = STEPControl_Reader()
    if reader.ReadFile(str(path)) != IFSelect_RetDone:
        raise SystemExit(f"cannot read {path}")
    reader.TransferRoots()
    shape = reader.OneShape()
    box = Bnd_Box()
    BRepBndLib.AddOptimal_s(shape, box, False, False)
    low, high = (np.array([p.X(), p.Y(), p.Z()]) for p in (box.CornerMin(), box.CornerMax()))
    centre, size = 0.5 * (low + high), float(np.linalg.norm(high - low))
    BRepMesh_IncrementalMesh(shape, deflection * size, False, 0.08, True)

    points, normals, triangles, owners = [], [], [], []
    count = 0
    it = TopExp_Explorer(shape, TopAbs_FACE)
    face_index = 0
    while it.More():
        face = TopoDS.Face(it.Current())
        it.Next()
        location = TopLoc_Location()
        mesh = BRep_Tool.Triangulation_s(face, location)
        if mesh is None:
            face_index += 1
            continue
        transform = location.Transformation()
        surface = BRep_Tool.Surface_s(face)
        flip = -1.0 if face.Orientation() == TopAbs_REVERSED else 1.0
        for i in range(1, mesh.NbNodes() + 1):
            p = mesh.Node(i).Transformed(transform)
            points.append((p.X(), p.Y(), p.Z()))
            uv = mesh.UVNode(i)
            props = GeomLProp_SLProps(surface, uv.X(), uv.Y(), 1, 1e-9)
            if props.IsNormalDefined():
                n = props.Normal().Transformed(transform)
                normals.append((flip * n.X(), flip * n.Y(), flip * n.Z()))
            else:
                normals.append((0.0, 0.0, 0.0))
        for i in range(1, mesh.NbTriangles() + 1):
            a, b, c = mesh.Triangle(i).Get()
            if flip < 0:
                b, c = c, b
            triangles.append((count + a - 1, count + b - 1, count + c - 1))
            owners.append(face_index)
        count += mesh.NbNodes()
        face_index += 1

    lines = []
    it = TopExp_Explorer(shape, TopAbs_EDGE)
    while it.More():
        edge = TopoDS.Edge(it.Current())
        it.Next()
        if BRep_Tool.Degenerated_s(edge):
            continue
        curve = BRepAdaptor_Curve(edge)
        first, last = curve.FirstParameter(), curve.LastParameter()
        ts = np.linspace(first, last, 49)
        lines.append(np.array([[curve.Value(t).X(), curve.Value(t).Y(), curve.Value(t).Z()] for t in ts]))

    points = (np.array(points) - centre) / size
    normals = np.array(normals)
    triangles = np.array(triangles, dtype=np.int64)
    # A node with no normal of its own (a pole) takes its triangles' normal.
    flat = np.cross(points[triangles[:, 1]] - points[triangles[:, 0]], points[triangles[:, 2]] - points[triangles[:, 0]])
    flat /= np.maximum(np.linalg.norm(flat, axis=1, keepdims=True), 1e-300)
    missing = np.linalg.norm(normals, axis=1) < 0.5
    for corner in range(3):
        fix = missing[triangles[:, corner]]
        normals[triangles[fix, corner]] = flat[fix]
    return {
        "points": points,
        "normals": normals,
        "triangles": triangles,
        "owners": np.array(owners, dtype=np.int64),
        "lines": [(line - centre) / size for line in lines],
        "centre": centre,
        "size": size,
        "faces": face_index,
    }


# --------------------------------------------------------------- drawing


def camera(azimuth, elevation):
    """Rows: screen right, screen up, and toward the eye."""
    a, e = math.radians(azimuth), math.radians(elevation)
    eye = np.array([math.cos(e) * math.cos(a), math.cos(e) * math.sin(a), math.sin(e)])
    right = np.cross([0.0, 0.0, 1.0], eye)
    right /= np.linalg.norm(right)
    return np.array([right, np.cross(eye, right), eye])


def tint(face):
    """A pale colour for a face, fixed by its number."""
    hue = (face * 0.61803398875) % 1.0
    k = (np.array([0.0, 2.0, 4.0]) / 6.0 + hue) % 1.0
    return 0.62 + 0.30 * np.clip(np.abs(k * 6.0 - 3.0) - 1.0, 0.0, 1.0)


def draw(model, size, view, aim=(0.0, 0.0, 0.0), span=1.05, look="faces", oversample=2):
    """An RGB image, `size` square, of a loaded model.

    `view` is a camera matrix, `aim` the point of the model at the middle
    of the picture and `span` the width of the picture, both in the model's
    scaled lengths.
    """
    n = size * oversample
    scale = n / span
    aim = np.asarray(aim, dtype=float)
    seen = (model["points"] - aim) @ view.T
    turned = model["normals"] @ view.T
    tri = model["triangles"]
    u, v = seen[tri[:, 1], :2] - seen[tri[:, 0], :2], seen[tri[:, 2], :2] - seen[tri[:, 0], :2]
    front = u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0] > 0
    tri, owners = tri[front], model["owners"][front]

    # Put the shortest edge first, so that long thin triangles are sampled
    # finely along their length only.
    xy = seen[:, :2] * scale
    corners = xy[tri]
    lengths = np.linalg.norm(corners[:, [1, 2, 0]] - corners[:, [2, 0, 1]], axis=2)  # opposite each corner
    shortest = np.argmin(lengths, axis=1)
    tri = np.take_along_axis(tri, (shortest[:, None] + np.array([1, 2, 0])) % 3, axis=1)
    a, b, c = xy[tri[:, 0]], xy[tri[:, 1]], xy[tri[:, 2]]
    step = 0.6
    across = np.maximum(1, np.ceil(np.linalg.norm(b - a, axis=1) / step)).astype(np.int64)
    along = np.maximum(1, np.ceil(np.linalg.norm(c - a, axis=1) / step)).astype(np.int64)
    counts = (across + 1) * (along + 1)
    which = np.repeat(np.arange(len(tri)), counts)
    local = np.arange(counts.sum()) - np.repeat(np.cumsum(counts) - counts, counts)
    s = (local // (along[which] + 1)) / across[which]
    t = (local % (along[which] + 1)) / along[which]
    keep = s + t <= 1.0 + 1e-12
    which, s, t = which[keep], s[keep], t[keep]
    weights = np.stack([1.0 - s - t, s, t], axis=1)
    place = np.einsum("ij,ijk->ik", weights, seen[tri[which]])
    px = np.floor(place[:, 0] * scale + n / 2).astype(np.int64)
    py = np.floor(n / 2 - place[:, 1] * scale).astype(np.int64)
    inside = (px >= 0) & (px < n) & (py >= 0) & (py < n)
    which, weights, place, px, py = which[inside], weights[inside], place[inside], px[inside], py[inside]
    pixel = py * n + px
    order = np.lexsort((-place[:, 2], pixel))
    first = np.ones(len(order), dtype=bool)
    first[1:] = pixel[order][1:] != pixel[order][:-1]
    order = order[first]
    hit = pixel[order]

    depth = np.full(n * n, -np.inf)
    depth[hit] = place[order, 2]
    normal = np.zeros((n * n, 3))
    normal[hit] = np.einsum("ij,ijk->ik", weights[order], turned[tri[which[order]]])
    normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-300)
    owner = np.full(n * n, -1)
    owner[hit] = owners[which[order]]
    covered = owner >= 0

    image = np.ones((n * n, 3)) * np.array([0.965, 0.965, 0.955])
    key = np.array([-0.45, 0.55, 0.70])
    key /= np.linalg.norm(key)
    lit = np.clip(normal @ key, 0.0, 1.0)
    half = key + np.array([0.0, 0.0, 1.0])
    half /= np.linalg.norm(half)
    shine = np.clip(normal @ half, 0.0, 1.0) ** 48
    if look == "zebra":
        # Stripes on a far wall, seen by reflection in the surface.
        bounce = 2.0 * normal * normal[:, 2:3] - np.array([0.0, 0.0, 1.0])
        world = bounce @ view
        angle = np.arctan2(world[:, 2], np.hypot(world[:, 0], world[:, 1]))
        stripe = 0.5 + 0.5 * np.tanh(6.0 * np.sin(angle * 18.0))
        base = (0.10 + 0.86 * stripe)[:, None] * np.ones(3)
        colour = base * (0.80 + 0.20 * lit)[:, None]
    else:
        palette = np.array([tint(f) for f in range(model["faces"] + 1)])
        base = palette[np.maximum(owner, 0)]
        colour = base * (0.42 + 0.58 * lit)[:, None] + 0.25 * shine[:, None]
    image[covered] = np.clip(colour[covered], 0.0, 1.0)

    if look != "zebra":
        ink = np.zeros(n * n, dtype=bool)
        for line in model["lines"]:
            q = (line - aim) @ view.T
            gaps = np.linalg.norm(np.diff(q[:, :2], axis=0), axis=1) * scale
            pieces = np.maximum(1, np.ceil(gaps / 0.5)).astype(np.int64)
            for k in range(len(line) - 1):
                f = np.linspace(0.0, 1.0, pieces[k] + 1)[:, None]
                p = q[k] * (1.0 - f) + q[k + 1] * f
                ex = np.floor(p[:, 0] * scale + n / 2).astype(np.int64)
                ey = np.floor(n / 2 - p[:, 1] * scale).astype(np.int64)
                for dx in range(-(oversample // 2), oversample // 2 + 1):
                    for dy in range(-(oversample // 2), oversample // 2 + 1):
                        x, y = ex + dx, ey + dy
                        ok = (x >= 0) & (x < n) & (y >= 0) & (y < n)
                        at = y[ok] * n + x[ok]
                        ink[at[p[ok, 2] >= depth[at] - 0.004]] = True
        image[ink] = np.array([0.10, 0.11, 0.13])

    image = image.reshape(size, oversample, size, oversample, 3).mean(axis=(1, 3))
    return (image * 255.0 + 0.5).astype(np.uint8)


# ------------------------------------------------------------------ text

# A 5 by 7 dot face. Each letter is seven rows, each row five dots.
_DOTS = {
    "A": "01110 10001 10001 11111 10001 10001 10001", "B": "11110 10001 10001 11110 10001 10001 11110",
    "C": "01110 10001 10000 10000 10000 10001 01110", "D": "11110 10001 10001 10001 10001 10001 11110",
    "E": "11111 10000 10000 11110 10000 10000 11111", "F": "11111 10000 10000 11110 10000 10000 10000",
    "G": "01110 10001 10000 10111 10001 10001 01111", "H": "10001 10001 10001 11111 10001 10001 10001",
    "I": "01110 00100 00100 00100 00100 00100 01110", "J": "00111 00010 00010 00010 00010 10010 01100",
    "K": "10001 10010 10100 11000 10100 10010 10001", "L": "10000 10000 10000 10000 10000 10000 11111",
    "M": "10001 11011 10101 10101 10001 10001 10001", "N": "10001 11001 10101 10011 10001 10001 10001",
    "O": "01110 10001 10001 10001 10001 10001 01110", "P": "11110 10001 10001 11110 10000 10000 10000",
    "Q": "01110 10001 10001 10001 10101 10010 01101", "R": "11110 10001 10001 11110 10100 10010 10001",
    "S": "01111 10000 10000 01110 00001 00001 11110", "T": "11111 00100 00100 00100 00100 00100 00100",
    "U": "10001 10001 10001 10001 10001 10001 01110", "V": "10001 10001 10001 10001 10001 01010 00100",
    "W": "10001 10001 10001 10101 10101 11011 10001", "X": "10001 10001 01010 00100 01010 10001 10001",
    "Y": "10001 10001 01010 00100 00100 00100 00100", "Z": "11111 00001 00010 00100 01000 10000 11111",
    "0": "01110 10001 10011 10101 11001 10001 01110", "1": "00100 01100 00100 00100 00100 00100 01110",
    "2": "01110 10001 00001 00010 00100 01000 11111", "3": "11110 00001 00001 01110 00001 00001 11110",
    "4": "00010 00110 01010 10010 11111 00010 00010", "5": "11111 10000 11110 00001 00001 10001 01110",
    "6": "00110 01000 10000 11110 10001 10001 01110", "7": "11111 00001 00010 00100 01000 01000 01000",
    "8": "01110 10001 10001 01110 10001 10001 01110", "9": "01110 10001 10001 01111 00001 00010 01100",
    " ": "00000 00000 00000 00000 00000 00000 00000", ".": "00000 00000 00000 00000 00000 01100 01100",
    ",": "00000 00000 00000 00000 01100 00100 01000", ":": "00000 01100 01100 00000 01100 01100 00000",
    "-": "00000 00000 00000 11111 00000 00000 00000", "+": "00000 00100 00100 11111 00100 00100 00000",
    "(": "00010 00100 01000 01000 01000 00100 00010", ")": "01000 00100 00010 00010 00010 00100 01000",
    "/": "00001 00001 00010 00100 01000 10000 10000", "%": "11001 11001 00010 00100 01000 10011 10011",
    "=": "00000 00000 11111 00000 11111 00000 00000", "'": "00100 00100 01000 00000 00000 00000 00000",
    "?": "01110 10001 00001 00010 00100 00000 00100", "<": "00010 00100 01000 10000 01000 00100 00010",
    ">": "01000 00100 00010 00001 00010 00100 01000", "_": "00000 00000 00000 00000 00000 00000 11111",
}


def write(image, text, x, y, dot=2, colour=(20, 22, 28)):
    """Writes capitals onto an image, its top left corner at (x, y)."""
    for letter in text.upper():
        rows = _DOTS.get(letter, _DOTS["?"]).split()
        for r, row in enumerate(rows):
            for c, on in enumerate(row):
                if on == "1":
                    image[y + r * dot : y + (r + 1) * dot, x + c * dot : x + (c + 1) * dot] = colour
        x += 6 * dot
    return image


def width(text, dot=2):
    return 6 * dot * len(text)


def save(path, image):
    """Writes an RGB image as a PNG file."""
    h, w, _ = image.shape
    raw = b"".join(b"\x00" + image[r].tobytes() for r in range(h))

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    with open(path, "wb") as out:
        out.write(b"\x89PNG\r\n\x1a\n")
        out.write(chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)))
        out.write(chunk(b"IDAT", zlib.compress(raw, 6)))
        out.write(chunk(b"IEND", b""))


if __name__ == "__main__":
    source, target = sys.argv[1], sys.argv[2]
    look = sys.argv[3] if len(sys.argv) > 3 else "faces"
    save(target, draw(load(source), 720, camera(38.0, 28.0), look=look))
