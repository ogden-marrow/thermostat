# Virtual fit test: plate + board + body (Rev D)

Models: [`enclosure/plate.scad`](../enclosure/plate.scad), [`enclosure/case.scad`](../enclosure/case.scad), and
[`enclosure/pcb.scad`](../enclosure/pcb.scad), which `hardware/tools/scad_board.py` generates from the real layout: outline with the
NTC tongue, the 4 mounting holes, a box per part at its body height, and the LED, button, sensor and display positions.

```bash
python3 hardware/tools/scad_board.py hardware/thermostat.kicad_pcb enclosure/pcb.scad
for p in clash_body clash_plate clash_shell; do openscad -D "part=\"$p\"" -o /tmp/$p.stl enclosure/case.scad; done
```

Each check must render **empty** ("Current top level object is empty"). Last run: 2026-12-19, Rev D layout, pebble body.

| Check | Result |
|---|---|
| `clash_body`: body ∩ board | empty. The tallest part is the J1 push-in terminal, taken as 12 mm (top z = 23.6); the skin's inner face is at z = 24.6 |
| `clash_plate`: plate ∩ board | empty. The bosses end at z = 10, where the board's underside starts; the tie post sits below the board edge |
| `clash_shell`: body ∩ plate (snap ribs excluded) | empty, 1 mm clearance all round. The ribs engage the body's grooves by 0.4 mm |
| Board holes vs plate bosses | `plate()` takes `pcb_layout_holes`, so they cannot drift apart |

| Exploded (plate, board, body) | Plate | Body |
|---|---|---|
| ![](img/fit_iso.png) | ![](img/fit_top.png) | ![](img/case_closed.png) |
