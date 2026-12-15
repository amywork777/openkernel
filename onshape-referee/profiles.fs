                } else if (kind == 8) {
                    const profile = id + "section";
                    const flat = size(a)==4;
                    const sketch = newSketchOnPlane(context,profile,{"sketchPlane":
                        flat ? plane(vector(0,0,a[3])*mm,vector(0,0,1),vector(1,0,0)) :
                        plane(vector(0,a[1]/2,0)*mm,vector(0,-1,0),vector(1,0,0))});
                    for (var j=0; j<size(a[2]); j+=1) {
                        const p = a[2][j];
                        const u = vector(p[0],p[1])*mm;
                        const v = vector(p[2],p[3])*mm;
                        if (size(p)==4) {
                            skLineSegment(sketch,"seg"~j,{"start":u,"end":v});
                        } else {
                            skArc(sketch,"seg"~j,{"start":u,"mid":vector(p[4],p[5])*mm,"end":v});
                        }
                    }
                    skSolve(sketch);
                    opExtrude(context,id+"extrude",{"entities":qSketchRegion(profile),
                        "direction": flat ? vector(0,0,1) : vector(0,-1,0),"endBound":BoundingType.BLIND,"endDepth":a[1]*mm});
                } else if (kind == 9) {
                    const profile = id+"profile";
                    var pts = [];
                    for (var p in a[3]) { pts=append(pts,vector(p[0],p[1],p[2])*mm); }
                    if (a[1]==1) {
                        opCreateBSplineCurve(context,profile+"arc",{"bSplineCurve":bSplineCurve({
                            "degree":2,"isPeriodic":false,"controlPoints":subArray(pts,0,3),
                            "weights":[1,a[4],1],"knots":knotArray([0,1])})});
                        for (var l=2; l<8; l+=2) {
                            opFitSpline(context,profile+("line"~l),{"points":[pts[l],pts[l+2]]});
                        }
                    } else {
                        opCreateBSplineCurve(context,profile,{"bSplineCurve":bSplineCurve({
                            "degree":3,"isPeriodic":true,"controlPoints":pts})});
                    }
                    opFillSurface(context,id+"fill",{"edgesG0":qCreatedBy(profile,EntityType.EDGE)});
                    const region = qCreatedBy(id+"fill",EntityType.FACE);
                    if (a[1]==1) {
                        opRevolve(context,id+"spin",{"entities":region,
                            "axis":line(vector(0,0,0)*mm,vector(0,0,1)),"angleForward":360*degree});
                    } else {
                        opExtrude(context,id+"extrude",{"entities":region,
                            "direction":vector(0,0,1),"endBound":BoundingType.BLIND,"endDepth":a[2]*mm});
                    }
