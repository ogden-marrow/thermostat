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
| Rectifier | MB10S | C2488 | 1 | 0.03 | **Basic** | 24 VAC → ~34 VDC |
| Bulk cap | 100 µF 63 V electrolytic | C2990945 | 1 | 0.05 | Ext (THT) | Holds up across the AC trough |
| Buck | TPS54360B | C524806 | 1 | 0.76 | Ext | 60 V in, 3.3 V out; margin for 30 VAC transformers |
| Buck diode | SS56 (60 V 5 A) | C3014015 | 1 | 0.03 | Ext | Catch diode |
| Buck inductor | CYH74-33UH | C2879696 | 1 | 0.20 | Ext | 1.1 A |
| USB | USB-C 16P | C2765186 | 1 | 0.08 | Ext | Flashing and power on the bench |
| USB ESD | TPUSBLC6-2SC6 | C558442 | 1 | 0.05 | Ext | |
| USB OR-ing | 1N5819WS | C191023 | 2 | 0.01 | **Basic** | USB 5 V and 24 VAC rails can't fight |
| Buttons | TS-1187A | C318884 | 2 | 0.02 | **Basic** | BOOT + commission/reset |
| LED | green 0603 | (pick basic) | 1 | 0.01 | Basic | Status |
| Passives | R/C 0402/0603 | basic library | ~25 | ~0.01 | Basic | |
| Plate pins | 9-pos male, pitch TBD (#8) | TBD | 1 | ~0.2 | Ext (THT) | Blocked on the pin-pitch measurement |

**Parts ≈ $9.60/board.** About 11 extended parts, so ≈ $33 in setup fees per order. Total for 2 boards is still inside the
$70–110 estimate on #7.

## Open questions
- **Pin header pitch** (#8). Blocks the footprint.
- **Input fuse:** a PTC rated ≥ 60 V on the DC side; the 1206L parts found are ≤ 33 V. Still to find.
- Verify against datasheets before layout: QX173 AC rating and pinout, TPS54360B minimum on-time at 34 V → 3.3 V
  (duty ≈ 10%, fine at 500 kHz), AHT20 self-heating placement.
- Could cut fees: swap ext → basic where an equivalent exists (TVS, Schottky, USB-C).
