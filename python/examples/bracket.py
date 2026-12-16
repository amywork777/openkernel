"""L bracket with a mounting hole. Dimensions in mm."""
from openkernel import *

def build():
    with BuildPart() as part:
        Box(40, 30, 4)
        Box(4, 30, 30)
        with Locations((22, 15, -1)):
            Cylinder(3, 6, mode=Mode.SUBTRACT)
    return part.part

if __name__ == "__main__":
    shape = build()
    export_step(shape, "bracket.step")
    print(f"bracket: volume={shape.volume:.6f}, valid={shape.is_valid()}")
