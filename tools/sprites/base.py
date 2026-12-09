"""The defense's base on the field (DEFENSE.md, «База и постройки»): the cores — the Foundry's Литейня, the swarm's
Улей — and every building of either class, the leaders' own among them, at levels I–III, and the ruins a fallen one
leaves. Built in 3D like the golems (r3d, the same light and rim), each on its own ground — a building of 2×2 cells,
a core of 3×3 — facing the enemy (+x, to the right).

The Foundry's buildings are «големы, только без ног» (DEFENSE.md): iron, brass, brick and fire; a level is what they
are made of, as the Architect's (I — logs and rusty iron, II — stone and bronze, III — riveted plate, spikes, a rune).
The swarm's are grown, not built: chitin, membrane, sacs and veins in the swarm's colours; a level is how much they
have grown — bigger, more plates and spikes, at III its glow.

    python3 tools/sprites/base.py [keys…]   -> out/base_check.png (each at I, II, III and its ruin)
    bake(manifest)                          -> game/assets/sprites/base/<key>_<1..3>.png and the ruins:
                                               base/liteynya_ruin, base/uley_ruin (a core's), base/foundry_ruin,
                                               base/swarm_ruin (any other building's)

The game draws a building by its key (`Record::buildings`, render.rs), not by its body's name: the building Горн and
the golem Горн share a name.
"""
import os
import numpy as np
from kit import *
from r3d import Mat, render, rot_y, rot_z, rot_x, I3
from golem6 import M_IRON, M_DIRON, M_STEEL, M_RUST, M_HOLE, M_BRONZE, spike, tbox, STYLE1
from golems_h import arr, unit, lerp, rivets, Parts, rim_light
import golems_h as GH
import frame_modules as FM
from frame_modules import BRASS, CHAIN, RED, ROPE, GLASS
from weapon_modules import WOOD, GLOW, COPPER, PORC, WEDGE, TAR, flames
from buildings import LOG, LOG_END, STONE, MORTAR, PLATE, RUNE, EARTH, tier_mats, drum, masonry, wall_run

HERE = os.path.dirname(os.path.abspath(__file__))
DST = os.path.join(HERE, "..", "..", "game", "assets")
K = 2.0                                   # a building fills its ground: 2×2 cells (100 px) at it, a core 3×3 (150 px)
BRICK = Mat(ramp("#2a0e0a", "#4a1c14", "#6e2e1e", "#94442c", "#b8664a"))
SOOT = Mat(ramp("#0c0a0c", "#18141a", "#262028", "#363038", "#4a424c"))
SMOKE = Mat(ramp("#1a1614", "#2e2622", "#4a3e36", "#6a5a4e", "#8c7a6c"), dither=True)
ORE = Mat(ramp("#14100c", "#2a2018", "#4a3a26", "#7a6038", "#b89458"))
# the swarm's: its chitin, the soft of it, the slime, the veins, the acid, the psi
CHITIN = Mat(ramp("#120a10", "#26121e", "#40202e", "#5e3240", "#86505a"))
CHITIN_D = Mat(ramp("#0a0608", "#160c12", "#24141c", "#36202a", "#4c3038"))
FLESH = Mat(ramp("#2a0e14", "#4a1a22", "#702a32", "#9a4448", "#c4706a"))
MEMBRANE = Mat(ramp("#2a1a22", "#4a2e3a", "#6e4a56", "#967078", "#c09aa0"))
SLIME = Mat(ramp("#141a0a", "#283414", "#40521e", "#5e762c", "#8aa444"))
VEIN = Mat(ramp("#3a0a10", "#6a1420", "#a02434", "#d0404a", "#f07a70"), emissive=hexc("#d03040"), glow_r=3, glow_k=0.25)
ACID = Mat(ramp("#1e3a06", "#3e6a0c", "#64a01a", "#94d02e", "#ccf070"), emissive=hexc("#80d020"), glow_r=4, glow_k=0.3)
PSI = Mat(ramp("#1e0a3a", "#3a1a6a", "#5e30a0", "#8a54d0", "#c49af0"), emissive=hexc("#9a60f0"), glow_r=5, glow_k=0.35)
EGG = Mat(ramp("#3a3018", "#6a5a30", "#9a8650", "#c8b47a", "#eee0b0"))
SPORE = Mat(ramp("#1a2a10", "#30481c", "#4e6c2c", "#78983e", "#a8c45a"))
BONE = Mat(ramp("#2e2a22", "#5a5242", "#867c64", "#b2a88c", "#dcd4b8"))


# ---------------------------------------------------------------- the Foundry
def footing(g, t, sx, sz):
    """The ground a Foundry building stands on: I — trodden earth and a few planks; II — flagstones; III — an iron
    plate, riveted."""
    if t == 1:
        g.box(arr((0, 0.3, 0)), (sx, 0.6, sz), EARTH)
        for z in np.linspace(-sz / 2 + 2, sz / 2 - 2, 4):
            g.box(arr((sx / 2 - 3.0, 0.7, z)), (5.0, 0.4, 1.6), LOG)
    elif t == 2:
        g.box(arr((0, 0.4, 0)), (sx, 0.8, sz), MORTAR)
        for i, x in enumerate(np.arange(-sx / 2 + 2, sx / 2 - 1, 4.0)):
            for z in np.arange(-sz / 2 + 2 + (i % 2) * 2, sz / 2 - 1, 4.0):
                g.box(arr((x, 0.85, z)), (3.6, 0.3, 3.6), STONE)
    else:
        g.box(arr((0, 0.45, 0)), (sx, 0.9, sz), PLATE)
        rivets(g, [arr((x, 0.95, z)) for x in (-sx / 2 + 1, sx / 2 - 1) for z in np.linspace(-sz / 2 + 1, sz / 2 - 1, 6)], r=0.3)


def chimney(g, base, h, r, t, smoke=True, G=None):
    mat = BRICK if t < 3 else M_DIRON
    g.cyl(base, base + arr((0, h, 0)), r, mat, seg=10)
    for y in np.arange(2.0, h, 4.0):
        g.cyl(base + arr((0, y, 0)), base + arr((0, y + 0.5, 0)), r + 0.25, M_DIRON if t >= 2 else ROPE, seg=10)
    g.cyl(base + arr((0, h, 0)), base + arr((0, h + 0.9, 0)), r + 0.5, SOOT, seg=10)
    if smoke and G is not None:
        for i in range(3):
            G["fx"].ell(base + arr((-1.2 * i, h + 2.5 + i * 2.6, 0.4 * i)), (1.3 + 0.5 * i, 1.6 + 0.4 * i, 1.3 + 0.5 * i), SMOKE)


def liteynya(G, t):
    """Литейня, the Foundry's core: a brick hall with two stacks, its gate to the front, a crucible on a gantry
    tipping white-hot metal into a mould pit before it; the level shows in its walls."""
    g = G["m"]
    footing(g, t, 54, 50)
    M = tier_mats(t)
    # the hall
    hx, hz, hh = 26.0, 34.0, 20.0
    hc = arr((-8.0, 0.0, 0.0))
    if t == 1:
        g.box(hc + arr((0, hh / 2, 0)), (hx, hh, hz), BRICK)
        for z in np.linspace(-hz / 2, hz / 2, 7):
            g.box(hc + arr((hx / 2 + 0.3, hh / 2, z)), (0.8, hh, 1.2), LOG)
    elif t == 2:
        masonry(g, hc, hx, hz, hh, BRICK, course=2.2)
        g.box(hc + arr((0, hh + 0.3, 0)), (hx + 0.8, 0.6, hz + 0.8), M_BRONZE)
    else:
        g.box(hc + arr((0, hh / 2, 0)), (hx, hh, hz), PLATE)
        for z in np.linspace(-hz / 2 + 2, hz / 2 - 2, 6):
            g.box(hc + arr((hx / 2 + 0.2, hh / 2, z)), (0.4, hh - 1, 0.8), M_DIRON)
        g.box(hc + arr((hx / 2 + 0.25, hh * 0.35, 0)), (0.3, 0.6, hz - 4), RUNE)
    # the roof: a ridge along z
    roof = SOOT if t < 3 else M_IRON
    g.solid([hc + arr((-hx / 2 - 1, hh, -hz / 2 - 1)), hc + arr((hx / 2 + 1, hh, -hz / 2 - 1)), hc + arr((0, hh + 8, -hz / 2 - 1)),
             hc + arr((-hx / 2 - 1, hh, hz / 2 + 1)), hc + arr((hx / 2 + 1, hh, hz / 2 + 1)), hc + arr((0, hh + 8, hz / 2 + 1))],
            [[0, 1, 2], [3, 4, 5], [0, 1, 4, 3], [1, 2, 5, 4], [0, 2, 5, 3]], roof)
    # the gate, glowing inside
    gate = hc + arr((hx / 2 + 0.2, 0, 5.0))
    g.box(gate + arr((0, 6.0, 0)), (0.6, 12.0, 10.0), M_HOLE)
    g.box(gate + arr((0.1, 3.0, 0)), (0.5, 6.0, 8.0), GLOW)
    g.box(gate + arr((0.4, 12.4, 0)), (1.2, 1.4, 11.6), M.get("frame", M_DIRON))
    # the stacks
    chimney(g, hc + arr((-6.0, hh, -10.0)), 22.0, 2.4, t, G=G)
    chimney(g, hc + arr((-6.0, hh, 9.0)), 16.0 + 4 * t, 2.0, t, G=G)
    # the gantry and the crucible tipping into the pit
    pit = arr((15.0, 0.0, -8.0))
    g.box(pit + arr((0, 0.6, 0)), (10.0, 1.2, 10.0), M_DIRON)
    g.box(pit + arr((0, 1.25, 0)), (8.0, 0.2, 8.0), GLOW)
    for z in (-6.5, 6.5):
        g.cyl(pit + arr((-4.0, 0, z)), pit + arr((-4.0, 16.0, z)), 0.8, M_DIRON if t >= 2 else LOG, seg=6)
        g.cyl(pit + arr((5.0, 0, z)), pit + arr((5.0, 16.0, z)), 0.8, M_DIRON if t >= 2 else LOG, seg=6)
    g.box(pit + arr((0.5, 16.3, 0)), (11.0, 1.2, 14.0), M_DIRON if t >= 2 else LOG)
    cr = pit + arr((-0.5, 10.0, 0))
    R = rot_z(-0.6)
    g.ell(cr, (3.2, 3.0, 3.2), WEDGE)
    g.cyl(cr + R @ arr((0, 2.2, 0)), cr + R @ arr((0, 2.8, 0)), 3.0, M_STEEL, seg=14)
    g.cyl(cr + R @ arr((0, 2.7, 0)), cr + R @ arr((0, 2.85, 0)), 2.5, GLOW, seg=14)
    g.cyl(cr + arr((0, 3.0, 0)), pit + arr((0.5, 16.0, 0)), 0.2, CHAIN, seg=4)
    lip = cr + R @ arr((2.8, 2.6, 0))
    g.cyl(lip, pit + arr((2.0, 1.4, 0)), 0.55, GLOW, seg=6)                       # the pour
    G["fx"].ell(pit + arr((2.0, 2.0, 0)), (1.6, 1.0, 1.6), GLOW)
    if t >= 2:
        for i, z in enumerate((-5.0, 0.0, 5.0)):                                   # moulds cooling at the gate
            g.box(arr((16.0, 1.2, 12.0 + 0 * i)) + arr((0, 0, z * 0.6)), (3.0, 1.6, 2.4), M_DIRON)
            g.box(arr((16.0, 2.05, 12.0)) + arr((0, 0, z * 0.6)), (2.4, 0.1, 1.8), GLOW if i == 1 else M_RUST)
    return G


def stapel(G, t):
    """Стапель: a gantry over a half-cast golem hung on chains — a torso without legs, its arms not on yet; sparks."""
    g = G["m"]
    footing(g, t, 36, 34)
    mat = LOG if t == 1 else M_BRONZE if t == 2 else M_DIRON
    H = 26.0
    for x in (-10.0, 10.0):
        for z in (-12.0, 12.0):
            g.cyl(arr((x, 0, z)), arr((x * 0.9, H, z * 0.9)), 0.9, mat, seg=6)
        g.cyl(arr((x * 0.9, H, -11.0)), arr((x * 0.9, H, 11.0)), 0.9, mat, seg=6)
    g.cyl(arr((-9.0, H + 0.3, 0)), arr((9.0, H + 0.3, 0)), 1.0, mat, seg=6)
    if t >= 2:
        for x in (-10.0, 10.0):                                                      # the braces
            g.cyl(arr((x, 4.0, -12.0)), arr((x * 0.9, H - 2, 11.0)), 0.35, M_DIRON, seg=4)
    # the torso
    c = arr((0.0, 12.0, 0.0))
    g.ell(c, (6.0, 6.5, 5.5), M_IRON)
    g.box(c + arr((0, -5.0, 0)), (6.0, 3.0, 6.0), M_DIRON)
    g.ell(c + arr((0, 6.8, 0)), (2.6, 2.4, 2.6), M_IRON)                             # its head
    g.box(c + arr((2.4, 7.0, 0)), (0.4, 0.5, 2.2), M_HOLE)
    for z in (-6.0, 6.0):
        g.ell(c + arr((0, 3.5, z)), (2.4, 2.4, 2.4), M_DIRON)                       # its shoulders, bare
    g.box(c + arr((3.0, 0.5, 0)), (1.0, 4.0, 5.0), GLOW if t >= 3 else M_HOLE)      # the hatch, open
    for z in (-3.0, 3.0):
        g.cyl(c + arr((0, 7.5, z)), arr((0, H, z)), 0.2, CHAIN, seg=4)
    GH.sparks(G["fx"], c + arr((4.0, 2.0, 5.0)), n=6, spread=2.0, seed=7, big=False)
    if t >= 2:                                                                       # a welding arm
        g.cyl(arr((9.0, 18.0, 11.0)), c + arr((4.0, 3.0, 5.0)), 0.45, M_DIRON, seg=6)
        g.ell(c + arr((4.0, 3.0, 5.0)), (0.7, 0.7, 0.7), BRASS)
    return G


def gorn_b(G, t):
    """Горн (the building): a squat furnace dome, its mouth to the front white-hot, bellows at its side, a short
    stack; the coals spill at its foot."""
    g = G["m"]
    footing(g, t, 34, 32)
    mat = BRICK if t < 3 else PLATE
    g.ell(arr((-1.0, 6.0, 0)), (13.0, 13.0, 12.0), mat)
    g.box(arr((-1.0, 2.0, 0)), (26.0, 4.0, 24.0), mat)
    if t >= 2:
        for a_ in np.linspace(0, np.pi, 5):
            p = arr((-1.0 + np.cos(a_) * 0.0, 6.0, 0)) + arr((0, np.sin(a_) * 12.6, np.cos(a_) * 12.0))
            g.box(p, (14.0, 0.6, 0.6), M_BRONZE if t == 2 else M_DIRON, rot_x(a_ - np.pi / 2))
    mouth = arr((11.6, 5.0, 0))
    g.ell(mouth, (1.0, 4.4, 5.0), M_HOLE)
    g.ell(mouth + arr((0.2, -0.4, 0)), (0.9, 3.6, 4.2), GLOW)
    G["fx"].ell(mouth + arr((1.5, 0, 0)), (1.0, 3.0, 3.6), GLOW)
    flames(G["fx"], mouth + arr((1.0, 2.8, 0)), 1.2 + 0.2 * t, seed=11)
    chimney(g, arr((-6.0, 14.0, -4.0)), 8.0 + 2 * t, 2.0, t, G=G)
    b = arr((2.0, 4.0, 12.5))                                                          # the bellows
    g.solid([b + arr((-4, 2.0, -1.5)), b + arr((-4, -2.0, -1.5)), b + arr((-4, 2.0, 1.5)), b + arr((-4, -2.0, 1.5)),
             b + arr((3, 0.5, 0)), b + arr((3, -0.5, 0))], [[0, 1, 3, 2], [0, 2, 4], [1, 3, 5], [0, 1, 5, 4], [2, 3, 5, 4]],
            Mat(ramp("#1a0e08", "#2e1a0e", "#4a2c16", "#6a4224", "#8a5a34")))
    g.box(b + arr((-4.2, 0, 0)), (0.5, 4.4, 3.4), WOOD)
    for i in range(6):                                                                 # the coals
        p = arr((14.0 + (i % 3) * 1.6, 0.8, -4.0 + i * 1.6))
        g.ell(p, (0.9, 0.6, 0.9), GLOW if i % 2 else FM.COAL)
    return G


def bashnya(G, t):
    """Орудийная башня: a round tower, a heavy gun on a ring on top pointing at the enemy."""
    g = G["m"]
    footing(g, t, 34, 32)
    drum(g, (0, 0, 0), 9.0, 0.0, 18.0, t)
    top = 18.0
    g.cyl(arr((0, top, 0)), arr((0, top + 1.2, 0)), 10.0, M_DIRON if t >= 2 else LOG_END, seg=20)
    ring = arr((0, top + 1.2, 0))
    g.cyl(ring, ring + arr((0, 3.0, 0)), 5.0, M_IRON, seg=16)                          # the turret
    g.ell(ring + arr((0, 3.0, 0)), (5.0, 2.4, 5.0), M_IRON)
    L = 13.0 + 2 * t
    mz = ring + arr((1.0, 3.6, 0))
    g.cyl(mz, mz + arr((L, 0.8, 0)), 1.5, M_DIRON, r1=1.1, seg=12)
    g.cyl(mz + arr((L - 1.5, 0.7, 0)), mz + arr((L + 0.5, 0.8, 0)), 1.7, M_IRON, seg=12)
    g.cyl(mz + arr((L + 0.4, 0.8, 0)), mz + arr((L + 0.6, 0.8, 0)), 0.9, M_HOLE, seg=12)
    for z in (-2.0, 2.0):
        g.box(mz + arr((1.0, 0, z)), (4.0, 3.0, 0.6), M_DIRON)
    if t >= 2:
        for a_ in np.linspace(0, 2 * np.pi, 8, endpoint=False):                       # merlons round the top
            p = arr((np.cos(a_) * 9.2, top + 2.2, np.sin(a_) * 9.2))
            g.box(p, (2.2, 2.2, 2.2), STONE if t == 2 else M_IRON, rot_y(-a_))
    if t >= 3:
        g.box(arr((0, top + 6.6, -2.5)), (2.0, 1.2, 1.6), RUNE)
    return G


def stena_b(G, t):
    """Стена (2×2): a run of wall across the front of its ground, buttressed behind, a parapet on top."""
    g = G["m"]
    footing(g, t, 34, 34)
    wall_run(g, 6.0, -16.0, 16.0, 0.0, 15.0, t, depth=5.0)
    for z in (-11.0, 0.0, 11.0):                                                        # buttresses
        if t == 1:
            g.cyl(arr((-6.0, 0, z)), arr((3.0, 13.0, z)), 0.8, LOG, seg=6)
        else:
            tbox(g, arr((0.0, 4.0, z)), (6.0, 3.0), (3.0, 2.4), 8.0, STONE if t == 2 else PLATE)
    return G


def sklad(G, t):
    """Склад лома: a yard fenced round with a heap of scrap — gears, plates, a broken helm — and a jib with a magnet
    over it."""
    g = G["m"]
    footing(g, t, 36, 34)
    fence = LOG if t == 1 else M_DIRON
    for (a, b) in (((-16, -15), (16, -15)), ((-16, 15), (16, 15)), ((-16, -15), (-16, 15))):
        a, b = arr((a[0], 0, a[1])), arr((b[0], 0, b[1]))
        for k in np.linspace(0, 1, 7):
            p = lerp(a, b, k)
            g.cyl(p, p + arr((0, 7.0, 0)), 0.5, fence, seg=5)
        g.cyl(a + arr((0, 5.5, 0)), b + arr((0, 5.5, 0)), 0.35, fence, seg=5)
        if t >= 2:
            g.cyl(a + arr((0, 2.5, 0)), b + arr((0, 2.5, 0)), 0.35, fence, seg=5)
    rnd = np.random.RandomState(31)
    heap = arr((0.0, 0.0, 0.0))
    g.ell(heap + arr((0, 2.0, 0)), (11.0, 5.0, 10.0), M_RUST)
    for i in range(22 + 6 * t):                                                       # the scrap on it
        p = heap + arr((rnd.uniform(-9, 9), 0, rnd.uniform(-8, 8)))
        p[1] = 2.0 + 5.0 * max(0.0, 1 - (p[0] ** 2 / 100 + p[2] ** 2 / 81)) + rnd.uniform(0, 1.5)
        k = rnd.randint(3)
        if k == 0:
            g.cyl(p, p + arr((0, 0.6, 0)), rnd.uniform(1.0, 2.0), M_DIRON if i % 2 else BRASS, seg=8)      # a gear
        elif k == 1:
            g.box(p, (rnd.uniform(2, 4), 0.4, rnd.uniform(1.5, 3)), M_IRON if i % 3 else M_RUST, rot_y(rnd.uniform(0, 3)) @ rot_z(rnd.uniform(-0.6, 0.6)))
        else:
            g.cyl(p, p + arr((rnd.uniform(-3, 3), rnd.uniform(0, 2), rnd.uniform(-3, 3))), 0.4, M_DIRON, seg=5)
    g.ell(heap + arr((3.0, 7.6, 2.0)), (2.0, 1.6, 2.0), M_IRON)                         # a broken helm
    g.box(heap + arr((4.6, 7.8, 2.0)), (0.3, 0.4, 1.6), M_HOLE)
    post = arr((-12.0, 0, -11.0))                                                       # the jib and the magnet
    g.cyl(post, post + arr((0, 22.0, 0)), 0.9, M_DIRON if t >= 2 else LOG, seg=6)
    tip = arr((4.0, 24.0, -2.0))
    g.cyl(post + arr((0, 21.0, 0)), tip, 0.6, M_DIRON if t >= 2 else LOG, seg=6)
    g.cyl(tip, tip - arr((0, 9.0, 0)), 0.15, CHAIN, seg=4)
    g.cyl(tip - arr((0, 9.0, 0)), tip - arr((0, 10.6, 0)), 2.4, RED if t < 3 else M_IRON, seg=14)
    g.cyl(tip - arr((0, 10.5, 0)), tip - arr((0, 10.7, 0)), 2.2, M_STEEL, seg=14)
    return G


def yama(G, t):
    """Ремонтная яма: a pit with a ramp down into it, a hoist frame over it with a hook and a chain block, tools on a
    rack."""
    g = G["m"]
    footing(g, t, 36, 34)
    g.box(arr((0, 0.95, 0)), (22.0, 0.2, 18.0), M_HOLE)                                  # the pit's mouth
    rim = LOG if t == 1 else STONE if t == 2 else PLATE
    for (c, s) in ((arr((0, 1.4, -9.5)), (23.0, 1.4, 1.4)), (arr((0, 1.4, 9.5)), (23.0, 1.4, 1.4)),
                   (arr((-11.5, 1.4, 0)), (1.4, 1.4, 20.0))):
        g.box(c, s, rim)
    g.solid([arr((11.0, 1.0, -6)), arr((11.0, 1.0, 6)), arr((20.0, 0.6, 6)), arr((20.0, 0.6, -6)),
             arr((11.0, -3.0, -6)), arr((11.0, -3.0, 6))], [[0, 1, 2, 3], [0, 3, 4], [1, 2, 5], [0, 1, 5, 4], [3, 2, 5, 4]], M_DIRON if t >= 2 else LOG)
    mat = LOG if t == 1 else M_DIRON
    H = 20.0
    for z in (-8.0, 8.0):
        g.cyl(arr((-8.0, 0, z)), arr((-6.0, H, z * 0.4)), 0.8, mat, seg=6)
        g.cyl(arr((6.0, 0, z)), arr((4.0, H, z * 0.4)), 0.8, mat, seg=6)
    g.cyl(arr((-6.0, H, 0)), arr((4.0, H, 0)), 0.9, mat, seg=6)
    blk = arr((-1.0, H - 3.0, 0))
    g.box(blk, (2.0, 2.4, 1.6), BRASS if t >= 2 else M_DIRON)
    g.cyl(blk, blk - arr((0, 10.0, 0)), 0.18, CHAIN, seg=4)
    g.cyl(blk - arr((0, 10.0, 0)), blk - arr((0, 11.4, 0)), 0.4, M_IRON, seg=6)
    rack = arr((-14.0, 0, 12.0))                                                          # the tool rack
    g.box(rack + arr((0, 5.0, 0)), (1.0, 10.0, 6.0), WOOD)
    for i, z in enumerate((-2.0, 0.0, 2.0)):
        g.cyl(rack + arr((0.8, 8.0, z)), rack + arr((0.8, 3.0 + i, z)), 0.3, M_STEEL, seg=5)
        g.box(rack + arr((0.8, 8.2, z)), (0.6, 1.0, 1.2), M_DIRON)
    if t >= 3:
        GH.sparks(G["fx"], arr((0.0, 3.0, 0.0)), n=5, spread=2.0, seed=21, big=False)
    return G


def generator(G, t):
    """Генератор: a dynamo — a drum wound with copper on a cast frame, porcelain insulators on top, a flywheel at its
    side; at II a second coil, at III arcs between the insulators."""
    g = G["m"]
    footing(g, t, 34, 32)
    base = LOG if t == 1 else STONE if t == 2 else PLATE
    g.box(arr((0, 2.0, 0)), (22.0, 4.0, 18.0), base)
    for i, x in enumerate((-4.0, 5.0) if t >= 2 else (0.0,)):
        c0, c1 = arr((x, 10.0, -7.0)), arr((x, 10.0, 7.0))
        g.cyl(c0, c1, 5.4, M_DIRON, seg=18)
        for k in np.linspace(0.1, 0.9, 7):
            g.cyl(lerp(c0, c1, k) - arr((0, 0, 0.5)), lerp(c0, c1, k) + arr((0, 0, 0.5)), 5.7, COPPER, seg=18)
        g.cyl(c0 - arr((0, 0, 0.6)), c1 + arr((0, 0, 0.6)), 1.2, M_STEEL, seg=10)
        for z in (-5.0, 0.0, 5.0):                                                          # the insulators
            p = arr((x, 15.4, z))
            g.cyl(p, p + arr((0, 2.6, 0)), 0.6, M_DIRON, seg=6)
            for j in range(3):
                g.cyl(p + arr((0, 0.6 + j * 0.8, 0)), p + arr((0, 0.9 + j * 0.8, 0)), 1.2, PORC, seg=10)
        if t >= 3:
            from leaders_h import zigzag
            zigzag(G["fx"], arr((x, 18.4, -5.0)), arr((x, 18.4, 5.0)), n=4, amp=0.5, seed=60 + i, r=0.18)
    fw = arr((-4.0, 10.0, 10.0))                                                              # the flywheel
    g.cyl(fw, fw + arr((0, 0, 1.2)), 6.5, M_IRON, seg=22)
    g.cyl(fw - arr((0, 0, 0.1)), fw + arr((0, 0, 1.3)), 5.2, M_HOLE, seg=22)
    for a_ in np.linspace(0, np.pi, 3, endpoint=False):
        g.box(fw + arr((0, 0, 0.6)), (10.4, 0.8, 0.8), M_IRON, rot_z(a_))
    g.cyl(fw, fw + arr((0, 0, 1.6)), 1.0, BRASS, seg=10)
    return G


def shakhta(G, t):
    """Шахта: a headframe over the shaft — two legs and a strut, a winding wheel on top, the cage's rope down into
    the dark; an ore cart at its mouth."""
    g = G["m"]
    footing(g, t, 34, 32)
    g.box(arr((0, 1.0, 0)), (10.0, 0.2, 10.0), M_HOLE)
    rim = LOG if t == 1 else STONE if t == 2 else PLATE
    for s in ((arr((0, 1.4, -5.5)), (12.0, 1.6, 1.2)), (arr((0, 1.4, 5.5)), (12.0, 1.6, 1.2)), (arr((-5.5, 1.4, 0)), (1.2, 1.6, 10.0)), (arr((5.5, 1.4, 0)), (1.2, 1.6, 10.0))):
        g.box(s[0], s[1], rim)
    mat = LOG if t == 1 else M_DIRON
    H = 26.0
    for z in (-5.0, 5.0):
        g.cyl(arr((-5.0, 0, z)), arr((-1.0, H, z * 0.6)), 0.8, mat, seg=6)
        g.cyl(arr((5.0, 0, z)), arr((1.0, H, z * 0.6)), 0.8, mat, seg=6)
        g.cyl(arr((-14.0, 0, z)), arr((-1.0, H - 2.0, z * 0.6)), 0.7, mat, seg=6)              # the strut
        for y in (8.0, 16.0):
            g.cyl(arr((-5.0 + 4 * y / H, y, z * (1 - 0.4 * y / H))), arr((5.0 - 4 * y / H, y, z * (1 - 0.4 * y / H))), 0.4, mat, seg=4)
    wheel = arr((0, H + 1.0, 0))
    g.cyl(wheel - arr((0, 0, 0.6)), wheel + arr((0, 0, 0.6)), 4.0, M_IRON if t >= 2 else WOOD, seg=20)
    g.cyl(wheel - arr((0, 0, 0.7)), wheel + arr((0, 0, 0.7)), 3.2, M_HOLE, seg=20)
    for a_ in np.linspace(0, np.pi, 3, endpoint=False):
        g.box(wheel, (7.0, 0.5, 0.5), M_IRON if t >= 2 else WOOD, rot_z(a_))
    g.cyl(wheel - arr((0, 0, 0.8)), wheel + arr((0, 0, 0.8)), 0.8, BRASS, seg=8)
    g.cyl(wheel + arr((4.0, 0, 0)), arr((4.0, 6.0, 0)), 0.15, ROPE if t == 1 else CHAIN, seg=4)
    g.cyl(wheel - arr((4.0, 0, 0)), arr((-14.0, 2.0, 0)), 0.15, ROPE if t == 1 else CHAIN, seg=4)
    cart = arr((12.0, 2.6, 8.0))                                                                # the cart of ore
    g.box(cart, (6.0, 3.0, 4.0), M_RUST if t < 3 else M_DIRON)
    for dx in (-2.0, 2.0):
        g.cyl(cart + arr((dx, -1.6, -2.2)), cart + arr((dx, -1.6, -2.6)), 1.0, M_DIRON, seg=10)
        g.cyl(cart + arr((dx, -1.6, 2.2)), cart + arr((dx, -1.6, 2.6)), 1.0, M_DIRON, seg=10)
    for i in range(6):
        g.ell(cart + arr((-2.0 + (i % 3) * 2.0, 1.8 + (i // 3) * 0.6, -1.0 + (i // 3) * 1.6)), (1.0, 0.8, 1.0), ORE)
    return G


def dok(G, t):
    """Док титана (Отец колосса): a giant's cradle — two towering gantries, a colossal arm hung between them on
    chains, a ladder up the side."""
    g = G["m"]
    footing(g, t, 36, 34)
    mat = LOG if t == 1 else M_BRONZE if t == 2 else M_DIRON
    H = 34.0
    for z in (-13.0, 13.0):
        for x in (-12.0, 10.0):
            g.cyl(arr((x, 0, z)), arr((x * 0.85, H, z)), 1.1, mat, seg=6)
        g.cyl(arr((-10.2, H, z)), arr((8.5, H, z)), 1.1, mat, seg=6)
        for y in (10.0, 22.0):
            g.cyl(arr((-12.0 + 1.8 * y / H, y, z)), arr((10.0 - 1.5 * y / H, y, z)), 0.5, mat, seg=4)
    for x in (-10.0, 8.0):
        g.cyl(arr((x, H, -13.0)), arr((x, H, 13.0)), 1.0, mat, seg=6)
    arm0, arm1 = arr((-2.0, 26.0, 0)), arr((4.0, 8.0, 0))                                         # the colossal arm
    g.cyl(arm0, arm1, 4.0, M_IRON, r1=3.4, seg=14)
    g.ell(arm0, (5.4, 5.0, 5.4), M_DIRON)
    g.ell(arm1, (4.0, 4.0, 4.0), M_DIRON)
    for k in (0.3, 0.6):
        g.cyl(lerp(arm0, arm1, k) - arr((0, 0, 0)), lerp(arm0, arm1, k) + arr((0, 0, 0)), 4.4, BRASS, seg=14)
    hand = arm1 + arr((2.0, -4.0, 0))
    g.box(hand, (6.0, 4.0, 5.0), M_IRON)
    for z in (-1.8, 0.0, 1.8):
        g.cyl(hand + arr((2.6, -1.0, z)), hand + arr((5.0, -3.5, z)), 0.8, M_DIRON, seg=6)
    for z in (-4.0, 4.0):
        g.cyl(arm0 + arr((0, 4.0, z)), arr((-1.0, H, z)), 0.22, CHAIN, seg=4)
    for y in np.arange(2.0, H, 2.5):                                                               # the ladder
        g.cyl(arr((-12.0 + 1.8 * y / H, y, 14.2)), arr((-12.0 + 1.8 * y / H, y, 15.4)), 0.2, M_DIRON, seg=4)
    if t >= 3:
        g.box(arr((-10.0, H - 3, 13.8)), (2.0, 1.0, 0.3), RUNE)
    return G


def tesla(G, t):
    """Тесла-вышка (Изобретатель): a lattice tower on a stone foot, a copper toroid on top, arcs off it."""
    g = G["m"]
    footing(g, t, 32, 30)
    masonry(g, arr((0, 0, 0)), 12.0, 12.0, 4.0, STONE)
    mat = WOOD if t == 1 else M_IRON
    H = 34.0
    base, top = arr((0, 4.0, 0)), arr((0, 4.0 + H, 0))
    legs = []
    for i in range(4):
        a_ = np.pi / 4 + i * np.pi / 2
        o = arr((np.cos(a_), 0, np.sin(a_)))
        legs.append((base + o * 6.0, top + o * 1.0))
    for a, b in legs:
        g.cyl(a, b, 0.5, mat, seg=5)
    for k in np.linspace(0.08, 0.9, 7):
        ring = [lerp(a, b, k) for a, b in legs]
        for i in range(4):
            g.cyl(ring[i], ring[(i + 1) % 4], 0.25, mat, seg=4)
    tor = top + arr((0, 1.5, 0))
    n = 18
    R0, r0 = 4.2 + 0.5 * t, 1.3
    for i in range(n):
        a0, a1 = 2 * np.pi * i / n, 2 * np.pi * (i + 1) / n
        g.cyl(tor + arr((np.cos(a0) * R0, 0, np.sin(a0) * R0)), tor + arr((np.cos(a1) * R0, 0, np.sin(a1) * R0)), r0, COPPER, seg=8)
    g.ell(tor + arr((0, 1.4, 0)), (1.4, 1.4, 1.4), COPPER)
    g.cyl(top - arr((0, 2.0, 0)), tor, 0.7, PORC, seg=8)
    from leaders_h import zigzag
    G["fx"].ell(tor + arr((0, 1.4, 0)), (0.9, 0.9, 0.9), GH.ENERGY)
    for i, o in enumerate(((5.0, -2.0, 3.0), (-4.0, 1.0, -5.0), (6.0, 3.0, -2.0))[:t]):
        zigzag(G["fx"], tor + arr((np.sign(o[0]) * R0, 0, 0)), tor + arr(o) + arr((np.sign(o[0]) * R0, 0, 0)), n=4, amp=0.5, seed=70 + i, r=0.18)
    return G


def svalka(G, t):
    """Свалка трофеев (Маньяк): a heap of the enemy's things — shields, helms, a cart wheel, bones — with trophies on
    stakes round it and a magnet crane over it."""
    g = G["m"]
    footing(g, 1 if t == 1 else t, 36, 34)
    rnd = np.random.RandomState(53)
    g.ell(arr((0, 2.0, 0)), (12.0, 6.0, 11.0), EARTH)
    for i in range(18 + 6 * t):
        p = arr((rnd.uniform(-10, 10), 0, rnd.uniform(-9, 9)))
        p[1] = 2.0 + 6.0 * max(0.0, 1 - (p[0] ** 2 / 120 + p[2] ** 2 / 100)) + rnd.uniform(0, 1.0)
        k = rnd.randint(4)
        R = rot_y(rnd.uniform(0, 6)) @ rot_z(rnd.uniform(-0.8, 0.8))
        if k == 0:
            g.cyl(p, p + R @ arr((0, 0.5, 0)), rnd.uniform(1.6, 2.6), RED if i % 3 == 0 else M_IRON, seg=10)       # a shield
        elif k == 1:
            g.ell(p, (1.3, 1.1, 1.3), M_STEEL)                                                                    # a helm
        elif k == 2:
            g.cyl(p, p + R @ arr((rnd.uniform(2, 4), 0, 0)), 0.35, BONE, seg=5)                                  # a bone
        else:
            g.cyl(p, p + R @ arr((0, 0, rnd.uniform(2, 4))), 0.3, WOOD, seg=5)                                   # a spear shaft
    wheel = arr((-6.0, 7.0, 6.0))
    g.cyl(wheel, wheel + arr((0.6, 0, 0.4)), 3.2, WOOD, seg=16)
    g.cyl(wheel - arr((0.1, 0, 0)), wheel + arr((0.7, 0, 0.4)), 2.6, M_HOLE, seg=16)
    for z in (-14.0, 14.0):                                                                                       # the stakes
        for x in (-12.0, 2.0, 14.0):
            p = arr((x, 0, z))
            g.cyl(p, p + arr((0, 10.0, 0)), 0.45, WOOD, seg=5)
            g.ell(p + arr((0, 10.6, 0)), (1.2, 1.2, 1.2), BONE if (x > 0) == (z > 0) else M_STEEL)
            if t >= 2:
                g.box(p + arr((0.6, 7.0, 0)), (0.3, 2.6, 2.0), RED)
    post = arr((-14.0, 0, -6.0))
    g.cyl(post, post + arr((0, 20.0, 0)), 0.8, M_DIRON if t >= 2 else WOOD, seg=6)
    tip = arr((2.0, 22.0, -2.0))
    g.cyl(post + arr((0, 19.0, 0)), tip, 0.55, M_DIRON if t >= 2 else WOOD, seg=6)
    g.cyl(tip, tip - arr((0, 8.0, 0)), 0.15, CHAIN, seg=4)
    g.cyl(tip - arr((0, 8.0, 0)), tip - arr((0, 9.6, 0)), 2.2, RED, seg=14)
    return G


def bastion(G, t):
    """Бастион (Зодчий): a square stone keep, battlements and corner turrets, a gun in its embrasure."""
    g = G["m"]
    footing(g, max(2, t), 36, 34)
    H = 22.0 + 2 * t
    mat = STONE if t < 3 else PLATE
    masonry(g, arr((0, 0, 0)), 22.0, 22.0, H, mat)
    for x in (-11.0, 11.0):
        for z in (-11.0, 11.0):
            drum(g, (x, 0, z), 3.6, 0.0, H + 4.0, 2 if t < 3 else 3, n=None)
            g.solid([arr((x - 4, H + 4, z - 4)), arr((x + 4, H + 4, z - 4)), arr((x + 4, H + 4, z + 4)), arr((x - 4, H + 4, z + 4)),
                     arr((x, H + 10, z))], [[0, 1, 2, 3], [0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]], RED if t < 3 else M_IRON)
    for i, z in enumerate(np.linspace(-8.0, 8.0, 5)):
        g.box(arr((11.0, H + 1.2, z)), (1.8, 2.4, 2.0), mat)
        g.box(arr((-11.0, H + 1.2, z)), (1.8, 2.4, 2.0), mat)
    em = arr((11.2, H * 0.55, 0))
    g.box(em, (0.6, 4.0, 4.0), M_HOLE)
    g.cyl(em, em + arr((6.0, 0.2, 0)), 1.2, M_DIRON, r1=0.9, seg=12)
    g.box(arr((11.3, H * 0.25, 0)), (0.4, 7.0, 6.0), M_DIRON)                                           # the door
    if t >= 2:
        g.box(arr((11.4, H * 0.82, 0)), (0.3, 3.0, 2.0), M_BRONZE)                                       # its banner plate
    if t >= 3:
        g.box(arr((11.45, H * 0.4, 0)), (0.2, 0.5, 14.0), RUNE)
    return G


# ---------------------------------------------------------------- the swarm
def align(n):
    """A rotation taking the local y axis to `n`: a plate laid on a surface whose normal is `n`."""
    n = unit(n)
    x = np.cross(n, arr((0.0, 0.0, 1.0)))
    if np.linalg.norm(x) < 1e-3:
        x = arr((1.0, 0.0, 0.0))
    x = unit(x)
    return np.column_stack([x, n, np.cross(x, n)])


def surf(c, radii, a_, el):
    """A point on an ellipsoid (centre, radii) at azimuth `a_` and elevation `el`, and the outward normal there."""
    u = arr((np.cos(el) * np.cos(a_), np.sin(el), np.cos(el) * np.sin(a_)))
    r = arr(radii)
    return c + u * r, unit(u / r)


def plates(g, c, radii, n, mat, seed, spikes=0, el=(0.15, 1.2), size=(2.6, 0.9, 2.2), front=False):
    """Chitin plates laid over a dome like scales, `spikes` of them spiked; `front` keeps them to the side facing
    the camera and the enemy."""
    rnd = np.random.RandomState(seed)
    for i in range(n):
        a_ = rnd.uniform(-0.4 * np.pi, 0.9 * np.pi) if front else rnd.uniform(0, 2 * np.pi)
        p, nn = surf(c, radii, a_, rnd.uniform(*el))
        g.ell(p + nn * 0.3, size, mat, align(nn) @ rot_y(rnd.uniform(0, 3)))
        if i < spikes:
            spike(g, p + nn * 0.6, p + nn * (3.0 + rnd.uniform(0, 1.5)), 0.6, BONE)


def creep(g, t, R, seed=1):
    """The swarm's ground — the living crust it grows on, veins through it; the grown more, the more veins."""
    g.ell(arr((0, 0.2, 0)), (R, 0.5, R * 0.92), Mat(ramp("#120a0c", "#22121a", "#341c24", "#4a2a30", "#64403e")))
    g.ell(arr((R * 0.35, 0.45, R * 0.1)), (R * 0.4, 0.3, R * 0.5), SLIME)
    rnd = np.random.RandomState(seed)
    for i in range(3 + 2 * t):
        a_ = rnd.uniform(0, 2 * np.pi)
        p0 = arr((np.cos(a_) * R * 0.3, 0.6, np.sin(a_) * R * 0.3))
        p1 = arr((np.cos(a_ + 0.3) * R * 0.85, 0.5, np.sin(a_ + 0.3) * R * 0.8))
        g.cyl(p0, p1, 0.35, VEIN, r1=0.15, seg=4)


def lumps(g, c, R, n, mat, seed, h=0.6):
    rnd = np.random.RandomState(seed)
    for i in range(n):
        a_ = 2 * np.pi * i / n + rnd.uniform(-0.3, 0.3)
        r = R * rnd.uniform(0.35, 0.5)
        g.ell(c + arr((np.cos(a_) * R * 0.8, r * h * 0.4, np.sin(a_) * R * 0.8)), (r, r * h, r), mat)


def uley(G, t):
    """Улей, the swarm's core: a hive mound of grown chitin — a great cone with spires off it like a termite hill,
    scaled with plates, veins climbing it, dark mouths at its foot spilling slime; the top a crater, at III lit."""
    g = G["m"]
    s = 1.0 + 0.08 * (t - 1)
    creep(g, t, 34.0, seed=5)
    c = arr((-6.0, 0, 0))
    lumps(g, c, 22.0 * s, 9, FLESH, seed=7)
    H = 30.0 * s
    g.cyl(c, c + arr((0, H, 0)), 19.0 * s, CHITIN, r1=7.0 * s, seg=18)
    g.ell(c + arr((0, H, 0)), (7.4 * s, 3.0, 7.4 * s), CHITIN_D)
    g.cyl(c + arr((0, H + 1.0, 0)), c + arr((0, H + 2.6, 0)), 4.0 * s, M_HOLE, seg=12)
    if t >= 3:
        G["fx"].ell(c + arr((0, H + 3.0, 0)), (3.0, 1.4, 3.0), VEIN)
    for (dx, dz, h, r) in ((-12.0, -12.0, 36.0, 6.0), (-14.0, 10.0, 26.0, 5.0), (4.0, -14.0, 22.0, 4.6), (0.0, 13.0, 18.0, 4.2))[:2 + t]:
        b = c + arr((dx * s, 0, dz * s))
        tip = b + arr((dx * 0.12, h * s, dz * 0.12))
        g.cyl(b, tip, r * s, CHITIN_D, r1=0.8, seg=10)
        for k in (0.3, 0.55, 0.8):
            g.cyl(lerp(b, tip, k), lerp(b, tip, k + 0.04), r * s * (1 - k) + 1.0, CHITIN, seg=10)
    # plates on the cone: a ring of scales every few units up it
    rnd = np.random.RandomState(13)
    for y in np.arange(3.0, H - 2, 4.0):
        rr = 19.0 * s + (7.0 * s - 19.0 * s) * y / H
        for a_ in np.linspace(-0.45 * np.pi, 0.95 * np.pi, 7):
            a_ = a_ + rnd.uniform(-0.15, 0.15) + (y % 8) * 0.06
            nn = unit(arr((np.cos(a_), (19.0 - 7.0) / 30.0, np.sin(a_))))
            p = c + arr((np.cos(a_) * rr, y, np.sin(a_) * rr))
            g.ell(p + nn * 0.4, (3.2, 0.9, 2.6), CHITIN_D if (int(y) // 4) % 2 else CHITIN, align(nn))
    for i in range(3 + 2 * t):                                                                      # spikes on it
        a_ = rnd.uniform(-0.4 * np.pi, 0.9 * np.pi)
        y = rnd.uniform(6, H - 4)
        rr = 19.0 * s + (7.0 * s - 19.0 * s) * y / H
        p = c + arr((np.cos(a_) * rr, y, np.sin(a_) * rr))
        spike(g, p, p + arr((np.cos(a_) * 4.0, 1.5, np.sin(a_) * 4.0)), 0.8, BONE)
    for i in range(6 + 2 * t):                                                                      # the veins
        a_ = -0.5 * np.pi + 1.4 * np.pi * i / (6 + 2 * t)
        pts = [c + arr((np.cos(a_ + 0.08 * k) * (19.6 * s - 12.0 * s * k / 4), H * k / 4, np.sin(a_ + 0.08 * k) * (19.6 * s - 12.0 * s * k / 4))) for k in range(4)]
        for p0, p1 in zip(pts, pts[1:]):
            g.cyl(p0, p1, 0.55, VEIN, seg=5)
    for (y, a_) in ((3.0, 0.15), (3.5, -0.55), (11.0, 0.35)):                                       # the mouths
        rr = 19.0 * s + (7.0 * s - 19.0 * s) * y / H
        p = c + arr((np.cos(a_) * rr, y + 1.5, np.sin(a_) * rr))
        nn = unit(arr((np.cos(a_), (19.0 - 7.0) / 30.0, np.sin(a_))))
        g.ell(p - nn * 0.2, (4.6, 1.2, 4.0), FLESH, align(nn))
        g.ell(p + nn * 0.4, (3.4, 0.6, 3.0), M_HOLE, align(nn))
        for b_ in np.linspace(0, 2 * np.pi, 7, endpoint=False):
            o = align(nn) @ arr((np.cos(b_) * 3.2, 0, np.sin(b_) * 2.8))
            spike(g, p + nn * 0.8 + o, p + nn * 2.6 + o * 0.6, 0.45, BONE)
    for i in range(8):                                                                               # eggs at its foot
        p = arr((16.0 + (i % 4) * 2.2, 1.4, -14.0 + (i // 4) * 2.4 + (i % 4) * 4.0))
        g.ell(p, (1.3, 1.6, 1.3), EGG)
    return G


def kladka(G, t):
    """Кладка: a clutch of eggs in a slimy membrane cup, more of them with each level; at III they twitch, lit within."""
    g = G["m"]
    creep(g, t, 17.0, seed=15)
    g.ell(arr((0, 2.0, 0)), (12.0, 4.0, 11.0), MEMBRANE)
    rnd = np.random.RandomState(17)
    n = 9 + 5 * t
    for i in range(n):
        a_ = rnd.uniform(0, 2 * np.pi)
        r = rnd.uniform(0, 8.5)
        p = arr((np.cos(a_) * r, 5.0 + rnd.uniform(0, 3.0) + (8.5 - r) * 0.35, np.sin(a_) * r))
        g.ell(p, (1.6, 2.2, 1.6), EGG)
        if t >= 3 and i % 3 == 0:
            G["fx"].ell(p + arr((0.4, 0.2, 0.4)), (0.6, 0.9, 0.6), VEIN)
    for i in range(5 + t):
        a_ = 2 * np.pi * i / (5 + t)
        p = arr((np.cos(a_) * 12.0, 1.0, np.sin(a_) * 11.0))
        g.cyl(p, p + arr((-np.cos(a_) * 2.0, 5.0, -np.sin(a_) * 2.0)), 0.6, FLESH, r1=0.2, seg=5)
    return G


def gnezdo(G, t):
    """Гнездо: a burrow mound of chewed earth glued with chitin, holes in it, mandibles of the bodies inside
    poking out."""
    g = G["m"]
    creep(g, t, 18.0, seed=21)
    R, h = 12.0 + t, 9.0 + 2 * t
    c = arr((0, -2.0, 0))
    g.ell(c, (R, h, R * 0.92), EARTH)
    lumps(g, c + arr((0, 2.0, 0)), R, 7, EARTH, seed=22, h=0.8)
    plates(g, c, (R, h, R * 0.92), 10 + 4 * t, CHITIN, seed=23, spikes=2 * t, el=(0.3, 1.3), front=True)
    for i, (a_, el) in enumerate(((0.1, 0.45), (0.7, 0.8), (-0.4, 0.9), (1.2, 0.4))[:2 + t]):
        p, nn = surf(c, (R, h, R * 0.92), a_, el)
        g.ell(p, (2.6, 0.6, 2.2), M_HOLE, align(nn))
        side = unit(np.cross(nn, arr((0, 1.0, 0)))) if abs(nn[1]) < 0.95 else arr((0, 0, 1.0))
        for s_ in (-1, 1):
            q = p + nn * 0.4 + side * s_ * 0.9
            g.cyl(q, q + nn * 2.4 - side * s_ * 0.6, 0.4, CHITIN_D, r1=0.1, seg=5)
    return G


def ribs(g, c, radii, xs, mat, r=0.8, pad=0.6):
    """Chitin ribs round a sac: rings across it at the given x (fractions of its length), over its top half."""
    A, B, C = radii
    for xf in xs:
        x = A * xf
        k = np.sqrt(max(0.0, 1 - xf * xf))
        pts = [c + arr((x, (B * k + pad) * np.sin(th), (C * k + pad) * np.cos(th))) for th in np.linspace(0.05, np.pi - 0.05, 9)]
        for p0, p1 in zip(pts, pts[1:]):
            g.cyl(p0, p1, r, mat, seg=5)


def kormovaya(G, t):
    """Кормовая камера: a ribbed sac with a lipped mouth to the front, tendrils going out over the ground to drag the
    dead in; a carcass half in."""
    g = G["m"]
    creep(g, t, 18.0, seed=27)
    sac = arr((-2.0, 6.0, 0))
    radii = (11.0 + t, 9.0 + t, 10.0 + t)
    g.ell(sac, radii, FLESH)
    ribs(g, sac, radii, (-0.7, -0.35, 0.0, 0.35, 0.7), CHITIN)
    g.cyl(sac + arr((-radii[0] * 0.8, radii[1] + 0.6, 0)), sac + arr((radii[0] * 0.8, radii[1] + 0.6, 0)), 0.9, CHITIN_D, seg=6)
    mouth = sac + arr((radii[0] - 1.0, -1.0, 0))
    g.ell(mouth, (1.6, 4.0, 5.0), M_HOLE)
    g.ell(mouth + arr((-0.4, 0, 0)), (1.8, 4.6, 5.6), VEIN)
    for a_ in np.linspace(0, 2 * np.pi, 9, endpoint=False):
        spike(g, mouth + arr((0.6, np.sin(a_) * 4.0, np.cos(a_) * 5.0)), mouth + arr((2.6, np.sin(a_) * 2.6, np.cos(a_) * 3.2)), 0.4, BONE)
    rnd = np.random.RandomState(29)
    for i in range(3 + t):                                                                         # the tendrils
        z = rnd.uniform(-12, 12)
        pts = [mouth + arr((0, -3.0, z * 0.2)), arr((14.0, 0.6, z)), arr((17.0, 0.6, z + rnd.uniform(-3, 3)))]
        for a, b in zip(pts, pts[1:]):
            g.cyl(a, b, 0.5, FLESH, r1=0.3, seg=5)
    g.ell(arr((13.0, 1.4, -4.0)), (2.6, 1.4, 1.6), BONE)                                            # a carcass
    g.cyl(arr((13.0, 1.6, -4.0)), arr((16.0, 1.2, -6.0)), 0.4, BONE, seg=5)
    return G


def val(G, t):
    """Хитиновый вал: a ridge of overlapping chitin plates across the front of its ground, spikes forward."""
    g = G["m"]
    creep(g, t, 18.0, seed=39)
    g.ell(arr((2.0, 3.0, 0)), (6.0, 6.0 + t, 17.0), FLESH)
    rnd = np.random.RandomState(41)
    for i in range(9 + 3 * t):
        z = -15.0 + 30.0 * i / (8 + 3 * t)
        h = 9.0 + 2 * t + rnd.uniform(-1.5, 1.5)
        p = arr((3.0 + rnd.uniform(-1, 1), h * 0.55, z))
        g.box(p, (2.0, h, 4.4), CHITIN if i % 2 else CHITIN_D, rot_z(-0.25) @ rot_x(rnd.uniform(-0.15, 0.15)))
        spike(g, p + arr((1.0, h * 0.3, 0)), p + arr((4.0 + t, h * 0.25, 0)), 0.6, BONE)
    for z in (-12.0, 0.0, 12.0):
        g.cyl(arr((-6.0, 0, z)), arr((1.0, 8.0, z)), 1.2, CHITIN_D, r1=0.6, seg=6)
    if t >= 3:
        for z in np.linspace(-12, 12, 5):
            G["fx"].ell(arr((4.6, 5.0, z)), (0.3, 1.6, 0.6), VEIN)
    return G


def zheleza(G, t):
    """Железа: a swollen gland on a stalk, an acid spout to the front dripping, the ground under it burnt."""
    g = G["m"]
    creep(g, t, 15.0, seed=45)
    g.ell(arr((6.0, 0.5, 0)), (8.0, 0.4, 7.0), Mat(ramp("#141408", "#262410", "#3a3a14", "#54561c", "#787a2a")))
    g.cyl(arr((-2.0, 0, 0)), arr((-2.0, 8.0, 0)), 3.4, FLESH, r1=2.4, seg=10)
    s = 1.0 + 0.15 * (t - 1)
    c = arr((-2.0, 14.0, 0))
    g.ell(c, (8.0 * s, 7.0 * s, 7.0 * s), ACID if t >= 3 else SLIME)
    g.ell(c, (8.3 * s, 6.0 * s, 7.3 * s), MEMBRANE)
    for a_ in np.linspace(0, 2 * np.pi, 6, endpoint=False):
        g.cyl(c + arr((np.cos(a_) * 7.5 * s, -4.0, np.sin(a_) * 6.8 * s)), c + arr((np.cos(a_) * 6 * s, 5.0, np.sin(a_) * 5 * s)), 0.4, VEIN, seg=5)
    sp = c + arr((7.5 * s, 1.0, 0))
    g.cyl(sp, sp + arr((5.0, -1.0, 0)), 1.4, CHITIN, r1=0.8, seg=8)
    G["fx"].ell(sp + arr((5.4, -1.6, 0)), (0.6, 1.2, 0.6), ACID)
    G["fx"].ell(sp + arr((5.6, -6.0, 0)), (0.4, 0.8, 0.4), ACID)
    plates(g, c, (8.3 * s, 6.0 * s, 7.3 * s), 4 + 3 * t, CHITIN_D, seed=47, spikes=t, front=True)
    return G


def korneed(G, t):
    """Корнеед: a bulb sunk in the ground on a vein, roots boring down round it, its maw on top sucking."""
    g = G["m"]
    creep(g, t, 15.0, seed=57)
    c = arr((0, 6.0, 0))
    g.ell(c, (7.0 + t, 7.0 + t, 7.0 + t), FLESH)
    plates(g, c, (7.0 + t,) * 3, 6 + 3 * t, CHITIN, seed=59, spikes=t, front=True)
    rnd = np.random.RandomState(61)
    for i in range(6 + 2 * t):                                                                    # the roots
        a_ = 2 * np.pi * i / (6 + 2 * t) + rnd.uniform(-0.2, 0.2)
        p0 = c + arr((np.cos(a_) * 6, -3.0, np.sin(a_) * 6))
        p1 = arr((np.cos(a_) * 13, 0.4, np.sin(a_) * 12))
        g.cyl(p0, p1, 1.0, CHITIN_D, r1=0.35, seg=6)
    top = c + arr((0, 7.0 + t, 0))
    g.ell(top, (3.0, 1.0, 3.0), M_HOLE)
    for a_ in np.linspace(0, 2 * np.pi, 6, endpoint=False):
        spike(g, top + arr((np.cos(a_) * 2.6, 0, np.sin(a_) * 2.6)), top + arr((np.cos(a_) * 3.6, 2.4, np.sin(a_) * 3.6)), 0.4, BONE)
    if t >= 2:
        G["fx"].ell(top + arr((0, 0.8, 0)), (1.0, 0.6, 1.0), ORE)
    return G


def inkubator(G, t):
    """Инкубатор (Матка): a warm dome of membrane, ribbed with chitin, the eggs inside pressing against its skin and
    glowing through it; veins over it; eggs laid at its foot."""
    g = G["m"]
    creep(g, t, 17.0, seed=65)
    c = arr((-1.0, 3.0, 0))
    radii = (11.0 + t, 10.0 + t, 10.0 + t)
    g.ell(c, radii, MEMBRANE)
    rnd = np.random.RandomState(66)
    for i in range(5 + 3 * t):
        p, nn = surf(c, radii, rnd.uniform(-0.45 * np.pi, 0.9 * np.pi), rnd.uniform(0.1, 1.1))
        g.ell(p - nn * 0.3, (1.8, 0.9, 1.4), VEIN if (i + t) % 3 else EGG, align(nn))
    ribs(g, c, radii, (-0.55, 0.0, 0.55), CHITIN, r=0.7, pad=0.4)
    g.ell(c + arr((0, radii[1] + 0.2, 0)), (3.0, 1.2, 3.0), CHITIN_D)
    for i in range(6):
        p = arr((13.0 + (i % 3) * 2.0, 1.4, -4.0 + (i // 3) * 3.0 + (i % 3)))
        g.ell(p, (1.1, 1.4, 1.1), EGG)
    return G


def psi(G, t):
    """Пси-шпиль (Разум улья): a twisted spire of chitin, psi crystals growing out of it, the topmost lit violet."""
    g = G["m"]
    creep(g, t, 14.0, seed=69)
    g.ell(arr((0, 0, 0)), (10.0, 5.0, 9.0), CHITIN_D)
    H = 30.0 + 3 * t
    n = 10
    for i in range(n):
        y0, y1 = H * i / n, H * (i + 1) / n
        r0, r1 = 5.0 * (1 - i / n) + 0.6, 5.0 * (1 - (i + 1) / n) + 0.6
        tw = i * 0.5
        g.cyl(arr((np.cos(tw) * 0.8, y0, np.sin(tw) * 0.8)), arr((np.cos(tw + 0.5) * 0.8, y1, np.sin(tw + 0.5) * 0.8)), r0, CHITIN if i % 2 else CHITIN_D, r1=r1, seg=8)
    rnd = np.random.RandomState(71)
    for i in range(4 + 2 * t):
        y = rnd.uniform(4, H * 0.8)
        a_ = rnd.uniform(0, 2 * np.pi)
        r = 5.0 * (1 - y / H) + 0.6
        p = arr((np.cos(a_) * r, y, np.sin(a_) * r))
        d = unit(arr((np.cos(a_), 0.8, np.sin(a_))))
        g.cyl(p, p + d * rnd.uniform(3, 5), 0.9, PSI, r1=0.1, seg=6)
    top = arr((0, H + 1.0, 0))
    g.cyl(top - arr((0, 1.0, 0)), top + arr((0, 4.0, 0)), 1.6, PSI, r1=0.1, seg=6)
    G["fx"].ell(top + arr((0, 1.0, 0)), (1.6, 2.4, 1.6), PSI)
    if t >= 3:
        for i in range(3):
            a_ = 2 * np.pi * i / 3
            G["fx"].ell(top + arr((np.cos(a_) * 4, -2.0 + i, np.sin(a_) * 4)), (0.5, 0.5, 0.5), PSI)
    return G


def zheludok(G, t):
    """Желудок (Пожиратель): a huge stomach sac on the ground, a ring of teeth round its gullet on top, gorged."""
    g = G["m"]
    creep(g, t, 17.0, seed=73)
    s = 1.0 + 0.1 * (t - 1)
    c = arr((-1.0, 8.0 * s, 0))
    g.ell(c, (13.0 * s, 9.0 * s, 12.0 * s), FLESH)
    for k in np.linspace(-0.7, 0.7, 4):
        g.ell(c + arr((k * 10 * s, 0, 0)), (1.0, 9.2 * s, 12.2 * s), CHITIN_D)
    gul = c + arr((4.0 * s, 8.0 * s, 0))
    g.cyl(gul - arr((0, 1.0, 0)), gul + arr((0, 2.0, 0)), 4.0 * s, FLESH, r1=3.0 * s, seg=12)
    g.cyl(gul + arr((0, 1.9, 0)), gul + arr((0, 2.1, 0)), 2.8 * s, M_HOLE, seg=12)
    for a_ in np.linspace(0, 2 * np.pi, 10, endpoint=False):
        spike(g, gul + arr((np.cos(a_) * 3.0 * s, 2.0, np.sin(a_) * 3.0 * s)), gul + arr((np.cos(a_) * 2.0 * s, 4.6, np.sin(a_) * 2.0 * s)), 0.5, BONE)
    for i in range(3 + t):
        g.cyl(c + arr((-6 + i * 4.0, -6.0 * s, 11.0 * s)), c + arr((-4 + i * 4.0, 4.0 * s, 11.6 * s)), 0.4, VEIN, seg=5)
    return G


def sporovnik(G, t):
    """Споровник (Чума): a growth of fungal caps on a rotting stump, spore clouds puffing off the caps."""
    g = G["m"]
    creep(g, t, 15.0, seed=77)
    g.cyl(arr((-1.0, 0, 0)), arr((-1.0, 8.0, 0)), 5.0, CHITIN_D, r1=4.0, seg=10)
    caps = ((0.0, 14.0, 0.0, 7.0), (6.0, 9.0, 6.0, 4.6), (-6.0, 10.0, -5.0, 4.4), (7.0, 6.0, -6.0, 3.4), (-7.0, 7.0, 7.0, 3.2))[:3 + t - 1]
    for i, (x, y, z, r) in enumerate(caps):
        r = r * (1.0 + 0.08 * (t - 1))
        g.cyl(arr((x * 0.5, 4.0, z * 0.5)), arr((x, y, z)), 0.9, BONE, seg=6)
        g.ell(arr((x, y + 1.0, z)), (r, r * 0.5, r), SPORE)
        g.ell(arr((x, y + 0.6, z)), (r * 0.9, 0.3, r * 0.9), FLESH)
        for k in range(3):
            a_ = k * 2.1 + i
            g.ell(arr((x + np.cos(a_) * r * 0.5, y + 1.0 + r * 0.42, z + np.sin(a_) * r * 0.5)), (0.6, 0.3, 0.6), BONE)
    for i in range(2 + t):
        G["fx"].ell(arr((1.0 * i - 1.0, 18.0 + 3 * i, 0.5 * i)), (1.6 + 0.5 * i, 1.4 + 0.4 * i, 1.6 + 0.5 * i),
                    Mat(ramp("#1a2a10", "#30481c", "#4e6c2c", "#78983e", "#a8c45a"), dither=True))
    return G


# ---------------------------------------------------------------- the ruins
def ruin(G, foundry, big=False):
    """What a fallen building leaves: the Foundry's — a heap of brick and bent iron, a beam sticking out, smoke; the
    swarm's — a burst husk of chitin, its sac torn, slime spilled."""
    g = G["m"]
    s = 1.5 if big else 1.0
    rnd = np.random.RandomState(83 if foundry else 89)
    if foundry:
        g.ell(arr((0, 1.0, 0)), (13.0 * s, 3.0 * s, 12.0 * s), EARTH)
        for i in range(int(26 * s)):
            p = arr((rnd.uniform(-11, 11) * s, 0, rnd.uniform(-10, 10) * s))
            p[1] = 1.5 + 3.5 * s * max(0.0, 1 - (p[0] ** 2 + p[2] ** 2) / (120 * s * s)) + rnd.uniform(0, 1)
            if i % 3:
                g.box(p, (rnd.uniform(1.5, 3), rnd.uniform(1, 2), rnd.uniform(1.5, 3)), BRICK if i % 2 else STONE, rot_y(rnd.uniform(0, 3)) @ rot_z(rnd.uniform(-0.5, 0.5)))
            else:
                g.box(p, (rnd.uniform(3, 6), 0.5, 0.9), M_DIRON, rot_y(rnd.uniform(0, 3)) @ rot_z(rnd.uniform(-0.8, 0.8)))
        g.cyl(arr((-3.0, 1.0, 2.0)) * s, arr((4.0, 9.0, -1.0)) * s, 0.8, M_DIRON, seg=6)
        g.cyl(arr((2.0, 1.0, -5.0)) * s, arr((-2.0, 6.0, -8.0)) * s, 0.6, LOG, seg=6)
        for i in range(3):
            G["fx"].ell(arr((1.0 * i, 8.0 + 3.0 * i, -1.0)) * arr((1, s, 1)), (1.6 + 0.4 * i, 1.8, 1.6 + 0.4 * i), SMOKE)
    else:
        g.ell(arr((0, 0.4, 0)), (14.0 * s, 0.5, 13.0 * s), SLIME)
        g.ell(arr((0, 1.5, 0)), (10.0 * s, 2.5 * s, 9.0 * s), FLESH)
        for i in range(int(14 * s)):
            a_ = rnd.uniform(0, 2 * np.pi)
            r = rnd.uniform(3, 10) * s
            p = arr((np.cos(a_) * r, 2.0 + rnd.uniform(0, 2), np.sin(a_) * r))
            g.ell(p, (2.4, 0.8, 2.0), CHITIN if i % 2 else CHITIN_D)
            if i % 4 == 0:
                spike(g, p, p + arr((np.cos(a_) * 2, 2.5, np.sin(a_) * 2)), 0.5, BONE)
    return G


FOUNDRY = {"liteynya": liteynya, "stapel": stapel, "gorn": gorn_b, "bashnya": bashnya, "stena": stena_b, "sklad": sklad,
           "yama": yama, "generator": generator, "shakhta": shakhta, "dok": dok, "tesla": tesla, "svalka": svalka,
           "bastion": bastion}
SWARM = {"uley": uley, "kladka": kladka, "gnezdo": gnezdo, "kormovaya": kormovaya, "val": val, "zheleza": zheleza,
         "korneed": korneed, "inkubator": inkubator, "psi": psi, "zheludok": zheludok, "sporovnik": sporovnik}
CORES = ("liteynya", "uley")


def parts(key, t):
    G = Parts()
    (FOUNDRY.get(key) or SWARM[key])(G, t)
    return G


def canvas(key):
    """The canvas a building is rendered on (model units at k=1: w, h, its ground point): a core is bigger."""
    return (150, 120, 75, 92) if key in CORES else (110, 100, 55, 76)


def rim(key):
    return "#b8bcc6" if key in FOUNDRY else "#c48a9a"


def sprite(key, t, ruined=False, k=K):
    G = Parts()
    if ruined:
        ruin(G, key in FOUNDRY, key in CORES)
    else:
        (FOUNDRY.get(key) or SWARM[key])(G, t)
    cw, ch, cx, cy = canvas(key)
    w, h, ox, oy = int(cw * k), int(ch * k), int(cx * k), int(cy * k)
    spr = rim_light(render(G.model().scaled(k), w, h, ox, oy, **STYLE1), col=rim(key), k=0.55)
    spr.ox, spr.oy = ox, oy
    return spr


def crop(spr):
    """RGBA cropped to what is drawn, and its ground point in it."""
    a = spr.a if spr.a.dtype == bool else spr.a > 0
    ys, xs = np.nonzero(a)
    y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    rgba = np.zeros((y1 - y0, x1 - x0, 4), np.uint8)
    rgba[..., :3] = np.clip(spr.rgb[y0:y1, x0:x1], 0, 255).astype(np.uint8)
    rgba[..., 3] = a[y0:y1, x0:x1] * 255
    return rgba, int(spr.ox - x0), int(spr.oy - y0)


def bake(manifest, keys=None):
    """sprites/base/<key>_<1..3>.png and the ruins into `manifest` (one ruin a class, a core's bigger)."""
    from PIL import Image
    sprites = manifest.setdefault("sprites", {})
    os.makedirs(os.path.join(DST, "sprites", "base"), exist_ok=True)
    n = 0

    def save(nm, got):
        nonlocal n
        rgba, ox, oy = got
        Image.fromarray(rgba, "RGBA").save(os.path.join(DST, "sprites", nm + ".png"))
        sprites[nm] = dict(file=f"sprites/{nm}.png", w=int(rgba.shape[1]), h=int(rgba.shape[0]), ox=ox, oy=oy)
        n += 1

    for key in keys or list(FOUNDRY) + list(SWARM):
        for t in (1, 2, 3):
            save(f"base/{key}_{t}", crop(sprite(key, t)))
    if keys is None:
        for key, nm in (("liteynya", "liteynya"), ("uley", "uley"), ("stapel", "foundry"), ("kladka", "swarm")):
            save(f"base/{nm}_ruin", crop(sprite(key, 1, ruined=True)))
    return n


if __name__ == "__main__":
    import sys
    from PIL import Image
    from paths import out
    keys = sys.argv[1:] or list(FOUNDRY) + list(SWARM)
    rows = []
    for key in keys:
        row = []
        for t, ru in ((1, False), (2, False), (3, False), (1, True)):
            im = sprite(key, t, ru, k=2.0).image(1)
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
    sheet.save(out("base_check.png"))
    print(out("base_check.png"))
