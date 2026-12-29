# Virtual fit test: plate + board + body (Rev D)

Models: [`enclosure/plate.scad`](../enclosure/plate.scad), [`enclosure/case.scad`](../enclosure/case.scad), and
[`enclosure/pcb.scad`](../enclosure/pcb.scad), which `hardware/tools/scad_board.py` generates from the real layout: outline with the
NTC tongue, the 4 mounting holes, a box per part at its body height, and the LED, button, sensor and display positions.

```bash
python3 hardware/tools/scad_board.py hardware/thermostat.kicad_pcb enclosure/pcb.scad
for p in clash_body clash_plate clash_shell; do openscad -D "part=\"$p\"" -o /tmp/$p.stl enclosure/case.scad; done
```

Each check must render **empty** ("Current top level object is empty"). Last run: 2026-12-28, Rev D layout, pebble body.

| Check | Result |
|---|---|
| `clash_body`: body ∩ board | empty. The tallest part is the J1 push-in terminal, 13.7 mm with its levers (top z = 25.3); the skin's inner face is at z = 26.3 |
| `clash_plate`: plate ∩ board | empty. The bosses end at z = 10, where the board's underside starts; the tie post sits below the board edge |
| `clash_shell`: body ∩ plate (snap ribs excluded) | empty, 1 mm clearance all round. The ribs engage the body's grooves by 0.4 mm |
| Board holes vs plate bosses | `plate()` takes `pcb_layout_holes`, so they cannot drift apart |

| Exploded (plate, board, body) | Plate | Body |
|---|---|---|
| ![](img/fit_iso.png) | ![](img/fit_top.png) | ![](img/case_closed.png) |

## Fit audit (Dec 2026)

Checked in OpenSCAD for both finishes; `part=` checks must render empty, asserts run on every build.

| Check | Print | CNC |
|---|---|---|
| Body vs plate, board, shell (`clash_*`) | clear | clear |
| Rib insertion path (`clash_rib_path`) | 1.1 mm snap, taken by a 50 mm flex tab (~0.8 % strain) | clear (rib channels; magnets retain) |
| Lens pocket vs reset pinhole | n/a | 1 mm+ clear (lens now 30 x 25, centred y = -1) |
| Magnet posts vs board edge | n/a | > 1 mm |
| Magnet face gap | n/a | 0.3 mm |

Fixed by this audit: the CNC body could not be fitted (rigid collar met the plate ribs), the printed collar
was too stiff to snap, and the lens pocket cut into the reset pinhole.
