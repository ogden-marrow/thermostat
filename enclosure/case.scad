// Thermostat v1 case: clicks onto the existing Braeburn 2020NC wall plate.
// All dimensions in mm. Values marked MEASURE come from AAA photogrammetry
// (issues #8, #9) and must be confirmed by the fit-test jig before ordering.

include <plate.scad>   // wall plate: plate_t, tb_top, plate()
include <pcb.scad>     // real board: pcb_outline, pcb_layout_holes, pcb_parts (generated from the KiCad layout)

part = "assembly"; // "base" | "lid" | "jig" | "closed" | "assembly" | "fit" | "fit_jig" (case/jig on the plate, see fit-test.md)

// --- Outer body: matches the 2020NC footprint (Braeburn spec 120 x 92 mm) ---
W = 120; H = 92;
depth = 30;          // was 22: fit test (docs/fit-test.md) showed the ~23 mm terminal blocks need a PCB at z>=15 above the back
wall = 2.0; back = 2.5; r = 6;

// --- Pin row: 9 positions, Rh Rc Y1 G W1 (W2 gap) O B C, left to right on the plate ---
pin_pitch = 5.08;    // scan: 40.75 mm over 8 pitches = 5.09; standard 0.2" pluggable pitch
pin_count = 9;
pin_row_x = -5.0;    // row centre (scan)
pin_row_y = -16.5;   // socket-opening row (scan)

// --- Plate hooks the body latches onto (scan). Not symmetric: the top pair sits left. ---
hooks = [[-47.2, 33.2], [31.6, 36.3], [-43.7, -32.7], [43.4, -33.4]];  // TL TR BL BR
hook_w = 13;   hook_h = 10;    // receiver pocket: scan footprint 11x8 + 1 mm each side (scan error is +-2% = +-0.9 mm at x=47)
// plate outline etc.: see plate.scad (included at the bottom)
// --- PCB ---
pcb_w = 100; pcb_h = 74; pcb_t = 1.6; screw_d = 2.2;   // outline itself: pcb_outline in pcb.scad
// Plate frame: case back sits on the plate face (z = plate_t above the wall).
block_h = tb_top - plate_t;   // blocks rise 13 mm above the case back
housing_gap = 2;                                         // plug housing between block top and PCB underside (ASSUMED)
pcb_under = block_h + housing_gap;                       // PCB underside above case back face
standoff = pcb_under - back;                             // boss height above the inner back face
blocks = [[-15.7, -13.7, 5], [10.4, -14.5, 3]]; block_y = 10; block_clr = 0.8; // pockets for the blocks
pin_len = housing_gap + 6; pin_d = 1.0;                  // jig pins reach 6 mm into the (assumed) sockets
pcb_holes = [[-30,-33],[30,-33],[-30,28],[14,28]];  // moved off the hooks (old +-48,+-33 sat inside 3 receivers); layout must follow

$fn = 48;

module rrect(w, h, rr, t) {
  linear_extrude(t) offset(rr) offset(-rr) square([w, h], center = true);
}

module vents(n, pitch, len, wdt) {
  for (i = [0:n-1]) translate([(i - (n-1)/2) * pitch, 0, 0]) cube([wdt, len, 50], center = true);
}

module base() {
  difference() {
    union() {
      difference() {
        rrect(W, H, r, depth / 2);
        translate([0, 0, back]) rrect(W - 2*wall, H - 2*wall, r - wall, depth);
      }
      for (p = pcb_holes) translate([p[0], p[1], 0]) cylinder(d = 6, h = back + standoff);
    }
    // pockets through the back for the two terminal blocks
    for (b = blocks) translate([b[0], b[1], 0]) cube([b[2]*pin_pitch + 2*block_clr, block_y + 2*block_clr, 20], center = true);
    // receivers for the plate's 4 hooks
    for (h = hooks) translate([h[0], h[1], 0]) cube([hook_w, hook_h, 20], center = true);
    // PCB screw holes
    for (p = pcb_holes) translate([p[0], p[1], 0]) cylinder(d = screw_d, h = 20);
    // left-wall vents feed room air across the NTC tongue
    translate([-W/2, pcb_sensor[1], depth/4 + back]) rotate([90, 0, 90]) vents(5, 4, 10, 2);
    // snap-fit recesses for the lid
    for (sx = [-1, 1]) translate([sx * (W/2 - wall/2), 0, depth/2 - 3]) cube([wall + 1, 14, 1.6], center = true);
  }
}

module lid() {
  lid_d = depth / 2;
  difference() {
    union() {
      difference() {
        rrect(W, H, r, lid_d);
        rrect(W - 2*wall, H - 2*wall, r - wall, lid_d - 2);
      }
      // snap tongues
      for (sx = [-1, 1]) translate([sx * (W/2 - wall - 0.6), 0, -3]) cube([1.2, 13, 7], center = true);
    }
    translate([-W/2, pcb_sensor[1], 4]) rotate([90, 0, 90]) vents(5, 4, 10, 2);   // sensor vents (left wall), centred on the NTC (RT1)
    translate([30, H/2, 4]) rotate([90, 0, 0]) vents(6, 4, 10, 2);    // exhaust
    // USB cable notch in the right wall at the lid rim, beside the J2 header (bench flashing with the lid on)
    translate([W/2 - wall/2, pcb_usb[1], 0]) cube([3 * wall, pcb_usb[3] + 2, 12], center = true);
    translate(pcb_led) cylinder(d = 3, h = 60, center = true);         // LED light pipe, over D6
    translate(pcb_button) cylinder(d = 2, h = 60, center = true);      // pinhole: RESET SW1
  }
}

// Fit-test jig: latch frame (back plate with hook receivers + block pockets) and a pin carrier bar standing
// where the PCB header will be, with dummy pins that plug the sockets. PRINT UPSIDE DOWN (rim + bar on the bed,
// pins pointing up): no supports. Seat it on the real plate: hooks must enter the receivers and the 8 pins the sockets.
// The jig is exactly the interface the board needs, so if it seats the PCB will.
module jig() {
  gx = (blocks[0][0] + blocks[0][2]*pin_pitch/2 + block_clr + blocks[1][0] - blocks[1][2]*pin_pitch/2 - block_clr) / 2;
  jig_top = pcb_under + 2;
  difference() {
    union() {
      rrect(W, H, r, back);
      linear_extrude(jig_top) difference() { offset(r) offset(-r) square([W, H], center = true);
                                              offset(r - wall) offset(-(r - wall)) square([W - 2*wall, H - 2*wall], center = true); }
      translate([gx, pin_row_y, back]) translate([-1.5, -2.5, 0]) cube([3, 5, pcb_under - back + 2]);   // post to the bar
      translate([pin_row_x, pin_row_y, pcb_under + 1]) cube([pin_pitch * pin_count + 4, 6, 2], center = true); // carrier bar
      for (i = [0:pin_count-1]) if (i != 5)
        translate([pin_row_x + (i - (pin_count-1)/2) * pin_pitch, pin_row_y, pcb_under - pin_len])
          cylinder(d = pin_d, h = pin_len + 0.1, $fn = 24);
    }
    for (h = hooks) translate([h[0], h[1], 0]) cube([hook_w, hook_h, 2*back + 1], center = true);
    for (b = blocks) translate([b[0], b[1], 0]) cube([b[2]*pin_pitch + 2*block_clr, block_y + 2*block_clr, 2*back + 1], center = true);
  }
}

if (part == "base") base();
else if (part == "lid") lid();
else if (part == "jig") jig();
else if (part == "closed") { base(); translate([0, 0, depth / 2]) lid(); }  // as it sits on the wall, back at z=0
else if (part == "assembly") { base(); translate([0, 0, back + standoff]) pcb();
       translate([0, 0, depth + 5]) rotate([180, 0, 0]) translate([0,0,-depth/2]) lid(); }

// Real board from the layout: outline (with the sensor-tongue slot), screw holes, and a box per part at its height.
// The holes must match the case bosses.
assert(len(pcb_layout_holes) == len(pcb_holes) && len([for (h = pcb_holes) if (len([for (g = pcb_layout_holes) if (norm(g - h) < 0.01) 1]) == 1) 1]) == len(pcb_holes),
       "PCB layout holes differ from case pcb_holes");
module pcb() {
  color("seagreen") linear_extrude(pcb_t) difference() {
    polygon(pcb_outline);
    for (p = pcb_layout_holes) translate(p) circle(d = screw_d);
  }
  color("dimgray") for (c = pcb_parts) translate([c[1], c[2], pcb_t + c[5] / 2]) cube([c[3], c[4], c[5]], center = true);
}

// Fit test: wall plate (plate.scad) with the case/jig sitting on the plate face.
module fit_case() {
  translate([0, 0, plate_t]) {
    base();
    translate([0, 0, pcb_under]) pcb();
  }
}
if (part == "fit") { color("silver") plate(); fit_case(); }
// Clash check: each must render EMPTY (openscad reports "Current top level object is empty").
else if (part == "clash_lid") intersection() { translate([0, 0, depth / 2]) lid(); translate([0, 0, pcb_under]) pcb(); }
else if (part == "clash_base") intersection() { base(); translate([0, 0, pcb_under]) pcb(); }
else if (part == "clash_plate") intersection() { plate(); translate([0, 0, plate_t + pcb_under]) pcb(); }
else if (part == "fit_jig") { color("silver") plate(); translate([0, 0, plate_t]) jig(); }
