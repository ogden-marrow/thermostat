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
