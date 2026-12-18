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
BOARD_W, BOARD_H = 100.0, 74.0   # <= 100 x 100 mm: JLC prototype price tier

# ref: (x, y, rotation deg)
PLACE = {
    # relays: outputs (pads 3,4) face the pin row, inputs (1,2) face the logic side
    "K2": (-22.0, 0.0, -90), "K3": (-12.0, 0.0, -90), "K1": (-2.0, 0.0, -90),
    "R13": (-22.0, 5.5, 0), "R14": (-12.0, 5.5, 0), "R12": (-2.0, 5.5, 0),
    "D8": (-22.0, -8.5, 0), "D9": (-12.0, -8.5, 0), "D7": (-2.0, -8.5, 0),
    # 24 VAC input: C pin -> D1 TVS, R16 surge resistor from Rc, bridge D2
    "R16": (30.0, -9.0, 90), "D1": (24.0, -18.0, 0), "D2": (22.0, -6.0, 0),
    # buck (TPS54360B), well away from the AHT20
    "C1": (5.0, 12.0, 0), "C2": (14.0, 9.0, 0), "C12": (14.0, 13.0, 0),
    "U2": (21.0, 12.0, 90), "C3": (21.0, 6.5, 0), "R1": (26.0, 14.0, 90), "R2": (16.5, 17.0, 0),
    "R3": (16.5, 18.5, 0), "R4": (26.0, 10.0, 90), "C4": (28.0, 10.0, 90), "C5": (28.0, 14.0, 90),
    "D5": (12.0, 21.0, 90), "L1": (24.0, 21.0, 0), "C6": (6.0, 20.0, 90), "C7": (3.0, 20.0, 90),
    "D3": (45.0, -2.5, 0),
    # ESP32-C6 at the top edge, antenna up; footprint keep-out covers the antenna area
    "U1": (40.0, 26.0, 0), "C8": (31.5, 24.0, 90), "C9": (31.5, 21.0, 90), "C10": (36.0, 15.5, 0),
    "R7": (39.0, 15.5, 0), "R8": (42.0, 15.5, 0), "R15": (45.0, 15.5, 0), "SW1": (34.0, 10.0, 0),
    "J2": (46.6, 6.0, 90), "R5": (39.0, 0.5, 90), "R6": (37.5, 0.5, 90),
    # status LED under the lid light pipe (0, 30); commission button under the pinhole (0, -30)
    "D6": (0.0, 30.0, 0), "R9": (3.0, 30.0, 0), "SW2": (0.0, -30.0, 0),
    # AHT20 on the slotted tongue (bottom right, by the case sensor vents)
    "U4": (43.0, -31.0, 0), "C11": (43.0, -27.5, 0), "R10": (45.5, -18.0, 90), "R11": (47.0, -18.0, 90),
}

# O and B are unused here but the plate may still carry 24 VAC on them (heat-pump wiring), so they count as VAC.
VAC_NETS = {"RH", "RC", "Y1", "W1", "G_FAN", "VAC_C", "VAC_RC_F", "unconnected-(P6-Pin_1-Pad1)", "unconnected-(P7-Pin_1-Pad1)"}
POWER_NETS = {"GND", "+3V3", "VIN_BUCK", "BUCK_SW"}  # VBUS: bench-only, 0.2 mm fits the USB-C pin row

# board outline incl. the L-shaped slot that frees the sensor tongue (attached on the right)
SLOT_X0, SLOT_W, SLOT_Y, SLOT_X1 = 35.0, 1.5, -23.0, 46.0
OUTLINE = [(-50, -37), (SLOT_X0, -37), (SLOT_X0, SLOT_Y + SLOT_W), (SLOT_X1, SLOT_Y + SLOT_W),
           (SLOT_X1, SLOT_Y), (SLOT_X0 + SLOT_W, SLOT_Y), (SLOT_X0 + SLOT_W, -37), (50, -37), (50, 37), (-50, 37)]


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
        comps[ref] = (fp, val, ts, fields)
    nets = {}
    for name, body in re.findall(r'\(net\s*\(code "\d+"\)\s*\(name "([^"]+)"\)(.*?)\n\t\t\)', t, re.S):
        for ref, pin in re.findall(r'\(ref "([^"]+)"\)\s*\(pin "([^"]+)"', body):
            nets[(ref, pin)] = name
    return comps, nets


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

    missing = [r for r in comps if r not in PLACE and not r.startswith("P")]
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
            if k in ("Footprint",):
                continue
            fp.SetField(k, v)
            fp.GetField(k).SetVisible(False)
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
        drop_edge_silk(fp)

    # terminal names under the pins, both sides (the back is what you see when plugging in)
    for slot, name in enumerate(["Rh", "Rc", "Y1", "G", "W1", "", "O", "B", "C"]):
        for layer, mirror in ((pcbnew.F_SilkS, False), (pcbnew.B_SilkS, True)):
            if not name:
                continue
            tx = pcbnew.PCB_TEXT(board)
            tx.SetText(name)
            tx.SetLayer(layer)
            tx.SetMirrored(mirror)
            tx.SetTextSize(pcbnew.VECTOR2I(pcbnew.FromMM(1.2), pcbnew.FromMM(1.2)))
            tx.SetTextThickness(pcbnew.FromMM(0.18))
            tx.SetPosition(P(PIN_ROW_X + (slot - 4) * PIN_PITCH, PIN_ROW_Y - 3.2))
            board.Add(tx)
    for x, y, s in [(-40.0, 0.0, "thermostat v1"), (0.0, 26.5, "STATUS"), (0.0, -34.5, "PAIR / RESET")]:
        tx = pcbnew.PCB_TEXT(board)
        tx.SetText(s)
        tx.SetLayer(pcbnew.F_SilkS)
        tx.SetTextSize(pcbnew.VECTOR2I(pcbnew.FromMM(1.0), pcbnew.FromMM(1.0)))
        tx.SetTextThickness(pcbnew.FromMM(0.15))
        tx.SetPosition(P(x, y))
        board.Add(tx)

    for i, (x, y) in enumerate(HOLES, 1):
        h = pcbnew.FootprintLoad(f"{FPDIR}/MountingHole.pretty", "MountingHole_2.2mm_M2")
        h.SetReference(f"H{i}")
        h.SetPosition(P(x, y))
        h.SetBoardOnly(True)
        h.SetExcludedFromBOM(True)
        h.SetExcludedFromPosFiles(True)
        board.Add(h)

    # no copper pour on the sensor tongue and its bridge: keeps buck/ESP heat from soaking into the AHT20
    ka = pcbnew.ZONE(board)
    ka.SetIsRuleArea(True)
    ka.SetDoNotAllowZoneFills(True)
    ka.SetDoNotAllowTracks(False)
    ka.SetDoNotAllowVias(False)
    ka.SetDoNotAllowPads(False)
    ka.SetDoNotAllowFootprints(False)
    ka.SetLayerSet(pcbnew.LSET.AllCuMask())
    o = ka.Outline()
    o.NewOutline()
    for x, y in [(SLOT_X0, -38), (51, -38), (51, SLOT_Y + SLOT_W + 0.5), (SLOT_X0, SLOT_Y + SLOT_W + 0.5)]:
        o.Append(P(x, y))
    board.Add(ka)

    for a, b in zip(OUTLINE, OUTLINE[1:] + OUTLINE[:1]):
        s = pcbnew.PCB_SHAPE(board)
        s.SetShape(pcbnew.SHAPE_T_SEGMENT)
        s.SetStart(P(*a))
        s.SetEnd(P(*b))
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
