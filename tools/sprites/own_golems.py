"""The Foundry leaders' own golems (docs/DEFENSE.md, «Свои бойцы лидеров»): each cast only by its leader. They share the
small mason's skeleton (golems_h.MASON: its proportions, its poses, the hammer's swing), and each has its own paint, its
own back unit, head and tools, so that its silhouette tells it from the others:

- Подносчик (the Father's): blued steel, a tall hod of armour plates on its back, a welding visor, a riveting hammer
  and a plate carried in the other hand;
- Наследник (the Father's): the Colossus's gunmetal with his red stripes and three red eyes, twin exhausts, a cleaver;
- Подопытный (the Inventor's): patchwork limbs, staples across the chest, a glass tank of green glow on its back with
  hoses to the head, one big lens, a piston fist and a clamp;
- Динамо (the Inventor's): brass, a copper-wound drum across its back between two porcelain posts with an arc, a
  lamp head, two electrodes;
- Сборный (the Maniac's): rust and mismatched limbs, a heap of junk bolted on its back — a wheel, a pipe, gears —
  a bucket for a helmet, a hook and a saw disc;
- Смертник (the Maniac's): a small runner with a powder keg strapped on, a lit fuse on top, a match in its hand;
- Требушет (the Architect's): sandstone and timber, a throwing beam over its shoulder with a sling and a stone
  counterweight, a rangefinder head, a stone in its hand.

    python3 tools/sprites/own_golems.py         -> out/own_golems.png (each at rest and striking) and the clip check
"""
import os
import numpy as np
from kit import ramp
from r3d import Mat, rot_z, rot_x
from golem6 import M_IRON, M_DIRON, M_STEEL, M_RUST, M_HOSE, M_GLASS, emissive, tbox
from humanoid import arr, unit, fist
import golems_h as GH
from golems_h import (MASON, MASON_CORE, STONE, pauldron, grip_dir, sparks, puffs, broken_pose, WARN, OPTIC, ENERGY,
                      ARC, COPPER, BRASS, MADG, RUST_P, PATCH_G, PATCH_B, SAW, PORC, GUNMETAL)

BLUED = ramp("#10141a", "#202832", "#34404e", "#506072", "#7a8ca0")
OCHRE_W = ramp("#1e140a", "#3a2814", "#5e4222", "#866036", "#b08a56")
SANDSTONE = Mat(ramp("#2a2216", "#4a3e2a", "#706044", "#988664", "#c0b08a"), noise=0.1)
TIMBER = Mat(ramp("#1a0e06", "#34200e", "#54361a", "#7a522a", "#a27440"), noise=0.08)
KEG = Mat(ramp("#1c1008", "#38200e", "#5a3616", "#7e5022", "#a86e34"), noise=0.06)
FUSE = emissive("fire", 6, 0.8)


# ---------------------------------------------------------------- the shared frame: the mason's chest, a head, a back
def frame_torso(head, back):
    def torso(G, P, S):
        MASON_CORE.build(G, P, grate=True, fins=2, gauge=False)
        hd = G["head"]
        tbox(hd, (0.4, 27.6, 0), (6.0, 7.4), (4.4, 5.2), 1.4, M_DIRON)
        hc = arr((2.0, 30.6, 0))
        tbox(hd, hc, (4.8, 4.4), (4.2, 3.8), 4.0, P)
        tbox(hd, hc + arr((1.0, -1.3, 0)), (2.6, 3.6), (2.2, 3.2), 2.0, M_IRON)
        head(hd, hc, P)
        back(G["back"], P, G)
        for s, key in ((1, "pauldron_n"), (-1, "pauldron_f")):
            pauldron(G, key, S["sh"] * arr((1, 1, s)) + (0, 1.0, 0), s, P, r=(3.6, 2.4, 3.2), layers=1)
    return torso


def eyes(hd, hc, mat, zs=(-0.95, 0.95)):
    for z in zs:
        hd.box(hc + arr((2.2, 0.4, z)), (0.4, 0.5, 1.0), mat)


def hod_frame(bk, top=31.0):
    for z in (-3.6, 3.6):
        bk.cyl((-4.6, 19.6, z), (-5.6, top, z), 0.5, M_DIRON, seg=6)
        bk.cyl((-9.4, 20.6, z), (-10.0, top - 0.6, z), 0.5, M_DIRON, seg=6)
    bk.box((-7.3, 20.4, 0), (5.4, 0.6, 7.8), M_IRON)


# ---------------------------------------------------------------- heads
def head_visor(hd, hc, P):
    eyes(hd, hc, emissive("fire", 5, 0.55))
    hd.box(hc + arr((2.3, 0.6, 0)), (0.5, 1.6, 4.0), M_GLASS)                   # the welding visor, down
    hd.box(hc + arr((1.6, 2.2, 0)), (1.6, 0.6, 4.2), M_DIRON)                   # its hinge bar


def head_tri(hd, hc, P):
    eyes(hd, hc, OPTIC, zs=(-1.3, 0.0, 1.3))
    hd.box(hc + arr((1.9, 1.3, 0)), (1.2, 0.8, 4.4), M_DIRON)
    for z in (-1.4, 0.0, 1.4):                                                   # a low comb of blades
        hd.box(hc + arr((-0.4 + 0.3 * abs(z), 2.6, z)), (2.6, 0.9, 0.4), M_STEEL)


def head_lens(hd, hc, P):
    hd.cyl(hc + arr((2.0, 0.5, 0.6)), hc + arr((3.0, 0.5, 0.6)), 1.3, M_DIRON, seg=10)
    hd.cyl(hc + arr((2.9, 0.5, 0.6)), hc + arr((3.2, 0.5, 0.6)), 1.0, MADG, seg=10)
    for i in range(3):                                                           # staples across the brow
        hd.box(hc + arr((1.8, 1.9, -1.6 + 0.9 * i)), (0.5, 0.9, 0.3), M_STEEL)


def head_lamp(hd, hc, P):
    eyes(hd, hc, ENERGY)
    hd.cyl(hc + arr((0.2, 2.0, 0)), hc + arr((0.2, 2.8, 0)), 1.0, M_DIRON, seg=8)
    hd.ell(hc + arr((0.2, 3.5, 0)), (0.9, 0.9, 0.9), ENERGY)


def head_bucket(hd, hc, P):
    eyes(hd, hc, emissive("fire", 5, 0.55), zs=(-0.9,))
    hd.box(hc + arr((2.2, 0.4, 0.9)), (0.4, 0.7, 0.7), M_GLASS)                 # a goggle lens, one eye
    hd.cyl(hc + arr((0.0, 1.6, 0)), hc + arr((-0.3, 3.4, 0)), 2.6, M_RUST, r1=2.2, seg=10)   # the bucket


def head_fuse(hd, hc, P):
    eyes(hd, hc, emissive("fire", 5, 0.55))
    hd.box(hc + arr((1.9, 1.3, 0)), (1.2, 0.8, 4.4), M_DIRON)


def head_sight(hd, hc, P):
    eyes(hd, hc, emissive("fire", 5, 0.55))
    hd.cyl(hc + arr((0.6, 1.5, -3.2)), hc + arr((0.6, 1.5, 3.2)), 0.55, M_DIRON, seg=8)   # the rangefinder bar
    for z in (-3.3, 3.3):
        hd.cyl(hc + arr((0.6, 1.5, z)), hc + arr((1.6, 1.5, z)), 0.5, M_GLASS, seg=8)


# ---------------------------------------------------------------- backs
def back_plates(bk, P, G):
    hod_frame(bk, top=35.0)
    for i in range(6):                                                           # armour plates stacked on edge
        y = 21.6 + i * 2.2
        bk.box((-7.3 + 0.2 * (i % 2), y, 0.3 * ((i % 3) - 1)), (4.4, 1.0, 6.6), M_STEEL if i % 2 else M_IRON)
        bk.box((-5.1, y, 2.8), (0.3, 0.4, 0.4), M_DIRON)                        # its rivet


def back_exhausts(bk, P, G):
    for z in (-2.2, 2.2):
        bk.cyl((-4.8, 20.0, z), (-5.8, 33.0, z), 0.9, M_DIRON, seg=8)
        bk.cyl((-5.8, 33.0, z), (-6.0, 34.2, z), 1.1, M_IRON, seg=8)
    bk.box((-5.4, 24.0, 0), (1.2, 6.0, 2.8), WARN)                             # the red stripe down the back
    ch = G["chest"]
    ch.box((MASON_CORE.front(23.4) + 0.2, 23.4, 0), (0.4, 6.0, 1.2), WARN)      # and down the breast


def back_tank(bk, P, G):
    bk.cyl((-7.2, 19.8, 0), (-7.2, 21.0, 0), 3.4, M_DIRON, seg=12)
    bk.cyl((-7.2, 21.0, 0), (-7.2, 29.0, 0), 3.0, M_GLASS, seg=12)
    bk.cyl((-7.2, 21.4, 0), (-7.2, 27.6, 0), 2.4, MADG, seg=12)                 # the green glow it is fed with
    bk.cyl((-7.2, 29.0, 0), (-7.2, 30.0, 0), 3.4, M_DIRON, seg=12)
    for z in (-1.8, 1.8):                                                        # hoses from the lid to the neck
        bk.cyl((-6.6, 30.0, z), (-4.9, 31.6, z * 0.6), 0.45, M_HOSE, seg=6)
    ch = G["chest"]
    for i in range(4):                                                           # surgical staples across the breast
        ch.box((MASON_CORE.front(22.0 + i * 1.3) + 0.15, 22.0 + i * 1.3, -1.8 + 1.2 * i), (0.3, 0.4, 1.8), M_STEEL, rot_x(0.6))


def back_drum(bk, P, G):
    bk.cyl((-7.4, 25.4, -4.4), (-7.4, 25.4, 4.4), 3.2, BRASS, seg=14)
    for i in range(5):                                                           # the copper windings
        z = -3.2 + i * 1.6
        bk.cyl((-7.4, 25.4, z - 0.35), (-7.4, 25.4, z + 0.35), 3.45, COPPER, seg=14)
    bk.cyl((-7.4, 25.4, -4.6), (-7.4, 25.4, 4.6), 1.0, ENERGY, seg=10)         # the glowing axle
    for z in (-3.0, 3.0):                                                        # porcelain posts, an arc between them
        bk.cyl((-7.4, 28.6, z), (-7.4, 32.4, z), 0.7, PORC, seg=8)
        bk.ell((-7.4, 32.8, z), (0.6, 0.6, 0.6), COPPER)
    bk.cyl((-7.4, 33.0, -2.5), (-7.4, 33.6, 0.0), 0.25, ARC, seg=6)
    bk.cyl((-7.4, 33.6, 0.0), (-7.4, 33.0, 2.5), 0.25, ARC, seg=6)
    hod_frame(bk, top=22.0)


def back_junk(bk, P, G):
    hod_frame(bk, top=29.0)
    bk.cyl((-8.0, 25.0, -4.0), (-8.0, 25.0, -3.0), 3.0, M_RUST, seg=10)        # a cart wheel
    bk.cyl((-8.0, 25.0, -4.1), (-8.0, 25.0, -2.9), 0.8, M_DIRON, seg=8)
    bk.cyl((-6.2, 21.6, 2.6), (-9.6, 33.6, 1.4), 0.7, M_IRON, seg=8)           # a pipe stuck up
    for (c, r) in (((-7.0, 29.4, 1.6), 1.6), ((-8.6, 22.6, 2.2), 1.3)):        # gears
        bk.cyl(arr(c) + (0, 0, -0.35), arr(c) + (0, 0, 0.35), r, M_STEEL, seg=10)
    bk.box((-7.0, 23.0, 0.0), (3.6, 2.6, 3.0), Mat(PATCH_B))                    # a crate
    bk.box((-6.2, 31.6, -1.0), (0.5, 3.2, 0.5), M_STEEL, rot_z(0.4))           # a blade for a trophy


def back_keg(bk, P, G):
    bk.cyl((-7.0, 19.8, 0), (-7.0, 30.4, 0), 3.4, KEG, seg=14)
    for y in (20.6, 25.1, 29.6):
        bk.cyl((-7.0, y - 0.35, 0), (-7.0, y + 0.35, 0), 3.6, M_IRON, seg=14)
    bk.cyl((-7.0, 30.4, 0), (-6.4, 33.0, 0.6), 0.25, M_HOSE, seg=6)           # the fuse
    bk.ell((-6.3, 33.3, 0.65), (0.5, 0.5, 0.5), FUSE)                           # lit
    for z in (-2.6, 2.6):                                                       # the straps over the shoulders
        bk.box((-4.4, 25.0, z), (0.6, 9.0, 0.8), M_HOSE)


def back_beam(bk, P, G):
    hod_frame(bk, top=27.0)
    bk.box((-7.3, 23.0, 0), (4.6, 4.6, 6.0), STONE)                            # the counterweight, a dressed stone
    bk.cyl((-6.6, 26.0, -4.2), (-6.6, 26.0, 4.2), 0.7, M_DIRON, seg=8)         # the pivot
    beam_top = arr((-2.0, 41.0, 0.0))
    bk.cyl((-8.6, 21.0, 0), beam_top, 0.8, TIMBER, seg=8)                       # the throwing beam, over the shoulder
    bk.cyl(beam_top, beam_top + (2.6, -4.0, 0), 0.2, M_HOSE, seg=6)            # the sling's rope
    bk.ell(beam_top + (2.8, -4.6, 0), (1.0, 0.8, 1.0), TIMBER)                  # its pouch, a stone in it
    for z in (-3.2, 3.2):
        bk.box((-6.6, 26.0, z), (1.2, 1.2, 0.6), M_IRON)


# ---------------------------------------------------------------- tools
def haft(G, side, sh, el, w, s, P, A, dirkey, default, th=0.95):
    u = grip_dir(w - el, arr(A.get(dirkey, default)))
    hand, h, u = fist(G, "hand_" + side, w, w - el, u, s, P, th=th)
    f = unit(arr(A.get("face", (1.0, 0.0, 0.0))))
    f = unit(f - u * (f @ u))
    R = np.column_stack([f, u, np.cross(f, u)])
    return hand, u, f, R, G["item_" + side]


def cleaver(G, side, sh, el, w, s, P, A, S):
    hand, u, f, R, g = haft(G, side, sh, el, w, s, P, A, "hammer_dir", (0.3, -0.95, 0.0))
    g.cyl(hand - u * 2.2, hand + u * 2.6, 0.6, M_DIRON, seg=6)
    g.box(hand + u * 2.9, (2.4, 0.6, 1.2), M_STEEL, R)                          # the guard
    blade = hand + u * 7.6
    g.box(blade, (2.6, 8.6, 0.5), M_STEEL, R)                                   # a broad cleaver blade
    g.box(blade + f * 1.2, (0.4, 8.6, 0.6), WARN, R)                            # its red-hot edge stripe
    return dict(face=blade + u * 4.0 + f * 1.3, hc=blade, f=f)


def rivet_hammer(G, side, sh, el, w, s, P, A, S):
    hand, u, f, R, g = haft(G, side, sh, el, w, s, P, A, "hammer_dir", (0.3, -0.95, 0.0))
    g.cyl(hand - u * 2.0, hand + u * 5.4, 0.5, M_DIRON, seg=6)
    hc = hand + u * 6.4
    g.box(hc, (3.2, 2.0, 2.0), M_IRON, R)
    g.cyl(hc + f * 1.6, hc + f * 3.0, 0.6, M_STEEL, seg=6)                      # the rivet set
    return dict(face=hc + f * 3.1, hc=hc, f=f)


def carried_plate(G, side, sh, el, w, s, P, A, S):
    hand, u, f, R, g = haft(G, side, sh, el, w, s, P, A, "trowel_dir", (0.2, -0.98, 0.0))
    g.cyl(hand - u * 1.6, hand + u * 1.8, 0.45, M_DIRON, seg=6)                 # the plate's handle
    g.box(hand + u * 1.6 - f * 0.9, (0.6, 8.0, 5.6), Mat(BLUED), R)            # an armour plate held edge-down
    return dict()


def piston_fist(G, side, sh, el, w, s, P, A, S):
    hand, u, f, R, g = haft(G, side, sh, el, w, s, P, A, "hammer_dir", (0.3, -0.95, 0.0))
    g.cyl(hand - u * 1.8, hand + u * 3.6, 0.9, M_IRON, seg=8)                   # the cylinder
    g.cyl(hand + u * 3.6, hand + u * 5.6, 0.55, M_STEEL, seg=8)                 # the rod
    hc = hand + u * 6.6
    g.box(hc, (2.6, 2.0, 2.6), M_DIRON, R)                                      # the ram's head
    g.cyl(hand, hand + u * 3.0 + f * 1.4, 0.3, M_HOSE, seg=6)                   # its hose
    return dict(face=hc + f * 1.4, hc=hc, f=f)


def clamp(G, side, sh, el, w, s, P, A, S):
    hand, u, f, R, g = haft(G, side, sh, el, w, s, P, A, "trowel_dir", (0.2, -0.98, 0.0))
    g.cyl(hand - u * 1.6, hand + u * 2.4, 0.55, M_IRON, seg=6)
    for k in (-1, 1):                                                           # two jaws
        g.box(hand + u * 4.0 + f * 0.9 * k, (0.5, 3.4, 1.4), M_STEEL, R @ rot_z(0.25 * k))
    return dict()


def electrode(G, side, sh, el, w, s, P, A, S):
    hand, u, f, R, g = haft(G, side, sh, el, w, s, P, A, "hammer_dir" if side == "n" else "trowel_dir", (0.3, -0.95, 0.0))
    g.cyl(hand - u * 1.6, hand + u * 2.6, 0.55, M_DIRON, seg=6)
    g.cyl(hand + u * 2.6, hand + u * 3.2, 0.9, PORC, seg=8)
    tip = hand + u * 5.4
    g.cyl(hand + u * 3.2, tip, 0.35, COPPER, seg=6)
    g.ell(tip, (0.55, 0.55, 0.55), ENERGY)
    return dict(face=tip, hc=tip, f=f)


def hook(G, side, sh, el, w, s, P, A, S):
    hand, u, f, R, g = haft(G, side, sh, el, w, s, P, A, "hammer_dir", (0.3, -0.95, 0.0))
    g.cyl(hand - u * 2.0, hand + u * 6.0, 0.5, M_RUST, seg=6)
    top = hand + u * 6.0
    g.cyl(top, top + f * 2.2 + u * 1.0, 0.45, M_STEEL, seg=6)                   # the hook's bend
    g.cyl(top + f * 2.2 + u * 1.0, top + f * 2.6 - u * 1.2, 0.4, M_STEEL, r1=0.1, seg=6)
    return dict(face=top + f * 2.6 - u * 1.2, hc=top, f=f)


def saw_disc(G, side, sh, el, w, s, P, A, S):
    hand, u, f, R, g = haft(G, side, sh, el, w, s, P, A, "trowel_dir", (0.2, -0.98, 0.0))
    g.cyl(hand - u * 1.6, hand + u * 2.8, 0.5, M_DIRON, seg=6)
    c = hand + u * 5.2
    n = np.cross(f, u)
    g.cyl(c - n * 0.2, c + n * 0.2, 2.6, SAW, seg=14)
    g.cyl(c - n * 0.35, c + n * 0.35, 0.6, M_DIRON, seg=8)
    return dict()


def match(G, side, sh, el, w, s, P, A, S):
    hand, u, f, R, g = haft(G, side, sh, el, w, s, P, A, "hammer_dir" if side == "n" else "trowel_dir", (0.3, -0.95, 0.0))
    g.cyl(hand - u * 1.2, hand + u * 2.8, 0.3, TIMBER, seg=6)
    g.ell(hand + u * 3.2, (0.5, 0.6, 0.5), FUSE)
    return dict(face=hand + u * 3.2, hc=hand + u * 3.2, f=f)


def empty_fist(G, side, sh, el, w, s, P, A, S):
    u = grip_dir(w - el, arr(A.get("trowel_dir", (0.2, -0.98, 0.0))))
    fist(G, "hand_" + side, w, w - el, u, s, P, th=0.95)
    return dict()


def held_stone(G, side, sh, el, w, s, P, A, S):
    hand, u, f, R, g = haft(G, side, sh, el, w, s, P, A, "hammer_dir", (0.3, -0.95, 0.0))
    g.cyl(hand - u * 1.2, hand + u * 1.6, 0.5, M_DIRON, seg=6)
    hc = hand + u * 3.6
    g.box(hc, (3.0, 3.0, 3.0), STONE, R)
    return dict(face=hc + f * 1.5, hc=hc, f=f)


# ---------------------------------------------------------------- the strikes
def strike_fx(kind):
    def fx(fx, A, info, S, ft):
        face = info["n"]["face"]
        near = ft < 0.5
        if kind == "arc":
            for i in range(4):
                fx.ell(face + arr((0.8 * i, 0.6 * (i % 2) - 0.3, 0.3 * (i - 1.5))), (0.35, 0.35, 0.35), ARC)
            sparks(fx, face, n=3, spread=1.6, ft=ft, seed=4, big=near)
            return
        if kind == "fire":
            for i in range(3):
                fx.ell(face + arr((0.6 * i, 0.5 * i, 0.0)), (0.9 - 0.2 * i, 0.9 - 0.2 * i, 0.9 - 0.2 * i), FUSE)
            puffs(fx, face + arr((0, 1.0, 0)), n=2, r=1.2, spread=1.8, ft=ft, seed=6)
            return
        sparks(fx, face, n=4, spread=1.8, ft=ft, seed=2, big=near)
        if A.get("ground", True):
            puffs(fx, arr((face[0], 0.3, face[2])), n=3, r=1.6, spread=2.6, ft=ft, seed=8)
    return fx


def spec(name, role, k, paint, head, back, item_n, item_f, fx="hit", paints=None):
    S = dict(MASON, name=name, role=role, k=k, paint=paint, torso=frame_torso(head, back), item_n=item_n, item_f=item_f,
             fx=strike_fx(fx), poses={p: dict(A) for p, A in MASON["poses"].items() if p != "broken"})
    if paints:
        S["paints"] = paints
    S["poses"]["broken"] = dict(broken_pose(S))
    return S


PODNOSCHIK = spec("Подносчик", "свой Отца колосса · 4", 1.45, BLUED, head_visor, back_plates, rivet_hammer, carried_plate)
NASLEDNIK = spec("Наследник", "свой Отца колосса · 5", 2.1, GUNMETAL, head_tri, back_exhausts, cleaver, empty_fist)
PODOPYTNY = spec("Подопытный", "свой Изобретателя · 5", 2.0, PATCH_B, head_lens, back_tank, piston_fist, clamp,
                 paints=dict(leg_n=Mat(PATCH_G), leg_f=Mat(RUST_P), arm_n=Mat(RUST_P), arm_f=Mat(PATCH_G)))
DINAMO = spec("Динамо", "свой Изобретателя · 4", 1.5, OCHRE_W, head_lamp, back_drum, electrode, electrode, fx="arc")
SBORNY = spec("Сборный", "свой Маньяка · 5", 2.1, RUST_P, head_bucket, back_junk, hook, saw_disc,
              paints=dict(leg_n=Mat(RUST_P), leg_f=Mat(PATCH_B), arm_n=Mat(PATCH_G), arm_f=Mat(RUST_P)))
SMERTNIK = spec("Смертник", "свой Маньяка · 2", 0.95, RUST_P, head_fuse, back_keg, match, empty_fist, fx="fire")
TREBUSHET = spec("Требушет", "свой Зодчего · 6", 2.5, OCHRE_W, head_sight, back_beam, held_stone, empty_fist)

ROSTER = [PODNOSCHIK, NASLEDNIK, PODOPYTNY, DINAMO, SBORNY, SMERTNIK, TREBUSHET]
BY_NAME = {S["name"]: S for S in ROSTER}
# the size each is cast at (units.ron) — the key of its sprites
SIZE = {"Подносчик": 4, "Наследник": 5, "Подопытный": 5, "Динамо": 4, "Сборный": 5, "Смертник": 2, "Требушет": 6}


if __name__ == "__main__":
    from PIL import Image
    poses = ("idle", "attack", "attack_level", "attack_high", "broken")
    bad = 0
    for S in ROSTER:
        for p in poses:
            r = GH.check(S, p)
            if r:
                bad += 1
                print(S["name"], p, r)
    tiles = [[GH.build(S, p, S["k"]) for p in ("idle", "attack")] for S in ROSTER]
    W = sum(max(t.rgb.shape[1] for t in row) for row in tiles) + 8 * len(tiles)
    H = max(t.rgb.shape[0] for row in tiles for t in row) * 2 + 16
    sheet = np.zeros((H, W, 4), np.uint8)
    sheet[..., :3] = (40, 44, 38)
    sheet[..., 3] = 255
    x = 4
    for row in tiles:
        y = 4
        for t in row:
            h, w = t.rgb.shape[:2]
            a = t.a[..., None]
            sheet[y:y + h, x:x + w, :3] = (sheet[y:y + h, x:x + w, :3] * (1 - a) + np.clip(t.rgb, 0, 255) * a).astype(np.uint8)
            y += h + 8
        x += max(t.rgb.shape[1] for t in row) + 8
    os.makedirs(os.path.join(os.path.dirname(os.path.abspath(__file__)), "out"), exist_ok=True)
    out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "out", "own_golems.png")
    Image.fromarray(sheet).resize((W * 3, H * 3), Image.NEAREST).save(out)
    print("clipping in", bad, "poses;", out)
