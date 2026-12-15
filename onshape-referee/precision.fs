        // Measure the bounded faces, then return native boundary points
        // for the reverse comparison. All lengths on the wire are metres.
        const sides = qOwnedByBody(solids,EntityType.FACE);
        var worst = 0;
        for (var p in probes[i]) {
            const d = evDistance(context,{"side0":vector(p[0],p[1],p[2])*meter,
                "side1":sides}).distance/meter;
            worst = max(worst,d);
        }
        var points = [];
        for (var vertex in evaluateQuery(context,qOwnedByBody(solids,EntityType.VERTEX))) {
            points = append(points,evVertexPoint(context,{"vertex":vertex})/meter);
        }
        for (var edge in evaluateQuery(context,qOwnedByBody(solids,EntityType.EDGE))) {
            for (var t in [0.17,0.51,0.83]) {
                points = append(points,evEdgeTangentLine(context,{
                    "edge":edge,"parameter":t,"arcLengthParameterization":false}).origin/meter);
            }
        }
        result=append(result,worst);
        result=append(result,size(points));
        for (var pt in points) {
            for (var j=0; j<3; j+=1) { result=append(result,pt[j]); }
        }
        const alt = evApproximateCentroid(context,{"entities":solids})/meter;
        const movement = scaleUniformly(10) * rotationAround(
            line(vector(0,0,0)*meter,normalize(vector(1,2,3))),0.87*radian);
        opTransform(context,base+"move",{"bodies":solids,"transform":movement});
        const moved = evApproximateMassProperties(context,
            {"entities":solids,"density":1*kilogram/meter^3});
        const centre = (inverse(movement)*moved.centroid)/meter;
        const f2 = qOwnedByBody(solids,EntityType.FACE);
        for (var val in [alt[0],alt[1],alt[2],evaluateQueryCount(context,f2),
                evVolume(context,{"entities":solids,"accuracy":VolumeAccuracy.HIGH})/meter^3/1000,
                evArea(context,{"entities":f2})/meter^2/100,centre[0],centre[1],centre[2]]) {
            result=append(result,val);
        }
