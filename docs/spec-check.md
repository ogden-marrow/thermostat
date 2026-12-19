# Spec conformance check: datasheets vs `hardware/thermostat.kicad_sch` (#63)

**Rev B (#106):** the AHT20 (row 20), USB-C J2 and USBLC6-2 are gone from the board; rows for them are kept as history. The NTC
(RT1, 10k B3950 into IO2 through a 10k divider) and the 1 × 4 USB header need no pin-map check beyond the netlist.

Netlist from `kicad-cli sch export netlist`. Datasheets fetched from manufacturer sites 2026-12-17.
**Partial:** the check covers QX173, MB10S, TPS54360B, ESP32-C6-MINI-1, USBLC6-2, AHT20, SMBJ48CA. Not done: USB-C
J2 (no vendor datasheet; pinout matches the standard USB-C names), AHT20-F-specific datasheet (the Seeed-hosted
AHT20 file was used), SS56, 1N5819WS, CYH74 inductor.

| # | Check | Result | Citation |
|---|---|---|---|
| 1 | QX173 pins 1 anode, 2 cathode, 3/4 drain match K1-K3 | PASS | QX173 DS-V1.4 p.2 |
| 2 | QX173 abs max: load 100 V peak, 1.25 A; LED 50 mA. Switched ≤42 V peak, LED ≈9 mA via 220 Ω | PASS | QX173 p.4 |
| 3 | QX173 LED turn-on ≤3 mA (IFon max), VF ≤1.4 V; 3.3 V/220 Ω gives ≈8.6 mA | PASS | QX173 p.5 |
| 4 | D7-D9 SMBJ48CA clamp 77.4 V (10/1000 µs) is below 100 V. At 8/20 µs and 39 A it clamps 100.6 V, above the relay's 100 V | WARN | SMBJ Bourns p.2; QX173 p.4 |
| 5 | MB10S pins: 1 +, 2 −, 3/4 AC; 1000 V, 0.5 A, 35 A surge | PASS | MB10S onsemi p.1-2 |
| 6 | TPS54360B pins 1 BOOT, 2 VIN, 3 EN, 4 RT, 5 FB, 6 COMP, 7 GND, 8 SW, 9 pad | PASS | TPS54360B p.3 |
| 7 | EN left floating enables the part | PASS | TPS54360B p.3 |
| 8 | RT 200 k gives 500 kHz; Vout = 0.8×(1+31.6/10) = 3.33 V; BOOT cap 100 nF | PASS | TPS54360B p.5, 27 |
| 9 | VIN abs max 65 V; rectified 24 VAC +10 % ≈ 37 V, 30 VAC ≈ 41 V. D1 clamps at 77.4 V on a surge, above 65 V | WARN | TPS54360B p.4; SMBJ p.2 |
| 10 | Input cap needs ≥3 µF effective. C2 is 2.2 µF 100 V 1206, less after DC bias | **FAIL** | TPS54360B p.26 |
| 11 | Min on-time 135 ns typ. 3.3 V from ~41 V at 500 kHz needs ~160 ns (tight; pulse-skip if violated) | WARN | TPS54360B p.6, 14 |
| 12 | UVLO rising 4.1-4.48 V. USB 5 V through the Schottky gives ~4.6 V (marginal) | WARN | TPS54360B p.5 |
| 13 | Compensation: TI Eq.46-49 with Cout ≈30 µF, 3.3 V, fsw 500 kHz gives R4 ≈ 7-8 kΩ. R4 = 16.9 k puts crossover near 60-90 kHz (~2.4× high) | **FAIL** | TPS54360B p.28-29 |
| 14 | Inductor should have Isat ≥ current limit (5.5 A). CYH74 is rated 1.1 A; fine at ~0.3 A load | WARN | TPS54360B p.24 |
| 15 | ESP32-C6-MINI-1 pins: 3V3=3, EN=8, IO9=23, IO8=22, IO12/13=17/18 (D-/D+), IO18-23=24-29 | PASS | ESP32-C6-MINI-1 v1.5 p.10-11 |
| 16 | EN RC 10 k + 1 µF as recommended; 3V3 supply 3.0-3.6 V | PASS | ESP32-C6-MINI-1 p.26, 40 |
| 17 | Strapping: IO9 pull-up with BOOT button, IO8 pull-up, IO15 unconnected | PASS | ESP32-C6-MINI-1 p.12 |
| 18 | GPIO drive: IOH 40 mA vs 9 mA relay LED, 1.3 mA status LED | PASS | ESP32-C6-MINI-1 p.27 |
| 19 | USBLC6-2SC6: 1/6 I/O1, 3/4 I/O2, 2 GND, 5 VBUS match U3 | PASS | USBLC6-2 ST p.1 |
| 20 | AHT20 6-pin: 1 NC, 2 VDD, 3 SCL, 4 SDA, 5 GND, 6 NC; 100 nF decoupling; pull-ups (4.7 k vs 10 k example) | PASS | AHT20 datasheet p.6 |

## Required changes (not applied: `hardware/` is frozen for layout)
- **#10:** add a second 2.2 µF 100 V X7R in parallel with C2 (TI's own example uses 2× 2.2 µF).
- **#13:** change R4 to ~7.5 kΩ and keep C4 at 4.7 nF, then verify in WEBENCH.
- **#4/#9:** consider SMBJ40CA on the input (Vc ≈ 64.5 V), which stays under the 65 V abs max.

## #65 findings so far (not finished)
- **Fuse:** 1812L020/72GR, LCSC C20608684: 0.2 A hold, 0.4 A trip, 72 V, 40 A max, 1812. Stock 6723, $0.0528. Lutefuse 1812L datasheet p.2.
- **Header:** not chosen. The plate has a 5-pos and a 3-pos terminal block and W2 (pos 6) is empty, so a 5P and a 3P header work. The only in-index 5.08 mm straight family is PZ508V-11-xxP-H25 (2/3/4/6P, 8 mm mating pin). 5P and 9P are missing. jlcsearch shows no stock for it, and the pin-diameter fit is unchecked.
