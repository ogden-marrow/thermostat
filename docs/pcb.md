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

**Composition:** one vertical axis at x = −5, the centre of the plate-pin row, carries the module, the middle switch column, the status
LED and RESET. The switch columns stand at −15, −5 and +5 on a 10 mm grid, each a resistor / PhotoMOS / TVS stack over its pins. The power
block sits right of them **in the same rows**: buck small parts on a 2 mm pitch in the resistor row, the buck in the PhotoMOS row, the
24 VAC input (TVS, bridge, bulk cap) in the TVS row, and R16 just under the pin row. The NTC tongue is on the left edge, level with the
module, so its trace is one straight run; the USB header sits on the right edge, level with the module.

| Constraint | Where |
|---|---|
| Mounting holes (M2, 2.2 mm) | (−30, −33), (30, −33), (−30, 28), (14, 28), as in `case.scad` |
| Plate pins P1–P8 | y = −16.5, 5.08 mm pitch centred on x = −5.0: Rh Rc Y1 G W1 · (W2 empty) · O B C ([mechanical.md](mechanical.md), `plate.scad`) |
| 24 VAC creepage | Rh, Rc, Y1, G, W1, C, the filtered C/Rc, and O/B (they may be live on heat-pump wiring) are net class `VAC`: custom rule `hardware/thermostat.kicad_dru` keeps them ≥ 2 mm from every low-voltage net and the GND pour; VAC-to-VAC ≥ 0.6 mm (IPC-2221 B2, 34 V peak) |
| ESP32-C6 antenna | Module at (−5, 26), antenna at the top edge; the footprint's keep-out (no tracks, vias or pour) covers the antenna area |
| NTC RT1 | (−46.3, 18), on a 9 × 10 mm tongue at the left edge, freed by 1.2 mm slots above, below and on its right, joined by a 3 mm bridge toward the module; no pour or vias on it. ~71 mm from the buck (U2) and ~42 mm from the module |
| Status LED D6 | (−5, −24), under the lid light pipe; below the pin row so the module's control lines run straight down the axis |
| RESET SW1 | (−5, −30), under the lid pinhole (the BOOT button is gone, #106) |
| USB header J2 | Right edge at (46.5, 25), level with the module: 1 × 4, 2.54 mm (VBUS, D−, D+, GND); bench flashing only |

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

### Rev B engineering pass (2026-12-18)
- **Module:** U1 is the ESP32-C6-WROOM-1 (18 × 25.5 mm, castellated), on the axis with its antenna flush with the top edge.
  The support column moved to x = −18.
- **Fiducials:** FID1–3 at three corners, asymmetric so the board can't be loaded rotated. Order with tooling holes "Added by
  Customer" and no rails.
- **Test points** (TP1–5, 1.5 mm pads, labelled on silk):
  - bottom edge: 3V3, GND, VIN (buck input), EN
  - by the divider: NTC
- **Ground:**
  - GND pour on both layers.
  - Stitching vias on a 5 mm grid wherever both pours are solid and no part sits (~125 vias).
- **Silk:**
  - Every part keeps its outline and pin-1 mark.
  - Block labels: SWITCHES, 24VAC IN, BUCK 3V3, MCU, NTC, USB, TEST.
- **Finish:** green mask, white silk, ENIG.
