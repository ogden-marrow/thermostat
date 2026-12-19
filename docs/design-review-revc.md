# Rev B → Rev C design review (overnight, 2026-12-18)

Three critique passes on the Rev B board that is in the JLC cart (not paid). Each pass: critique → decision → evidence.
Library types below come from jlcpcb.com part pages (read 2026-12-18), not the local snapshot DB, which marks every part
"Extended".

## Pass 1: cost

| Question | Finding | Decision |
|---|---|---|
| Basic/preferred buck ≥ 40 V in? | None found. All candidates (LM2596, LM2575, LM5007/8, MC34063 …) are Extended, and the 40 V parts have no margin over the 34 V rectified peak plus surge | Keep TPS54360B (60 V) |
| Basic/preferred 22–68 µH, ≥ 1 A inductor? | None. The basic list has only 15 mA-class chip inductors | Keep L1 33 µH (C2879696, Extended) |
| Basic/preferred PhotoMOS / SSR / triac driver? | None found among SOP-4 SSRs (VO1400, TLP175A, AQY212 …). A triac route would need a triac plus a driver: two extended lines instead of one, and a triac does not latch off reliably at 24 VAC/low current | Keep QX173 (100 V, 1.25 A) |
| TVS "preferred"? | **SMBJ48CA C19077591 is Extended** on its JLC page (Rev B docs said preferred). Removing it fails `switch.cir` (400–1060 V) | Keep it. The real feeder count is whatever the quote lists (4 lines, $12.36) |
| Smaller board? | 100 × 74 mm is already inside the $2 ≤100 × 100 promo. Shrinking saves $0 and would break the plate's hole pattern | No change |
| ENIG | The $60.60 Economic quote includes it, so Economic allows ENIG. HASL saves ~$13 but leaves the PowerPAD and castellations less flat | Owner's call; ENIG kept |
| Where the $78.50 cart total comes from | $60.60 + 24-hour build + panel/rails fee | **Biggest saving available:** in the cart, choose standard build time and "Tooling holes: Added by Customer" (fiducials FID1–3 are on the board). That leaves ≈ $60.60 |

**Parts-only cost** (2 boards, JLC-placed SMD, from `hardware/fab/bom.csv` at LCSC 1–9 pricing): ≈ $17.80 (module ≈ $4.2 of the
$8.90 per board). Through-hole parts the owner solders: $1.20.

## Pass 2: safety and robustness

| Item | Check | Result |
|---|---|---|
| TVS vs PhotoMOS rating | SMBJ48CA: V_BR ≥ 53.3 V, V_C 77.4 V at I_PP. QX173 off-state rating 100 V | 23 V margin at the full surge rating. `switch.cir` peak stays below 80 V. OK |
| Fuse / inrush | R16 4.7 Ω 2 W fusible in series with the input. Inrush into C1 (100 µF polymer) at the 34 V peak is ≤ 7.2 A, limited by R16 | OK. R16 opens on a sustained fault. Not resettable by design |
| Fail-safe | IO18/19/20 are not strapping pins: high-Z during reset and boot → PhotoMOS LEDs off → all calls off. Brown-out → LED current stops → off | Fail-safe off. OK |
| Creepage | 24 VAC is a Class 2 / SELV circuit: no reinforced isolation needed. PhotoMOS input/output spacing is the package's (≥ 4 mm). The 24 VAC copper keeps the netclass clearance from the 3V3 pour | No slots needed for safety. Slots would only add cost and break the GND pour |
| Antenna | WROOM antenna flush with the top edge. A footprint keep-out (no copper either layer, 48 × 21 mm) covers the antenna. Module body overhangs the edge by 0.15 mm. JLC's preview (~2 mm) uses its own 3D model origin | Matches Espressif's "antenna at board edge" placement. OK |
| NTC self-heating | 10 k divider at 3.3 V: P_max = V²/4R = 0.27 mW. Dissipation constant ≈ 1.5 mW/°C in still air | **0.18 °C** worst case. Acceptable. Firmware could gate the divider for 0 °C |
| NTC vs heat sources | NTC on a slotted tongue, ~71 mm from the buck, ~42 mm from the module, with no pour on the tongue | OK |

## Pass 3: DFM and looks

| Item | Check | Result |
|---|---|---|
| Fiducials | 3, asymmetric, 1 mm copper / 2 mm mask, ≥ 3 mm from the edge | OK |
| Courtyards | DRC (courtyard overlap enabled) 0 | OK |
| Silk over pads | DRC silk_over_copper / silk_edge 0. Edge-crossing silk is trimmed by `place.py` | OK |
| Owner-soldered TH parts | Plate pins 1.0 mm drill / 1.7 mm pad, 5.08 mm pitch. C1 radial 3.5 mm. R16 15.24 mm axial. RT1 2.54 mm vertical | Hand-solderable. OK |
| Routing | 45° octilinear, GND stitched 5 mm grid, block labels and pin-1 marks on silk | **Open:** the switch control lines are not equally spaced parallel buses. Cosmetic, no electrical effect |

## Net result

No schematic change gives a cheaper *or* safer board. The remaining savings are order options, not design:
standard build time and customer tooling in the cart bring $78.50 back to ≈ $60.60 for 2 boards. The cart is untouched.


## Layout revisions (Rev C, PR revc-layout1)

**Rev C.1:**
- Critique: R12–R14 were mounted with the GPIO pad facing the PhotoMOS, and module pads IO18/19/20 were in the reverse order
  of the COOL/FAN/HEAT columns, so the three control lines crossed and wandered diagonally across the board.
- Fix:
  - Remap HEAT→IO20, COOL→IO18, FAN→IO19, in the schematic and in `thermo-fw` `main.rs`.
  - Flip R12–R14.
  - Pre-route a nested three-line bus (`route.py` `BUS`: 0.8 mm pitch, 0.4 mm 45° chamfers, no crossings).
- Checks: ERC 0, DRC with parity 0. The SPICE decks are unchanged, since no circuit values changed.

**Rev C.2:**
- Critique of the C.1 render: "SWITCHES" sat on the bus rows and "24VAC IN" overlapped D2's pin-1 mark.
- Fix: move both labels into clear board (under the TVS row, and under R16).
- Checks: DRC with parity 0. The USB pair now routes as a parallel pair.

**Rev C.3 critique:** nothing new worth fixing. What's left is fixed by the case or is a judgment call:
- The LED/R9 and RESET sit under the lid's light pipe and pinhole, so their two signals must travel from the module to the
  bottom centre. They do so as one 45° run each.
- The buck feedback and 3V3 runs are single 45° diagonals, which keeps them short. Forcing them orthogonal would make them
  longer.

The stop condition is met: C.2 changed only labels, and C.3 found nothing.
