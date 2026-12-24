#!/usr/bin/env python3
"""Dimensioned drawings, made from eink_frame.scad: DXF, PDF and PNG in drawings/.

    python3 -m venv .venv && .venv/bin/pip install ezdxf matplotlib shapely
    .venv/bin/python drawings.py

Outlines are cut and projected by OpenSCAD, dimensions use its values. Change the
measures at the top of eink_frame.scad, run this again, and the sheets follow.
"""
import json
import re
import subprocess
from datetime import date
from math import cos, hypot, radians, sin
from pathlib import Path
from types import SimpleNamespace

import ezdxf
import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
from ezdxf.addons.drawing import Frontend, RenderContext
from ezdxf.addons.drawing.config import BackgroundPolicy, Configuration
from ezdxf.addons.drawing.matplotlib import MatplotlibBackend
from matplotlib.backends.backend_pdf import PdfPages
from shapely.geometry import LineString, Polygon
from shapely.ops import unary_union

HERE = Path(__file__).resolve().parent
OUT, TMP = HERE / "drawings", HERE / "out"
W, H = 420, 297  # A3

NAMES = """depth_behind rebate_w rebate_h mat_t board_gap hat_connector pin_tails frame_w frame_h
frame_front open_w open_h glass_t panel_w panel_h panel_t active_w active_h border_top board_w zero_h hat_h
zero_t hat_t fit foam plate floor_t rim wood_back_t tilt cradle_t screw_dx board_y usb_x z_rim z_plate z_top
z_zero z_hat z_end extra glass_y cover_w cover_h screw_x screw_y ring_t""".split()


# ---- OpenSCAD ----------------------------------------------------------------
def scad(body, out):
    TMP.mkdir(exist_ok=True)
    src = TMP / "_drawing.scad"
    src.write_text(f'include <../eink_frame.scad>\nview = "none";\n{body}\n')
    run = subprocess.run(["openscad", "-o", str(out), str(src)], capture_output=True, text=True)
    return run.returncode, run.stderr


def params():
    pairs = ",".join(f'["{n}",{n}]' for n in NAMES)
    _, log = scad(f"echo(PARAMS=[{pairs}]); cube(1);", TMP / "_drawing.stl")
    return SimpleNamespace(**dict(json.loads(re.search(r"PARAMS = (\[.*\])", log).group(1))))


def shape(body):
    """2D result of OpenSCAD as a list of closed rings."""
    out = TMP / "_drawing.svg"
    out.unlink(missing_ok=True)
    code, log = scad(body, out)
    if code or not out.exists():
        if "empty" in log:
            return []
        raise SystemExit(log)
    d = " ".join(re.findall(r'<path d="([^"]+)"', out.read_text()))
    rings = []
    for part in d.split("M")[1:]:
        n = [float(v) for v in re.findall(r"-?\d+(?:\.\d+)?(?:e-?\d+)?", part)]
        rings.append([(x, -y) for x, y in zip(n[::2], n[1::2])])
    return [r for r in rings if len(r) > 2]


# Views. A cut at height z, a section x = c seen with z to the right, a section y = c with z up.
def cut_z(m, z): return shape(f"projection(cut = true) translate([0, 0, {-z}]) {m}")
def outline(m): return shape(f"projection() {m}")
def cut_x(m, c): return shape(f"projection(cut = true) multmatrix([[0,0,1,0],[0,1,0,0],[-1,0,0,{c}],[0,0,0,1]]) {m}")
def cut_y(m, c): return shape(f"projection(cut = true) multmatrix([[1,0,0,0],[0,0,1,0],[0,-1,0,{c}],[0,0,0,1]]) {m}")


def area(rings):
    a = Polygon()
    for r in rings:
        a = a.symmetric_difference(Polygon(r).buffer(0))
    return a


# ---- Sheet --------------------------------------------------------------------
class Sheet:
    def __init__(self, number, name, title, material, scale="1:1"):
        self.name = name
        self.doc = ezdxf.new("R2010", setup=True)
        self.doc.units = ezdxf.units.MM
        self.m = self.doc.modelspace()
        self.doc.styles.new("T", dxfattribs={"font": "LiberationSans-Regular.ttf"})
        for n, colour, weight, kind in [
            ("OUTLINE", 7, 35, "CONTINUOUS"), ("THIN", 7, 18, "CONTINUOUS"), ("HIDDEN", 8, 18, "DASHED"),
            ("CENTRE", 5, 13, "CENTER"), ("HATCH", 8, 9, "CONTINUOUS"), ("DIM", 1, 13, "CONTINUOUS"),
            ("TEXT", 7, 18, "CONTINUOUS"), ("SHEET", 7, 35, "CONTINUOUS")]:
            self.doc.layers.add(n, color=colour, lineweight=weight, linetype=kind)
        self.doc.header["$LTSCALE"] = 0.3
        s = self.doc.dimstyles.new("D")
        for k, v in dict(dimtxt=2.8, dimasz=2.2, dimexe=1, dimexo=1, dimgap=0.8, dimtad=1, dimdec=1, dimzin=8,
                         dimdsep=ord("."), dimclrd=1, dimclre=1, dimclrt=1, dimtxsty="T", dimlunit=2,
                         dimblk="", dimtih=0, dimtoh=0, dimscale=1, dimlfac=1).items():
            s.set_dxf_attrib(k, v)
        self.frame(number, title, material, scale)

    def frame(self, number, title, material, scale):
        box = lambda a, b, c, d, l="SHEET": self.m.add_lwpolyline([(a, b), (c, b), (c, d), (a, d)], close=True, dxfattribs={"layer": l})
        box(10, 10, W - 10, H - 10)
        x, y = W - 170, 10
        box(x, y, W - 10, y + 30)
        for a, b, c, d in [(x, y + 18, W - 10, y + 18), (x, y + 9, W - 10, y + 9), (x + 112, y, x + 112, y + 18), (x + 60, y, x + 60, y + 9)]:
            self.m.add_line((a, b), (c, d), dxfattribs={"layer": "THIN"})
        self.text(x + 3, y + 21.5, title, 5)
        self.text(x + 3, y + 12, material, 2.8)
        self.text(x + 3, y + 3, "E-ink frame, Milo 13×18", 2.8)
        self.text(x + 63, y + 3, f"{date.today()}  mm", 2.8)
        self.text(x + 115, y + 12, f"Scale {scale}" + (" on A3" if ":" in scale else ""), 2.8)
        self.text(x + 115, y + 3, f"Sheet {number}", 2.8)

    def text(self, x, y, t, size=3, align="LEFT", layer="TEXT"):
        e = self.m.add_text(t, height=size, dxfattribs={"layer": layer, "style": "T"})
        e.set_placement((x, y), align=getattr(ezdxf.enums.TextEntityAlignment, align))

    def notes(self, x, y, lines, size=3):
        for i, t in enumerate(lines):
            self.text(x, y - i * size * 1.75, t, size)

    def view(self, rings, o, layer="OUTLINE", hatch=False, k=1.0, angle=0):
        rings = [[(o[0] + x * k, o[1] + y * k) for x, y in r] for r in rings]
        for r in rings:
            cx, cy = sum(p[0] for p in r) / len(r), sum(p[1] for p in r) / len(r)
            d = [hypot(x - cx, y - cy) for x, y in r]
            side = [hypot(a[0] - b[0], a[1] - b[1]) for a, b in zip(r, r[1:] + r[:1])]
            if len(r) >= 16 and max(d) - min(d) < 0.02 * max(d) and max(side) < 0.4 * max(d):
                self.m.add_circle((cx, cy), max(d), dxfattribs={"layer": layer})
            else:
                self.m.add_lwpolyline(r, close=True, dxfattribs={"layer": layer})
        if hatch and rings:
            h = self.m.add_hatch(dxfattribs={"layer": "HATCH"})
            h.set_pattern_fill("ANSI31", scale=0.5, angle=angle)
            h.dxf.hatch_style = 0
            for r in rings:
                h.paths.add_polyline_path(r, is_closed=True)

    def lines(self, geometry, o, layer):
        for g in getattr(geometry, "geoms", [geometry]):
            if isinstance(g, LineString) and g.length > 0.05:
                self.m.add_lwpolyline([(o[0] + x, o[1] + y) for x, y in g.coords], dxfattribs={"layer": layer})

    def axis(self, x1, y1, x2, y2):
        self.m.add_line((x1, y1), (x2, y2), dxfattribs={"layer": "CENTRE"})

    def h(self, x1, x2, y, at, text="<>", k=1.0, y2=None):
        """Horizontal dimension: measured points at height y, line at height `at`."""
        self._dim((x1, y), (x2, y if y2 is None else y2), (x1, at), 0, text, k)

    def v(self, y1, y2, x, at, text="<>", k=1.0, x2=None):
        self._dim((x, y1), (x if x2 is None else x2, y2), (at, y1), 90, text, k)

    def _dim(self, a, b, base, angle, text, k):
        d = self.m.add_linear_dim(base=base, p1=a, p2=b, angle=angle, text=text, dimstyle="D",
                                  override={"dimlfac": 1 / k}, dxfattribs={"layer": "DIM"})
        d.render()

    def note(self, x, y, tx, ty, t, size=2.8):
        """Leader from the text to the point (x, y)."""
        right = tx >= x
        self.m.add_lwpolyline([(x, y), (tx, ty), (tx + (3 if right else -3), ty)], dxfattribs={"layer": "DIM"})
        self.m.add_circle((x, y), 0.5, dxfattribs={"layer": "DIM"})
        self.text(tx + (4 if right else -4), ty, t, size, "MIDDLE_LEFT" if right else "MIDDLE_RIGHT")

    def section_mark(self, x1, y1, x2, y2, letter):
        self.axis(x1, y1, x2, y2)
        self.text(x1, y1, letter, 4, "BOTTOM_CENTER" if x1 == x2 else "MIDDLE_RIGHT")
        self.text(x2, y2, letter, 4, "TOP_CENTER" if x1 == x2 else "MIDDLE_LEFT")

    def save(self, pdf):
        self.doc.saveas(OUT / f"{self.name}.dxf")
        fig = plt.figure(figsize=(W / 25.4, H / 25.4))
        ax = fig.add_axes([0, 0, 1, 1])
        cfg = Configuration(background_policy=BackgroundPolicy.WHITE)
        Frontend(RenderContext(self.doc), MatplotlibBackend(ax, adjust_figure=False), config=cfg).draw_layout(self.m, finalize=False)
        ax.set_aspect("equal"); ax.set_xlim(0, W); ax.set_ylim(0, H); ax.axis("off")
        pdf.savefig(fig)
        fig.savefig(OUT / f"{self.name}.png", dpi=110)
        plt.close(fig)
        print("  ", self.name)


# ---- Sheets --------------------------------------------------------------------
def assembly(p, pdf):
    s = Sheet("1 / 8", "1_assembly", "Assembly, printed back", "Left: back open. Right: section A-A with the cover")
    o = (135, 190)
    # hidden lines removed: from the wall side to the glass side
    stack = [(cut_z("cover();", p.z_top + 5), "THIN"), (outline("boards();"), "OUTLINE"), (outline("usb_cable();"), "OUTLINE"),
             (outline("ffc();"), "OUTLINE"), (outline("adapter();"), "OUTLINE"), (outline("frame();"), "OUTLINE"),
             (outline("fpc();"), "OUTLINE"), (outline("carrier();"), "OUTLINE")]
    above = Polygon()
    for rings, layer in stack:
        a = area(rings)
        s.lines(a.boundary.difference(above.buffer(-0.01)), o, layer)
        above = unary_union([above, a])
    s.view(outline("panel();"), o, "HIDDEN")
    s.section_mark(o[0], o[1] + 82, o[0], o[1] - 82, "A")
    s.h(o[0] - p.frame_w / 2, o[0] + p.frame_w / 2, o[1] + 75, o[1] + 90)
    s.v(o[1] - p.frame_h / 2, o[1] + p.frame_h / 2, o[0] - p.frame_w / 2, o[0] - p.frame_w / 2 - 9)
    s.h(o[0], o[0] + 60, o[1] - 75, o[1] - 88)
    s.v(o[1] + p.board_y - 15, o[1] + p.board_y + 15, o[0] - 32.5, o[0] - 42)
    s.v(o[1], o[1] + p.board_y, o[0] - 32.5, o[0] - 52, x2=o[0] - 32.5)
    q = (285, 190)
    for i, m in enumerate(["frame();", "front_glass();", "mat();", "panel();", "fpc();", "carrier();", "adapter();", "ffc();", "boards();", "cover();"]):
        solid = m in ("frame();", "carrier();", "cover();")
        s.view(cut_x(m, 0.013), q, "OUTLINE" if solid else "THIN", hatch=solid, angle=90 * (i % 2))
    s.text(q[0] + 12, q[1] + 88, "A-A", 4, "CENTER")
    top = q[1] - 75
    s.h(q[0] - p.frame_front, q[0] + p.depth_behind, top, top - 8)
    s.h(q[0] + p.depth_behind, q[0] + p.depth_behind + p.extra, top, top - 8)
    s.h(q[0] - p.frame_front, q[0] + p.depth_behind + p.extra, top, top - 16)
    x = q[0]
    parts = [("Frame, Inspire Milo 13×18", "1", (x + 10, q[1] + 70)), ("Cover, sheet 4", "1", (x + p.depth_behind + p.extra - 1, q[1] + 60)),
             ("HAT on Zero W", "1", (x + p.z_hat + 0.8, q[1] + 34)), ("Carrier plate, sheet 2", "1", (x + p.z_top - 1.2, q[1] + 8)),
             ("Panel 7.3 inch (F)", "1", (x + p.z_rim + 0.4, q[1] - 6)), ("Mat, sheet 5", "1", (x + 0.7, q[1] - 52)),
             ("Frame glass", "1", (x - 1, q[1] - 40)), ("Adapter 45 × 21", "1", (x + p.z_top + 1.2, q[1] - 34)),
             ("Carrier rim, sheet 3", "1", (x + p.z_rim + 0.7, q[1] + 58)), ("Spacer, sheet 3", "4", None),
             ("Screw M2.5 × 16", "4", None), ("Wood screw 3 × 16", "8", None)]
    side = sorted([(n + 1, t) for n, t in enumerate(parts) if t[2]], key=lambda e: -e[1][2][1])
    for i, (n, (_, _, (px, py))) in enumerate(side):
        ty = q[1] + 72 - i * 16
        s.m.add_line((px, py), (x + 50, ty), dxfattribs={"layer": "DIM"}); s.m.add_circle((px, py), 0.5, dxfattribs={"layer": "DIM"})
        s.m.add_circle((x + 54, ty), 4, dxfattribs={"layer": "DIM"}); s.text(x + 54, ty, str(n), 3, "MIDDLE_CENTER")
        s.text(x + 60, ty, parts[n - 1][0], 2.8, "MIDDLE_LEFT")
    s.text(20, 84, "Parts", 4)
    for i, (t, q_, _) in enumerate(parts):
        cx, cy = 20 + 85 * (i // 6), 76 - 6 * (i % 6)
        s.text(cx, cy, str(i + 1), 2.8); s.text(cx + 8, cy, f"{q_} ×", 2.8); s.text(cx + 18, cy, t, 2.8)
    s.text(20, 34, "Seen from the back. The dashed outline is the panel. The frame depth and the board spacing are estimates from photos:", 2.6)
    s.text(20, 29, "measure them before making the parts.", 2.6)
    s.save(pdf)


def carrier(p, pdf):
    s = Sheet("2 / 8", "2_carrier_plate", "Carrier plate", "3D print, 1 piece. Standoffs up, no support")
    w, h = p.rebate_w - p.fit, p.rebate_h - p.fit
    o = (130, 195)
    m = "carrier_plate();"
    s.view(outline(m), o); s.view(cut_z(m, p.z_top + 1), o)
    L, R, B, T = o[0] - w / 2, o[0] + w / 2, o[1] - h / 2, o[1] + h / 2
    s.axis(o[0], B - 4, o[0], T + 4); s.axis(L - 4, o[1], R + 4, o[1])
    hy = [o[1] + p.board_y - 11.5, o[1] + p.board_y + 11.5]
    s.section_mark(L - 8, hy[1], R + 8, hy[1], "B"); s.section_mark(o[0] + 52, T + 8, o[0] + 52, B - 8, "A")
    s.h(L, R, T, T + 20); s.v(B, T, L, L - 24)
    s.h(o[0] - 29, o[0] + 29, hy[1], T + 11); s.v(hy[0], hy[1], o[0] - 29, L + 38); s.v(o[1], hy[0], o[0] - 29, L + 38, x2=o[0] - 29)
    notch = p.glass_y - p.panel_h / 2 + 2.5
    s.h(o[0] - 15, o[0] + 15, B, B - 9); s.v(B, o[1] + notch, o[0] - 15, o[0] - 24)
    s.h(o[0], o[0] + 46, o[1] - 44, B - 9 + 18); s.h(o[0] + 46, o[0] + 58, o[1] - 44, B + 9)
    s.v(o[1] - 44, o[1] - 36, o[0] + 58, o[0] + 70); s.v(o[1] - 36, o[1], o[0] + 58, o[0] + 70)
    s.note(o[0] + 29, hy[0], o[0] + 42, hy[0] - 9, "4 × dia. 6, hole dia. 2.1")
    q = (o[0], 82 - p.z_plate)
    s.view(cut_y(m, p.board_y + 11.5), q, hatch=True); s.text(o[0], 100, "B-B", 4, "CENTER")
    s.v(q[1] + p.z_plate, q[1] + p.z_top, L, L - 8); s.v(q[1] + p.z_top, q[1] + p.z_zero, o[0] - 32, o[0] - 42)
    a = (262 - p.z_plate, o[1])
    s.view(cut_x(m, 52), a, hatch=True); s.text(265, T + 11, "A-A", 4, "CENTER")
    k = 4; d = (330, 215)
    c = shape(f"intersection() {{ projection(cut = true) multmatrix([[1,0,0,-29],[0,0,1,{-p.z_plate}],[0,-1,0,{p.board_y + 11.5}],[0,0,0,1]]) {m} translate([-8,-1]) square([16, 12]); }}")
    s.view(c, d, hatch=True, k=k); s.text(d[0], d[1] + 45, "Standoff, 4:1", 4, "CENTER")
    top, zt = d[1] + (p.z_zero - p.z_plate) * k, d[1] + p.plate * k
    s.h(d[0] - 3 * k, d[0] + 3 * k, top, top + 13, "dia. <>", k); s.h(d[0] - 1.05 * k, d[0] + 1.05 * k, top, top + 6, "dia. <>", k)
    s.v(zt, top, d[0] + 3 * k, d[0] + 24, k=k); s.v(d[1], zt, d[0] + 8 * k, d[0] + 42, k=k); s.v(d[1], d[1] + 0.8 * k, d[0] - 8 * k, d[0] - 40, k=k, x2=d[0] - 1.05 * k)
    e = (330, 140); c = shape(f"intersection() {{ projection(cut = true) multmatrix([[0,1,0,40],[0,0,1,{-p.z_plate}],[1,0,0,-52],[0,0,0,1]]) {m} translate([-9,-1]) square([18, 12]); }}")
    s.view(c, e, hatch=True, k=k); s.text(e[0], e[1] + 42, "Cable tie block, 4:1", 4, "CENTER")
    zt = e[1] + p.plate * k
    s.h(e[0] - 4 * k, e[0] + 4 * k, zt + 5 * k, zt + 5 * k + 6, k=k); s.v(zt, zt + 5 * k, e[0] + 4 * k, e[0] + 26, k=k)
    s.h(e[0] - 2 * k, e[0] + 2 * k, zt + 0.6 * k, e[1] - 8, k=k); s.v(zt + 0.6 * k, zt + 2.6 * k, e[0] - 2 * k, e[0] - 24, k=k)
    s.notes(290, 108, ["Seen from the back.", "The smooth side, below, is glued to the rim (sheet 3).", "The holes stop 0.8 mm before the smooth side.",
                       "Screws M2.5 cut their own thread.", "The notch lets the orange cable of the panel through."])
    s.save(pdf)


def rim_sheet(p, pdf):
    s = Sheet("3 / 8", "3_carrier_rim_spacer", "Carrier rim and spacer", f"3D print: 1 rim, 4 spacers. The rim can be card {p.z_plate - p.z_rim:g} mm")
    w, h = p.rebate_w - p.fit, p.rebate_h - p.fit
    o = (135, 185)
    m = "carrier_rim();"
    s.view(outline(m), o)
    L, R, B, T = o[0] - w / 2, o[0] + w / 2, o[1] - h / 2, o[1] + h / 2
    pw, ph = p.panel_w + 0.8, p.panel_h + 0.8
    pl, pr, pb, pt = o[0] - pw / 2, o[0] + pw / 2, o[1] + p.glass_y - ph / 2, o[1] + p.glass_y + ph / 2
    s.axis(o[0], B - 4, o[0], T + 4)
    s.h(L, R, T, T + 18); s.h(pl, pr, pt, T + 9); s.v(B, T, L, L - 20); s.v(pb, pt, pl, L - 10)
    s.h(L, pl, o[1], o[1] + 8); s.v(pt, T, o[0] - 40, o[0] - 40); s.v(B, pb, o[0] - 40, o[0] - 40)
    s.h(o[0] - 15, o[0] + 15, B, B - 9)
    s.section_mark(o[0] + 40, T + 6, o[0] + 40, B - 8, "A")
    a = (262 - p.z_rim, o[1]); s.view(cut_x(m, 40), a, hatch=True); s.text(263, T + 9, "A-A", 4, "CENTER")
    s.h(262, 262 + p.z_plate - p.z_rim, B, B - 9)
    k = 4; d = (330, 215); sp = "translate([0, 0, 0]) spacer();"
    s.view(outline(sp), d, k=k); s.axis(d[0] - 14, d[1], d[0] + 14, d[1]); s.axis(d[0], d[1] - 14, d[0], d[1] + 14)
    s.text(d[0], d[1] + 26, "Spacer, 4:1", 4, "CENTER")
    e = (d[0], d[1] - 65); s.view(cut_y(sp, 0), e, hatch=True, k=k)
    s.h(e[0] - 2.75 * k, e[0] + 2.75 * k, e[1], e[1] - 8, "dia. <>", k); s.h(e[0] - 1.4 * k, e[0] + 1.4 * k, e[1] + p.board_gap * k, e[1] + p.board_gap * k + 6, "dia. <>", k)
    s.v(e[1], e[1] + p.board_gap * k, e[0] + 2.75 * k, e[0] + 24, k=k)
    s.notes(20, 80, ["Seen from the back. The rim keeps the pressure of the cover away from the panel.",
                     "The panel sits in the opening, with 0.4 mm of play on each side.",
                     "The rim is not symmetrical: the wide side goes up, so that the picture is centred.",
                     "Spacer height = the real space between the two boards. Measure it: 9.4 is an estimate."])
    s.save(pdf)


def cover(p, pdf):
    s = Sheet("4 / 8", "4_cover", "Cover, printed back", "3D print, 1 piece. Outside face down, no support")
    o = (135, 185); m = "cover();"
    z0, z1 = p.depth_behind, p.depth_behind + p.extra
    s.view(cut_z(m, z1 - 0.02), o)
    s.view([r for r in cut_z(m, z0 + 0.5 * (p.extra - p.floor_t)) if len(r) > 60 or Polygon(r).area > 5000], o, "HIDDEN")
    s.view(cut_z(m, p.z_top + 5), o, "HIDDEN")
    L, R, B, T = o[0] - p.cover_w / 2, o[0] + p.cover_w / 2, o[1] - p.cover_h / 2, o[1] + p.cover_h / 2
    s.section_mark(o[0] + 60, T + 7, o[0] + 60, B - 14, "A"); s.section_mark(L - 7, o[1] + 53, R + 7, o[1] + 53, "B")
    s.h(L, R, T, T + 22); s.v(B, T, L, L - 20)
    s.h(o[0] - p.screw_dx, o[0] + p.screw_dx, o[1] + p.screw_y, T + 14); s.v(o[1] - 45, o[1] + 45, o[0] - p.screw_x, L - 11)
    s.h(o[0] + p.screw_x, R, o[1] - 45, B - 9); s.v(o[1] - p.screw_y, o[1] + p.screw_y, o[0] + p.screw_dx, R + 13)
    s.h(o[0] - 60, o[0], o[1] + 40, o[1] + 30); s.v(o[1], o[1] + 40, o[0] - 60, o[0] - 70, x2=o[0] - 60)
    s.h(o[0] - 80, o[0] + 80, o[1] - 54, o[1] - 42); s.v(o[1] - 54, o[1] + 54, o[0] - 80, o[0] - 86)
    s.h(o[0], o[0] + 60, o[1] - 30, o[1] - 20); s.v(o[1] - 30, o[1] + 14, o[0] + 60, o[0] + 52)
    s.h(o[0] + 57, o[0] + 63, B, B - 9)
    s.note(o[0] + 24, o[1] + 10, o[0] + 16, o[1] - 6, "7 slots 3 × 46, every 8")
    q = (o[0], 58 - p.z_top); s.view(cut_y(m, 53), q, hatch=True); s.text(o[0] - 20, q[1] + z1 + 3, "B-B", 4, "CENTER")
    s.v(q[1] + p.z_top + 0.5, q[1] + z1 - p.floor_t, o[0] - 84, L - 8); s.h(o[0] - 84, o[0] - 76, q[1] + p.z_top + 0.5, q[1] + p.z_top - 6)
    s.v(q[1] + z0, q[1] + z1, R, R + 8); s.v(q[1] + z1 - p.floor_t, q[1] + z1, o[0] + 40, o[0] + 40)
    a = (262 - p.z_top, o[1]); s.view(cut_x(m, 60), a, hatch=True); s.text(275, T + 14, "A-A", 4, "CENTER")
    s.h(a[0] + z0, a[0] + z1, B, B - 9); s.v(T - p.rim, T, a[0] + z0, a[0] + z0 - 8)
    k = 3; d = (345, 215)
    s.view(shape("projection(cut = true) keyhole();"), d, k=k); s.text(d[0], d[1] + 50, "Keyhole, 3:1", 4, "CENTER")
    s.h(d[0] - 4.25 * k, d[0] + 4.25 * k, d[1], d[1] - 20, "dia. <>", k); s.h(d[0] - 2.1 * k, d[0] + 2.1 * k, d[1] + 9 * k, d[1] + 9 * k + 13, k=k); s.v(d[1], d[1] + 9 * k, d[0], d[0] + 22, k=k)
    e = (345, 140); c = shape(f"intersection() {{ projection(cut = true) multmatrix([[1,0,0,{-p.screw_dx}],[0,0,1,{-z0}],[0,-1,0,{p.screw_y}],[0,0,0,1]]) {m} translate([-7,-1]) square([14, 20]); }}")
    s.view(c, e, hatch=True, k=k); s.text(e[0], e[1] + p.extra * k + 16, "Screw hole, 3:1", 4, "CENTER")
    s.h(e[0] - 1.5 * k, e[0] + 1.5 * k, e[1], e[1] - 8, "dia. <>", k); s.v(e[1], e[1] + p.extra * k, e[0] + 7 * k, e[0] + 32, k=k)
    s.h(e[0] - 3 * k, e[0] + 3 * k, e[1] + p.extra * k, e[1] + p.extra * k + 6, "dia. <>", k)
    s.notes(290, 112, ["Seen from the wall side.", "8 screw holes dia. 3, countersunk for 3 × 16.", "4 keyholes: 2 for landscape, 2 for portrait.",
                       "Dashed: inside of the rim and the 4 posts, 8 × 8.", "The posts hold the carrier. Their length follows",
                       "the real depth of the frame: measure it first."])
    s.save(pdf)


def mat(p, pdf):
    s = Sheet("5 / 8", "5_mat", "Mat, new opening", f"Mat of the frame, {p.mat_t:g} mm. Seen from the front")
    o = (150, 185)
    s.view(outline("mat();"), o)
    s.view([[(-70, -45), (70, -45), (70, 45), (-70, 45)]], o, "HIDDEN")
    w, h = p.active_w - 1, p.active_h - 1
    s.axis(o[0], o[1] - 70, o[0], o[1] + 70); s.axis(o[0] - 95, o[1], o[0] + 95, o[1])
    s.h(o[0] - 90, o[0] + 90, o[1] + 65, o[1] + 80); s.v(o[1] - 65, o[1] + 65, o[0] - 90, o[0] - 108)
    s.h(o[0] - w / 2, o[0] + w / 2, o[1] - h / 2, o[1] - 76); s.v(o[1] - h / 2, o[1] + h / 2, o[0] + w / 2, o[0] + 102)
    s.h(o[0] - 90, o[0] - w / 2, o[1] - 65, o[1] - 76); s.v(o[1] - 65, o[1] - h / 2, o[0] + 90, o[0] + 102)
    s.h(o[0] - 70, o[0] + 70, o[1] + 45, o[1] + 32, "<> today"); s.v(o[1] - 45, o[1] + 45, o[0] - 70, o[0] - 56, "<> today")
    s.notes(285, 220, ["Dashed: the opening of the mat today.", "The new opening covers 0.5 mm of the picture", "on each side.", "",
                       "Cut from the back, with a metal ruler,", "in several light passes."])
    s.save(pdf)


def ring(p, pdf):
    s = Sheet("6 / 8", "6_wood_ring", "Wooden ring", f"Wood {p.ring_t:g} mm thick, 1 piece or 4 strips")
    o = (140, 185); m = "wood_ring();"
    s.view(cut_z(m, p.depth_behind + p.ring_t - 0.1), o)
    slot = [[(57, -p.frame_h / 2), (63, -p.frame_h / 2), (63, -p.frame_h / 2 + 12), (57, -p.frame_h / 2 + 12)]]
    s.view(slot, o, "HIDDEN")
    L, R, B, T = o[0] - p.frame_w / 2, o[0] + p.frame_w / 2, o[1] - p.frame_h / 2, o[1] + p.frame_h / 2
    for x in (-1, 1):
        for y in (-1, 1):
            yy = o[1] + y * (p.frame_h / 2 - 12); xe = o[0] + x * p.frame_w / 2
            s.m.add_line((xe, yy), (xe - x * 12, yy), dxfattribs={"layer": "THIN"})
    s.h(L, R, T, T + 20); s.v(B, T, L, L - 20); s.h(o[0] - p.screw_dx, o[0] + p.screw_dx, o[1] + p.screw_y, T + 11)
    s.v(o[1] - 45, o[1] + 45, o[0] - p.screw_x, L - 10); s.h(L, L + 12, o[1], o[1] + 10); s.v(T - 12, T, o[0], o[0] + 8)
    s.h(o[0], o[0] + 60, B, B - 17); s.h(o[0] + 57, o[0] + 63, B, B - 9)
    s.h(o[0] + p.screw_x, R, o[1] - 45, o[1] - 34); s.v(B, o[1] - p.screw_y, o[0] - p.screw_dx, o[0] - p.screw_dx - 10)
    s.section_mark(o[0] + 60, T + 7, o[0] + 60, B - 22, "A")
    a = (280 - p.depth_behind, o[1]); s.view(cut_x(m, 60), a, hatch=True); s.text(283, T + 11, "A-A", 4, "CENTER")
    s.h(280, 280 + p.ring_t, B + 12, B - 9)
    s.text(310, 235, "Cutting list, 4 strips", 4)
    s.notes(310, 226, [f"2 ×  {p.frame_w:g} × 12 × {p.ring_t:g}", f"2 ×  {p.frame_h - 24:g} × 12 × {p.ring_t:g}", "", "8 holes dia. 3.", "Slot for the cable: 6 wide, 5 deep,", "on the frame side only."])
    s.save(pdf)


def back(p, pdf):
    s = Sheet("7 / 8", "7_wood_back", "Wooden back and blocks", f"Plywood {p.wood_back_t:g} mm, 1 piece, and 4 wooden blocks")
    o = (140, 185); m = "wood_back();"
    s.view(outline(m), o)
    sq = lambda x, y: [(x - 4, y - 4), (x + 4, y - 4), (x + 4, y + 4), (x - 4, y + 4)]
    s.view([sq(x, y) for x in (-80, 80) for y in (-54, 54)], o, "HIDDEN")
    L, R, B, T = o[0] - p.frame_w / 2, o[0] + p.frame_w / 2, o[1] - p.frame_h / 2, o[1] + p.frame_h / 2
    s.axis(o[0], B - 4, o[0], T + 4); s.axis(L - 4, o[1], R + 4, o[1])
    s.h(L, R, T, T + 20); s.v(B, T, L, L - 20); s.h(o[0] - p.screw_dx, o[0] + p.screw_dx, o[1] + p.screw_y, T + 11)
    s.v(o[1] - 45, o[1] + 45, o[0] - p.screw_x, L - 10)
    s.h(o[0] - 60, o[0] + 60, o[1] + 40, o[1] - 12); s.v(o[1], o[1] + 40, o[0] + 60, o[0] + 72)
    s.h(o[0] - 80, o[0] + 80, o[1] - 54, o[1] - 40); s.v(o[1] - 54, o[1] + 54, o[0] + 80, o[0] + 90)
    s.h(o[0] - 24, o[0] - 16, o[1] + 54, o[1] + 60); s.v(o[1] + 8, o[1] + 54, o[0] - 25.5, o[0] - 34)
    s.h(o[0] + p.screw_x, R, o[1] - 45, B - 10); s.v(B, o[1] - p.screw_y, o[0] - p.screw_dx, o[0] - p.screw_dx - 10)
    k = 3; d = (330, 215)
    s.view(shape("projection(cut = true) keyhole();"), d, k=k); s.text(d[0], d[1] + 50, "Keyhole, 3:1", 4, "CENTER")
    s.h(d[0] - 4.25 * k, d[0] + 4.25 * k, d[1], d[1] - 20, "dia. <>", k); s.h(d[0] - 2.1 * k, d[0] + 2.1 * k, d[1] + 9 * k, d[1] + 9 * k + 13, k=k); s.v(d[1], d[1] + 9 * k, d[0], d[0] + 22, k=k)
    ln = p.depth_behind + p.ring_t - p.z_top - 0.5
    e = (300, 150); s.view([[(0, 0), (ln, 0), (ln, 8), (0, 8)]], e, k=2); s.text(e[0] + ln, e[1] + 26, "Block, 4 pieces, 2:1", 4, "CENTER")
    s.h(e[0], e[0] + ln * 2, e[1], e[1] - 8, k=2); s.v(e[1], e[1] + 16, e[0] + ln * 2, e[0] + ln * 2 + 9, k=2); s.text(e[0] + ln, e[1] + 8, "8 × 8", 3, "MIDDLE_CENTER")
    s.notes(290, 118, ["Seen from the wall side.", "8 holes dia. 3, for wood screws 3 × 20.", "7 slots 3 × 46, every 8.", "Dashed: blocks glued on the inside.", "Their length follows the depth of the frame."])
    s.save(pdf)


def cradle(p, pdf):
    s = Sheet("8 / 8", "8_cradle", "Desk cradle", f"Plywood {p.cradle_t:g} mm: 2 sides. Dowel dia. 8: 2 pieces, 172 mm", "as noted")
    k = 1.5; o = (45, 165)
    s.view(shape("cradle_profile();"), o, k=k); s.text(o[0] + 60, o[1] + 104, "Side, 2 pieces, 1.5:1", 4, "CENTER")
    P = lambda x, y: (o[0] + x * k, o[1] + y * k)
    t = p.frame_front + p.depth_behind + p.ring_t + p.wood_back_t + 1; r = radians(p.tilt)
    c = (54, 14); f = (c[0] - t * cos(r), c[1] + t * sin(r)); b = (c[0] + 50 * sin(r), c[1] + 50 * cos(r))
    X, Y = lambda v: o[0] + v * k, lambda v: o[1] + v * k
    s.h(X(0), X(105), Y(0), Y(0) - 26, k=k); s.h(X(0), X(c[0]), Y(0), Y(0) - 18, k=k, y2=Y(c[1])); s.h(X(0), X(24), Y(0), Y(0) - 10, k=k, y2=Y(9)); s.h(X(90), X(105), Y(0), Y(0) - 10, k=k)
    s.v(Y(0), Y(b[1]), X(105), X(105) + 22, k=k, x2=X(b[0] + 9)); s.v(Y(0), Y(8), X(105), X(105) + 8, k=k); s.v(Y(0), Y(14), X(0), X(0) - 8, k=k)
    s.v(Y(0), Y(c[1]), X(c[0]), X(c[0]) + 9, k=k); s.v(Y(0), Y(9), X(24), X(24) + 11, k=k); s.v(Y(0), Y(7.5), X(90), X(90) - 11, k=k)
    s.v(Y(0), Y(f[1] + 8 * cos(r) + 7 * sin(r)), X(0), X(0) - 17, k=k, x2=X(f[0] + 8 * sin(r) - 7 * cos(r)))
    for a, q, off in [(c, f, 9), (c, b, 9), (f, (f[0] + 8 * sin(r), f[1] + 8 * cos(r)), -7)]:
        d = s.m.add_aligned_dim(p1=P(*a), p2=P(*q), distance=off if q is not b else 7, dimstyle="D", override={"dimlfac": 1 / k}, dxfattribs={"layer": "DIM"}); d.render()
    e = (250, 165)
    box = lambda x1, y1, x2, y2, l="OUTLINE": s.view([[(x1, y1), (x2, y1), (x2, y2), (x1, y2)]], e, l, k=0.8)
    top = b[1]
    for x in (0, 160): box(x, 0, x + p.cradle_t, top)
    box(12, 5, 160, 13); s.text(e[0] + 69, e[1] + top * 0.8 + 16, "Seen from the front, 0.8:1", 4, "CENTER")
    s.h(e[0], e[0] + 172 * 0.8, e[1], e[1] - 16, k=0.8); s.h(e[0], e[0] + 12 * 0.8, e[1], e[1] - 8, k=0.8); s.h(e[0] + 12 * 0.8, e[0] + 160 * 0.8, e[1], e[1] - 8, k=0.8)
    s.notes(20, 105, [f"The frame leans back by {p.tilt:g}°.", "2 holes dia. 8. Dowels glued, flush with the outer faces.",
                      f"The slot is {t:g} mm wide: thickness of the finished frame with the wooden back, plus 1 mm.",
                      "With the printed cover there is 1 mm more play. Measure the finished frame, then adjust."])
    s.save(pdf)


if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    values = params()
    with PdfPages(OUT / "eink_frame_drawings.pdf") as pages:
        for sheet in (assembly, carrier, rim_sheet, cover, mat, ring, back, cradle):
            sheet(values, pages)
    for f in TMP.glob("_drawing.*"):
        f.unlink()
