# Schematic (Rev B) — decisions

Source: `hardware/thermostat.kicad_sch` (KiCad 10, authored with the kicad MCP in write mode).
Project symbols (QX173-CuH-S) live in `hardware/thermostat.kicad_sym`.
ERC: `kicad-cli sch erc --severity-all` → 0 violations. Netlist checked by hand (below).

The sheet uses named-label connections (the MCP's collision-safe mode), not drawn wires; it is
electrically checked, not yet pretty. Tidying it into wired blocks is cosmetic and can follow.

## Blocks

| Block | Parts | Notes |
|---|---|---|
| Field terminal J1 | **TH, owner-soldered, DNP for JLC.** KF142R-5.08-6P push-in (C475148, UL recognized, 300 V 10 A): 1 Rc, 2 Rh (marked R), 3 C, 4 W1, 5 Y1, 6 G. JP1 solder jumper (bridged as made) joins Rh and Rc | Rev D. Cut JP1 for two-transformer systems. O/B (heat pump) not supported |
| Display DS1 | FJ3361AH (C10702, TH, DNP), 3-digit common cathode. Segments a..g, dp from IO0 IO1 IO3 IO4 IO5 IO6 IO7 IO10 through R17–R24 1 k; digit cathodes on IO11 IO22 IO23 | Rev D, direct multiplex (no driver IC; see [design-review-revd.md](design-review-revd.md)). IO4–7 are JTAG pins: a boot glitch only flickers the display |
| 24 VAC in | R16 4.7 Ω 2 W **fusible** axial (C601858, TH, DNP) in the Rc feed → D1 SMBJ48CA across → D2 MB10S → C1 100 µF 50 V radial polymer 8×8 (C42371894, TH, DNP; 8 mm tall to clear the lid) | Series R limits inrush and supply fault current for our supply only; the relays take Rc before it. Rev B makes it a flameproof fusible part |
| Buck U2 TPS54360B | R1 200k RT (~500 kHz), C3 100n BOOT, D5 SS210 (C14996, basic, SMA), L1 33 µH, R2 47k / R3 15k FB (0.8 V × 4.13 = 3.31 V), R4 3k + C4 100n + C5 220p comp (#78, simulated in #80), C6/C7 22 µF out, C2 4.7 µF 50 V X7R 1206 (C29823, basic) at VIN. Rated like C1: D1 clamps the AC input, R16 + C1 absorb the surge | EN left open (internal pull-up → always on). |
| USB J2 | 1×4 2.54 mm header (C2691448, TH, DNP): 1 VBUS, 2 D−, 3 D+, 4 GND, straight to the ESP32 | No USB-C receptacle in Rev B (extended part). Solder a cut USB cable or a header + Dupont lead; no CC resistors needed. No on-board USB ESD |
| OR-ing | D3 1N5819WS VBUS → VIN_BUCK; the rectified rail joins VIN_BUCK directly (D4 removed, #63) | The MB10S blocks USB from the AC side, D3 blocks the ~34 V rail from VBUS. On USB only, C1 charges to ~4.6 V through D3 (100 µF on VBUS exceeds USB's inrush guidance; harmless on a bench). U2 EN is left floating (internal pull-up = enabled): keep that trace short and away from SW |
| MCU U1 ESP32-C6-WROOM-1-N8 (C5366877) | IO13 = D+, IO12 = D−; EN: R7 10k + C10 1 µF + SW1 (RESET); IO9 BOOT: R8 10k pull-up, no button (the C6 flashes over native USB; to force download mode, short IO9 to GND at reset); IO8 strap: R15 10k pull-up; IO21 → R9 1k → red LED | C8 10 µF + C9 100 nF |
| Sensor RT1 NTC | 10k B3950 leaded bead (MF52A, C13879, TH, DNP) from NTC_ADC to GND; R10 10k 0402 from 3V3; C11 100 nF across. **NTC_ADC = IO2 (ADC1_CH2)**, matching the firmware (#107) | AHT20 removed (#106). Divider centred at 25 °C (1.65 V). Self-heating ≈ 0.27 mW → ~0.14 °C with the bead's 2 mW/°C; the firmware can trim it. IO22/IO23 drive display digits (Rev D) |
| HVAC switches | K1 Rh→W1 (IO20), K2 Rc→Y1 (IO18), K3 Rc→G (IO19); IO order matches the column order on the board (Rev C); LED side via 220 Ω (~9 mA); R25–R27 10 k pull-downs hold the inputs at ≤ 0.6 V against the C6's ~45 k reset pull-ups, so the switches stay off at boot; D7–D9 SMBJ48CA across each output (kept: an RC snubber alone lets the switch reach 400–1060 V in `sim/spice/switch.cir`, over the 100 V rating) | Rh and Rc are separate nets |

## Decision: USB 5 V goes into the buck input (no LDO)
USB 5 V is diode-OR'ed with the rectified 24 VAC into the TPS54360B's VIN. Why: one regulator, no
extra part or back-feed path on 3V3, and USB is for bench flashing only. Cost: VIN on USB is
~4.65 V after the Schottky, just above the TPS54360B UVLO (~4.3 V typ); the buck runs near 100 %
duty and 3V3 sags a little. Fine for flashing and bench work; if it proves flaky, swap D3 for a
lower-Vf part or add an LDO from VBUS.

**Safety:** the bridge minus is board GND, so the board ground is not isolated from the 24 VAC
when on the wall. Do not plug USB into a mains-earthed computer while the board is on the wall.

## Rev B: JLC part classes (#106)
JLC places SMD parts only (Economic PCBA). **Extended lines: 4**: U1 ESP32-C6-WROOM-1, U2 TPS54360B, K1–K3 QX173 PhotoMOS, L1 33 µH (no basic or preferred power inductor exists). D1/D7–D9 SMBJ48CA is listed as Extended on its JLC page (C19077591); the Rev B quote charged 4 feeder lines, so check the line count in each quote. Everything else is basic.
Through-hole and DNP for JLC, hand-soldered by the owner: J1, DS1, C1, R16, J2, RT1 (no basic SMD NTC exists either). See `docs/assembly.md`.

## Pin assignments
GPIOs avoid the strapping pins (8, 9, 15) and the JTAG pins (4–7), so the relays can't glitch
during boot. IO18/19/20 are low at reset.

## Pinout sources
Manufacturer PDFs were not reachable through LCSC, so pin numbers come from the LCSC/EasyEDA
symbols for the exact LCSC part, checked against the KiCad library symbols:
- QX173-CuH-S (C49023636): 1 anode, 2 cathode, 3/4 drain (output).
- MB10S (C2488): 1 +, 2 −, 3/4 AC (matches KiCad MB8S symbol, used with value MB10S).
- TPS54360B: KiCad library symbol. ESP32-C6-WROOM-1: project symbol + footprint (`hardware/thermostat.kicad_sym`, `thermostat.pretty`), pins per Espressif datasheet v1.4 Table 3-1; EPAD position from Fig. 10-1 (verify against the JLC footprint preview).

## Open
- Verify compensation and RT against TI's calculator.
