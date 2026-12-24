// E-ink picture frame: Inspire Milo 13x18, Waveshare 7.3" (F), Lyra Zero W + HAT.
//
// Axes: seen from the BACK of the frame. x to the right, y up, z towards the back.
// x = y = 0 is the centre of the frame, z = 0 is the face of the mat that touches the glass.
//
// Print a part:   openscad -D 'view="carrier"' -o carrier.stl eink_frame.scad
// See it online: python3 viewer_links.py prints one link per view.
// "none" draws nothing: for a file that includes this one.

/* [View] */
// What to show
view = "simple_exploded"; // [simple_exploded:Original back - exploded, simple:Original back - assembled, exploded:Printed back - exploded, open:Printed back - open, wall:Printed back - closed, wood:Wooden back - exploded, desk:Desk cradle, carrier:Part - carrier plate, carrier_rim:Part - carrier rim, cover:Part - cover, spacer:Part - spacers, wood_ring:Part - wooden ring, wood_back:Part - wooden back, cradle_side:Part - cradle side, none:Nothing]

/* [Measures and sizes] */
// ---- MEASURE THESE on the real parts, then print ------------------------

depth_behind   = 22.5;  // glass side of the mat -> back edge of the frame. Photo: 22.5 +/- 3.5
rebate_w       = 181;   // hollow behind the front lip, long side.  Label: 180 insert
rebate_h       = 131;   // same, short side.                       Label: 130 insert
mat_t          = 1.5;   // thickness of the mat
board_gap      = 9.4;   // free space between the two boards.      Photo: 9.4 +/- 1.5
hat_connector  = 6.0;   // height of the white 8-pin connector over the HAT
pin_tails      = 4.0;   // room under the Zero W for solder tails and chips

// ---- Known from the drawings --------------------------------------------

frame_w = 200; frame_h = 150; frame_front = 7.5;
open_w = 170.5; open_h = 121.5;
glass_t = 2;
panel_w = 170.2; panel_h = 111.2; panel_t = 0.9;
active_w = 160; active_h = 96;
border_top = 4.7;                 // the bottom border, 10.5, follows
board_w = 65; zero_h = 30; hat_h = 30.5; zero_t = 1.2; hat_t = 1.6;

// ---- Design choices ------------------------------------------------------

fit      = 0.8;    // total play of the carrier in the hollow
foam     = 0.5;    // thin double-sided foam tape behind the panel
plate    = 2.5;    // carrier plate
floor_t  = 2;      // cover floor
clear    = 0.5;    // air above the tallest connector
rim      = 12;     // width of the cover rim, screwed on the frame
wood_back_t = 3;   // plywood back, wooden version
tilt     = 15;     // desk cradle, degrees
cradle_t = 12;     // thickness of the two cradle sides
screw_dx = 38;     // screws of the long sides, clear of the cable slot at x = 60
board_y  = 32;     // centre of the boards
usb_x    = 21.7;   // centre of PWR & OTG

// ---- Derived -------------------------------------------------------------

z_rim    = mat_t;
z_plate  = z_rim + panel_t + foam;
z_top    = z_plate + plate;
z_zero   = z_top + pin_tails;
z_hat    = z_zero + zero_t + board_gap;
z_end    = z_hat + hat_t + hat_connector;
extra    = max(4, ceil(z_end + clear - depth_behind + floor_t)); // cover thickness
glass_y  = active_h/2 + border_top - panel_h/2;  // centre of the panel, picture centred
cover_w  = frame_w - 2; cover_h = frame_h - 2;
screw_x  = frame_w/2 - 4.7; screw_y = frame_h/2 - 4.7;

echo(str("inside height needed  = ", z_end + clear, " mm"));
echo(str("back sticks out by    = ", extra, " mm"));
echo(str("post length           = ", depth_behind + extra - floor_t - z_top - 0.5, " mm"));

$fn = 40;

module rbox(w, h, t, r = 2) { linear_extrude(t) offset(r) square([w - 2*r, h - 2*r], center = true); }
module at4(x, y) { for (i = [-1, 1], j = [-1, 1]) translate([i*x, j*y, 0]) children(); }

/* ===== Printed parts ===== */

// Holds the panel on its front and the boards on its back. Two flat prints, glued:
// carrier_plate and carrier_rim. In one piece, the pocket would be a 170 mm bridge.
module carrier_plate() intersection() { carrier(); translate([-200, -200, z_plate]) cube([400, 400, 50]); }
module carrier_rim() translate([0, 0, z_rim]) linear_extrude(z_plate - z_rim) projection(cut = true) translate([0, 0, -(z_rim + z_plate)/2]) carrier();
module carrier() {
    w = rebate_w - fit; h = rebate_h - fit;
    difference() {
        union() {
            translate([0, 0, z_rim]) rbox(w, h, z_top - z_rim, 1);
            translate([0, board_y, z_top - 1]) at4(29, 11.5) cylinder(d = 6, h = pin_tails + 1);
            // anchor for the cable tie that holds the USB cable
            translate([46, -44, z_top - 1]) cube([12, 8, 6]);
        }
        // pocket of the panel, 0.4 mm of play around the glass
        translate([-panel_w/2 - 0.4, glass_y - panel_h/2 - 0.4, z_rim - 1])
            cube([panel_w + 0.8, panel_h + 0.8, z_plate - z_rim + 1]);
        // way for the orange flat cable, around the bottom edge
        translate([-15, -h/2 - 1, z_rim - 1])
            cube([30, h/2 + 1 + glass_y - panel_h/2 + 2.5, 20]);
        // self-tapping holes for M2.5, not reaching the panel
        translate([0, board_y, z_plate + 0.8]) at4(29, 11.5) cylinder(d = 2.1, h = 20);
        translate([40, -42, z_top + 0.6]) cube([24, 4, 2]);
    }
}

module keyhole() { cylinder(d = 8.5, h = 20, center = true); hull() { cylinder(d = 4.2, h = 20, center = true); translate([0, 9, 0]) cylinder(d = 4.2, h = 20, center = true); } }

module cover() {
    zb = depth_behind;
    difference() {
        union() {
            translate([0, 0, zb]) difference() {
                rbox(cover_w, cover_h, extra, 2);
                translate([0, 0, -1]) rbox(cover_w - 2*rim, cover_h - 2*rim, extra - floor_t + 1, 2);
            }
            // posts that press the carrier against the mat and the glass
            at4(80, 54) translate([-4, -4, z_top + 0.5]) cube([8, 8, zb + extra - floor_t - z_top]);
        }
        // screws to the frame, countersunk
        for (x = [-1, 1]) for (y = [-45, 45]) translate([x*screw_x, y, zb - 1]) screw_hole();
        for (y = [-1, 1]) for (x = [-screw_dx, screw_dx]) translate([x, y*screw_y, zb - 1]) screw_hole();
        // USB cable exit
        translate([57, -cover_h/2 - 1, zb - 1]) cube([6, rim + 2, 6]);
        // air
        for (x = [-24:8:24]) translate([x - 1.5, 8, zb]) cube([3, 46, extra + 1]);
        for (x = [-60, 60]) translate([x, 40, zb + extra]) keyhole();                 // landscape
        for (y = [-30, 14]) translate([60, y, zb + extra]) rotate(-90) keyhole();     // portrait
    }
}
module screw_hole() { cylinder(d = 3, h = extra + 2); translate([0, 0, extra - 0.6]) cylinder(d1 = 3, d2 = 6.2, h = 1.7); }

module spacer() { difference() { cylinder(d = 5.5, h = board_gap); translate([0, 0, -1]) cylinder(d = 2.8, h = 30); } }

/* ===== Wooden parts ===== */
ring_t = extra - floor_t;
module wood_ring() translate([0, 0, depth_behind]) difference() {
    rbox(frame_w, frame_h, ring_t, 0.01);
    translate([0, 0, -1]) rbox(frame_w - 24, frame_h - 24, ring_t + 2, 0.01);
    translate([57, -frame_h/2 - 1, -1]) cube([6, 14, 6]);
    wood_holes();
}
module wood_holes() {
    for (x = [-1, 1]) for (y = [-45, 45]) translate([x*screw_x, y, -1]) cylinder(d = 3, h = 40);
    for (y = [-1, 1]) for (x = [-screw_dx, screw_dx]) translate([x, y*screw_y, -1]) cylinder(d = 3, h = 40);
}
module wood_back() translate([0, 0, depth_behind + ring_t]) difference() {
    rbox(frame_w, frame_h, wood_back_t, 0.01);
    wood_holes();
    for (x = [-24:8:24]) translate([x - 1.5, 8, -1]) cube([3, 46, 9]);
    for (x = [-60, 60]) translate([x, 40, 0]) keyhole();
}
// Desk cradle, plywood or printed: two sides like this one, joined by two 8 mm dowels.
// Profile: horizontal axis = towards the back, vertical axis = up.
module cradle_profile() {
    t = frame_front + depth_behind + ring_t + wood_back_t + 1;   // slot, fits both versions
    c = [54, 14];                                                // back bottom corner of the frame
    u = [sin(tilt), cos(tilt)]; v = [-cos(tilt), sin(tilt)];     // up the back, towards the front
    f = c + t*v;
    difference() {
        polygon([[0, 0], [105, 0], [105, 8], c + 50*u + [9, 0], c + 50*u, c, f, f + 8*u, f + 8*u + 7*v, [0, 14]]);
        for (x = [24, 90]) translate([x, 9 - (x > 50 ? 1.5 : 0)]) circle(d = 8);
    }
}
module cradle_side() linear_extrude(cradle_t) cradle_profile();
// blocks glued under the plywood, same job as the posts of the printed cover
module wood_posts() at4(80, 54) translate([-4, -4, z_top + 0.5]) cube([8, 8, depth_behind + ring_t - z_top - 0.5]);

/* ===== Existing parts, for the views ===== */
oak = [0.74, 0.60, 0.44]; pcb = [0.05, 0.22, 0.42]; blk = [0.13, 0.13, 0.15]; ivory = [0.92, 0.90, 0.82];

module frame() color(oak) difference() {
    translate([0, 0, -frame_front]) rbox(frame_w, frame_h, frame_front + depth_behind, 0.01);
    translate([0, 0, -20]) rbox(open_w, open_h, 80, 0.01);
    translate([0, 0, -glass_t]) rbox(rebate_w, rebate_h, 80, 0.01);
}
module front_glass() color([0.7, 0.88, 0.95, 0.45]) translate([0, 0, -glass_t]) rbox(180, 130, glass_t, 0.01);
module mat() color("white") difference() {
    rbox(180, 130, mat_t, 0.01);
    translate([0, 0, -1]) rbox(active_w - 1, active_h - 1, 9, 0.01);
}
module panel() {
    translate([0, glass_y, z_rim]) color([0.80, 0.82, 0.80]) rbox(panel_w, panel_h, panel_t, 0.01);
    translate([-active_w/2, -active_h/2, z_rim - 0.05]) color([0.55, 0.65, 0.6]) cube([active_w, active_h, 0.1]);
}
module fpc() color([0.85, 0.45, 0.12]) {
    y = glass_y - panel_h/2;
    translate([-12.75, y - 2, z_rim + 0.4]) cube([25.5, 3, 0.3]);
    translate([-12.75, y - 2, z_rim + 0.4]) cube([25.5, 0.3, z_top - z_rim + 1]);
    translate([-12.75, y - 2, z_top + 1.4]) cube([25.5, 17, 0.3]);
}
module adapter() translate([0, -34, z_top + 0.6]) {
    color(pcb) difference() { rbox(45, 21, 1.2, 3); translate([0, 0, -1]) at4(19, 7) cylinder(d = 3, h = 9); }
    color(ivory) for (y = [-8, 8]) translate([-14.5, y - 2.5, 1.2]) cube([29, 5, 2]);
}
module ffc() color([0.93, 0.95, 1]) {
    // loose Z fold between the adapter and the HAT
    pts = [[-24, z_top + 3], [9, z_top + 4], [11, z_top + 6], [9, z_top + 8], [-36, z_top + 9], [-38, z_top + 11], [-36, z_top + 13], [6, z_hat + 1], [19, z_hat + hat_t + 1]];
    for (i = [0:len(pts) - 2]) hull() for (p = [pts[i], pts[i + 1]]) translate([-12.75, p[0], p[1]]) cube([25.5, 0.3, 0.3]);
}
module boards(spacers = true) translate([0, board_y, 0]) {
    translate([0, 0, z_zero]) {
        color(blk) difference() { rbox(board_w, zero_h, zero_t, 3); translate([0, 0, -1]) at4(29, 11.5) cylinder(d = 3, h = 9); }
        color("silver") for (x = [usb_x, 6.9]) translate([x - 4.5, -zero_h/2 - 1.6, zero_t]) cube([9, 7.4, 3.2]);
        color(blk) translate([-25.4, 9, zero_t]) cube([50.8, 5, board_gap]);
        color("gold") for (i = [0:19], j = [0, 1]) translate([-24.1 + 2.54*i, 10.2 + 2.54*j, -1.8]) cylinder(d = 0.8, h = 2, $fn = 8);
    }
    translate([0, 0, z_hat]) {
        color(pcb) difference() { rbox(board_w, hat_h, hat_t, 3); translate([0, 0, -1]) at4(29, 11.5) cylinder(d = 3, h = 9); }
        color(ivory) { translate([-14.5, -15, hat_t]) cube([29, 5, 2]); translate([-10, 7.5, hat_t]) cube([20, 8, hat_connector]); }
    }
    if (spacers) {
        color([0.3, 0.75, 0.45]) at4(29, 11.5) translate([0, 0, z_zero + zero_t]) spacer();
        color("silver") at4(29, 11.5) translate([0, 0, z_hat + hat_t]) cylinder(d = 4.5, h = 1.6);
    } else color("silver") at4(29, 11.5) translate([0, 0, z_zero + zero_t]) cylinder(d = 4, h = 1.3);
}
module usb_cable() color([0.25, 0.25, 0.28]) {
    z = z_zero + zero_t + 1.6;
    translate([usb_x - 6, -11, z - 3.2]) cube([12, 26, 6.4]);
    pts = [[usb_x, -10, z], [usb_x + 4, -24, z], [50, -35, z_top + 7.2], [56, -45, z_top + 7.2], [59, -54, z_top + 9], [60, -62, depth_behind + 2], [60, -92, depth_behind + 2]];
    for (i = [0:len(pts) - 2]) hull() { translate(pts[i]) sphere(d = 3.8, $fn = 16); translate(pts[i + 1]) sphere(d = 3.8, $fn = 16); }
}
// Simplest version: the original MDF back of the frame, two glued strips, four pads.
module mdf_back() color([0.70, 0.50, 0.33]) difference() {
    translate([0, 0, z_plate]) rbox(180, 130, plate, 0.01);
    translate([-15, -66, 0]) cube([30, 10, 20]);
}
module card_rim() color([0.95, 0.93, 0.85]) carrier_rim();
module strips() color([0.87, 0.74, 0.54]) for (x = [-29, 29]) translate([x - 3.5, board_y - 15, z_top]) cube([7, 30, pin_tails]);
module pads() color([0.45, 0.32, 0.22]) at4(frame_w/2 - 10, frame_h/2 - 4.2) translate([-8, -4, depth_behind]) cube([16, 8, 8]);
green = [0.35, 0.72, 0.50]; blue = [0.36, 0.56, 0.80]; ply = [0.87, 0.74, 0.54];
module inside() { front_glass(); mat(); panel(); fpc(); color(green) carrier(); adapter(); ffc(); boards(); usb_cable(); }

/* ===== Views ===== */
if (view == "carrier")    translate([0, 0, -z_plate]) carrier_plate();
if (view == "carrier_rim") translate([0, 0, -z_rim]) carrier_rim();
if (view == "cover")      translate([0, 0, depth_behind + extra]) rotate([180, 0, 0]) cover();
if (view == "cradle_side") cradle_side();
if (view == "cradle_2d")  cradle_profile();
if (view == "wood_ring_2d") projection(cut = true) translate([0, 0, -depth_behind - ring_t + 0.2]) wood_ring();
if (view == "wood_back_2d") projection(cut = true) translate([0, 0, -depth_behind - ring_t - 1]) wood_back();
if (view == "spacer")     for (i = [0:3]) translate([10*i, 0, 0]) spacer();
if (view == "wood_ring")  translate([0, 0, -depth_behind]) wood_ring();
if (view == "wood_back")  translate([0, 0, -depth_behind - ring_t]) wood_back();

if (view == "simple_exploded") {
    translate([0, 0, -75]) frame();
    translate([0, 0, -75]) pads();
    translate([0, 0, -18]) front_glass();
    translate([0, 0, 0]) mat();
    translate([0, 0, 18]) panel();
    translate([0, 0, 34]) card_rim();
    translate([0, 0, 52]) { mdf_back(); strips(); adapter(); }
    translate([0, 0, 76]) boards(false);
}
if (view == "simple") { frame(); pads(); front_glass(); mat(); panel(); fpc(); card_rim(); mdf_back(); strips(); adapter(); ffc(); boards(false); usb_cable(); }
if (view == "exploded") {
    translate([0, 0, -75]) frame();
    translate([0, 0, -30]) front_glass();
    translate([0, 0, 0]) mat();
    translate([0, 0, 28]) { panel(); }
    translate([0, 0, 60]) color(green) carrier();
    translate([0, 0, 90]) { adapter(); boards(); }
    translate([0, 0, 165]) color(blue) cover();
}
if (view == "open")  { frame(); inside(); }
if (view == "wall")  { frame(); inside(); color(blue) cover(); }
if (view == "desk") {
    // the frame leans back, then its back bottom corner goes to the corner of the cradle
    translate([0, -54, 14]) rotate([90 + tilt, 0, 0]) translate([0, cover_h/2 + 1, -depth_behind - extra]) { frame(); inside(); color(blue) cover(); }
    color(ply) for (x = [-80, 80]) translate([x - cradle_t/2, 0, 0]) rotate([90, 0, 90]) mirror([1, 0, 0]) cradle_side();
    color([0.66, 0.50, 0.33]) for (y = [[24, 9], [90, 7.5]]) translate([-86, -y[0], y[1]]) rotate([0, 90, 0]) cylinder(d = 8, h = 172);
}
if (view == "wood")  { frame(); inside(); color(ply) wood_posts(); translate([0, 0, 14]) color([0.66, 0.50, 0.33]) wood_ring(); translate([0, 0, 50]) color(ply) wood_back(); }
