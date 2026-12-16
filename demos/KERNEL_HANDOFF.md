# Showcase geometry: main-session handoff

No kernel source was modified. Reproduce with `python3 demos/scripts/showcase.py`.
Models use the kernel snapshot underlying demos at 1be33d8. Model units are mm.
Every exported body passes `topo::check`; every component mesh is closed.
These checks do not prove nonintersection or watertightness of entire assemblies.

## Reproduced unsupported operations

- Organic loft end-edge variable blend, radii [1, 2] mm:
  `Unsupported(Edge#0, "expected an elliptical plane-cylinder arc with planar stops")`.
  The 1.4 mm shell **does** succeed (one end opened). This is a hollow grip,
  not a production mouse enclosure. Shell generation takes about 24 s in the
  recorded cold sample; this is exposed in the UI.
- Five-way Boolean collector, blending its edges at 1.2 mm:
  `Unsupported(Edge#16, "an edge that is neither straight nor a circle")`.
  Its branch joints remain sharp. Six-bolt flanges are separate bodies.

## Requested work not claimed as complete

- Rotor: 32 independently lofted cambered cubic blades with 60-degree nominal
  spanwise orientation change and rounded hub. Blades overlap the hub but are
  not fused; blade-root fillets are not generated. Main session should implement
  and validate curved loft/analytic union and root blending before calling it
  a manufacturing blisk. This generator has not established a union failure.
- Gearbox: shell, rounded perimeter and bored unioned bosses work. Exterior
  ribs are separate bodies; drafts and intersecting root blends are not applied.
- Exchanger: 84 hollow tubes and 13 fins, with overlaps. No fused material or
  separate fluid domain; no lattice manufacturability claim.
- Spring: cubic loft through circular stations, not an exact analytic helix.
- Gear pair: mathematically sampled involute flanks, polygonal extrusion, two
  separate bodies. No tooth contact, backlash or strength validation.

The main kernel session owns any geometry fixes. This handoff is recorded in
COORDINATION.md; no message was sent to another person or session.
