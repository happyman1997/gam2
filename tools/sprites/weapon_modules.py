"""The Founder's weapons on the golems (finds.ron, «Оружие Литейщика»): each a part bolted on where the half-turned
view sees it, at levels I–III, on the humanoid frames (golems_h) and on the Guard (humanoid.py) alike. The run puts
them on any frame (the turret, the claw, the rockets), on the Gun only (the gatling), or on the melee frames (the
harpoon, the chain saw, the pile driver, the scythe); the older modules the same way (the flail, the ram, the spark
hammer, the torch, the lightning rod, the hot plates on any golem; the coil on the Inventor, the Sage and the Forge,
the catapult on the Maniac and the Gun); module_overlays.py bakes each as a layer over the frame.

Where each goes, so that two of them on one golem do not sit in one place:
    turret     — on the far pauldron, over the head's shoulder;   rockets — a launcher box on the back;
    claw       — a jointed arm out of the back over the near pauldron, its clamp ahead of the face;
    harpoon    — a swivel gun on the near pauldron, a line basket behind it;
    chainsaw   — under the near forearm, the bar out past the fist;  piledriver — on top of the near forearm;
    scythe     — a swing arm from the near hip, the blade forward at the knees;
    gatling    — a barrel cluster round the Gun's near cannon;
    flail      — a cuff on the near wrist, the chain and the ball hanging;  ram — a wedge on the chest;
    spark      — a flint-headed hammer in the outer fist;  rod — a copper mast on the back, its cable to the ground;
    torch, hot — flames, red seams over the body;  a_coil — on a pauldron;  c_catapult — a bucket over the head;
    tracks, c_saw, a_spring — on the feet (a tread round each, a saw beside each, a coil behind each heel);
    a_mirror   — a dish on the breast;  anchor — behind the Guard's near hip;  magnet — on the Gorn's breast;
    buffer     — a slug magazine beside the Gun's cannon;
    w_*        — the Architect's buildings folded on the back: the Gun's loophole tower, the Guard's wall slabs (a V),
                 gate leaves (above the head) and press (over the head), the Gorn's tar pot, the Sage's lightning mast,
                 the Mechanic's jib and forge.
At III each gets a new look as well as size: a gun shield and drum, a third jaw, a hood and a loaded rocket, the
hot barrels, a toggle-head, a second bar, a recoil spring, a second blade.

    python3 tools/sprites/weapon_modules.py [frame] [keys…]   -> out/weapon_modules_check.png
"""
import numpy as np
from kit import *
from r3d import Mat, rot_x, rot_z, rot_y, I3
from golem6 import M_IRON, M_DIRON, M_STEEL, M_HOLE, spike, tbox
from golems_h import arr, unit, lerp, rivets, ram, axle, SAW, rim_light
import frame_modules as FM
import golems_h as GH
import leaders_h as LH
from frame_modules import BRASS, HOT, CHAIN, RED, ROPE, GLASS, box_of, top_at

GH.BY_NAME.setdefault("Изобретатель", LH.INVENTOR)          # the Inventor carries his coil: built like the frames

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
    feet = []
    for i, leg in enumerate(info.get("legs") or []):                       # each foot's box: the leg below its ankle
        feet.append(foot_box(G, ("leg_n", "leg_n.ram") if i == 0 else ("leg_f", "leg_f.ram"), leg[2][1] + 0.6))
    return dict(sh=sh, el=el, w=w, rear=back[0][0], head=box_of(G, "head"), hip=hip, hz=hz, guard=guard, feet=feet,
                pt_n=pt_n, pt_f=pt_f, line=max(pt_n[1], pt_f[1]), at=PLACE.get(frame, {}), legs=info.get("legs"),
                front=surface(G, arr((-4.0, sh[1] - 6.0, 0.0)), arr((1.0, 0, 0)), ("chest", "spine", "pelvis", "boiler", "robe"), r=1.2))


def foot_box(G, keys, y_max):
    """The box of the voxels of `keys` below y_max: a foot."""
    from clipcheck import cells, STEP
    c = [np.array(list(cells(G[k])), float) * STEP for k in keys if k in G]
    c = np.concatenate([x for x in c if len(x)]) if c else np.zeros((0, 3))
    c = c[c[:, 1] <= y_max]
    if not len(c):
        return arr((-2.0, 0.0, -1.5)), arr((3.0, y_max, 1.5))
    return c.min(0), c.max(0)


# a body's own room for a weapon, where the common place is taken: the Gorn's chimney stands up from its back, the
# Guard carries its maul over the near shoulder
PLACE = {"Горн": dict(rockets_z=-9.0, claw_z=-4.0, rod_z=5.0), "Страж": dict(rockets_z=-8.5, rockets_up=2.0, claw_z=-1.0, harpoon_up=4.5),
         "Отец колосса": dict(rockets_z=-11.0, k=1.7)}
# what a weapon grows about on a bigger body (the Colossus): its mount
PIVOT = {"turret": lambda A: A["pt_f"], "harpoon": lambda A: A["pt_n"], "chainsaw": lambda A: A["w"],
         "piledriver": lambda A: A["w"], "scythe": lambda A: arr((0.0, A["hip"] - 1.0, A["hz"] + 5.0)),
         "rockets": lambda A: arr((A["rear"] + 1.0, A["line"], 0.0)),
         "claw": lambda A: arr(((A["head"][0][0] + A["head"][1][0]) / 2, A["head"][1][1], 0.0)),
         "flail": lambda A: A["w"], "spark": lambda A: A["w"], "ram": lambda A: A["front"],
         "rod": lambda A: arr((A["rear"], A["line"] - 3.0, 0.0)), "a_mirror": lambda A: A["front"]}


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


# ================================================================ the older modules, on any frame (finds.ron)
COPPER = Mat(ramp("#2a1006", "#5a240e", "#8a4018", "#b8662a", "#e09a50"))
PORC = Mat(ramp("#5a5a62", "#8e8e98", "#bcbcc6", "#dcdce4", "#f6f6fa"))
FLINT = Mat(ramp("#1c1a18", "#363230", "#5a5450", "#827a72", "#aaa096"))
WEDGE = Mat(ramp("#121216", "#22242a", "#363a42", "#525862", "#747b86"))       # a dark forged wedge: lit, still iron
GLOW = Mat(ramp("#3a1006", "#7a2a0c", "#b8501a", "#e88a34", "#ffc070"), emissive=hexc("#ff7a28"), glow_r=5, glow_k=0.3)
BODY = ("chest", "spine", "pelvis", "back", "boiler", "robe", "pauldron_n", "pauldron_f", "head")


def surface(G, p, e, keys, r=1.0):
    """Where a ray from p along e leaves the body: the farthest voxel of `keys` within r of the ray (p if none)."""
    from clipcheck import cells, STEP
    best = 0.0
    for k in keys:
        if k not in G:
            continue
        c = np.array(list(cells(G[k])), float) * STEP
        if not len(c):
            continue
        v = c - p
        s = v @ e
        off = np.linalg.norm(v - np.outer(s, e), axis=1)
        m = (off <= r) & (s > 0)
        if m.any():
            best = max(best, float(s[m].max()))
    return p + e * best


def flames(fx, p, sz, seed=0):
    """A ragged fire standing on p: a main tongue licking back, a lesser one beside it, a wisp above."""
    rnd = np.random.RandomState(seed)
    lean = arr((-0.35, 0, 0))
    a = sz * rnd.uniform(0.85, 1.15)
    fx.ell(p + arr((0, a * 0.8, 0)), (a * 0.85, a * 1.3, a * 0.85), FM.FLAME)
    fx.ell(p + arr((0, a * 2.0, 0)) + lean * a, (a * 0.55, a * 1.0, a * 0.55), FM.FLAME)
    b = a * rnd.uniform(0.5, 0.75)
    o = arr((rnd.uniform(-0.8, 0.8), 0, rnd.uniform(-1.2, 1.2))) * sz
    fx.ell(p + o + arr((0, b * 0.9, 0)), (b * 0.7, b * 1.4, b * 0.7), FM.FLAME)
    fx.ell(p + arr((0, a * 3.1, 0)) + lean * a * 1.8 + o * 0.3, (a * 0.25, a * 0.5, a * 0.25), FM.FLAME)


# ---------------------------------------------------------------- Кистень
def flail(G, A, t, g="m"):
    """A ball on a chain from an iron cuff on the near wrist, hanging forward at the knee: I — a spiked ball;
    II — a bigger ball, more spikes, a longer chain; III — a second chain and ball."""
    g = G[g]
    d, u, e = forearm(A)
    w = A["w"]
    rad = max(0.9, np.linalg.norm(surface(G, w - d * 0.8, e, ("arm_n", "hand_n", "arm_n.ram"), r=0.8) - (w - d * 0.8)))
    g.cyl(w - d * 1.6, w - d * 0.4, rad + 0.35, M_DIRON, seg=12)                              # the cuff
    rivets(g, [w - d * 1.0 + (u * np.cos(a) + e * np.sin(a)) * (rad + 0.4) for a in (0.3, 1.9, 3.5, 5.1)], r=0.28)
    ring = w - d * 1.0 - u * (rad + 0.6)
    g.cyl(ring - d * 0.25, ring + d * 0.25, 0.6, M_IRON, seg=8)
    s = 1.0 if t == 1 else 1.2
    balls = [(arr((3.2, -5.4, 1.6)), 1.0)] + ([(arr((1.0, -4.2, 4.0)), 0.8)] if t >= 3 else [])
    for off, sc in balls:
        b = ring + off * s
        b[1] = max(b[1], 3.2 * s * sc)
        R = 1.9 * s * sc
        FM.chain(g, ring, b + unit(ring - b) * R, r=0.42)
        g.ell(b, (R, R, R), M_DIRON)
        g.cyl(b - arr((0, 0, R * 1.02)), b + arr((0, 0, R * 1.02)), R * 0.55, M_IRON, seg=10)  # the band round it
        dirs = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0.7, 0.7, 0)]
        if t >= 2:
            dirs += [(1, 1, 1), (1, -1, 1), (-1, 1, 1), (1, -1, -1)]
        for v in dirs:
            v = unit(arr(v))
            spike(g, b + v * R * 0.85, b + v * (R + 0.9 * sc), 0.55 * sc, M_IRON)
    return ["arm_n", "hand_n", "item_n", "arm_n.ram", "leg_n", "leg_n.ram", "leg_f", "hammer", "robe", "pelvis"]


# ---------------------------------------------------------------- Таранный нос
def ram_nose(G, A, t, g="m"):
    """An iron wedge on the breast, point forward: I — a plain wedge on a backing plate; II — bigger, riveted;
    III — «Клин»: blades out to the sides."""
    g = G[g]
    y = A["front"][1]
    x = A["front"][0] - 0.4
    L = 4.0 if t == 1 else 5.6
    hw = 3.0 if t == 1 else 3.4
    base = [arr((x, y + hw, -hw)), arr((x, y + hw, hw)), arr((x, y - hw, hw)), arr((x, y - hw, -hw))]
    tip = arr((x + L, y, 0.0))
    g.solid(base + [tip], [[0, 1, 2, 3], [0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]], WEDGE)
    g.box(arr((x - 0.2, y, 0)), (0.6, hw * 2 + 0.6, hw * 2 + 0.6), M_IRON)
    g.cyl(tip - arr((1.0, 0, 0)), tip + arr((0.15, 0, 0)), 0.55, EDGE, r1=0.1, seg=6)                # the worn point
    if t >= 2:
        rivets(g, [arr((x + 0.4, y + yy, zz)) for yy in (-hw + 0.6, hw - 0.6) for zz in (-hw + 0.6, hw - 0.6)], r=0.35)
    if t >= 3:
        for sz in (-1, 1):
            g.solid([arr((x + 1.0, y + 1.0, sz * 2.6)), arr((x + 1.0, y - 1.0, sz * 2.6)), arr((x + 2.4, y, sz * 7.0)),
                     arr((x + 3.0, y, sz * 2.0))], [[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]], WEDGE)
    return ["chest", "spine", "pelvis", "item_n", "item_f", "hand_n", "hand_f", "arm_n", "arm_f", "robe", "boiler", "hose",
            "manip", "leg_n", "leg_f"]


# ---------------------------------------------------------------- Искрящий молот
def spark_hammer(G, A, t, g="m"):
    """A short sledge strapped along the outside of the near fist, its head across beyond the knuckles with flint
    faces: I — the sledge; II — heavier, a copper winding round the haft; III — the faces glowing, sparks."""
    gg = G[g]
    d, u, e = forearm(A)
    w = A["w"]
    rad = max(0.9, np.linalg.norm(surface(G, w, e, ("arm_n", "hand_n", "arm_n.ram"), r=0.8) - w))
    k = 1.0 if t == 1 else 1.3
    a = w + e * (rad + 0.7) - d * 2.4
    b = w + e * (rad + 0.7) + d * 2.6
    gg.cyl(a, b, 0.55, WOOD, seg=6)                                                             # the haft
    for p in (lerp(a, b, 0.25), lerp(a, b, 0.6)):                                                # straps
        gg.cyl(p - d * 0.3, p + d * 0.3, 0.8, M_DIRON, seg=8)
    head = b + d * 0.9 * k
    R = frame_of(d, u)
    gg.box(head, (2.0 * k, 4.6 * k, 2.2 * k), M_IRON, R)
    for sg in (1, -1):
        gg.box(head + u * sg * 2.5 * k, (1.7 * k, 0.6, 1.9 * k), GLOW if t >= 3 else FLINT, R)
    if t >= 2:
        for i in range(5):
            p = lerp(a, b, 0.3 + i * 0.07)
            gg.cyl(p - d * 0.1, p + d * 0.1, 0.72, COPPER, seg=8)
    if t >= 3:
        GH.sparks(G["fx"], head + u * 3.2 * k + d * 0.6, n=6, spread=2.0, seed=9, big=False)
    return ["arm_n", "hand_n", "item_n", "arm_n.ram", "chest", "pelvis", "robe", "hammer"]


# ---------------------------------------------------------------- Живой факел
def torch(G, A, t, g="m"):
    """The golem set alight for the whole battle: I — flames on its shoulders and head; II — on its forearm and
    thighs too; III — wrapped in fire, on its breast and back."""
    fx = G["fx"]
    hlo, hhi = A["head"]
    pts = [A["pt_n"], A["pt_f"], arr(((hlo[0] + hhi[0]) / 2, hhi[1], (hlo[2] + hhi[2]) / 2))]
    if t >= 2:
        pts.append(lerp(A["el"], A["w"], 0.5) + arr((0, 1.4, 0.6)))
        for (h, k, a_, s_) in A["legs"]:
            pts.append(lerp(h, k, 0.5) + arr((0.8, 1.0, s_ * 1.6)))
    if t >= 3:
        y = A["sh"][1] - 5.0
        front = surface(G, arr((-4.0, y, 0.0)), arr((1.0, 0, 0)), BODY, r=1.5)
        pts += [front + arr((0.4, 0, z)) for z in (-2.6, 2.6)]
        pts += [arr((A["rear"] - 0.6, A["line"] - 3.0, z)) for z in (-3.0, 3.0)]
    K = A["at"].get("k", 1.0)
    for i, p in enumerate(pts):
        flames(fx, p, (0.9 + 0.3 * t) * (0.8 if i >= 3 else 1.0) * K, seed=i)
    G[g].ell(A["pt_n"] + arr((0, -0.4, 0)), (1.6, 0.4, 1.6), GLOW)                              # the scorched plates
    G[g].ell(A["pt_f"] + arr((0, -0.4, 0)), (1.6, 0.4, 1.6), GLOW)
    return list(BODY) + ["arm_n", "leg_n", "leg_f"]


# ---------------------------------------------------------------- Громоотвод
def rod(G, A, t, g="m"):
    """A copper lightning rod on a mast up from the back, a cable down to the far heel: I — a spike; II — porcelain
    insulators and a ring; III — a crown of three prongs, a charge sitting on it."""
    gg = G[g]
    hlo, hhi = A["head"]
    z = A["at"].get("rod_z", -3.0)
    root = arr((A["rear"] + 0.8, A["line"] - 3.0, z))
    top = arr((A["rear"] - 0.6, max(hhi[1], A["line"]) + 8.0, z - 0.6))
    gg.box(root, (2.0, 3.0, 2.2), M_DIRON)
    rivets(gg, [root + arr((-1.05, yy, zz)) for yy in (-0.9, 0.9) for zz in (-0.7, 0.7)], r=0.25)
    gg.cyl(root, top, 0.45, COPPER, seg=8)
    gg.cyl(lerp(root, top, 0.35), lerp(root, top, 0.38), 0.75, M_IRON, seg=8)
    dm = unit(top - root)
    if t == 1 or t == 2:
        spike(gg, top, top + dm * 2.6, 0.5, COPPER)
    if t >= 2:
        for k in (0.55, 0.68, 0.81):
            p = lerp(root, top, k)
            gg.cyl(p - dm * 0.2, p + dm * 0.2, 1.0, PORC, seg=10)
        gg.cyl(top - dm * 0.9, top - dm * 0.6, 1.4, BRASS, seg=12)
    if t >= 3:
        side = unit(np.cross(dm, arr((1.0, 0, 0))))
        for v in (arr((0, 0, 0)), side, -side):
            b = top + v * 0.9
            spike(gg, b, b + dm * 2.4 + v * 0.9, 0.38, COPPER)
        G["fx"].ell(top + dm * 2.6, (0.9, 0.9, 0.9), GH.ENERGY)
        from leaders_h import zigzag
        for i, o in enumerate(((1.6, 1.2, 0.8), (-1.2, 1.6, -0.9))):
            zigzag(G["fx"], top + dm * 2.4, top + dm * 2.4 + arr(o), n=3, amp=0.35, seed=i, r=0.16)
    legs = A.get("legs") or []
    if legs:                                                                    # the cable to the ground by the far heel
        h, k, a_, s_ = legs[-1]
        foot = arr((a_[0] - 1.4, 0.6, a_[2] - s_ * 1.0))
        pts = [root + arr((-0.6, -1.0, 0)), arr((A["rear"] - 0.4, (root[1] + foot[1]) * 0.55, (z + foot[2]) / 2)), foot]
        gc = G["ground"]                                                       # not grown with the rod on a big body
        for p, q in zip(pts, pts[1:]):
            gc.cyl(p, q, 0.22, COPPER, seg=5)
        gc.box(foot, (1.4, 0.4, 1.0), COPPER)
    return list(BODY) + ["leg_f", "leg_n", "stacks", "hose", "arm_f", "item_f"]


# ---------------------------------------------------------------- Раскалённая броня
def hot(G, A, t, g="m"):
    """The furnace's heat let into the armour: I — glowing seams down the near forearm and thigh; II — across the
    breast and the near pauldron too; III — the plates themselves red-hot, fire on the shoulders."""
    gg = G[g]
    K = A["at"].get("k", 1.0)
    d, u, e = forearm(A)
    el, w = A["el"], A["w"]
    R = frame_of(d, e)
    L = np.linalg.norm(w - el)
    for s in (0.35, 0.7):
        p = surface(G, lerp(el, w, s), e, ("arm_n", "arm_n.ram", "hand_n"), r=0.8 * K)
        gg.box(p + e * 0.1, (L * 0.3, 0.25 * K, 0.45 * K), HOT, R)
    legs = A.get("legs") or []
    if legs:
        h, k, a_, s_ = legs[0]
        dl = unit(k - h)
        out = unit(arr((0.3, 0, s_)))
        Rl = frame_of(dl, out)
        for s in (0.35, 0.65):
            p = surface(G, lerp(h, k, s), out, ("leg_n", "leg_n.ram", "robe"), r=0.8)
            gg.box(p + out * 0.1, (np.linalg.norm(k - h) * 0.25, 0.25, 0.45), HOT, Rl)
    if t >= 2:
        for dy in (-3.0, -6.5):
            y = A["sh"][1] + dy
            p = surface(G, arr((-4.0, y, 0.0)), arr((1.0, 0, 0)), ("chest", "spine", "pelvis", "boiler", "robe"), r=1.2)
            gg.box(p + arr((0.1, 0, 0)), (0.3, 0.45, 5.0), HOT, rot_z(-0.1))
        gg.box(A["pt_n"] + arr((0, 0.05, 0)), (3.6, 0.3, 0.5), HOT)
        for i, o in enumerate(((2.0, 6.0, 1.5), (-1.5, 8.0, -1.5))):
            G["fx"].ell(A["pt_n"] + arr(o) * arr((1, 0.6, 1)), (1.6, 2.2, 1.6),
                        Mat(ramp("#2a1a14", "#4a2e22", "#6e4632", "#96644a", "#c08a68"), dither=True))
    if t >= 3:
        p = surface(G, lerp(el, w, 0.5), e, ("arm_n", "arm_n.ram"), r=0.8)
        gg.box(p + e * 0.05, (L * 0.5, 0.2, 2.0), GLOW, frame_of(d, e))
        if legs:
            p = surface(G, lerp(h, k, 0.5), out, ("leg_n", "leg_n.ram", "robe"), r=0.8)
            gg.box(p + out * 0.05, (np.linalg.norm(k - h) * 0.45, 0.2, 2.2), GLOW, Rl)
        for p in (A["pt_n"], A["pt_f"]):
            flames(G["fx"], p, 1.0)
    return ["arm_n", "arm_n.ram", "hand_n", "leg_n", "leg_n.ram", "chest", "pauldron_n", "spine", "pelvis", "robe",
            "boiler", "item_n"]


# ---------------------------------------------------------------- Грозовая катушка (the Sage, the Gorn, the Inventor)
def coil(G, info, t, g="m"):
    """A Tesla coil on the near shoulder (augments.coil): I — the coil; II — bigger, a second toroid; III — arcs
    off it all round."""
    import augments as AU
    spot = 1 if "pauldron_n" not in G else 0
    allow = AU.coil(G, info["S"], info["A"], info, False, spot)
    lo, hi = box_of(G, "aug")
    top = arr(((lo[0] + hi[0]) / 2, hi[1], (lo[2] + hi[2]) / 2))
    if t >= 2:
        G["aug"].ell(top - arr((0, 1.6, 0)), (2.0, 0.5, 2.0), FM.BRASS)
        G["aug"].ell(top - arr((0, 1.6, 0)), (1.2, 0.55, 1.2), M_DIRON)
    if t >= 3:
        from leaders_h import zigzag
        for i, o in enumerate(((3.0, 0.6, 1.6), (-2.6, 1.2, -1.4), (0.6, 2.6, 2.4), (2.0, -1.4, -2.2))):
            zigzag(G["fx"], top, top + arr(o), n=4, amp=0.45, seed=10 + i, r=0.18)
        G["fx"].ell(top, (1.0, 1.0, 1.0), GH.ENERGY)
    return [p for _, p in allow]


# ---------------------------------------------------------------- Голова-катапульта (the Gun, the Maniac)
def catapult(G, info, t, g="m"):
    """A torsion catapult (constructs.catapult) bolted on the head, its arm cocked back: I — wooden cheeks;
    II — a longer arm, iron-banded cheeks; III — a lump of scrap red-hot in its cup."""
    import constructs as CO
    from r3d import Model, I3
    hlo, hhi = box_of(G, "head")
    base = arr(((hlo[0] + hhi[0]) / 2 - 0.6, hhi[1] - 0.4, (hlo[2] + hhi[2]) / 2))
    q = 1.4                                                                  # big enough to read as a war engine
    L = 7.0 if t == 1 else 8.0
    T = Model()
    c = CO.catapult(T, (0, 0, 0), -0.95, cup_scrap=True, L=L)
    if t >= 2:
        for z in (-1.7, 1.7):
            for yy in (1.2, 3.2):
                T.box(arr((0, yy, z)), (2.8, 0.4, 0.7), M_IRON)
        rivets(T, [arr((1.35, yy, z)) for yy in (1.2, 3.2) for z in (-1.7, 1.7)], r=0.25)
    if t >= 3:
        T.ell(c["cup"] + c["d"] * 0.9, (1.25, 0.95, 1.15), GLOW)
    G[g].extend(T.scaled(q).transformed(I3, base))
    if t >= 3:
        GH.sparks(G["fx"], base + (c["cup"] + c["d"] * 1.6) * q, n=4, spread=1.4, seed=5, big=False)
    return ["head", "chest", "back", "pauldron_n", "pauldron_f", "manip", "spine", "item_f", "hammer"]


# ================================================================ the new modules: legs, chest, the Architect's buildings
MORTAR = Mat(ramp("#141218", "#24222a", "#36333e", "#4a4652", "#5e5a66"))
TAR = Mat(ramp("#060506", "#100c0c", "#1e1614", "#302420", "#4a3830"))
LEATHER = Mat(ramp("#1a0e08", "#2e1a0e", "#4a2c16", "#6a4224", "#8a5a34"))


def legs_of(A):
    return A.get("legs") or []


def helix(g, base, top, r, turns, wire, mat, step=10):
    """A coil spring from base to top: a wire of radius `wire` round the axis at r."""
    d = top - base
    ax = unit(d)
    p1 = unit(np.cross(ax, arr((0, 0, 1.0)))) if abs(ax[2]) < 0.9 else unit(np.cross(ax, arr((1.0, 0, 0))))
    p2 = np.cross(ax, p1)
    n = max(4, int(turns * step))
    pts = [base + d * (i / n) + (p1 * np.cos(2 * np.pi * turns * i / n) + p2 * np.sin(2 * np.pi * turns * i / n)) * r
           for i in range(n + 1)]
    for p, q in zip(pts, pts[1:]):
        g.cyl(p, q, wire, mat, seg=5)


def slab(g, c, size, t, R=I3, spikes=True):
    """A piece of a building folded for the march, by the module's level: I — planks and straps; II — dressed stone
    in courses; III — an iron plate, riveted, spiked along the top. x is its thickness, y up, z across."""
    sx, sy, sz = size
    X, Y, Z = R[:, 0], R[:, 1], R[:, 2]
    if t == 1:
        n = max(2, int(round(sz / 1.5)))
        w = sz / n
        for i in range(n):
            g.box(c + Z * (-sz / 2 + w * (i + 0.5)) + Y * (0.2 if i % 2 else -0.1), (sx, sy - (0.4 if i % 2 else 0.0), w - 0.2), WOOD, R)
        for k in (-0.3, 0.3):
            g.box(c + Y * sy * k + X * 0.12, (sx + 0.1, 0.6, sz + 0.1), M_DIRON, R)
    elif t == 2:
        g.box(c - X * 0.1, (sx - 0.2, sy, sz), MORTAR, R)
        rows = max(2, int(round(sy / 2.0)))
        h = sy / rows
        n = max(2, int(round(sz / 2.6)))
        w = sz / n
        for j in range(rows):
            off = w / 2 if j % 2 else 0.0
            for i in range(n + (1 if j % 2 else 0)):
                z0, z1 = max(-sz / 2, -sz / 2 + w * i - off), min(sz / 2, -sz / 2 + w * (i + 1) - off)
                if z1 - z0 < 0.5:
                    continue
                g.box(c + Y * (-sy / 2 + h * (j + 0.5)) + Z * ((z0 + z1) / 2) + X * 0.05, (sx, h - 0.25, z1 - z0 - 0.25), FM.STONE, R)
    else:
        g.box(c, (sx, sy, sz), M_IRON, R)
        g.box(c + X * 0.1 + Y * (sy / 2 - 0.4), (sx + 0.1, 0.6, sz + 0.1), M_DIRON, R)
        g.box(c + X * 0.1 - Y * (sy / 2 - 0.4), (sx + 0.1, 0.6, sz + 0.1), M_DIRON, R)
        rivets(g, [c + X * (sx / 2 + 0.05) + Y * yy + Z * zz for yy in (-sy / 2 + 0.4, sy / 2 - 0.4)
                   for zz in np.linspace(-sz / 2 + 0.6, sz / 2 - 0.6, max(2, int(sz / 2.2)))], r=0.25)
        if spikes:
            for zz in np.linspace(-sz / 2 + 0.8, sz / 2 - 0.8, max(2, int(sz / 2.0))):
                spike(g, c + Y * (sy / 2) + Z * zz, c + Y * (sy / 2 + 1.5) + Z * zz, 0.45, M_STEEL)


# ---------------------------------------------------------------- Гусеницы
def tracks(G, A, t, g="m"):
    """A tread round each foot, on wheels, strapped to the shin: I — the tread; II — a fender over it;
    III — cleats on its nose, for going over bodies."""
    g = G[g]
    K = A["at"].get("k", 1.0)
    for (h, kn, a, s), (lo, hi) in zip(legs_of(A), A["feet"]):
        L, H, W = hi[0] - lo[0] + 1.6 * K, hi[1] + 0.6 * K, hi[2] - lo[2] + 0.8 * K
        c = arr(((lo[0] + hi[0]) / 2 + 0.3 * K, H / 2, (lo[2] + hi[2]) / 2))
        R0 = H / 2
        f, b = c + arr((L / 2 - R0, 0, 0)), c - arr((L / 2 - R0, 0, 0))
        zz = arr((0, 0, W / 2))
        for p in (f, b):
            g.cyl(p - zz, p + zz, R0, M_DIRON, seg=14)                                         # round the end wheels
        g.box(c, (L - 2 * R0, H, W), M_DIRON)
        n = max(3, int((L - 2 * R0) / (1.1 * K)))
        for i in range(n + 1):                                                                   # the links
            x = b[0] + i * (L - 2 * R0) / n
            for y in (c[1] + R0, c[1] - R0):
                g.box(arr((x, y, c[2])), (0.5 * K, 0.4 * K, W + 0.1), M_IRON)
        zo = c[2] + s * (W / 2)
        for x in np.linspace(b[0], f[0], 4):                                                     # the road wheels
            p = arr((x, c[1], zo))
            g.cyl(p, p + arr((0, 0, 0.3 * s)), R0 * 0.66, M_IRON, seg=12)
            g.cyl(p, p + arr((0, 0, 0.45 * s)), R0 * 0.26, BRASS, seg=8)
        sh = lerp(kn, a, 0.55)                                                                   # strapped to the shin
        g.cyl(sh, arr((c[0] - 0.4 * K, c[1] + R0 * 0.8, c[2])), 0.5 * K, M_DIRON, seg=6)
        g.cyl(sh - arr((0, 0.4, 0)), sh + arr((0, 0.4, 0)), 1.5 * K, M_IRON, seg=10)
        if t >= 2:                                                                               # the fender
            top = c[1] + R0 + 0.7 * K
            g.box(arr((c[0], top, c[2])), (L - 0.6 * K, 0.4 * K, W + 0.8 * K), M_IRON)
            for sg in (1, -1):
                g.box(arr((c[0] + sg * (L / 2 - 0.4 * K), top - 0.6 * K, c[2])), (0.4 * K, 1.4 * K, W + 0.8 * K), M_IRON,
                      rot_z(sg * 0.6))
            g.box(arr((c[0], top + 0.05, c[2] + s * (W / 2 + 0.3 * K))), (L * 0.6, 0.45 * K, 0.2), BRASS)
        if t >= 3:                                                                               # cleats on the nose
            for k in range(-2, 3):
                ang = k * 0.45
                d = arr((np.cos(ang), np.sin(ang), 0.0))
                for zz_ in (-W / 4, W / 4):
                    spike(g, f + d * R0 * 0.9 + arr((0, 0, zz_)), f + d * (R0 + 1.3 * K) + arr((0, 0, zz_)), 0.4 * K, M_STEEL)
    return ["leg_n", "leg_f", "leg_n.ram", "robe", "pelvis", "hammer", "item_n", "item_f", "hand_n", "arm_n"]


def saw_disc(g, c, r, t_=14, ax=arr((0, 0, 1.0)), spin=0.0):
    """A circular saw on an axle along ax (z): the blade, its teeth raked one way, a hub with a brass cap."""
    g.cyl(c - ax * 0.2, c + ax * 0.2, r, SAW, seg=20)
    g.cyl(c - ax * 0.25, c + ax * 0.25, r * 0.55, M_DIRON, seg=14)
    for i in range(t_):
        a_ = 2 * np.pi * i / t_ + spin
        dv = arr((np.cos(a_), np.sin(a_), 0.0))
        tg = arr((-np.sin(a_), np.cos(a_), 0.0))
        spike(g, c + dv * (r - 0.3), c + dv * (r + 0.85) + tg * 0.55, 0.42, EDGE)
    for i in range(4):
        a_ = 2 * np.pi * i / 4 + 0.4
        g.ell(c + arr((np.cos(a_), np.sin(a_), 0)) * r * 0.75 + ax * 0.21, (0.35, 0.35, 0.05), M_HOLE)
    g.cyl(c, c + ax * 0.6, r * 0.22, BRASS, seg=8)


# ---------------------------------------------------------------- Ноги-пилы
def sawlegs(G, A, t, g="m"):
    """The feet run on circular saws, on a fork from the shin: I — a saw at each foot; II — a guard over its top
    and a drive belt; III — a second, smaller saw at the near knee."""
    g = G[g]
    K = A["at"].get("k", 1.0)
    for j, ((h, kn, a, s), (lo, hi)) in enumerate(zip(legs_of(A), A["feet"])):
        r = min(3.6 * K, (hi[0] - lo[0]) / 3.2)
        c = arr(((lo[0] + hi[0]) / 2 + 0.6 * K, r + 0.5 * K, (hi[2] + 0.5 * K) if s > 0 else (lo[2] - 0.5 * K)))
        saw_disc(g, c, r, ax=arr((0, 0, float(s))), spin=0.2 * j)
        top = lerp(kn, a, 0.45)                                                                  # the fork
        for dz in (-0.9, 0.9):
            g.cyl(top + arr((0, 0, dz * K)), c + arr((0, 0, -s * (0.4 + 0.3 * s * dz) * K)), 0.45 * K, M_DIRON, seg=6)
        g.cyl(top - arr((0, 0.5, 0)), top + arr((0, 0.5, 0)), 1.5 * K, M_IRON, seg=10)
        if t >= 2:                                                                               # the guard
            for i in range(9):
                ang = 0.35 + i * (np.pi * 0.55) / 8
                p = c + arr((-np.cos(ang), np.sin(ang), 0.0)) * (r + 1.3 * K)
                g.box(p + arr((0, 0, s * 0.3)), (1.3 * K, 0.5 * K, 0.9 * K), M_IRON, rot_z(-ang + np.pi / 2))
            g.cyl(top + arr((0.6, 0, s * 1.2)) * K, c + arr((0, 0.6, s * 0.4)) * K, 0.28 * K, LEATHER, seg=5)   # the belt
        if t >= 3 and s > 0:
            c2 = kn + arr((1.4, -0.6, s * 2.0)) * K
            saw_disc(g, c2, 1.9 * K, t_=11, ax=arr((0, 0, float(s))), spin=0.5)
            g.cyl(kn, c2, 0.5 * K, M_DIRON, seg=6)
    return ["leg_n", "leg_f", "leg_n.ram", "robe", "pelvis", "hammer", "item_n", "item_f", "hand_n", "arm_n"]


# ---------------------------------------------------------------- Пружинный рывок
def spring(G, A, t, g="m"):
    """A coil spring behind each calf down to a heel shoe, a catch holding it wound: I — the spring;
    II — heavier, brass collars, the shoe; III — a second spring inside it and a red trip lever."""
    g = G[g]
    K = A["at"].get("k", 1.0)
    for (h, kn, a, s), (lo, hi) in zip(legs_of(A), A["feet"]):
        x = lo[0] - 1.0 * K
        z = (lo[2] + hi[2]) / 2 + s * 0.8 * K
        top = arr((x - 0.4 * K, max(kn[1] - 1.5 * K, 5.0 * K), z))
        bot = arr((x, 0.9 * K, z))
        r = (1.15 if t == 1 else 1.35) * K
        helix(g, bot, top, r, 5 if t == 1 else 6, (0.32 if t == 1 else 0.4) * K, M_STEEL if t == 1 else BRASS)
        g.cyl(top, top + arr((0, 0.7 * K, 0)), r + 0.3 * K, M_DIRON, seg=10)                   # the cap
        g.cyl(top + arr((0, 0.35 * K, 0)), lerp(kn, a, 0.25), 0.45 * K, M_DIRON, seg=6)        # to the calf
        g.box(bot - arr((0, 0.45 * K, 0)), ((3.0 if t == 1 else 3.8) * K, 0.6 * K, 2.4 * K), M_IRON)   # the shoe
        if t >= 2:
            for p in (bot, top):
                g.cyl(p - arr((0, 0.15, 0)), p + arr((0, 0.15, 0)), r + 0.45 * K, BRASS, seg=10)
            g.cyl(bot - arr((0, 0.45 * K, 0)), arr((lo[0] + 2.0 * K, 0.6 * K, z)), 0.4 * K, M_DIRON, seg=6)
        if t >= 3:
            helix(g, bot + arr((0, 0.3, 0)), top - arr((0, 0.3, 0)), r * 0.55, 7, 0.26 * K, M_STEEL)
            lv = top + arr((0.4, -0.6, s * (r + 0.3 * K)))
            g.cyl(lv, lv + arr((1.2, -2.2, 0)) * K, 0.3 * K, RED, seg=6)                       # the trip lever
            g.ell(lv + arr((1.3, -2.4, 0)) * K, (0.5 * K,) * 3, RED)
    return ["leg_n", "leg_f", "leg_n.ram", "robe", "pelvis", "hammer", "item_n", "item_f", "hand_n", "arm_n", "boiler"]


# ---------------------------------------------------------------- Отражатель
def reflector(G, A, t, g="m"):
    """A polished dish on the breast, turned a little to the near side: I — the dish in a brass rim;
    II — bigger, on porcelain insulators; III — a charge running round its rim."""
    g = G[g]
    p = A["front"] + arr((0.4, 1.2, 0.0))
    n = unit(arr((1.0, 0.1, 0.45)))
    r = 2.6 if t == 1 else 3.1
    g.cyl(p - n * 0.2, p + n * 1.0, 1.0, M_DIRON, seg=8)                                        # the boss
    g.cyl(p + n * 0.8, p + n * 1.2, r + 0.45, BRASS, seg=18)                                     # the rim
    g.cyl(p + n * 1.1, p + n * 1.45, r, EDGE, r1=r * 0.82, seg=18)                               # the mirror
    side = unit(np.cross(n, UP))
    up = unit(np.cross(side, n))
    g.ell(p + n * 1.5 + up * r * 0.4 - side * r * 0.3, (0.1, 0.55, 0.55), PORC, frame_of(n, up))  # its shine
    rivets(g, [p + n * 1.2 + (up * np.cos(a_) + side * np.sin(a_)) * (r + 0.25) for a_ in np.linspace(0, 2 * np.pi, 8, endpoint=False)], r=0.22)
    if t >= 2:
        for a_ in (0.6, 2.2, 3.8, 5.4):
            q = p + n * 0.6 + (up * np.cos(a_) + side * np.sin(a_)) * (r + 0.6)
            g.cyl(q - n * 0.6, q + n * 0.5, 0.5, PORC, seg=8)
    if t >= 3:
        from leaders_h import zigzag
        pts = [p + n * 1.5 + (up * np.cos(a_) + side * np.sin(a_)) * (r + 0.55) for a_ in np.linspace(0, 2 * np.pi, 7)]
        for i, (q0, q1) in enumerate(zip(pts, pts[1:])):
            if i % 2 == 0:
                zigzag(G["fx"], q0, q1, n=3, amp=0.35, seed=20 + i, r=0.16)
    return ["chest", "spine", "pelvis", "boiler", "robe", "item_n", "item_f", "hand_n", "hand_f", "arm_n", "arm_f", "hose", "manip"]


# ---------------------------------------------------------------- Якорь (Страж)
def anchor(G, A, t, g="m"):
    """An anchor on a chain from the belt behind the near hip, its flukes in the ground: I — the anchor;
    II — heavier, and claws out of the feet into the ground; III — hydraulic struts from the pelvis to the ground."""
    g = G[g]
    q = 1.0 if t == 1 else 1.2
    x, z = -5.6, A["hz"] + 1.8
    ring = arr((x, 12.5 * q, z))
    g.cyl(ring - arr((0, 0, 0.25)), ring + arr((0, 0, 0.25)), 0.95 * q, M_DIRON, seg=10)
    g.ell(ring + arr((0, 0, 0.27)), (0.45, 0.45, 0.05), M_HOLE)
    FM.chain(g, arr((-2.4, A["hip"] - 2.0, A["hz"] - 0.4)), ring + arr((0, 0.8, 0)), r=0.38)
    g.box(arr((-2.4, A["hip"] - 2.0, A["hz"] - 0.6)), (1.6, 1.2, 1.0), M_DIRON)                   # the cleat
    crown = arr((x, 1.7, z))
    g.cyl(ring - arr((0, 0.8, 0)), crown, 0.6 * q, M_IRON, seg=8)                               # the shank
    g.cyl(ring - arr((0, 1.8 * q, 2.4 * q)), ring - arr((0, 1.8 * q, -2.4 * q)), 0.45 * q,
          WOOD if t == 1 else M_DIRON, seg=6)                                                    # the stock
    R = 3.4 * q
    cc = arr((x, 1.7 + R, z))
    th = np.linspace(np.radians(195), np.radians(345), 9)
    pts = [cc + arr((np.cos(a_) * R, np.sin(a_) * R, 0)) for a_ in th]
    for p, p2 in zip(pts, pts[1:]):                                                              # the arms
        g.cyl(p, p2, 0.55 * q, M_IRON, seg=6)
    for p, sg in ((pts[0], -1), (pts[-1], 1)):                                                   # the flukes
        d = unit(arr((sg * 0.7, 1.0, 0)))
        g.solid([p - d * 0.4 + arr((0, 0, -0.35)), p - d * 0.4 + arr((0, 0, 0.35)),
                 p + arr((sg * 1.3 * q, -0.1, 0)), p + d * 2.0 * q],
                [[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]], WEDGE)
    if t >= 2:                                                                                   # claws out of the feet
        for (h, kn, a, s), (lo, hi) in zip(legs_of(A), A["feet"]):
            toe = arr((hi[0] - 0.4, 1.0, (lo[2] + hi[2]) / 2))
            for dz in (-0.9, 0.0, 0.9):
                spike(g, toe + arr((-0.4, 0.4, dz)), toe + arr((1.4, -1.0, dz * 1.3)), 0.4, M_STEEL)
    if t >= 3:                                                                                   # hydraulic struts
        for sg in (1, -1):
            top = arr((-3.0, A["hip"] - 3.0, sg * (A["hz"] - 1.2)))
            foot = arr((-10.0, 0.6, sg * (A["hz"] + 1.5)))
            mid = lerp(top, foot, 0.55)
            g.cyl(top, mid, 0.9, M_DIRON, seg=8)
            g.cyl(mid, foot, 0.5, M_STEEL, seg=8)
            g.cyl(mid - unit(foot - top) * 0.3, mid + unit(foot - top) * 0.2, 1.1, BRASS, seg=8)
            g.box(foot - arr((0, 0.3, 0)), (2.6, 0.5, 2.0), M_IRON)
            g.cyl(top - arr((0, 0, 0.7 * sg)), top + arr((0, 0, 0.7 * sg)), 1.0, M_IRON, seg=8)
    return ["leg_n", "leg_f", "leg_n.ram", "pelvis", "robe", "hammer", "boiler", "item_n", "hand_n", "arm_n", "m_w", "m"]


# ---------------------------------------------------------------- Магнит (Горн)
def magnet(G, A, t, g="m"):
    """A red horseshoe magnet on the breast, its steel poles forward: I — the magnet; II — bigger, copper windings
    round its bend; III — the field: bolts and scrap flung off its poles."""
    g = G[g]
    s = 1.0 if t == 1 else 1.2
    p = A["front"] + arr((0.2, 0.5, 0.3))
    rb, rt, arm = 1.9 * s, 0.85 * s, 3.4 * s
    cb = p + arr((rb * 0.6, 0, 0))
    th = np.linspace(np.pi / 2, 3 * np.pi / 2, 9)
    pts = [cb + arr((np.cos(a_) * rb, np.sin(a_) * rb, 0)) for a_ in th]
    for q0, q1 in zip(pts, pts[1:]):                                                             # the bend
        g.cyl(q0, q1, rt, RED, seg=8)
    for sg in (1, -1):                                                                           # the arms and poles
        a0 = cb + arr((0, sg * rb, 0))
        a1 = a0 + arr((arm, 0, 0))
        g.cyl(a0, a1, rt, RED, seg=8)
        g.cyl(a1, a1 + arr((1.1 * s, 0, 0)), rt * 1.02, EDGE if sg > 0 else M_STEEL, seg=8)
    g.cyl(p - arr((1.2, 0, 0)), cb - arr((rb, 0, 0)), 0.7, M_DIRON, seg=6)                       # the mount
    if t >= 2:
        for a_ in np.linspace(np.pi * 0.65, np.pi * 1.35, 5):
            q = cb + arr((np.cos(a_) * rb, np.sin(a_) * rb, 0))
            tg = arr((-np.sin(a_), np.cos(a_), 0))
            g.cyl(q - tg * 0.18, q + tg * 0.18, rt + 0.25, COPPER, seg=8)
    if t >= 3:
        tip = cb + arr((arm + 1.3 * s, 0, 0))
        rnd = np.random.RandomState(4)
        for i in range(5):
            o = arr((1.2 + i * 0.7, rnd.uniform(-2.6, 2.6), rnd.uniform(-0.8, 1.6)))
            c = tip + o
            g.box(c, (0.6, 0.35, 0.35), M_STEEL if i % 2 else M_IRON, rot_z(rnd.uniform(0, 3)))
        from leaders_h import zigzag
        for i, sg in enumerate((1, -1)):
            zigzag(G["fx"], cb + arr((arm + 1.1 * s, sg * rb, 0)), tip + arr((2.0, sg * 2.4, 0)), n=3, amp=0.3, seed=30 + i, r=0.14)
    return ["chest", "spine", "pelvis", "boiler", "robe", "item_n", "item_f", "hand_n", "hand_f", "arm_n", "arm_f", "hose", "manip"]


# ---------------------------------------------------------------- Отбойник (Орудие)
def breaker(G, info, t, g="m"):
    """A magazine of flat-headed knock-back slugs on the near side of the cannon, a buffer spring ahead of it:
    I — three slugs; II — five, a hazard band; III — a buffer plate on the spring, the next slug painted red."""
    g = G[g]
    n = info["n"]
    c, d, u = n["c"], n["d"], n["up"]
    e = unit(np.cross(d, u))
    if e[2] < 0:
        e = -e
    R = np.column_stack([d, u, e])
    ns = 3 if t == 1 else 5
    m0 = c + d * 9.0 + e * 3.4 + u * 0.4
    L = ns * 1.3 + 0.8
    g.box(m0, (L, 2.6, 1.4), M_DIRON, R)                                                         # the magazine
    for i in range(ns):
        p = m0 + d * (-L / 2 + 0.8 + i * 1.3) + e * 0.75
        g.cyl(p - e * 0.1, p + e * 0.4, 1.0, (RED if (t >= 3 and i == ns - 1) else M_IRON), seg=12)   # the slug heads
        g.cyl(p + e * 0.4, p + e * 0.5, 0.45, BRASS, seg=8)
    g.box(m0 - u * 1.6, (L * 0.7, 0.6, 0.8), M_IRON, R)                                          # the bracket
    sp0 = m0 + d * (L / 2 + 0.2)
    helix(g, sp0, sp0 + d * 2.6, 0.75, 4, 0.22, M_STEEL)                                          # the buffer spring
    if t >= 2:
        g.box(m0 + e * 0.72 + u * 1.05, (L, 0.45, 0.1), BRASS, R)
        for k in np.linspace(-L / 2 + 0.6, L / 2 - 0.6, ns + 1):
            g.box(m0 + d * k + e * 0.74 + u * 1.05, (0.35, 0.46, 0.1), M_HOLE, R)
    if t >= 3:
        g.box(sp0 + d * 2.9, (0.6, 2.8, 2.4), M_IRON, R)                                          # the buffer plate
        g.box(sp0 + d * 3.25, (0.15, 2.4, 2.0), EDGE, R)
    return ["item_n", "hand_n", "arm_n", "item_f", "chest", "pauldron_n"]


# ---------------------------------------------------------------- the Architect's buildings, folded on the back
def b_loopholes(G, A, t, g="m"):
    """Бойницы: a little tower folded on the back, above the shoulders, slits in its faces, merlons on top:
    I — planks; II — stone; III — iron, spiked."""
    g = G[g]
    z = 3.0
    c = arr((A["rear"] + 2.4, A["line"] + 2.0, z))
    sx, sy, sz = 5.0, 8.0, 5.6
    slab(g, c + arr((sx / 2 - 0.5, 0, 0)), (1.0, sy, sz), t, spikes=False)                       # front face
    slab(g, c + arr((0, 0, sz / 2 - 0.5)), (1.0, sy, sx), t, R=rot_y(-np.pi / 2), spikes=False)  # near face
    slab(g, c - arr((sx / 2 - 0.5, 0, 0)), (1.0, sy, sz), t, spikes=False)
    slab(g, c - arr((0, 0, sz / 2 - 0.5)), (1.0, sy, sx), t, R=rot_y(-np.pi / 2), spikes=False)
    for p, R in ((c + arr((sx / 2 + 0.05, 0.5, 0)), I3), (c + arr((0, 0.5, sz / 2 + 0.05)), rot_y(-np.pi / 2))):
        g.box(p, (0.15, 2.6, 0.55), M_HOLE, R)                                                   # the slits
        g.box(p + R @ arr((0, 0, 0)) - arr((0, 1.35, 0)), (0.2, 0.2, 1.2), M_HOLE, R)
    mat = WOOD if t == 1 else FM.STONE if t == 2 else M_IRON
    for xx in (-1, 1):                                                                           # the merlons
        for zz in (-1, 1):
            m = c + arr((xx * (sx / 2 - 0.8), sy / 2 + 0.8, zz * (sz / 2 - 0.8)))
            g.box(m, (1.6, 1.6, 1.6), mat)
            if t >= 3:
                spike(g, m + arr((0, 0.8, 0)), m + arr((0, 2.2, 0)), 0.45, M_STEEL)
    for dz in (-1.6, 1.6):                                                                       # the carrying frame
        g.cyl(arr((A["rear"] + 3.0, A["line"] - 3.0, z + dz)), c + arr((0, -sy / 2, dz)), 0.45, M_DIRON, seg=6)
    return list(BODY) + ["stacks", "hose", "arm_f", "item_f", "aug"]


def b_shieldwall(G, A, t, g="m"):
    """Щит-стена: two slabs of wall strapped on the back like folded wings, out past both shoulders:
    I — plank pavises; II — stone; III — iron, spiked on top."""
    g = G[g]
    y = A["line"] + 5.5
    for sg in (1, -1):                                                                           # fanned out in a V
        c = arr((A["rear"] + 0.6, y, sg * 3.4))
        slab(g, c, (1.2, 14.0, 4.6), t, R=rot_x(-sg * 0.28) @ rot_z(0.12))
        for dy in (-3.5, 2.0):                                                                   # the straps
            g.cyl(arr((A["rear"] + 2.4, y + dy - 1.0, 0)), c + arr((0.7, dy, -sg * 0.6)), 0.4, LEATHER, seg=5)
    g.box(arr((A["rear"] + 1.6, y - 6.0, 0)), (1.2, 3.0, 4.0), M_DIRON)                          # the yoke
    return list(BODY) + ["stacks", "hose", "arm_f", "arm_n", "item_f", "item_n", "hammer"]


def b_gates(G, A, t, g="m"):
    """Створки: a pair of gate leaves folded flat on the back, standing above the head, hinge straps across:
    I — planks; II — oak bound with iron, studs; III — iron-plated, spiked."""
    g = G[g]
    c = arr((A["rear"] + 0.4, A["line"] + 5.0, 0.0))
    H, W = 16.0, 11.0
    for sg in (1, -1):
        slab(g, c + arr((0.0, 0, sg * W / 4)), (1.0, H, W / 2 - 0.15), 1 if t <= 2 else 3, spikes=t >= 3)
    for yy in (-H / 2 + 2.0, H / 2 - 2.5):                                                       # the hinge straps
        g.box(c + arr((0.6, yy, 0)), (0.3, 1.0, W + 0.4), M_IRON if t == 1 else M_DIRON)
        for sg in (1, -1):
            g.cyl(c + arr((0.6, yy, sg * (W / 2 + 0.2))) - arr((0, 0.8, 0)), c + arr((0.6, yy, sg * (W / 2 + 0.2))) + arr((0, 0.8, 0)),
                  0.45, M_DIRON, seg=8)
    if t >= 2:
        rivets(g, [c + arr((0.75, yy + dy, zz)) for yy in (-H / 2 + 2.0, H / 2 - 2.5) for dy in (0.0,)
                   for zz in np.linspace(-W / 2 + 0.7, W / 2 - 0.7, 7)], r=0.28)
        g.cyl(c + arr((0.6, -0.8, W / 2 - 1.0)), c + arr((1.4, -0.8, W / 2 - 1.0)), 0.9, M_DIRON, seg=10)   # the ring
        g.ell(c + arr((1.45, -0.8, W / 2 - 1.0)), (0.05, 0.5, 0.5), M_HOLE)
    for dz in (-2.0, 2.0):
        g.cyl(arr((A["rear"] + 2.6, A["line"] - 4.0, dz)), c + arr((0.3, -H / 2 + 1.0, dz)), 0.45, M_DIRON, seg=6)
    return list(BODY) + ["stacks", "hose", "arm_f", "arm_n", "item_f", "item_n", "hammer"]


def b_press(G, A, t, g="m"):
    """Пресс: a press frame over the head from both pauldrons, its weight hung on a screw: I — a timber frame,
    a stone; II — a dressed block, an iron screw; III — an iron frame, a spiked iron weight."""
    g = G[g]
    hlo, hhi = A["head"]
    top = max(hhi[1], A["line"]) + 7.5
    fm = WOOD if t == 1 else M_DIRON
    xc = (hlo[0] + hhi[0]) / 2 - 0.5
    for p in (A["pt_n"], A["pt_f"]):                                                              # the posts
        b = arr((xc, top, p[2] * 0.8))
        g.cyl(p - arr((0.5, 0.3, 0)), b, 0.65, fm, seg=6)
        g.box(p - arr((0.5, 0.2, 0)), (2.0, 0.8, 2.0), M_IRON)
    zn, zf = A["pt_n"][2] * 0.8, A["pt_f"][2] * 0.8
    g.cyl(arr((xc, top, zf - 0.6)), arr((xc, top, zn + 0.6)), 0.8, fm, seg=6)                    # the beam
    g.cyl(arr((xc, top + 0.8, 0)), arr((xc, top - 2.6, 0)), 0.4, BRASS if t >= 2 else WOOD, seg=6)  # the screw
    g.cyl(arr((xc - 1.8, top + 0.8, 0)), arr((xc + 1.8, top + 0.8, 0)), 0.3, M_DIRON, seg=6)       # its handle
    wy = top - 3.8
    if t == 1:
        g.ell(arr((xc, wy, 0)), (2.6, 1.5, 2.6), FM.STONE)
        for dz in (-1.2, 1.2):
            g.cyl(arr((xc, top - 2.6, 0)), arr((xc, wy + 0.6, dz)), 0.18, ROPE, seg=4)
    elif t == 2:
        slab(g, arr((xc, wy, 0)), (4.6, 2.6, 5.6), 2)
    else:
        g.box(arr((xc, wy, 0)), (5.0, 2.6, 6.0), M_DIRON)
        g.box(arr((xc + 0.1, wy + 0.9, 0)), (5.1, 0.6, 6.1), M_IRON)
        rivets(g, [arr((xc + 2.55, wy, zz)) for zz in (-2.2, 0, 2.2)], r=0.3)
        for xx in (-1.6, 1.6):
            for zz in (-2.0, 0.0, 2.0):
                spike(g, arr((xc + xx, wy - 1.3, zz)), arr((xc + xx, wy - 2.6, zz)), 0.45, M_STEEL)
    return list(BODY) + ["stacks", "hose", "arm_f", "arm_n", "item_f", "item_n", "hammer", "aug"]


def b_cauldron(G, A, t, g="m"):
    """Смоляной котёл: a tar pot on a frame on the back, its spout over the near shoulder: I — the pot;
    II — bigger, a tipping crank; III — the tar boiling, fire under it."""
    g = G[g]
    s = 1.35 if t == 1 else 1.6
    c = arr((A["rear"] - 2.2 * s, A["line"] + 0.5, 4.5))
    g.ell(c, (3.0 * s, 2.5 * s, 3.0 * s), WEDGE)                                                 # the pot, black iron
    g.cyl(c + arr((0, 1.7 * s, 0)), c + arr((0, 2.3 * s, 0)), 2.75 * s, M_STEEL, seg=16)         # the rim
    g.cyl(c + arr((0, 2.25 * s, 0)), c + arr((0, 2.35 * s, 0)), 2.25 * s, GLOW if t >= 3 else TAR, seg=16)
    g.cyl(c + arr((1.4, 1.6, 2.0)) * s, c + arr((3.4, 2.8, 4.0)) * s, 0.55 * s, M_IRON, r1=0.35 * s, seg=6)   # the spout
    g.cyl(c + arr((0, -0.6, 0)) * s, c + arr((0, -0.6, 0)) * s + arr((0, 0.4, 0)), 3.05 * s, BRASS, seg=16)    # a band
    for dz in (-1.5, 1.5):                                                                         # the frame
        g.cyl(c + arr((2.4 * s, 0, dz)), arr((A["rear"] + 2.6, A["line"] - 2.0, c[2] + dz)), 0.45, M_DIRON, seg=6)
    if t >= 2:
        piv = c + arr((0, 0.4, 3.2 * s))
        g.cyl(piv - arr((0, 0, 0.4)), piv + arr((0, 0, 0.6)), 0.6, BRASS, seg=8)
        g.cyl(piv + arr((0, 0, 0.4)), piv + arr((3.0, 3.5, 0.4)), 0.35, M_DIRON, seg=6)          # the crank
        g.ell(piv + arr((3.0, 3.5, 0.4)), (0.55, 0.55, 0.55), WOOD)
    if t >= 3:
        for i, o in enumerate(((-0.8, 0.4), (0.9, -0.6), (0.2, 1.2))):
            G["fx"].ell(c + arr((o[0], 2.5 * s + 0.3 + i * 0.25, o[1])), (0.5, 0.35, 0.5), GLOW)
        flames(G["fx"], c + arr((0, -2.6 * s, 0)), 0.8, seed=3)
        for i, o in enumerate(((0.5, 5.0, -0.5), (-1.0, 7.0, 0.6))):
            G["fx"].ell(c + arr(o), (1.2, 1.6, 1.2), Mat(ramp("#1a1614", "#2e2622", "#4a3e36", "#6a5a4e", "#8c7a6c"), dither=True))
    return list(BODY) + ["stacks", "hose", "arm_f", "arm_n", "item_f", "item_n", "hammer", "aug"]


def b_tower(G, A, t, g="m"):
    """Громовая вышка: a lattice mast folded up on the back, a ball on top: I — a timber mast; II — an iron mast
    on a stone foot; III — iron, the ball crackling."""
    g = G[g]
    z = 2.4
    base = arr((A["rear"] + 0.5, A["line"] - 4.0, z))
    H = 15.0
    top = base + arr((-0.8, H, 0))
    mat = WOOD if t == 1 else M_IRON
    legs = []
    for i in range(3):
        a_ = 2 * np.pi * i / 3 + 0.5
        o = arr((np.cos(a_), 0, np.sin(a_)))
        legs.append((base + o * 1.8, top + o * 0.55))
    for a, b in legs:
        g.cyl(a, b, 0.32, mat, seg=5)
    for k in np.linspace(0.12, 0.92, 6):                                                         # the bracing
        ring = [lerp(a, b, k) for a, b in legs]
        ring2 = [lerp(a, b, k + 0.13) for a, b in legs]
        for i in range(3):
            g.cyl(ring[i], ring[(i + 1) % 3], 0.2, mat, seg=4)
            if k < 0.85:
                g.cyl(ring[i], ring2[(i + 1) % 3], 0.17, mat, seg=4)
    if t >= 2:
        slab(g, base - arr((0, 0.6, 0)), (4.2, 2.0, 4.2), 2)
    g.ell(top + arr((0, 1.4, 0)), (1.7, 1.7, 1.7), COPPER)                                        # the ball
    g.cyl(top, top + arr((0, 0.4, 0)), 1.0, PORC, seg=8)
    for dz in (-1.4, 1.4):
        g.cyl(arr((A["rear"] + 3.0, A["line"] - 4.5, z + dz)), base + arr((0.5, 0.5, dz)), 0.45, M_DIRON, seg=6)
    if t >= 3:
        G["fx"].ell(top + arr((0, 1.4, 0)), (1.0, 1.0, 1.0), GH.ENERGY)
        from leaders_h import zigzag
        for i, o in enumerate(((2.4, 1.6, 1.0), (-2.0, 2.2, -0.8), (0.6, 3.0, 1.8))):
            zigzag(G["fx"], top + arr((0, 1.4, 0)), top + arr((0, 1.4, 0)) + arr(o), n=3, amp=0.35, seed=40 + i, r=0.16)
    return list(BODY) + ["stacks", "hose", "arm_f", "item_f", "aug", "manip"]


def b_crane(G, A, t, g="m"):
    """Подъёмная стрела: a jib from a post on the back out over the near shoulder, a hook on its cable ahead of the
    golem: I — a timber jib; II — an iron lattice jib, a pulley and a winch; III — a counterweight, a grab."""
    g = G[g]
    z = 2.4
    post0 = arr((A["rear"] + 1.0, A["line"] - 3.0, z))
    post1 = arr((A["rear"] + 1.0, max(A["line"], A["head"][1][1]) + 5.0, z))
    mat = WOOD if t == 1 else M_IRON
    g.cyl(post0, post1, 0.7, mat, seg=6)
    tip = arr((A["sh"][0] + 9.5, post1[1] + 2.5, A["sh"][2] - 0.5))
    if t == 1:
        g.cyl(post1, tip, 0.55, WOOD, seg=6)
    else:                                                                                        # a lattice jib
        nrm = unit(np.cross(tip - post1, arr((0, 0, 1.0)))) * 0.8
        a0, a1, b0, b1 = post1 + nrm, tip + nrm * 0.4, post1 - nrm, tip - nrm * 0.4
        g.cyl(a0, a1, 0.28, M_IRON, seg=5)
        g.cyl(b0, b1, 0.28, M_IRON, seg=5)
        for k in np.linspace(0, 1, 7)[:-1]:
            g.cyl(lerp(a0, a1, k), lerp(b0, b1, k + 1 / 6), 0.18, M_IRON, seg=4)
        g.cyl(tip - arr((0, 0, 0.3)), tip + arr((0, 0, 0.3)), 0.9, BRASS, seg=12)               # the pulley
        g.cyl(post0 + arr((0.2, 2.0, 0)) - arr((0, 0, 1.0)), post0 + arr((0.2, 2.0, 0)) + arr((0, 0, 1.0)), 0.9, M_DIRON, seg=10)
    g.cyl(lerp(post0, post1, 0.6), lerp(post1, tip, 0.35), 0.25, ROPE, seg=4)                     # the stay
    hook = tip - arr((0, 9.0, 0))
    g.cyl(tip, hook, 0.15, ROPE if t == 1 else CHAIN, seg=4)                                     # the cable
    if t < 3:
        g.cyl(hook, hook - arr((0, 1.2, 0)), 0.35, M_DIRON, seg=6)
        for i, a_ in enumerate(np.linspace(np.pi, 2.2 * np.pi, 6)):
            p = hook - arr((0, 2.2, 0)) + arr((np.cos(a_), np.sin(a_), 0)) * 1.0
            g.ell(p, (0.35, 0.35, 0.35), M_IRON)
    else:                                                                                        # the grab
        g.box(hook - arr((0, 0.6, 0)), (1.6, 1.2, 1.2), M_DIRON)
        for sg in (1, -1):
            spike(g, hook - arr((0, 1.0, 0)) + arr((sg * 0.6, 0, 0)), hook - arr((0, 3.2, 0)) + arr((sg * 1.6, 0, 0)), 0.45, M_STEEL)
        g.box(arr((A["rear"] - 1.0, post1[1] - 1.0, z)), (2.4, 2.4, 2.4), FM.STONE)            # the counterweight
        g.cyl(post1, arr((A["rear"] - 1.0, post1[1] - 1.0, z)), 0.35, M_IRON, seg=5)
    return list(BODY) + ["stacks", "hose", "arm_f", "arm_n", "item_f", "item_n", "aug", "manip"]


def b_forge(G, A, t, g="m"):
    """Полевая кузня: a brick hearth on the back, its mouth to the near side glowing, a stovepipe up, an anvil on top:
    I — the hearth and the anvil; II — bellows beside it; III — white-hot, sparks off the anvil."""
    g = G[g]
    z = -2.0
    c = arr((A["rear"] - 0.6, A["line"] - 3.5, z))
    slab(g, c, (4.6, 5.0, 5.0), 2)
    g.box(c + arr((0.2, -0.4, 2.45)), (2.2, 1.8, 0.2), M_HOLE)                                    # the mouth
    g.box(c + arr((0.2, -0.6, 2.4)), (1.8, 1.2, 0.25), GLOW)
    g.cyl(c + arr((-1.2, 2.5, -1.2)), c + arr((-1.6, 9.0, -1.2)), 0.6, M_DIRON, seg=8)           # the stovepipe
    g.cyl(c + arr((-1.6, 9.0, -1.2)), c + arr((-1.6, 9.5, -1.2)), 1.0, M_IRON, seg=8)
    an = c + arr((0.6, 3.6, 0.6))                                                                  # the anvil
    g.box(an - arr((0, 0.8, 0)), (1.6, 1.0, 1.4), M_DIRON)
    g.box(an, (2.6, 0.9, 1.4), M_DIRON)
    g.cyl(an + arr((1.3, 0.1, 0)), an + arr((2.8, 0.2, 0)), 0.45, M_DIRON, r1=0.12, seg=6)       # its horn
    g.box(an + arr((0, 0.46, 0)), (2.6, 0.06, 1.4), GLOW if t >= 3 else EDGE)
    for dz in (-1.5, 1.5):
        g.cyl(arr((A["rear"] + 2.6, A["line"] - 4.0, z + dz)), c + arr((2.0, 0, dz)), 0.45, M_DIRON, seg=6)
    if t >= 2:                                                                                   # the bellows
        b = c + arr((-0.8, -1.2, 3.4))
        g.solid([b + arr((-1.6, 0.9, -0.6)), b + arr((-1.6, -0.9, -0.6)), b + arr((-1.6, 0.9, 0.6)), b + arr((-1.6, -0.9, 0.6)),
                 b + arr((1.4, 0.2, 0)), b + arr((1.4, -0.2, 0))], [[0, 1, 3, 2], [0, 2, 4], [1, 3, 5], [0, 1, 5, 4], [2, 3, 5, 4]], LEATHER)
        g.cyl(b + arr((1.3, 0, 0)), b + arr((2.4, 0.2, -0.6)), 0.25, BRASS, seg=6)
        g.box(b + arr((-1.7, 0, 0)), (0.3, 2.0, 1.4), WOOD)
    if t >= 3:
        GH.sparks(G["fx"], an + arr((0.4, 1.0, 0.4)), n=6, spread=1.8, seed=12, big=False)
        G["fx"].ell(c + arr((0.2, -0.6, 2.6)), (1.0, 0.7, 0.2), GLOW)
    return list(BODY) + ["stacks", "hose", "arm_f", "item_f", "aug", "manip"]


# the run's key -> (builder, the frames it goes on in the art); the Gun's gatling is on its cannon
# ---------------------------------------------------------------- the rare modules (CONCEPT.md, «Редкие модули»)
def nozzles(G, A, t, g="m"):
    """Сопла: rocket bells behind the waist, raked down and back, on a bracket off the back: I — one on each side;
    II — fins round them, a fuel pipe; III — they are firing, jets of flame under them."""
    gg = G[g]
    K = A["at"].get("k", 1.0)
    y = A["line"] - 6.0 * K
    x = A["rear"] - 1.6 * K
    d = unit(arr((-0.7, -1.0, 0.15)))
    gg.box(arr((x + 1.4 * K, y + 0.6 * K, 0.0)), (3.2 * K, 2.6 * K, 9.6 * K), M_DIRON)                   # the bracket
    for z in (-4.2 * K, 4.2 * K):
        top = arr((x - 0.6 * K, y, z))
        gg.cyl(top - d * 0.6 * K, top + d * 2.6 * K, 1.3 * K, M_DIRON, seg=10)                          # the throat
        gg.cyl(top + d * 2.6 * K, top + d * 5.8 * K, 1.3 * K, M_IRON, r1=2.4 * K, seg=12)               # the bell
        gg.cyl(top + d * 5.7 * K, top + d * 5.9 * K, 2.3 * K, M_HOLE, seg=12)
        gg.cyl(top + d * 1.0 * K, top + d * 1.4 * K, 1.35 * K, BRASS, seg=10)                          # its collar
        if t >= 2:
            side = arr((0, 0, 1.0))
            for v in (side, -side, unit(np.cross(d, side))):
                gg.box(top + d * 3.6 * K + v * 1.6 * K, (0.25 * K, 2.4 * K, 0.25 * K) if abs(v[2]) < 0.5 else (0.25 * K, 2.4 * K, 0.25 * K),
                       M_IRON, frame_of(d, v if abs(v[2]) < 0.5 else unit(np.cross(d, v))))
            gg.cyl(top + arr((1.4, 0.6, 0)) * K, arr((A["rear"] + 0.4 * K, y + 3.0 * K, z * 0.6)), 0.35 * K, COPPER, seg=6)
        if t >= 3:
            for i in range(4):
                p = top + d * (6.8 + i * 1.6) * K
                G["fx"].ell(p, ((1.5 - 0.25 * i) * K, (1.5 - 0.2 * i) * K, (1.5 - 0.25 * i) * K), FM.FLAME)
    return list(BODY) + ["arm_n", "arm_f", "leg_n", "leg_f", "hose", "stacks", "item_f", "hand_f"]


def fan(G, A, t, g="m"):
    """Огненный смерч: a ducted fan on the back over the near shoulder, blowing up and back: I — four blades in a
    ring; II — bigger, six blades, a brass hub; III — a spiral of fire spun off it."""
    gg = G[g]
    K = A["at"].get("k", 1.0)
    c = arr((A["rear"] - 2.0 * K, A["line"] + 6.4 * K, 2.2 * K))
    r = (3.2 if t == 1 else 4.0) * K
    ax = unit(arr((-0.45, 0.45, 0.77)))                                     # turned to the half-turned view
    gg.cyl(c - ax * 0.9 * K, c + ax * 0.9 * K, r + 0.45 * K, M_IRON, seg=18)                              # the duct
    gg.cyl(c - ax * 0.95 * K, c + ax * 0.95 * K, r - 0.05 * K, M_HOLE, seg=18)
    sd = unit(np.cross(ax, UP))
    fw = unit(np.cross(sd, ax))
    nb = 4 if t == 1 else 6
    for i in range(nb):
        a_ = 2 * np.pi * i / nb + 0.3
        dd = np.cos(a_) * sd + np.sin(a_) * fw
        gg.box(c + dd * r * 0.48 + ax * 0.4 * K, (0.3 * K, r * 0.9, 0.9 * K), M_STEEL, frame_of(ax, dd))
    gg.ell(c + ax * 0.6 * K, (0.9 * K, 0.9 * K, 0.9 * K), BRASS if t >= 2 else M_DIRON)
    root = arr((A["rear"] + 0.6 * K, A["line"] - 2.0 * K, 1.0 * K))
    gg.cyl(c + ax * 0.9 * K, root, 0.55 * K, M_DIRON, seg=6)                                              # the strut
    if t >= 3:
        for i in range(11):
            a_ = i * 0.95
            p = c - ax * (1.4 + i * 0.7) * K + (np.cos(a_) * sd + np.sin(a_) * fw) * (0.8 + i * 0.28) * K
            G["fx"].ell(p, (0.7 * K, 0.7 * K, 0.7 * K), FM.FLAME)
    return list(BODY) + ["arm_n", "arm_n.ball", "stacks", "hose", "item_n"]


def dome(G, A, t, g="m"):
    """Щит-купол: a dome of plates over the head on a mast from the back: I — iron and brass plates; II — wider,
    rivets on it; III — a spiked rim and a hot rune on the brow."""
    gg = G[g]
    K = A["at"].get("k", 1.0)
    hlo, hhi = A["head"]
    top = max(hhi[1], A["line"]) + 4.2 * K
    c = arr(((hlo[0] + hhi[0]) / 2 - 0.8 * K, top, 0.0))
    mast = arr((A["rear"] + 0.8 * K, A["line"] - 4.0 * K, 0.0))
    gg.cyl(mast, c - arr((0, 1.0, 0)) * K, 0.5 * K, M_DIRON, seg=6)
    gg.box(mast, (1.6 * K, 2.4 * K, 2.0 * K), M_DIRON)
    r = (6.0 if t == 1 else 7.2) * K
    n = 10
    for i in range(n):
        a0, a1 = 2 * np.pi * i / n, 2 * np.pi * (i + 1) / n
        p0 = c + arr((np.cos(a0) * r, -1.6 * K, np.sin(a0) * r))
        p1 = c + arr((np.cos(a1) * r, -1.6 * K, np.sin(a1) * r))
        gg.solid([c + arr((0, 1.7, 0)) * K, p0, p1, c + arr((0, 1.2, 0)) * K], [[0, 1, 2], [1, 2, 3], [0, 1, 3], [0, 2, 3]],
                 BRASS if i % 2 else M_IRON)
    gg.ell(c + arr((0, 1.8, 0)) * K, (0.9 * K, 0.6 * K, 0.9 * K), BRASS)
    if t >= 2:
        rivets(gg, [c + arr((np.cos(a_) * r * 0.7, -0.5 * K, np.sin(a_) * r * 0.7)) for a_ in np.linspace(0, 2 * np.pi, n, endpoint=False) + np.pi / n], r=0.3 * K)
    if t >= 3:
        for a_ in np.linspace(0, 2 * np.pi, n, endpoint=False):
            p = c + arr((np.cos(a_) * r, -1.6 * K, np.sin(a_) * r))
            spike(gg, p, p + arr((np.cos(a_) * 1.6, -0.6, np.sin(a_) * 1.6)) * K, 0.35 * K, M_STEEL)
        gg.box(c + arr((r * 0.55, -0.2 * K, 0)), (0.2 * K, 0.5 * K, 2.0 * K), GLOW)
    return list(BODY) + ["arm_n", "arm_f", "arm_n.ball", "stacks", "hose", "item_n", "item_f", "manip"]


def millstones(G, A, t, g="m"):
    """Колёса-жернова: a millstone on an axle at each foot's outer side, as tall as the shin: I — the stone with its
    grooves; II — an iron band round it; III — spikes off the band."""
    gg = G[g]
    K = A["at"].get("k", 1.0)
    for (h, kn, a, s), (lo, hi) in zip(legs_of(A), A["feet"]):
        R = (3.6 + 0.2 * (t >= 2)) * K
        zc = (hi[2] if s > 0 else lo[2]) + s * 1.2 * K
        c = arr(((lo[0] + hi[0]) / 2, R + 0.1, zc))
        ax = arr((0, 0, s * 1.0))
        gg.cyl(c - ax * 0.9 * K, c + ax * 0.9 * K, R, FM.STONE, seg=20)
        for a_ in np.linspace(0, np.pi, 4)[:-1]:                                                         # grooves
            gg.box(c + ax * 0.92 * K, (2 * R * 0.86, 0.28 * K, 0.1), M_DIRON, rot_z(a_))
        gg.cyl(c + ax * 0.9 * K, c + ax * 1.4 * K, 1.0 * K, M_IRON, seg=10)                             # the hub
        sh = lerp(kn, a, 0.45)                                                                             # the fork
        gg.cyl(sh, c - ax * 0.9 * K + arr((0, 0.6, 0)) * K, 0.6 * K, M_DIRON, seg=6)
        if t >= 2:
            gg.cyl(c - ax * 0.95 * K, c + ax * 0.95 * K, R + 0.3 * K, M_DIRON, r1=R + 0.3 * K, seg=20)
            gg.cyl(c - ax * 1.0 * K, c + ax * 1.0 * K, R - 0.3 * K, FM.STONE, seg=20)
        if t >= 3:
            for i in range(10):
                a_ = 2 * np.pi * i / 10
                v = arr((np.cos(a_), np.sin(a_), 0))
                spike(gg, c + v * (R + 0.2 * K), c + v * (R + 1.5 * K), 0.42 * K, M_STEEL)
    return ["leg_n", "leg_f", "leg_n.ram", "leg_f.ram", "robe", "pelvis", "hammer", "item_n", "item_f", "hand_n", "arm_n"]


def poker(G, A, t, g="m"):
    """Кочерга: a long iron poker held in the near fist along the forearm, its hooked tip forward and down: I — cold
    iron; II — longer, the tip red-hot; III — a flame on the hook."""
    gg = G[g]
    d, u, e = forearm(A)
    w = A["w"]
    rad = max(0.9, np.linalg.norm(surface(G, w, e, ("arm_n", "hand_n", "arm_n.ram"), r=0.8) - w))
    L = 13.0 if t == 1 else 15.5
    a = w + e * (rad + 0.6) - d * 1.6
    b = a + d * L
    gg.cyl(a, a + d * 2.4, 0.85, WOOD, seg=6)                                                            # the grip
    gg.cyl(a + d * 2.4, b, 0.55, M_IRON, seg=6)
    hk = unit(d - u * 0.9)
    tip = b + hk * 2.6
    gg.cyl(b, tip, 0.55, GLOW if t >= 2 else M_IRON, seg=6)
    if t >= 2:
        gg.cyl(b - d * 2.4, b, 0.6, GLOW, seg=6)
    if t >= 3:
        flames(G["fx"], tip, 0.8, seed=3)
    return ["arm_n", "hand_n", "item_n", "arm_n.ram", "chest", "pelvis", "robe", "hammer", "leg_n", "leg_f"]


# ---------------------------------------------------------------- Ядра: the window in the breast
CORE_SKIN = ("chest", "spine", "pelvis", "boiler", "robe")


def core(kind):
    """Ядро: a porthole on the upper breast toward the near side, showing what burns inside — Огненное: embers behind
    a grate, a lick of flame off its top; Грозовое: a blue glow, arcs crawling over the glass; Котёл-бомба: a big
    pressure gauge, its needle in the red, a safety valve hissing over it. A core has no levels: I–III drawn alike."""
    def fn(G, A, t, g="m"):
        gg = G[g]
        K = A["at"].get("k", 1.0)
        y = A["front"][1] + 4.6 * K
        z = 2.0 * K
        p = surface(G, arr((-4.0, y, z)), arr((1.0, 0, 0)), CORE_SKIN, r=1.0)
        n = unit(arr((1.0, 0.0, 0.3)))
        side = unit(np.cross(n, UP))
        up = unit(np.cross(side, n))
        R = 1.9 * K
        ring = [p + n * 0.62 * K + (up * np.cos(a_) + side * np.sin(a_)) * (R + 0.3 * K) for a_ in np.linspace(0, 2 * np.pi, 8, endpoint=False)]
        gg.cyl(p - n * 0.3 * K, p + n * 0.6 * K, R + 0.55 * K, M_DIRON, seg=16)                           # the bezel
        rivets(gg, ring, r=0.24 * K)
        if kind == "fire":
            gg.cyl(p + n * 0.5 * K, p + n * 0.7 * K, R, FM.COAL, seg=16)
            for k in (-1, 0, 1):
                gg.box(p + n * 0.8 * K + side * k * 0.75 * K, (0.22 * K, 2 * R * 0.95, 0.24 * K), M_DIRON, frame_of(n, up))
            G["fx"].ell(p + n * 1.2 * K + up * (R + 0.6 * K), (0.5 * K, 0.9 * K, 0.5 * K), FM.FLAME)
        elif kind == "volt":
            gg.cyl(p + n * 0.5 * K, p + n * 0.7 * K, R, GH.ENERGY, seg=16)
            from leaders_h import zigzag
            for i, v in enumerate((up + side * 0.6, -up + side * 0.9, side * -1.0 + up * 0.2)):
                zigzag(G["fx"], p + n * 0.8 * K, p + n * 0.9 * K + unit(v) * (R + 0.9 * K), n=3, amp=0.35, seed=i, r=0.14)
        else:                                                                                             # the boiler-bomb
            gg.cyl(p + n * 0.5 * K, p + n * 0.75 * K, R, PORC, seg=16)
            gg.box(p + n * 0.85 * K + (up * 0.5 + side * 0.5) * K, (0.1, 0.3 * K, 0.3 * K), RED)
            gg.box(p + n * 0.88 * K + up * 0.55 * K + side * 0.3 * K, (0.1, 1.3 * K, 0.16 * K), M_DIRON, frame_of(n, unit(up + side * 0.7)))
            v = p + up * (R + 1.0 * K) - n * 0.4 * K
            gg.cyl(v, v + up * 1.4 * K, 0.45 * K, BRASS, seg=8)
            gg.cyl(v + up * 1.4 * K, v + up * 1.8 * K, 0.8 * K, BRASS, seg=8)
            G["fx"].ell(v + up * 3.0 * K, (0.9 * K, 1.4 * K, 0.9 * K), FM.STEAM)
            for k in range(4):
                gg.box(p - up * (R + 0.8 * K) + side * (k - 1.5) * 0.9 * K + n * 0.2 * K, (0.3 * K, 0.7 * K, 0.6 * K),
                       RED if k % 2 else Mat(ramp("#2a2406", "#6a5a10", "#b09a1a", "#e8d03a", "#fff090")))
        return list(CORE_SKIN) + ["item_n", "item_f", "hand_n", "hand_f", "arm_n", "arm_f", "head", "hose", "manip", "pauldron_n"]
    return fn


def bounce(G, info, t, g="m"):
    """Скачущее ядро (the Gun's): frame_modules' rack of ribbed red-hot balls on the back."""
    return [k for _, k in FM.r_bounce(G, info, t)]


# ---------------------------------------------------------------- the Architect's buildings, deployed (pose "deploy")
# A construction golem that has deployed (sim: `Unit::deployed`, `Cast::Deploy`) is a building: what it carried folded
# on its back stands unfolded on the ground in its own cells, the golem in it. The level shows in what it is built of,
# as in the folded ones: I — logs and planks, II — dressed stone and bronze, III — iron, riveted and spiked.
def _mat(t):
    return WOOD if t == 1 else FM.STONE if t == 2 else M_IRON


def footing(g, t, x0, x1, z0, z1, front=True):
    """The golem dug in: a low course round its feet — I a crib of logs and stakes; II a course of stones; III
    iron plates, spiked along the top. The back is left open (the golem's own body hides it)."""
    if t == 1:
        r = 0.9
        if front:
            g.cyl(arr((x1, r, z0 - 1.0)), arr((x1, r, z1 + 1.0)), r, WOOD, seg=7)
        for z in (z0, z1):
            g.cyl(arr((x0 - 1.0, r * 2.6, z)), arr((x1 + 1.0, r * 2.6, z)), r, WOOD, seg=7)
            g.cyl(arr((x0 - 1.0, r, z)), arr((x1 + 1.0, r, z)), r, WOOD, seg=7)
        for x, z in ((x1 + 1.4, z1 + 0.6), (x1 + 1.4, z0 - 0.6), (x0, z1 + 1.3)):
            g.cyl(arr((x, 0.0, z)), arr((x + 0.4, 5.2, z)), 0.42, WOOD, r1=0.12, seg=5)
            g.box(arr((x + 0.2, 3.4, z)), (0.9, 0.35, 0.9), ROPE)
    else:
        h = 2.6 if t == 2 else 2.4
        if front:
            slab(g, arr((x1, h / 2, (z0 + z1) / 2)), (1.6, h, z1 - z0 + 1.6), t)
        for z in (z0, z1):
            slab(g, arr(((x0 + x1) / 2, h / 2, z)), (1.6, h, x1 - x0), t, R=rot_y(-np.pi / 2))
        if t == 2:
            for x, z in ((x1, z1), (x1, z0)):
                g.box(arr((x, h + 0.25, z)), (2.0, 0.5, 2.0), BRASS)


def d_loopholes(G, A, t, g="m"):
    """Бойницы, deployed: the tower stands round the Gun to its hips — four faces with slits, merlons on the corners;
    the Gun fires over it (its reach grows, shots at it do half)."""
    g = G[g]
    x0, x1, z0, z1 = A["rear"] - 2.0, 13.0, -11.5, 11.5
    H = 17.0
    for c, size, R in ((arr((x1, H / 2, 0)), (1.4, H, z1 - z0), I3), (arr((x0, H / 2, 0)), (1.4, H, z1 - z0), I3),
                       (arr(((x0 + x1) / 2, H / 2, z1)), (1.4, H, x1 - x0), rot_y(-np.pi / 2)),
                       (arr(((x0 + x1) / 2, H / 2, z0)), (1.4, H, x1 - x0), rot_y(-np.pi / 2))):
        slab(g, c, size, t, R=R, spikes=False)
    for p, R in ((arr((x1 + 0.75, H * 0.62, -4.0)), I3), (arr((x1 + 0.75, H * 0.62, 4.0)), I3),
                 (arr((x1 - 7.0, H * 0.62, z1 + 0.75)), rot_y(-np.pi / 2)), (arr((x1 - 15.0, H * 0.62, z1 + 0.75)), rot_y(-np.pi / 2))):
        g.box(p, (0.2, 4.2, 0.8), M_HOLE, R)                                                       # the slits
        g.box(p - arr((0, 1.6, 0)), (0.25, 0.3, 2.0), M_HOLE, R)
    mat = _mat(t)
    for x in (x0, (x0 + x1) / 2, x1):
        for z in (z0, 0.0, z1):
            if x == (x0 + x1) / 2 and z == 0.0:
                continue
            m = arr((x, H + 1.0, z))
            g.box(m, (2.0, 2.0, 2.0), mat)
            if t >= 3:
                spike(g, m + arr((0, 1.0, 0)), m + arr((0, 2.6, 0)), 0.45, M_STEEL)
    if t >= 2:
        g.box(arr((x1 + 0.1, H - 0.6, 0)), (1.6, 0.8, z1 - z0 + 1.6), BRASS if t == 2 else M_DIRON)      # a band
    return list(BODY) + ["stacks", "hose", "arm_f", "arm_n", "item_f", "item_n", "aug", "legs", "leg_n", "leg_f"]


def d_shieldwall(G, A, t, g="m"):
    """Щит-стена, deployed: its two slabs planted before the Guard in a shallow V, propped from behind; the wall
    segments it lays on either side are units of their own."""
    g = G[g]
    footing(g, t, -8.0, 9.0, -9.5, 9.5, front=False)
    for sg in (1, -1):
        c = arr((24.0, 11.0, sg * 7.5))
        R = rot_y(sg * 0.38)
        slab(g, c, (1.6, 22.0, 12.0), t, R=R)
        g.cyl(c + R @ arr((-0.8, 4.0, 0)), c + arr((-8.0, -11.0, 0)), 0.55, WOOD if t == 1 else M_DIRON, seg=6)   # the prop
        g.box(c + arr((-8.0, -10.5, 0)), (1.8, 1.0, 1.8), M_IRON)
    return list(BODY) + ["stacks", "hose", "arm_f", "arm_n", "item_f", "item_n", "hammer", "legs", "leg_n", "leg_f"]


def d_gates(G, A, t, g="m"):
    """Створки, deployed: a gateway over the Guard — two posts and a lintel above its head — the leaves swung open
    forward from the posts; its own walk through it, the enemy does not."""
    g = G[g]
    hhi = A["head"][1]
    top = max(hhi[1], A["line"]) + 6.0
    xp = 1.0
    mat = _mat(t)
    for sg in (1, -1):
        z = sg * 12.0
        g.box(arr((xp, top / 2, z)), (2.4, top, 2.4), mat if t != 2 else FM.STONE)                    # the posts
        lf = arr((xp + 6.0, 9.0, z + sg * 2.2))
        slab(g, lf, (1.0, 16.0, 9.6), 1 if t <= 2 else 3, R=rot_y(-np.pi / 2 - sg * 0.5), spikes=t >= 3)   # a leaf
        for yy in (3.0, 14.0):                                                                     # its hinges
            g.cyl(arr((xp + 1.0, yy - 0.8, z + sg * 0.6)), arr((xp + 1.0, yy + 0.8, z + sg * 0.6)), 0.5, M_DIRON, seg=8)
    g.box(arr((xp, top + 1.0, 0)), (2.8, 2.4, 28.0), mat if t != 2 else FM.STONE)                    # the lintel
    if t >= 2:
        g.box(arr((xp + 1.5, top + 1.0, 0)), (0.3, 1.0, 6.0), BRASS)
    if t >= 3:
        for z in np.linspace(-12.0, 12.0, 7):
            spike(g, arr((xp, top + 2.2, z)), arr((xp, top + 4.0, z)), 0.5, M_STEEL)
    return list(BODY) + ["stacks", "hose", "arm_f", "arm_n", "item_f", "item_n", "hammer", "legs", "leg_n", "leg_f"]


def d_press(G, A, t, g="m"):
    """Пресс, deployed: the frame on four legs in the ground round the Guard, the weight wound up high over its
    head; the first enemy beside it is crushed."""
    g = G[g]
    hhi = A["head"][1]
    top = max(hhi[1], A["line"]) + 10.0
    fm = WOOD if t == 1 else M_DIRON
    footing(g, t, -8.0, 10.0, -9.5, 9.5)
    xs, zs = (-9.0, 12.0), (-11.0, 11.0)
    for x in xs:
        for z in zs:
            g.cyl(arr((x, 0.0, z)), arr((x * 0.8, top, z * 0.85)), 0.7, fm, seg=6)
    for x in xs:
        g.cyl(arr((x * 0.8, top, -9.6)), arr((x * 0.8, top, 9.6)), 0.8, fm, seg=6)
    xc = sum(xs) * 0.4
    g.cyl(arr((xs[0] * 0.8, top, 0)), arr((xs[1] * 0.8, top, 0)), 0.8, fm, seg=6)
    g.cyl(arr((xc, top + 1.0, 0)), arr((xc, top - 3.0, 0)), 0.45, BRASS if t >= 2 else WOOD, seg=6)     # the screw
    wy = top - 4.6
    if t == 1:
        g.ell(arr((xc, wy, 0)), (3.4, 2.0, 3.4), FM.STONE)
    elif t == 2:
        slab(g, arr((xc, wy, 0)), (6.0, 3.0, 7.0), 2)
    else:
        g.box(arr((xc, wy, 0)), (6.4, 3.0, 7.4), M_DIRON)
        g.box(arr((xc + 0.1, wy + 1.1, 0)), (6.5, 0.6, 7.5), M_IRON)
        for xx in (-2.0, 2.0):
            for zz in (-2.6, 0.0, 2.6):
                spike(g, arr((xc + xx, wy - 1.5, zz)), arr((xc + xx, wy - 3.0, zz)), 0.5, M_STEEL)
    return list(BODY) + ["stacks", "hose", "arm_f", "arm_n", "item_f", "item_n", "hammer", "aug", "legs", "leg_n", "leg_f"]


def d_cauldron(G, A, t, g="m"):
    """Смоляной котёл, deployed: the pot hung from a tripod before the Gorn over a fire, its spout to the enemy:
    I — the pot over a few logs; II — bigger, a tipping crank; III — the tar boiling over, the fire high."""
    g = G[g]
    s = 1.6 if t == 1 else 1.9
    c = arr((21.0, 9.5, 6.0))
    top = c + arr((0, 6.5 * s, 0))
    for i in range(3):                                                                            # the tripod
        a_ = 2 * np.pi * i / 3 + 0.9
        g.cyl(arr((c[0] + np.cos(a_) * 6.5, 0.0, c[2] + np.sin(a_) * 6.5)), top + arr((np.cos(a_), 0, np.sin(a_))) * 0.5,
              0.6, WOOD if t == 1 else M_DIRON, seg=5)
    g.cyl(top, c + arr((0, 2.0 * s, 0)), 0.15, CHAIN, seg=4)
    g.ell(c, (3.0 * s, 2.5 * s, 3.0 * s), WEDGE)                                                  # the pot
    g.cyl(c + arr((0, 1.7 * s, 0)), c + arr((0, 2.3 * s, 0)), 2.75 * s, M_STEEL, seg=16)
    g.cyl(c + arr((0, 2.25 * s, 0)), c + arr((0, 2.35 * s, 0)), 2.25 * s, GLOW if t >= 3 else TAR, seg=16)
    g.cyl(c + arr((2.4, 1.4, 0)) * arr((s, s, 1)), c + arr((4.6, 2.4, 0)) * arr((s, s, 1)), 0.55 * s, M_IRON, r1=0.35 * s, seg=6)
    for i in range(4):                                                                            # the fire under it
        a_ = i * np.pi / 4
        g.cyl(arr((c[0] - np.cos(a_) * 2.6, 0.5, c[2] - np.sin(a_) * 2.6)), arr((c[0] + np.cos(a_) * 2.6, 0.5, c[2] + np.sin(a_) * 2.6)),
              0.45, WOOD, seg=5)
    for i, (dx, dz) in enumerate(((0.0, 0.0), (1.2, 0.8), (-1.0, -0.6))):
        flames(G["fx"], arr((c[0] + dx, 1.4, c[2] + dz)), 1.1 + 0.3 * (t - 1) - 0.3 * i, seed=5 + i)
    if t >= 2:
        piv = c + arr((0, 0.4, 3.2 * s))
        g.cyl(piv - arr((0, 0, 0.4)), piv + arr((0, 0, 0.6)), 0.6, BRASS, seg=8)
        g.cyl(piv + arr((0, 0, 0.4)), piv + arr((-2.0, 3.5, 0.4)), 0.35, M_DIRON, seg=6)
    if t >= 3:
        for i, o in enumerate(((-0.8, 0.4), (0.9, -0.6), (0.2, 1.2))):
            G["fx"].ell(c + arr((o[0], 2.5 * s + 0.3 + i * 0.25, o[1])), (0.5, 0.35, 0.5), GLOW)
        for i, o in enumerate(((0.5, 7.0, -0.5), (-1.0, 9.5, 0.6))):
            G["fx"].ell(c + arr(o), (1.3, 1.7, 1.3), Mat(ramp("#1a1614", "#2e2622", "#4a3e36", "#6a5a4e", "#8c7a6c"), dither=True))
    return list(BODY) + ["stacks", "hose", "arm_f", "arm_n", "item_f", "item_n", "hammer", "aug", "legs", "leg_n", "leg_f"]


def d_tower(G, A, t, g="m"):
    """Громовая вышка, deployed: the lattice mast stood up behind the Sage, high over its head, on guy ropes to
    stakes; the ball on top strikes the nearest enemy. I — timber; II — iron on a stone foot; III — the ball alive."""
    g = G[g]
    base = arr((A["rear"] - 3.0, 0.0, -2.0))
    H = max(A["head"][1][1], A["line"]) + 16.0
    top = base + arr((0, H, 0))
    mat = WOOD if t == 1 else M_IRON
    legs = []
    for i in range(3):
        a_ = 2 * np.pi * i / 3 + 0.5
        o = arr((np.cos(a_), 0, np.sin(a_)))
        legs.append((base + o * 3.0, top + o * 0.6))
    for a, b in legs:
        g.cyl(a, b, 0.4, mat, seg=5)
    for k in np.linspace(0.08, 0.92, 9):
        ring = [lerp(a, b, k) for a, b in legs]
        ring2 = [lerp(a, b, k + 0.09) for a, b in legs]
        for i in range(3):
            g.cyl(ring[i], ring[(i + 1) % 3], 0.22, mat, seg=4)
            if k < 0.85:
                g.cyl(ring[i], ring2[(i + 1) % 3], 0.18, mat, seg=4)
    if t >= 2:
        slab(g, base + arr((0, 1.2, 0)), (6.0, 2.4, 6.0), 2)
    for p in (arr((base[0] - 6.0, 0, base[2] + 9.0)), arr((base[0] + 4.0, 0, base[2] + 11.0)), arr((base[0] - 7.0, 0, base[2] - 8.0))):
        g.cyl(lerp(base, top, 0.72), p + arr((0, 1.0, 0)), 0.14, ROPE, seg=4)                      # the guys
        g.cyl(p, p + arr((0.2, 1.6, 0)), 0.4, WOOD if t == 1 else M_DIRON, seg=5)
    g.ell(top + arr((0, 1.8, 0)), (2.2, 2.2, 2.2), COPPER)
    g.cyl(top, top + arr((0, 0.5, 0)), 1.3, PORC, seg=8)
    if t >= 2:
        g.cyl(top + arr((0, 3.6, 0)), top + arr((0, 6.0, 0)), 0.2, COPPER, r1=0.05, seg=5)          # the rod
    if t >= 3:
        G["fx"].ell(top + arr((0, 1.8, 0)), (1.3, 1.3, 1.3), GH.ENERGY)
        from leaders_h import zigzag
        for i, o in enumerate(((3.0, 1.6, 1.0), (-2.6, 2.6, -0.8), (0.8, 3.4, 2.0))):
            zigzag(G["fx"], top + arr((0, 1.8, 0)), top + arr((0, 1.8, 0)) + arr(o), n=3, amp=0.4, seed=50 + i, r=0.16)
    return list(BODY) + ["stacks", "hose", "arm_f", "arm_n", "item_f", "item_n", "aug", "manip", "legs", "leg_n", "leg_f"]


def d_crane(G, A, t, g="m"):
    """Подъёмная стрела, deployed: the post planted behind the Mechanic, the jib raised out over its head to the
    front, the hook hanging before it, an outrigger dug in behind; it sets a golem beside it down elsewhere."""
    g = G[g]
    mat = WOOD if t == 1 else M_IRON
    post0 = arr((A["rear"] - 2.5, 0.0, 3.0))
    post1 = arr((A["rear"] - 2.5, max(A["line"], A["head"][1][1]) + 8.0, 3.0))
    g.cyl(post0, post1, 0.85, mat, seg=6)
    tip = arr((17.0, post1[1] + 5.0, 4.0))
    if t == 1:
        g.cyl(post1, tip, 0.6, WOOD, seg=6)
    else:
        nrm = unit(np.cross(tip - post1, arr((0, 0, 1.0)))) * 0.9
        a0, a1, b0, b1 = post1 + nrm, tip + nrm * 0.4, post1 - nrm, tip - nrm * 0.4
        g.cyl(a0, a1, 0.3, M_IRON, seg=5)
        g.cyl(b0, b1, 0.3, M_IRON, seg=5)
        for k in np.linspace(0, 1, 9)[:-1]:
            g.cyl(lerp(a0, a1, k), lerp(b0, b1, k + 1 / 8), 0.18, M_IRON, seg=4)
        g.cyl(tip - arr((0, 0, 0.3)), tip + arr((0, 0, 0.3)), 1.0, BRASS, seg=12)
        g.cyl(post0 + arr((0.3, 6.0, 0)) - arr((0, 0, 1.2)), post0 + arr((0.3, 6.0, 0)) + arr((0, 0, 1.2)), 1.1, M_DIRON, seg=10)
    out = arr((post0[0] - 8.0, 0.0, post0[2]))
    g.cyl(lerp(post0, post1, 0.45), out + arr((0, 0.6, 0)), 0.5, mat, seg=6)                      # the outrigger
    g.box(out + arr((0, 0.6, 0)), (2.4, 1.2, 2.4), M_DIRON if t >= 2 else WOOD)
    g.cyl(post1, out + arr((0, 1.2, 0)), 0.2, ROPE, seg=4)                                       # the back stay
    hook = tip - arr((0, 16.0, 0))
    g.cyl(tip, hook, 0.16, ROPE if t == 1 else CHAIN, seg=4)
    if t < 3:
        g.cyl(hook, hook - arr((0, 1.3, 0)), 0.4, M_DIRON, seg=6)
        for a_ in np.linspace(np.pi, 2.2 * np.pi, 6):
            g.ell(hook - arr((0, 2.4, 0)) + arr((np.cos(a_), np.sin(a_), 0)) * 1.1, (0.38, 0.38, 0.38), M_IRON)
    else:
        g.box(hook - arr((0, 0.6, 0)), (1.8, 1.3, 1.3), M_DIRON)
        for sg in (1, -1):
            spike(g, hook - arr((0, 1.0, 0)) + arr((sg * 0.7, 0, 0)), hook - arr((0, 3.6, 0)) + arr((sg * 1.8, 0, 0)), 0.5, M_STEEL)
        g.box(out + arr((0, 2.4, 0)), (3.0, 2.4, 3.0), FM.STONE)                                  # the counterweight
    return list(BODY) + ["stacks", "hose", "arm_f", "arm_n", "item_f", "item_n", "aug", "manip", "legs", "leg_n", "leg_f"]


def d_forge(G, A, t, g="m"):
    """Полевая кузня, deployed: the brick hearth set down before the Mechanic, its mouth glowing, the stovepipe up;
    an anvil on a stump beside it. II — bellows; III — white-hot, sparks off the anvil."""
    g = G[g]
    c = arr((14.0, 3.0, 5.0))
    slab(g, c, (6.0, 6.0, 6.0), 2)
    g.box(c + arr((3.05, -0.6, 0)), (0.2, 2.4, 3.0), M_HOLE)                                      # the mouth, to the front
    g.box(c + arr((3.0, -0.8, 0)), (0.25, 1.8, 2.4), GLOW)
    G["fx"].ell(c + arr((3.4, -0.6, 0)), (0.3, 1.0, 1.3), GLOW)
    g.cyl(c + arr((-1.6, 3.0, -1.6)), c + arr((-1.8, 13.0, -1.6)), 0.7, M_DIRON, seg=8)            # the stovepipe
    g.cyl(c + arr((-1.8, 13.0, -1.6)), c + arr((-1.8, 13.6, -1.6)), 1.15, M_IRON, seg=8)
    G["fx"].ell(c + arr((-1.6, 15.8, -1.6)), (1.2, 1.6, 1.2), Mat(ramp("#1a1614", "#2e2622", "#4a3e36", "#6a5a4e", "#8c7a6c"), dither=True))
    st = arr((14.0, 0.0, -6.0))
    g.cyl(st, st + arr((0, 3.2, 0)), 1.6, WOOD, seg=10)                                            # the stump
    an = st + arr((0, 4.0, 0))
    g.box(an, (3.0, 1.0, 1.6), M_DIRON)
    g.cyl(an + arr((1.5, 0.1, 0)), an + arr((3.2, 0.2, 0)), 0.5, M_DIRON, r1=0.12, seg=6)
    g.box(an + arr((0, 0.52, 0)), (3.0, 0.06, 1.6), GLOW if t >= 3 else EDGE)
    if t >= 2:
        b = c + arr((-1.0, -1.4, 4.2))
        g.solid([b + arr((-1.6, 0.9, -0.6)), b + arr((-1.6, -0.9, -0.6)), b + arr((-1.6, 0.9, 0.6)), b + arr((-1.6, -0.9, 0.6)),
                 b + arr((1.4, 0.2, 0)), b + arr((1.4, -0.2, 0))], [[0, 1, 3, 2], [0, 2, 4], [1, 3, 5], [0, 1, 5, 4], [2, 3, 5, 4]], LEATHER)
        g.box(b + arr((-1.7, 0, 0)), (0.3, 2.0, 1.4), WOOD)
    if t >= 3:
        GH.sparks(G["fx"], an + arr((0.4, 1.2, 0.0)), n=7, spread=2.0, seed=14, big=False)
    return list(BODY) + ["stacks", "hose", "arm_f", "arm_n", "item_f", "item_n", "aug", "manip", "legs", "leg_n", "leg_f"]


DEPLOYED = {"w_tower": d_loopholes, "w_wall": d_shieldwall, "w_gate": d_gates, "w_press": d_press,
            "w_pitch": d_cauldron, "w_thunder": d_tower, "w_boom": d_crane, "w_forge": d_forge}


WEAPONS = {"turret": turret, "claw": claw, "rockets": rockets, "harpoon": harpoon, "chainsaw": chainsaw,
           "piledriver": piledriver, "scythe": scythe, "flail": flail, "ram": ram_nose, "spark": spark_hammer,
           "torch": torch, "rod": rod, "hot": hot, "tracks": tracks, "c_saw": sawlegs, "a_spring": spring,
           "a_mirror": reflector, "anchor": anchor, "magnet": magnet, "w_tower": b_loopholes,
           "w_wall": b_shieldwall, "w_gate": b_gates, "w_press": b_press, "w_pitch": b_cauldron,
           "w_thunder": b_tower, "w_boom": b_crane, "w_forge": b_forge,
           "nozzles": nozzles, "whirl": fan, "dome": dome, "mill": millstones, "poker": poker,
           "fire": core("fire"), "volt": core("volt"), "bombcore": core("bombcore")}
# the run puts a module of `for: []` on golems only (run.rs, `fits`): the leaders who are men — the Inventor, the
# Maniac, the Architect — carry only what names them (the coil, the catapult)
ANY = ("Страж", "Мудрец", "Горн", "Орудие", "Механик", "Каменщик", "Отец колосса")
MELEE = ("Страж", "Горн", "Отец колосса")
ON = {"turret": ANY, "claw": ANY, "rockets": ANY, "gatling": ("Орудие",), "harpoon": MELEE, "chainsaw": MELEE,
      "piledriver": MELEE, "scythe": ("Страж", "Отец колосса"),
      "flail": ANY, "ram": ANY, "spark": ANY, "torch": ANY, "rod": ANY,
      "hot": tuple(f for f in ANY if f != "Страж"),                       # the Guard's is guard_modules.hot_armour
      "a_coil": ("Мудрец", "Горн", "Изобретатель"), "c_catapult": ("Орудие", "Маньяк"),
      # the new ones: any golem's legs and breast (the Inventor's and the Maniac's are on golems too), the Guard's
      # anchor, the Gorn's magnet, the Gun's knock-back slugs; the Architect's buildings on the frames that raise them
      "tracks": ANY, "c_saw": ANY, "a_spring": ANY, "a_mirror": ANY, "anchor": ("Страж",), "magnet": ("Горн",),
      "buffer": ("Орудие",), "w_tower": ("Орудие",), "w_wall": ("Страж",), "w_gate": ("Страж",),
      "w_press": ("Страж",), "w_pitch": ("Горн",), "w_thunder": ("Мудрец",), "w_boom": ("Механик",),
      "w_forge": ("Механик",),
      # the rare modules on any golem (the bouncing ball on the Gun) and the cores in any golem's breast
      "nozzles": ANY, "whirl": ANY, "dome": ANY, "mill": ANY, "poker": ANY, "bounce": ("Орудие",),
      "fire": ANY, "volt": ANY, "bombcore": ANY}
# drawn off the frame's own build (frame_modules.golem's info), not off the anchors
ON_INFO = {"gatling": gatling, "a_coil": coil, "c_catapult": catapult, "buffer": breaker, "bounce": bounce}


def put(G, info, key, t, guard=False, g="m", frame=None, deployed=False):
    """Bolt the weapon `key` at level t on a body built by frame_modules.golem (or the Guard's guard_idle); a building
    deployed stands unfolded on the ground instead (DEPLOYED)."""
    if key in ON_INFO:
        return [(g, p) for p in ON_INFO[key](G, info, t, g)]
    A = anchors(G, info, guard, frame)
    if deployed and key in DEPLOYED:
        return [(g, p) for p in DEPLOYED[key](G, A, t, g)]
    k = A["at"].get("k", 1.0) if key in PIVOT else 1.0                  # what lies on the body's skin keeps its size
    if k == 1.0:
        allow = WEAPONS[key](G, A, t, g)
    else:                                                                   # built at its size, grown about its mount
        from humanoid import Parts
        T = Parts()
        allow = WEAPONS[key](T, A, t, g)
        p = PIVOT[key](A)
        for grp in list(T.keys()):
            if grp == "ground":                                             # it runs to the ground: drawn as it is
                G[grp].extend(T[grp])
                continue
            G[grp].extend(T[grp].transformed(t=-p).scaled(k).transformed(t=p))
    return [(g, p) for p in allow]


def parts(frame, key, t=1, A=None, deployed=False):
    """The frame wearing the weapon: (G, allow)."""
    if frame == "Страж":
        import guard_modules as GM
        import humanoid as HM
        G, info = HM.guard_idle(GM.P)
        return G, list(HM.ALLOWED) + put(G, info, key, t, guard=True, g="m_w", frame=frame, deployed=deployed)
    G, info, allow = FM.golem(frame, A=A)
    return G, allow + put(G, info, key, t, frame=frame, deployed=deployed)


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
    # python3 weapon_modules.py [frame [keys…]] [--deploy]: --deploy shows the buildings unfolded (pose "deploy")
    dep = "--deploy" in sys.argv
    argv = [a for a in sys.argv[1:] if not a.startswith("--")]
    frames = argv[:1] or ["Страж", "Орудие"]
    keys = argv[1:]
    rows = []
    for frame in frames:
        for key in (keys or [k for k, fr in ON.items() if frame in fr]):
            if frame not in ON[key]:
                continue
            row = []
            for t in (1, 2, 3):
                G, allow = parts(frame, key, t, deployed=dep)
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
