"""The world's enemies, drawn flat as pixel art in the swarm's manner (CONCEPT.md, «Враги»; ART.md, «Враги мира»):
the Order — men in a line (steel, a crimson tabard, a gold sun), the Graveyard — the dead (old bone, grave rags,
a cold teal glow, rust), the Thicket — beasts (fur and bristle, bark and moss, amber eyes).

Every body is a rig of plain lit shapes (swarm_bugs.py: an ellipse shaded as an ellipsoid into a few flat tones, a
stroke for a limb, a polygon for a blade or a shield), posed by moving its joints: a man or a dead one stands on two
legs (`stance`), a beast on four (`beast`). One dark outline round the whole body, a rim of light along its top, the
eyes last. Facing right (the game turns the enemy's side round); four variants of each (a shade of colour, a crest,
a scar); the poses the game draws: idle, attack, walk0, walk1, dead (a man falls on his back, a beast on its side).

    python3 tools/sprites/world_enemies.py        -> out/world_enemies.png: every body in every pose, ×3, and a pack of
                                                     them on the field's ground ×2
    python3 tools/sprites/world_enemies.py bake   -> game/assets/sprites (`<Name>_<v>_<pose>`) and assets.json
"""
import math
import os
import sys
import numpy as np
import swarm_bugs as B
from swarm_bugs import ramp

POSES = ("idle", "attack", "walk0", "walk1", "dead")

# ---- colours ------------------------------------------------------------------------------------------------------
STEEL = ramp("#171a22", "#353b49", "#5c6476", "#949cb0", "#e4eaf4")
DSTEEL = ramp("#101219", "#232733", "#3a404e", "#5c6476", "#949cb0")
CRIMSON = ramp("#1e080c", "#4a1016", "#7c1c26", "#b43438", "#ee8270")
SKIN = ramp("#2a1610", "#583222", "#8c583e", "#c4895f", "#f2c89c")
LEATHER = ramp("#1c120a", "#3c2816", "#644426", "#92683c", "#c89a62")
WOOD = ramp("#1a100a", "#3a2414", "#5e3c20", "#8a5e34", "#bc905a")
ROBE = ramp("#3a3430", "#6e665a", "#a89e8a", "#dcd2bc", "#fffaec")
GOLD = B.GOLD
BONE = ramp("#2e2820", "#625644", "#9a8a6c", "#ccbc98", "#f4ecd2")
GHOUL = ramp("#121614", "#26302c", "#44544a", "#728470", "#b0c2a2")
SHROUD = ramp("#14121c", "#2c2838", "#4c4660", "#827c9c", "#ccc8e0")
GLOW = ramp("#06282a", "#0c5654", "#1aa294", "#64e4cc", "#dcfff4")
RUST = B.RUST
GRAVEIRON = ramp("#121214", "#24242a", "#3c3a40", "#5e5a5c", "#8e8880")
WOLF = ramp("#141418", "#2c2c34", "#4e5058", "#82848e", "#c4c6cc")
BOAR = ramp("#120a08", "#2a1812", "#462a1e", "#6c4532", "#9c735a")
BEAR = ramp("#120804", "#2c160a", "#4c2a14", "#784824", "#ae7a48")
CROW = ramp("#07070c", "#13131c", "#222236", "#3a3a56", "#76769c")
BARK = ramp("#120c08", "#2a1e14", "#463424", "#6a563c", "#9c8662")
MOSS = ramp("#0c1808", "#1c3410", "#34561c", "#58882e", "#a0c258")
AMBER = ramp("#3a1a04", "#7a3c08", "#c87412", "#f6b03a", "#fff0b4")
EYE_RED = B.EYE
TUSK = ramp("#4a4236", "#8a8068", "#c8bc9c", "#ece4cc", "#fffcf0")

RIM = {"order": "#f0e4d0", "graveyard": "#bff4e4", "thicket": "#f2dcb0"}


def tint(rmp, v):
    return B.variant(rmp, v)


class Rig(B.Rig):
    """A posed body of the world: the swarm's rig with its own colour, nothing of a bug's."""

    def __init__(self, pose, v, rmp):
        super().__init__("base", pose, v)
        self.ch = rmp
        self.dx = 0
        self.bob = -1 if self.walk == 1 else 0


# ---- a man on two legs ------------------------------------------------------------------------------------------

def stance(r, s=1.0, hunch=0.0, lean=0.0):
    """Where a man's joints are in the pose: (feet, knees, hip, chest, neck, head, shoulders), `s` — his size
    (1 — a man), `hunch` — bent over (a ghoul), `lean` — forward."""
    gx, gy = B.GX, B.GY
    a, w = r.attack, r.walk
    bob = r.bob
    hip = (gx + (2 if a else 0) * s, gy - 15 * s + bob)
    if w == 0:
        fn, ff = (gx + 6 * s, gy), (gx - 6 * s, gy - 1)
        kn, kf = (gx + 4 * s, gy - 8 * s + bob), (gx - 3 * s, gy - 7 * s + bob)
    elif w == 1:
        fn, ff = (gx - 5 * s, gy), (gx + 5 * s, gy - 1)
        kn, kf = (gx - 2 * s, gy - 8 * s + bob), (gx + 4 * s, gy - 7 * s + bob)
    elif a:
        fn, ff = (gx + 8 * s, gy), (gx - 5 * s, gy - 1)
        kn, kf = (gx + 6 * s, gy - 8 * s), (gx - 2 * s, gy - 8 * s)
    else:
        fn, ff = (gx + 3 * s, gy), (gx - 3 * s, gy - 1)
        kn, kf = (gx + 2.5 * s, gy - 8 * s), (gx - 2 * s, gy - 8 * s)
    tilt = (3 if a else 0) * s + lean * s + hunch * s
    chest = (hip[0] + tilt * 0.6, hip[1] - 9 * s + hunch * 2 * s)
    neck = (hip[0] + tilt, hip[1] - 15 * s + hunch * 3 * s)
    head = (neck[0] + 1 * s + hunch * 1.5 * s, neck[1] - 4 * s + hunch * 1 * s)
    sh_n = (neck[0] + 1 * s, neck[1] + 2 * s)
    sh_f = (neck[0] - 2 * s, neck[1] + 1.5 * s)
    return dict(fn=fn, ff=ff, kn=kn, kf=kf, hip=hip, chest=chest, neck=neck, head=head, sh_n=sh_n, sh_f=sh_f)


def legs2(r, j, rmp, boots, w=3, s=1.0, bare=False):
    """Two legs: the far one behind the body a tone darker, the near one before it; boots on the feet."""
    for near, (k, f) in ((False, (j["kf"], j["ff"])), (True, (j["kn"], j["fn"]))):
        z = 22 if near else 8
        hip = (j["hip"][0] + (1 if near else -1.5) * s, j["hip"][1])
        r.line(z, [hip, k], w, rmp, 2 if near else 1)
        r.line(z + 0.1, [k, (f[0], f[1] - 1.5 * s)], w, rmp, 2 if near else 1, seam=0.0)
        if boots and not bare:
            r.shape(z + 0.2, [(f[0] - 2 * s, f[1] - 3 * s), (f[0] + 1.5 * s, f[1] - 3 * s), (f[0] + 3.5 * s, f[1]),
                              (f[0] - 2 * s, f[1])], boots, 2 if near else 1, seam=0.3)


def arm(r, z, sh, hand, rmp, w=3, elbow=None, base=2):
    if elbow is None:
        elbow = ((sh[0] + hand[0]) / 2 + 0.5, (sh[1] + hand[1]) / 2 + 2)
    r.line(z, [sh, elbow], w, rmp, base)
    r.line(z + 0.1, [elbow, hand], w, rmp, base, seam=0.0)


def torso(r, j, rmp, s=1.0, wide=1.0, z=30, lift=0):
    cx, cy = j["chest"]
    hx, hy = j["hip"]
    r.blob(z, (cx + hx) / 2, (cy + hy) / 2 - 1 * s, 5.2 * s * wide, 8.2 * s, 0.12 * (cx - hx) / max(s, 1), rmp, lift=lift)


def face(r, j, s=1.0, rmp=SKIN, eye_col=None):
    hx, hy = j["head"]
    r.blob(40, hx, hy, 3.6 * s, 4.0 * s, 0.0, rmp)
    ex, ey = int(hx + 1.8 * s), int(hy - 0.5 * s)
    c = eye_col if eye_col is not None else rmp[0]
    r.dots(44, [(ex, ey, c)])


def helm(r, j, rmp, s=1.0, kind="kettle", plume=None):
    """A helmet over the head: a kettle hat with a brim, a closed great helm with a slit, a nasal helm."""
    hx, hy = j["head"]
    if kind == "great":
        r.blob(42, hx, hy - 0.5 * s, 4.2 * s, 4.8 * s, 0.0, rmp, lift=1)
        r.line(46, [(hx + 0.5 * s, hy - 0.5 * s), (hx + 4 * s, hy - 0.5 * s)], 1, ramp("#000000", "#000000", "#08080c", "#14141c", "#202028"), 2, seam=0.0)
    elif kind == "kettle":
        r.blob(42, hx - 0.3 * s, hy - 2.2 * s, 3.9 * s, 2.8 * s, 0.0, rmp, lift=1)
        r.line(43, [(hx - 5 * s, hy - 1.0 * s), (hx + 4.5 * s, hy - 1.0 * s)], 2, rmp, 2)
    elif kind == "hood":
        r.blob(42, hx - 0.8 * s, hy - 1.0 * s, 4.4 * s, 4.8 * s, 0.0, rmp)
        r.blob(43, hx + 1.3 * s, hy + 0.6 * s, 2.3 * s, 3.0 * s, 0.0, SKIN)
    elif kind == "nasal":
        r.blob(42, hx - 0.3 * s, hy - 1.8 * s, 3.9 * s, 3.2 * s, 0.0, rmp, lift=1)
        r.line(46, [(hx + 2.6 * s, hy - 1.5 * s), (hx + 2.6 * s, hy + 1.5 * s)], 1, rmp, 3, seam=0.0)
    if plume is not None:
        r.line(39, [(hx - 1 * s, hy - 4.5 * s), (hx - 4 * s, hy - 6 * s), (hx - 7 * s, hy - 4 * s)], 2, plume, 3)


def sun(r, x, y, s=1.0):
    """The Order's sign: a gold sun — a disc and four short rays."""
    r.blob(66, x, y, 1.5 * s, 1.5 * s, 0.0, GOLD, seam=0.0)
    for dx, dy in ((0, -3), (0, 3), (-3, 0), (3, 0)):
        r.dots(67, [(x + dx * s * 0.9, y + dy * s * 0.9, GOLD[3])])


# ---- the Order ----------------------------------------------------------------------------------------------------

def shchitonosets(r, v):
    """A shieldman: full plate, a great helm, a tower shield with the gold sun before him, a short spear over it."""
    steel = tint(STEEL, v)
    j = stance(r)
    legs2(r, j, steel, DSTEEL)
    torso(r, j, steel, wide=1.15)
    hx, hy = j["hip"]
    r.shape(33, [(hx - 5, hy - 4), (hx + 5, hy - 4), (hx + 6, hy + 2), (hx - 5, hy + 2)], tint(CRIMSON, v), 2)
    face(r, j)
    helm(r, j, steel, kind="great", plume=CRIMSON if v in (1, 3) else None)
    # the spear over the shield's top
    sx, sy = j["sh_n"]
    tip = (sx + (15 if r.attack else 10), sy - (2 if r.attack else 7))
    r.line(55, [(sx - 6, sy + 6), tip], 2, WOOD, 2)
    r.shape(56, [(tip[0] - 1, tip[1] - 1), (tip[0] + 4, tip[1] - 2.5), (tip[0] + 1, tip[1] + 2)], steel, 3)
    arm(r, 50, j["sh_n"], (sx + 4, sy + 6), steel)
    # the tower shield: tall, square-shouldered, its rim steel, its field crimson, the sun on it
    cx = j["chest"][0] + (6 if r.attack else 5)
    top, bot = j["neck"][1] - 1, B.GY - 4
    r.shape(60, [(cx - 3, top), (cx + 4, top - 1), (cx + 5, bot - 2), (cx + 1, bot + 1), (cx - 3, bot - 1)], steel, 2)
    r.shape(61, [(cx - 2, top + 1.5), (cx + 3, top + 0.5), (cx + 4, bot - 3), (cx + 1, bot - 0.5), (cx - 2, bot - 2.5)], tint(CRIMSON, v), 2)
    sun(r, cx + 1, (top + bot) / 2 - 1)


def pikiner(r, v):
    """A pikeman: mail and a kettle hat, a crimson tabard, a long pike levelled at the enemy over the front rank."""
    steel = tint(STEEL, v)
    j = stance(r)
    legs2(r, j, tint(LEATHER, v), LEATHER)
    torso(r, j, steel)
    cx, cy = j["chest"]
    hx, hy = j["hip"]
    r.shape(33, [(cx - 3, cy - 3), (cx + 3, cy - 3), (hx + 4, hy + 3), (hx - 3, hy + 3)], tint(CRIMSON, v), 2)
    sun(r, cx + 0.5, cy + 2, 0.8)
    face(r, j)
    helm(r, j, steel, kind="kettle")
    # the pike: from behind him far out in front, a little up — in the attack thrust level and long
    sx, sy = j["sh_n"]
    back = (sx - 12, sy + 7)
    tip = (sx + 28, sy - 3) if r.attack else (sx + 21, sy - 9)
    r.line(52, [back, tip], 2, WOOD, 2)
    r.shape(53, [(tip[0] - 1.5, tip[1] - 1.5), (tip[0] + 4, tip[1] - 1.0 - (0 if r.attack else 1.5)), (tip[0] - 0.5, tip[1] + 1.5)], steel, 3)
    arm(r, 12, j["sh_f"], (sx - 4, sy + 4), steel, base=1)
    arm(r, 50, j["sh_n"], (sx + 5, sy + 2 - (0 if r.attack else 2)), steel)


def arbaletchik(r, v):
    """A crossbowman: a padded leather coat, a hood, a crossbow at his shoulder; a quiver of bolts at his hip."""
    coat = tint(LEATHER, v)
    j = stance(r)
    legs2(r, j, tint(WOOD, v), LEATHER)
    hx, hy = j["hip"]
    r.shape(5, [(hx - 7, hy - 8), (hx - 4, hy - 9), (hx - 3, hy + 2), (hx - 6, hy + 2)], WOOD, 2)
    r.dots(6, [(hx - 6, hy - 10, STEEL[3]), (hx - 5, hy - 10, STEEL[4]), (hx - 4, hy - 11, STEEL[3])])
    torso(r, j, coat)
    r.line(33, [(hx - 5, hy - 2), (hx + 5, hy - 2)], 1, LEATHER, 1)
    face(r, j)
    helm(r, j, tint(CRIMSON, v), kind="hood")
    # the crossbow: a stock at the shoulder, the bow across its front, the string drawn back (loosed in the attack)
    sx, sy = j["sh_n"]
    s0, s1 = (sx - 2, sy + 2), (sx + 13, sy + 0)
    r.line(54, [s0, s1], 2, WOOD, 2)
    bx = s1[0] - 2
    r.line(55, [(bx - 1, sy - 6), (bx + 1, sy), (bx - 1, sy + 6)], 2, STEEL, 2)
    sxs = bx - (1 if r.attack else 5)
    r.line(53, [(bx - 1, sy - 6), (sxs, sy + 0.5), (bx - 1, sy + 6)], 1, ROBE, 3, seam=0.0)
    if not r.attack:
        r.line(56, [(sxs, sy), (s1[0] + 2, sy - 0.5)], 1, STEEL, 3, seam=0.0)
    arm(r, 12, j["sh_f"], (sx + 7, sy + 2), coat, base=1)
    arm(r, 50, j["sh_n"], (sx + 1, sy + 4), coat)


def kapellan(r, v):
    """A chaplain: a long cream robe over mail, a crimson stole, a hood; a mace in one hand, a book held up in the
    other (in the attack the mace comes down)."""
    robe = tint(ROBE, v)
    j = stance(r)
    legs2(r, j, robe, LEATHER, bare=True)
    cx, cy = j["chest"]
    hx, hy = j["hip"]
    # the robe falls to his ankles: a wide skirt over the legs
    r.shape(28, [(cx - 5, cy - 2), (cx + 5, cy - 2), (hx + 8 + (2 if r.walk == 0 else 0), B.GY - 1), (hx - 8, B.GY - 1)], robe, 2)
    torso(r, j, robe, z=30)
    r.line(34, [(cx + 1, cy - 4), (cx + 2, B.GY - 8)], 2, tint(CRIMSON, v), 2)
    sun(r, cx + 1.5, cy + 1, 0.8)
    face(r, j)
    helm(r, j, robe, kind="hood")
    sx, sy = j["sh_n"]
    if r.attack:
        hand = (sx + 7, sy - 6)
        head = (hand[0] + 4, hand[1] + 4)
    else:
        hand = (sx + 5, sy + 7)
        head = (hand[0] + 2, hand[1] - 6)
    r.line(52, [hand, head], 2, WOOD, 2)
    r.blob(53, head[0], head[1], 2.2, 2.2, 0.0, STEEL)
    arm(r, 50, j["sh_n"], hand, robe)
    # the book held up in the far hand
    fx, fy = j["sh_f"]
    bk = (fx + 4, fy - 1)
    arm(r, 12, j["sh_f"], bk, robe, base=1)
    r.shape(14, [(bk[0] - 1, bk[1] - 3), (bk[0] + 4, bk[1] - 4), (bk[0] + 4, bk[1] + 1), (bk[0] - 1, bk[1] + 2)], tint(CRIMSON, v), 2)
    r.line(15, [(bk[0] + 1.5, bk[1] - 3.5), (bk[0] + 1.5, bk[1] + 1.5)], 1, GOLD, 3, seam=0.0)


def magistr(r, v):
    """The Master of the Order (size 4): gilded plate, a crimson cloak, a horned great helm with a crest, a great sword
    held up — swept down in the attack — and the sun on his breast."""
    s = 1.3
    steel = STEEL
    j = stance(r, s)
    cx, cy = j["chest"]
    hx, hy = j["hip"]
    # the cloak behind him, down to his heels
    r.shape(4, [(j["sh_f"][0] - 1, j["sh_f"][1] - 1), (j["sh_f"][0] + 3, j["sh_f"][1] - 2), (hx - 4, B.GY - 2),
                (hx - 13 - (2 if r.walk is not None else 0), B.GY - 1)], CRIMSON, 2)
    legs2(r, j, steel, DSTEEL, w=4, s=s)
    torso(r, j, steel, s=s, wide=1.15)
    r.shape(33, [(hx - 6, hy - 5), (hx + 7, hy - 5), (hx + 8, hy + 4), (hx - 6, hy + 4)], CRIMSON, 2)
    r.line(34, [(hx - 6, hy - 5), (hx + 7, hy - 5)], 1, GOLD, 3, seam=0.0)
    sun(r, cx + 1, cy + 0.5, 1.2)
    face(r, j, s)
    helm(r, j, steel, s, kind="great", plume=GOLD)
    hx2, hy2 = j["head"]
    r.line(45, [(hx2 - 2, hy2 - 4.5), (hx2 - 4, hy2 - 9), (hx2 - 2, hy2 - 11)], 2, BONE, 3)
    r.line(45, [(hx2 + 2, hy2 - 4.5), (hx2 + 3, hy2 - 9), (hx2 + 5.5, hy2 - 10)], 2, BONE, 3)
    sx, sy = j["sh_n"]
    if r.attack:
        hand, tip = (sx + 9, sy + 2), (sx + 26, sy + 14)
    else:
        hand, tip = (sx + 5, sy + 5), (sx + 8, sy - 20)
    r.line(54, [hand, tip], 3, STEEL, 3)
    gx_, gy_ = hand
    r.line(55, [(gx_ - 2.5, gy_ - 1.5 if not r.attack else gy_ + 1.5), (gx_ + 2.5, gy_ + 1.5 if not r.attack else gy_ - 1.5)], 2, GOLD, 2)
    arm(r, 50, j["sh_n"], hand, steel, w=4)
    arm(r, 12, j["sh_f"], (sx + 2, sy + 8), steel, w=4, base=1)


# ---- the Graveyard ------------------------------------------------------------------------------------------------

def bones_limb(r, z, pts, w=2, rmp=BONE, base=2):
    r.line(z, pts, w, rmp, base)
    for (x, y) in pts[1:-1]:
        r.blob(z + 0.05, x, y, 1.3, 1.3, 0.0, rmp, seam=0.0)


def skull(r, j, s=1.0, rmp=BONE, glow=GLOW):
    hx, hy = j["head"]
    r.blob(40, hx, hy - 0.5 * s, 3.4 * s, 3.4 * s, 0.0, rmp, lift=1)
    r.blob(41, hx + 1.2 * s, hy + 2.4 * s, 2.0 * s, 1.4 * s, 0.0, rmp)
    ex, ey = int(hx + 1.0 * s), int(hy - 0.6 * s)
    r.dots(44, [(ex, ey, glow[3]), (ex + 1, ey, glow[4]), (ex, ey + 1, glow[1]), (ex - 2, ey, glow[2])])
    r.dots(44, [(hx + 1.8 * s, hy + 2.6 * s, rmp[0]), (hx + 0.4 * s, hy + 2.6 * s, rmp[0])])


def skelet(r, v):
    """A skeleton: yellowed bones, a rib cage you see through, a rusted notched blade and a rag of a shield."""
    bone = tint(BONE, v)
    j = stance(r)
    for near, (k, f) in ((False, (j["kf"], j["ff"])), (True, (j["kn"], j["fn"]))):
        z = 22 if near else 8
        hip = (j["hip"][0] + (1 if near else -1.5), j["hip"][1])
        bones_limb(r, z, [hip, k, (f[0] + 1, f[1] - 1)], 2, bone, 2 if near else 1)
    hx, hy = j["hip"]
    cx, cy = j["chest"]
    r.blob(28, hx, hy, 3.2, 1.8, 0.0, bone)
    r.line(29, [(hx, hy), j["neck"]], 2, bone, 2)
    # the ribs: three curved bars, dark between
    for k in range(3):
        y = cy - 3 + k * 2.6
        r.line(31, [(cx - 3.5, y + 1), (cx - 1, y - 0.5), (cx + 2.5, y), (cx + 3.5, y + 1.5)], 1, bone, 3 - (k == 2))
    skull(r, j, rmp=bone)
    sx, sy = j["sh_n"]
    if r.attack:
        hand, tip = (sx + 7, sy + 1), (sx + 17, sy + 4)
    else:
        hand, tip = (sx + 4, sy + 7), (sx + 9, sy - 4)
    r.line(52, [hand, tip], 2, GRAVEIRON, 3)
    r.dots(53, [((hand[0] + tip[0]) / 2, (hand[1] + tip[1]) / 2, RUST[2]), (tip[0] - 1, tip[1] + 1, RUST[1])])
    bones_limb(r, 50, [j["sh_n"], ((j["sh_n"][0] + hand[0]) / 2 + 0.5, (j["sh_n"][1] + hand[1]) / 2 + 1.5), hand], 2, bone)
    bones_limb(r, 12, [j["sh_f"], (sx - 1, sy + 5), (sx + 2, sy + 8)], 2, bone, 1)
    if v % 2 == 0:
        # a round shield, half rotten, on the far arm
        r.blob(13, sx + 1, sy + 7, 3.4, 4.2, 0.0, WOOD)
        r.dots(14, [(sx + 1, sy + 7, RUST[3]), (sx + 2, sy + 6, RUST[2])])


def upyr(r, v):
    """A ghoul: grey-green and hunched, long arms with black claws, rags round the hips, a jaw that hangs open."""
    flesh = tint(GHOUL, v)
    j = stance(r, 1.0, hunch=2.0, lean=2.0)
    legs2(r, j, flesh, None, w=3, bare=True)
    cx, cy = j["chest"]
    hx, hy = j["hip"]
    torso(r, j, flesh)
    # the spine knuckles along the bent back
    for k in range(4):
        r.dots(36, [(cx - 4 + k * 1.5, cy - 4 - k * 0.8, flesh[3])])
    r.shape(33, [(hx - 5, hy - 2), (hx + 5, hy - 2), (hx + 4, hy + 5), (hx + 1, hy + 2), (hx - 2, hy + 5), (hx - 5, hy + 1)], SHROUD, 1)
    hx2, hy2 = j["head"]
    r.blob(40, hx2, hy2, 3.4, 3.2, 0.0, flesh)
    r.shape(41, [(hx2 + 0.5, hy2 + 1.5), (hx2 + 4.5, hy2 + 1), (hx2 + 3, hy2 + 4.5 + (1 if r.attack else 0))], flesh, 1)
    r.dots(44, [(hx2 + 1.5, hy2 - 1, GLOW[4]), (hx2 + 2.5, hy2 - 1, GLOW[3])])
    sx, sy = j["sh_n"]
    reach = (sx + 11, sy + 2) if r.attack else (sx + 5, sy + 10)
    arm(r, 50, j["sh_n"], reach, flesh, w=2)
    arm(r, 12, j["sh_f"], (sx + (8 if r.attack else 2), sy + 11), flesh, w=2, base=1)
    for (x, y), z in ((reach, 51), ((sx + (8 if r.attack else 2), sy + 11), 13)):
        r.line(z, [(x, y), (x + 3, y + 1)], 1, ramp("#000000", "#050505", "#101010", "#1c1c1c", "#303030"), 2, seam=0.0)
        r.line(z, [(x, y), (x + 2.5, y + 2.5)], 1, ramp("#000000", "#050505", "#101010", "#1c1c1c", "#303030"), 2, seam=0.0)


def plakalshchitsa(r, v):
    """A mourner: a tall grey shroud that hangs over no legs, its hem in tatters, a pale face, hands clasped; it floats
    a little, and when it wails its mouth is a black hole and teal light spills from it."""
    sh = tint(SHROUD, v)
    gx, gy = B.GX, B.GY
    bob = -1 if r.walk == 1 else 0
    top = gy - 30 + bob
    # the shroud: a long drop shape, its hem ragged
    hem = [(gx - 8, gy - 3 + bob), (gx - 5, gy - 6 + bob), (gx - 3, gy - 2 + bob), (gx, gy - 5 + bob), (gx + 3, gy - 1 + bob),
           (gx + 6, gy - 5 + bob), (gx + 8, gy - 2 + bob)]
    r.shape(20, [(gx - 4, top + 6), (gx + 4, top + 5)] + hem[::-1], sh, 2)
    r.blob(22, gx, top + 11, 5.5, 8.0, 0.0, sh)
    head = (gx + 1.5, top + 3)
    r.blob(40, head[0], head[1], 4.0, 4.8, 0.0, sh, lift=1)
    r.blob(41, head[0] + 1.6, head[1] + 0.6, 2.2, 3.0, 0.0, ramp("#5a5a66", "#8e8e9c", "#c4c4d0", "#e8e8f0", "#ffffff"))
    r.dots(44, [(head[0] + 1.5, head[1] - 0.2, GLOW[3]), (head[0] + 2.8, head[1] - 0.2, GLOW[3])])
    if r.attack:
        r.blob(45, head[0] + 2.2, head[1] + 2.4, 1.0, 1.4, 0.0, ramp("#000000", "#000000", "#04040a", "#08080e", "#101018"), seam=0.0)
        for k in range(3):
            r.dots(70, [(head[0] + 6 + k * 2.5, head[1] + 2 + (k % 2), GLOW[4 - k])])
    r.line(50, [(gx + 2, top + 10), (gx + 5, top + 14), (gx + 2, top + 16)], 2, sh, 3)


def kurgannik(r, v):
    """A barrow-wight (size 4): a dead lord in rusted mail and a black iron helm with a crown of spikes, a great
    notched sword, teal fire in the eye-slit, grave rags hanging off him."""
    s = 1.25
    iron = tint(GRAVEIRON, v)
    j = stance(r, s)
    legs2(r, j, iron, iron, w=4, s=s)
    torso(r, j, iron, s=s, wide=1.2)
    hx, hy = j["hip"]
    cx, cy = j["chest"]
    r.shape(33, [(hx - 6, hy - 2), (hx + 7, hy - 2), (hx + 6, hy + 7), (hx + 3, hy + 4), (hx, hy + 8), (hx - 3, hy + 4), (hx - 6, hy + 6)], SHROUD, 1)
    for k in range(4):
        r.dots(36, [(cx - 3 + k * 2, cy - 2 + (k % 2) * 3, RUST[2 + k % 2])])
    face(r, j, s, rmp=ramp("#0a0a0c", "#141418", "#1e1e24", "#2a2a32", "#3a3a44"))
    helm(r, j, iron, s, kind="great")
    hx2, hy2 = j["head"]
    for k in range(4):
        r.line(45, [(hx2 - 3.5 + k * 2.2, hy2 - 5.5), (hx2 - 3.8 + k * 2.4, hy2 - 8.5 - (k % 2))], 1, RUST, 3, seam=0.0)
    r.dots(47, [(hx2 + 2, hy2 - 0.5, GLOW[4]), (hx2 + 3, hy2 - 0.5, GLOW[3]), (hx2 + 4, hy2 - 0.5, GLOW[2])])
    sx, sy = j["sh_n"]
    if r.attack:
        hand, tip = (sx + 9, sy + 1), (sx + 26, sy + 10)
    else:
        hand, tip = (sx + 4, sy + 6), (sx + 15, sy - 14)
    r.line(54, [hand, tip], 3, GRAVEIRON, 3)
    r.dots(54.5, [(hand[0] + (tip[0] - hand[0]) * f, hand[1] + (tip[1] - hand[1]) * f, RUST[2]) for f in (0.35, 0.6, 0.8)])
    r.line(55, [(hand[0] - 2.5, hand[1] + 1.5), (hand[0] + 2.5, hand[1] - 1.5)], 2, iron, 3)
    arm(r, 50, j["sh_n"], hand, iron, w=4)
    arm(r, 12, j["sh_f"], (hand[0] - 2, hand[1] + 2), iron, w=4, base=1)


def nekromant(r, v):
    """The Necromancer: a gaunt figure in a black robe stitched with teal, a high collar, a staff crowned with a skull
    that burns teal; when he raises the dead the staff goes up and the fire flares."""
    s = 1.15
    robe = ramp("#0c0a10", "#1a1622", "#2c2638", "#463e56", "#6e6486")
    j = stance(r, s)
    cx, cy = j["chest"]
    hx, hy = j["hip"]
    r.shape(28, [(cx - 5, cy - 2), (cx + 5, cy - 2), (hx + 9 + (2 if r.walk == 0 else 0), B.GY - 1), (hx + 3, B.GY - 3),
                 (hx - 1, B.GY), (hx - 5, B.GY - 3), (hx - 9, B.GY - 1)], robe, 2)
    torso(r, j, robe, s=s, z=30)
    for k in range(4):
        r.dots(35, [(cx - 1 + k * 0.6, cy - 2 + k * 3.5, GLOW[2])])
    # a high collar behind the head
    hx2, hy2 = j["head"]
    r.shape(38, [(hx2 - 6, hy2 - 3), (hx2 - 2, hy2 + 4), (hx2 - 5, hy2 + 6)], robe, 3)
    r.blob(40, hx2, hy2, 3.3 * s, 4.2 * s, 0.0, ramp("#26262a", "#4e4e54", "#8a8a8e", "#c0c0c0", "#ecece6"))
    r.dots(44, [(hx2 + 1.5, hy2 - 0.5, GLOW[4]), (hx2 + 2.5, hy2 - 0.5, GLOW[3])])
    r.blob(39, hx2 - 0.6, hy2 - 1.6, 3.8 * s, 3.4 * s, 0.0, robe)
    sx, sy = j["sh_n"]
    up = r.attack
    hand = (sx + 6, sy - (6 if up else -3))
    top = (hand[0] + 1, hand[1] - (13 if up else 15))
    r.line(52, [(hand[0] - 0.5, B.GY - (8 if up else 1)), top], 2, WOOD, 2)
    r.blob(56, top[0], top[1] - 1.5, 2.6, 2.6, 0.0, BONE)
    r.dots(57, [(top[0] + 0.5, top[1] - 1.5, GLOW[4]), (top[0] + 1.5, top[1] - 1.5, GLOW[3])])
    if up:
        for k, (dx, dy) in enumerate(((-2, -6), (2, -7), (0, -9), (-3, -9))):
            r.dots(70, [(top[0] + dx, top[1] + dy, GLOW[4 - k % 3])])
    arm(r, 50, j["sh_n"], hand, robe, w=3)
    arm(r, 12, j["sh_f"], (sx - 1, sy + 7), robe, w=3, base=1)


# ---- the Thicket: beasts on four legs -----------------------------------------------------------------------------

def beast(r, rmp, L=1.0, Hh=1.0, legw=3, head_r=(4.0, 3.4), snout=(3.5, 1.8), tail=None, belly=None, lift=0):
    """A beast on four legs, facing right: the body a long ellipse, the head forward on a short neck, four legs
    (the far pair a tone darker, behind), a tail. Walk: the legs in diagonal pairs; attack: it lunges, head low.
    Sets r.head, r.body, r.mouth for the beast's own parts."""
    gx, gy = B.GX, B.GY
    a, w, bob = r.attack, r.walk, r.bob
    lx = 3 if a else 0
    bx, by = gx + lx * L, gy - 13 * Hh + bob + (1 if a else 0)
    brx, bry = 10.5 * L, 5.6 * Hh
    r.body = (bx, by, brx, bry)
    sw = 0 if w is None else (2.5 if w == 0 else -2.5)
    legs = [  # (hip x, shoulder?) near-front, near-hind, far-front, far-hind
        (bx + brx * 0.62, True, sw), (bx - brx * 0.62, True, -sw),
        (bx + brx * 0.48, False, -sw), (bx - brx * 0.72, False, sw),
    ]
    if a:
        legs = [(bx + brx * 0.62, True, 3), (bx - brx * 0.62, True, -3), (bx + brx * 0.48, False, 2), (bx - brx * 0.72, False, -4)]
    for hxp, near, d in legs:
        z = 24 if near else 6
        base = 2 if near else 1
        hip = (hxp, by + bry * 0.4)
        knee = (hxp + d * 0.5 + (1 if hxp > bx else -1), by + bry + 2.5 * Hh)
        foot = (hxp + d, gy - (0 if near else 1))
        r.line(z, [hip, knee], legw, rmp, base)
        r.line(z + 0.1, [knee, foot], max(legw - 1, 2), rmp, base, seam=0.0)
    r.blob(30, bx, by, brx, bry, 0.05 if not a else 0.12, rmp, lift=lift)
    if belly is not None:
        r.blob(31, bx + 1, by + bry * 0.45, brx * 0.7, bry * 0.45, 0.0, belly, seam=0.0)
    hx, hy = bx + brx + head_r[0] * 0.7 + (1 if a else 0), by - bry * 0.55 + (3 if a else 0)
    r.blob(36, (bx + brx * 0.7 + hx) / 2, (by + hy) / 2, 4.0 * L, 4.2 * Hh, -0.5, rmp)
    r.blob(40, hx, hy, head_r[0], head_r[1], 0.1, rmp, lift=lift)
    sx, sy = hx + head_r[0] + snout[0] * 0.6, hy + 1.2
    r.blob(42, sx, sy, snout[0], snout[1], 0.15 if not a else 0.35, rmp)
    r.head = (hx, hy, head_r[0], head_r[1])
    r.mouth = (sx + snout[0] * 0.8, sy + snout[1] * 0.3)
    if tail:
        tx, ty = bx - brx + 0.5, by - bry * 0.3
        r.line(26, [(tx, ty), (tx - tail[0], ty + tail[1] + (1 if w == 0 else 0))], tail[2], rmp, 2)


def volk(r, v):
    """A wolf: lean and grey, a pale belly, a dark saddle on the back, ears up, a brush of a tail; it snaps low."""
    fur = tint(WOLF, v)
    beast(r, fur, 0.85, 0.9, legw=2, head_r=(3.4, 3.0), snout=(3.4, 1.6), tail=(6, 3, 2), belly=ramp("#3a3a40", "#5e5e66", "#86868e", "#a8a8ae", "#c8c8cc"))
    hx, hy, hrx, hry = r.head
    bx, by, brx, bry = r.body
    r.blob(33, bx - 1, by - bry * 0.6, brx * 0.7, 2.0, 0.0, ramp("#0a0a0e", "#16161c", "#24242c", "#34343e", "#4a4a56"), seam=0.0)
    r.shape(44, [(hx - 2, hy - 2), (hx - 0.5, hy - 6.5), (hx + 1, hy - 2)], fur, 3)
    r.dots(46, [(hx + 1.5, hy - 0.5, AMBER[3]), (hx + 2.5, hy - 0.5, AMBER[4])])
    if r.attack:
        mx, my = r.mouth
        r.dots(47, [(mx - 1, my + 1, TUSK[4]), (mx - 3, my + 1, TUSK[3])])


def vepr(r, v):
    """A boar: a heavy dark wedge of a body, a mane of bristles along the spine, a long snout and curved tusks."""
    hide = tint(BOAR, v)
    beast(r, hide, 0.95, 1.0, legw=3, head_r=(4.6, 4.0), snout=(3.6, 2.4), tail=(3, 2, 1), lift=0)
    hx, hy, hrx, hry = r.head
    bx, by, brx, bry = r.body
    for k in range(7):
        x = bx - brx * 0.6 + k * 2.8
        r.line(45, [(x, by - bry + 1.5), (x - 1, by - bry - 2 - (k % 2))], 1, ramp("#050302", "#0c0806", "#1a120c", "#2c2016", "#463424"), 2, seam=0.0)
    mx, my = r.mouth
    r.line(48, [(mx - 3, my), (mx - 1, my - 3), (mx + 0.5, my - 4)], 1, TUSK, 3, seam=0.0)
    r.dots(46, [(hx + 1, hy - 1, EYE_RED[3])])
    r.shape(44, [(hx - 2.5, hy - 2.5), (hx - 3, hy - 6), (hx - 0.5, hy - 3)], hide, 2)


def medved(r, v):
    """A bear (size 5): a mountain of brown fur, a hump over the shoulders, a heavy head; in the attack it rears on its
    hind legs and the paw comes down with its claws out."""
    fur = tint(BEAR, v)
    if r.attack:
        # reared: the body upright over the hind legs, the forepaws up
        gx, gy = B.GX, B.GY
        bx, by = gx + 1, gy - 20
        for near, dx in ((False, -4), (True, 2)):
            z = 24 if near else 6
            r.line(z, [(bx + dx, by + 10), (bx + dx + 1, gy - 5)], 5, fur, 2 if near else 1)
            r.line(z + 0.1, [(bx + dx + 1, gy - 5), (bx + dx + 4, gy)], 4, fur, 2 if near else 1, seam=0.0)
        r.blob(30, bx, by, 8.5, 13.0, 0.25, fur)
        r.blob(31, bx + 2, by + 3, 5.0, 8.0, 0.25, tint(ramp("#2a160a", "#4a2a14", "#6e4424", "#966236", "#c08c58"), v), seam=0.0)
        hx, hy = bx + 7, by - 13
        r.blob(40, hx, hy, 5.0, 4.6, 0.2, fur)
        r.blob(42, hx + 4.5, hy + 1.8, 3.0, 2.2, 0.3, fur)
        r.blob(43, hx - 2.5, hy - 4.5, 1.6, 1.6, 0.0, fur)
        r.dots(46, [(hx + 2, hy - 1, EYE_RED[3])])
        for near, (px, py) in ((False, (bx + 6, by - 8)), (True, (bx + 10, by - 4))):
            z = 50 if near else 8
            r.line(z, [(bx + 3, by - 6), (px + 4, py - 6)], 5 if near else 4, fur, 2 if near else 1)
            for k in range(3):
                r.line(z + 0.1, [(px + 5 + k, py - 8 + k), (px + 7 + k, py - 6 + k)], 1, TUSK, 3, seam=0.0)
        return
    beast(r, fur, 1.35, 1.45, legw=5, head_r=(5.4, 5.0), snout=(3.2, 2.6), tail=None)
    hx, hy, hrx, hry = r.head
    bx, by, brx, bry = r.body
    r.blob(34, bx + brx * 0.45, by - bry * 0.55, 5.5, 4.0, 0.0, fur, lift=1)
    r.blob(43, hx - 2.5, hy - 4.5, 1.7, 1.7, 0.0, fur)
    r.dots(46, [(hx + 2, hy - 1, EYE_RED[3])])
    mx, my = r.mouth
    r.dots(47, [(mx + 0.5, my - 0.5, ramp("#000000", "#000000", "#000000", "#101010", "#202020")[4])])


def voronyo(r, v):
    """Crows: a black bird with a grey-blue sheen and a hooked beak; it flies — the wings up, then down — and in the
    attack it dives beak first."""
    ink = tint(CROW, v)
    gx, gy = B.GX, B.GY
    flap = 0 if r.walk in (None, 0) else 1
    by = gy - 9 + (2 if r.attack else 0) + (1 if flap else 0)
    bx = gx + (2 if r.attack else 0)
    ang = 0.45 if r.attack else 0.0
    r.blob(30, bx, by, 4.6, 2.6, ang, ink)
    r.blob(40, bx + 4, by - 1.5 + (2 if r.attack else 0), 2.2, 2.0, 0.0, ink, lift=1)
    hx, hy = bx + 4, by - 1.5 + (2 if r.attack else 0)
    r.shape(42, [(hx + 1.5, hy - 1), (hx + 5, hy + 0.5 + (1 if r.attack else 0)), (hx + 1.5, hy + 1)], ramp("#0c0c0c", "#202020", "#3a3836", "#5c5854", "#8a8680"), 2)
    r.dots(46, [(hx + 0.5, hy - 0.5, AMBER[3])])
    r.shape(26, [(bx - 4, by - 0.5), (bx - 9, by - 1.5), (bx - 8, by + 1.5)], ink, 1)
    # the wings: up on one beat, down on the other
    if flap == 0 and not r.attack:
        r.shape(50, [(bx - 1, by - 1), (bx + 2, by - 1.5), (bx - 3, by - 9), (bx - 6, by - 8)], ink, 3)
        r.shape(8, [(bx + 0, by - 1), (bx + 3, by - 2), (bx + 1, by - 8), (bx - 2, by - 8)], ink, 1)
    else:
        r.shape(50, [(bx - 1, by - 1), (bx + 2, by - 0.5), (bx - 4, by + 6), (bx - 7, by + 4)], ink, 3)
        r.shape(8, [(bx, by - 1), (bx + 3, by - 1), (bx - 1, by + 4), (bx - 3, by + 3)], ink, 1)


def khozyain(r, v):
    """The Master of the Thicket (size 6): an old thing of the deep woods — a stooped body of bark over a stag's frame,
    moss hanging off its shoulders, a skull-like head of bleached wood under great branching antlers, amber eyes; it
    walks on four, and in the attack it rises and swings a root-clawed arm."""
    bark = BARK
    gx, gy = B.GX, B.GY
    a, w, bob = r.attack, r.walk, r.bob
    rise = 8 if a else 0
    bx, by = gx - 2, gy - 26 + bob - rise * 0.5
    sw = 0 if w is None else (3 if w == 0 else -3)
    for hxp, near, d in ((bx + 10, True, sw), (bx - 10, True, -sw), (bx + 7, False, -sw), (bx - 13, False, sw)):
        z = 24 if near else 6
        base = 2 if near else 1
        hip = (hxp, by + 6)
        knee = (hxp + d * 0.5 + 1, by + 16)
        foot = (hxp + d + (4 if a and hxp > bx else 0), gy - (0 if near else 1))
        if a and hxp > bx:
            continue
        r.line(z, [hip, knee], 6, bark, base)
        r.line(z + 0.1, [knee, foot], 5, bark, base, seam=0.0)
        r.line(z + 0.2, [foot, (foot[0] + 3, foot[1])], 2, bark, base, seam=0.0)
    r.blob(30, bx, by, 17.0, 11.0, -0.15 if a else -0.05, bark)
    # moss hanging off the back and shoulders
    for k in range(6):
        x = bx - 12 + k * 4.5
        r.line(33, [(x, by - 9 + abs(k - 3)), (x - 0.5, by - 2 + (k % 3) * 2)], 2, MOSS, 2, seam=0.0)
    r.blob(32, bx + 2, by - 8, 13.0, 4.0, 0.0, MOSS, seam=0.0)
    # the head: bleached wood, long, the eyes amber
    hx, hy = bx + 21, by - 9 - rise
    r.blob(36, bx + 14, by - 6 - rise * 0.6, 6.0, 5.5, -0.6, bark)
    r.blob(40, hx, hy, 5.6, 4.4, 0.2, BONE, lift=1)
    r.blob(42, hx + 5, hy + 2.5, 3.6, 2.2, 0.35, BONE)
    r.dots(46, [(hx + 1, hy - 1, AMBER[3]), (hx + 2, hy - 1, AMBER[4]), (hx + 1, hy, AMBER[2])])
    # the antlers: branching up and back
    for side, dx in ((1, 0), (0, -3)):
        z = 44 if side else 12
        base = 3 if side else 2
        p0 = (hx - 1 + dx, hy - 4)
        p1 = (hx - 4 + dx, hy - 12)
        p2 = (hx - 10 + dx, hy - 18)
        r.line(z, [p0, p1, p2], 2, BONE, base, seam=0.0)
        r.line(z, [p1, (p1[0] + 4, p1[1] - 5)], 1, BONE, base, seam=0.0)
        r.line(z, [((p1[0] + p2[0]) / 2, (p1[1] + p2[1]) / 2), ((p1[0] + p2[0]) / 2 - 1, (p1[1] + p2[1]) / 2 - 6)], 1, BONE, base, seam=0.0)
        r.line(z, [p2, (p2[0] - 4, p2[1] + 1)], 1, BONE, base, seam=0.0)
    if a:
        # the risen arm: a root-clawed limb swept forward
        sh = (bx + 11, by - 2)
        el = (bx + 20, by + 2)
        hand = (bx + 28, by + 10)
        r.line(50, [sh, el], 6, bark, 2)
        r.line(50.1, [el, hand], 5, bark, 2, seam=0.0)
        for k in range(3):
            r.line(51, [hand, (hand[0] + 4 + k, hand[1] + 2 + k * 2)], 1, bark, 3, seam=0.0)


DRAW = {
    "shchitonosets": ("Щитоносец", shchitonosets, "order", (56, 60, 24, 55)),
    "pikiner": ("Пикинёр", pikiner, "order", (76, 60, 30, 55)),
    "arbaletchik": ("Арбалетчик", arbaletchik, "order", (56, 60, 24, 55)),
    "kapellan": ("Капеллан", kapellan, "order", (56, 60, 24, 55)),
    "magistr": ("Магистр", magistr, "order", (84, 76, 34, 71)),
    "skelet": ("Скелет", skelet, "graveyard", (56, 60, 24, 55)),
    "upyr": ("Упырь", upyr, "graveyard", (56, 60, 22, 55)),
    "plakalshchitsa": ("Плакальщица", plakalshchitsa, "graveyard", (48, 52, 22, 47)),
    "kurgannik": ("Курганник", kurgannik, "graveyard", (80, 72, 32, 67)),
    "nekromant": ("Некромант", nekromant, "graveyard", (64, 70, 26, 65)),
    "volk": ("Волк", volk, "thicket", (56, 40, 26, 35)),
    "vepr": ("Вепрь", vepr, "thicket", (60, 44, 28, 39)),
    "medved": ("Медведь", medved, "thicket", (80, 64, 36, 59)),
    "voronyo": ("Вороньё", voronyo, "thicket", (36, 30, 17, 25)),
    "khozyain": ("Хозяин чащи", khozyain, "thicket", (110, 96, 50, 91)),
}

# the men and the dead fall on their backs (turned a quarter round); the beasts on their side (turned over)
FALLS_BACK = {"shchitonosets", "pikiner", "arbaletchik", "kapellan", "magistr", "skelet", "upyr", "kurgannik", "nekromant"}


def body(key, pose="idle", v=0):
    """A body of the world in a pose, on its canvas: (Pic, (w, h, gx, gy))."""
    name, fn, faction, cv = DRAW[key]
    with B.canvas(*cv):
        if pose == "dead":
            return fallen(key, v), cv
        r = Rig(pose, v, STEEL)
        fn(r, v)
        p = r.draw()
        B.outline(p)
        B.rim(p, RIM[faction])
        return p, cv


def fallen(key, v):
    """The body fallen: a man on his back (the standing figure turned a quarter round, head away from the enemy), a
    mourner a heap of rags, a beast on its side (turned over); its colour gone grey and dark, its eyes out."""
    name, fn, faction, cv = DRAW[key]
    r = Rig("idle", v, STEEL)
    fn(r, v)
    p = r.draw()
    W, H, gx, gy = cv
    q = B.Pic()
    if key in FALLS_BACK:
        rgb = np.rot90(p.rgb, 1)
        a = np.rot90(p.a, 1)
    elif key == "plakalshchitsa":
        # the shroud collapses: squashed down to a third of its height
        ys = np.arange(H)
        src = np.clip(gy - (gy - ys) * 3, 0, H - 1).astype(int)
        rgb, a = p.rgb[src], p.a[src] & (ys[:, None] >= gy - 12)
    else:
        rgb, a = p.rgb[::-1], p.a[::-1]
    ys, xs = np.nonzero(a)
    if len(ys) == 0:
        return q
    y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    bw, bh = x1 - x0, y1 - y0
    ox = max(0, min(W - bw, gx - bw // 2))
    oy = max(0, min(H - bh, gy + 1 - bh))
    cw, chh = min(bw, W - ox), min(bh, H - oy)
    q.rgb[oy:oy + chh, ox:ox + cw] = rgb[y0:y0 + chh, x0:x0 + cw]
    q.a[oy:oy + chh, ox:ox + cw] = a[y0:y0 + chh, x0:x0 + cw]
    grey = q.rgb.mean(axis=2, keepdims=True)
    q.rgb = (q.rgb * 0.55 + grey * 0.45) * 0.62
    B.outline(q)
    return q


def to_img(p, cv):
    from PIL import Image
    W, H = cv[0], cv[1]
    out = np.zeros((H, W, 4), np.uint8)
    out[..., :3] = np.clip(p.rgb, 0, 255).astype(np.uint8)
    out[..., 3] = p.a * 255
    return Image.fromarray(out, "RGBA")


def crop(p, cv):
    ys, xs = np.nonzero(p.a)
    y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    rgba = np.zeros((y1 - y0, x1 - x0, 4), np.uint8)
    rgba[..., :3] = np.clip(p.rgb[y0:y1, x0:x1], 0, 255).astype(np.uint8)
    rgba[..., 3] = p.a[y0:y1, x0:x1] * 255
    return rgba, int(cv[2] - x0), int(cv[3] - y0)


def sheet(path, keys=None, K=3):
    from PIL import Image, ImageDraw, ImageFont
    here = os.path.dirname(__file__)
    font = ImageFont.truetype(os.path.join(here, "fonts", "PTSerif-Regular.ttf"), 16)
    ground = Image.open(os.path.join(here, "..", "..", "game", "assets", "ground.png")).convert("RGBA")
    keys = keys or list(DRAW)
    rows = []
    for key in keys:
        cv = DRAW[key][3]
        cells = [to_img(body(key, pose, 0)[0], cv) for pose in POSES] + [to_img(body(key, "idle", v)[0], cv) for v in (1, 2, 3)]
        rows.append((key, cv, cells))
    cw = max(cv[0] for _, cv, _ in rows) * K + 8
    out_rows = []
    for key, cv, cells in rows:
        h = cv[1] * K + 30
        im = Image.new("RGBA", (cw * (len(cells) + 1) + 8, h), (30, 26, 36, 255))
        d = ImageDraw.Draw(im)
        for ci, c in enumerate(cells):
            big = c.resize((cv[0] * K, cv[1] * K), Image.NEAREST)
            bg = Image.new("RGBA", big.size, (42, 36, 50, 255))
            bg.alpha_composite(big)
            im.alpha_composite(bg, (8 + ci * cw, 4))
        # a pack of them on the field's ground, ×2
        pw, ph = cv[0] * 2, cv[1] + 10
        patch = ground.crop((300, 200, 300 + pw, 200 + ph)).copy()
        for v, (dx, dy) in enumerate(((-cv[0] // 3, -4), (cv[0] // 3, -6), (0, 2))):
            patch.alpha_composite(to_img(body(key, "idle", v)[0], cv), (pw // 2 - cv[2] + dx, ph - 6 - cv[3] + dy))
        patch = patch.resize((pw * 2 // 2 * K // 2, ph * K // 2), Image.NEAREST)
        im.alpha_composite(patch.crop((0, 0, min(patch.width, cw), min(patch.height, h - 30))), (8 + len(cells) * cw, 4))
        d.text((10, h - 24), f"{DRAW[key][0]} — {', '.join(POSES)}, варианты 1–3; стая на земле поля", fill=(230, 230, 230, 255), font=font)
        out_rows.append(im)
    W_ = max(im.width for im in out_rows)
    total = Image.new("RGBA", (W_, sum(im.height for im in out_rows)), (30, 26, 36, 255))
    y = 0
    for im in out_rows:
        total.alpha_composite(im, (0, y))
        y += im.height
    total.save(path)
    return path


def bake_into(save):
    """Every body of the world, four variants, every pose: `<Name>_<v>_<pose>` (the game draws any body not of the
    Foundry nor the swarm by its name, a variant by its place in the army)."""
    n = 0
    for key, (name, *_rest) in DRAW.items():
        for v in range(4):
            for pose in POSES:
                p, cv = body(key, pose, v)
                save(f"{name}_{v}_{pose}", *crop(p, cv))
                n += 1
    return n


def bake():
    import json
    from PIL import Image
    dst = os.path.join(os.path.dirname(__file__), "..", "..", "game", "assets")
    path = os.path.join(dst, "assets.json")
    manifest = json.load(open(path, encoding="utf-8"))
    sprites = manifest.setdefault("sprites", {})

    def save(nm, rgba, ox, oy):
        Image.fromarray(rgba, "RGBA").save(os.path.join(dst, "sprites", nm + ".png"))
        sprites[nm] = dict(file=f"sprites/{nm}.png", w=int(rgba.shape[1]), h=int(rgba.shape[0]), ox=ox, oy=oy)
    n = bake_into(save)
    json.dump(manifest, open(path, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print(f"world: {n} sprites")


if __name__ == "__main__":
    from paths import out
    if "bake" in sys.argv:
        bake()
    else:
        keys = [k for k in sys.argv[1:] if k in DRAW] or None
        print(sheet(out("world_enemies.png"), keys))
