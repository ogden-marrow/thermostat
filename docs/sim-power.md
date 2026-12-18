# Power-stage simulation (ngspice)

Decks live in `sim/spice/`. CI runs all three, and each must print `RESULT: PASS`.

| Deck | What it checks | Result |
|---|---|---|
| `supply.cir` | 18–30 VAC through MB10S into 100 µF, 0.4 A burst load, source R 0.5–5 Ω | Bulk peaks at **40.5 V** at 30 VAC, under SMBJ48CA standoff (48 V), C1 (63 V) and buck (60 V). Ripple ≤ 4.5 Vpp. Bulk ≥ 18.4 V at 18 VAC, so the buck has ample headroom. |
| `switch.cir` | QX173 PhotoMOS switching 24/30 VAC coil loads (3 coil models), SMBJ48CA clamp | Switch peak **≤ 59 V** (part limit 100 V). Off-state coil leakage < 1 µA, so it cannot hold a contactor in. |
| `buck_loop.cir` | TPS54360B small-signal loop, Cout 24/44 µF, Iout 0.1–0.5 A, with and without a sampling pole | With **R4 3k, C4 100n, C5 220p** (R2 47k / R3 15k divider, all basic parts): **PM ≥ 78°**, GM ≥ 20 dB at every corner. |

## Findings that change the design
- **Compensation (#78):** the schematic's R4 16.9k / C4 4.7n / C5 47p crosses over at ~93 kHz (fsw/5) with only
  **27° phase margin** in the pessimistic case. Hand calculation per the datasheet (fc ≈ √(fp·fsw/2) ≈ 14 kHz,
  Rc = 2π·fc·Vout·Cout / (gmea·Vref·gmps) ≈ 2 kΩ) agrees with the sweep. New values: 3k / 100n / 220p (first 3.01k / 47n, swapped for basic parts in #82).
- **Inrush (#79):** switching on at the sine peak with an empty C1 draws **11 A** (24 VAC, 2 Ω source) up to **28 A**
  (30 VAC, 0.5 Ω). That is below the MB10S IFSM (35 A, to be confirmed in #79), but close. F1, the 1812L020/72GR PTC,
  adds ~2–4 Ω cold, which caps inrush to roughly 8–12 A.
- **RT:** 200 kΩ gives 484 kHz. That is fine: no pulse skipping at 42 V, and on-time stays above 135 ns at every VIN.

## Not modelled
Transformer saturation, PCB parasitics, the buck's switching transient (averaged model only), and thermal effects. Bench
measurements on the first boards replace these.
