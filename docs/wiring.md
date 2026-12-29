# Wiring guide (Rev D): one page

**Turn the HVAC power off first.** Use the furnace or air-handler switch or breaker, not just the old thermostat. The wires carry
24 VAC from a transformer that runs off mains.

## 1. Note the old wiring
Before you disconnect the old thermostat, photograph it and write down which colour sits on which letter. The colours below are
the usual convention, but **the letter on the old thermostat is what counts**, not the colour.

| Terminal | Usual colour | Does | Required |
|---|---|---|---|
| **R** (or Rh) | red | 24 V hot | yes |
| **C** | blue (or black) | 24 V common | yes: the board runs from R–C |
| **W** | white | heat | if you have heat |
| **Y** | yellow | cooling (compressor) | if you have A/C |
| **G** | green | fan | if you have a fan wire |
| **Rc** | second red | 24 V hot from a separate cooling transformer | only if you have **two** red wires |

**One red wire** (most systems): push it into **R** and leave **Rc** empty. They are already joined on the board.
**Two red wires** (Rh and Rc, from two transformers): first cut the small link marked "2 reds? Cut" (JP1), then put Rh in **R** and
Rc in **Rc**. Never connect two transformers with the link in place. **No C wire?** This thermostat needs one. Heat-pump wiring (O/B) is not supported.

## 2. Mount the plate
Take the old thermostat and its plate off. Feed the wires through the plate's centre hole and screw the plate to the wall through any
two opposite slots. The vertical slots fit an electrical box (83.3 mm) or anchors 58–85 mm apart; the horizontal slots fit anchors
52–92 mm apart. Use the old anchors if they line up with a slot; otherwise add two new ones along a slot.

## 3. Connect the wires (no tools)
Strip **11 mm** (7/16 in) of insulation; ordinary 18 AWG solid thermostat wire fits (14–22 AWG). Hold the board in front of the plate,
terminal at the bottom left. There is one hole per wire, in one row, facing down: **Rc R C W Y G** from left to right, with a big
letter behind each lever and the usual colours listed above. Press the orange lever, push the wire in until no copper shows, and let
go. Tug each wire to check it holds. To release a wire, press its lever again.

## 4. Close up
Gather the wires into a loose bundle under the board's bottom-left corner and loop a small zip-tie through the plate's tie post.
Then screw the board to the four bosses (M2 × 5 self-tapping), press the body on until it clicks, and turn the power back on. The
display shows `---` for a moment, then the room temperature in °F.

To take it off, lever the body at the notch in its bottom edge.

| Board (terminal bottom left, legend beside it) | Plate (slots, wire hole, bosses, tie post) |
|---|---|
| ![](img/revb_top.png) | ![](img/fit_top.png) |
