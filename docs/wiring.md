# Wiring guide (Rev D): one page

**Turn the HVAC power off first.** Use the furnace or air-handler switch or breaker, not just the old thermostat. The wires carry
24 VAC from a transformer that runs off mains.

## 1. Note the old wiring
Before you disconnect the old thermostat, photograph it and write down which colour sits on which letter. The colours below are
the usual convention, but **the letter on the old thermostat is what counts**, not the colour.

| Terminal | Usual colour | Does | Required |
|---|---|---|---|
| **Rh** / **Rc** | red | 24 V hot (heat / cool transformer) | yes: one red wire into either |
| **C** | blue (or black) | 24 V common | yes: the board runs from R–C |
| **W** | white | heat | if you have heat |
| **Y** | yellow | cooling (compressor) | if you have A/C |
| **G** | green | fan | if you have a fan wire |

Most systems have one transformer and one red wire: push it into **Rh** or **Rc** and leave **JP1** as it is (bridged). Only a
system with two red wires (Rh and Rc from two transformers) needs JP1 cut and both wires connected. **No C wire?** This thermostat
needs one. Heat-pump wiring (O/B) is not supported.

## 2. Mount the plate
Take the old thermostat and its plate off. Feed the wires through the plate's centre hole and screw the plate to the wall through any
two opposite slots. The vertical slots fit an electrical box (83.3 mm) or anchors 58–85 mm apart; the horizontal slots fit anchors
52–92 mm apart. Use the old anchors if they line up with a slot; otherwise add two new ones along a slot.

## 3. Connect the wires (no tools)
Strip **9 mm** of insulation; 18–22 AWG solid thermostat wire fits. Hold the board in front of the plate, terminal at the bottom left.
Press down the terminal's lever, push the wire in at the 45° opening, and let go. Tug each wire to check it holds. The names are
printed above the terminal, with a colour legend beside it: **W Y G Rh Rc C** from left to right.

## 4. Close up
Gather the wires into a loose bundle under the board's bottom-left corner and loop a small zip-tie through the plate's tie post.
Then screw the board to the four bosses (M2 × 5 self-tapping), press the body on until it clicks, and turn the power back on. The
display shows `---` for a moment, then the room temperature in °F.

To take it off, lever the body at the notch in its bottom edge.

| Board (terminal bottom left, legend beside it) | Plate (slots, wire hole, bosses, tie post) |
|---|---|
| ![](img/revb_top.png) | ![](img/fit_top.png) |
