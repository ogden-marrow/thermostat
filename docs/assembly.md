# Assembly: the owner's through-hole hand-solder list (Rev D)

JLC places every SMD part (Economic PCBA, top side). The parts below are **DNP** in the schematic, so they are not in JLC's BOM or CPL;
order them from LCSC (add them to the same JLC/LCSC order to ship together) and solder them yourself.

| Ref | Part | LCSC | Qty | Side | Polarity / orientation |
|---|---|---|---|---|---|
| J1 | MX250A-3.50-6P push-in terminal | C55238956 | 1 | Top, bottom-left edge | Wire openings (45°) face the board edge; pin 1 = W (square pad) |
| DS1 | FJ3361AH 3-digit 7-segment | C10702 | 1 | Top, centre | Decimal points toward the bottom edge; pin 1 = square pad (bottom left). Seat it flat |
| C1 | 100 µF 50 V polymer, 8 × 8 mm radial | C42371894 | 1 | Top | **Polarised**: long lead / + into the square pad marked `+` |
| R16 | 4.7 Ω 2 W fusible resistor, axial | C601858 | 1 | Top | None. Stand it ~1 mm off the board (it runs warm) |
| RT1 | 10k NTC B3950 bead (MF52A) | C13879 | 1 | Top, on the bottom-left tongue | None. Leave ~5 mm of lead so the bead stands in the air, not on the board |
| J2 | 1 × 4 header, 2.54 mm | C2691448 | 1 | Top (or skip it) | Pin 1 (square) = VBUS, then D−, D+, GND |

Tools: fine-tip iron (~330 °C, leaded or 350 °C lead-free), flush cutters, flux. About 15 minutes per board.

## Steps
1. **Inspect** the JLC board: no solder bridges on U1 (module) or U2 (buck), and K1–K3 the right way round (dot = pin 1).
2. **DS1 first** (lowest part): press it flat, solder two opposite corner pins, check it sits square, then the rest. **JP1** (Rh–Rc) comes
   bridged; cut its trace only for a two-transformer system (separate heating and cooling transformers).
   **J1**: wire openings toward the board edge; hold it flat while soldering. Field wiring: [wiring.md](wiring.md).
3. **R16**: bend the leads to 15.24 mm, stand it ~1 mm proud, solder, and trim.
4. **C1**: check polarity (+ to the square pad), solder, and trim.
5. **RT1**: thread the leads so the bead sits ~5 mm above the tongue, solder, and trim. Don't press it onto the board: the tongue and the air
   gap are what keep it at room temperature rather than board temperature.
6. **J2** (optional): solder the header, or a cut USB cable (red VBUS, white D−, green D+, black GND).
7. **Smoke test on the bench, USB only**: plug USB into J2 with nothing on the terminals. The red LED should blink, the display should show `---` then the temperature, and the C6 should
   enumerate as a USB serial/JTAG device. Flash the firmware (`crates/thermo-fw`, e.g. `espflash flash --monitor` on the built image). There is no BOOT button: the C6 flashes over native
   USB; to force download mode, short IO9 (R8's lower pad) to GND while pressing RESET.
8. **24 VAC test**: unplug USB first (board ground is not isolated from 24 VAC: see [schematic.md](schematic.md)). Screw the wall plate up ([mechanical.md](mechanical.md)), wire
   the terminals, screw the board to the plate, power the HVAC transformer, and check 3.3 V at C8.

**Never connect USB from a mains-earthed computer while the board is on the plate.**
