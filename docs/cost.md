# Cost model (living doc, #64)

Last updated 2026-12-18. Tags: **[live]** = read from a public page/index today; **[est]** = estimate, confirm in the JLC quoter before ordering.
Update at each milestone and post the delta on #7.

## Rev D (2026-12-19)

Rev D supersedes Rev C (do not pay the Rev C cart). The JLC lines are unchanged except 8 more 1 k resistors on the existing Basic line,
so the JLC quote estimate stays **≈ $60.6 for 2 boards** (Economic, green, ENIG, standard build time, tooling holes added by customer).
Per board: **+$0.01 at JLC, +$0.60 owner-soldered parts** (display + push-in terminal − 8 pins), printed parts 73.4 cm³ (+11.4 cm³).
Details: [design-review-revd.md](design-review-revd.md#cost-delta-per-board).

## Rev B: 2 assembled boards (#106, updated 2026-12-18 after the first real quote)

**Real quote (Rev B with ESP32-C6-MINI-1, black mask, Standard):** $160.31 for 2 boards, of which ~$95 was fixed fees. Three levers
were applied to cut it (all in `hardware/fab` now):

1. **Module → ESP32-C6-WROOM-1-N8 (C5366877).** Castellated edge pads instead of the MINI's LGA: JLC lists it for **Economic and
   Standard** assembly and does not require X-ray (the MINI is Standard-only with X-ray required, $8.25). Still an extended part.
2. **3 fiducials (FID1–3) on the board**, so order with **"Tooling holes: Added by Customer"** and no edge rails. That removes the
   $25.75 panel/rails fee.
3. **Feeder fees:** 4 extended lines (WROOM, TPS54360B, QX173 PhotoMOS, L1). Not reducible further:
   - The 4 × SMBJ48CA TVS are one *preferred* line (no feeder fee). Replacing them with an RC snubber fails `sim/spice/switch.cir`
     (400–1060 V spikes), so they stay.
   - No basic or preferred 33 µH power inductor fits the buck, so L1 stays extended.

Owner decision 2026-12-18: green mask is fine. Economic is the target.

**[est] — confirm in the JLC quoter** (upload `thermostat-gerbers.zip`, `bom.csv`, `cpl.csv`, qty 2):

| Line | Economic, green + ENIG | Standard, black + ENIG |
|---|---|---|
| PCB 2-layer 100 × 74 mm, qty 5 | 2.00 | 2.00 (+ colour per quote) |
| ENIG finish [est] | 14.00 | 14.00 |
| Setup + stencil | 8.18 + 1.50 | 25.56 + 1.50 |
| Extended feeder loading, 4 × $3.07 | 12.28 | 12.28 |
| Components, 2 boards (WROOM ~$0.30 more than the MINI) | 17.80 | 17.80 |
| SMT joints + packaging | 1.10 | 1.10 |
| X-ray | 0 (castellated) | 0 (castellated) |
| Panel / rails | 0 (customer tooling + fiducials) | 0 (customer tooling + fiducials) |
| **Assembled boards, before shipping** | **~$57** | **~$125** (real $160.31 − X-ray − panel fee, ± the module delta) |

Through-hole parts for the owner: $1.20 for 2 boards.

Ordering notes:
- **Assembly type:** Economic.
- **Mask colour:** green.
- **Surface finish:** ENIG. HASL saves ~$13 and works too, but ENIG suits the module and the PowerPAD.
- **Tooling holes:** Added by Customer.
- **Check U1 rotation in the CPL preview.** The WROOM footprint was made in-house, so JLC may need a 0/180° offset.

## Rev A (superseded): 2 assembled boards + case (#33)

**[est] — not a website quote.** JLC's assembly quote needs a login and the Gerber/BOM/CPL upload, which wasn't done from
this session. Numbers below are from JLC's published fee schedule (inputs table) and the real board and case.
Upload `hardware/fab/thermostat-gerbers.zip`, `hardware/fab/bom.csv` and `hardware/fab/cpl.csv` to jlcpcb.com to get the real quote.

| Line | Basis | USD |
|---|---|---|
| Parts, 2 boards | $9.66/board (`bom.md`; C1 is now the $0.11 SMD can) | 19.32 |
| Extended-part fees | 10 extended types in `hardware/fab/bom.csv` × $3.07 | 30.70 |
| Setup (standard: the THT plate pins remain) + stencil + THT labor + joints | $25.56 + $1.50 + $3.50 + ~$0.40 | 30.96 |
| PCB, 2-layer **100 × 74 mm**, qty 5 (min) | JLC promo: 1–2 layers, ≤ 100 × 100 mm, 5 pcs, $2 [live, promo page] | 2.00 |
| **Assembly subtotal** | | **~83.0** |
| Case, 2 × (base 36.0 + lid 32.4 cm³ = 68.4 cm³) | MJF $0.275/g ≈ $18.8/unit; SLA ~$0.15/g ≈ $10.3/unit | 37.6 MJF / 20.5 SLA |
| Fit jig (37.6 cm³, one-off) | same rates | 10.3 MJF / 5.6 SLA |
| Shipping (DHL DDP) | est | 30 |
| Duty 10% of assembly + case | est | 12.1 MJF / 10.4 SLA |
| **Order total, 2 boards** | | **~$173 MJF / ~$149 SLA** (±25%) |

Since the first #33 estimate ($182 / $158): the board shrank to 100 mm wide and is back on the $2 PCB price (−$8), and C1 is an SMD can (+$0.12).
The plate pins are still THT, so standard assembly setup ($25.56) stays.

## Inputs
| Item | Value | Tag | Source |
|---|---|---|---|
| Parts per board (LCSC qty 1–9) | $9.60 | live | `docs/bom.md` (jlcsearch index) |
| Extended parts per order | 11 types × $3.07 = $33.77 | live (JLC lists $3.07; one 2025 note says $1.53, so this is the pessimistic side) | [JLC SMT page](https://jlcpcb.com/smt-assembly), [price FAQ](https://jlcpcb.com/help/article/pcb-assembly-price) |
| Assembly setup | $25.56 standard single-side (economic is $8.18 but the THT pin row and electrolytic cap probably force standard) | live / est. on which tier applies | JLC price FAQ |
| Stencil | $1.50 | live | JLC FAQ |
| THT hand-solder labor | $3.50 / order | live | JLC FAQ |
| Per-joint fee | $0.0016 × ~100 joints | live | JLC FAQ |
| 2-layer PCB, ~100×70 mm, min 5 pcs | $5 (2 / 5 units), $8 (10 units) | est | not quoted; JLC online quoter needs a Gerber |
| Case, MJF PA12 nylon | $0.275/g, ~1.0 g/cm³ | live rate (Dec 2025 price cut notice), est density | [JLC3DP](https://jlc3dp.com/blog/drastic-material-price-cuts-and-adjusted-post-processing-service-fees) |
| Case, SLA resin | ~$0.15/g | est (JLC3DP shows only "from $0.30") | [JLC3DP](https://jlc3dp.com/) |
| Shipping to US (DHL/DDP) | $30 / $35 / $40 for 2 / 5 / 10 | est | no public rate table |
| Duties/tariffs | 10% of goods value | est | [JLC US tariff FAQ](https://jlcpcb.com/help/article/us-tariff-policy-faq): JLC's own DDP rate is 10% (a 12.5% federal rate applies from 2026-07-24). De minimis is gone, so duty always applies. Using your own DHL account bills duty plus a brokerage fee (about $17 min, reported) instead. |
| ESP32-C6-DevKitC-1 | ~$10 | est (Digi-Key lists €7.65 ex VAT, stock varies) | [Digi-Key](https://www.digikey.es/en/products/detail/espressif-systems/ESP32-C6-DEVKITC-1-N8/17728861) |
| Other prototype parts (#28: sensor breakout, PhotoMOS modules, jumpers) | ~$15 | est | #28 |

## Case geometry (from `enclosure/out/*.stl`, solid volume computed from the mesh)
| Part | Bounding box (mm) | Volume |
|---|---|---|
| base | 120 × 92 × 11 | 32.7 cm³ |
| lid | 120 × 92 × 17.5 | 29.1 cm³ |
| per unit (base + lid) | | **61.8 cm³** (~62 g) |
| fit jig | 120 × 92 × 2.5 | 26.4 cm³ (~26 g) |

Per unit: MJF ≈ $17.0, SLA ≈ $9.3. The jig is a one-off: MJF ≈ $7.3, SLA ≈ $4.0 (below any JLC3DP minimum it may be bumped up; est). Check how much of the 62 cm³ is wall vs. infill-free solid: if the case is 2 mm shells, material is already counted correctly because it is mesh volume.

## Totals (USD, shipped, with duties)
Assembly = parts + extended fees + setup + stencil + labor + joints + PCB. Case and jig billed separately by JLC3DP.

| Units | Parts | Fixed JLC fees | PCB | Assembly total | Case MJF | Case SLA | Jig MJF / SLA | Ship | Duty (MJF / SLA) |
|---|---|---|---|---|---|---|---|---|---|
| 2 | 19.2 | 64.3 | 5 | 88.8 | 34.1 | 18.6 | 7.3 / 4.0 | 30 | 12.3 / 10.7 |
| 5 | 48.0 | 64.3 | 5 | 118.1 | 85.2 | 46.5 | 7.3 / 4.0 | 35 | 20.3 / 16.5 |
| 10 | 96.0 | 64.3 | 8 | 169.9 | 170.5 | 93.0 | 7.3 / 4.0 | 40 | 34.0 / 26.3 |

| Units | **Order total, MJF case** | **Order total, SLA case** | + dev kit (~$25) MJF / SLA |
|---|---|---|---|
| 2 | **$172** | **$152** | $197 / $177 |
| 5 | $266 | $220 | $291 / $245 |
| 10 | $422 | $333 | $447 / $358 |

(Each total includes one jig, shipping and 10% duty on assembly + case.) Only the parts and the JLC fee schedule are live; PCB price, SLA rate, shipping and duty are estimates. Expect ±25%.

## Findings
- The $70–110 estimate on #7 was too low for 2 units. Real total ≈ **$150–175 shipped**, or ≈ $175–200 with the dev kit. Drivers: ~$34 of extended-part fees and ~$26 setup that don't shrink with volume, and a heavy 62 cm³ case.
- Cost-down v1 (#82) takes about $25 off at 2 units (3 extended parts and an SLA case). The floor stays near **$125–135**, because ~8 unavoidable extended parts and the $25.56 standard setup are charged per order.
- Biggest levers: (1) swap extended → basic parts where an equivalent exists (each swap saves $3.07; TVS, Schottky, USB-C, buck diode candidates); (2) SLA instead of MJF saves ~$16 at 2 units; (3) thinner case walls or a smaller lid cut print cost linearly; (4) if the THT parts go away (pin row to SMT, electrolytic to SMD), economic assembly ($8.18 setup) saves ~$17 more.
- Per-unit cost falls with volume (2 units ≈ $76–86 each, 10 units ≈ $33–42 each), but the owner decided on 2.
