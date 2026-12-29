# Rev D design review: own wall plate, push-in terminals, temperature display

Owner brief (2026-12-19): drop the Braeburn clip-on, "just match the mounting holes that are on the wall… generalize it so
that more people can use it… a cleaner and cooler case design", and add a temperature display. Rev D supersedes Rev C:
**do not pay the Rev C cart.**

## What changed

| Area | Rev C | Rev D |
|---|---|---|
| Wall interface | Hooks and 9-pin row into the Braeburn 2020NC plate | Printed wall plate with long screw slots + wire pass-through ([`enclosure/plate.scad`](../enclosure/plate.scad)) |
| Field wiring | P1–P8 single pins into the plate's sockets | **J1** KF142R-5.08-6P (C475148): one 6-way **tool-free push-in** terminal, one row, a lever per wire, wire holes facing the board edge. Order Rc R C W Y G, labels on silk, colour legend beside it. Owner-soldered |
| Rh / Rc | Separate pins | Separate terminals, joined by **JP1** (solder jumper, bridged as made). Cut JP1 only for a two-transformer system |
| O / B (heat pump) | Pins, no-connect | Dropped. The controller never drove them |
| Display | none | **DS1** FJ3361AH (C10702), 0.36" 3-digit red, common cathode, owner-soldered; multiplexed directly from the C6 |
| Case | Base + lid that clip onto the Braeburn plate, 120 × 92 × 30 mm | One snap-on body over the plate, **122 × 116 × 28.3 mm** pebble, dead front, 9 mm front roundover |
| Mounting holes | (−30, −33), (30, −33), (−30, 28), (14, 28): placed to clear the Braeburn hooks | **(±44, ±33)**: one rectangle, 6 mm in from the corners; the plate bosses are generated from the layout |
| Fit jig | Needed for the Braeburn sockets | Deleted (no third-party geometry left) |

Placement (case frame, mm): J1 at the bottom-left edge with its wire entries facing the edge, and the wiring legend above it;
three switch columns (TVS / PhotoMOS / GPIO resistor) to its right at x = −13, −6, 1; DS1 on the vertical axis at (0, 2), 30 mm
from the NTC tongue on the left edge; LED D6 at (6, −9) under the light pipe; RESET at (8, −17) under the pinhole; the 24 VAC + buck block on the right; the module on the top
axis with its antenna flush with the top edge (unchanged).

## Display: driver choice

The brief asked for a TM1650/TM1637 if it is a Basic part, otherwise the cheaper of that and direct multiplexing.

| Option | JLC parts | Per order |
|---|---|---|
| TM1650 (C52200315, SOP-16) | **Extended** (local DB; no Basic TM1650/TM1637 listed) | ~$0.10 × 2 + **$3.07 feeder fee** ≈ $3.30 |
| **Direct from the C6** (chosen) | 8 × 1 k 0402 (C11702, already on the BOM for R9: same line, no new fee) | ≈ $0.02 |

Direct drive needs 11 GPIOs; the C6 has them free, none of them strapping pins: segments a..g, dp on IO0 IO1 IO3 IO4 IO5 IO6 IO7
IO10 through R17–R24, and the digit cathodes on IO11 IO22 IO23. Firmware: [`crates/thermo-fw/src/display.rs`](../crates/thermo-fw/src/display.rs)
(rendering, multiplexer, 6 host tests); `main.rs` runs one 500 µs scan step per loop pass (83 Hz frame) and re-renders after each
1 s control tick. °F is the default (whole degrees); °C shows tenths. A missing reading, or one older than 10 s, shows `---`.

**Self-heating budget.** At 1 k, a lit segment draws (3.3 − 2.0 V) / 1 k ≈ 1.3 mA. One digit is on at a time, for 4 of 8 sub-slots
(default brightness): average ≤ 8 segments × 1.3 mA × 3.3 V × ⅓ × ½ ≈ **6 mW** for the whole display, against ~100 mW+ for the
module. The display also sits 30 mm from the NTC, which is on its own slotted tongue behind its own grille. Brightness is
`Mux::set_brightness` (0–8). A digit sinks at most 8 × 1.3 = 10.4 mA, well inside the C6's pin rating.

## Wall plate: fitting any wall

The plate is 104 × 96 × 3 mm, printed, with:

- **Vertical slots** at x = 0, from 29 to 42.5 mm above and below centre. These take a single-gang box (83.3 mm screws at ±41.65)
  and most old thermostat plates and anchors on a vertical line 58–85 mm apart.
- **Horizontal slots** at y = 0, from 26 to 46 mm each side: anchors 52–92 mm apart.
- Each slot is 4.5 mm wide (#6/#8 screws) with a 1.2 mm counterbore for a 9 mm head.
- A **36 × 34 mm wire hole** in the centre. Wires come through, run down behind the board in the 7 mm gap, round the board's bottom
  edge and up into the terminals.
- **Four M2 bosses** (1.8 mm pilot, self-tapping) under the board's holes at (±44, ±33). The board sits 7 mm off the plate.
- A **zip-tie post** at (−24.5, −42.5), under the terminal and below the board edge: strain relief for the bundle.
- A **snap rib** on each side edge (r 1.4 mm, 30 mm long). The body's side walls carry matching grooves; a pry notch in the bottom
  rim releases the body.

## Case

The body is a soft pebble: a superellipse footprint (122 × 116 mm, n 4.5), sides that taper 3 mm and a 9 mm front roundover.
It has a **dead front**, like tado's and Nest E's: over the display and the status LED the skin thins to 0.6 mm, so the digits
and LED shine through white plastic and the face is blank when they are off. A shroud from the skin to the display face keeps
light from bleeding. The only hole in the face is the 1.6 mm reset pinhole. The NTC breathes through five slots in the left wall
beside its tongue, with intake slots in the bottom wall and exhaust slots in the top wall on the left, a chimney that does not
pass the board.

The footprint is larger than the plate, so an inner collar along the back edge hugs the plate's sides (0.3 mm clearance) and
carries the snap grooves.

**Print:** face down, white PLA or PETG, no supports for the face. The 0.6 mm veil is the first layers; print a test coupon to
check the digits read through your filament, and thin `veil` to 0.4 mm if they are dim.

The depth comes from the tallest part. The push-in terminal is 13.7 mm with its levers, so the body is 28.3 mm off the
wall, 1.7 mm less than Rev C's 30 mm.

## Self-critique rounds

| Round | Finding | Fix |
|---|---|---|
| D.1 board | First placement: silk of JP1 over the Rh/Rc labels; back wordmark text over DS1 pads | JP1 moved up 2 mm; wordmark lines re-centred between the DS1 pin rows. DRC 0 |
| D.1 board | The old back-silk keep-out (no B.Cu tracks behind the wordmark) sat where the display now needs routing | Removed; routing completes in one pass |
| D.1 board | Redundant "DISPLAY" silk label touched the DS1 outline | Removed (the part is obvious) |
| D.2 case | The front grille slots rendered as nothing: `offset(r)offset(-r)` with r equal to half the slot width collapses it | Radius 0.7 on a 1.6 mm slot; grille now cuts |
| D.2 case | Straight 24.6 mm walls with a 1.6 mm chamfer read as a box | Sides taper 1.5 mm toward the front; 4 mm front roundover; cavity follows the taper |
| D.2 firmware | Brightness 2/8 at 1 k is dim in daylight | Default 4/8 (still ~6 mW) |
| D.3 plate | The bottom slot's counterbore broke into the wire hole; vertical slots ran out to the plate edge | Wire hole 36 × 34 centred at y −3; slots shortened to 42.5; horizontal slots start at 26 (3.5 mm web) |
| D.4 wiring (owner addendum) | Screw terminals need a screwdriver and two parts; the labels were small | One 6-way push-in terminal, 45° entry at the board edge; labels 1.8 mm in two rows; a colour legend on silk; zip-tie post; [wiring.md](wiring.md) |
| D.4 holes | Hole positions still came from the Braeburn hooks | Symmetric (±44, ±33); the fiducials moved; J2 moved down 5 mm to clear H4 |
| D.5 terminal (2026-12-28) | The staggered 3.5 mm block was fiddly and its labels zigzagged | One straight 5.08 mm row like a commercial wall plate, 2.6 mm letters, R and Rc told apart, "2 reds? Cut" at JP1; pull-downs R25–R27 |
| D.4 labels | At 3.5 mm pitch "RhRc" ran together | Labels alternate between two rows, following the staggered pins |
| D.3 safety | The 24 VAC nets keep their 0.6 mm (VAC↔VAC) and 2 mm (VAC↔LV) routing rules; the TVS sit right above their terminals | no change |

## Checks

- **ERC:** 0 errors, 0 warnings.
- **DRC** with schematic parity: 0 violations, 0 unconnected, 0 footprint errors. Every net routed in the first pass.
- **Clash checks:** `clash_body` (body ∩ board), `clash_plate` (plate ∩ board) and `clash_shell` (body ∩ plate, snap ribs excluded)
  are all empty. See [fit-test.md](fit-test.md).
- **Firmware:** `cargo test` and clippy pass; the ESP32-C6 release build and clippy are clean.
- **Fab:** `hardware/fab` is regenerated. The JLC BOM is still SMD-only; DS1, J1, C1, R16, RT1 and J2 are DNP (owner-soldered).

## Cost delta per board

| | Rev C | Rev D | Δ per board |
|---|---|---|---|
| JLC assembled board | 4 extended lines, 100 × 74 mm | same extended lines, same board; R17–R24 join the existing 1 k line | **+$0.01** (8 × $0.001 parts + joints) |
| Owner-soldered parts | 8 pins (8 × $0.03) | DS1 $0.54 + KF142R-6P $0.53 | **+$0.85** |
| Printed parts | base + lid ≈ 62 cm³ | body 48.0 + plate 25.4 = 73.4 cm³ | +11.4 cm³: about +$0.25 in PETG at home, +$3.10 at JLC MJF |
| **Total** | | | **≈ +$1.10 per board** (home print), ≈ +$3.95 (MJF) |

The JLC quote is unchanged from Rev C's estimate. Rev C's optimised cart came to about $60.60 for 2 boards (Economic, green, ENIG,
standard build time, tooling holes added by customer). Rev D only adds 8 Basic resistors on a line that already exists, so expect
**≈ $60.6 for 2 boards**. The cart was not touched; quote it fresh with the files in `~/Apps_That_I_Want/thermostat-order`.

## Owner checks

1. **Wall screw spacing (not measured).** Measure the old plate's screws or anchors. Vertical spacing must be 58–85 mm, or
   horizontal 52–92 mm, or plan new anchors along a slot.
2. **Wire length.** Each conductor must reach from the wall hole, down behind the board and round its bottom edge to its terminal:
   about 60 mm of free wire. Old thermostats usually leave more.
3. **DS1 pinout.** The pinout comes from LCSC's EasyEDA footprint for C10702 (1 e, 2 d, 3 dp, 4 c, 5 g, 6 NC, 7 b, 8 DIG3, 9 DIG2,
   10 f, 11 a, 12 DIG1; rows 10.16 mm apart, 2.54 mm pitch). No manufacturer drawing was available. Check one digit with a
   coin cell before soldering.
4. **Terminal fit.** J1's footprint is drawn from the KF142R-5.08 datasheet; it has not been tried with a real part. Check it drops in
   before soldering.
5. **Snap fit.** The 0.4 mm rib-to-groove engagement is a first guess. If the body is too tight or too loose, change `snap_h` in
   `plate.scad` (±0.2) and reprint the plate only.
6. **Heat-pump systems (O/B) are not supported.** The same was true before; the dropped pins only make it visible.
7. **3D models.** The renders use box models. Downloading the official KiCad STEP models was not approved, so none were fetched.
