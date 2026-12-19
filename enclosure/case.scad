// Rev D body: one printed shell that snaps over the wall plate (plate.scad) and the board screwed to it.
// Minimal front: display window (optional smoked insert), status-LED light pipe, reset pinhole, sensor grille
// over the NTC. All dimensions in mm, same frame as plate.scad (z = 0 is the wall).

include <plate.scad>   // plate(), plate_w/h/t, board_gap, snap_*
include <pcb.scad>     // real board: pcb_outline, pcb_layout_holes, pcb_parts, pcb_led/button/sensor/display (generated)

part = "assembly"; // "body" | "plate" | "closed" | "assembly" | "fit" | "clash_body" | "clash_plate" | "clash_shell"

W = 110; H = 102; R = 14;          // outer footprint; corners echo the plate's
wall = 2.0; skin = 2.0;            // side walls, front skin
rf = 4.0;                          // front edge roundover
taper = 1.5;                       // side walls lean in by this much from the wall to the front face
fit_clr = 1.0;                     // plate to body inner wall, each side
pcb_t = 1.6; screw_d = 2.2;
pcb_z = plate_t + board_gap;       // PCB underside above the wall
tallest = max([for (c = pcb_parts) c[5]]);
inner_z = pcb_z + pcb_t + tallest + 1.0;   // 1 mm over the tallest part (the screw terminals)
D = inner_z + skin;                // overall depth off the wall
assert(W - 2 * wall >= plate_w + 2 * fit_clr - 0.01 && H - 2 * wall >= plate_h + 2 * fit_clr - 0.01, "plate does not fit the body");

// display window: digit area of the FJ3361AH plus margin; the insert (1 mm smoked acrylic/PETG, optional) sits in a recess
win_w = 21; win_h = 11; insert_w = 27; insert_h = 17; insert_t = 1.0;
led_d = 2.4; pin_d = 1.6;          // light pipe bore, reset pinhole (a paperclip)

$fn = 48;

module rr(w, h, r) { offset(r) offset(-r) square([w, h], center = true); }

// soft pebble: tapered sides, rounded front edge (stacked hull layers)
function inset(z) = taper * z / D;
module slab(z, extra) { translate([0, 0, z]) linear_extrude(0.01) let(i = inset(z) + extra) rr(W - 2 * i, H - 2 * i, R - i); }
module shell_solid() {
  hull() {
    slab(0, 0);
    for (k = [0:6]) let(a = k * 15) slab(D - rf + rf * sin(a), rf * (1 - cos(a)));
  }
}
module cavity() {
  hull() {
    translate([0, 0, -1]) linear_extrude(1.01) rr(W - 2 * wall, H - 2 * wall, R - wall);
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
      tube(pcb_led, led_d, part_top("D6") + 0.6);
      tube(pcb_button, pin_d, part_top("SW1") + 0.6);
    }
    // display window + insert recess
    translate([pcb_display[0], pcb_display[1], inner_z - 1]) linear_extrude(skin + 2) square([win_w, win_h], center = true);
    translate([pcb_display[0], pcb_display[1], D - insert_t]) linear_extrude(insert_t + 1) rr(insert_w, insert_h, 1.5);
    translate([pcb_led[0], pcb_led[1], inner_z - 1]) cylinder(d = led_d, h = skin + 2);
    translate([pcb_button[0], pcb_button[1], inner_z - 1]) cylinder(d = pin_d, h = skin + 2);
    // sensor grille: five vertical slots in the front over the NTC tongue, plus intake (bottom) and exhaust (top)
    // slots in the left part of the end walls, so room air rises past the NTC and not past the board
    for (i = [0:4]) translate([pcb_sensor[0] + 2 + (i - 2) * 3.2, pcb_sensor[1], inner_z - 1])
      linear_extrude(skin + 2) rr(1.6, 22, 0.7);
    for (sy = [-1, 1], i = [0:3]) translate([-W / 2 + 12 + i * 5, sy * H / 2, pcb_z + 2])
      cube([2, 3 * wall, 10], center = true);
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
