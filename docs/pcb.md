# PCB layout (Rev D)

| Top | Bottom |
|---|---|
| ![](img/revb_top.png) | ![](img/revb_bottom.png) |

`hardware/thermostat.kicad_pcb`: 100 × 74 mm (inside JLC's ≤ 100 × 100 mm prototype price), 2 layers, 1.6 mm, 3 mm rounded corners.
All SMD parts are on top (JLC places them on Economic assembly); the through-hole parts the owner solders are J1, DS1, C1, R16, J2 and RT1
(see [assembly.md](assembly.md)). DRC (all severities, with schematic parity) reports 0 violations; CI runs it on every push.

**Finish:** green solder mask, white silkscreen, ENIG (owner decision 2026-12-18; HASL is cheaper, see [cost.md](cost.md)). Top silk carries
the terminal names (Rc R C W Y G, one big letter behind each lever), block labels and the part outlines; the back carries the wordmark. One typeface
(KiCad's stroke font) everywhere.

Frame below is the case frame (mm, x right, y up, looking at the wall, origin = plate centre), same as `enclosure/case.scad`.

**Composition (Rev D):** the push-in terminal J1 sits at the bottom-left edge with its wire openings facing it, under a silk colour
legend. The switch columns stand to its right at x = −4, 3, 10: TVS at y −29, PhotoMOS at −20, GPIO resistor at −13. The display sits on the vertical axis at (0, 2), with its segment
resistors in a column at x = 13. The status LED and RESET sit under the front light pipe and pinhole. The 24 VAC + buck block is on
the right, the module on the top axis with its antenna at the top edge, and the NTC tongue on the left edge, 30 mm from the display.

| Constraint | Where |
|---|---|
| Mounting holes (M2, 2.2 mm) | (±44, ±33), one rectangle 6 mm in from the corners: the plate's bosses are generated from these |
| Terminal J1 | Pin 1 at (−37.75, −24), one row at 5.08 mm pitch, wire face at y = −36.4: Rc R C W Y G. JP1 (R–Rc) at (−23.75, −15.5) |
| 24 VAC creepage | Rh, Rc, Y1, G, W1, C and the filtered C/Rc are net class `VAC`: custom rule `hardware/thermostat.kicad_dru` keeps them ≥ 2 mm from every low-voltage net and the GND pour; VAC-to-VAC ≥ 0.6 mm (IPC-2221 B2, 34 V peak) |
| ESP32-C6 antenna | Module at (−5, 24.25), antenna at the top edge; the footprint's keep-out (no tracks, vias or pour) covers the antenna area |
| NTC RT1 | (−46.3, 18), on a 9 × 10 mm tongue at the left edge, freed by 1.2 mm slots, joined by a 3 mm bridge; no pour or vias on it |
| Display DS1 | (0, 2), 22.5 × 14 mm; ~30 mm from the NTC |
| Status LED D6 / RESET SW1 | (6, −9) / (17.5, −17), under the body's light pipe and pinhole |
| USB header J2 | Right edge at (46.5, 20): 1 × 4, 2.54 mm (VBUS, D−, D+, GND); bench flashing only, with the body off |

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
board bottom-left). CI regenerates them and uploads them as the `fab` artifact. JLC's footprint zero orientation
differs from KiCad's for U2 and K1–K3 (90°), and JLC centres U1 on its pads (3 mm lower); `FIX` in `fab.sh` corrects these. All parts were
checked in JLC's 3D preview on 2026-12-21. **Check again there if a package changes.** Silkscreen text is Comic Sans, stored as shapes so it does not depend on installed fonts.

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
