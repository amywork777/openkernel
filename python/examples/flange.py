"""Flange with a central bore and six bolt holes."""
from openkernel import *

def build():
    with BuildPart() as part:
        Cylinder(20, 4)
        Cylinder(8, 12)
        Cylinder(4, 14, mode=Mode.SUBTRACT)
        with PolarLocations(15, 6):
            Cylinder(2, 6, mode=Mode.SUBTRACT)
    return part.part

if __name__ == "__main__":
    shape = build()
    export_step(shape, "flange.step")
    print(f"flange: volume={shape.volume:.6f}, valid={shape.is_valid()}")
