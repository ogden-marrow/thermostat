# Assembly: the owner's through-hole hand-solder list (Rev B, #106)

JLC places every SMD part (Economic PCBA, top side). The parts below are **DNP** in the schematic, so they are not in JLC's BOM or CPL;
order them from LCSC (add them to the same JLC/LCSC order to ship together) and solder them yourself.

| Ref | Part | LCSC | Qty | Side | Polarity / orientation |
|---|---|---|---|---|---|
| P1–P8 | Plate pins, 0.64 mm square (X6511WV-01H-C60D30) | C5242194 | 8 | Pins out of the **back** | Square pad = Rh; slot 6 (W2) stays empty |
| C1 | 100 µF 50 V polymer, 8 × 8 mm radial | C42371894 | 1 | Top | **Polarised**: long lead / + into the square pad marked `+` |
| R16 | 4.7 Ω 2 W fusible resistor, axial | C601858 | 1 | Top | None. Stand it ~1 mm off the board (it runs warm) |
| RT1 | 10k NTC B3950 bead (MF52A) | C13879 | 1 | Top, on the bottom-left tongue | None. Leave ~5 mm of lead so the bead stands in the air, not on the board |
| J2 | 1 × 4 header, 2.54 mm | C2691448 | 1 | Top (or skip it) | Pin 1 (square) = VBUS, then D−, D+, GND |

Tools: fine-tip iron (~330 °C, leaded or 350 °C lead-free), flush cutters, flux. About 15 minutes per board.

## Steps
1. **Inspect** the JLC board: no solder bridges on U1 (module) or U2 (buck), and K1–K3 the right way round (dot = pin 1).
2. **Plate pins first**, from the back. Seat all 8 in a scrap plate or a strip of 2.54 mm-pitch perfboard drilled at 5.08 mm, so they stand
   straight and parallel, then solder them on the top. Check against the real plate (or the fit jig) before going on: they must slide in
   with no force (#65).
3. **R16**: bend the leads to 15.24 mm, stand it ~1 mm proud, solder, and trim.
4. **C1**: check polarity (+ to the square pad), solder, and trim.
5. **RT1**: thread the leads so the bead sits ~5 mm above the tongue, solder, and trim. Don't press it onto the board: the tongue and the air
   gap are what keep it at room temperature rather than board temperature.
6. **J2** (optional): solder the header, or a cut USB cable (red VBUS, white D−, green D+, black GND).
7. **Smoke test on the bench, USB only**: plug USB into J2 with nothing on the plate pins. The red LED should blink and the C6 should
   enumerate as a USB serial/JTAG device. Flash the firmware (`crates/thermo-fw`, e.g. `espflash flash --monitor` on the built image). There is no BOOT button: the C6 flashes over native
   USB; to force download mode, short IO9 (R8's lower pad) to GND while pressing RESET.
8. **24 VAC test**: unplug USB first (board ground is not isolated from 24 VAC: see [schematic.md](schematic.md)). Fit the board on the plate,
   power the HVAC transformer, and check 3.3 V at C8.

**Never connect USB from a mains-earthed computer while the board is on the plate.**
