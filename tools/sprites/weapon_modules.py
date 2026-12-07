"""The Founder's weapons on the golems (finds.ron, «Оружие Литейщика»): each a part bolted on where the half-turned
view sees it, at levels I–III, on the humanoid frames (golems_h) and on the Guard (humanoid.py) alike. The run puts
them on any frame (the turret, the claw, the rockets), on the Gun only (the gatling), or on the melee frames (the
harpoon, the chain saw, the pile driver, the scythe); module_overlays.py bakes each as a layer over the frame.

Where each goes, so that two of them on one golem do not sit in one place:
    turret     — on the far pauldron, over the head's shoulder;   rockets — a launcher box on the back;
    claw       — a jointed arm out of the back over the near pauldron, its clamp ahead of the face;
    harpoon    — a swivel gun on the near pauldron, a line basket behind it;
    chainsaw   — under the near forearm, the bar out past the fist;  piledriver — on top of the near forearm;
    scythe     — a swing arm from the near hip, the blade forward at the knees;
    gatling    — a barrel cluster round the Gun's near cannon.
At III each gets a new look as well as size: a gun shield and drum, a third jaw, a hood and a loaded rocket, the
hot barrels, a toggle-head, a second bar, a recoil spring, a second blade.

    python3 tools/sprites/weapon_modules.py [frame] [keys…]   -> out/weapon_modules_check.png
"""
import numpy as np
from kit import *
from r3d import Mat, rot_z, rot_y
from golem6 import M_IRON, M_DIRON, M_STEEL, M_HOLE, spike, tbox
from golems_h import arr, unit, lerp, rivets, ram, axle, SAW, rim_light
import frame_modules as FM
from frame_modules import BRASS, HOT, CHAIN, RED, ROPE, GLASS, box_of, top_at

WOOD = Mat(ramp("#1e120a", "#36220f", "#553818", "#7a5428", "#a07440"))
EDGE = Mat(ramp("#3a3e48", "#6a707c", "#a4aab4", "#d8dce2", "#ffffff"))
UP = arr((0, 1.0, 0))


# ---------------------------------------------------------------- where things are on a body
def anchors(G, info, guard=False, frame=None):
    """The points the weapons hang on, the same for a frame of golems_h and for the Guard: the near shoulder, elbow
    and wrist, the tops of the pauldrons, the shoulder line, the back's rear face, the head's box."""
    if guard:
        sh, el, w, back = arr(info["sh"]), arr(info["el"]), arr(info["w"]), box_of(G, "boiler")
        hip, hz = 20.0, 6.0
    else:
        sh, el, w, back = arr(info["sh_n"]), arr(info["el_n"]), arr(info["w_n"]), box_of(G, "back")
        hip, hz = info["S"]["hip"], info["S"].get("hz", 5.0)
    shf = sh * arr((1, 1, -1))

    def top(p, keys):
        y = top_at(G, p[0], p[2], r=2.0, keys=keys)
        return arr((p[0], (y if y is not None else p[1] + 4.0) + 0.2, p[2]))

    pt_n = top(sh + (0, 0, 0.8), ("pauldron_n", "arm_n.ball"))
    pt_f = top(shf + (0, 0, -0.8), ("pauldron_f", "arm_f.ball", "chest"))
    return dict(sh=sh, el=el, w=w, rear=back[0][0], head=box_of(G, "head"), hip=hip, hz=hz, guard=guard,
                pt_n=pt_n, pt_f=pt_f, line=max(pt_n[1], pt_f[1]), at=PLACE.get(frame, {}))


# a body's own room for a weapon, where the common place is taken: the Gorn's chimney stands up from its back, the
# Guard carries its maul over the near shoulder
PLACE = {"Горн": dict(rockets_z=-9.0, claw_z=-4.0), "Страж": dict(rockets_z=-8.5, rockets_up=2.0, claw_z=-1.0, harpoon_up=4.5),
         "Отец колосса": dict(rockets_z=-11.0, k=1.7)}
# what a weapon grows about on a bigger body (the Colossus): its mount
PIVOT = {"turret": lambda A: A["pt_f"], "harpoon": lambda A: A["pt_n"], "chainsaw": lambda A: A["w"],
         "piledriver": lambda A: A["w"], "scythe": lambda A: arr((0.0, A["hip"] - 1.0, A["hz"] + 5.0)),
         "rockets": lambda A: arr((A["rear"] + 1.0, A["line"], 0.0)),
         "claw": lambda A: arr(((A["head"][0][0] + A["head"][1][0]) / 2, A["head"][1][1], 0.0))}


def forearm(A):
    """The near forearm's axes: d along it to the wrist, u its top (up as far as it can), e out from the body."""
    d = unit(A["w"] - A["el"])
    u = UP - d * d[1]
    u = unit(u) if np.linalg.norm(u) > 1e-6 else arr((1.0, 0, 0))
    e = unit(np.cross(d, u))
    if e[2] < 0:
        e = -e
    return d, u, e


def frame_of(d, u):
    """A rotation whose x runs along d, y along u."""
    e = unit(np.cross(d, u))
    return np.column_stack([d, unit(np.cross(e, d)), e])


# ---------------------------------------------------------------- Турель
def turret(G, A, t, g="m"):
    """A small auto-gun on a turntable on the far pauldron, over the shoulder of the head: I — one barrel in a
    cooling jacket; II — a twin and a gun shield with a slit; III — a drum of rounds on its side and a sight."""
    g = G[g]
    q = 1.25
    b = A["pt_f"] + arr((0.6, 0, -0.4))
    d = unit(arr((1.0, -0.08, 0.06)))
    R = frame_of(d, UP)
    e = R[:, 2]
    g.cyl(b - UP * 0.4, b + UP * 0.7, 2.4 * q, M_DIRON, seg=12)                                 # the mount
    rivets(g, [b + UP * 0.7 + (np.cos(a) * d + np.sin(a) * e) * 2.4 for a in np.linspace(0, 2 * np.pi, 7)[:-1]], r=0.3)
    g.cyl(b + UP * 0.7, b + UP * 1.8, 1.8 * q, M_IRON, seg=12)                                  # the turntable
    c = b + UP * 3.6
    g.box(c, (4.6 * q, 2.8 * q, 3.2 * q), M_IRON, R)                                            # the receiver
    g.box(c + UP * 1.8 - d * 0.4, (3.6 * q, 0.4, 2.8 * q), M_DIRON, R)
    g.box(c + e * 2.05, (3.6, 2.0, 0.2), RED, R)                                                 # a red plate on its side
    g.box(c - d * 2.9, (0.3, 3.4, 4.0), BRASS, R)
    zs = (0.0,) if t == 1 else (-0.95, 0.95)
    L = 7.0 if t < 3 else 8.4
    for z in zs:
        b0 = c + d * 2.8 + e * z + UP * 0.2
        g.cyl(b0, b0 + d * L, 0.5, M_STEEL, seg=8)
        g.cyl(b0, b0 + d * (L * 0.55), 0.85, M_IRON, seg=10)                                     # the jacket
        for k in (0.9, 2.1, 3.3):
            g.cyl(b0 + d * k, b0 + d * (k + 0.35), 0.9, M_HOLE, seg=10)
        g.cyl(b0 + d * L, b0 + d * (L + 1.0), 0.75, M_DIRON, seg=8)                              # the brake
        g.ell(b0 + d * (L + 1.05), (0.08, 0.42, 0.42), M_HOLE, R)
    if t >= 2:                                                                                   # the gun shield
        s0 = c + d * 2.9
        g.box(s0 + UP * 0.4, (0.55, 4.6, 5.6), M_DIRON, R @ rot_z(0.25))
        g.box(s0 + UP * 2.6 + d * 0.5, (0.6, 0.55, 5.8), M_IRON, R @ rot_z(0.25))
        rivets(g, [s0 + d * 0.35 + UP * 1.6 + e * z for z in (-2.2, 2.2)], r=0.28)
    if t >= 3:
        dm = c + e * 3.1 - d * 0.6                                                               # the drum
        g.cyl(dm - e * 1.0, dm + e * 1.0, 2.4, M_IRON, seg=16)
        g.cyl(dm + e * 1.0, dm + e * 1.25, 1.9, BRASS, seg=16)
        g.cyl(dm + e * 1.25, dm + e * 1.45, 0.6, M_STEEL, seg=8)
        sg = c + UP * 2.6 - d * 0.8                                                              # the sight
        g.cyl(sg, sg + d * 2.8, 0.5, M_DIRON, seg=8)
        g.cyl(sg + d * 2.8, sg + d * 3.1, 0.55, GLASS, seg=8)
        g.cyl(sg - UP * 0.7, sg, 0.28, M_IRON, seg=4)
    return ["pauldron_f", "arm_f.ball", "head", "chest", "back", "boiler", "stacks", "pauldron_n"]


# ---------------------------------------------------------------- Клешня
def claw(G, A, t, g="m"):
    """A jointed arm out of the back, up over the near pauldron, its clamp held out ahead of the face: I — two
    jaws; II — a longer reach, toothed jaws, a second ram; III — three jaws closed by a brass screw."""
    g = G[g]
    s = 1.0 if t == 1 else 1.2
    hlo, hhi = A["head"]
    z = A["at"].get("claw_z", A["sh"][2] * 0.35)
    crown = max(hhi[1], A["line"])
    root = arr((A["rear"] + 2.0, A["line"] - 1.0, z))
    j1 = arr((hlo[0] - 1.0, crown + 3.5 * s, z + 0.8))                                          # the shoulder joint
    j2 = arr((hhi[0] + 2.0 + 2.0 * s, crown + 1.0 * s, z + 1.4))                                # the wrist
    g.box(root - arr((0.4, 0.6, 0)), (3.2, 2.4, 3.2), M_DIRON)
    axle(g, root, 1.4, 2.6, 1)
    g.cyl(root, j1, 0.9, M_IRON, seg=8)
    ram(g, root + arr((-1.4, 0.2, 0.2)), lerp(root, j1, 0.8) + arr((-0.8, 0, 0)), 0.45)
    axle(g, j1, 1.2, 2.4, 1)
    g.cyl(j1, j2, 0.8, M_IRON, seg=8)
    g.box(lerp(j1, j2, 0.45) + UP * 0.6, (4.0 * s, 0.5, 1.4), M_DIRON, frame_of(unit(j2 - j1), UP))
    if t >= 2:
        ram(g, j1 + UP * 1.4, lerp(j1, j2, 0.7) + UP * 0.9, 0.4)
    d = unit(arr((1.0, -0.55, 0.1)))
    R = frame_of(d, UP)
    up, e = R[:, 1], R[:, 2]
    g.ell(j2, (1.2, 1.2, 1.2), M_DIRON)
    palm = j2 + d * 1.4
    g.cyl(j2, palm, 1.3, M_IRON, seg=10)
    jaws = [up, -up] if t < 3 else [up, -unit(up * 0.5 + e * 0.87), -unit(up * 0.5 - e * 0.87)]
    L = 2.8 * s
    for v in jaws:                                                                               # each jaw: out, then in
        a = palm + v * 0.7
        m = a + d * L * 0.55 + v * 1.4
        tip = a + d * L + v * 0.2
        g.cyl(a, m, 0.42, M_DIRON, seg=6)
        g.cyl(m, tip, 0.36, M_STEEL, seg=6)
        spike(g, tip, tip - v * 0.9 + d * 0.2, 0.3, M_STEEL)
        if t >= 2:                                                                               # teeth inside
            for k in (0.35, 0.65):
                q = lerp(a, tip, k) + v * (0.6 if k < 0.5 else 0.9)
                spike(g, q, q - v * 0.7, 0.18, M_STEEL)
    if t >= 3:                                                                                   # the closing screw
        g.cyl(j2 - d * 1.2, j2 - d * 2.8, 0.55, BRASS, seg=8)
        for k in (1.4, 2.0, 2.6):
            g.cyl(j2 - d * k, j2 - d * (k + 0.2), 0.75, BRASS, seg=8)
        g.cyl(j2 - d * 2.8 - e * 1.0, j2 - d * 2.8 + e * 1.0, 0.25, M_IRON, seg=4)
    return ["back", "boiler", "pauldron_n", "arm_n.ball", "head", "chest", "hose", "stacks", "spine"]


# ---------------------------------------------------------------- Ракетный короб
def rockets(G, A, t, g="m"):
    """A launcher box on a bracket on the back, its tubes up and forward over the shoulders: I — four tubes;
    II — six, armoured sides; III — nine, a hood over the mouths, a rocket's red nose showing in each."""
    g = G[g]
    nz, ny = (2, 2) if t == 1 else (3, 2) if t == 2 else (3, 3)
    d = unit(arr((0.75, 1.0, 0.0)))
    R = frame_of(d, unit(arr((-1.0, 0.75, 0.0))))
    up, e = R[:, 1], R[:, 2]
    z = A["at"].get("rockets_z", -A["sh"][2] * 0.45)
    c = arr((A["rear"] + 1.0, A["line"] + 2.4 + A["at"].get("rockets_up", 0.0), z))
    for dz in (-1.2, 1.2):                                                                       # the bracket's struts
        g.cyl(arr((A["rear"] + 2.4, A["line"] - 2.4, z + dz)), c - d * 1.6 + arr((0, 0, dz)), 0.45, M_DIRON, seg=6)
    axle(g, c - d * 1.8 - arr((0.4, 0.6, 0)), 1.0, 3.2, 1)
    p, L = 1.7, 6.4
    W, H = nz * p + 0.6, ny * p + 0.6
    g.box(c, (L, H, W), M_DIRON, R)                                                              # the box
    g.box(c + d * (L / 2 - 0.3), (0.6, H + 0.2, W + 0.2), M_IRON, R)                             # its front frame
    g.box(c - d * (L / 2 - 0.3), (0.6, H + 0.2, W + 0.2), M_IRON, R)
    for i in range(nz):
        for j in range(ny):
            m = c + d * (L / 2 + 0.05) + e * ((i - (nz - 1) / 2) * p) + up * ((j - (ny - 1) / 2) * p)
            g.ell(m, (0.12, 0.66, 0.66), M_HOLE, R)
            if t >= 3:
                g.ell(m - d * 0.2, (0.5, 0.42, 0.42), RED, R)
    if t >= 2:                                                                                   # armoured sides
        for sg in (1, -1):
            g.box(c + e * sg * (W / 2 + 0.25), (L + 0.4, H + 0.6, 0.4), M_IRON, R)
        rivets(g, [c + e * (W / 2 + 0.5) + d * k + up * (H / 2 - 0.3) for k in (-2.2, 0.0, 2.2)], r=0.25)
    if t >= 3:                                                                                   # the hood
        g.box(c + d * (L / 2 + 0.8) + up * (H / 2 + 0.1), (2.0, 0.4, W + 0.8), M_IRON, R)
    for k in (-1.6, 1.6):                                                                        # hazard bands
        g.box(c + d * k, (0.5, H + 0.08, W + 0.08), BRASS, R)
    return ["back", "boiler", "head", "stacks", "pauldron_n", "pauldron_f", "chest", "hose", "spine"]


# ---------------------------------------------------------------- Многоствольник (Орудие)
def gatling(G, info, t, g="m"):
    """The near cannon made a rotary gun: barrels in clamps round its bore, a drive drum with a brass gear at its
    breech: I — four barrels; II — six, longer; III — six with a heat shroud, their muzzles red-hot."""
    g = G[g]
    n = info["n"]
    c, d, u = n["c"], n["d"], n["up"]
    e = unit(np.cross(d, u))
    nb = 4 if t == 1 else 6
    b0, b1 = c + d * 5.2, c + d * (19.0 + (3.0 if t == 1 else 4.6))
    g.cyl(c + d * 4.2, c + d * 6.4, 2.6, M_DIRON, seg=14)                                        # the drive drum
    g.cyl(c + d * 5.0, c + d * 5.6, 2.9, BRASS, seg=16)
    for i in range(14):
        a = 2 * np.pi * i / 14
        g.ell(c + d * 5.3 + (u * np.cos(a) + e * np.sin(a)) * 3.0, (0.3, 0.3, 0.3), BRASS)
    for i in range(nb):
        a = 2 * np.pi * i / nb + 0.3
        o = (u * np.cos(a) + e * np.sin(a)) * 1.95
        g.cyl(b0 + o, b1 + o, 0.5, M_STEEL if i % 2 else M_DIRON, seg=6)
        g.ell(b1 + o + d * 0.05, (0.06, 0.3, 0.3), M_HOLE, np.column_stack([d, u, e]))
        if t >= 3:
            g.cyl(b1 + o - d * 1.4, b1 + o, 0.52, HOT, seg=6)
    for k in ((11.0, 18.4) if t < 3 else (10.0, 14.0, 18.4)):                                     # the clamps
        g.cyl(c + d * k, c + d * (k + 0.8), 2.65, M_DIRON, seg=14)
    g.cyl(b1 - d * 2.6, b1 - d * 1.8, 2.55, M_IRON, seg=14)
    if t >= 3:                                                                                   # the heat shroud
        g.cyl(c + d * 19.2, c + d * 21.2, 2.75, M_DIRON, seg=14)
        for k in (19.6, 20.4):
            g.cyl(c + d * k, c + d * (k + 0.3), 2.8, M_HOLE, seg=14)
    return ["item_n", "hand_n", "arm_n", "item_f"]


# ---------------------------------------------------------------- Гарпун
def harpoon(G, A, t, g="m"):
    """A swivel harpoon gun on the near pauldron, a barbed head in its mouth and a basket of line behind it:
    I — a plain barbed head; II — a longer gun, a sight; III — a toggling head with flukes, an air bottle."""
    g = G[g]
    b = A["pt_n"] + arr((-0.4, 0, 0.4))
    d = unit(arr((1.0, 0.12, 0.08)))
    R = frame_of(d, UP)
    e = R[:, 2]
    lift = A["at"].get("harpoon_up", 0.0)
    g.cyl(b - UP * 0.3, b + UP * 1.0, 1.6, M_DIRON, seg=10)                                     # the swivel
    g.cyl(b + UP * 1.0, b + UP * (2.2 + lift), 0.6, M_IRON, seg=6)
    c = b + UP * (2.8 + lift)
    L = 7.0 if t == 1 else 8.6
    g.cyl(c - d * 2.6, c + d * L, 0.85, M_DIRON, seg=10)                                        # the barrel
    g.cyl(c - d * 2.6, c - d * 1.2, 1.15, M_IRON, seg=10)                                       # the breech
    g.cyl(c + d * (L - 0.6), c + d * L, 1.05, M_IRON, seg=10)
    g.box(c - d * 3.6 - UP * 0.4, (2.2, 1.0, 0.9), WOOD, R)                                     # the stock and its grip
    g.cyl(c - d * 3.4, c - d * 3.4 - UP * 1.4, 0.35, WOOD, seg=6)
    m = c + d * (L + 0.2)
    g.cyl(m, m + d * 1.4, 0.3, M_STEEL, seg=6)                                                   # the shaft out of it
    head = m + d * 1.4
    if t < 3:
        g.cyl(head, head + d * 2.4, 0.75, EDGE, r1=0.05, seg=6)                                  # a barbed head
        for v in (UP, -UP):
            spike(g, head + d * 0.9, head - d * 0.4 + v * 1.1, 0.25, EDGE)
    else:
        g.cyl(head, head + d * 3.0, 0.9, EDGE, r1=0.05, seg=6)                                   # a toggle head, flukes
        for v in (UP, -UP, e):
            spike(g, head + d * 1.2, head - d * 0.6 + v * 1.5, 0.3, EDGE)
    bk = b - d * 2.2 + e * 0.6 + UP * 0.6                                                        # the line basket
    g.cyl(bk, bk + UP * 1.8, 1.6, WOOD, seg=12)
    for k in (0.3, 0.9, 1.5):
        g.cyl(bk + UP * k, bk + UP * (k + 0.35), 1.45, ROPE, seg=12)
    pts = [bk + UP * 1.9 + e * 0.4, lerp(bk + UP * 1.9, m, 0.4) - UP * 0.8, m - d * 0.4 - UP * 0.5]
    for a_, b_ in zip(pts, pts[1:]):
        g.cyl(a_, b_, 0.16, ROPE, seg=3)
    if t >= 2:
        sg = c + UP * 1.2 + d * 1.0
        g.cyl(sg, sg + UP * 0.8, 0.18, M_IRON, seg=4)
        g.box(sg + UP * 0.9, (0.3, 0.5, 0.3), BRASS)
    if t >= 3:                                                                                   # the air bottle under it
        ab = c - UP * 1.6 + d * 1.4
        g.cyl(ab - d * 2.0, ab + d * 2.0, 0.8, BRASS, seg=10)
        g.ell(ab + d * 2.0, (0.6, 0.8, 0.8), BRASS)
        g.cyl(ab - d * 2.0, c - d * 1.6, 0.18, M_DIRON, seg=4)
    return ["pauldron_n", "arm_n.ball", "head", "chest", "hose", "arm_n", "boiler", "back"]


# ---------------------------------------------------------------- Цепная пила
def chainsaw(G, A, t, g="m"):
    """A chain saw slung under the near forearm, its bar out past the fist: an engine on the forearm with a pull
    cord and an exhaust, a toothed chain round a bar: I — a short bar; II — longer, a hand guard;
    III — a second bar beside the first, the engine's stack hot."""
    g = G[g]
    d, u, e = forearm(A)
    el, w = A["el"], A["w"]
    eng = lerp(el, w, 0.4) - u * 1.9 + e * 1.4
    R = np.column_stack([d, u, unit(np.cross(d, u))])
    g.box(eng, (4.2, 2.4, 2.4), M_DIRON, R)                                                     # the engine
    g.box(eng + e * 1.25, (3.4, 1.8, 0.2), RED, R)
    for k in (-1.2, 0.0, 1.2):                                                                  # its cooling fins
        g.box(eng + d * k - u * 1.3, (0.3, 0.3, 2.2), M_IRON, R)
    g.cyl(eng - d * 2.1, eng - d * 2.7, 0.6, BRASS, seg=8)                                       # the pull cord's handle
    g.cyl(eng + u * 1.2 - d * 1.2, eng + u * 2.6 - d * 1.6, 0.35, HOT if t >= 3 else M_DIRON, seg=6)   # the exhaust
    for a_ in (eng + d * 1.4, eng - d * 1.4):                                                   # clamps round the forearm
        g.cyl(a_ + u * 1.8 - e * 1.4, a_ + u * 0.4 - e * 0.2, 0.3, M_IRON, seg=4)
    L = 8.0 if t == 1 else 10.0
    bd = unit(d + arr((1.1, -0.25, 0.0)))                                                      # out ahead, wherever the arm is
    bu = unit(UP - bd * bd[1])
    bars = [0.0] if t < 3 else [0.0, 1.1]
    for z in bars:
        b0 = w - u * 2.0 + e * (1.5 + z)
        b1 = b0 + bd * L
        Rb = frame_of(bd, bu)
        g.box(lerp(b0, b1, 0.5), (L, 2.0, 0.4), M_STEEL, Rb)                                     # the bar
        g.box(lerp(b0, b1, 0.5), (L - 0.6, 0.5, 0.45), M_DIRON, Rb)
        g.cyl(b1 - e * 0.2, b1 + e * 0.2, 1.0, M_STEEL, seg=10)                                  # its nose
        n = int(L / 0.75)
        for i in range(n + 1):                                                                   # the chain's teeth
            p = b0 + bd * (i * L / n)
            for v in (bu, -bu):
                g.box(p + v * 1.12, (0.5, 0.45, 0.55), SAW, Rb)
        for k in range(5):
            a_ = -np.pi / 2 + k * np.pi / 4
            g.box(b1 + (bd * np.cos(a_) + bu * np.sin(a_)) * 1.15, (0.45, 0.45, 0.55), SAW, Rb)
    if t >= 2:                                                                                   # the hand guard
        gp = w - u * 0.6 + e * 1.6 + d * 0.6
        g.cyl(gp + u * 1.4, gp - u * 1.6, 0.3, M_IRON, seg=6)
        g.cyl(gp + u * 1.4, gp + u * 1.4 - d * 1.6, 0.3, M_IRON, seg=6)
    return ["arm_n", "hand_n", "item_n", "hammer", "arm_n.ram", "leg_n", "pelvis"]


# ---------------------------------------------------------------- Пневмомолот
def piledriver(G, A, t, g="m"):
    """A pneumatic pile driver on top of the near forearm: a cylinder, a rod, a flat iron ram ahead of the fist;
    I — a short stroke; II — a bigger ram, an air line to the back; III — a recoil spring and a pressure gauge."""
    g = G[g]
    d, u, e = forearm(A)
    el, w = A["el"], A["w"]
    s = 1.0 if t == 1 else 1.2
    d = unit(d + arr((1.1, -0.25, 0.0)))                                                      # it strikes ahead, whatever the arm does
    u = unit(UP - d * d[1])
    a = el + u * 1.2 + e * 1.8                                                                   # along the forearm's outer side
    b = a + d * max(5.0, np.linalg.norm(w - el) * 0.9)
    R = frame_of(d, u)
    g.cyl(a, b, 1.35 * s, BRASS, seg=12)                                                         # the cylinder
    for k in (0.12, 0.88):
        g.cyl(lerp(a, b, k), lerp(a, b, k) + d * 0.5, 1.6 * s, M_DIRON, seg=12)
    for p in (lerp(a, b, 0.3), lerp(a, b, 0.7)):                                                # straps to the forearm
        g.box(p - u * 1.0, (0.6, 2.2, 2.6), M_IRON, R)
    g.cyl(b, b + d * 2.6, 0.5, M_STEEL, seg=8)                                                   # the rod
    r0 = b + d * 2.6
    g.box(r0 + d * 1.1 * s, (2.2 * s, 3.8 * s, 3.8 * s), M_DIRON, R)                             # the ram
    g.box(r0 + d * (2.2 * s + 0.2), (0.4, 3.2 * s, 3.2 * s), M_IRON, R)                          # its striking face, framed
    g.box(r0 + d * (2.2 * s + 0.25) + u * 1.45 * s, (0.42, 0.4, 3.2 * s), EDGE, R)               # worn bright on top only
    rivets(g, [r0 + d * 1.1 * s + (u * y + e * z) * 1.4 * s for y in (-1, 1) for z in (-1, 1)], r=0.3)
    if t >= 2:                                                                                   # the air line
        pts = [a - d * 0.3, a - d * 1.6 + u * 1.6, A["sh"] + arr((-3.0, 3.0, -1.0))]
        for p, q in zip(pts, pts[1:]):
            g.cyl(p, q, 0.35, M_DIRON, seg=6)
    if t >= 3:
        for k in range(5):                                                                       # the recoil spring
            p = lerp(a, b, 0.2 + k * 0.13)
            g.cyl(p, p + d * 0.25, 1.55 * s, BRASS, seg=12)
        gg = lerp(a, b, 0.5) + u * 1.7 * s
        g.cyl(gg - u * 0.3, gg + u * 0.3, 0.8, BRASS, seg=10)                                    # the gauge
        g.ell(gg + u * 0.35, (0.65, 0.08, 0.65), GLASS)
    return ["arm_n", "hand_n", "item_n", "hammer", "arm_n.ram", "arm_n.ball", "pauldron_n", "hose", "chest", "head"]


# ---------------------------------------------------------------- Коса-маятник
def scythe(G, A, t, g="m"):
    """A swing arm on a hub at the near hip, a long curved blade at its end held forward at the knees, swept
    round the golem: I — one blade; II — longer, a counterweight behind; III — a second blade behind for the
    back stroke."""
    g = G[g]
    hub = arr((0.0, A["hip"] - 1.0, A["hz"] + 5.0))
    g.cyl(hub - arr((0, 0, 1.4)), hub + arr((0, 0, 0.8)), 2.0, M_DIRON, seg=14)                # the hub
    g.cyl(hub + arr((0, 0, 0.8)), hub + arr((0, 0, 1.4)), 0.9, BRASS, seg=10)
    for i in range(8):
        a = 2 * np.pi * i / 8
        g.box(hub + arr((np.cos(a) * 2.1, np.sin(a) * 2.1, 0.2)), (0.6, 0.6, 0.8), M_IRON, rot_z(a))
    L = 10.0 if t == 1 else 12.0
    arms = [(arr((1.0, -0.2, -0.3)), 1)] + ([(arr((-1.0, -0.2, 0.25)), -1)] if t >= 3 else [])
    for d, sg in arms:
        d = unit(d)
        tip = hub + d * L
        g.cyl(hub, tip, 0.6, WOOD, seg=6)                                                        # the snath
        g.cyl(tip - d * 0.7, tip + d * 0.5, 0.85, M_IRON, seg=8)                                  # the collar
        # the blade: out of the collar, curving back and down, its edge forward
        side = unit(np.cross(d, UP))
        pts = [tip + d * 0.3]
        n = 7
        for k in range(1, n + 1):
            a_ = k / n
            pts.append(tip + d * (0.6 - 6.5 * a_ * a_) - UP * (1.2 + 5.6 * a_) + side * (0.8 * a_))
        for i, (p, q) in enumerate(zip(pts, pts[1:])):
            w_ = 1.5 * (1 - i / (n + 1))
            Rb = frame_of(unit(q - p), side)
            g.box(lerp(p, q, 0.5) - d * w_ * 0.4, (np.linalg.norm(q - p) + 0.35, w_ * 1.6, 0.35), M_STEEL, Rb)
            g.box(lerp(p, q, 0.5) + d * w_ * 0.5, (np.linalg.norm(q - p) + 0.25, 0.45, 0.38), EDGE, Rb)
    if t == 2:                                                                                   # the counterweight
        cw = hub + unit(arr((-1.0, 0.3, 0.1))) * 4.0
        g.cyl(hub, cw, 0.5, M_IRON, seg=6)
        g.ell(cw, (1.4, 1.4, 1.4), M_DIRON)
    return ["leg_n", "pelvis", "leg_n.ram", "robe", "hammer", "hand_n", "arm_n", "item_n", "leg_f"]


# the run's key -> (builder, the frames it goes on in the art); the Gun's gatling is on its cannon
WEAPONS = {"turret": turret, "claw": claw, "rockets": rockets, "harpoon": harpoon, "chainsaw": chainsaw,
           "piledriver": piledriver, "scythe": scythe}
ANY = ("Страж", "Мудрец", "Горн", "Орудие", "Механик", "Каменщик", "Отец колосса", "Маньяк")
MELEE = ("Страж", "Горн", "Отец колосса")
ON = {"turret": ANY, "claw": ANY, "rockets": ANY, "gatling": ("Орудие",), "harpoon": MELEE, "chainsaw": MELEE,
      "piledriver": MELEE, "scythe": ("Страж", "Отец колосса")}


def put(G, info, key, t, guard=False, g="m", frame=None):
    """Bolt the weapon `key` at level t on a body built by frame_modules.golem (or the Guard's guard_idle)."""
    if key == "gatling":
        return [(g, p) for p in gatling(G, info, t, g)]
    A = anchors(G, info, guard, frame)
    k = A["at"].get("k", 1.0)
    if k == 1.0:
        allow = WEAPONS[key](G, A, t, g)
    else:                                                                   # built at its size, grown about its mount
        from humanoid import Parts
        T = Parts()
        allow = WEAPONS[key](T, A, t, g)
        p = PIVOT[key](A)
        G[g].extend(T[g].transformed(t=-p).scaled(k).transformed(t=p))
    return [(g, p) for p in allow]


def parts(frame, key, t=1, A=None):
    """The frame wearing the weapon: (G, allow)."""
    if frame == "Страж":
        import guard_modules as GM
        import humanoid as HM
        G, info = HM.guard_idle(GM.P)
        return G, list(HM.ALLOWED) + put(G, info, key, t, guard=True, g="m_w", frame=frame)
    G, info, allow = FM.golem(frame, A=A)
    return G, allow + put(G, info, key, t, frame=frame)


def render_of(frame, G, k):
    if frame == "Страж":
        from r3d import render
        from golem6 import STYLE1
        w, h, ox, oy = int(96 * k), int(86 * k), int(40 * k), int(76 * k)
        spr = rim_light(render(G.model().scaled(k), w, h, ox, oy, **STYLE1), col="#b8bcc6", k=0.55)
        spr.ox, spr.oy = ox, oy
        return spr
    return FM.render_parts(G, frame, k)


if __name__ == "__main__":
    import sys
    from PIL import Image
    from paths import out
    frames = [sys.argv[1]] if len(sys.argv) > 1 else ["Страж", "Орудие"]
    keys = sys.argv[2:]
    rows = []
    for frame in frames:
        for key in (keys or [k for k, fr in ON.items() if frame in fr]):
            if frame not in ON[key]:
                continue
            row = []
            for t in (1, 2, 3):
                G, allow = parts(frame, key, t)
                im = render_of(frame, G, 2.4).image(1)
                bb = im.getbbox()
                row.append(im.crop((bb[0] - 4, bb[1] - 4, bb[2] + 4, bb[3] + 4)))
            rows.append(row)
    lines = [rows[i:i + 2] for i in range(0, len(rows), 2)]
    W = max(sum(sum(i.width + 10 for i in r) + 30 for r in ln) for ln in lines)
    H = sum(max(max(i.height for i in r) for r in ln) + 12 for ln in lines)
    sheet = Image.new("RGBA", (W, H), (52, 46, 58, 255))
    y = 0
    for ln in lines:
        x, h = 0, max(max(i.height for i in r) for r in ln)
        for r in ln:
            for i in r:
                sheet.alpha_composite(i, (x, y + h - i.height))
                x += i.width + 10
            x += 30
        y += h + 12
    sheet.save(out("weapon_modules_check.png"))
    print(out("weapon_modules_check.png"))
