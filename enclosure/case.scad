// Thermostat v1 case: clicks onto the existing Braeburn 2020NC wall plate.
// All dimensions in mm. Values marked MEASURE come from AAA photogrammetry
// (issues #8, #9) and must be confirmed by the fit-test jig before ordering.

part = "assembly"; // "base" | "lid" | "jig" | "closed" | "assembly"

// --- Outer body: matches the 2020NC footprint (Braeburn spec 120 x 92 mm) ---
W = 120; H = 92;
depth = 22;          // thinner than the 35 mm original: no batteries, no screen
wall = 2.0; back = 2.5; r = 6;

// --- Pin row (MEASURE #8): 9 positions C B O W2 W1 G Y1 Rc Rh ---
pin_pitch = 5.5;     // 5.5 +/- 0.3 from photos; replace with ruler value
pin_count = 9;
pin_row_y = -24;     // row centre below body centre (MEASURE)
pin_slot_h = 4;

// --- Plate hooks the body latches onto (MEASURE #9) ---
hook_dx = 84;  hook_dy = 64;   // hook centre spacing
hook_w = 9;    hook_h = 7;     // receiver pocket size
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
    translate([0, pin_row_y, 0]) cube([pin_pitch * pin_count + 2, pin_slot_h, 20], center = true);
    // receivers for the plate's 4 hooks
    for (sx = [-1, 1], sy = [-1, 1])
      translate([sx * hook_dx / 2, sy * hook_dy / 2, 0]) cube([hook_w, hook_h, 20], center = true);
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
    for (sx = [-1, 1], sy = [-1, 1])
      translate([sx * hook_dx / 2, sy * hook_dy / 2, 0]) cube([hook_w, hook_h, 20], center = true);
    for (i = [0:pin_count-1])
      translate([(i - (pin_count-1)/2) * pin_pitch, pin_row_y, 0]) cylinder(d = 1.2, h = 20, center = true);
  }
}

if (part == "base") base();
else if (part == "lid") lid();
else if (part == "jig") jig();
else if (part == "closed") { base(); translate([0, 0, depth / 2]) lid(); }  // as it sits on the wall, back at z=0
else { base(); color("seagreen") translate([0, 0, back + standoff]) cube([pcb_w, pcb_h, pcb_t], center = true);
       translate([0, 0, depth + 5]) rotate([180, 0, 0]) translate([0,0,-depth/2]) lid(); }
