# PCB layout (v1)

| Top | Bottom |
|---|---|
| ![](img/pcb_top.png) | ![](img/pcb_bottom.png) |

`hardware/thermostat.kicad_pcb`: 100 × 74 mm (inside JLC's ≤ 100 × 100 mm prototype price), 2 layers, 1.6 mm, all SMD on top except the plate pins P1–P8.
DRC (all severities, with schematic parity) reports 0 violations; CI runs it on every push.

Frame below is the case frame (mm, x right, y up, looking at the wall, origin = plate centre), same as `enclosure/case.scad`.

| Constraint | Where |
|---|---|
| Mounting holes (M2, 2.2 mm) | (−30, −33), (30, −33), (−30, 28), (14, 28), as in `case.scad` |
| Plate pins P1–P8 | y = −16.5, 5.08 mm pitch centred on x = −5.0: Rh Rc Y1 G W1 · (W2 empty) · O B C ([mechanical.md](mechanical.md), `plate.scad`) |
| 24 VAC creepage | Rh, Rc, Y1, G, W1, C, the filtered C/Rc, and O/B (they may be live on heat-pump wiring) are net class `VAC`: custom rule `hardware/thermostat.kicad_dru` keeps them ≥ 2 mm from every low-voltage net and the GND pour; VAC-to-VAC ≥ 0.6 mm (IPC-2221 B2, 34 V peak) |
| ESP32-C6 antenna | Module on the top edge, antenna up; the footprint's keep-out (no tracks, vias or pour) covers the antenna area |
| AHT20 | Bottom-right corner, by the case sensor vents (x = 30), on a tongue freed by an L-shaped 1.5 mm slot; no copper pour on the tongue or its bridge. ~48 mm from the buck (U2/L1) and ~30 mm from the module |
| Status LED D6 | (0, 30), under the lid light pipe |
| Commission button SW2 (BOOT/IO9) | (0, −30), under the lid pinhole |
| USB-C J2 | Right edge, bench flashing only |

Tracks: 0.2 mm signals, 0.5 mm for VAC, VIN_BUCK, BUCK_SW, +3V3 and GND; vias 0.6/0.3 mm; clearance 0.15 mm (all
within JLCPCB's standard 2-layer process). GND is poured on both layers.

## Regenerating

The board is generated from the schematic, so a schematic change means re-running both scripts (KiCad 10 Python):

```bash
kicad-cli sch export netlist --format kicadsexpr -o /tmp/thermostat.net hardware/thermostat.kicad_sch
python3 hardware/tools/place.py /tmp/thermostat.net hardware/thermostat.kicad_pcb    # outline, placement, net classes
cc -O2 -shared -fPIC -o hardware/tools/astar.so hardware/tools/astar.c
python3 hardware/tools/route.py hardware/thermostat.kicad_pcb                       # grid router + GND pour
kicad-cli pcb drc --schematic-parity --severity-all --exit-code-violations hardware/thermostat.kicad_pcb
```

`route.py` is a small two-layer A* router (0.05 mm grid) that keeps the clearances above by construction; the USB-C
data pins have a hand fan-out in `USB_FANOUT`. Placement lives in `PLACE` in `place.py`.

## Fab outputs (JLCPCB)

`hardware/tools/fab.sh` writes `hardware/fab/`: `gerbers/` (Gerbers + Excellon drill), `thermostat-gerbers.zip` (upload this),
`bom.csv` (Comment, Designator, Footprint, LCSC Part #) and `cpl.csv` (Designator, Mid X, Mid Y, Layer, Rotation; origin =
board bottom-left). CI regenerates them and uploads them as the `fab` artifact. **Check part rotations in JLC's placement preview
before paying**: JLC's footprint zero orientation differs from KiCad's for some packages (SOP-4, SOIC-4, PowerPAD, USB-C).

## C1 height

C1 is C2980173, a 100 µF 50 V 6.3 × 7.7 mm SMD can (8.0 mm with tolerance). It replaced the 8 × 11.5 mm radial C2990945, which hit the lid by 0.1 mm.
The bulk rail peaks at most 48 V in `sim/spice/supply.cir` (SMBJ48CA standoff check), under the 50 V rating.
