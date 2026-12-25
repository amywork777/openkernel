"""The teddy bear round test in Parasolid, through Onshape's public REST API.

Onshape's modeller is Parasolid, so its fillet feature is how this demo asks
Parasolid the question. One STEP file with three copies of the unrounded
bear, 10 m apart, is imported into a new public document. Five fillet
features of radius 1 m follow, each choosing its edges by a point on them:

    copy 0   the three convex edges, then the three concave ones
    copy 1   the three concave edges, then the three convex ones
    copy 2   all six edges in one feature

"Then" means the edges as the first feature left them: each fillet takes the
half of every edge that is still there, 0.5 m from its far end. Tangent
propagation is off; every other setting is the feature's default. The Part
Studio is exported once as STEP and each solid in it is measured by Open
CASCADE with the measurer the other columns use.

The bear is 4 m across here, not 4 mm, because Parasolid works to 1e-8 m:
at this size that is a few parts in a billion of the body.

Live calls spend an annual allowance, so nothing is retried: at most
MAX_CALLS requests, and every reply is written to STATE as it arrives, so a
run that stops can be read and resumed by hand. Credentials come from
ONSHAPE_ACCESS_KEY and ONSHAPE_SECRET_KEY in the environment and are never
written anywhere.

    python demos/fillets/onshape_teddy.py build OUT_DIR      # no network
    python demos/fillets/onshape_teddy.py live OUT_DIR       # the calls
    python demos/fillets/onshape_teddy.py measure OUT_DIR    # no network
"""
import base64
import http.client
import json
import os
import secrets
import sys
import time
from pathlib import Path
from urllib.parse import urlsplit

MAX_CALLS = 14
SPACING = 10.0
RADIUS = 1.0
CONVEX = [(3.5, 2, 2), (2, 3.5, 2), (2, 2, 3.5)]
CONCAVE = [(0.5, 2, 2), (2, 0.5, 2), (2, 2, 0.5)]
# (copy, name, points): the order is the order of the features.
STEPS = [
    (0, "convex-then-concave 1 convex", CONVEX),
    (0, "convex-then-concave 2 concave", CONCAVE),
    (1, "concave-then-convex 1 concave", CONCAVE),
    (1, "concave-then-convex 2 convex", CONVEX),
    (2, "all-six", CONVEX + CONCAVE),
]
COPIES = ["convex-then-concave", "concave-then-convex", "all-six"]


def build(out):
    """Three unrounded bears in one STEP file, in metres."""
    from OCP.BRep import BRep_Builder
    from OCP.BRepBuilderAPI import BRepBuilderAPI_Transform
    from OCP.Interface import Interface_Static
    from OCP.STEPControl import STEPControl_AsIs, STEPControl_Writer
    from OCP.TopoDS import TopoDS_Compound
    from OCP.gp import gp_Trsf, gp_Vec

    from occt_teddy import teddy

    writer = STEPControl_Writer()
    Interface_Static.SetCVal_s("xstep.cascade.unit", "M")
    Interface_Static.SetCVal_s("write.step.unit", "M")
    Interface_Static.SetIVal_s("write.step.assembly", 0)  # one product holding three solids
    builder, compound = BRep_Builder(), TopoDS_Compound()
    builder.MakeCompound(compound)
    for k in range(3):
        move = gp_Trsf()
        move.SetTranslation(gp_Vec(SPACING * k, 0, 0))
        builder.Add(compound, BRepBuilderAPI_Transform(teddy(2.0, 2.0), move, True).Shape())
    writer.Transfer(compound, STEPControl_AsIs)
    path = out / "three-bears.step"
    writer.Write(str(path))
    return path


class Client:
    def __init__(self, state_path):
        self.path = state_path
        self.state = json.loads(state_path.read_text()) if state_path.exists() else {"calls": []}

    def save(self):
        self.path.write_text(json.dumps(self.state, indent=1) + "\n")

    def call(self, kind, path, data=None, content="application/json", binary=False):
        """One request. `kind` names the endpoint for the log; no ids are logged."""
        host = urlsplit(os.environ.get("ONSHAPE_BASE_URL", "https://cad.onshape.com")).hostname
        if not host or not host.endswith("onshape.com"):
            raise SystemExit("unexpected Onshape host")
        auth = os.environ["ONSHAPE_ACCESS_KEY"] + ":" + os.environ["ONSHAPE_SECRET_KEY"]
        headers = {
            "Authorization": "Basic " + base64.b64encode(auth.encode()).decode(),
            "Content-Type": content,
            "Accept": "application/octet-stream" if binary else "application/json",
        }
        path = "/api/v10" + path
        for _ in range(3):
            if len(self.state["calls"]) >= MAX_CALLS:
                raise SystemExit(f"stopping at the limit of {MAX_CALLS} calls")
            conn = http.client.HTTPSConnection(host, timeout=120)
            row = {"kind": kind, "time": time.strftime("%FT%T%z")}
            self.state["calls"].append(row)
            self.save()
            try:
                conn.request("GET" if data is None else "POST", path, data, headers)
                reply = conn.getresponse()
                raw = reply.read()
            finally:
                conn.close()
            row.update(status=reply.status, remaining=reply.getheader("X-Rate-Limit-Remaining"))
            self.save()
            if reply.status == 307 and binary:
                to = urlsplit(reply.getheader("Location"))
                if to.scheme != "https" or not to.hostname or not to.hostname.endswith(".onshape.com"):
                    raise SystemExit("unexpected export redirect")
                host, path = to.hostname, to.path + ("?" + to.query if to.query else "")
                continue
            if reply.status in (402, 429):
                row["retry_after"] = reply.getheader("Retry-After")
                self.save()
                raise SystemExit(f"Onshape answered {reply.status}: stopping, nothing is retried")
            if not 200 <= reply.status < 300:
                row["error"] = raw[:600].decode("utf-8", "replace")
                self.save()
                raise SystemExit(f"Onshape HTTP {reply.status} on {kind}")
            return raw if binary else json.loads(raw)
        raise SystemExit("too many redirects")

    def wait(self, kind, job):
        for delay in (10, 20, 40):
            if job["requestState"] != "ACTIVE":
                break
            time.sleep(delay)
            job = self.call(kind, "/translations/" + job["id"])
        if job["requestState"] != "DONE":
            self.state[kind + "_failure"] = job.get("failureReason")
            self.save()
            raise SystemExit(f"{kind}: translation {job['requestState']}")
        return job


def edges(copy, points):
    picks = ",".join(
        f"qContainsPoint(qEverything(EntityType.EDGE),vector({x + SPACING * copy},{y},{z})*meter)"
        for x, y, z in points
    )
    return f"query=qUnion([{picks}]);"


def fillet(name, copy, points):
    def enum(key, kind, value):
        return {"btType": "BTMParameterEnum-145", "parameterId": key, "enumName": kind, "value": value}

    return {
        "btType": "BTFeatureDefinitionCall-1406",
        "feature": {
            "btType": "BTMFeature-134",
            "featureType": "fillet",
            "name": name,
            "suppressed": False,
            "returnAfterSubfeatures": False,
            "parameters": [
                enum("filletType", "FilletType", "EDGE"),
                {
                    "btType": "BTMParameterQueryList-148",
                    "parameterId": "entities",
                    "queries": [{"btType": "BTMIndividualQuery-138", "queryString": edges(copy, points)}],
                },
                {"btType": "BTMParameterBoolean-144", "parameterId": "tangentPropagation", "value": False},
                enum("blendControlType", "BlendControlType", "RADIUS"),
                enum("crossSection", "FilletCrossSection", "CIRCULAR"),
                {
                    "btType": "BTMParameterQuantity-147",
                    "parameterId": "radius",
                    "expression": f"{RADIUS:g} m",
                    "isInteger": False,
                },
            ],
        },
    }


def live(out):
    client = Client(out / "onshape-state.json")
    state = client.state
    if "workspace" not in state:
        doc = client.call(
            "create", "/documents", json.dumps({"name": "Synthetic fillet corner test", "isPublic": True}).encode()
        )
        state["workspace"] = "/d/" + doc["id"] + "/w/" + doc["defaultWorkspace"]["id"]
        client.save()
    ws = state["workspace"]
    if "studio" not in state:
        boundary = secrets.token_hex(24)
        marker = ("--" + boundary).encode()
        data = bytearray()
        for key in ("storeInDocument", "translate", "flattenAssemblies", "importWithinDocument"):
            data.extend(marker + f'\r\nContent-Disposition: form-data; name="{key}"\r\n\r\ntrue\r\n'.encode())
        data.extend(marker + b'\r\nContent-Disposition: form-data; name="file"; filename="three-bears.step"\r\n')
        data.extend(
            b"Content-Type: application/octet-stream\r\n\r\n"
            + (out / "three-bears.step").read_bytes()
            + b"\r\n"
            + marker
            + b"--\r\n"
        )
        job = client.call("upload", "/translations" + ws, bytes(data), "multipart/form-data; boundary=" + boundary)
        job = client.wait("import", job)
        found = job.get("resultElementIds") or []
        if len(found) != 1:
            state["import_elements"] = len(found)
            client.save()
            raise SystemExit("expected one imported Part Studio")
        state["studio"] = "/partstudios" + ws + "/e/" + found[0]
        client.save()
    studio = state["studio"]
    done = state.setdefault("features", [])
    for copy, name, points in STEPS[len(done) :]:
        reply = client.call("feature", studio + "/features", json.dumps(fillet(name, copy, points)).encode())
        done.append({"name": name, "copy": copy, "state": reply.get("featureState")})
        client.save()
    if "export" not in state:
        job = client.call(
            "export",
            studio + "/translations",
            json.dumps({"formatName": "STEP", "storeInDocument": False, "translate": True}).encode(),
        )
        job = client.wait("export", job)
        state["export"] = job.get("resultExternalDataIds") or []
        client.save()
    if not (out / "parasolid-three-bears.step").exists():
        (fid,) = state["export"]
        raw = client.call("download", "/documents/d/" + ws.split("/")[2] + "/externaldata/" + fid, binary=True)
        (out / "parasolid-three-bears.step").write_bytes(raw)
    print(json.dumps({"calls": len(state["calls"]), "features": done}, indent=1))


def measure(out):
    """Each solid of the exported file, by where it stands."""
    from OCP.Bnd import Bnd_Box
    from OCP.BRepBndLib import BRepBndLib
    from OCP.BRepCheck import BRepCheck_Analyzer
    from OCP.BRepGProp import BRepGProp
    from OCP.GProp import GProp_GProps
    from OCP.IFSelect import IFSelect_RetDone
    from OCP.Interface import Interface_Static
    from OCP.STEPControl import STEPControl_AsIs, STEPControl_Reader, STEPControl_Writer
    from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_SOLID
    from OCP.TopExp import TopExp_Explorer

    from occt_check_step import count, creases

    reader = STEPControl_Reader()  # made first: the unit settings exist only once a reader does
    if not Interface_Static.SetCVal_s("xstep.cascade.unit", "M"):
        raise SystemExit("could not set the reading unit")
    if reader.ReadFile(str(out / "parasolid-three-bears.step")) != IFSelect_RetDone:
        raise SystemExit("Open CASCADE could not read the exported file")
    reader.TransferRoots()
    shape = reader.OneShape()
    state = json.loads((out / "onshape-state.json").read_text())
    rows, it = [], TopExp_Explorer(shape, TopAbs_SOLID)
    while it.More():
        solid = it.Current()
        it.Next()
        box = Bnd_Box()
        BRepBndLib.Add_s(solid, box)
        low = box.CornerMin()
        copy = round(low.X() / SPACING)
        volume, area = GProp_GProps(), GProp_GProps()
        BRepGProp.VolumeProperties_s(solid, volume, True, False, True)
        BRepGProp.SurfaceProperties_s(solid, area)
        angles = creases(solid)
        smooth = [a for a in angles if a < 1.0]
        Interface_Static.SetCVal_s("write.step.unit", "M")
        writer = STEPControl_Writer()
        writer.Transfer(solid, STEPControl_AsIs)
        writer.Write(str(out / f"parasolid-{COPIES[copy]}.occt-copy.step"))
        rows.append(
            {
                "case": COPIES[copy],
                "kernel": "parasolid (onshape)",
                "features": [f["status"] for f in state["features"] if f["copy"] == copy],
                "valid": bool(BRepCheck_Analyzer(solid).IsValid()),
                "faces": count(solid, TopAbs_FACE),
                "edges": count(solid, TopAbs_EDGE),
                "volume": volume.Mass(),
                "area": area.Mass(),
                "smooth_edges": len(smooth),
                "worst_smooth_edge_degrees": max(smooth, default=0.0),
                "sharp_edges": len(angles) - len(smooth),
                "sharp_edge_degrees": sorted(round(a, 3) for a in angles if a >= 1.0),
            }
        )
    rows.sort(key=lambda r: COPIES.index(r["case"]))
    (out / "parasolid-teddy.json").write_text(json.dumps(rows, indent=1) + "\n")
    for row in rows:
        print(json.dumps(row))


if __name__ == "__main__":
    mode, out = sys.argv[1], Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    {"build": build, "live": live, "measure": measure}[mode](out)
