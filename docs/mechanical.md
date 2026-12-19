# Mechanical: wall plate, board, body (Rev D)

Frame: x right, y up, looking at the wall; origin = plate centre; z = 0 is the wall, +z out of the wall.

| Part | Source | Key dimensions |
|---|---|---|
| Wall plate | [`enclosure/plate.scad`](../enclosure/plate.scad) | 104 × 96 × 3 mm. Slots 4.5 mm wide: vertical at x = 0, \|y\| 29–42.5; horizontal at y = 0, \|x\| 26–46. Wire hole 36 × 34 at (0, −3). M2 bosses 7 mm tall at the board holes (±44, ±33); zip-tie post at (−27, −42.5) |
| Board | `hardware/thermostat.kicad_pcb` | 100 × 74 × 1.6 mm, underside at z = 10. Holes at (±44, ±33) |
| Body | [`enclosure/case.scad`](../enclosure/case.scad) | Superellipse (n 4.5) 122 × 116 mm at the wall, 26.6 mm deep, 2 mm walls and skin, sides taper 3 mm, 9 mm front roundover. Dead front: 0.6 mm skin over the display and LED. An inner collar hugs the plate and carries the snap grooves |

Mounting:

1. Screw the plate to the wall through any two opposite slots, with the wires through the centre hole.
2. Push the wires into the terminal ([wiring.md](wiring.md)), tie the bundle to the post, then screw the board to the bosses
   with four M2 × 5 self-tapping screws.
3. Press the body on until the side ribs click. To remove it, lever at the bottom notch.

The Braeburn 2020NC scan that drove Revs A–C is no longer used and has been removed from the models.

## Premium finish: CNC unibody (`finish = "cnc"`)

`openscad -D 'finish="cnc"' -D 'part="body"' -o body_cnc.stl enclosure/case.scad` gives the same pebble milled from solid.

- **Material:** 6061-T6 aluminium, bead-blasted and anodised (silver or graphite), or walnut. The printed wall plate stays.
- **Front:** metal and wood pass no light, so the windows go through the skin, with one flush frosted or smoked
  acrylic lens (30 × 28 × 1 mm, r 4) over the display and LED. A laser-cut lens costs cents.
- **Retention:** aluminium cannot flex like a snap. Four 6 × 2 mm N52 disc magnets sit in posts milled from the solid. They
  meet four more magnets in pockets in the plate face at (±40, ±43), clear of the board. Glue them in with the poles checked.
- **Machining:** 3-axis, from the back plus a front finishing pass for the roundover (or a ball-end 3D pass). The internal
  posts and shroud need a 3 mm end mill. Inner corners are r ≥ 1.5 mm. **Not quoted yet:** get a JLCCNC quote before ordering.
