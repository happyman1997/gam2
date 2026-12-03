"""The world's enemies as 3D models turned into pixel art (CONCEPT.md, «Враги»; ART.md, «Враги мира»): the Order — men in
a line (steel, a crimson tabard, a gold sun), the Graveyard — the dead (old bone, grave rags, a cold teal glow, rust),
the Thicket — beasts (fur and bristle, bark and moss, amber eyes).

Every body is a model of plain solids (r3d.Model: ellipsoids, cylinders, boxes) with long slender limbs: each arm, leg
and tail is one smooth curve tapering from root to tip (`flow`), no balls at the joints, pointed feet. Blender lights it
hard — one strong key light from the upper left, a hot rim from behind, almost no fill, so the shade is near black —
and each pixel of the sprite takes a tone of its own material's five-tone ramp by how lit it is there, with a dark
outline round the figure (no gradient, no dither: the way of blender_sprite.py, a harder light).

The poses: idle — at ease, the weight on one leg; attack and the two walk frames — one long line from the back foot to
the weapon; dead — the body fallen (a man on his back, a beast on its side), grey and dark, its eyes out. Four variants
of each body come from the same render, recoloured (a shade warmer or cooler, a crest of another colour). Facing
right; the game turns the enemy's side round.

    python3 tools/sprites/world_enemies.py [key ...]   -> out/world_enemies.png: every body in every pose, ×3
    python3 tools/sprites/world_enemies.py bake        -> game/assets/sprites (`<Name>_<v>_<pose>`) and assets.json

Needs Blender (`blender` on the PATH). Renders are kept in out/cache3d by the model's hash, so a bake redoes only
what changed.
"""
import hashlib
import json
import os
import subprocess
import sys
import tempfile
import numpy as np
from PIL import Image
import blender_sprite as BS
import swarm_bugs as B
from golem7 import tbox
from kit import hexc
from r3d import Model, Mat, rot_x, rot_y, rot_z, I3

HERE = os.path.dirname(os.path.abspath(__file__))
CACHE = os.path.join(HERE, "out", "cache3d")
POSES = ("idle", "attack", "walk0", "walk1", "dead")
Z = 1.0          # model units to sprite pixels: a man is about 49 pixels tall — the battlefield's rows are 34 pixels
                 # apart (CH, playback.rs), and a body much taller than that covers half of the one behind it
K = 4            # Blender renders K× larger; each sprite pixel is the most of its K×K block
VERSION = "4"


# ---- materials ----------------------------------------------------------------------------------------------------

ALL_MATS = []


def mat(name, *cols, emissive=None, metal=0.0, rough=None):
    m = Mat([hexc(c) for c in cols], emissive=hexc(emissive) if emissive else None)
    ALL_MATS.append(m)
    m.name, m.metal = name, metal
    m.rough = rough if rough is not None else (0.45 if metal else 0.75)
    return m


STEEL = mat("steel", "#14161e", "#2e3442", "#58627a", "#97a2ba", "#e6ecf6", metal=0.55)
DSTEEL = mat("dsteel", "#0c0e14", "#1c2029", "#323846", "#535b6e", "#8a93a8", metal=0.55)
MAIL = mat("mail", "#101218", "#22262f", "#3c424f", "#5e6676", "#8c95a6", metal=0.4)
CRIMSON = mat("crimson", "#1a0508", "#3e0b12", "#6e1620", "#a82a30", "#e2645a")
PLUME = mat("plume", "#1a0508", "#3e0b12", "#6e1620", "#a82a30", "#e2645a")         # a crest: another colour by variant
HOOD = mat("hood", "#1a0508", "#3e0b12", "#6e1620", "#a82a30", "#e2645a")
GOLD = mat("gold", "#3a2006", "#7a4a0e", "#c08a1c", "#eec450", "#fff2c0", metal=0.6, rough=0.35)
LEATHER = mat("leather", "#160e08", "#322012", "#54381e", "#7c5634", "#a87e54")
WOOD = mat("wood", "#180e08", "#382212", "#5c3a1e", "#865a32", "#b48a56")
LWOOD = mat("lwood", "#2a1a0c", "#5a3a1e", "#8a5e34", "#b88c58", "#e0bc88")
ROBE = mat("robe", "#3a3430", "#6e665a", "#a89e8a", "#dcd2bc", "#fffaec")
SKIN = mat("skin", "#2a1610", "#583222", "#8c583e", "#c4895f", "#f2c89c")
VOID = mat("void", "#020204", "#040408", "#08080e", "#0e0e16", "#16161e")
BONE = mat("bone", "#2a241c", "#5a4e3c", "#928266", "#c8b892", "#f2ead0")
RUST = mat("rust", "#120e0e", "#2a2222", "#4a3a34", "#7a5a44", "#a87a50")
RUSTSTEEL = mat("ruststeel", "#141416", "#2c2a2c", "#4e4846", "#7c726a", "#aa9e90", metal=0.35)
GRAVEIRON = mat("graveiron", "#17171d", "#303039", "#4e4c58", "#7a7480", "#aca4a4", metal=0.45)
GHOUL = mat("ghoul", "#121614", "#26302c", "#44544a", "#728470", "#b0c2a2")
SHROUD = mat("shroud", "#14121c", "#2c2838", "#4c4660", "#827c9c", "#ccc8e0")
PALE = mat("pale", "#3a3a44", "#6a6a78", "#a4a4b2", "#d6d6e0", "#f6f6fa")
NROBE = mat("nrobe", "#0a0810", "#17131e", "#272133", "#3e3650", "#625878")
TEAL = mat("teal", "#06282a", "#0c5654", "#1aa294", "#64e4cc", "#e4fff8", emissive="#40e0c8")
FUR = mat("fur", "#141418", "#2c2c34", "#4e5058", "#787a84", "#a6a8b0")
FUR_D = mat("fur_d", "#0a0a0e", "#16161c", "#24242c", "#38383f", "#55555e")
FUR_L = mat("fur_l", "#3c3c42", "#64646c", "#8e8e96", "#b4b4ba", "#dcdce0")
FUR_F = mat("fur_f", "#0c0c10", "#1a1a20", "#2e2e36", "#46464e", "#64646c")
BOAR = mat("boar", "#120a08", "#2a1812", "#462a1e", "#6c4532", "#9c735a")
BOAR_F = mat("boar_f", "#0a0605", "#1a100c", "#2c1c14", "#463024", "#64483a")
BRISTLE = mat("bristle", "#050302", "#0c0806", "#1a120c", "#2c2016", "#463424")
BEAR = mat("bear", "#120804", "#2c160a", "#4c2a14", "#784824", "#ae7a48")
BEAR_F = mat("bear_f", "#0a0502", "#1c0e06", "#30190c", "#4a2c16", "#6e4a2c")
CROW = mat("crow", "#07070c", "#13131c", "#222236", "#3a3a56", "#76769c")
CROW_F = mat("crow_f", "#040408", "#0a0a12", "#151522", "#232336", "#3c3c58")
BEAK = mat("beak", "#0c0c0c", "#202020", "#3a3836", "#5c5854", "#8a8680")
BARK = mat("bark", "#120c08", "#2a1e14", "#463424", "#6a563c", "#9c8662")
BARK_F = mat("bark_f", "#0a0604", "#1a120c", "#2c2016", "#443626", "#62523c")
MOSS = mat("moss", "#0c1808", "#1c3410", "#34561c", "#58882e", "#a0c258")
NOSE = mat("nose", "#020203", "#060608", "#0c0c10", "#16161c", "#24242c")
AMBER = mat("amber", "#3a1a04", "#7a3c08", "#c87412", "#f6b03a", "#fff0b4", emissive="#ffb040")
EYE_RED = mat("eye_red", "#2a0406", "#5a0a0e", "#a01c1c", "#e04a3a", "#ffb08a", emissive="#ff5a40")
TUSK = mat("tusk", "#4a4236", "#8a8068", "#c8bc9c", "#ece4cc", "#fffcf0")
CLAW = mat("claw", "#050506", "#0c0c0e", "#18181c", "#2a2a30", "#44444c")
MOUTH = mat("mouth", "#100306", "#26070c", "#3e0c12", "#5a1219", "#7a1c22")
OUTLINE = (11, 10, 16)
DETAIL = {"void", "gold", "claw", "tusk", "nose", "mouth", "beak"}


def eye(pose, m):
    """A glowing eye goes out when the body falls."""
    return VOID if pose == "dead" else m


# ---- geometry -----------------------------------------------------------------------------------------------------

def v3(p):
    return np.asarray(p, float)


def unit(d):
    d = v3(d)
    return d / np.linalg.norm(d)


def along(a, b):
    """The rotation taking +x to the direction from a to b."""
    d = unit(v3(b) - v3(a))
    x = np.array((1.0, 0, 0))
    v = np.cross(x, d)
    s, c = np.linalg.norm(v), float(x @ d)
    if s < 1e-6:
        return I3 if c > 0 else rot_z(np.pi)
    vx = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]])
    return np.eye(3) + vx + vx @ vx * ((1 - c) / s ** 2)


def merge(m, sub, R=I3, t=(0, 0, 0), pivot=(0, 0, 0)):
    """The parts of sub put on m, turned by R about the pivot and moved by t."""
    pv = v3(pivot)
    m.ops += sub.transformed(R, pv - R @ pv + v3(t)).ops


def cr(P, n):
    """Catmull-Rom through the points, n samples a span."""
    P = [v3(p) for p in P]
    Q = [P[0] * 2 - P[1]] + P + [P[-1] * 2 - P[-2]]
    out = []
    for i in range(1, len(Q) - 2):
        p0, p1, p2, p3 = Q[i - 1], Q[i], Q[i + 1], Q[i + 2]
        for t in np.linspace(0, 1, n, endpoint=False):
            out.append(0.5 * (2 * p1 + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t + (-p0 + 3 * p1 - 3 * p2 + p3) * t ** 3))
    out.append(P[-1])
    return out


def flow(m, pts, radii, mt, n=4):
    """A limb as one smooth curve through the points, its radius easing from one to the next."""
    S = cr(pts, n)
    rs = []
    for i in range(len(pts) - 1):
        for t in np.linspace(0, 1, n, endpoint=False):
            s = t * t * (3 - 2 * t)
            rs.append(radii[i] * (1 - s) + radii[i + 1] * s)
    rs.append(radii[-1])
    for a, b, ra, rb in zip(S, S[1:], rs, rs[1:]):
        if np.linalg.norm(b - a) > 1e-4:
            m.cyl(a, b, ra, mt, r1=rb, seg=16)
    for p, r in zip(S[:-1], rs[:-1]):
        m.ell(p, (r * 0.98,) * 3, mt)
    if rs[-1] > 0.3:
        m.ell(S[-1], (rs[-1],) * 3, mt)


def front_of(a, j, b):
    """The way a joint points: away from both its segments (forward for a straight one)."""
    d = -(unit(v3(a) - v3(j)) + unit(v3(b) - v3(j)))
    n = np.linalg.norm(d)
    return d / n if n > 0.05 else np.array((1.0, 0, 0))


def bend(a, b, side, k, t=0.4):
    return v3(a) + (v3(b) - v3(a)) * t + v3(side) * k


def ball(m, c, r, mt):
    m.ell(v3(c), (r, r, r), mt)


def lowest(model):
    """The lowest point of a model (for laying a fallen body on the ground)."""
    lo = 1e9
    for op in model.ops:
        k = op[0]
        if k == "ell":
            lo = min(lo, op[1][1] - np.abs(op[4] @ np.diag(op[2])).sum(axis=1)[1])
        elif k == "box":
            lo = min(lo, op[1][1] - np.abs(op[4] @ np.diag(op[2] / 2)).sum(axis=1)[1])
        elif k == "cyl":
            lo = min(lo, op[1][1] - op[3], op[2][1] - op[4])
        elif k == "solid":
            lo = min(lo, min(p[1] for p in op[1]))
    return lo


# ---- a man: legs from a pose table, an upper body put on them ---------------------------------------------------

# each leg: (hip, knee, ankle, foot angle); the body: its tilt (+ leaning back), roll (about x) and how far it sinks.
# idle — at ease, the weight on the near leg, the far foot forward on its toe; attack — a lunge, the far leg forward,
# the near one stretched back on its toes; walk0/1 — a stride, the near (far) leg forward on its heel
LEGS = {
    "idle": dict(n=((-0.6, 25.4, 2.2), (-0.5, 13.6, 2.3), (-0.8, 2.0, 2.3), 0), f=((1.0, 24.4, -2.2), (4.6, 13.8, -2.6), (5.6, 4.4, -2.8), -30),
                 tilt=3, roll=-4, drop=0.0),
    "attack": dict(n=((-1.2, 23.6, 2.2), (-7.0, 13.4, 2.4), (-12.2, 4.0, 2.6), -22), f=((1.2, 23.6, -2.2), (8.0, 14.0, -2.4), (8.6, 2.0, -2.4), 0),
                   tilt=-5, roll=0, drop=1.4),
    "walk0": dict(n=((0.8, 24.0, 2.2), (5.0, 13.4, 2.3), (5.6, 2.0, 2.3), 8), f=((-0.8, 24.0, -2.2), (-3.4, 13.2, -2.3), (-6.8, 3.2, -2.3), -26),
                  tilt=-3, roll=0, drop=1.0),
    "walk1": dict(n=((-0.6, 24.8, 2.2), (-2.4, 13.6, 2.3), (-5.2, 2.6, 2.3), -18), f=((0.6, 24.8, -2.2), (3.8, 13.8, -2.3), (4.2, 2.0, -2.3), 4),
                  tilt=-1, roll=0, drop=0.2),
    "dead": dict(n=((-0.4, 25.0, 2.2), (0.4, 13.5, 2.4), (0.2, 2.0, 2.5), 30), f=((0.4, 25.0, -2.2), (2.0, 13.6, -2.6), (2.8, 2.2, -2.9), 20),
                 tilt=0, roll=0, drop=0.0),
}
SH_N, SH_F = (0.4, 38.0, 4.6), (0.4, 38.0, -4.6)


def man(pose, legs, upper, turn=0.0, scale=1.0, stride=None):
    """A man in a pose: `legs(m, (hip, knee, ankle, foot), near)` for each leg, `upper(up, pose)` builds the body above
    the hips (the pelvis at (0, 25, 0)), turned `turn` degrees to the viewer, then tilted and sunk as the pose has it;
    `stride` puts the legs of another pose under it (a robe hides a lunge — its back leg would trail out like a tail)."""
    L = LEGS[(stride or {}).get(pose, pose)]
    m, up, turned = Model(), Model(), Model()
    legs(m, L["f"], False)
    legs(m, L["n"], True)
    upper(up, pose)
    merge(turned, up, rot_y(np.radians(turn)), (0, 0, 0), (-1.0, 25.0, 0))
    merge(m, turned, rot_z(np.radians(L["tilt"])) @ rot_x(np.radians(L["roll"])), (0, -L["drop"], 0), (0, 25.0, 0))
    return m.scaled(scale) if scale != 1.0 else m


def plate_leg(m, leg, near, plate=STEEL, boot=DSTEEL):
    hip, knee, ankle, ang = v3(leg[0]), v3(leg[1]), v3(leg[2]), leg[3]
    f = front_of(hip, knee, ankle)
    flow(m, [hip, bend(hip, knee, f, 0.5), knee, bend(knee, ankle, -f, 0.55), ankle], [2.0, 1.75, 1.1, 1.3, 0.62], plate)
    m.ell(knee + f * 0.45, (1.25, 1.35, 1.25), plate)
    foot(m, ankle, ang, boot)


def cloth_leg(m, leg, near, cloth=LEATHER, boot=LEATHER):
    hip, knee, ankle, ang = v3(leg[0]), v3(leg[1]), v3(leg[2]), leg[3]
    f = front_of(hip, knee, ankle)
    flow(m, [hip, bend(hip, knee, f, 0.4), knee, bend(knee, ankle, -f, 0.5), ankle], [1.9, 1.6, 1.05, 1.2, 0.7], cloth)
    m.cyl(ankle + v3((0, 2.4, 0)), ankle + v3((0, -0.6, 0)), 1.15, boot, r1=1.0, seg=14)   # the boot's shaft
    foot(m, ankle, ang, boot)


def foot(m, ankle, ang, mt):
    R = rot_z(np.radians(ang))
    flow(m, [ankle, ankle + R @ np.array((2.8, -1.2, 0)), ankle + R @ np.array((6.4, -1.4, 0))], [0.95, 0.8, 0.14], mt)


def plate_arm(m, sh, el, wr, plate=STEEL, hand=DSTEEL, grip=True):
    sh, el, wr = v3(sh), v3(el), v3(wr)
    f = front_of(sh, el, wr)
    flow(m, [sh, bend(sh, el, -f, 0.3), el, bend(el, wr, -f, 0.3), wr], [1.5, 1.3, 0.95, 1.05, 0.6], plate)
    ball(m, el, 1.05, plate)
    d = unit(wr - el)
    m.cyl(wr - d * 0.3, wr + d * 0.8, 1.0, plate, r1=1.25, seg=12)
    fist(m, el, wr, hand, grip)


def cloth_arm(m, sh, el, wr, cloth=LEATHER, hand=SKIN, grip=True, cuff=None):
    sh, el, wr = v3(sh), v3(el), v3(wr)
    f = front_of(sh, el, wr)
    flow(m, [sh, bend(sh, el, -f, 0.3), el, bend(el, wr, -f, 0.25), wr], [1.45, 1.2, 0.9, 0.95, 0.65], cloth)
    if cuff is not None:
        d = unit(wr - el)
        m.cyl(wr - d * 1.2, wr + d * 0.2, 0.95, cuff, r1=1.15, seg=12)
    fist(m, el, wr, hand, grip)


def fist(m, el, wr, mt, grip=True):
    el, wr = v3(el), v3(wr)
    d = unit(wr - el)
    if grip:
        m.ell(wr + d * 1.4, (1.2, 0.95, 0.95), mt, R=along(el, wr))
    else:
        flow(m, [wr + d * 0.7, wr + d * 2.0 + v3((0, -0.3, 0)), wr + d * 3.1 + v3((0, -0.8, 0))], [0.75, 0.55, 0.15], mt)


def grip_at(el, wr, k=1.4):
    """Where a weapon sits in a fist."""
    return v3(wr) + unit(v3(wr) - v3(el)) * k


def plate_chest(m, plate=STEEL, belt=LEATHER, waist=(6.0, 7.0), top=(9.0, 10.0)):
    tbox(m, (0, 32.8, 0), waist, top, 13.0, plate)
    m.ell((1.2, 34.2, 0), (4.0, 5.2, 4.6), plate)
    m.box((0, 27.0, 0), (waist[0] + 0.6, 1.2, waist[1] + 0.6), belt)


def pauldrons(m, plate=STEEL, k=1.0):
    for z in (4.6, -4.6):
        m.ell((0.2, 39.4, z), (3.0 * k, 2.3 * k, 2.6 * k), plate)
        m.ell((0.5, 37.9, z * 1.05), (2.7 * k, 1.3 * k, 2.2 * k), plate)


def sun(m, c, R, k=1.0):
    """The Order's gold sun: a disc and four rays, on a face whose normal is R's +x."""
    c = v3(c)
    m.ell(c, (0.5, 1.6 * k, 1.6 * k), GOLD, R=R)
    for dy, dz in ((2.9, 0), (-2.9, 0), (0, 2.6), (0, -2.6)):
        m.box(c + R @ (np.array((0.0, dy, dz)) * k), (0.4, (0.8 if dz else 1.9) * k, (1.8 if dz else 0.8) * k), GOLD, R=R)


def neck_head(m, skin=SKIN, eye_mt=VOID, y=44.4):
    m.cyl((0.2, 38.6, 0), (0.6, 42.0, 0), 1.5, skin, seg=12)
    m.ell((0.6, y, 0), (2.6, 3.0, 2.5), skin)
    m.ell((3.0, y - 0.4, 0), (0.6, 0.9, 0.5), skin)                       # the nose
    for z in (1.1, -1.1):
        m.ell((2.8, y + 0.6, z), (0.35, 0.4, 0.3), eye_mt)


def spear(m, a, b, head=2.8):
    a, b = v3(a), v3(b)
    m.cyl(a, b, 0.55, WOOD, seg=10)
    d = unit(b - a)
    m.ell(b + d * head * 0.65, (head, 0.85, 0.45), STEEL, R=along(a, b))


# ---- rendering ------------------------------------------------------------------------------------------------------

LIGHTS = r'''
import bpy, math
from mathutils import Vector
def sun_light(name, d, strength, col):
    L = bpy.data.lights.new(name, "SUN")
    L.energy = strength
    L.color = col
    L.angle = math.radians(8)
    o = bpy.data.objects.new(name, L)
    o.rotation_mode = "QUATERNION"
    o.rotation_quaternion = Vector((0, 0, 1)).rotation_difference(Vector(d).normalized())
    sc.collection.objects.link(o)
# hard light: the key alone and strong from the upper left, a hot rim from behind, almost no fill
sun_light("key", (-0.55, 0.75, 0.55), 7.0, (1.0, 0.96, 0.9))
sun_light("fill", (0.8, 0.1, 0.5), 0.25, (0.6, 0.7, 1.0))
sun_light("rim", (0.4, 0.5, -0.9), 5.0, (1.0, 0.85, 0.7))
world = bpy.data.worlds.new("w")
world.use_nodes = True
world.node_tree.nodes["Background"].inputs[0].default_value = (0.05, 0.05, 0.07, 1)
world.node_tree.nodes["Background"].inputs[1].default_value = 0.35
sc.world = world
sc.cycles.samples = 256
sc.cycles.use_adaptive_sampling = False
sc.cycles.max_bounces = 3
sc.cycles.use_denoising = False
sc.cycles.filter_width = 1.5
sc.view_settings.view_transform = "Standard"
def srgb2lin(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4
mats = []
for i, mm in enumerate(data["mats"]):
    mat = bpy.data.materials.new("m%d" % i)
    mat.use_nodes = True
    b = mat.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = tuple(srgb2lin(c / 255.0) for c in mm["base"]) + (1,)
    b.inputs["Roughness"].default_value = mm["rough"]
    b.inputs["Metallic"].default_value = mm["metal"]
    if mm["emit"]:
        b.inputs["Emission Color"].default_value = tuple(srgb2lin(c / 255.0) for c in mm["emit"]) + (1,)
        b.inputs["Emission Strength"].default_value = 3.0
    mats.append(mat)
for ob in objs:
    ob.data.materials.clear(); ob.data.materials.append(mats[ob["mid"]])
render(out + "/lit.png")
'''


def blender_script():
    s = BS.BLENDER_SCRIPT
    s = s[:s.index('nm = emission("normal"')] + LIGHTS
    # smooth normals split at sharp edges: a limb's segments meet without a ring of light where a cap's normal bled in
    s = s.replace("    for p in me.polygons:\n        p.use_smooth = smooth\n",
                  "    for p in me.polygons:\n        p.use_smooth = smooth\n    try:\n        me.use_auto_smooth = True\n"
                  "        me.auto_smooth_angle = 0.87\n    except AttributeError:\n        pass\n")
    assert "auto_smooth_angle" in s
    return s


def lum(c):
    c = np.asarray(c, float)
    return 0.3 * c[..., 0] + 0.59 * c[..., 1] + 0.11 * c[..., 2]


def shade(model, frame):
    """The model through Blender, reduced to the sprite's pixels: (alpha, material index, light against the material's
    own base tone, smoothed) and the materials. Cached by the model's hash."""
    W, H, OX, OY = frame
    # blender_sprite drops big glowing parts (a golem's furnace insides); here every glow is an eye or a flame, so
    # none is hidden from it while it exports
    glows = {id(mm): mm.emissive for mm in ALL_MATS}
    for mm in ALL_MATS:
        mm.emissive = None
    try:
        data, mats = BS.export(model.scaled(K), W * K, H * K, OX * K, OY * K)
    finally:
        for mm in ALL_MATS:
            mm.emissive = glows[id(mm)]
    data["mats"] = [dict(base=[float(x) for x in mm.ramp[2]], rough=getattr(mm, "rough", 0.75), metal=getattr(mm, "metal", 0.0),
                         emit=[float(x) for x in mm.emissive] if mm.emissive is not None else None) for mm in mats]
    blob = json.dumps(data, sort_keys=True).encode() + VERSION.encode()
    key = hashlib.sha1(blob).hexdigest()[:20]
    path = os.path.join(CACHE, key + ".npz")
    if os.path.exists(path):
        z = np.load(path)
        return z["a"], z["mi"], z["sm"], mats
    os.makedirs(CACHE, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        jp, sp = os.path.join(tmp, "model.json"), os.path.join(tmp, "make.py")
        json.dump(data, open(jp, "w"))
        open(sp, "w").write(blender_script())
        r = subprocess.run(["blender", "-b", "--factory-startup", "-noaudio", "--python", sp, "--", jp, tmp], capture_output=True, text=True)
        if r.returncode != 0 or not os.path.exists(os.path.join(tmp, "lit.png")):
            print(r.stdout[-3000:], r.stderr[-3000:])
            raise SystemExit("blender failed")
        idp = np.array(Image.open(os.path.join(tmp, "id.png")).convert("RGBA"), float) / 255
        lit = np.array(Image.open(os.path.join(tmp, "lit.png")).convert("RGB"), float)
    m = np.rint(idp[..., 0] * 255).astype(int) - 1
    alpha = (idp[..., 3] > 0.5) & (m >= 0) & (m < len(mats))
    # parts nearly flush with each other flicker pixel by pixel: each pixel takes the material most of its 5×5 has
    mm = np.where(alpha, m, -1)
    pad = np.pad(mm, 2, constant_values=-1)
    stack = np.stack([pad[dy:dy + mm.shape[0], dx:dx + mm.shape[1]] for dy in range(5) for dx in range(5)])
    counts = np.stack([(stack == v).sum(0) for v in range(len(mats))])
    # but a small detail — an eye, a slit, a claw, gold — keeps its own pixels
    detail = np.array([mm.emissive is not None or mm.name in DETAIL for mm in mats])
    m = np.where(alpha & ~(detail[np.clip(m, 0, None)] & (m >= 0)), counts.argmax(0), m)
    m = np.where(alpha, m, -1)
    a = np.zeros((H, W), bool)
    mi = np.full((H, W), -1)
    ratio = np.zeros((H, W))
    for y in range(H):
        for x in range(W):
            al = alpha[y * K:(y + 1) * K, x * K:(x + 1) * K]
            if al.sum() * 2 < K * K:
                continue
            mb = m[y * K:(y + 1) * K, x * K:(x + 1) * K][al]
            vals, cnt = np.unique(mb, return_counts=True)
            best = vals[cnt.argmax()]
            for vv, cc in zip(vals, cnt):      # a detail wins its pixel with a quarter of it
                if detail[vv] and cc * 4 >= K * K and (not detail[best] or cc > cnt[list(vals).index(best)]):
                    best = vv
            px = lit[y * K:(y + 1) * K, x * K:(x + 1) * K][al][mb == best]
            ratio[y, x] = float(np.median(lum(px))) / max(float(lum(mats[best].ramp[2])), 1.0)
            a[y, x], mi[y, x] = True, best
    # the light smoothed over each pixel and its neighbours of the same material: no tone flickers pixel by pixel
    sm = ratio.copy()
    for y, x in zip(*np.nonzero(a)):
        vals = [ratio[yy, xx] for yy in range(max(0, y - 1), min(H, y + 2)) for xx in range(max(0, x - 1), min(W, x + 2))
                if a[yy, xx] and mi[yy, xx] == mi[y, x]]
        sm[y, x] = float(np.median(vals))
    np.savez_compressed(path, a=a, mi=mi, sm=sm)
    return a, mi, sm, mats


def tones(rmp, n=5):
    r = np.array(rmp, float)
    xs = np.linspace(0, len(r) - 1, n)
    return [r[int(np.floor(x))] * (1 - (x - np.floor(x))) + r[min(int(np.floor(x)) + 1, len(r) - 1)] * (x - np.floor(x)) for x in xs]


def paint(a, mi, sm, mats, ramp_of):
    """Each pixel the tone of its material's ramp by its light; a dark outline round the figure."""
    H, W = a.shape
    out = np.zeros((H, W, 4), np.uint8)
    cuts = np.linspace(0.25, 1.45, 4)
    ramps = [tones(ramp_of(mm)) for mm in mats]
    for y, x in zip(*np.nonzero(a)):
        mm, r = mi[y, x], sm[y, x]
        if mats[mm].emissive is not None:
            t = 4 if r > 0.9 else 3
        else:
            t = int((r >= cuts).sum())
        out[y, x, :3] = np.clip(ramps[mm][t], 0, 255)
    p = np.pad(a, 1)
    ring = ~a & (p[:-2, 1:-1] | p[2:, 1:-1] | p[1:-1, :-2] | p[1:-1, 2:])
    out[ring, :3] = OUTLINE
    out[..., 3] = (a | ring) * 255
    return out


# ---- variants -----------------------------------------------------------------------------------------------------

def tinted(m, v):
    """A material in variant v: a shade warmer or cooler, lighter or darker (glows and metals' gold stay)."""
    if v == 0 or m.emissive is not None or m.name in ("gold", "void", "nose", "claw", "mouth"):
        return m.ramp
    return B.variant(m.ramp, v)


def bounds(model):
    """The model's extent on the screen (view space: x right, y up), from its parts' corners."""
    pts = []
    cube = np.array([(x, y, z) for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)], float)
    for op in model.ops:
        k = op[0]
        if k == "ell":
            pts += list(op[1] + (op[4] @ (cube * op[2]).T).T)
        elif k == "box":
            pts += list(op[1] + (op[4] @ (cube * op[2] / 2).T).T)
        elif k == "cyl":
            r = max(op[3], op[4])
            pts += list(op[1] + cube * r) + list(op[2] + cube * r)
        elif k == "solid":
            pts += list(op[1])
    P = (BS.V @ np.array(pts).T).T
    return P[:, 0].min(), P[:, 0].max(), P[:, 1].min(), P[:, 1].max()


def build(key, pose, z=None):
    """A body's model at sprite scale (or `z`: model units to pixels) and the frame round it (w, h, ox, oy: the ground
    point at (ox, oy))."""
    model = DRAW[key][1](pose)
    if pose == "dead":
        model = fall(key, model)
    model = model.scaled(z or Z)
    x0, x1, y0, y1 = bounds(model)
    pad = 3
    return model, (int(np.ceil(x1 - x0)) + 2 * pad, int(np.ceil(y1 - y0)) + 2 * pad, int(np.ceil(-x0)) + pad, int(np.ceil(y1)) + pad)


def fall(key, model):
    """A man falls on his back, head away from the enemy (turned a quarter round); a beast on its side; a shroud slumps."""
    if key in FALLS_BACK:
        m = Model()
        merge(m, model, rot_z(np.radians(90)) @ rot_y(np.radians(-12)), (0, 0, 0), (0, 0, 0))
    elif key in SLUMPS:
        m = slump(model)
    else:
        m = Model()
        merge(m, model, rot_x(np.radians(-90)), (0, 0, 0), (0, 0, 0))
    lo = lowest(m)
    out = Model()
    merge(out, m, I3, (0, -lo, 0))
    if getattr(model, "dropped", None) is not None:
        out.ops += model.dropped.ops
    return out


def slump(model, k=0.32):
    """A body squashed to a heap a third of its height."""
    S = np.diag((1.25, k, 1.25))
    m = Model()
    for op in model.ops:
        t = op[0]
        if t == "box":
            m.ops.append(("box", S @ op[1], op[2] * np.array((1.25, k, 1.25)), op[3], op[4]))
        elif t == "cyl":
            m.ops.append(("cyl", S @ op[1], S @ op[2], op[3], op[4], op[5], op[6]))
        elif t == "ell":
            m.ops.append(("ell", S @ op[1], op[2] * np.array((1.1, 0.6, 1.1)), op[3], op[4]))
        elif t == "solid":
            m.ops.append(("solid", [S @ p for p in op[1]], op[2], op[3]))
    return m


def portrait_z(key):
    """The scale of a body's portrait for a card: as large as fits 112 pixels high and 124 wide."""
    x0, x1, y0, y1 = bounds(DRAW[key][1]("idle"))
    return min(112.0 / (y1 - y0), 124.0 / (x1 - x0))


def sprite(key, pose, v, z=None):
    """A body's sprite in a pose and a variant: (RGBA, ox, oy) cropped to the body, the ground point at (ox, oy)."""
    swaps = DRAW[key][3]
    model, frame = build(key, pose, z)
    a, mi, sm, mats = shade(model, frame)
    sw = swaps.get(v, {})

    def ramp_of(m):
        return tinted(sw.get(m.name, m), v)
    img = paint(a, mi, sm, mats, ramp_of)
    if pose == "dead":
        rgb = img[..., :3].astype(float)
        grey = rgb.mean(axis=2, keepdims=True)
        img[..., :3] = np.clip((rgb * 0.55 + grey * 0.45) * 0.62, 0, 255).astype(np.uint8)
    ys, xs = np.nonzero(img[..., 3])
    y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    return img[y0:y1, x0:x1], int(frame[2] - x0), int(frame[3] - y0)


def limp(up, arm, **kw):
    """A fallen man's arms: the near one flung out, the far one along his side."""
    arm(up, SH_N, (2.6, 31.6, 7.8), (4.6, 26.2, 9.8), grip=False, **kw)
    arm(up, SH_F, (-0.6, 31.6, -6.4), (0.6, 25.8, -7.0), grip=False, **kw)


def reach(arm, m, sh, grip, out=(0, -2.0, 0), **kw):
    """An arm from the shoulder to a fist round the grip: the elbow between them, pushed `out`."""
    sh, grip = v3(sh), v3(grip)
    el = (sh + grip) / 2 + v3(out)
    wr = grip - unit(grip - el) * 1.3
    arm(m, sh, el, wr, **kw)


def on(p0, p1, t):
    return v3(p0) + (v3(p1) - v3(p0)) * t


# ---- the Order ----------------------------------------------------------------------------------------------------

def great_helm(m, plume=PLUME, top=47.0):
    m.cyl((0.4, top - 6.0, 0), (0.4, top, 0), 2.9, STEEL, seg=16)
    m.ell((0.4, top, 0), (2.9, 1.0, 2.9), STEEL)
    m.box((3.1, top - 2.2, 0), (0.8, 0.8, 4.8), VOID)
    for dy in (-1.5, -2.4):
        m.box((3.1, top - 2.2 + dy, 1.2), (0.8, 0.45, 0.5), VOID)
    if plume is not None:
        flow(m, [(0.4, top + 1.0, 0), (-1.6, top + 2.6, 0), (-4.4, top + 2.0, 0), (-6.6, top - 0.6, 0), (-7.6, top - 3.6, 0)],
             [1.2, 1.6, 1.5, 1.0, 0.25], plume)


def knight_torso(m):
    m.ell((0, 25.8, 0), (3.8, 3.0, 4.2), MAIL)
    tbox(m, (0.5, 20.0, 0), (9.2, 9.6), (6.2, 7.4), 11.0, CRIMSON)
    plate_chest(m)
    m.box((3.9, 31.8, 0), (1.0, 13.0, 4.2), CRIMSON)
    m.ell((4.5, 34.4, 0), (0.6, 1.4, 1.4), GOLD)
    pauldrons(m)
    m.cyl((0.2, 38.6, 0), (0.4, 41.6, 0), 2.2, MAIL, seg=14)
    great_helm(m)


def tower_shield(m, c, R):
    c = v3(c)
    m.box(c, (1.2, 23.0, 11.0), STEEL, R=R)
    m.box(c + R @ np.array((0.55, 0, 0)), (0.5, 21.2, 9.4), CRIMSON, R=R)
    sun(m, c + R @ np.array((0.9, 1.6, 0)), R, 1.3)


def shchitonosets(pose):
    """A shieldman: slender plate, a small great helm with a plume, a tower shield with the gold sun, a spear. At ease he
    grounds the shield at his side and holds the spear upright; he thrusts with the shield swung open."""
    def upper(up, pose):
        knight_torso(up)
        if pose == "idle":
            reach(plate_arm, up, SH_F, (6.4, 34.4, -6.6), out=(-0.6, -2.4, -1.0))
            spear(up, (6.8, 0.6, -6.6), (5.4, 52.0, -6.6))
            plate_arm(up, SH_N, (-0.6, 31.6, 7.6), (-2.4, 25.8, 8.2))
            tower_shield(up, (-3.6, 13.2, 7.8), rot_y(np.radians(40)) @ rot_z(np.radians(-6)))
        elif pose == "attack":
            sh, el, wr = SH_F, (5.4, 36.8, -5.4), (10.4, 35.8, -5.6)
            plate_arm(up, sh, el, wr)
            g, d = grip_at(el, wr), unit((1, -0.02, 0))
            spear(up, g - d * 9, g + d * 22)
            plate_arm(up, SH_N, (-0.6, 32.6, 8.0), (0.8, 28.0, 9.6))
            tower_shield(up, (1.6, 27.0, 10.8), rot_y(np.radians(70)))
        else:
            k = 1.0 if pose == "walk0" else -1.0
            sh, el, wr = SH_F, (1.6, 32.6 + 0.6 * k, -5.6), (4.4, 34.0 + 0.8 * k, -5.4)
            plate_arm(up, sh, el, wr)
            g, d = grip_at(el, wr), unit((1, 0.08 + 0.06 * k, 0))
            spear(up, g - d * 12, g + d * 20)
            plate_arm(up, SH_N, (2.4, 32.4, 6.2), (5.2 + 0.5 * k, 30.6, 6.6))
            tower_shield(up, (6.6 + 0.6 * k, 26.6 + 0.4 * k, 6.8), rot_y(np.radians(34 + 4 * k)))
    if pose == "dead":
        def upper(up, pose):
            knight_torso(up)
            limp(up, plate_arm)
        m = man(pose, plate_leg, upper)
        m.dropped = Model()
        spear(m.dropped, (-34.0, 0.6, 9.0), (-2.0, 0.6, 11.0))
        tower_shield(m.dropped, (-20.0, 0.7, -10.0), rot_z(np.radians(90)) @ rot_x(np.radians(90)))
        return m
    return man(pose, plate_leg, upper)


def mail_torso(m, mail=MAIL, tabard=CRIMSON, skirt=None):
    m.ell((0, 25.8, 0), (3.8, 3.0, 4.2), mail)
    tbox(m, (0.2, 20.8, 0), (8.6, 9.0), (6.4, 7.6), 9.4, skirt or mail)
    tbox(m, (0, 32.6, 0), (6.2, 7.2), (8.4, 9.4), 13.0, mail)
    m.ell((1.0, 33.8, 0), (3.6, 4.8, 4.2), mail)
    m.box((4.5, 32.0, 0), (0.8, 11.0, 5.0), tabard)                                       # the tabard over the chest
    m.box((4.0, 20.8, 0), (0.7, 10.6, 5.4), tabard, R=rot_z(np.radians(-7)))                 # and down over the skirt
    m.box((0, 27.0, 0), (6.8, 1.2, 7.8), LEATHER)
    for z in (4.4, -4.4):
        m.ell((0.2, 38.8, z), (2.4, 1.8, 2.2), mail)


def kettle_hat(m, y=44.4, mt=STEEL):
    m.ell((0.4, y + 1.6, 0), (2.9, 2.4, 2.9), mt)
    m.cyl((0.4, y + 0.6, 0), (0.4, y + 1.0, 0), 4.6, mt, seg=20)


def pike(m, butt, tip):
    butt, tip = v3(butt), v3(tip)
    m.cyl(butt, tip, 0.5, WOOD, seg=10)
    d = unit(tip - butt)
    m.ell(tip + d * 2.4, (3.2, 0.7, 0.4), STEEL, R=along(butt, tip))


def pikiner(pose):
    """A pikeman: mail and a kettle hat over a bare face, a crimson tabard with the sun, a long pike — sloped up at ease,
    levelled and driven forward in a lunge in the attack."""
    def upper(up, pose):
        mail_torso(up)
        sun(up, (5.0, 33.4, 0), rot_y(0), 0.75)
        neck_head(up)
        kettle_hat(up)
        if pose == "dead":
            limp(up, cloth_arm, cloth=MAIL, hand=LEATHER)
            return
        if pose == "attack":
            p0, p1 = (-10.0, 31.0, 3.0), (34.0, 33.0, 3.0)
        elif pose == "idle":
            p0, p1 = (-6.0, 22.0, 3.6), (17.0, 52.0, 3.6)
        else:
            p0, p1 = (-9.0, 27.0, 3.6), (24.0, 45.0, 3.6)
        pike(up, p0, p1)
        reach(cloth_arm, up, SH_N, on(p0, p1, 0.2), out=(0, -2.4, 1.6), cloth=MAIL, hand=LEATHER)
        reach(cloth_arm, up, SH_F, on(p0, p1, 0.4), out=(0, -2.0, -1.0), cloth=MAIL, hand=LEATHER)
    m = man(pose, lambda m, leg, near: cloth_leg(m, leg, near, LEATHER, DSTEEL), upper)
    if pose == "dead":
        m.dropped = Model()
        pike(m.dropped, (-38.0, 0.5, 8.0), (6.0, 0.5, 10.0))
    return m


def crossbow(m, butt, tip, drawn=True):
    """A crossbow: a dark stock, a steel bow across its front end, the string back to the nut, a bolt. The bow is turned
    square to the camera (across both the stock and the line of sight), so it shows as a bar across the stock in every
    pose — set at a fixed angle to the stock it lies along it on screen and the crossbow reads as a bent stick."""
    butt, tip = v3(butt), v3(tip)
    d = unit(tip - butt)
    R = along(butt, tip)
    L = np.linalg.norm(tip - butt)
    m.box((butt + tip) / 2, (L, 1.6, 1.3), WOOD, R=R)
    m.box(butt + d * 1.8 + R @ np.array((0, -1.4, 0)), (2.6, 2.2, 1.2), WOOD, R=R)          # the grip
    side = unit(np.cross(d, BS.V[2]))
    if side[1] < 0:
        side = -side
    front = tip - d * 1.0
    sweep = d * (-1.6 if drawn else -0.5)                                                       # the bow's tips drawn back
    flow(m, [front + side * 6.6 + sweep, front + side * 3.4 + sweep * 0.35, front, front - side * 3.4 + sweep * 0.35, front - side * 6.6 + sweep],
         [0.6, 0.85, 1.05, 0.85, 0.6], STEEL, n=3)
    nut = front - d * (5.2 if drawn else 1.2)
    for sgn in (1, -1):
        m.cyl(front + side * 6.6 * sgn + sweep, nut, 0.24, ROBE, seg=6)                        # the string
    m.cyl(front + d * 0.4, front + d * 2.0, 0.55, STEEL, seg=8)                                # the stirrup's stem
    m.ell(front + d * 2.4, (0.5, 1.2, 1.2), STEEL, R=R)
    if drawn:
        m.cyl(nut, front + d * 0.6, 0.32, ROBE, seg=6)                                         # the bolt in its groove
        m.cyl(front + d * 0.6, front + d * 1.8, 0.48, STEEL, r1=0.05, seg=6)


def arbaletchik(pose):
    """A crossbowman: a padded leather coat to the knee, a crimson hood, a crossbow — carried low at ease, at the
    shoulder and loosed in the attack; a quiver of bolts at his hip."""
    def upper(up, pose):
        tbox(up, (0.2, 21.4, 0), (8.8, 9.4), (6.6, 7.8), 9.0, LEATHER)           # the coat's skirt, to mid-thigh
        tbox(up, (0, 32.6, 0), (6.4, 7.4), (8.4, 9.4), 13.0, LEATHER)
        up.ell((1.0, 33.6, 0), (3.6, 4.8, 4.2), LEATHER)
        for k in range(4):                                                      # the quilting
            up.box((3.6, 29.0 + k * 2.6, 0), (0.5, 0.3, 6.0), WOOD)
        up.box((0, 26.6, 0), (7.0, 1.2, 8.0), WOOD)
        up.cyl((-3.4, 21.0, -3.2), (-4.4, 30.0, -3.6), 1.3, WOOD, seg=12)      # the quiver and its bolts
        for dz in (-0.5, 0.5):
            up.cyl((-4.4, 30.0, -3.6 + dz), (-4.7, 32.2, -3.6 + dz), 0.22, STEEL, seg=6)
        neck_head(up)
        up.ell((-0.4, 44.8, 0), (3.0, 3.5, 3.0), HOOD)
        flow(up, [(-2.0, 45.6, 0), (-3.8, 43.0, 0), (-4.6, 39.8, 0)], [1.8, 1.2, 0.3], HOOD)
        up.cyl((0.0, 38.4, 0), (0.0, 40.6, 0), 3.0, HOOD, r1=2.2, seg=16)        # the hood's cowl
        if pose == "dead":
            limp(up, cloth_arm, cloth=MAIL, hand=SKIN)
            return
        if pose == "attack":
            p0, p1, drawn = (1.6, 37.8, 3.6), (18.6, 38.4, 3.6), False
        elif pose == "idle":
            # held ready at the hip, its front up: the bow stands out against the ground, not lost in the coat
            p0, p1, drawn = (2.6, 30.2, 6.2), (16.6, 36.6, 6.2), True
        else:
            p0, p1, drawn = (2.8, 31.8, 6.2), (17.6, 34.2, 6.2), True
        crossbow(up, p0, p1, drawn)
        # mail sleeves: grey arms, so the brown crossbow is not lost in them
        reach(cloth_arm, up, SH_N, on(p0, p1, 0.12), out=(0, -2.4, 1.6), hand=SKIN, cloth=MAIL)
        reach(cloth_arm, up, SH_F, on(p0, p1, 0.45), out=(0, -2.2, -1.0), hand=SKIN, cloth=MAIL)
    m = man(pose, lambda m, leg, near: cloth_leg(m, leg, near, WOOD, LEATHER), upper)
    if pose == "dead":
        m.dropped = Model()
        crossbow(m.dropped, (-22.0, 1.0, -9.0), (-11.0, 1.0, -11.0), False)
    return m


def mace(m, hand, tip):
    hand, tip = v3(hand), v3(tip)
    m.cyl(hand - unit(tip - hand) * 1.4, tip, 0.55, WOOD, seg=10)
    m.ell(tip, (2.0, 2.0, 2.0), STEEL)
    R = along(hand, tip)
    for k in range(4):
        q = R @ rot_x(np.radians(45 + k * 90))
        m.box(tip + q @ np.array((0, 1.8, 0)), (3.0, 1.2, 0.45), STEEL, R=q)


def book(m, c, R, open_=False):
    c = v3(c)
    if open_:
        for sgn in (1, -1):
            q = R @ rot_y(np.radians(sgn * 28))
            m.box(c + q @ np.array((0, 0, sgn * 2.0)), (0.6, 5.4, 4.0), CRIMSON, R=q)
            m.box(c + q @ np.array((0.35, 0, sgn * 1.9)), (0.3, 4.8, 3.6), ROBE, R=q)
    else:
        m.box(c, (1.6, 5.4, 4.2), CRIMSON, R=R)
        m.box(c + R @ np.array((0.82, 0, 0)), (0.1, 3.6, 0.5), GOLD, R=R)


def robe_skirt(m, mt, pose, hem=6.6):
    shift = {"walk0": 1.4, "walk1": -0.6, "attack": 2.4}.get(pose, 0.6)
    m.cyl((0.3, 27.6, 0), (0.6 + shift, 2.2, 0), 3.8, mt, r1=hem, seg=20)
    for k in range(10):                                         # the hem's folds
        a = np.radians(k * 36)
        m.ell((0.6 + shift + hem * 0.92 * np.cos(a), 2.4, hem * 0.92 * np.sin(a)), (1.4, 1.6, 1.4), mt)


def kapellan(pose):
    """A chaplain: a long cream robe over mail, a crimson stole with the sun, a hood; a mace in one hand, a book in the
    other — read at ease, held back as the mace comes down in the attack."""
    def upper(up, pose):
        robe_skirt(up, ROBE, pose)
        tbox(up, (0, 32.6, 0), (6.6, 7.4), (8.2, 9.2), 13.0, ROBE)
        up.ell((1.0, 33.6, 0), (3.6, 4.8, 4.2), ROBE)
        up.box((0, 27.2, 0), (7.0, 1.0, 8.0), LEATHER)
        for z in (1.4, -1.4):                                    # the stole down his front
            up.box((3.6, 26.0, z), (0.6, 24.0, 1.4), CRIMSON, R=rot_z(np.radians(4)))
        sun(up, (4.2, 34.4, 0), rot_y(0), 0.6)
        neck_head(up)
        up.ell((-0.5, 44.8, 0), (3.1, 3.6, 3.1), ROBE)
        up.cyl((0.0, 38.4, 0), (0.0, 40.8, 0), 3.2, ROBE, r1=2.3, seg=16)
        flow(up, [(-2.0, 45.8, 0), (-3.9, 43.0, 0), (-4.4, 39.6, 0)], [1.9, 1.2, 0.3], ROBE)
        sleeve = dict(cloth=ROBE, hand=SKIN, cuff=ROBE)
        if pose == "dead":
            limp(up, cloth_arm, **sleeve)
            return
        if pose == "attack":
            sh, el, wr = SH_N, (5.2, 40.0, 5.4), (9.6, 37.0, 5.6)
            cloth_arm(up, sh, el, wr, **sleeve)
            g = grip_at(el, wr, 1.3)
            mace(up, g, g + unit((1.0, -0.9, 0)) * 7.4)
            reach(cloth_arm, up, SH_F, (-4.0, 33.0, -6.4), out=(0, -1.6, -1.0), **sleeve)
            book(up, (-4.8, 32.0, -7.2), rot_y(np.radians(-60)))
        else:
            if pose == "idle":
                sh, el, wr = SH_N, (2.6, 31.4, 6.6), (4.4, 34.6, 6.6)
                tip_d = unit((-0.75, 1.0, 0.05))                     # the mace on his shoulder
            else:
                sh, el, wr = SH_N, (1.6, 31.8, 6.0), (4.6, 28.6, 6.2)
                tip_d = unit((1.0, 0.5, 0))
            cloth_arm(up, sh, el, wr, **sleeve)
            g = grip_at(el, wr, 1.3)
            mace(up, g, g + tip_d * 8.4)
            reach(cloth_arm, up, SH_F, (7.6, 35.0, 1.0), out=(0, -2.6, -2.4), **sleeve)
            book(up, (9.0, 35.8, 1.4), rot_y(np.radians(-25)) @ rot_z(np.radians(20)), open_=pose == "idle")
    m = man(pose, lambda m, leg, near: cloth_leg(m, leg, near, ROBE, LEATHER), upper, stride={"attack": "walk0"})
    if pose == "dead":
        m.dropped = Model()
        mace(m.dropped, (-8.0, 0.8, 11.0), (-1.0, 0.8, 13.0))
        book(m.dropped, (-30.0, 0.7, -9.0), rot_z(np.radians(90)), open_=True)
    return m


def greatsword(m, hilt, tip, blade=STEEL, guard=GOLD):
    hilt, tip = v3(hilt), v3(tip)
    d = unit(tip - hilt)
    R = along(hilt, tip)
    L = np.linalg.norm(tip - hilt)
    m.box(hilt + d * (L / 2 + 0.6), (L - 1.6, 1.7, 0.55), blade, R=R)
    m.cyl(tip - d * 1.8, tip + d * 0.6, 0.85, blade, r1=0.05, seg=8)
    m.box(hilt + d * 0.4, (0.8, 0.8, 5.6), guard, R=R)
    m.cyl(hilt + d * 0.4, hilt - d * 3.4, 0.5, LEATHER, seg=8)
    ball(m, hilt - d * 3.8, 0.8, guard)


def magistr(pose):
    """The Master of the Order: gilded plate, a crimson cloak to his heels, a horned great helm with a gold crest, a
    great sword — its point grounded before him at ease, carried on the shoulder, cut down in one long line."""
    def upper(up, pose):
        sway = {"idle": -6, "attack": -24, "walk0": -16, "walk1": -14, "dead": -4}[pose]
        tbox(up, (-3.6, 21.4, 0), (2.2, 14.0), (1.6, 9.4), 35.0, CRIMSON, R=rot_z(np.radians(sway)))   # the cloak
        up.ell((0, 25.8, 0), (3.8, 3.0, 4.2), MAIL)
        tbox(up, (0.5, 20.0, 0), (9.2, 9.6), (6.2, 7.4), 11.0, CRIMSON)
        plate_chest(up, belt=GOLD)
        sun(up, (4.6, 34.2, 0), rot_y(0), 1.0)
        pauldrons(up, k=1.15)
        for z in (5.2, -5.2):
            up.ell((0.4, 40.6, z), (2.6, 0.8, 2.4), GOLD)
        up.cyl((0.2, 38.6, 0), (0.4, 41.6, 0), 2.2, MAIL, seg=14)
        great_helm(up, None)
        flow(up, [(0.4, 48.0, 0), (-1.2, 50.2, 0), (-4.0, 50.0, 0), (-6.0, 47.6, 0)], [1.1, 1.5, 1.2, 0.3], PLUME)
        for z in (2.6, -2.6):                                    # the horns
            flow(up, [(0.2, 45.6, z), (-0.4, 47.6, z * 1.7), (-0.8, 50.6, z * 1.9), (0.4, 52.8, z * 1.6)], [0.9, 0.7, 0.45, 0.1], BONE, n=3)
        if pose == "dead":
            limp(up, plate_arm)
            return
        if pose == "idle":
            hilt, tip = (6.4, 23.2, 0.8), (6.8, 0.4, 0.8)
            reach(plate_arm, up, SH_N, (6.4, 24.4, 2.0), out=(0, -1.0, 2.4))
            reach(plate_arm, up, SH_F, (6.4, 25.6, -0.6), out=(0, -1.0, -2.4))
        elif pose == "attack":
            hilt, tip = (11.0, 31.4, 1.6), (30.0, 21.0, 1.6)
            reach(plate_arm, up, SH_N, (10.4, 31.8, 2.6), out=(0, 0.4, 1.4))
            reach(plate_arm, up, SH_F, (8.6, 32.6, 0.6), out=(0, 0.2, -1.6))
        else:
            hilt, tip = (4.6, 31.0, 3.4), (-7.6, 52.0, 2.6)
            reach(plate_arm, up, SH_N, (5.6, 29.2, 3.6), out=(0, -2.4, 1.8))
            reach(plate_arm, up, SH_F, (5.1, 30.2, 2.4), out=(0, -2.0, -1.6))
        greatsword(up, hilt, tip)
    m = man(pose, plate_leg, upper, scale=1.2)
    if pose == "dead":
        m.dropped = Model()
        greatsword(m.dropped, (-6.0, 0.6, 12.0), (-36.0, 0.6, 13.0))
    return m


# ---- the Graveyard ------------------------------------------------------------------------------------------------

def bone_shaft(m, a, b, r=0.48, ends=(0.95, 0.85), mt=BONE):
    """A long bone: a slender shaft flaring smoothly into its ends — no balls."""
    a, b = v3(a), v3(b)
    flow(m, [a, a + (b - a) * 0.14, (a + b) / 2, b - (b - a) * 0.14, b], [ends[0], r * 1.25, r, r * 1.25, ends[1]], mt, n=3)


def bone_leg(m, leg, near, mt=BONE):
    hip, knee, ankle, ang = v3(leg[0]), v3(leg[1]), v3(leg[2]), leg[3]
    bone_shaft(m, hip, knee, 0.5, (1.0, 0.95), mt)
    m.ell(knee + front_of(hip, knee, ankle) * 0.7, (0.65, 0.7, 0.6), mt)
    bone_shaft(m, knee, ankle, 0.45, (0.9, 0.7), mt)
    R = rot_z(np.radians(ang))
    m.ell(ankle + R @ np.array((-0.6, -0.9, 0)), (0.9, 0.7, 0.8), mt)
    for dz in (-0.6, 0.6):
        flow(m, [ankle, ankle + R @ np.array((2.6, -1.4, dz)), ankle + R @ np.array((5.4, -1.8, dz * 1.3))], [0.6, 0.45, 0.14], mt, n=3)


def bone_arm(m, sh, el, wr, grip=True, mt=BONE, curl=-30):
    sh, el, wr = v3(sh), v3(el), v3(wr)
    bone_shaft(m, sh, el, 0.42, (0.95, 0.8), mt)
    bone_shaft(m, el, wr, 0.38, (0.8, 0.6), mt)
    d = unit(wr - el)
    Rh = along(el, wr)
    m.ell(wr + d * 0.7, (0.9, 0.5, 0.8), mt, R=Rh)
    if grip:
        for k in range(3):
            ball(m, wr + d * 1.4 + Rh @ np.array((0, 0, -0.7 + k * 0.7)), 0.5, mt)
        return
    for ang in (-24, 0, 22):
        q = Rh @ rot_y(np.radians(ang))
        a = wr + d * 1.1
        b = a + q @ np.array((1.6, 0, 0))
        c = b + q @ rot_z(np.radians(curl)) @ np.array((1.5, 0, 0))
        flow(m, [a, b, c], [0.4, 0.33, 0.12], mt, n=3)


def skull(m, c, glow, jaw=-12, k=1.0):
    c = v3(c)
    m.ell(c, (3.3 * k, 3.4 * k, 3.0 * k), BONE)
    m.ell(c + v3((1.8, -2.2, 0)) * k, (2.2 * k, 1.6 * k, 2.5 * k), BONE)
    m.box(c + v3((1.8, -4.6, 0)) * k, (3.0 * k, 1.1 * k, 2.8 * k), BONE, R=rot_z(np.radians(jaw)))
    for z in (1.3, -1.3):
        m.ell(c + v3((2.7, -0.6, z)) * k, (1.0 * k, 1.1 * k, 0.85 * k), VOID)
        m.ell(c + v3((3.2, -0.6, z)) * k, (0.48 * k, 0.52 * k, 0.4 * k), glow)
    m.ell(c + v3((3.5, -2.4, 0)) * k, (0.5 * k, 0.7 * k, 0.4 * k), VOID)


def ribcage(m, mt=BONE):
    m.ell((0, 25.0, 0), (2.4, 1.7, 2.8), mt)
    for k in range(9):
        m.ell((-1.8 + 0.08 * k, 26.0 + k * 1.6, 0), (1.0, 0.8, 1.0), mt)
    for k, y in enumerate((29.4, 32.2, 35.0)):
        rx, rz = 3.9 - abs(k - 1.2) * 0.45, 3.5 - abs(k - 1.4) * 0.4
        for side in (1, -1):
            pts = [(-1.8 + rx * (1 - np.cos(np.pi * t)) * 0.5 + 0.3, y - 0.85 * np.sin(np.pi * t) - t * 0.9,
                    side * rz * np.sin(np.pi * t)) for t in np.linspace(0, 1, 5)]
            flow(m, pts, [0.7, 0.62, 0.55, 0.55, 0.5], mt, n=3)
    m.cyl((2.2, 28.0, 0), (2.4, 36.0, 0), 0.6, mt, seg=8)
    for z in (3.6, -3.6):
        m.cyl((2.0, 37.4, 0), (-0.4, 38.2, z), 0.6, mt, seg=8)
        m.ell((-0.4, 38.0, z), (1.2, 1.1, 1.2), mt)
    flow(m, [(-1.0, 38.4, 0), (-0.8, 40.4, 0), (-0.2, 42.2, 0)], [0.8, 0.7, 0.8], mt)


def notched_sword(m, hand, ang, L=13.0):
    R = rot_z(np.radians(ang))
    hand = v3(hand)
    m.box(hand, (0.9, 0.9, 3.8), RUST, R=R)
    m.box(hand + R @ np.array((L / 2 + 0.9, 0, 0)), (L, 1.3, 0.5), RUSTSTEEL, R=R)
    m.cyl(hand + R @ np.array((L + 1.4, 0, 0)), hand + R @ np.array((L + 3.7, 0, 0)), 0.65, RUSTSTEEL, r1=0.05, seg=8)
    for f in (0.35, 0.62):
        m.box(hand + R @ np.array((L * f + 1.0, 0.7, 0)), (0.7, 0.6, 0.7), VOID, R=R)


def buckler(m, c, R):
    c = v3(c)
    m.ell(c, (0.9, 4.6, 4.6), WOOD, R=R)
    m.ell(c + R @ np.array((0.8, 0, 0)), (0.5, 1.3, 1.3), RUST, R=R)
    for k in range(3):
        m.box(c + R @ np.array((0.85, 0, -2.4 + 2.4 * k)), (0.25, 7.8 - abs(k - 1) * 2.8, 0.25), VOID, R=R)


SK_N, SK_F = (-0.4, 38.0, 3.6), (-0.4, 38.0, -3.6)


def skelet(pose):
    """A skeleton: slender yellowed bones, three ribs you see through, a big skull with teal fire in its sockets, a
    rusted notched blade and a rotten buckler. At ease the blade rests on its shoulder and a hand on its hip; it
    lunges like a fencer, the blade and the arm in one line."""
    glow = eye(pose, TEAL)

    def upper(up, pose):
        ribcage(up)
        skull(up, (0.6, 45.2, 0), glow)
        if pose == "idle":
            sh, el, wr = SK_N, (1.2, 31.6, 5.2), (2.6, 35.4, 5.6)
            bone_arm(up, sh, el, wr)
            notched_sword(up, grip_at(el, wr, 1.0), 148)
            bone_arm(up, SK_F, (-3.6, 33.0, -5.6), (-1.4, 27.4, -3.4), grip=False, curl=-60)
            buckler(up, (-3.0, 31.0, -5.6), rot_y(np.radians(120)))
        elif pose == "attack":
            sh, el, wr = SK_N, (4.6, 37.0, 4.4), (9.6, 36.4, 4.6)
            bone_arm(up, sh, el, wr)
            notched_sword(up, grip_at(el, wr, 1.2), -4)
            bone_arm(up, SK_F, (-4.4, 41.6, -4.6), (-3.8, 46.2, -4.0), grip=False, curl=-45)
            buckler(up, (-3.2, 31.4, -4.6), rot_y(np.radians(160)))
        elif pose == "dead":
            bone_arm(up, SK_N, (2.6, 31.6, 7.2), (4.4, 26.4, 9.0), grip=False)
            bone_arm(up, SK_F, (-0.6, 31.6, -6.0), (0.6, 26.0, -6.6), grip=False)
        else:
            sh, el, wr = SK_N, (1.4, 32.4, 5.0), (4.6, 30.0, 5.4)
            bone_arm(up, sh, el, wr)
            notched_sword(up, grip_at(el, wr, 1.2), 20)
            bone_arm(up, SK_F, (1.0, 32.6, -4.6), (4.0, 30.6, -4.8))
            buckler(up, (5.2, 30.4, -5.4), rot_y(np.radians(-25)))
    m = man(pose, bone_leg, upper, turn=15 if pose == "attack" else 35)
    if pose == "dead":
        m.dropped = Model()
        notched_sword(m.dropped, (-6.0, 0.5, 11.0), 180)
        buckler(m.dropped, (-30.0, 0.9, -9.0), rot_z(np.radians(90)))
    return m


def flesh_leg(m, leg, near, mt=GHOUL):
    hip, knee, ankle, ang = v3(leg[0]), v3(leg[1]), v3(leg[2]), leg[3]
    f = front_of(hip, knee, ankle)
    flow(m, [hip, bend(hip, knee, f, 0.6), knee, bend(knee, ankle, -f, 0.7), ankle], [1.8, 1.4, 0.75, 0.95, 0.45], mt)
    R = rot_z(np.radians(ang))
    for dz in (-0.6, 0.0, 0.6):
        flow(m, [ankle, ankle + R @ np.array((2.8, -1.5, dz)), ankle + R @ np.array((5.2, -1.8, dz * 1.4))], [0.7, 0.5, 0.12], mt, n=3)
    for dz in (-0.6, 0.0, 0.6):
        m.cyl(ankle + R @ np.array((5.0, -1.7, dz * 1.4)), ankle + R @ np.array((6.4, -2.0, dz * 1.4)), 0.25, CLAW, r1=0.04, seg=6)


def claw_arm(m, sh, el, wr, mt=GHOUL, spread=1.0):
    """A long thin arm, the hand a fan of long fingers tipped with black claws."""
    sh, el, wr = v3(sh), v3(el), v3(wr)
    f = front_of(sh, el, wr)
    flow(m, [sh, bend(sh, el, -f, 0.3), el, bend(el, wr, -f, 0.2), wr], [1.3, 1.0, 0.7, 0.75, 0.45], mt)
    d = unit(wr - el)
    Rh = along(el, wr)
    for ang in (-28 * spread, -9 * spread, 10 * spread, 28 * spread):
        q = Rh @ rot_y(np.radians(ang))
        a = wr + d * 0.4
        b = a + q @ np.array((2.2, 0, 0))
        c = b + q @ rot_z(np.radians(-35)) @ np.array((1.8, 0, 0))
        flow(m, [a, b, c], [0.45, 0.35, 0.2], mt, n=3)
        m.cyl(c, c + q @ rot_z(np.radians(-60)) @ np.array((2.0, 0, 0)), 0.38, TUSK, r1=0.04, seg=6)


GH_N, GH_F = (4.6, 37.0, 4.2), (4.6, 37.0, -4.2)


def upyr(pose):
    """A ghoul: grey-green and lean, bent far over, long thin arms with black claws, rags round its hips, a jaw that
    hangs open; at ease it crouches with its claws by its knees, it springs with both hands reaching."""
    glow = eye(pose, TEAL)

    def upper(up, pose):
        flow(up, [(0, 25.0, 0), (1.6, 30.4, 0), (3.6, 34.6, 0), (5.6, 37.4, 0)], [3.0, 3.4, 3.8, 3.0], GHOUL)   # the bent back
        for k in range(6):                                                              # the spine's knuckles
            t = k / 5
            ball(up, v3((0, 25.0, 0)) * (1 - t) + v3((5.0, 37.6, 0)) * t + v3((-2.9, 0.9, 0)), 0.65, GHOUL)
        for k in range(3):                                                              # the ribs under the skin
            up.ell((2.8 + k * 1.2, 30.2 + k * 1.8, 0), (1.6, 0.35, 3.6 - k * 0.3), GHOUL, R=rot_z(np.radians(40)))
        for k in range(7):                                                              # the rags
            a = np.radians(-60 + k * 30)
            top = v3((0.4 + 3.4 * np.cos(a), 26.2, 3.8 * np.sin(a)))
            flow(up, [top, top + v3((-0.3, -4.0, 0)), top + v3((-0.6, -6.6 - (k % 3) * 1.4, 0))], [1.0, 0.8, 0.15], SHROUD, n=3)
        up.ell((0.3, 26.0, 0), (3.6, 1.4, 4.0), SHROUD)
        head = v3((8.4, 37.8, 0))
        flow(up, [(5.6, 37.4, 0), (7.0, 37.8, 0), head], [1.6, 1.4, 1.4], GHOUL)
        up.ell(head + (0.6, 0.6, 0), (2.8, 2.5, 2.3), GHOUL)
        jaw = rot_z(np.radians(-32 if pose == "attack" else -20))
        up.ell(head + v3((1.6, -1.0, 0)) + jaw @ np.array((1.4, 0, 0)), (1.4, 0.45, 0.9), VOID, R=jaw)
        up.box(head + v3((1.0, -1.4, 0)) + jaw @ np.array((1.8, -0.6, 0)), (3.4, 0.8, 2.2), GHOUL, R=jaw)
        for z in (1.0, -1.0):
            up.ell(head + v3((2.9, 1.1, z * 1.1)), (0.85, 0.7, 0.6), glow)
            up.cyl(head + v3((2.8, -0.6, z * 0.8)), head + v3((3.0, -1.6, z * 0.8)), 0.22, TUSK, r1=0.04, seg=6)
        if pose == "attack":
            claw_arm(up, GH_N, (10.4, 37.6, 5.0), (16.0, 36.6, 4.4), spread=1.3)
            claw_arm(up, GH_F, (9.6, 39.6, -3.8), (15.0, 40.4, -3.0), spread=1.3)
        elif pose == "idle":
            claw_arm(up, GH_N, (6.4, 29.4, 6.0), (8.4, 21.6, 5.8))
            claw_arm(up, GH_F, (5.6, 29.8, -5.4), (6.8, 22.4, -5.4))
        elif pose == "dead":
            claw_arm(up, GH_N, (6.0, 30.6, 8.0), (8.0, 24.0, 10.0))
            claw_arm(up, GH_F, (3.0, 31.0, -6.0), (3.4, 24.6, -6.4))
        else:
            k = 1 if pose == "walk0" else -1
            claw_arm(up, GH_N, (6.4 + 1.6 * k, 29.8, 6.0), (8.6 + 3.2 * k, 22.6, 5.6))
            claw_arm(up, GH_F, (6.4 - 1.6 * k, 29.8, -5.4), (8.4 - 3.2 * k, 22.8, -5.2))
    return man(pose, flesh_leg, upper)


def plakalshchitsa(pose):
    """A mourner: a tall grey shroud over no legs, its hem in long tatters, a pale face under the hood, hands clasped;
    it floats, and when it wails its arms open wide, its mouth is a black hole and teal light spills from it."""
    glow = eye(pose, TEAL)
    m = Model()
    lift = {"idle": 2.4, "attack": 3.2, "walk0": 2.0, "walk1": 3.4, "dead": 2.4}[pose]
    sway = {"idle": 0.0, "attack": -1.4, "walk0": -2.2, "walk1": -1.0, "dead": 0.0}[pose]
    y = lift
    m.cyl((0.8, 39.0 + y, 0), (-0.2 + sway * 0.4, 9.0 + y, 0), 2.8, SHROUD, r1=6.2, seg=20)
    m.ell((0.6, 30.0 + y, 0), (4.2, 8.4, 4.0), SHROUD)
    for k in range(12):                                         # the tatters of the hem
        a = np.radians(k * 30 + 8)
        r = 5.8
        top = v3((-0.2 + sway * 0.4 + r * np.cos(a), 9.6 + y, r * np.sin(a)))
        L = 4.0 + (k * 7 % 5) * 1.3
        flow(m, [top, top + v3((sway * 0.5, -L * 0.5, 0)), top + v3((sway * 1.1 - 0.4, -L, 0))], [1.3, 0.9, 0.12], SHROUD, n=3)
    head = v3((1.4, 44.0 + y, 0))
    m.ell(head + (-1.8, 0.9, 0), (3.6, 4.6, 3.5), SHROUD)                  # the hood
    m.ell(head + (2.0, -0.6, 0), (2.6, 3.3, 2.6), PALE)                    # the face
    for z in (1.0, -1.0):
        m.ell(head + (4.1, 0.4, z), (0.75, 0.85, 0.6), VOID)
        m.ell(head + (4.5, 0.4, z), (0.5, 0.5, 0.4), glow)
    sh_n, sh_f = v3((0.8, 38.6 + y, 3.4)), v3((0.8, 38.6 + y, -3.4))
    if pose == "attack":
        m.ell(head + (4.2, -1.8, 0), (0.9, 1.6, 1.1), VOID)                  # the wailing mouth
        for k in range(4):
            ball(m, head + (5.6 + k * 2.2, -1.6 + (k % 2) * 0.8, 0.4 * k), 1.0 - k * 0.14, TEAL)
        for sh, hand in ((sh_n, v3((4.4, 44.0 + y, 9.6))), (sh_f, v3((4.0, 45.0 + y, -9.0)))):
            flow(m, [sh, (sh + hand) / 2 + v3((0.6, -1.0, 0)), hand], [1.5, 1.2, 0.9], SHROUD)
            flow(m, [hand, hand + v3((1.2, 0.4, 0)), hand + v3((2.6, 0.2, 0))], [0.7, 0.5, 0.15], PALE)
    else:
        hand = v3((5.2, 34.4 + y, 0))
        for sh in (sh_n, sh_f):
            flow(m, [sh, (sh + hand) / 2 + v3((0.6, -1.6, 0)), hand + v3((-0.4, 0, sh[2] * 0.15))], [1.4, 1.2, 0.95], SHROUD)
        m.ell(hand + (0.4, 0.2, 0), (1.2, 1.0, 1.3), PALE)
    return m


def iron_crown(m, top, mt=RUST):
    for k in range(7):
        a = np.radians(k * 51)
        b = v3((0.4 + 2.6 * np.cos(a), top + 0.4, 2.6 * np.sin(a)))
        m.cyl(b, b + v3((0.2 * np.cos(a), 2.6 + (k % 2) * 1.2, 0.2 * np.sin(a))), 0.5, mt, r1=0.05, seg=8)


def kurgannik(pose):
    """A barrow-wight: a dead lord in black iron and rusted mail, a helm with a crown of spikes and teal fire in its
    slit, grave rags off his hips, a great notched sword — its point by his foot at ease, dragged as he walks, cut
    down in one line."""
    glow = eye(pose, TEAL)

    def upper(up, pose):
        up.ell((0, 25.8, 0), (3.8, 3.0, 4.2), MAIL)
        tbox(up, (0.2, 20.8, 0), (8.8, 9.2), (6.4, 7.6), 9.4, MAIL)
        plate_chest(up, plate=GRAVEIRON, belt=LEATHER)
        for k in range(5):
            up.ell((1.6 + (k % 2) * 1.6, 29.0 + k * 2.2, (k % 3 - 1) * 2.0), (1.1, 0.9, 1.0), RUST)
        for k in range(9):                                                              # the grave rags
            a = np.radians(-150 + k * 20)
            top = v3((0.4 + 3.8 * np.cos(a), 26.6, 4.2 * np.sin(a)))
            flow(up, [top, top + v3((-0.6, -5.0, 0)), top + v3((-1.0, -8.6 - (k % 3) * 2.0, 0))], [1.1, 0.8, 0.12], SHROUD, n=3)
        pauldrons(up, plate=GRAVEIRON, k=1.1)
        up.cyl((0.2, 38.6, 0), (0.4, 41.6, 0), 2.2, MAIL, seg=14)
        up.cyl((0.4, 41.0, 0), (0.4, 47.0, 0), 3.0, GRAVEIRON, seg=16)
        up.ell((0.4, 47.0, 0), (3.0, 1.0, 3.0), GRAVEIRON)
        up.box((3.2, 44.8, 0), (0.8, 0.9, 5.0), VOID)
        for z in (1.0, -1.0):
            up.ell((3.5, 44.8, z), (0.3, 0.35, 0.6), glow)
        iron_crown(up, 47.4)
        if pose == "dead":
            limp(up, plate_arm, plate=GRAVEIRON, hand=GRAVEIRON)
            return
        if pose == "idle":
            hilt, tip = (5.6, 20.6, 3.6), (9.4, 0.6, 4.2)
            reach(plate_arm, up, SH_N, (5.5, 21.8, 3.6), out=(0, -0.4, 2.2), plate=GRAVEIRON, hand=GRAVEIRON)
            plate_arm(up, SH_F, (-0.8, 31.6, -6.0), (0.2, 25.8, -6.6), plate=GRAVEIRON, hand=GRAVEIRON, grip=False)
        elif pose == "attack":
            hilt, tip = (11.0, 31.4, 1.6), (30.0, 21.0, 1.6)
            reach(plate_arm, up, SH_N, (10.1, 31.9, 2.6), out=(0, 0.4, 1.4), plate=GRAVEIRON, hand=GRAVEIRON)
            reach(plate_arm, up, SH_F, (8.7, 32.6, 0.6), out=(0, 0.2, -1.6), plate=GRAVEIRON, hand=GRAVEIRON)
        else:
            hilt, tip = (3.0, 24.6, 5.4), (-16.0, 2.0, 6.4)
            reach(plate_arm, up, SH_N, (3.8, 25.4, 5.4), out=(0, -0.6, 2.0), plate=GRAVEIRON, hand=GRAVEIRON)
            plate_arm(up, SH_F, (1.8, 31.8, -6.0), (3.8, 27.0, -6.4), plate=GRAVEIRON, hand=GRAVEIRON, grip=False)
        greatsword(up, hilt, tip, blade=RUSTSTEEL, guard=RUST)
        d = unit(v3(tip) - v3(hilt))
        R = along(hilt, tip)
        for f in (0.3, 0.55, 0.78):                                                     # the notches
            up.box(v3(hilt) + d * np.linalg.norm(v3(tip) - v3(hilt)) * f + R @ np.array((0, 0.9, 0)), (0.9, 0.8, 0.8), VOID, R=R)
    m = man(pose, lambda m, leg, near: plate_leg(m, leg, near, GRAVEIRON, GRAVEIRON), upper, scale=1.15)
    if pose == "dead":
        m.dropped = Model()
        greatsword(m.dropped, (-4.0, 0.6, 12.0), (-32.0, 0.6, 13.0), blade=RUSTSTEEL, guard=RUST)
    return m


def skull_staff(m, butt, top, fire):
    butt, top = v3(butt), v3(top)
    d = unit(top - butt)
    side = np.cross(d, (0, 0, 1.0))
    flow(m, [butt, on(butt, top, 0.35) + side * 0.4, on(butt, top, 0.7) - side * 0.4, top], [0.55, 0.6, 0.55, 0.7], WOOD)
    sk = top + d * 1.6
    skull(m, sk, VOID if fire is VOID else fire, jaw=-8, k=0.55)
    if fire is not VOID:
        for k, (dx, dy) in enumerate(((0, 2.4), (-0.8, 3.6), (0.6, 4.4), (0, 5.6))):
            ball(m, sk + v3((dx, dy, 0)), 1.0 - k * 0.2, fire)


def nekromant(pose):
    """The Necromancer: gaunt, a black robe stitched with teal, a high collar, a staff crowned with a skull that burns
    teal. At ease he leans on the staff with one hand turned up; to raise the dead he lifts it high, the fire flaring,
    the other hand thrust out."""
    glow = eye(pose, TEAL)

    def upper(up, pose):
        robe_skirt(up, NROBE, pose, hem=6.2)
        tbox(up, (0, 32.6, 0), (6.0, 6.8), (7.8, 8.6), 13.0, NROBE)
        up.ell((0.8, 33.6, 0), (3.2, 4.6, 3.8), NROBE)
        for k in range(6):
            ball(up, (3.6, 28.0 + k * 2.2, 0), 0.32, glow)
        tbox(up, (-1.4, 43.6, 0), (2.0, 8.4), (1.0, 11.0), 9.0, NROBE, R=rot_z(np.radians(-10)))   # the high collar
        up.cyl((0.2, 38.6, 0), (0.6, 42.0, 0), 1.3, PALE, seg=12)
        up.ell((0.8, 44.4, 0), (2.3, 3.0, 2.2), PALE)
        up.ell((0.0, 45.4, 0), (2.7, 3.0, 2.6), NROBE)                                   # the hood over the brow
        for z in (0.9, -0.9):
            up.ell((2.6, 44.6, z), (0.4, 0.4, 0.3), glow)
        up.ell((2.4, 42.6, 0), (0.6, 0.3, 0.9), VOID)
        sleeve = dict(cloth=NROBE, hand=PALE, cuff=NROBE)
        if pose == "dead":
            limp(up, cloth_arm, **sleeve)
            return
        fire = TEAL
        if pose == "attack":
            butt, top = (-1.0, 37.0, -5.6), (6.0, 62.0, -5.6)
            reach(cloth_arm, up, SH_F, on(butt, top, 0.42), out=(0, 1.0, -1.6), **sleeve)
            cloth_arm(up, SH_N, (5.0, 37.6, 5.4), (10.0, 35.4, 5.6), grip=False, **sleeve)
        elif pose == "idle":
            butt, top = (8.4, 0.4, -4.8), (7.6, 50.0, -4.8)
            reach(cloth_arm, up, SH_F, on(butt, top, 0.72), out=(0, -2.4, -1.6), **sleeve)
            cloth_arm(up, SH_N, (2.6, 31.4, 6.0), (6.2, 33.4, 6.4), grip=False, **sleeve)
        else:
            lean = 1.6 if pose == "walk0" else -0.6
            butt, top = (9.0 + lean, 0.6, -4.8), (6.4 + lean * 0.5, 50.0, -4.8)
            reach(cloth_arm, up, SH_F, on(butt, top, 0.7), out=(0, -2.4, -1.6), **sleeve)
            cloth_arm(up, SH_N, (1.0, 31.6, 5.6), (2.4, 25.8, 6.0), grip=False, **sleeve)
        skull_staff(up, butt, top, fire)
    m = man(pose, lambda m, leg, near: cloth_leg(m, leg, near, NROBE, NROBE), upper, scale=1.2, stride={"attack": "walk0"})
    if pose == "dead":
        m.dropped = Model()
        skull_staff(m.dropped, (-36.0, 0.6, 10.0), (4.0, 0.6, 12.0), VOID)
    return m


# ---- the Thicket: beasts on four legs --------------------------------------------------------------------------

# a wolf's legs in each pose, near and far: the foreleg's (elbow, wrist, pastern, toe), the hind leg's (stifle, hock,
# foot, toe); the forelegs hang from (6.6, 15.2), the hind from (-7.6, 16.4). Other beasts stretch them (kx, ky).
# idle — a pointing stance, the near forepaw folded; attack — the flying leap; walk0/1 — a trot, a diagonal pair up
QF = {
    "stand": ([(3.4, 9.6), (4.2, 3.4), (5.0, 1.2), (6.6, 0.4)], [(6.6, 9.6), (7.4, 3.4), (8.2, 1.2), (9.8, 0.4)]),
    "idle": ([(5.8, 10.8), (8.6, 9.4), (8.4, 6.4), (7.8, 4.8)], [(5.4, 9.6), (6.0, 3.4), (6.8, 1.2), (8.4, 0.4)]),
    "attack": ([(9.4, 11.4), (13.8, 9.2), (16.2, 8.6), (17.8, 8.0)], [(8.8, 10.6), (12.0, 6.6), (13.6, 4.8), (15.0, 4.0)]),
    "walk0": ([(5.6, 9.8), (8.8, 6.4), (9.8, 4.4), (11.0, 3.6)], [(4.2, 9.6), (3.4, 3.4), (3.8, 1.2), (5.4, 0.4)]),
    "walk1": ([(4.2, 9.6), (3.4, 3.4), (3.8, 1.2), (5.4, 0.4)], [(5.6, 9.8), (8.8, 6.4), (9.8, 4.4), (11.0, 3.6)]),
}
QH = {
    "stand": ([(-6.2, 9.8), (-12.0, 5.6), (-11.0, 1.2), (-9.4, 0.4)], [(-3.4, 9.8), (-9.2, 5.6), (-8.2, 1.2), (-6.6, 0.4)]),
    "idle": ([(-6.0, 9.8), (-12.4, 5.4), (-11.6, 1.2), (-10.0, 0.4)], [(-3.6, 9.8), (-9.0, 5.8), (-8.0, 1.2), (-6.4, 0.4)]),
    "attack": ([(-9.6, 10.8), (-15.6, 9.0), (-19.0, 7.2), (-20.6, 6.6)], [(-8.8, 10.0), (-13.4, 5.4), (-15.0, 2.0), (-13.8, 0.6)]),
    "walk0": ([(-6.6, 9.8), (-12.8, 5.2), (-12.4, 1.2), (-10.8, 0.4)], [(-4.0, 9.4), (-8.6, 6.4), (-6.8, 3.4), (-5.4, 2.8)]),
    "walk1": ([(-4.0, 9.4), (-8.6, 6.4), (-6.8, 3.4), (-5.4, 2.8)], [(-6.6, 9.8), (-12.8, 5.2), (-12.4, 1.2), (-10.8, 0.4)]),
}
LEAP = (-3.0, 0.8)          # the leap: the body pitched (degrees) and lifted


def quad_legs(m, pose, near, far, kx=1.0, ky=1.0, r=1.0, foot="paw", z=3.0, front=(6.6, 15.2), hind=(-7.6, 16.4), legs="fh"):
    """Four slender legs from the tables, stretched by (kx, ky), thickened by r; `foot` a paw or a hoof."""
    pz = "stand" if pose == "dead" else pose
    P = lambda p, zz: v3((p[0] * kx, p[1] * ky, zz))
    for side, mt, zz in ((1, far, -z), (0, near, z)):
        if "f" in legs:
            e, w, pa, t = [P(p, zz) for p in QF[pz][side]]
            top = P(front, zz * 0.9)
            flow(m, [top, e, w, pa, t], [2.6 * r, 1.3 * r, 0.62 * r, 0.55 * r, 0.42 * r], mt)
            paw_or_hoof(m, pa, t, mt, foot, r)
        if "h" in legs:
            st, hk, ft, t = [P(p, zz) for p in QH[pz][side]]
            top = P(hind, zz * 0.9)
            flow(m, [top, st, hk, ft, t], [3.4 * r, 1.4 * r, 0.65 * r, 0.55 * r, 0.42 * r], mt)
            paw_or_hoof(m, ft, t, mt, foot, r)


def paw_or_hoof(m, a, t, mt, foot, r):
    if foot == "hoof":
        m.cyl(t - unit(t - a) * 0.4, t + unit(t - a) * 1.2, 0.75 * r, NOSE, r1=0.95 * r, seg=10)
        return
    R = along(a, t) @ rot_z(np.radians(30))
    m.ell(t + v3((-0.4, 0, 0)), (1.3 * r, 0.65 * r, 0.95 * r), mt, R=R)
    if foot == "claw":
        for dz in (-0.7, 0.0, 0.7):
            q = t + v3((0.6 * r, -0.1, dz * r))
            m.cyl(q, q + v3((1.4 * r, -0.6 * r, 0)), 0.3 * r, CLAW, r1=0.04, seg=6)


def wolf_head(m, H, ang, ear_back=0.0, glow=AMBER, jaw=0.0):
    H, R = v3(H), rot_z(np.radians(ang))
    m.ell(H, (3.6, 3.1, 2.9), FUR)
    m.cyl(H + R @ np.array((1.8, -0.6, 0)), H + R @ np.array((7.2, -1.6, 0)), 1.9, FUR, r1=1.0, seg=14)
    m.ell(H + R @ np.array((7.4, -1.5, 0)), (1.0, 0.9, 0.9), NOSE)
    J = R @ rot_z(np.radians(-jaw))
    m.cyl(H + R @ np.array((1.6, -2.1, 0)), H + R @ np.array((1.6, -2.1, 0)) + J @ np.array((4.6, -0.5, 0)), 1.2, FUR_L, r1=0.6, seg=10)
    if jaw:
        m.ell(H + R @ np.array((4.4, -2.0, 0)) + J @ np.array((0.4, 0.4, 0)), (2.4, 0.7, 1.0), MOUTH, R=R)
        for x in (2.6, 4.2, 5.8):
            m.cyl(H + R @ np.array((x, -1.8, 0.8)), H + R @ np.array((x + 0.1, -2.9, 0.8)), 0.3, TUSK, r1=0.05, seg=6)
    for z in (1.5, -1.5):
        e0 = H + np.array((-1.2, 2.2, z * 1.1))
        e1 = e0 + rot_z(np.radians(ear_back)) @ np.array((-0.8, 3.8, z * 0.15))
        m.cyl(e0, e1, 1.3, FUR if z > 0 else FUR_F, r1=0.15, seg=10)
        m.ell(H + R @ np.array((2.3, 0.7, z * 0.8)), (0.75, 0.48, 0.4), glow)


WOLF_POSE = {   # neck, head, muzzle angle, ears laid back, jaw open, tail
    "stand": ([(8.4, 18.0), (11.0, 20.6), (12.8, 22.0)], (14.4, 22.6), -10, 10, 0,
              [(-10.8, 18.2), (-15.0, 17.6), (-19.0, 15.0), (-21.0, 11.6), (-21.6, 8.6)]),
    "idle": ([(8.4, 18.4), (10.8, 22.0), (12.6, 24.0)], (14.2, 24.8), -6, 0, 0,
             [(-10.8, 18.4), (-15.6, 19.0), (-20.0, 19.4), (-23.0, 19.8), (-25.0, 20.4)]),
    "attack": ([(8.4, 18.0), (11.4, 19.8), (13.8, 20.6)], (15.6, 20.8), -12, 45, 26,
               [(-10.8, 18.2), (-15.6, 19.0), (-20.6, 18.8), (-24.4, 17.8), (-27.0, 16.6)]),
    "walk": ([(8.4, 18.0), (11.2, 20.2), (13.2, 21.2)], (14.8, 21.6), -12, 20, 0,
             [(-10.8, 18.2), (-15.4, 18.0), (-19.6, 16.4), (-22.0, 13.6), (-23.0, 10.8)]),
}


def volk(pose):
    """A wolf: lean, long-legged and grey, a pale belly and ruff, a dark saddle, amber eyes; it stands pointing, one
    forepaw folded, trots with a diagonal pair up, and springs in a flying leap, jaws open."""
    m = Model()
    neck, head, ang, ears, jaw, tail = WOLF_POSE["walk" if pose.startswith("walk") else ("stand" if pose == "dead" else pose)]
    P = lambda pts: [v3((x, y, 0)) for x, y in pts]
    m.ell((5.4, 15.4, 0), (6.0, 5.4, 3.4), FUR)                  # a deep, narrow chest
    m.ell((-1.0, 16.6, 0), (5.6, 3.0, 2.6), FUR)                 # the tucked waist
    m.ell((-6.8, 16.2, 0), (4.6, 4.4, 3.2), FUR)                 # the haunch
    flow(m, P([(-10.0, 19.6), (-4.0, 19.6), (1.0, 19.8), (6.4, 20.2)]), [1.4, 1.6, 1.8, 1.6], FUR_D)
    m.ell((3.8, 11.4, 0), (4.4, 1.8, 2.2), FUR_L)
    flow(m, P(neck), [3.6, 3.0, 2.5], FUR)
    m.ell(v3((neck[1][0], neck[1][1], 0)) + (0.6, -1.6, 0), (2.4, 3.0, 3.0), FUR_L)
    wolf_head(m, (head[0], head[1], 0), ang, ears, eye(pose, AMBER), jaw)
    flow(m, P(tail), [2.0, 2.0, 1.6, 1.0, 0.3], FUR)
    m.ell(v3(((tail[-1][0] + tail[-2][0]) / 2, (tail[-1][1] + tail[-2][1]) / 2, 0)), (1.3, 1.3, 1.2), FUR_L)
    quad_legs(m, pose, FUR, FUR_F)
    if pose == "attack":
        out = Model()
        merge(out, m, rot_z(np.radians(LEAP[0])), (0, LEAP[1], 0), (0, 12, 0))
        return out
    return m


def vepr(pose):
    """A boar: a dark heavy wedge on thin quick legs, a mane of bristles along the spine, a long snout, curved tusks,
    a red eye; at ease it paws the ground, it charges head down."""
    m = Model()
    down = {"idle": -8, "attack": -16, "walk0": -4, "walk1": -4, "dead": 0}[pose]
    m.ell((4.0, 13.8, 0), (7.2, 6.4, 4.6), BOAR)                 # the shoulders, high
    m.ell((-6.2, 12.8, 0), (5.8, 5.2, 4.2), BOAR)
    m.ell((0.0, 9.6, 0), (7.4, 2.8, 3.2), BOAR)
    for k in range(10):                                           # the mane
        x = -9.0 + k * 1.8
        y = 17.6 + 2.4 * np.exp(-((x - 3.0) / 6.0) ** 2)
        m.cyl((x, y - 1.2, 0), (x - 1.6, y + 3.0 + (k % 2) * 1.0, 0), 1.0, BRISTLE, r1=0.1, seg=8)
    H = Model()
    H.ell((12.4, 13.4, 0), (4.8, 4.4, 3.9), BOAR)
    H.cyl((14.6, 12.4, 0), (21.0, 10.6, 0), 2.5, BOAR, r1=1.9, seg=14)
    H.ell((21.2, 10.6, 0), (0.6, 1.9, 2.0), BEAK)
    for z in (1.0, -1.0):
        flow(H, [(18.6, 9.6, z * 1.8), (19.8, 11.0, z * 2.9), (19.2, 13.4, z * 3.3)], [0.8, 0.55, 0.12], TUSK, n=3)
        H.cyl((10.6, 16.6, z * 1.6), (9.0, 20.2, z * 2.2), 1.6, BOAR, r1=0.2, seg=10)
        H.ell((15.4, 14.8, z * 1.6), (0.65, 0.55, 0.45), eye(pose, EYE_RED))
    merge(m, H, rot_z(np.radians(down)), (0, 0, 0), (9.0, 13.0, 0))
    flow(m, [(-11.6, 14.0, 0), (-13.0, 12.4, 0), (-13.4, 9.6, 0)], [0.5, 0.4, 0.2], BOAR, n=3)
    m.ell((-13.4, 9.0, 0), (0.7, 1.2, 0.7), BRISTLE)
    quad_legs(m, "walk0" if pose == "attack" else pose, BOAR, BOAR_F, kx=1.05, ky=0.8, r=0.9, foot="hoof", z=3.4)
    if pose == "attack":
        out = Model()
        merge(out, m, rot_z(np.radians(-7)), (0, 0.4, 0), (0, 10, 0))
        return out.scaled(BOAR_K)
    return m.scaled(BOAR_K)


# a body's drawn size follows its size and its footprint in the battle (units.ron; sim footprint: up to size 4 one cell,
# 5 two, 6 three): a man of size 3 about 49 pixels tall, size 4 (the Master, the barrow-wight) and the Necromancer a
# little taller in their one cell; the bear (5) fills two cells, the Master of the Thicket (6) three; the boar (3) a
# cell wide, heavier than a wolf (2, two to a cell)
BEAR_K, BOAR_K = 2.2, 1.45


def bear_head(m, H, glow, up=0):
    H, R = v3(H), rot_z(np.radians(up))
    m.ell(H, (4.4, 4.0, 3.8), BEAR)
    m.cyl(H + R @ np.array((2.6, -0.8, 0)), H + R @ np.array((6.6, -1.4, 0)), 2.3, BEAR, r1=1.7, seg=14)
    m.ell(H + R @ np.array((6.8, -1.2, 0)), (1.1, 1.0, 1.2), NOSE)
    for z in (2.4, -2.4):
        m.ell(H + R @ np.array((-1.2, 3.6, z)), (1.4, 1.4, 0.8), BEAR)
        m.ell(H + R @ np.array((2.8, 1.0, z * 0.6)), (0.5, 0.45, 0.35), glow)


def medved(pose):
    """A bear: a mountain of brown fur on long heavy legs, a hump over the shoulders, a big head; in the attack it rears
    on its hind legs and the forepaws come up, claws out."""
    m = Model()
    glow = eye(pose, EYE_RED)
    if pose == "attack":
        quad_legs(m, "stand", BEAR, BEAR_F, kx=1.2, ky=1.05, r=1.9, foot="claw", z=4.2, legs="h")
        fore = Model()
        fore.ell((3.0, 17.0, 0), (9.0, 7.4, 5.6), BEAR)
        fore.ell((5.0, 22.6, 0), (4.6, 3.0, 4.0), BEAR)
        bear_head(fore, (15.2, 19.2, 0), glow, up=-20)
        for zz, mt, reach_ in ((4.4, BEAR, 1.0), (-4.4, BEAR_F, 0.7)):
            sh = v3((7.0, 16.0, zz))
            el = v3((11.0, 10.4 + 2.0 * reach_, zz))
            wr = v3((15.6 + 2.0 * reach_, 8.0 + 2.6 * reach_, zz))
            flow(fore, [sh, el, wr], [4.4, 2.6, 1.8], mt)
            fore.ell(wr + v3((1.2, 0, 0)), (2.0, 1.4, 1.8), mt)
            for dz in (-1.2, 0.0, 1.2):
                q = wr + v3((2.6, -0.4, dz))
                fore.cyl(q, q + v3((2.0, -1.4, 0)), 0.42, CLAW, r1=0.05, seg=6)
        merge(m, fore, rot_z(np.radians(58)), (0, 1.0, 0), (-8.0, 15.0, 0))
        m.ell((-8.0, 15.4, 0), (6.8, 6.8, 5.4), BEAR)
        return m.scaled(BEAR_K)
    m.ell((3.0, 17.0, 0), (9.0, 7.4, 5.6), BEAR)
    m.ell((5.0, 22.6, 0), (4.6, 3.0, 4.0), BEAR)                  # the hump
    m.ell((-8.0, 16.0, 0), (6.8, 6.8, 5.4), BEAR)
    m.ell((0.0, 11.4, 0), (8.0, 3.0, 4.0), BEAR)
    lift = {"idle": 4, "walk0": -6, "walk1": -2, "dead": 0}[pose]
    bear_head(m, (15.6, 18.2, 0), glow, up=lift)
    quad_legs(m, "stand" if pose == "idle" else pose, BEAR, BEAR_F, kx=1.2, ky=1.05, r=1.9, foot="claw", z=4.2)
    return m.scaled(BEAR_K)


def crow_wing(m, sh, wrist, tip, mt):
    """A wing: a thin arm from the shoulder through the wrist to the tip, long feathers trailing straight back from it."""
    sh, wrist, tip = v3(sh), v3(wrist), v3(tip)
    flow(m, [sh, wrist, tip], [1.0, 0.7, 0.25], mt, n=3)
    span = unit(tip - sh)
    back = v3((-1.0, -0.1, 0))
    trail = unit(back - span * float(np.dot(back, span)))            # back, across the wing
    n = unit(np.cross(span, trail))
    for t in np.linspace(0.08, 1.0, 8):
        p = on(sh, wrist, t * 2) if t < 0.5 else on(wrist, tip, (t - 0.5) * 2)
        L = 4.6 - 1.4 * t if t < 0.75 else 3.6 + 3.0 * (t - 0.75)
        d = unit(trail + span * (0.9 * max(0.0, t - 0.55)))          # the primaries sweep out
        Rf = np.column_stack([d, n, np.cross(d, n)])
        m.ell(p + d * L * 0.75, (L, 0.32, 1.25), mt, R=Rf)


def voronyo(pose):
    """A crow: black with a grey-blue sheen, a hooked beak, amber eye; it glides, beats its wings up and down as it
    flies, and in the attack it dives beak first, the wings swept back."""
    body = Model()
    body.ell((0, 0, 0), (5.4, 2.9, 2.8), CROW)
    body.ell((5.2, 1.6, 0), (2.5, 2.3, 2.2), CROW)
    body.cyl((6.8, 1.3, 0), (10.4, 0.2, 0), 1.0, BEAK, r1=0.12, seg=10)
    body.ell((6.3, 2.3, 0.0), (0.55, 0.5, 1.7), eye(pose, AMBER))
    for dz in (-1.2, 0.0, 1.2):                                     # the tail's fan
        body.ell((-7.2, -0.3, dz), (3.8, 0.3, 1.35), CROW, R=rot_y(np.radians(dz * 12)))
    for z in (0.9, -0.9):
        body.cyl((0.6, -2.4, z), (-0.8, -4.2, z), 0.3, BEAK, seg=6)
    wings = {   # (wrist, tip) of the near wing; the far one mirrored in z
        "idle": ((-0.2, 3.0, 6.0), (-2.4, 4.2, 11.0)),
        "walk0": ((-0.6, 6.6, 3.4), (-3.2, 12.4, 5.2)),
        "walk1": ((-0.2, -3.8, 3.8), (-2.2, -8.8, 5.6)),
        "attack": ((-3.4, 2.6, 3.0), (-9.6, 3.6, 4.0)),
        "dead": ((0.4, 0.6, 5.6), (-1.6, 0.4, 10.0)),
    }[pose]
    for zs, mt in ((-1, CROW_F), (1, CROW)):
        w, t = wings
        crow_wing(body, (0.8, 1.4, 1.9 * zs), (w[0], w[1], w[2] * zs), (t[0], t[1], t[2] * zs), mt)
    m = Model()
    pitch = -35 if pose == "attack" else (4 if pose != "dead" else 0)
    hover = {"idle": 14.0, "walk0": 12.0, "walk1": 16.0, "attack": 11.0, "dead": 0.0}[pose]
    merge(m, body, rot_z(np.radians(pitch)), (0, hover, 0), (0, 0, 0))
    return m.scaled(1.2)


def khozyain(pose):
    """The Master of the Thicket: an old thing of the deep woods — a body of bark on a stag's long legs, moss hanging off
    its back, a skull of bleached wood under great branching antlers, amber eyes; it walks on four, and in the attack it
    rears and swings a root-clawed arm."""
    glow = eye(pose, AMBER)
    up = Model()
    up.ell((2.0, 22.0, 0), (11.6, 6.2, 5.6), BARK)
    up.ell((7.6, 23.6, 0), (5.4, 6.0, 5.2), BARK)
    for k in range(9):                                            # the bark's plates
        a = np.radians(k * 40)
        up.ell((-6.0 + k * 1.9, 22.0 + 4.6 * np.sin(a) * 0.6, 4.6 * np.cos(a) * 0.9), (1.8, 1.2, 1.0), BARK_F)
    up.ell((0.4, 27.0, 0), (10.6, 2.2, 5.0), MOSS)                # moss over the back, hanging in strands
    for k in range(11):
        x = -8.6 + k * 1.8
        zz = (5.0 if k % 2 else -5.0) * 0.9
        flow(up, [(x, 26.4, zz), (x - 0.4, 22.0, zz * 1.05), (x - 0.8, 18.4 - (k % 3) * 1.6, zz * 1.05)], [0.9, 0.7, 0.15], MOSS, n=3)
    flow(up, [(10.4, 25.0, 0), (13.6, 29.4, 0), (16.0, 32.4, 0)], [3.8, 3.0, 2.4], BARK)
    H = v3((18.0, 33.4, 0))
    up.ell(H, (3.6, 2.8, 2.6), BONE)
    up.cyl(H + (1.8, -0.4, 0), H + (7.4, -2.8, 0), 1.9, BONE, r1=1.0, seg=14)
    for z in (1.3, -1.3):
        up.ell(H + (1.8, 0.4, z), (0.9, 0.8, 0.6), VOID)
        up.ell(H + (2.3, 0.4, z), (0.45, 0.4, 0.3), glow)
    for zs in (1, -1):                                            # the antlers
        beam = [H + v3((-1.6, 2.0, 1.4 * zs)), H + v3((-3.4, 7.4, 3.0 * zs)), H + v3((-6.4, 13.6, 4.6 * zs)), H + v3((-9.6, 18.0, 5.6 * zs))]
        flow(up, beam, [0.9, 0.75, 0.55, 0.2], BONE)
        for (i, d, L) in ((1, (2.4, 3.6, 0.4), 4.6), (2, (1.4, 4.4, 0.6), 5.0), (2, (-2.6, 3.0, 0.8), 3.6), (3, (-1.6, 3.4, 0.4), 3.0)):
            p0 = beam[i]
            flow(up, [p0, p0 + unit(d) * L * 0.6 + v3((0, 0, 0.3 * zs)), p0 + unit(d) * L + v3((0, 0.4, 0.6 * zs))], [0.55, 0.4, 0.12], BONE, n=3)
    flow(up, [(-9.4, 24.0, 0), (-12.4, 22.8, 0), (-13.6, 20.6, 0)], [1.4, 1.0, 0.3], BARK, n=3)
    m = Model()
    K_ = dict(kx=1.25, ky=1.4, r=1.2, foot="hoof", z=4.2, front=(6.6, 15.2), hind=(-7.6, 16.4))
    if pose == "attack":
        quad_legs(m, "stand", BARK, BARK_F, legs="h", **K_)
        arm = Model()
        sh = v3((8.0, 20.0, 4.6))
        el, wr = v3((14.4, 15.4, 5.4)), v3((22.4, 14.0, 5.6))
        flow(arm, [sh, el, wr], [3.4, 2.0, 1.4], BARK)
        for k, d in enumerate(((1.0, -0.4, 0.0), (0.8, -0.9, 0.4), (0.4, -1.0, -0.4))):     # the root claws
            flow(arm, [wr, wr + v3(d) * 2.4 + v3((0.4, 0.2, 0)), wr + v3(d) * 4.6], [0.7, 0.45, 0.1], BARK_F, n=3)
        flow(arm, [(8.0, 20.0, -4.6), (11.6, 13.6, -4.8), (13.0, 8.4, -4.8)], [3.0, 1.8, 1.0], BARK_F)
        merge(up, arm)
        merge(m, up, rot_z(np.radians(24)), (0, 0.6, 0), (-8.0, 17.0, 0))
        return m.scaled(2.4)
    quad_legs(m, pose, BARK, BARK_F, **K_)
    merge(m, up)
    return m.scaled(2.4)


# ---- the table ----------------------------------------------------------------------------------------------------

# key: (the name the game draws it by, the builder, its faction, the materials a variant swaps)
DRAW = {
    "shchitonosets": ("Щитоносец", shchitonosets, "order", {1: {"plume": GOLD}, 2: {"plume": ROBE}, 3: {"plume": STEEL}}),
    "pikiner": ("Пикинёр", pikiner, "order", {}),
    "arbaletchik": ("Арбалетчик", arbaletchik, "order", {1: {"hood": LEATHER}, 3: {"hood": ROBE}}),
    "kapellan": ("Капеллан", kapellan, "order", {}),
    "magistr": ("Магистр", magistr, "order", {}),
    "skelet": ("Скелет", skelet, "graveyard", {}),
    "upyr": ("Упырь", upyr, "graveyard", {}),
    "plakalshchitsa": ("Плакальщица", plakalshchitsa, "graveyard", {}),
    "kurgannik": ("Курганник", kurgannik, "graveyard", {}),
    "nekromant": ("Некромант", nekromant, "graveyard", {}),
    "volk": ("Волк", volk, "thicket", {}),
    "vepr": ("Вепрь", vepr, "thicket", {}),
    "medved": ("Медведь", medved, "thicket", {}),
    "voronyo": ("Вороньё", voronyo, "thicket", {}),
    "khozyain": ("Хозяин чащи", khozyain, "thicket", {}),
}
FALLS_BACK = {"shchitonosets", "pikiner", "arbaletchik", "kapellan", "magistr", "skelet", "upyr", "kurgannik", "nekromant"}
SLUMPS = {"plakalshchitsa"}


def bake_into(save):
    """Every body of the world, four variants, every pose: `<Name>_<v>_<pose>` (the game draws a body of the world by its
    name, a variant by its place in the army)."""
    import shutil
    if shutil.which("blender") is None:
        print("world_enemies: no Blender on the PATH — the enemies' sprites baked before are kept")
        return 0
    n = 0
    for key, (name, *_rest) in DRAW.items():
        for pose in POSES:
            for v in range(4):
                save(f"{name}_{v}_{pose}", *sprite(key, pose, v))
                n += 1
        # the card's portrait: the same body at ease, rendered larger (more of its detail, not its pixels doubled)
        save(f"portrait/{name}", *sprite(key, "idle", 0, portrait_z(key)))
        n += 1
    return n


def sheet(path, keys=None, X=3):
    """Every body: its five poses and three more variants, ×X; and a pack of three on the field's ground."""
    from PIL import ImageDraw, ImageFont
    font = ImageFont.truetype(os.path.join(HERE, "fonts", "PTSerif-Regular.ttf"), 16)
    ground = Image.open(os.path.join(HERE, "..", "..", "game", "assets", "ground.png")).convert("RGBA")
    keys = keys or list(DRAW)
    rows = []
    for key in keys:
        cells = [sprite(key, p, 0) for p in POSES] + [sprite(key, "idle", v) for v in (1, 2, 3)]
        top = max(c[2] for c in cells)
        bot = max(c[0].shape[0] - c[2] for c in cells)
        ims = []
        for rgba, ox, oy in cells:
            im = Image.new("RGBA", (rgba.shape[1] + 8, top + bot + 8), (42, 36, 50, 255))
            im.alpha_composite(Image.fromarray(rgba, "RGBA"), (4, top - oy + 4))
            ims.append(im.resize((im.width * X, im.height * X), Image.NEAREST))
        # three of them on the field's ground, at the game's own size ×2
        pw = max(c[0].shape[1] for c in cells[:1]) * 3 + 20
        ph = top + bot + 16
        patch = ground.crop((300, 200, 300 + pw, 200 + ph)).copy()
        for v, dx in ((1, 6), (0, pw // 3 + 2), (2, 2 * pw // 3 - 2)):
            rgba, ox, oy = sprite(key, "idle", v)
            patch.alpha_composite(Image.fromarray(rgba, "RGBA"), (dx, top - oy + 8))
        ims.append(patch.resize((pw * 2, ph * 2), Image.NEAREST))
        w = sum(i.width for i in ims) + 6 * len(ims) + 10
        h = max(i.height for i in ims) + 34
        row = Image.new("RGBA", (w, h), (30, 26, 36, 255))
        ImageDraw.Draw(row).text((10, 6), f"{DRAW[key][0]} — {', '.join(POSES)}, варианты 1–3; трое на земле поля", fill=(230, 230, 230, 255), font=font)
        x = 6
        for im in ims:
            row.alpha_composite(im, (x, 30))
            x += im.width + 6
        rows.append(row)
    W = max(r.width for r in rows)
    out = Image.new("RGBA", (W, sum(r.height for r in rows)), (30, 26, 36, 255))
    y = 0
    for r in rows:
        out.alpha_composite(r, (0, y))
        y += r.height
    out.save(path)
    return path


def bake():
    dst = os.path.join(HERE, "..", "..", "game", "assets")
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
        print(sheet(out("world_enemies.png" if keys is None else "world_enemies_part.png"), keys))
