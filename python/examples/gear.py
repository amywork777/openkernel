"""Illustrative polygon-tooth gear, not an involute production gear."""
import math
from openkernel import *

def build(teeth=16):
    points = []
    for i in range(teeth*4):
        angle = 2*math.pi*i/(teeth*4)
        radius = 18 if i % 4 in (1, 2) else 15
        points.append((radius*math.cos(angle), radius*math.sin(angle)))
    with BuildPart() as part:
        with BuildSketch():
            Polygon(*points)
        extrude(amount=5)
        Cylinder(4, 6, mode=Mode.SUBTRACT)
    return part.part

if __name__ == "__main__":
    shape = build()
    export_step(shape, "gear.step")
    print(f"gear: volume={shape.volume:.6f}, valid={shape.is_valid()}")
