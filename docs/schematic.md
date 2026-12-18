# Schematic (v0) — decisions

Source: `hardware/thermostat.kicad_sch` (KiCad 10, authored with the kicad MCP in write mode).
Project symbols (QX173-CuH-S, AHT20-F) live in `hardware/thermostat.kicad_sym`.
ERC: `kicad-cli sch erc --severity-all` → 0 violations. Netlist checked by hand (below).

The sheet uses named-label connections (the MCP's collision-safe mode), not drawn wires; it is
electrically checked, not yet pretty. Tidying it into wired blocks is cosmetic and can follow.

## Blocks

| Block | Parts | Notes |
|---|---|---|
| Plate pins P1–P8 | 8 single pins (C5242194, 0.64 mm square): P1 Rh, P2 Rc, P3 Y1, P4 G, P5 W1, P6 O, P7 B, P8 C | Placed at 5.08 mm pitch with the W2 slot left empty (layout). O and B no-connect |
| 24 VAC in | R16 4.7 Ω 2512 2 W (C305271, replaces the PTC, #82) in the Rc feed → D1 SMBJ48CA across → D2 MB10S → C1 100 µF 50 V SMD (C2980173) | Series R limits inrush and supply fault current for our supply only; the relays take Rc before it. Thick-film, not a fusible part; the pulse curve was not checked against a datasheet |
| Buck U2 TPS54360B | R1 200k RT (~500 kHz), C3 100n BOOT, D5 SS210 (C14996, basic, SMA), L1 33 µH, R2 47k / R3 15k FB (0.8 V × 4.13 = 3.31 V), R4 3k + C4 100n + C5 220p comp (#78, simulated in #80), C6/C7 22 µF out, C2 + C12 2.2 µF 100 V in parallel | EN left open (internal pull-up → always on). |
| USB-C J2 | CC1/CC2 5.1k to GND, D+/D− straight to the ESP32 (TPUSBLC6 removed, #82; no on-board USB ESD) | SBU no-connect |
| OR-ing | D3 1N5819WS VBUS → VIN_BUCK; the rectified rail joins VIN_BUCK directly (D4 removed, #63) | The MB10S blocks USB from the AC side, D3 blocks the ~34 V rail from VBUS. On USB only, C1 charges to ~4.6 V through D3 (100 µF on VBUS exceeds USB's inrush guidance; harmless on a bench). U2 EN is left floating (internal pull-up = enabled): keep that trace short and away from SW |
| MCU U1 ESP32-C6-MINI-1-N4 | IO13 = D+, IO12 = D−; EN: R7 10k + C10 1 µF + SW1; IO9 BOOT: R8 10k + SW2; IO8 strap: R15 10k pull-up; IO21 → R9 1k → red LED | C8 10 µF + C9 100 nF |
| Sensor U4 AHT20-F | SDA IO22, SCL IO23, R10/R11 4.7k pull-ups, C11 100 nF | |
| HVAC switches | K1 Rh→W1 (IO18), K2 Rc→Y1 (IO19), K3 Rc→G (IO20); LED side via 220 Ω (~9 mA); D7–D9 SMBJ48CA across each output | Rh and Rc are separate nets |

## Decision: USB 5 V goes into the buck input (no LDO)
USB 5 V is diode-OR'ed with the rectified 24 VAC into the TPS54360B's VIN. Why: one regulator, no
extra part or back-feed path on 3V3, and USB is for bench flashing only. Cost: VIN on USB is
~4.65 V after the Schottky, just above the TPS54360B UVLO (~4.3 V typ); the buck runs near 100 %
duty and 3V3 sags a little. Fine for flashing and bench work; if it proves flaky, swap D3 for a
lower-Vf part or add an LDO from VBUS.

**Safety:** the bridge minus is board GND, so the board ground is not isolated from the 24 VAC
when on the wall. Do not plug USB into a mains-earthed computer while the board is on the plate.

## Pin assignments
GPIOs avoid the strapping pins (8, 9, 15) and the JTAG pins (4–7), so the relays can't glitch
during boot. IO18/19/20 are low at reset.

## Pinout sources
Manufacturer PDFs were not reachable through LCSC, so pin numbers come from the LCSC/EasyEDA
symbols for the exact LCSC part, checked against the KiCad library symbols:
- QX173-CuH-S (C49023636): 1 anode, 2 cathode, 3/4 drain (output).
- MB10S (C2488): 1 +, 2 −, 3/4 AC (matches KiCad MB8S symbol, used with value MB10S).
- AHT20-F (C3012622): **6-pin**: 1 NC, 2 VDD, 3 SCL, 4 SDA, 5 GND, 6 NC (not the 4-pin AHT20).
- USB-C C2765186: standard 16P USB 2.0 names.
- TPS54360B and ESP32-C6-MINI-1: KiCad library symbols (TI / Espressif pin numbers).

## Open
- AHT20-F and CYH74 footprints (assign at layout).
- Verify compensation and RT against TI's calculator.
