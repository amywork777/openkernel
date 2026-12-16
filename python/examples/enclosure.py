"""Open rectangular enclosure with two internal mounting posts."""
from openkernel import *

def build():
    body = Box(40, 30, 16)
    top = body.faces().sort_by(Axis.Z)[-1]
    body = shell(body, thickness=1.5, openings=[top])
    for x in (8, 32):
        post = Cylinder(3, 5).moved((x, 15, 0))
        bore = Cylinder(1, 6).moved((x, 15, 1.5))
        body = (body + post) - bore
    return body

if __name__ == "__main__":
    shape = build()
    export_step(shape, "enclosure.step")
    print(f"enclosure: volume={shape.volume:.6f}, valid={shape.is_valid()}")
