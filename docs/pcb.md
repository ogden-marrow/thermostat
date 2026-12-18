# PCB layout (Rev B)

| Top | Bottom |
|---|---|
| ![](img/pcb_top.png) | ![](img/pcb_bottom.png) `hardware/thermostat.kicad_pcb`: 100 × 74 mm (inside JLC's ≤ 100 × 100 mm prototype price), 2 layers, 1.6 mm, 3 mm rounded corners.
All SMD parts are on top (JLC places them on Economic assembly); the through-hole parts the owner solders are P1–P8, C1, R16, J2 and RT1
(see [assembly.md](assembly.md)). DRC (all severities, with schematic parity) reports 0 violations; CI runs it on every push.

**Finish (#106):** matte black solder mask, white silkscreen, ENIG (HASL is cheaper; see [cost.md](cost.md)). The top carries no text and no
SMD outlines, only the outlines of the through-hole parts the owner solders against. The back carries the terminal names under the pins and
the wordmark, over a field kept free of tracks and vias. One typeface (KiCad's stroke font) everywhere.

Frame below is the case frame (mm, x right, y up, looking at the wall, origin = plate centre), same as `enclosure/case.scad`.

**Composition:** one vertical axis at x = −5, the centre of the plate-pin row. The module, status LED, middle switch column and RESET
sit on it; the switch columns stand at −15, −5 and +5 on a 10 mm grid, each a resistor / PhotoMOS / TVS stack over its pins. The 24 VAC
input and the buck form one block in rows (bottom right); the NTC sits alone on a tongue at the bottom-left edge.

| Constraint | Where |
|---|---|
| Mounting holes (M2, 2.2 mm) | (−30, −33), (30, −33), (−30, 28), (14, 28), as in `case.scad` |
| Plate pins P1–P8 | y = −16.5, 5.08 mm pitch centred on x = −5.0: Rh Rc Y1 G W1 · (W2 empty) · O B C ([mechanical.md](mechanical.md), `plate.scad`) |
| 24 VAC creepage | Rh, Rc, Y1, G, W1, C, the filtered C/Rc, and O/B (they may be live on heat-pump wiring) are net class `VAC`: custom rule `hardware/thermostat.kicad_dru` keeps them ≥ 2 mm from every low-voltage net and the GND pour; VAC-to-VAC ≥ 0.6 mm (IPC-2221 B2, 34 V peak) |
| ESP32-C6 antenna | Module at (−5, 26), antenna at the top edge; the footprint's keep-out (no tracks, vias or pour) covers the antenna area |
| NTC RT1 | (−40.8, −33), on a 9 × 8 mm tongue at the bottom edge, freed by 1.2 mm slots on three sides with a 3 mm bridge; no pour or vias on it. Above the case's intake vents, ~71 mm from the buck (U2) and ~69 mm from the module |
| Status LED D6 | (−5, 12), under the lid light pipe |
| RESET SW1 | (−5, −30), under the lid pinhole (the BOOT button is gone, #106) |
| USB header J2 | Top edge, right of the module: 1 × 4, 2.54 mm (VBUS, D−, D+, GND); bench flashing only |

|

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

`route.py` is a small two-layer A* router (0.05 mm grid) that keeps the clearances above by construction. Each route is then
pulled taut into as few 45° and orthogonal segments as the clearances allow (`smooth`), so there are no grid staircases.
Placement lives in `PLACE` in `place.py`.

## Fab outputs (JLCPCB)

`hardware/tools/fab.sh` writes `hardware/fab/`: `gerbers/` (Gerbers + Excellon drill), `thermostat-gerbers.zip` (upload this),
`bom.csv` (Comment, Designator, Footprint, LCSC Part #) and `cpl.csv` (Designator, Mid X, Mid Y, Layer, Rotation; origin =
board bottom-left). CI regenerates them and uploads them as the `fab` artifact. **Check part rotations in JLC's placement preview
before paying**: JLC's footprint zero orientation differs from KiCad's for some packages (SOP-4, SOIC-4, PowerPAD).

## C1 height

C1 is C42371894, a 100 µF 50 V 8 × 8 mm through-hole polymer can (Rev A's SMD can was an extended part). At 8 mm it is no taller than
Rev A's C2980173 (8.0 mm with tolerance), so the lid clearance from the fit test still holds.
The bulk rail peaks at most 48 V in `sim/spice/supply.cir` (SMBJ48CA standoff check), under the 50 V rating.
