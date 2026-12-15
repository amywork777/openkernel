function(context is Context, queries is map) {
    const data = INPUT;
    const mm = millimeter;
    const allBodies = qEverything(EntityType.BODY);
    const solids = qBodyType(allBodies, BodyType.SOLID);
    if (evaluateQueryCount(context, solids) != 0) { return [-1]; }
    var result = [];
    for (var i = 0; i < size(data); i += 1) {
        const base = newId() + ("part" ~ i);
        var step = 0;
        var done = 0;
        var stack = [];
        var measures = [0,0,0,0,0,0];
        try silent {
            for (var a in data[i]) {
                const id = base + ("build" ~ step);
                const kind = a[0];
                if (kind == 0) {
                    const facesToShell=qContainsPoint(qOwnedByBody(solids,EntityType.FACE),vector(0,0,a[1])*mm);
                    opShell(context,id,{"entities":facesToShell,"thickness":-a[2]*mm});
                } else if (kind == 1) {
                    fCuboid(context,id,{"corner1":vector(a[1],a[2],a[3])*mm,
                        "corner2":vector(a[4],a[5],a[6])*mm});
                } else if (kind == 2) {
                    fCylinder(context,id,{"bottomCenter":vector(a[1],a[2],a[3])*mm,
                        "topCenter":vector(a[4],a[5],a[6])*mm,"radius":a[7]*mm});
                } else if (kind == 3) {
                    fCone(context,id,{"bottomCenter":vector(a[1],a[2],a[3])*mm,
                        "topCenter":vector(a[1],a[2],a[4])*mm,
                        "bottomRadius":a[5]*mm,"topRadius":a[6]*mm});
                } else if (kind == 4) {
                    opSphere(context,id,{"center":vector(a[1],a[2],a[3])*mm,"radius":a[4]*mm});
                } else if (kind == 5) {
                    opTransform(context,id,{"bodies":stack[size(stack)-1],
                        "transform":rotationAround(line(vector(a[1],a[2],0)*mm,vector(0,0,1)),a[3]*radian)});
                } else if (kind == 6 || kind == 7) {
                    var edges = qOwnedByBody(stack[size(stack)-1],EntityType.EDGE);
                    if (a[2] == 1) { edges = qParallelEdges(edges,vector(0,0,1)); }
                    if (kind == 6) {
                        opFillet(context,id,{"entities":edges,"radius":a[1]*mm});
                    } else {
                        opChamfer(context,id,{"entities":edges,"chamferType":ChamferType.EQUAL_OFFSETS,"width":a[1]*mm});
                    }
                EXTRA
                } else {
                    const n = size(stack);
                    const tool = stack[n-1];
                    const stock = stack[n-2];
                    stack = subArray(stack,0,n-2);
                    if (kind == 10) {
                        opBoolean(context,id,{"targets":stock,"tools":tool,"operationType":BooleanOperationType.SUBTRACTION});
                    } else {
                        opBoolean(context,id,{"tools":qUnion([stock,tool]),
                            "operationType":kind == 11 ? BooleanOperationType.UNION : BooleanOperationType.INTERSECTION});
                    }
                }
                if ((kind >= 1 && kind <= 4) || kind >= 8) {
                    const body = size(stack) == 0 ? solids : qSubtraction(solids,qUnion(stack));
                    stack = append(stack,qUnion(evaluateQuery(context,body)));
                }
                step += 1;
            }
            const faces = qOwnedByBody(solids,EntityType.FACE);
            const props = evApproximateMassProperties(context,{"entities":solids,"density":1*kilogram/meter^3});
            measures = [evaluateQueryCount(context,faces),
                evVolume(context,{"entities":solids,"accuracy":VolumeAccuracy.HIGH})/meter^3,
                evArea(context,{"entities":faces})/meter^2,
                props.centroid[0]/meter,props.centroid[1]/meter,props.centroid[2]/meter];
            done = 1;
        }
        for (var v in [i,step,done,evaluateQueryCount(context,solids)]) { result = append(result,v); }
        for (var v in measures) { result = append(result,v); }
        if (evaluateQueryCount(context,solids) > 0) {
            opDeleteBodies(context,base+"clear",{"entities":solids});
        }
    }
    return result;
}
