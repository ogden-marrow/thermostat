# BOM v0: JLCPCB parts (2026-12-17)

Prices are LCSC at qty 1–9, from the live JLC parts index (jlcsearch). "Ext" means an extended part,
which JLC charges about $3 setup each per order.

| Block | Part | LCSC | Qty | $/ea | Type | Why |
|---|---|---|---|---|---|---|
| MCU | ESP32-C6-MINI-1-N4 | C5736265 | 1 | 3.89 | Ext | Wi-Fi 6 + BLE (Matter commissioning), native USB, PCB antenna |
| Temp/RH | AHT20-F | C3012622 | 1 | 0.82 | Ext | ±0.3 °C, I²C. SHT40 is not in the JLC index |
| HVAC switches | QX173-CuH-S PhotoMOS | C49023636 | 3 | 0.93 | Ext | 100 V / 1.25 A, AC-capable, silent, no snubber leakage. W1, Y1, G |
| Switch clamp | SMBJ48CA TVS | C19077591 | 3 | 0.05 | Ext | Coil kickback; 48 V standoff is above the 42 V peak of 30 VAC, and the clamp stays under 100 V |
| Input clamp | SMBJ48CA TVS | C19077591 | 1 | — | (same) | R–C surge |
| Input resistor | 4.7 Ω 2512 2 W WF25P4R70FTL | C305271 | 1 | 0.06 | Ext | Replaces the PTC (#82); stock 3293 |
| Buck input cap | 2.2 µF 100 V 1206 ×2 | (pick basic) | 2 | 0.05 | | C2 + C12 in parallel (#78) |
| Rectifier | MB10S | C2488 | 1 | 0.03 | **Basic** | 24 VAC → ~34 VDC |
| Bulk cap | 100 µF 50 V electrolytic, SMD 6.3 × 7.7 mm | C2980173 | 1 | 0.11 | Ext | Holds up across the AC trough; low enough for the lid (the 8 × 11.5 radial was not). Bulk peaks ≤ 48 V (sim) |
| Buck | TPS54360B | C524806 | 1 | 0.76 | Ext | 60 V in, 3.3 V out; margin for 30 VAC transformers |
| Buck diode | SS210 (100 V 2 A, SMA) | C14996 | 1 | 0.03 | **Basic** | Catch diode (#82) |
| Buck inductor | CYH74-33UH | C2879696 | 1 | 0.20 | Ext | 1.1 A |
| USB | USB-C 16P | C2765186 | 1 | 0.08 | Ext | Flashing and power on the bench |
| USB OR-ing | 1N5819WS | C191023 | 1 | 0.01 | **Basic** | USB 5 V and 24 VAC rails can't fight |
| Buttons | TS-1187A | C318884 | 2 | 0.02 | **Basic** | BOOT + commission/reset |
| LED | red 0603 KT-0603R | C2286 | 1 | 0.01 | **Basic** | Status; 1k series ≈ 1.3 mA, fine for an indicator |
| Passives | R/C 0402–1206 | LCSC field on every schematic part (CI-enforced) | ~30 | ~0.01 | Mostly basic | Only extended passive left: 2.2 µF 100 V ×2 (C170101, no basic part exists). Buck divider/comp use basic parts: R2 47k C25792, R3 15k C25756, R4 3k 0603 C4211, C4 100n C1525 (#82) |
| Plate pins | X6511WV-01H-C60D30 single pin, 0.64 mm sq., 6.0 mm mating, gold | C5242194 | 8 | 0.03 | Ext (THT) | One part placed 8× at 5.08 mm (W2 empty): no 5.08 straight header is stocked. Grip in the plate sockets to be confirmed (#65) |

Parts ≈ $9.60/board. Order totals and fees live in [cost.md](cost.md) only.

## Open
- Plate pins: picked (C5242194 ×8); socket grip on a 0.64 mm pin to be confirmed by the owner (#65).
- Pulse rating of C305271 not checked against a datasheet (#82).
- AHT20-F stock: re-check before ordering (#82).
