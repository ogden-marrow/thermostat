// Rev D wall plate (printed). Screws to the wall through long slots, so it lines up with whatever is there:
// the old thermostat's anchors, a single-gang box (83.3 mm screw pitch, vertical), or fresh anchors anywhere
// along the slots. The board screws onto its four bosses; the body snaps over it.
// Frame: x right, y up, looking at the wall; origin = plate centre; z = 0 is the wall, +z out of the wall.

plate_w = 104; plate_h = 96; plate_t = 3; plate_r = 10;
board_gap = 7;                         // plate face to PCB underside: room for the wires to run behind the board
boss_d = 6; boss_pilot = 1.8;          // M2 self-tapping screws (2.2 mm PCB holes)

// Screw slots, [x0, y0, x1, y1] centre-line ends. #6/#8 wood or drywall-anchor screws (shank <= 4.2 mm, head <= 8.5).
slot_w = 4.5; slot_head = 9; slot_head_depth = 1.2;  // shallow counterbore so pan heads sit low
plate_slots = [
  [0, 29, 0, 42.5], [0, -29, 0, -42.5],              // vertical: single-gang box (+-41.65) and most old plates
  [26, 0, 46, 0], [-26, 0, -46, 0],                   // horizontal: anchors 52 ... 92 mm apart
];
// Wire pass-through behind the board (the wires then run down behind the board, round its bottom edge and up into
// the terminals, which face the bottom edge).
wire_hole = [0, -3, 36, 34];           // centre x, y, w, h

// Strain relief: a zip-tie post below the board's bottom-left edge, centred under the push-in terminal. The bundle comes out of the
// wall hole, runs down behind the board, is tied here, then fans out up into the terminal (wires enter level with the board).
tie_pos = [-24.5, -42.5]; tie_post = [5, 6, 5]; tie_tunnel = [7, 3.2, 1.6];   // post x, y, height; tunnel for a 2.5 mm tie

// Snap: a rib on each side edge of the plate catches a groove inside the body's side walls.
snap_len = 30; snap_h = 1.4; snap_z = 1.5;

module _slot(s, w, h) {
  hull() for (e = [[s[0], s[1]], [s[2], s[3]]]) translate([e[0], e[1], 0]) cylinder(d = w, h = h, $fn = 32);
}

module plate(holes = [[-44, -33], [-44, 33], [44, -33], [44, 33]]) {
  difference() {
    union() {
      linear_extrude(plate_t) offset(plate_r) offset(-plate_r) square([plate_w, plate_h], center = true);
      for (h = holes) translate([h[0], h[1], 0]) cylinder(d = boss_d, h = plate_t + board_gap, $fn = 32);
      for (sx = [-1, 1]) translate([sx * plate_w / 2, 0, snap_z]) rotate([90, 0, 0])
        cylinder(r = snap_h, h = snap_len, center = true, $fn = 16);
      translate([tie_pos[0], tie_pos[1], plate_t + tie_post[2] / 2]) cube(tie_post, center = true);
    }
    translate([tie_pos[0], tie_pos[1], plate_t + tie_post[2] / 2 - 0.5]) cube(tie_tunnel, center = true);
    for (s = plate_slots) {
      translate([0, 0, -1]) _slot(s, slot_w, plate_t + 2);
      translate([0, 0, plate_t - slot_head_depth]) _slot(s, slot_head, slot_head_depth + 1);
    }
    translate([wire_hole[0], wire_hole[1], -1]) linear_extrude(plate_t + 2)
      offset(4) offset(-4) square([wire_hole[2], wire_hole[3]], center = true);
    for (h = holes) translate([h[0], h[1], plate_t]) cylinder(d = boss_pilot, h = board_gap + 1, $fn = 16);
    // magnet pockets for the CNC body (6 x 2 mm discs); unused by the printed body
    for (m = [[-40, 43], [40, 43], [-40, -43], [40, -43]]) translate([m[0], m[1], plate_t - 2.2]) cylinder(d = 6.2, h = 3, $fn = 32);
  }
}
if (is_undef(plate_no_render) && (is_undef(part) || part == "plate")) plate();
