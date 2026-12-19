include <../case.scad>
t = 1; temp = 72; lit = 1; col = "chalk"; wallc = "light";
pal = [["chalk",[0.95,0.94,0.91]],["sage",[0.63,0.70,0.62]],["clay",[0.80,0.58,0.47]],["fog",[0.70,0.73,0.76]],
       ["ink",[0.17,0.18,0.20]],["silver",[0.80,0.81,0.83]],["graphite",[0.32,0.33,0.35]],["walnut",[0.40,0.25,0.15]]];
function pc(n) = [for (p = pal) if (p[0] == n) p[1]][0];
e = 1 - t; ease = e*e*(3-2*e);
segs = [[1,1,1,1,1,1,0],[0,1,1,0,0,0,0],[1,1,0,1,1,0,1],[1,1,1,1,0,0,1],[0,1,1,0,0,1,1],
        [1,0,1,1,0,1,1],[1,0,1,1,1,1,1],[1,1,1,0,0,0,0],[1,1,1,1,1,1,1],[1,1,1,1,0,1,1]];
module digit(n, w=4.4, h=8.4, s=1.0) { g = segs[n];
  pos = [[0,h/2,0],[w/2,h/4,90],[w/2,-h/4,90],[0,-h/2,0],[-w/2,-h/4,90],[-w/2,h/4,90],[0,0,0]];
  for (i=[0:6]) if (g[i]==1) translate([pos[i][0],pos[i][1]]) rotate(pos[i][2]) offset(0.3) offset(-0.3)
    square([pos[i][2]==0 ? w-s*0.6 : h/2-s*0.6, s], center=true); }
module readout() {
  if (finish == "cnc") color([0.07,0.07,0.08]) translate([lens_c[0], lens_c[1], D-1]) linear_extrude(1.0) rr(lens[0]-0.1, lens[1]-0.1, 4);
  if (lit > 0) {
    translate([pcb_display[0], pcb_display[1], D+0.02]) color([1,0.42,0.2]*lit + [0.95,0.94,0.91]*(1-lit)) linear_extrude(0.1) {
      translate([-6.6,0]) digit(floor(temp/10)); translate([1.0,0]) digit(temp%10);
      translate([6.6,3.4]) difference(){circle(d=2.4,$fn=24);circle(d=1.2,$fn=24);} }
    color([0.35,0.95,0.6]*lit + [0.95,0.94,0.91]*(1-lit)) translate([pcb_led[0], pcb_led[1], D+0.02]) cylinder(d=2, h=0.1, $fn=24);
  }
}
color(wallc == "dark" ? [0.11,0.11,0.12] : [0.89,0.87,0.84]) translate([0,0,-3]) cube([1200,1200,6], center=true);
color([0.78,0.79,0.80]) plate(pcb_layout_holes);
translate([0,0,ease*45]) board_on_plate();
translate([0,0,ease*110]) { color(pc(col)) body(); if (t > 0.99) readout(); }
