// Braeburn 2020NC wall plate, from docs/mechanical.md (iPhone scan, +-1-2%).
// Frame: x right, y up, looking at the wall; origin = plate centre; z = 0 is the wall, +z out of the wall.
plate_w = 116.8; plate_h = 81.5; plate_t = 10;          // outline, proud of wall
plate_hooks = [[-47.2, 33.2, 16.5], [31.6, 36.3, 17.8], [-43.7, -32.7, 16.5], [43.4, -33.4, 16.5]]; // x, y, top z (BL/BR height assumed = TL)
plate_hook_w = 11; plate_hook_h = 8;                     // footprint
tb_top = 23;                                             // terminal block top, from wall
tb_pitch = 5.08;
tb_y_extent = 10;                                        // ASSUMED block depth in y (not measured)
tb_blocks = [[-15.7, -13.7, 5], [10.4, -14.5, 3]];       // centre x, centre y, positions
sock_y = -16.5; row_x = -5.0; sock_n = 9;                // socket row; position 6 (index 5) = empty W2 slot
sock_d = 1.6; sock_depth = 6;                            // ASSUMED socket hole
function sock_x(i) = row_x + (i - (sock_n - 1) / 2) * tb_pitch;

module plate() {
  difference() {
    union() {
      translate([0, 0, plate_t / 2]) cube([plate_w, plate_h, plate_t], center = true);
      for (h = plate_hooks) translate([h[0], h[1], h[2] / 2]) cube([plate_hook_w, plate_hook_h, h[2]], center = true);
      for (b = tb_blocks) translate([b[0], b[1], tb_top / 2]) cube([b[2] * tb_pitch, tb_y_extent, tb_top], center = true);
    }
    for (i = [0:sock_n-1]) translate([sock_x(i), sock_y, tb_top - sock_depth]) cylinder(d = sock_d, h = sock_depth + 1, $fn = 24);
  }
}
if (is_undef(plate_no_render) && (is_undef(part) || part == "plate")) plate();
