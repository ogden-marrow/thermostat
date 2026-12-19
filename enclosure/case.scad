// Rev D body (pebble): one printed shell that snaps over the wall plate (plate.scad) and the board screwed to it.
// Squircle footprint, deep front roundover, and a dead front: the display and status LED shine through a thin
// skin of white plastic, so the face is blank when they are off. The only hole in the face is the reset pinhole;
// the NTC breathes through slots in the left and end walls. All dimensions in mm, same frame as plate.scad (z = 0 is the wall).

include <plate.scad>   // plate(), plate_w/h/t, board_gap, snap_*
include <pcb.scad>     // real board: pcb_outline, pcb_layout_holes, pcb_parts, pcb_led/button/sensor/display (generated)

finish = "print";  // "print": one printed shell, dead front | "cnc": milled 6061 aluminium (or walnut) unibody
                   // with a flush frosted-acrylic lens and magnet retention
part = "assembly"; // "body" | "plate" | "closed" | "assembly" | "fit" | "clash_body" | "clash_plate" | "clash_shell"

W = 122; H = 116; sq_n = 4.5;      // outer footprint: superellipse |x/a|^n + |y/b|^n = 1
wall = 2.0; skin = 2.0;            // side walls, front skin
rf = 9.0;                          // front edge roundover
taper = 3.0;                       // side walls lean in by this much from the wall to the front face
fit_clr = 1.0;
snap_clr = 0.3;                    // plate side to collar
collar_h = plate_t + 3;            // collar height off the wall (covers the snap ribs)                     // plate to body inner wall, each side
pcb_t = 1.6; screw_d = 2.2;
pcb_z = plate_t + board_gap;       // PCB underside above the wall
tallest = max([for (c = pcb_parts) c[5]]);
inner_z = pcb_z + pcb_t + tallest + 1.0;   // 1 mm over the tallest part (the screw terminals)
D = inner_z + skin;                // overall depth off the wall
assert(W - 2 * wall >= plate_w + 2 * fit_clr - 0.01 && H - 2 * wall >= plate_h + 2 * fit_clr - 0.01, "plate does not fit the body");

// dead front: over the digits and the LED the skin thins to `veil` (white PLA/PETG at 0.6 mm passes LED light)
win_w = 21; win_h = 11; veil = 0.6;
lens = [30, 28, 1.0];              // cnc: frosted acrylic lens over display + LED (w, h, thickness), centre below
lens_c = [pcb_display[0], (pcb_display[1] + pcb_led[1]) / 2 + 1];
mag = [6.2, 2.2]; mag_pos = [[-40, 43], [40, 43], [-40, -43], [40, -43]];   // 6 x 2 mm N52 discs, body posts + plate
led_d = 2.4; pin_d = 1.6;          // light pipe bore, reset pinhole (a paperclip)

$fn = 48;

module rr(w, h, r) { offset(r) offset(-r) square([w, h], center = true); }
module squircle(w, h, n = sq_n, steps = 120) polygon([for (i = [0:steps - 1]) let(a = 360 * i / steps, c = cos(a), s = sin(a))
  [w / 2 * sign(c) * pow(abs(c), 2 / n), h / 2 * sign(s) * pow(abs(s), 2 / n)]]);

// soft pebble: tapered sides, rounded front edge (stacked hull layers)
function inset(z) = taper * z / D;
module slab(z, extra) { translate([0, 0, z]) linear_extrude(0.01) offset(-(inset(z) + extra)) squircle(W, H); }
module shell_solid() {
  hull() {
    slab(0, 0);
    for (k = [0:15]) let(a = k * 6) slab(D - rf + rf * sin(a), rf * (1 - cos(a)));
  }
}
module cavity() {
  hull() {
    translate([0, 0, -1]) linear_extrude(1.01) offset(-wall) squircle(W, H);
    slab(inner_z, wall + (inset(D) - inset(inner_z)) + rf / 2);
  }
}

module tube(p, bore, z0) {  // from the skin down to z0: light pipe / pinhole guide
  translate([p[0], p[1], z0]) difference() {
    cylinder(d = bore + 2.4, h = inner_z - z0 + 0.01);
    translate([0, 0, -1]) cylinder(d = bore, h = 50);
  }
}

function part_top(ref) = pcb_z + pcb_t + [for (c = pcb_parts) if (c[0] == ref) c[5]][0];

module body() {
  dz = part_top("DS1");                        // display top
  difference() {
    union() {
      difference() {
        shell_solid();
        cavity();
      }
      // display shroud: a light-tight frame from the skin down to just above the display face
      translate([pcb_display[0], pcb_display[1], dz + 0.4]) linear_extrude(inner_z - dz - 0.4 + 0.01)
        difference() { square([win_w + 4, win_h + 4], center = true); square([win_w, win_h], center = true); }
      // collar: the squircle is larger than the plate, so a rim inside the back edge hugs the plate's sides and
      // carries the snap grooves
      linear_extrude(collar_h) difference() { offset(-wall / 2) squircle(W, H); rr(plate_w + 2 * snap_clr, plate_h + 2 * snap_clr, plate_r + snap_clr); }
      tube(pcb_led, led_d, part_top("D6") + 0.6);
      tube(pcb_button, pin_d, part_top("SW1") + 0.6);
      // cnc: four posts milled from the solid reach the plate face and hold magnets
      if (finish == "cnc") for (m = mag_pos) translate([m[0], m[1], plate_t + 0.3]) cylinder(d = mag[0] + 2.4, h = inner_z - plate_t);
    }
    if (finish == "print") {
      // dead front: pockets from inside leave a `veil` of skin over the digits and the LED
      translate([pcb_display[0], pcb_display[1], inner_z - 1]) linear_extrude(D - veil - inner_z + 1) square([win_w, win_h], center = true);
      translate([pcb_led[0], pcb_led[1], inner_z - 1]) cylinder(d = led_d, h = D - veil - inner_z + 1);
    } else {
      // metal passes no light: windows through the skin, and a pocket for a flush frosted lens over both
      translate([pcb_display[0], pcb_display[1], inner_z - 1]) linear_extrude(skin + 2) square([win_w, win_h], center = true);
      translate([pcb_led[0], pcb_led[1], inner_z - 1]) cylinder(d = led_d, h = skin + 2);
      translate([lens_c[0], lens_c[1], D - lens[2]]) linear_extrude(lens[2] + 1) rr(lens[0], lens[1], 4);
      for (m = mag_pos) translate([m[0], m[1], plate_t + 0.3 - 0.01]) cylinder(d = mag[0], h = mag[1]);
    }
    translate([pcb_button[0], pcb_button[1], inner_z - 1]) cylinder(d = pin_d, h = skin + 2);
    // sensor breathing: slots in the left wall beside the NTC tongue, plus intake (bottom) and exhaust (top) slots
    // in the left part of the end walls, so room air rises past the NTC and not past the board. None in the face.
    for (i = [0:4]) translate([-W / 2, pcb_sensor[1] - 8 + i * 4, pcb_z + 4]) cube([4 * wall + 8, 1.6, 8], center = true);
    for (sy = [-1, 1], i = [0:3]) translate([-W / 2 + 18 + i * 5, sy * H / 2, pcb_z + 2])
      cube([1.6, 4 * wall + 6, 8], center = true);
    // snap grooves for the plate ribs
    for (sx = [-1, 1]) translate([sx * plate_w / 2, 0, snap_z]) rotate([90, 0, 0])
      cylinder(r = snap_h + 0.25, h = snap_len + 2, center = true, $fn = 16);
    // pry notch (bottom wall, back rim): a coin or screwdriver releases the snaps
    translate([0, -H / 2, 0]) cube([10, 3 * wall, 3], center = true);
  }
}

module pcb() {
  color("darkgreen") linear_extrude(pcb_t) difference() {
    polygon(pcb_outline);
    for (p = pcb_layout_holes) translate(p) circle(d = screw_d);
  }
  color("dimgray") for (c = pcb_parts) translate([c[1], c[2], pcb_t + c[5] / 2]) cube([c[3], c[4], c[5]], center = true);
}

// The plate's bosses must sit under the board's holes.
assert(len(pcb_layout_holes) == 4, "expected four PCB mounting holes");

module board_on_plate() { translate([0, 0, pcb_z]) pcb(); }

if (part == "body") body();
else if (part == "plate") plate(pcb_layout_holes);
else if (part == "closed") { color("silver") plate(pcb_layout_holes); body(); }
else if (part == "assembly") { color("silver") plate(pcb_layout_holes); board_on_plate();
                               translate([0, 0, D + 25]) body(); }
else if (part == "fit") { color("silver") plate(pcb_layout_holes); board_on_plate(); %body(); }
// Clash checks: each must render EMPTY (openscad: "Current top level object is empty").
else if (part == "clash_body") intersection() { body(); board_on_plate(); }
else if (part == "clash_plate") intersection() { plate(pcb_layout_holes); translate([0, 0, pcb_z + 0.01]) pcb(); }
else if (part == "clash_shell") intersection() { body(); difference() { plate(pcb_layout_holes);
  for (sx = [-1, 1]) translate([sx * plate_w / 2, 0, snap_z]) rotate([90, 0, 0]) cylinder(r = snap_h + 0.01, h = snap_len + 0.1, center = true, $fn = 16); } }
