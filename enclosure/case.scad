// Thermostat v1 case: clicks onto the existing Braeburn 2020NC wall plate.
// All dimensions in mm. Values marked MEASURE come from AAA photogrammetry
// (issues #8, #9) and must be confirmed by the fit-test jig before ordering.

part = "assembly"; // "base" | "lid" | "jig" | "closed" | "assembly"

// --- Outer body: matches the 2020NC footprint (Braeburn spec 120 x 92 mm) ---
W = 120; H = 92;
depth = 22;          // thinner than the 35 mm original: no batteries, no screen
wall = 2.0; back = 2.5; r = 6;

// --- Pin row: 9 positions, Rh Rc Y1 G W1 (W2 gap) O B C, left to right on the plate ---
pin_pitch = 5.08;    // scan: 40.75 mm over 8 pitches = 5.09; standard 0.2" pluggable pitch
pin_count = 9;
pin_row_x = -5.0;    // row centre (scan)
pin_row_y = -16.5;   // socket-opening row (scan)
pin_slot_h = 4;

// --- Plate hooks the body latches onto (scan). Not symmetric: the top pair sits left. ---
hooks = [[-47.2, 33.2], [31.6, 36.3], [-43.7, -32.7], [43.4, -33.4]];  // TL TR BL BR
hook_w = 12;   hook_h = 9;     // receiver pocket, scan footprint 11x8 mm + clearance
plate_w = 116.8; plate_h = 81.5; // existing plate outline (scan); the body must cover it
// --- PCB ---
pcb_w = 104; pcb_h = 74; pcb_t = 1.6; standoff = 4; screw_d = 2.2;
pcb_holes = [[-48,-33],[48,-33],[-48,33],[48,33]];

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
    // pin row window through the back
    translate([pin_row_x, pin_row_y, 0]) cube([pin_pitch * pin_count + 2, pin_slot_h, 20], center = true);
    // receivers for the plate's 4 hooks
    for (h = hooks) translate([h[0], h[1], 0]) cube([hook_w, hook_h, 20], center = true);
    // PCB screw holes
    for (p = pcb_holes) translate([p[0], p[1], 0]) cylinder(d = screw_d, h = 20);
    // bottom-edge vents feed cool air across the sensor tongue
    translate([30, -H/2, depth/4 + back]) rotate([90, 0, 0]) vents(6, 4, 10, 2);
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
    translate([30, -H/2, 4]) rotate([90, 0, 0]) vents(6, 4, 10, 2);   // sensor vents
    translate([30, H/2, 4]) rotate([90, 0, 0]) vents(6, 4, 10, 2);    // exhaust
    translate([0, 30, 0]) cylinder(d = 3, h = 60, center = true);      // LED light pipe
    translate([0, -30, 0]) cylinder(d = 2, h = 60, center = true);     // pinhole: commission/reset button
  }
}

// Fit-test jig: back plate with hook receivers + pin dummy holes only. Print this first.
module jig() {
  difference() {
    rrect(W, H, r, back);
    for (h = hooks) translate([h[0], h[1], 0]) cube([hook_w, hook_h, 20], center = true);
    for (i = [0:pin_count-1])
      translate([pin_row_x + (i - (pin_count-1)/2) * pin_pitch, pin_row_y, 0]) cylinder(d = 1.2, h = 20, center = true);
  }
}

if (part == "base") base();
else if (part == "lid") lid();
else if (part == "jig") jig();
else if (part == "closed") { base(); translate([0, 0, depth / 2]) lid(); }  // as it sits on the wall, back at z=0
else { base(); color("seagreen") translate([0, 0, back + standoff]) cube([pcb_w, pcb_h, pcb_t], center = true);
       translate([0, 0, depth + 5]) rotate([180, 0, 0]) translate([0,0,-depth/2]) lid(); }
