"""Independent constructions for a fresh, empty Onshape Part Studio.

REST evaluates each function in a temporary context. No geometry, topology
or dimensions from OpenKernel's serializers are used as inputs.
"""

BUILD = {
    "sphere": """
        opSphere(context, id, {"center": origin,
            "radius": 15 * mm});
    """,
    "block": """
        fCuboid(context, id, {"corner1": vector(-20, -15, 0) * mm,
            "corner2": vector(20, 15, 20) * mm});
    """,
    "cylinder": """
        fCylinder(context, id, {"bottomCenter": origin,
            "topCenter": vector(0, 0, 50) * mm, "radius": 10 * mm});
    """,
    "cone": """
        fCone(context, id, {"bottomCenter": origin, "bottomRadius": 20 * mm,
            "topCenter": vector(0, 0, 30) * mm, "topRadius": 10 * mm});
    """,
    "sector": """
        const profile = newId() + "trapezoid";
        const sketch = newSketchOnPlane(context, profile, {
            "sketchPlane": plane(origin, vector(0, -1, 0), vector(1, 0, 0))});
        const corners = [vector(0,0), vector(20,0), vector(10,30), vector(0,30)];
        for (var k = 0; k < 4; k += 1) {
            skLineSegment(sketch, "edge" ~ k, {"start": corners[k] * mm,
                "end": corners[(k+1)%4] * mm});
        }
        skSolve(sketch);
        opRevolve(context, id, {"entities": qSketchRegion(profile),
            "axis": line(origin, vector(0, 0, 1)), "angleForward": 120 * degree});
    """,
    "tilted": """
        fCone(context, id, {"bottomCenter": vector(-10, 20, 5) * mm,
            "bottomRadius": 11 * mm, "topCenter": vector(-1, 8, 41) * mm,
            "topRadius": 0 * mm});
    """,
    "bore": """
        fCuboid(context, id, {"corner1": vector(-30, -20, 0) * mm,
            "corner2": vector(30, 20, 10) * mm});
        const drill = newId() + "drill";
        fCylinder(context, drill, {"bottomCenter": vector(10, 5, -5) * mm,
            "topCenter": vector(10, 5, 15) * mm, "radius": 5 * mm});
        opBoolean(context, newId() + "cut", {
            "targets": qCreatedBy(id, EntityType.BODY),
            "tools": qCreatedBy(drill, EntityType.BODY),
            "operationType": BooleanOperationType.SUBTRACTION});
    """,
    "chamfer": """
        fCylinder(context, id, {"bottomCenter": origin,
            "topCenter": vector(0, 0, 30) * mm, "radius": 20 * mm});
        opChamfer(context, newId() + "bevel", {
            "entities": qCreatedBy(id, EntityType.EDGE),
            "chamferType": ChamferType.EQUAL_OFFSETS, "width": 2 * mm});
    """,
    "rounded": """
        fCuboid(context, id, {"corner1": vector(-20, -15, 0) * mm,
            "corner2": vector(20, 15, 20) * mm});
        opFillet(context, newId() + "round", {
            "entities": qCreatedBy(id, EntityType.EDGE), "radius": 3 * mm});
    """,
    "shell": """
        const inside = newId() + "inside";
        opSphere(context, id, {"center": origin, "radius": 20 * mm});
        opSphere(context, inside, {"center": origin, "radius": 18 * mm});
        opBoolean(context, newId() + "hollow", {
            "targets": qCreatedBy(id, EntityType.BODY),
            "tools": qCreatedBy(inside, EntityType.BODY),
            "operationType": BooleanOperationType.SUBTRACTION});
    """,
    "union": """
        opSphere(context, id, {"center": origin, "radius": 20 * mm});
        opSphere(context, newId() + "second", {
            "center": vector(0, 0, 24) * mm, "radius": 20 * mm});
        opBoolean(context, newId() + "join", {
            "tools": qBodyType(qEverything(EntityType.BODY), BodyType.SOLID),
            "operationType": BooleanOperationType.UNION});
    """,
    "rims": """
        fCylinder(context, id, {"bottomCenter": origin,
            "topCenter": vector(0, 0, 30) * mm, "radius": 20 * mm});
        opFillet(context, newId() + "rims", {
            "entities": qCreatedBy(id, EntityType.EDGE), "radius": 2 * mm});
    """,
    "offset": """
        fCone(context, id, {"bottomCenter": origin, "bottomRadius": 20 * mm,
            "topCenter": vector(0, 0, 30) * mm, "topRadius": 10 * mm});
        opOffsetFace(context, newId() + "expand", {
            "moveFaces": qCreatedBy(id, EntityType.FACE), "offsetDistance": 2 * mm});
    """,
    "lens": """
        const radii = 20 * mm;
        opSphere(context, id, {"center": origin, "radius": radii});
        opSphere(context, newId() + "second", {
            "center": vector(0, 0, 24) * mm, "radius": radii});
        opBoolean(context, newId() + "lens", {
            "tools": qBodyType(qEverything(EntityType.BODY), BodyType.SOLID),
            "operationType": BooleanOperationType.INTERSECTION});
    """,
    "torus": """
        const profile = newId() + "profile";
        const sketch = newSketchOnPlane(context, profile, {
            "sketchPlane": plane(origin, vector(0, -1, 0), vector(1, 0, 0))});
        skCircle(sketch, "disk", {"center": vector(30, 0) * mm, "radius": 5 * mm});
        skSolve(sketch);
        opRevolve(context, id, {"entities": qSketchRegion(profile),
            "axis": line(origin, vector(0, 0, 1)), "angleForward": 360 * degree});
    """,
}


# Same dimensions as the cylinder. The local wall is a rational loft.
BUILD["spline"] = BUILD["cylinder"]


def script(name):
    return """
    function(context is Context, queries is map) {
        const mm = millimeter;
        const origin = vector(0, 0, 0) * mm;
        const id = newId() + "part";
    """ + (BUILD[name] if name else "") + """
        const solid = qBodyType(qEverything(EntityType.BODY), BodyType.SOLID);
        const faces = qOwnedByBody(solid, EntityType.FACE);
        const props = evApproximateMassProperties(context, {
            "entities": solid, "density": 1 * kilogram / meter^3});
        const tensor = props.inertia / (kilogram * meter^2);
        return [evaluateQueryCount(context, solid),
                evaluateQueryCount(context, faces),
                evaluateQueryCount(context, qOwnedByBody(solid, EntityType.EDGE)),
                evaluateQueryCount(context, qOwnedByBody(solid, EntityType.VERTEX)),
                evVolume(context, {"entities": solid, "accuracy": VolumeAccuracy.HIGH}) / meter^3,
                evArea(context, {"entities": faces}) / meter^2,
                props.centroid[0] / meter, props.centroid[1] / meter,
                props.centroid[2] / meter,
                tensor[0][0], tensor[0][1], tensor[0][2],
                tensor[1][0], tensor[1][1], tensor[1][2],
                tensor[2][0], tensor[2][1], tensor[2][2]];
    }
    """


# A diagnostic for the exact cylindrical loft in the spline fixture.
# Compare positions and unit normals independently of mass quadrature.
WALL = """
function(context is Context, queries is map) {
    const bodies = qBodyType(qEverything(EntityType.BODY), BodyType.SOLID);
    const faces = qOwnedByBody(bodies, EntityType.FACE);
    const wall = qSubtraction(faces, qGeometry(faces, GeometryType.PLANE));
    var uv = [];
    for (var i = 0; i <= 32; i += 1) {
        for (var j = 0; j <= 8; j += 1) {
            uv = append(uv, vector(i / 32, j / 8));
        }
    }
    const planes = evFaceTangentPlanes(context, {"face": wall, "parameters": uv});
    var dr = 0;
    var dn = 0;
    var lo = 1;
    var hi = -1;
    for (var plane in planes) {
        const p = plane.origin / meter;
        const radial = vector(p[0],p[1],0);
        dr = max(dr, abs(norm(radial)-0.01));
        dn = max(dn, norm(normalize(radial)-plane.normal));
        lo = min(lo,p[2]);
        hi = max(hi,p[2]);
    }
    return [evaluateQueryCount(context,wall),size(planes),dr,dn,lo,hi];
}
"""
