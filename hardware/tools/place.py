"""Build thermostat.kicad_pcb from the schematic netlist: outline, placement, net classes, keep-outs.

Coordinates below are in the case frame (mm, x right, y up, looking at the wall, origin = plate centre),
the same frame as enclosure/case.scad. KiCad's y points down, so X = OX + x, Y = OY - y.

    python3 hardware/tools/place.py <netlist.net> hardware/thermostat.kicad_pcb
"""
import re
import sys

import pcbnew

OX, OY = 150.0, 100.0
FPDIR = "/usr/share/kicad/footprints"
PRJ_FP = __file__.rsplit("/tools/", 1)[0] + "/thermostat.pretty"

PIN_PITCH, PIN_ROW_X, PIN_ROW_Y = 5.08, -5.0, -16.5
# P1..P8 = Rh Rc Y1 G W1 | (W2 slot empty) | O B C  -> positions 0..4, 6, 7, 8
PIN_SLOT = {"P1": 0, "P2": 1, "P3": 2, "P4": 3, "P5": 4, "P6": 6, "P7": 7, "P8": 8}
HOLES = [(-30, -33), (30, -33), (-30, 28), (14, 28)]
# three global fiducials (JLC: needed for "tooling holes added by customer", no rails/panel fee); asymmetric so the
# board cannot be loaded rotated
# test points (board-only pads, probe with a 1.5 mm tip): rail, ground, buck input, enable, NTC
TESTPOINTS = [("TP1", "+3V3", 10.0, -30.0), ("TP2", "GND", 14.0, -30.0), ("TP3", "VIN_BUCK", 18.0, -30.0),
              ("TP4", "ESP_EN", 22.0, -30.0), ("TP5", "NTC_ADC", -26.0, 20.0)]
FIDUCIALS = [(-44.0, -32.0), (44.0, -32.0), (-44.0, 32.0)]
BOARD_W, BOARD_H = 100.0, 74.0   # <= 100 x 100 mm: JLC prototype price tier
CORNER_R = 3.0                   # rounded outer corners

# Rev B (#106). Zones, left to right: NTC tongue on the left edge | switch columns on a 10 mm grid over their plate pins |
# 24 VAC + buck block (bottom right) | module (top right, antenna in the corner). LED and RESET sit on the centre line,
# under the lid's light pipe and pinhole. ref: (x, y, rotation deg)
PLACE = {
    # switch columns on the pin-row axis (x = -15, -5, +5): resistor / PhotoMOS / TVS, outputs toward the pins
    "R13": (-15.0, 5.0, -90), "R14": (-5.0, 5.0, -90), "R12": (5.0, 5.0, -90),   # GPIO pad up, LED pad down
    "K2": (-15.0, -1.0, -90), "K3": (-5.0, -1.0, -90), "K1": (5.0, -1.0, -90),
    "D8": (-15.0, -10.0, 0), "D9": (-5.0, -10.0, 0), "D7": (5.0, -10.0, 0),
    # power block in line with the switch rows, right of them (x = 16 ... 47):
    #   y = +5   buck small parts on a 2 mm pitch, output caps
    #   y = -1   buck: C2, U2, D5, L1          (the PhotoMOS row)
    #   y = -10  24 VAC input: D1, D2, C1      (the TVS row)
    #   y = -19  R16, just under the plate-pin row it is fed from
    "R1": (16.0, 5.0, 90), "R3": (18.0, 5.0, 90), "R2": (20.0, 5.0, 90), "C3": (22.0, 5.0, 90),
    "R4": (24.0, 5.0, 90), "C4": (26.0, 5.0, 90), "C5": (28.0, 5.0, 90),
    "C6": (36.0, 5.0, 90), "C7": (39.0, 5.0, 90),
    "C2": (16.0, -1.0, 90), "U2": (22.0, -1.0, 0), "D5": (29.0, -1.0, 90), "L1": (36.5, -1.0, 0),
    "D1": (18.0, -10.0, 0), "D2": (27.5, -10.0, 180), "C1": (37.0, -10.0, 0),
    "R16": (22.0, -19.0, 0),
    # WROOM module on the axis, antenna flush with the top edge (25.5 mm tall: centre 37 - 12.75);
    # its support parts in one column to its left (x = -18, clear of the 18 mm module body)
    "U1": (-5.0, 24.25, 0),
    "C8": (-18.0, 28.5, 0), "C9": (-18.0, 26.5, 0), "R7": (-18.0, 24.5, 0), "C10": (-18.0, 22.5, 0),
    "R8": (-18.0, 20.5, 0), "R15": (-18.0, 18.5, 0),
    # USB header on the right edge, level with the module; OR-ing diode beside it
    "J2": (46.5, 29.0, 0), "D3": (42.0, 24.0, 90),
    # axis: status LED under the light pipe (below the pin row, so the module's control lines run straight down), RESET
    "D6": (-5.0, -24.0, 0), "R9": (-1.5, -24.0, 0), "SW1": (-5.0, -30.0, 0),
    # NTC on the left-edge tongue, level with the module so its run is a straight line; divider + filter by the bridge
    "RT1": (-46.27, 18.0, 0), "R10": (-36.0, 22.0, 90), "C11": (-34.0, 22.0, 90),
}
SMD_SILK_OFF = False  # every part keeps its outline and pin-1 mark (engineering look; edge-crossing silk is trimmed)

# O and B are unused here but the plate may still carry 24 VAC on them (heat-pump wiring), so they count as VAC.
VAC_NETS = {"RH", "RC", "Y1", "W1", "G_FAN", "VAC_C", "VAC_RC_F", "unconnected-(P6-Pin_1-Pad1)", "unconnected-(P7-Pin_1-Pad1)"}
POWER_NETS = {"GND", "+3V3", "VIN_BUCK", "BUCK_SW"}

# NTC tongue (left edge): x from the edge to TX, y in [TY0, TY1]; slots of width SLOT above, below and on its right.
# The right-hand slot stops BRIDGE mm short of the top, leaving a 3 mm bridge toward the module.
TX, TY0, TY1, SLOT, BRIDGE = -41.0, 13.0, 23.0, 1.2, 3.0


def _fillet(pts, radius, corners):
    """Polygon with the listed vertex indices rounded (convex corners only): sampled points + KiCad arcs."""
    import math
    poly, arcs = [], []
    n = len(pts)
    for i, (x, y) in enumerate(pts):
        if i not in corners:
            poly.append((x, y))
            continue
        (ax, ay), (bx, by) = pts[i - 1], pts[(i + 1) % n]
        ua = ((ax - x) / math.hypot(ax - x, ay - y), (ay - y) / math.hypot(ax - x, ay - y))
        ub = ((bx - x) / math.hypot(bx - x, by - y), (by - y) / math.hypot(bx - x, by - y))
        t0 = (x + ua[0] * radius, y + ua[1] * radius)
        t1 = (x + ub[0] * radius, y + ub[1] * radius)
        c = (x + (ua[0] + ub[0]) * radius, y + (ua[1] + ub[1]) * radius)
        a0, a1 = math.atan2(t0[1] - c[1], t0[0] - c[0]), math.atan2(t1[1] - c[1], t1[0] - c[0])
        da = (a1 - a0 + math.pi) % (2 * math.pi) - math.pi
        seg = [(round(c[0] + radius * math.cos(a0 + da * k / 8), 4), round(c[1] + radius * math.sin(a0 + da * k / 8), 4)) for k in range(9)]
        seg[0], seg[8] = (round(t0[0], 4), round(t0[1], 4)), (round(t1[0], 4), round(t1[1], 4))
        poly += seg
        arcs.append((seg[0], seg[4], seg[8], set(seg)))
    return poly, arcs


# outline: bottom, right and top edges (rounded corners), down the left edge, around the tongue, back to the edge
OUTLINE_PTS = [(-50, -37), (50, -37), (50, 37), (-50, 37),
               (-50, TY1 + SLOT), (TX, TY1 + SLOT), (TX, TY1), (-50, TY1),      # top slot
               (-50, TY0), (TX, TY0), (TX, TY1 - BRIDGE),                        # tongue
               (TX + SLOT, TY1 - BRIDGE), (TX + SLOT, TY0 - SLOT), (-50, TY0 - SLOT)]  # right + bottom slot
OUTLINE, ARCS = _fillet(OUTLINE_PTS, CORNER_R, {0, 1, 2, 3})
def P(x, y):
    return pcbnew.VECTOR2I(pcbnew.FromMM(OX + x), pcbnew.FromMM(OY - y))


def parse_netlist(path):
    t = open(path).read()
    comps = {}
    for b in t[: t.find("(libparts")].split("(comp\n")[1:]:
        ref = re.search(r'\(ref "([^"]+)"', b).group(1)
        fp = re.search(r'\(footprint "([^"]*)"', b).group(1)
        val = re.search(r'\(value "([^"]*)"', b).group(1)
        ts = re.findall(r'\(tstamps "([^"]+)"\)', b)[-1]
        fields = dict(re.findall(r'\(field\s*\(name "([^"]+)"\)\s*"([^"]*)"\)', b))
        for empty in re.findall(r'\(field\s*\(name "([^"]+)"\)\s*\)', b):
            fields.setdefault(empty, "")
        if re.search(r'\(property\s*\(name "dnp"\)', b):
            fields["dnp"] = ""
        comps[ref] = (fp, val, ts, fields)
    nets = {}
    for name, body in re.findall(r'\(net\s*\(code "\d+"\)\s*\(name "([^"]+)"\)(.*?)\n\t\t\)', t, re.S):
        for ref, pin in re.findall(r'\(ref "([^"]+)"\)\s*\(pin "([^"]+)"', body):
            nets[(ref, pin)] = name
    return comps, nets


def strip_silk(fp):
    g = fp.GraphicalItems()
    items = []
    for _ in range(g.size()):
        it = g.front()
        g.pop_front()
        g.push_back(it)
        items.append(it)
    for it in items:
        if it.GetLayer() == pcbnew.F_SilkS:
            it.SetLayer(pcbnew.F_Fab)   # kept on the assembly drawing; removing it crashes this pcbnew build's GC


def drop_edge_silk(fp):
    """Remove footprint silk lines that would cross the board edge (USB-C shell, module antenna end)."""
    g = fp.GraphicalItems()
    items = []
    for _ in range(g.size()):  # SWIG deque iteration is broken in this pcbnew build; rotate instead
        it = g.front()
        g.pop_front()
        g.push_back(it)
        items.append(it)
    lim_x, lim_y = OX + BOARD_W / 2 - 0.4, OY - BOARD_H / 2 + 0.4
    for it in items:
        if it.GetLayer() != pcbnew.F_SilkS:
            continue
        bb = it.GetBoundingBox()
        if pcbnew.ToMM(bb.GetRight()) > lim_x or pcbnew.ToMM(bb.GetTop()) < lim_y:
            fp.Remove(it)


def main(netlist, out):
    comps, padnet = parse_netlist(netlist)
    board = pcbnew.BOARD()
    ds = board.GetDesignSettings()
    ds.SetCopperLayerCount(2)
    ds.m_TrackMinWidth = pcbnew.FromMM(0.2)
    ds.m_ViasMinSize = pcbnew.FromMM(0.6)
    ds.m_MinThroughDrill = pcbnew.FromMM(0.3)
    ds.m_MinClearance = pcbnew.FromMM(0.15)
    ds.m_CopperEdgeClearance = pcbnew.FromMM(0.3)
    ds.m_HoleClearance = pcbnew.FromMM(0.25)
    ds.m_HoleToHoleMin = pcbnew.FromMM(0.25)
    ds.SetAuxOrigin(P(-BOARD_W / 2, -BOARD_H / 2))  # drill/place origin = board bottom-left, so CPL coords are positive

    nets = {}
    for name in sorted(set(padnet.values())):
        ni = pcbnew.NETINFO_ITEM(board, name)
        board.Add(ni)
        nets[name] = ni

    missing = [r for r in comps if r not in PLACE and r not in PIN_SLOT]
    if missing:
        sys.exit(f"no placement for {missing}")
    for ref, (fpid, val, ts, fields) in comps.items():
        lib, name = fpid.split(":")
        fp = pcbnew.FootprintLoad(PRJ_FP if lib == "thermostat" else f"{FPDIR}/{lib}.pretty", name)
        fp.SetFPID(pcbnew.LIB_ID(lib, name))
        fp.SetReference(ref)
        fp.SetValue(val)
        fp.SetPath(pcbnew.KIID_PATH(f"/{ts}"))
        for k, v in fields.items():  # mirror symbol fields (LCSC, MPN, ...) so schematic parity is clean
            if k in ("Footprint", "dnp"):
                continue
            fp.SetField(k, v)
            fp.GetField(k).SetVisible(False)
        if "dnp" in fields:  # through-hole, owner-soldered: not in the JLC BOM or CPL
            fp.SetDNP(True)
            fp.SetExcludedFromPosFiles(True)
        board.Add(fp)
        if ref in PIN_SLOT:
            x, y, rot = PIN_ROW_X + (PIN_SLOT[ref] - 4) * PIN_PITCH, PIN_ROW_Y, 0
        else:
            x, y, rot = PLACE[ref]
        fp.SetPosition(P(x, y))
        fp.SetOrientationDegrees(rot)
        for pad in fp.Pads():
            n = padnet.get((ref, pad.GetNumber()))
            if n:
                pad.SetNet(nets[n])
        fp.Reference().SetTextSize(pcbnew.VECTOR2I(pcbnew.FromMM(0.8), pcbnew.FromMM(0.8)))
        fp.Reference().SetTextThickness(pcbnew.FromMM(0.12))
        fp.Reference().SetLayer(pcbnew.F_Fab)   # refs live on the assembly drawing; silk keeps only user labels
        fp.Value().SetVisible(False)
        if SMD_SILK_OFF and not any(pd.GetAttribute() == pcbnew.PAD_ATTRIB_PTH for pd in fp.Pads()):
            strip_silk(fp)
        else:
            drop_edge_silk(fp)

    # silkscreen: one typeface (KiCad stroke), back side only. Terminal names under the pins (the side you see when
    # plugging in) and the wordmark. The top carries no text: only the TH outlines the owner solders against.
    def text(s, x, y, size, layer, mirror, thick=None):
        tx = pcbnew.PCB_TEXT(board)
        tx.SetText(s)
        tx.SetLayer(layer)
        tx.SetMirrored(mirror)
        tx.SetTextSize(pcbnew.VECTOR2I(pcbnew.FromMM(size), pcbnew.FromMM(size)))
        tx.SetTextThickness(pcbnew.FromMM(thick or size * 0.15))
        tx.SetPosition(P(x, y))
        board.Add(tx)
    for slot, name in enumerate(["Rh", "Rc", "Y1", "G", "W1", "", "O", "B", "C"]):
        if name:
            text(name, PIN_ROW_X + (slot - 4) * PIN_PITCH, PIN_ROW_Y - 3.2, 1.2, pcbnew.B_SilkS, True)
    text("thermostat", -5.0, 12.0, 4.0, pcbnew.B_SilkS, True, 0.5)
    text("REV B  ·  MATTER  ·  24 VAC", -5.0, 6.5, 1.2, pcbnew.B_SilkS, True)

    for i, (x, y) in enumerate(HOLES, 1):
        h = pcbnew.FootprintLoad(f"{FPDIR}/MountingHole.pretty", "MountingHole_2.2mm_M2")
        h.SetReference(f"H{i}")
        h.Reference().SetVisible(False)
        h.SetPosition(P(x, y))
        h.SetBoardOnly(True)
        h.SetExcludedFromBOM(True)
        h.SetExcludedFromPosFiles(True)
        board.Add(h)

    for i, (x, y) in enumerate(FIDUCIALS, 1):
        f = pcbnew.FootprintLoad(f"{FPDIR}/Fiducial.pretty", "Fiducial_1mm_Mask2mm")
        f.SetReference(f"FID{i}")
        f.Reference().SetVisible(False)
        f.SetPosition(P(x, y))
        f.SetBoardOnly(True)
        f.SetExcludedFromBOM(True)
        f.SetExcludedFromPosFiles(True)
        board.Add(f)

    for ref, net, x, y in TESTPOINTS:
        t = pcbnew.FootprintLoad(f"{FPDIR}/TestPoint.pretty", "TestPoint_Pad_D1.5mm")
        t.SetReference(ref)
        t.Reference().SetLayer(pcbnew.F_Fab)
        t.Value().SetVisible(False)
        t.SetPosition(P(x, y))
        t.SetBoardOnly(True)
        t.SetExcludedFromBOM(True)
        t.SetExcludedFromPosFiles(True)
        for pad in t.Pads():
            pad.SetNet(nets[net])
        board.Add(t)
        text(ref[2:] and {"+3V3": "3V3", "GND": "GND", "VIN_BUCK": "VIN", "ESP_EN": "EN", "NTC_ADC": "NTC"}[net],
             x, y - 2.0, 0.9, pcbnew.F_SilkS, False)

    # top silk: functional block labels
    for s_, x, y in [("SWITCHES", -5.0, -13.6), ("24VAC IN", 33.0, -23.0), ("BUCK 3V3", 27.5, 9.0),
                     ("MCU", 7.5, 35.0), ("NTC", -36.0, 27.0), ("USB", 46.5, 35.0), ("TEST", 16.0, -34.0)]:
        text(s_, x, y, 1.2, pcbnew.F_SilkS, False)

    # clean field behind the back wordmark: no B.Cu tracks or vias (pour only)
    kw = pcbnew.ZONE(board)
    kw.SetIsRuleArea(True)
    kw.SetDoNotAllowZoneFills(False)
    kw.SetDoNotAllowTracks(True)
    kw.SetDoNotAllowVias(True)
    kw.SetDoNotAllowPads(False)
    kw.SetDoNotAllowFootprints(False)
    kw.SetLayer(pcbnew.B_Cu)
    o = kw.Outline()
    o.NewOutline()
    for x, y in [(-20.5, 4.5), (10.5, 4.5), (10.5, 15.5), (-20.5, 15.5)]:
        o.Append(P(x, y))
    board.Add(kw)

    # no copper pour on the NTC tongue or its bridge: keeps it at air temperature, not board temperature
    ka = pcbnew.ZONE(board)
    ka.SetIsRuleArea(True)
    ka.SetDoNotAllowZoneFills(True)
    ka.SetDoNotAllowTracks(False)
    ka.SetDoNotAllowVias(True)
    ka.SetDoNotAllowPads(False)
    ka.SetDoNotAllowFootprints(False)
    ka.SetLayerSet(pcbnew.LSET.AllCuMask())
    o = ka.Outline()
    o.NewOutline()
    for x, y in [(-51, TY0 - SLOT - 0.2), (TX + SLOT + 2.0, TY0 - SLOT - 0.2), (TX + SLOT + 2.0, TY1 + SLOT + 0.2), (-51, TY1 + SLOT + 0.2)]:
        o.Append(P(x, y))
    board.Add(ka)

    for a, b in zip(OUTLINE, OUTLINE[1:] + OUTLINE[:1]):
        if any(a in arc[3] and b in arc[3] for arc in ARCS):
            continue  # arc samples: drawn as true arcs below
        s = pcbnew.PCB_SHAPE(board)
        s.SetShape(pcbnew.SHAPE_T_SEGMENT)
        s.SetStart(P(*a))
        s.SetEnd(P(*b))
        s.SetLayer(pcbnew.Edge_Cuts)
        s.SetWidth(pcbnew.FromMM(0.1))
        board.Add(s)
    for a, m, b, _ in ARCS:
        s = pcbnew.PCB_SHAPE(board)
        s.SetShape(pcbnew.SHAPE_T_ARC)
        s.SetArcGeometry(P(*a), P(*m), P(*b))
        s.SetLayer(pcbnew.Edge_Cuts)
        s.SetWidth(pcbnew.FromMM(0.1))
        board.Add(s)

    # net classes: VAC (24 VAC field wiring) and Power get 0.5 mm tracks
    ns = ds.m_NetSettings
    d = ns.GetDefaultNetclass()
    d.SetClearance(pcbnew.FromMM(0.15))
    d.SetTrackWidth(pcbnew.FromMM(0.2))
    d.SetViaDiameter(pcbnew.FromMM(0.6))
    d.SetViaDrill(pcbnew.FromMM(0.3))
    for cname, members, width, clr in [("VAC", VAC_NETS, 0.5, 0.6), ("Power", POWER_NETS, 0.5, 0.15)]:
        nc = pcbnew.NETCLASS(cname)
        nc.SetTrackWidth(pcbnew.FromMM(width))
        nc.SetClearance(pcbnew.FromMM(clr))
        nc.SetViaDiameter(pcbnew.FromMM(0.6))
        nc.SetViaDrill(pcbnew.FromMM(0.3))
        ns.SetNetclass(cname, nc)
        for m in sorted(members):
            ns.SetNetclassPatternAssignment(m, cname)

    pcbnew.SaveBoard(out, board)
    # matte black mask, white silk, ENIG (renders and fab notes; JLC takes colours from the order form)
    t = open(out).read()
    stack = """\t\t(stackup
\t\t\t(layer "F.SilkS" (type "Top Silk Screen") (color "White"))
\t\t\t(layer "F.Paste" (type "Top Solder Paste"))
\t\t\t(layer "F.Mask" (type "Top Solder Mask") (color "Green") (thickness 0.01))
\t\t\t(layer "F.Cu" (type "copper") (thickness 0.035))
\t\t\t(layer "dielectric 1" (type "core") (thickness 1.51) (material "FR4") (epsilon_r 4.5) (loss_tangent 0.02))
\t\t\t(layer "B.Cu" (type "copper") (thickness 0.035))
\t\t\t(layer "B.Mask" (type "Bottom Solder Mask") (color "Green") (thickness 0.01))
\t\t\t(layer "B.Paste" (type "Bottom Solder Paste"))
\t\t\t(layer "B.SilkS" (type "Bottom Silk Screen") (color "White"))
\t\t\t(copper_finish "ENIG")
\t\t\t(dielectric_constraints no)
\t\t)
"""
    if "(stackup" not in t:
        t = t.replace("\t(setup\n", "\t(setup\n" + stack, 1)
        open(out, "w").write(t)
    # SaveBoard rewrites the project file; re-apply the one severity override (we trim edge silk on J2/U1)
    import json
    pro = out.rsplit(".", 1)[0] + ".kicad_pro"
    d = json.load(open(pro))
    d["board"]["design_settings"]["rule_severities"]["lib_footprint_mismatch"] = "ignore"
    with open(pro, "w") as f:
        json.dump(d, f, indent=2)
        f.write("\n")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
