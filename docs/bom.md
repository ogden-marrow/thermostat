# BOM Rev B: JLCPCB parts (2026-12-18, #106)

Prices are LCSC at qty 1–9, from the JLC parts index. **JLC places only the SMD parts (Economic PCBA).** The through-hole parts at
the bottom are DNP in the schematic, so they are not in `hardware/fab/bom.csv` or `cpl.csv`: the owner buys and solders them
([assembly.md](assembly.md)). The fab BOM has one line per LCSC part (#105).

**Extended lines: 4** (U1, U2, K1–K3, L1). JLC charges a feeder fee (~$3) per extended line per order; basic and preferred parts have none.

## Placed by JLC (SMD)
| Block | Part | LCSC | Qty | $/ea | Type | Why |
|---|---|---|---|---|---|---|
| MCU | ESP32-C6-WROOM-1-N8 | C5366877 | 1 | ~4.2 | Ext | Wi-Fi 6 + BLE (Matter commissioning), native USB, PCB antenna; castellated (Economic-eligible, no X-ray) |
| HVAC switches | QX173-CuH-S PhotoMOS | C49023636 | 3 | 0.93 | Ext | 100 V / 1.25 A, AC-capable, silent. W1, Y1, G |
| Buck | TPS54360B | C524806 | 1 | 0.76 | Ext | 60 V in, 3.3 V out; margin for 30 VAC transformers |
| Buck inductor | CYH74-33UH | C2879696 | 1 | 0.20 | Ext | 1.1 A. No basic or preferred power inductor exists, so this is the 4th extended line |
| Clamps | SMBJ48CA TVS | C19077591 | 4 | 0.05 | Preferred | D1 at the 24 VAC input; D7–D9 across the switches. An RC snubber alone lets the switch reach 400–1060 V (`sim/spice/switch.cir`), so the per-switch TVS stay |
| Buck input cap | 4.7 µF 50 V X7R 1206 | C29823 | 1 | 0.09 | Basic | Replaces 2 × 2.2 µF 100 V (extended) |
| Rectifier | MB10S | C2488 | 1 | 0.03 | Basic | 24 VAC → ~34 VDC |
| Buck diode | SS210 (100 V 2 A, SMA) | C14996 | 1 | 0.03 | Basic | Catch diode |
| USB OR-ing | 1N5819WS | C191023 | 1 | 0.01 | Basic | USB 5 V and 24 VAC rails can't fight |
| Button | TS-1187A | C318884 | 1 | 0.02 | Basic | RESET, under the pinhole. BOOT button removed (#106) |
| LED | red 0603 | C2286 | 1 | 0.01 | Basic | Status |
| Passives | R/C 0402–0805 | LCSC field on every part (CI-enforced) | 33 | ~0.01 | Basic | NTC divider R10 10k C25744 + C11 100 nF C1525; display segment resistors R17–R24 1 k C11702; switch pull-downs R25–R27 10k |

SMD parts ≈ $8.6/board.

## Through-hole: owner-soldered, DNP for JLC
| Part | LCSC | Qty | $/ea | Notes |
|---|---|---|---|---|
| J1 push-in terminal KF142R-5.08-6P (Rc R C W Y G) | C475148 | 1 | 0.53 | Tool-free, one lever per wire, one row at 5.08 mm, 14–22 AWG, 11 mm strip, cURus recognized (300 V 10 A) per its [datasheet](https://datasheet.lcsc.com/datasheet/pdf/0fadf137e0bba346c63826add6172406.pdf) |
| DS1 3-digit 0.36" 7-segment, red, common cathode (FJ3361AH) | C10702 | 1 | 0.54 | Driven directly from the C6 through R17–R24 (1 k, on the SMD 1 k line) |
| C1 100 µF 50 V polymer, 8 × 8 mm radial, 3.5 mm pitch | C42371894 | 1 | 0.23 | 8 mm tall: same lid clearance as Rev A's SMD can |
| R16 4.7 Ω 2 W fusible, axial, 15.24 mm | C601858 | 1 | 0.05 | Inrush/fault limiter in the Rc feed; flameproof |
| J2 1 × 4 pin header, 2.54 mm | C2691448 | 1 | 0.03 | VBUS, D−, D+, GND (bench flashing). Optional: solder a cut USB cable instead |
| RT1 NTC 10k B3950, MF52A bead | C13879 | 1 | 0.05 | Room temperature, IO2. No basic SMD NTC exists |

Through-hole parts ≈ $1.45/board (Rev D: +$0.85 for the display and terminal, minus the 8 plate pins).

## Open
- R16 (C601858) pulse rating vs. the inrush in `sim/spice/supply.cir` not checked against a datasheet.
