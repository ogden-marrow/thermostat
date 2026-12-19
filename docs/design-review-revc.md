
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
