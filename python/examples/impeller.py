"""Straight-bladed demonstration impeller, not an aerodynamic design."""
from openkernel import *

def build():
    disk = Cylinder(22, 2)
    hub = Cylinder(5, 10)
    blade = Box(17, 1.5, 6).moved((3, -.75, 1))
    result = disk + hub
    for i in range(6):
        result = result + blade.rotate(Axis.Z, i*60)
    return result - Cylinder(2, 12)

if __name__ == "__main__":
    shape = build()
    export_step(shape, "impeller.step")
    print(f"impeller: volume={shape.volume:.6f}, valid={shape.is_valid()}")
