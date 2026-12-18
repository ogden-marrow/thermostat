# Virtual fit test: plate + case + board (#62) and fit jig (#35)

Models: [`enclosure/plate.scad`](../enclosure/plate.scad) (from [mechanical.md](mechanical.md)) and
[`enclosure/case.scad`](../enclosure/case.scad). Frame: z = 0 is the wall; the case back sits on the plate face (z = 10).

```bash
openscad -D 'part="fit"' -o /tmp/fit.stl enclosure/case.scad       # plate + case base + real PCB
openscad -D 'part="fit_jig"' -o /tmp/fit_jig.stl enclosure/case.scad  # plate + jig
```

| Plate + case (`fit`) | Plate + jig (`fit_jig`) |
|---|---|
| ![](img/fit_iso.png) | ![](img/fit_jig_iso.png) |
| ![](img/fit_top.png) | ![](img/fit_jig_top.png) |

**Board (re-run 2026-12-18, #71):** the model now uses the real layout. `hardware/tools/scad_board.py` writes `enclosure/pcb.scad`
(board outline with the sensor-tongue slot, the 4 screw holes, and a box per part at its body height); `case.scad` asserts the
layout's holes equal `pcb_holes` and takes the LED, button and sensor positions from it. Clash checks (each must render empty):

```bash
python3 hardware/tools/scad_board.py hardware/thermostat.kicad_pcb enclosure/pcb.scad
for p in clash_lid clash_base clash_plate; do openscad -D "part=\"$p\"" -o /tmp/$p.stl enclosure/case.scad; done
```

| Check | Result |
|---|---|
| Layout holes vs case bosses | identical: (−30,−33), (30,−33), (−30,28), (14,28) |
| Board ∩ plate | empty |
| Board ∩ base | contact only: boss tops touch the board underside at z = 15 (zero volume) |
| Board ∩ lid | **C1 clashes by 0.1 mm** (8 × 11.5 mm can reaches z = 28.1, lid ceiling 28.0). Everything else has ≥ 6.9 mm (L1, 4.5 mm, is next tallest) |
| LED D6 / light pipe | both at (0, 30): `case.scad` now places the pipe from the layout |
| SW2 / pinhole | both at (0, −30) |
| AHT20 / vents | sensor at (43, −31); the bottom vents in base and lid moved from x = 30 to the sensor's x (they missed it) |
| Hook receivers | TL and TR receivers sit under the board's corners in plan; hooks top out 7.2 mm below the board, so no clash |

C1 fix options: a lower can (8 × 10 or 10 × 10 mm), a 1 mm bump in the lid over C1, or bend C1 over at assembly. Follow-up.

**Assumptions not in the scan** (the jig is what verifies them): terminal block is 10 mm deep in y, sockets are 1.6 mm × 6 mm deep,
BL/BR hook height = 16.5 mm, the plug housing standing the PCB off the block is 2 mm.

## Findings

1. **depth = 22 was not enough, and the old geometry could not work.** Blocks stand 13 mm above the plate face. The old back had a
   4 mm slot (block is ~10 mm deep) and the PCB underside sat 6.5 mm above the back, i.e. 6.5 mm *inside* the blocks. The PCB underside
   has to be ≥ 15 mm above the back (13 mm block + 2 mm plug housing). Fixed: back now has two block pockets, `standoff` is derived
   (12.5 mm), `depth` 22 → **30** (base 15 + lid 15; ~6 mm component height under the lid, ~1.6 mm margin of the lid rim).
   The original 35 mm case was not necessary, but 22 is not possible with a vertical header.
2. **3 of 4 PCB screw bosses sat inside the hook receivers** (holes at ±48, ±33 vs hooks at (−47.2, 33.2), (−43.7, −32.7), (43.4, −33.4)).
   Holes moved to (−30, −33), (30, −33), (−30, 28), (14, 28). **The PCB layout must use these mounting holes.**
3. **Hook receiver clearance was 0.5 mm per side**, less than the scan error (±2 % of x = 47 is ±0.9 mm). Receivers now 13 × 10 (1 mm/side).
4. **Hooks have no retention.** The receivers are plain through-holes: the hooks poke 6.5 mm (TR 7.8 mm) into the case and nothing catches
   them, so the case is located but not latched. The hook undercut shape is not in the scan; needs a catch design after the jig shows
   how the real hooks look (follow-up issue).
5. The old jig had 1.2 mm holes, not pins, so it tested nothing about insertion. Now it has real pins (below).

## Clearance table (fixed design, `depth = 30`)

| Check | Result |
|---|---|
| Plate ∩ case, plate ∩ lid, plate ∩ PCB, plate ∩ jig (OpenSCAD intersection) | **no volume overlap**; only the case back / plate face contact at z = 10 |
| Case outline vs plate outline | 120 × 92 vs 116.8 × 81.5: 1.6 mm per side in x, 5.25 mm per side in y |
| Hook footprint vs receiver | 11 × 8 vs 13 × 10: 1.0 mm per side |
| Hook top above case back | 6.5 mm (TR 7.8); PCB underside is at 15, so 7.2 mm free |
| Terminal block vs pocket | 0.8 mm per side; pockets 28.0 × 11.6 and 17.2 × 11.6 mm |
| Block top vs PCB underside | 13 mm block, 2 mm plug housing gap |
| Pin insertion (jig pins and header) | 6 mm into the sockets (assumed depth 6): pins 1.0 mm in 1.6 mm sockets, 0.3 mm per side |
| Pin x vs scan block centre | 5-pos pins centre −15.16 vs −15.7 (Δ0.54); 3-pos pins centre 10.24 vs 10.4 (Δ0.16): within the 0.8 pocket clearance |
| Pin y vs block | −16.5 is inside block y −18.7…−8.7 (centre −13.7 / −14.5), 2.2 mm from the near edge |
| Base inner height vs PCB | boss tops at 15.0 = base rim; PCB sits on the rim line |
| LED (0, 30) / pinhole (0, −30) in lid | aligned with D6 and SW2 (see board re-run above) |

## Jig (`part = "jig"`, `enclosure/out/jig.stl`)

Latch frame (back plate with the hook receivers and block pockets, 2 mm rim) plus a carrier bar at the PCB header position with 8 dummy
pins (W2, index 5, empty like the plate). Print **upside down** (rim and bar on the bed, pins pointing up): no supports. It is exactly the
interface the board needs, so if it seats on the real plate and pins enter the sockets, the PCB can be ordered. Tune `pin_d`
(1.0 mm) if the pins are tight; check `hook_w`/`hook_h` against the real hooks.
