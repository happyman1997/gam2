"""The swarm's leaders drawn flat, as its bugs are (swarm_bugs.py; ART.md, «Лидеры роя»): the same few lit shapes,
seams, one outline and a rim, each in its leader's colours and far bigger than a bug.

- Матка (size 6): a long swollen sack of an abdomen, pale membrane stretched between dark plates, gold eggs showing
  through it; the egg-tube at its end and a clutch on the ground; a small armoured head with a crown of bone spikes,
  the stubs of shed wings; slow, she bites when she must.
- Разум улья (size 4): a great wrinkled brain, its furrow down the middle, violet nodes alight in it, carried on a
  pale soft grub of a body; under it a small face, a cluster of eyes and feathery feelers tipped with light.
- Пожиратель (size 5, grows to 7): a low heavy beast that is almost all mouth — four bone jaws round a red throat,
  plates along its back, spikes on them; every stage more plates and spikes, the last with ichor glowing green in
  the cracks.
- Чума (size 3): a parasitoid wasp — a thin waist, a sickle of an abdomen in rust stripes, a pouch of green eggs, smoky
  wings, and an egg-needle longer than she is, trailed behind and swung forward under her in the attack.

    python3 tools/sprites/swarm_leaders_flat.py   -> out/swarm_leaders_flat.png: each in every pose, ×1 on the ground
                                                     and ×3
"""
import math
import numpy as np
import swarm_bugs as B
from swarm_bugs import ramp, Rig, outline, rim, BONE, EYE, PSI, GOLD, CREAM, FLESH, TOXIC, RUST, WINGC, MEAT

MEMB = ramp("#3c2418", "#7c4e30", "#b8865a", "#e2c090", "#fff2d4")         # the Mother's stretched membrane
BRAIN = ramp("#341630", "#70345e", "#ae6690", "#dca0c0", "#ffe2f0")        # the Hive Mind's brain
GRUB = ramp("#3a3040", "#72647a", "#ac9cb0", "#d8cad8", "#fcf2fa")        # its soft pale body
SMOKE = ramp("#262418", "#403c2a", "#625c40", "#8c8460", "#c4bc94")        # the Plague's wings
STUB = ramp("#2a1a10", "#4e3420", "#7a5636", "#a8805a", "#d8b48c")      # the Mother's shed wings, gone dull
THROAT = ramp("#1a0206", "#3c060e", "#6e1018", "#a8242a", "#e05848")

# the canvas each is drawn on and its ground point; the Devourer's grows with his stage
SIZES = {"Матка": (180, 100, 112, 86), "Разум улья": (100, 88, 48, 74), "Чума": (120, 76, 62, 64)}
# from his second stage he stands on 3×3 cells, not 2×2 (sim: `swell`, `DEVOURER_BIG`): drawn half as big again
GROW = (1.0, 1.13, 1.5, 1.7)


def thick_leg(r, hip, knee, foot, near=True, w=(3, 2), rmp=None, lift=False, claw=True):
    """A leader's leg: thicker, and a bone claw at the foot."""
    r.leg(50 if near else 8, hip, knee, foot, near, w, rmp, lift)
    if claw and near and not r.dead:
        fx, fy = foot
        if lift:
            fx, fy = fx + 2, fy - 2
        r.dots(51, [(fx + 1, fy - 1, BONE[3]), (fx + 2, fy, BONE[2])])


def six(r, hips, knees, feet, w=(3, 2), far_dy=3, raise_front=False, rmp=None):
    """Three pairs of legs as on a bug (r.hips, knees as offsets, feet as x offsets on the ground)."""
    G = B.GY
    for k, ((hx, hy), (kx, ky), fdx) in enumerate(zip(hips, knees, feet)):
        knee, foot = (hx + kx, hy + ky), (hx + fdx, G)
        if raise_front and k == 0:
            knee, foot = (hx + kx + 2, hy + ky - 5), (hx + fdx + 4, hy + 2)
        thick_leg(r, (hx, hy), knee, foot, True, w, rmp, B.lifts(r, k) and not (raise_front and k == 0))
        thick_leg(r, (hx + 2, hy - 2), (knee[0] + 3, knee[1] - 2), (foot[0] + 4, foot[1] - far_dy), False, w, rmp,
                  B.lifts(r, k + 3))


# ---- Матка ---------------------------------------------------------------------------------------------------------

def matka(r):
    a = r.attack
    bob = r.bob
    G = B.GY
    ax, ay, arx, ary = 64.0, 61.0 + bob, 46.0, 23.0
    tx, ty = 117.0 + (2 if a else 0), 58.0 + bob
    hx, hy = 131.0 + (5 if a else 0), 52.0 + bob + (3 if a else 0)
    r.head = (hx, hy, 8.0, 7.2, 0.1)
    r.jaw = (hx + 7.5, hy + 2)
    # the clutch on the ground behind her, and the egg-tube it came out of
    for k, (x, y) in enumerate(((6, G - 2), (11, G - 1), (8, G - 5), (14, G - 4), (3, G - 1))):
        r.blob(4 + k * 0.01, x, y, 2.6, 2.2, 0.0, CREAM, seam=0.4, bands=(-0.4, 0.1, 0.5, 0.86))
    r.blob(18, 20, ay + 12, 5, 3.2, 0.5, lift=-1)
    # the sack: pale membrane stretched in rings, dark plates riding on its top, eggs glowing through
    segs = tuple(-0.8 + i * 0.2 for i in range(9))
    r.blob(20, ax, ay, arx, ary, 0.02, MEMB, segs=segs, bands=(-0.35, 0.15, 0.55, 0.9))
    eggs = [(-0.62, 0.35), (-0.44, 0.55), (-0.25, 0.3), (-0.05, 0.58), (0.15, 0.35), (0.33, 0.6), (0.5, 0.3), (-0.8, 0.1),
            (0.62, 0.52)]
    for k, (u, v) in enumerate(eggs):
        r.blob(21 + k * 0.01, ax + arx * u, ay + ary * v * 0.75, 2.6, 2.1, 0.0, GOLD, seam=0.25, bands=(-0.4, 0.1, 0.5, 0.85))
    for k in range(8):
        u = -0.78 + k * 0.2
        x = ax + arx * u
        y = ay - ary * math.sqrt(max(0.0, 1 - u * u)) * 0.92 + 2.5
        r.blob(23 + k * 0.01, x, y, 5.0 * (1 - 0.3 * abs(u)), 3.0, -0.08 * u, None, seam=0.4)
    # the shed wings' stubs on her back
    for z, ox, base in ((6, 3, 1), (62, 0, 2)):
        x, y = tx - 4 + ox, ty - 5 - ox * 0.5
        B_pts = [(x, y), (x - 9, y - 7), (x - 12, y - 5), (x - 10, y - 2), (x - 13, y - 1), (x - 6, y + 1)]
        r.shape(z, B_pts, STUB, base=base, seam=0.3)
    # chest and head; a crown of bone spikes, mandibles, a cluster of eyes
    r.blob(30, tx, ty, 10.0, 8.0, -0.3)
    r.blob(40, hx, hy, 8.0, 7.2, 0.1)
    for k, dx in enumerate((-4, -1.5, 1, 3.5)):
        h = (5, 7, 7, 5)[k]
        r.shape(42 + k * 0.01, [(hx + dx - 1.5, hy - 4), (hx + dx - 0.5 + (dx * 0.3), hy - 5 - h), (hx + dx + 1.5, hy - 4)],
                BONE, base=3, seam=0.4)
    o = 3 if a else 0
    jx, jy = r.jaw
    r.line(46, [(jx - 1, jy - 1 - o * 0.5), (jx + 3, jy - 1 - o), (jx + 5, jy + 2 - o)], 2, BONE, 2)
    r.line(44, [(jx - 1, jy + 2), (jx + 3, jy + 3 + o * 0.5), (jx + 3.5, jy + 6 + o * 0.5)], 2, BONE, 1)
    for x, y in ((hx + 2, hy - 1), (hx + 4, hy + 0.5), (hx + 1, hy + 1.5)):
        B.eye(r, x, y)
    B.feelers(r, "elbow", length=1.5)
    # six legs, the front ones raised to bite; her bulk drags on the ground
    hips = [(tx + 4, ty + 6), (tx + 1, ty + 7), (tx - 3, ty + 6)]
    six(r, hips, [(7, 2), (1, 6), (-7, 3)], [13, 0, -12], raise_front=a)


# ---- Разум улья ----------------------------------------------------------------------------------------------------

def razum(r):
    a = r.attack
    bob = r.bob
    G = B.GY
    # the soft grub of a body, its rings lying on the ground under the brain
    xs = [16, 23, 30, 37, 44, 51]
    for i, x in enumerate(xs):
        ry = 6.2 + 0.8 * math.sin(math.pi * i / 5)
        y = G - ry - 0.3 + (bob if i % 2 == 0 else 0)
        r.blob(20 + i, x + (1 if r.walk == 1 else 0) * (i - 2.5) * 0.3, y, 5.4, ry, 0.0, GRUB, seam=0.35,
               bands=(-0.35, 0.15, 0.55, 0.9))
    for k, x in enumerate((50, 44, 38, 30)):                            # stubs of legs at the rings
        up = r.walk is not None and (k % 2 == r.walk)
        r.line(10, [(x, G - 3), (x + 1 + up, G - up)], 2, GRUB, 1, seam=0.0)
    # the brain: two lobes and the furrow between them, its folds, the nodes of light in it
    bx, by = 34.0 + (1 if a else 0), 46.0 + bob
    brx, bry = 23.0, 18.0
    r.blob(30, bx, by, brx, bry, -0.1, BRAIN, seam=0.45, bands=(-0.45, 0.05, 0.5, 0.88))

    def folds(p, bx=bx, by=by):
        yy, xx = B.YY, B.XX
        u, v = (xx - bx) / brx, (yy - by) / bry
        inside = (u * u + v * v < 0.9) & p.a
        # the gyri: wavy dark lines across the brain, bent with its curve
        wave = np.sin(u * 8.0 + np.sin(v * 10.0) * 1.4) + 0.6 * np.sin(v * 12.0 + u * 3.0)
        line = (np.abs(wave) < 0.22) & inside
        p.rgb[line] = p.rgb[line] * 0.62
        # the furrow between the lobes: a dark line from the front top to the back
        fur = (np.abs(v + 0.2 - 0.38 * u * u + 0.12 * u) < 0.075) & inside & (u > -0.9)
        p.rgb[fur] = BRAIN[0]
    r.add(31, folds)
    lit = [(-0.5, -0.3), (-0.1, -0.55), (0.35, -0.35), (0.1, 0.2), (-0.45, 0.35), (0.55, 0.15)]
    if a:
        lit += [(0.25, -0.05), (-0.25, -0.05), (0.7, -0.2), (-0.7, 0.0)]
    for k, (u, v) in enumerate(lit):
        x, y = bx + brx * u, by + bry * v
        r.dots(33 + k * 0.01, [(x, y, PSI[4]), (x + 1, y, PSI[4]), (x, y + 1, PSI[3]), (x + 1, y + 1, PSI[3]),
                               (x - 1, y, PSI[2]), (x + 2, y + 1, PSI[2]), (x, y - 1, PSI[2]), (x + 1, y + 2, PSI[2])])
    # the face under the brain's front: eyes, mandibles, feathery feelers tipped with light
    fx, fy = 57.0 + (2 if a else 0), 60.0 + bob - (1 if a else 0)
    r.head = (fx, fy, 5.4, 5.0, 0.0)
    r.jaw = (fx + 5, fy + 1.5)
    r.blob(40, fx, fy, 5.4, 5.0, 0.0)
    B.jaws(r, "ant")
    for x, y in ((fx + 1.5, fy - 2), (fx + 3.5, fy - 0.5), (fx + 0.5, fy)):
        B.eye(r, x, y)
    reach = 4 if a else 0
    for z, ox, base in ((56, 0, 3), (12, -3, 2)):
        pts = [(fx + 2 + ox, fy - 4), (fx + 7 + ox + reach, fy - 9), (fx + 12 + ox + reach * 1.5, fy - 11)]
        r.line(z, pts, 1, None, base, seam=0.0)
        for t in (0.35, 0.55, 0.75):                                     # the feathering
            x = pts[0][0] + (pts[2][0] - pts[0][0]) * t
            y = pts[0][1] + (pts[2][1] - pts[0][1]) * t
            r.dots(z + 0.2, [(x - 1, y - 1, r.ch[base]), (x + 1, y + 1, r.ch[base - 1])])
        r.dots(z + 0.3, [(pts[2][0], pts[2][1], PSI[4]), (pts[2][0] + 1, pts[2][1], PSI[3]), (pts[2][0], pts[2][1] - 1, PSI[3])])


# ---- Пожиратель ----------------------------------------------------------------------------------------------------

def pozhiratel(r, stage, s, jaws=False):
    """`jaws` — Жвалы вожака (his graft on Кислотные жвалы): his tusks drip acid, the throat glows with it, his bite
    spatters it."""
    a = r.attack
    bob = r.bob
    G = B.GY
    def P(x, y):                                       # the beast's own coordinates, grown with its stage
        return (B.GX + (x - 46) * s, G + (y - 62) * s)
    cx, cy = P(40, 42 + bob)
    lean = 4 if a else 0
    # the hulk: a heavy low body, a darker belly
    r.blob(20, cx, cy, 27 * s, 15 * s, -0.05, segs=(-0.6, -0.25, 0.1))
    bx_, by_ = P(42, 52 + bob)
    r.blob(21, bx_, by_, 22 * s, 5 * s, 0.0, lift=-1, seam=0.0)
    # the plates along the back, more with each stage, spikes on them
    n = 4 + stage
    for k in range(n):
        t = k / (n - 1)
        x, y = P(16 + 42 * t, 31 - 3 * math.sin(math.pi * t) + bob)
        r.blob(24 + k * 0.01, x, y, 8.5 * s, 5.2 * s, -0.25 + 0.5 * t, seam=0.55)
        if stage >= 3:                                  # the third stage: ichor alight in the cracks
            crack = [(x - 4 * s, y + 1), (x - 1.5 * s, y - 1), (x + 0.5 * s, y + 1.5), (x + 3 * s, y - 0.5)]
            r.line(24.5 + k * 0.01, crack, 1, TOXIC, 3, seam=0.0)
        h = (5 + stage + 2 * math.sin(math.pi * t)) * s
        r.shape(26 + k * 0.01, [(x - 2 * s, y - 3 * s), (x - 1 * s + 1, y - 3 * s - h), (x + 2 * s, y - 3 * s)], BONE, base=3, seam=0.45)
    # the maw: a broad head, the red throat ringed with teeth, four bone tusks round it
    hx, hy = P(68 + lean, 44 + bob + (2 if a else 0))
    r.head = (hx, hy, 11 * s, 10 * s, 0.0)
    r.blob(40, hx, hy, 11 * s, 10 * s, 0.0)
    tx_, ty_ = hx + 7 * s, hy + 1 * s
    r.blob(41, tx_, ty_, 5.5 * s, 7 * s, 0.0, THROAT, seam=0.55, bands=(-0.7, -0.3, 0.2, 0.75))
    r.blob(41.5, tx_ + 1.5 * s, ty_ + 0.5 * s, 2.5 * s, 4 * s, 0.0, ramp("#0a0003", "#14020a", "#24040e", "#3a0812", "#5a1018"), seam=0.0)
    for i in range(7):                                  # teeth round the throat's rim
        ang = -1.3 + i * 0.43
        x, y = tx_ + 4.5 * s * math.cos(ang), ty_ + 6.2 * s * math.sin(ang)
        r.dots(42 + i * 0.01, [(x, y, BONE[4]), (x + (1 if math.cos(ang) > 0 else -1), y, BONE[2])])
    open_ = 1.7 if a else 1.0
    if jaws:                                            # the acid welling up in the throat
        r.blob(41.7, tx_ + 1.5 * s, ty_ + 1.5 * s, 2.0 * s, 2.6 * s, 0.0, TOXIC, seam=0.0)
        r.dots(41.8, [(tx_ + 1 * s, ty_ + 2.5 * s, TOXIC[4]), (tx_ + 2 * s, ty_ + 0.5 * s, TOXIC[3])])

    def tusk(z, x0, y0, sign, reach, base):
        """A jaw: thick at its root, bent out and forward, hooking back in at its point."""
        pts = [(x0 + reach * f * s, y0 + sign * s * (g * open_)) for f, g in ((0, 0), (0.45, 3.2), (0.8, 3.0), (1.0, 0.6))]
        for (pa, pb), w in zip(zip(pts, pts[1:]), (3, 2, 1)):
            r.line(z, [pa, pb], max(1, int(round(w * s))), BONE, base)
        r.dots(z + 0.1, [(pts[-1][0], pts[-1][1], BONE[4])])
        if jaws:                                        # acid along the hook, dripping off its point
            r.line(z + 0.2, [pts[-2], pts[-1]], 1, TOXIC, 3, seam=0.0)
            tx, ty = pts[-1]
            r.dots(z + 0.3, [(tx, ty, TOXIC[4]), (tx, ty + 2, TOXIC[3]), (tx, ty + 3, TOXIC[2])]
                   + ([(tx + 1, ty + 5, TOXIC[3])] if sign > 0 or not a else []))
    tusk(47, tx_ - 3 * s, ty_ - 6 * s, -1, 16, 3)                       # the upper pair
    tusk(45, tx_ - 5 * s, ty_ - 4.5 * s, -1, 13, 1)
    tusk(46, tx_ - 3 * s, ty_ + 6 * s, 1, 15, 2)                        # the lower pair
    tusk(44, tx_ - 5 * s, ty_ + 4.5 * s, 1, 12, 1)
    if jaws and a:                                      # the bite spatters it on what stands by the prey
        sx, sy = tx_ + 16 * s, ty_
        r.dots(48, [(sx + dx * s, sy + dy * s, TOXIC[k]) for dx, dy, k in
                    ((2, -4, 4), (5, -2, 3), (4, 2, 4), (7, 0, 2), (1, 4, 3), (6, -5, 3), (8, 3, 2))])
    ex, ey = hx - 3 * s, hy - 5 * s
    for x, y in ((ex, ey), (ex + 3, ey + 1), (ex - 2, ey + 1.5)):
        B.eye(r, x, y)
    # six heavy legs, bone claws
    hips = [P(58, 52 + bob), P(44, 54 + bob), P(28, 52 + bob)]
    six(r, hips, [(7 * s, 2 * s), (1 * s, 5 * s), (-7 * s, 3 * s)], [12 * s, 0, -12 * s], w=(max(3, int(3 * s)), max(2, int(2.5 * s))),
        far_dy=3 * s, raise_front=False)


# ---- Чума ----------------------------------------------------------------------------------------------------------

def chuma(r):
    a = r.attack
    bob = r.bob - 2
    G = B.GY
    tx, ty = 66.0, 42.0 + bob
    hx, hy = 76.0 + (2 if a else 0), 40.0 + bob + (2 if a else 0)
    r.head = (hx, hy, 4.6, 4.3, 0.1)
    r.jaw = (hx + 4, hy + 1.5)
    # smoky wings raised over the back
    for z, ox, base in ((6, 4, 1), (62, 0, 2)):
        x, y = tx - 2 + ox, ty - 4 - ox * 0.5
        r.shape(z, [(x, y), (x - 8, y - 12), (x - 22, y - 16), (x - 26, y - 13), (x - 12, y - 3)], SMOKE, base=base, seam=0.3)
    # the sickle of an abdomen: beads along a curve bending down, rust stripes; in the attack it swings under her
    curl = 0.9 if a else 0.0
    pts = []
    N = 16 if a else 10
    for i in range(N):
        t = i / (N - 1)
        ang = 0.15 + t * (0.9 + curl)
        L_ = 6 + 30 * t
        pts.append((tx - 8 - L_ * math.cos(ang) + (curl * t * t * 22), ty + 4 + L_ * math.sin(ang) * 0.55 - curl * t * 6))
    for i, (x, y) in enumerate(pts):
        t = i / (N - 1)
        rr = 5.2 - abs(t * 9 - 3) * 0.45
        r.blob(20 + i * 0.1, x, y, max(rr, 2.0), max(rr * 0.85, 1.8), 0.0, RUST if int(t * 9.99) // 2 % 2 else None,
               seam=0.2 if int(t * 9.99) % 2 else 0.0)
    # the pouch of green eggs under the front of the abdomen
    px, py = pts[N // 5][0] + 2, pts[N // 5][1] + 5
    r.blob(19, px, py, 4.6, 3.6, 0.0, CREAM, seam=0.35, bands=(-0.5, 0.0, 0.5, 0.86))
    for k, (dx, dy) in enumerate(((-2, 0), (1, -1), (2, 1.5))):
        r.blob(19.5 + k * 0.01, px + dx, py + dy, 1.4, 1.2, 0.0, TOXIC, seam=0.3)
    # the egg-needle: trailed behind to the ground — swung forward under her in the attack
    ex, ey = pts[-1]
    if a:
        needle = [(ex, ey), (ex + 10, ey + 5), (ex + 40, G - 4), (ex + 62, G - 10)]
    else:
        needle = [(ex, ey), (ex - 6, ey + 6), (ex - 12, G - 1), (ex - 22, G)]
    r.line(18, needle, 1, RUST, 3, seam=0.0)
    r.dots(18.5, [(needle[-1][0], needle[-1][1], TOXIC[3])])
    # the thin waist, the chest, the head with its great eyes and long feelers
    r.line(26, [(tx - 6, ty + 2), (pts[0][0] + 3, pts[0][1])], 2, None, 2)
    r.blob(30, tx, ty, 6.5, 5.5, -0.1)
    r.blob(40, hx, hy, 4.6, 4.3, 0.1)
    B.jaws(r, "ant")
    B.eye(r, hx + 1, hy - 1.2, big=True)
    B.feelers(r, "whip", length=1.4)
    hips = [(tx + 3, ty + 4), (tx, ty + 5), (tx - 3, ty + 4)]
    six(r, hips, [(5, -2), (1, 2), (-6, -1)], [9, -1, -12], w=(2, 1), far_dy=3, raise_front=a)


# ---- the sprites ---------------------------------------------------------------------------------------------------

LEADER = {"Матка": "matka", "Разум улья": "razum", "Пожиратель": "pozhiratel", "Чума": "kukushka"}


def leader(name, pose="idle", stage=0, jaws=False):
    """A leader in a pose (the Devourer at his stage 0–3; `jaws` — with Жвалы вожака) on its own canvas:
    (Pic, (w, h, gx, gy))."""
    if pose == "dead":
        p, size = leader(name, "curled", stage, jaws)
        with B.canvas(*size):
            return B.dead(p), size
    if name == "Пожиратель":
        s = GROW[stage]
        size = (int(104 * s) + 8, int(80 * s) + 8, int(46 * s) + 4, int(62 * s) + 6)
    else:
        size = SIZES[name]
    with B.canvas(*size):
        r = Rig(LEADER[name], "dead" if pose == "curled" else pose, 0)
        if name == "Матка":
            matka(r)
        elif name == "Разум улья":
            razum(r)
        elif name == "Пожиратель":
            pozhiratel(r, stage, GROW[stage], jaws)
        else:
            chuma(r)
        p = r.draw()
        outline(p)
        rim(p, B.RIM[LEADER[name]])
    return p, size


def crop(p, size):
    """RGBA cropped to what the leader covers, and its ground point in it."""
    ys, xs = np.nonzero(p.a)
    y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    rgba = np.zeros((y1 - y0, x1 - x0, 4), np.uint8)
    rgba[..., :3] = np.clip(p.rgb[y0:y1, x0:x1], 0, 255).astype(np.uint8)
    rgba[..., 3] = p.a[y0:y1, x0:x1] * 255
    return rgba, int(size[2] - x0), int(size[3] - y0)


POSES = ("idle", "attack", "walk0", "walk1", "dead")


class Sprite:
    """A leader as the scene builders take a sprite (rgb, a, w, h, ox, oy, emit), blown up k times pixel for pixel."""

    def __init__(self, rgba, ox, oy, k=1):
        big = np.repeat(np.repeat(rgba, k, axis=0), k, axis=1)
        self.rgb = big[..., :3].astype(np.float32)
        self.a = big[..., 3] > 0
        self.h, self.w = self.a.shape
        self.ox, self.oy = ox * k + k // 2, oy * k + k - 1
        self.emit, self.smokes = [], []


def sprite(name, pose="idle", stage=0, k=1, fit=None):
    """A leader's sprite; `fit=(w, h)` — the largest whole k it fits into instead."""
    rgba, ox, oy = crop(*leader(name, pose, stage))
    if fit:
        k = max(1, min(fit[0] // rgba.shape[1], fit[1] // rgba.shape[0]))
    return Sprite(rgba, ox, oy, k)


def bake_into(save):
    """The leaders' battle sprites (`Матка_<pose>`, `Пожиратель_<stage>_<pose>`…), their portraits for the cards
    (`portrait/<name>`: the idle sprite blown up pixel for pixel — twice, the Mother once) and the layers of their own
    grafts (bake_personal)."""
    n = 0
    for name in ("Матка", "Разум улья", "Чума", "Пожиратель"):
        for stage in (range(4) if name == "Пожиратель" else (None,)):
            for pose in POSES:
                key = f"{name}_{stage}_{pose}" if stage is not None else f"{name}_{pose}"
                save(key, *crop(*leader(name, pose, stage or 0)))
                n += 1
        rgba, ox, oy = crop(*leader(name, "idle", 0))
        k = 1 if name == "Матка" else 2
        big = np.repeat(np.repeat(rgba, k, axis=0), k, axis=1)
        save(f"portrait/{name}", big, ox * k + k // 2, oy * k + k - 1)
    return n + bake_personal(save)


class _Spr:
    """A drawn leader as module_overlays.overlay takes it."""

    def __init__(self, p, size):
        self.rgb, self.a = p.rgb, p.a
        self.ox, self.oy = size[2], size[3]


# the leader's own grafts (finds.ron, `personal: true`), drawn over him as a layer: key -> what draws it on him
PERSONAL = {"g_jaws": ("Пожиратель", "jaws")}


def bake_personal(save):
    """The layers of the leaders' own grafts: `mod/<leader>_<stage>_<key>_1_<pose>`, over each stage and pose."""
    from module_overlays import overlay
    n = 0
    for key, (name, flag) in PERSONAL.items():
        for stage in (range(4) if name == "Пожиратель" else (None,)):
            for pose in POSES:
                w, size = leader(name, pose, stage or 0, **{flag: True})
                wo, _ = leader(name, pose, stage or 0)
                got = overlay(_Spr(w, size), _Spr(wo, size))
                if got is None:
                    continue
                pre = f"{name}_{stage}" if stage is not None else name
                save(f"mod/{pre}_{key}_1_{pose}", *got)
                n += 1
    return n


def sheet(path, K=3):
    from PIL import Image, ImageDraw, ImageFont
    import os
    font = ImageFont.truetype(os.path.join(os.path.dirname(__file__), "fonts", "PTSerif-Regular.ttf"), 15)
    ground = Image.open(os.path.join(os.path.dirname(__file__), "..", "..", "game", "assets", "ground.png")).convert("RGBA")
    rows = [("Матка", 0), ("Разум улья", 0), ("Чума", 0)] + [("Пожиратель", k) for k in range(4)]
    poses = ("idle", "walk0", "attack", "dead")
    cells = []
    for name, st in rows:
        row = []
        for pose in poses:
            rgba, ox, oy = crop(*leader(name, pose, st))
            row.append((f"{name}{' ' + str(st) if name == 'Пожиратель' else ''} · {pose}", Image.fromarray(rgba, "RGBA"), ox, oy))
        cells.append(row)
    cw = max(im.width for row in cells for _, im, _, _ in row) * K + 16
    rh = [max(im.height for _, im, _, _ in row) * K + 30 for row in cells]
    out = Image.new("RGBA", (cw * len(poses), sum(rh)), (24, 20, 30, 255))
    d = ImageDraw.Draw(out)
    y = 0
    for row, h in zip(cells, rh):
        for ci, (label, im, ox, oy) in enumerate(row):
            patch = ground.crop((200 + ci * 40, 300, 200 + ci * 40 + im.width + 8, 300 + im.height + 8)).copy()
            patch.alpha_composite(im, (4, 4))
            big = patch.resize((patch.width * K, patch.height * K), Image.NEAREST)
            out.alpha_composite(big, (ci * cw + 4, y + 2))
            d.text((ci * cw + 8, y + h - 22), label, fill=(230, 230, 230, 255), font=font)
        y += h
    out.save(path)
    return path


if __name__ == "__main__":
    from paths import out
    print(sheet(out("swarm_leaders_flat.png")))
