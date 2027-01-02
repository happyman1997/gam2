"""The swarm leaders' own bugs (docs/DEFENSE.md, «Свои бойцы лидеров»): each hatched only by its leader's hive, for
metal. Drawn flat as the swarm's bugs are (swarm_bugs.py: the rig, its bodies, the leader's chitin), each with an organ
of its own that no mutation grows, so that it reads as no body of the swarm's forms:

- Кормилица (the Mother's, size 2): a soft aphid's body, a cluster of cream eggs on its back bound in silk;
- Преторианка (the Mother's, size 2): the soldier caste, a golden crest-shield and gold plates down its abdomen;
- Пси-клещ (the Mind's, size 1): a tick — a flat round body on eight legs, one violet eye glowing on its back;
- Ретранслятор (the Mind's, size 2): a long abdomen, a flat dish on the thorax, two tall stalks with violet lights;
- Мясной мешок (the Devourer's, size 2): a body hung with one great raw sack, veins over it;
- Глотка (the Devourer's, size 2): a beetle with its head all mouth — a ring of bone teeth round a red throat;
- Носитель (the Plague's, size 1): a bug with a swollen toxic blister on its abdomen, spores about it;
- Кукушонок (the Plague's, size 1): a flyer with a rust-barred abdomen, a cuckoo's stripes, wings up.

Every body in four variants and the battle's poses: `<name>_<v>_<pose>` (game/src/render.rs, the swarm's forms).

    python3 tools/sprites/own_bugs.py          -> out/own_bugs.png (each in every pose, ×4)
"""
import os
import numpy as np
from PIL import Image
import swarm_bugs as B
from swarm_bugs import (TOP, GOLD, CREAM, SILK, PSI, FLESH, MEAT, BONE, TOXIC, RUST, FUNGUS, CHITIN, RIM, Rig, variant,
                        outline, rim, dead, ant, beetle, flyer, spider, aphid, soldier, wings_pair, o_guard)


def nurse(r):
    aphid(r)
    gx, gy = r.gtop
    for k, (dx, dy) in enumerate(((-3.0, 0.0), (0.0, -1.2), (3.0, 0.2), (-1.5, -3.4), (1.6, -3.6), (0.0, -6.0))):
        r.blob(TOP + k * 0.01, gx + dx, gy + dy - 1.0, 1.8, 1.5, 0.0, CREAM, seam=0.5, bands=(-0.5, 0.0, 0.45, 0.85))
    r.line(TOP + 0.2, [(gx - 4.5, gy + 0.5), (gx + 4.5, gy - 0.5)], 1, SILK, 3, seam=0.0)


def praetorian(r):
    soldier(r)
    gx, gy, grx, gry, ang = r.gaster
    for k, t in enumerate((-0.5, 0.0, 0.5)):
        r.blob(TOP + k * 0.01, gx + grx * t * 0.8, gy - gry * 0.55 + abs(t) * 1.5, 2.6, 1.8, ang, GOLD, seam=0.5,
               bands=(-0.5, 0.0, 0.45, 0.88))
    o_guard(r)


def tick(r):
    spider(r, abd=(5.6, 4.4))
    gx, gy = r.gtop
    r.blob(TOP, gx, gy + 1.2, 1.8, 1.5, 0.0, PSI, seam=0.4, bands=(-0.3, 0.2, 0.55, 0.85))
    if not r.dead:
        r.dots(TOP + 0.1, [(gx, gy, PSI[4]), (gx - 3, gy - 3, PSI[3]), (gx + 3, gy - 4, PSI[2])])


def relay(r):
    ant(r, gaster=(8.2, 4.6), head=(4.6, 4.0), thorax=(4.8, 3.2), legw=(2, 2))
    tx, ty, trx, tr_y, _ = r.thorax
    r.blob(TOP, tx - 0.5, ty - tr_y - 1.0, 4.0, 1.2, 0.0, CHITIN["razum"], seam=0.4)          # the dish
    for k, (dx, h) in enumerate(((-2.0, 11), (1.5, 13))):
        x, y = tx + dx, ty - tr_y - 1.5
        tip = (x - 1.0 + k, y - h)
        r.line(TOP + 0.1 + k * 0.01, [(x, y), tip], 1, CHITIN["razum"], 2, seam=0.0)
        r.blob(TOP + 0.2 + k * 0.01, tip[0], tip[1], 1.5, 1.5, 0.0, PSI, seam=0.3, bands=(-0.3, 0.2, 0.55, 0.85))


def meat_sack(r):
    ant(r, gaster=(8.0, 6.0), head=(4.2, 3.6), thorax=(4.6, 3.2), legw=(2, 2))
    gx, gy, grx, gry, ang = r.gaster
    r.blob(TOP, gx - 0.5, gy + 1.0, grx + 1.5, gry + 1.5, ang, FLESH, seam=0.5, bands=(-0.5, 0.05, 0.5, 0.88))
    for k, pts in enumerate((((gx - 5, gy - 2), (gx - 1, gy + 1), (gx + 3, gy - 1)), ((gx - 3, gy + 4), (gx + 2, gy + 3)))):
        r.line(TOP + 0.1 + k * 0.01, list(pts), 1, MEAT, 1, seam=0.0)


def gullet(r):
    beetle(r, shell=(9.6, 6.4), pron=(4.0, 3.4), head=(4.0, 3.4))
    hx, hy, hrx, hry, _ = r.head
    mx = hx + hrx * 0.5 + (1 if r.attack else 0)
    r.blob(TOP, mx, hy + 0.5, 2.6, 2.4 + (0.8 if r.attack else 0), 0.0, MEAT, seam=0.5, bands=(-0.2, 0.3, 0.7, 0.95))
    for k, (dx, dy, up) in enumerate(((-1.5, -2.6, 1), (0.8, -2.8, 1), (-1.5, 3.0, -1), (0.8, 3.2, -1))):
        x, y = mx + dx, hy + 0.5 + dy
        r.shape(TOP + 0.1 + k * 0.01, [(x - 0.8, y), (x, y + 1.8 * up), (x + 0.8, y)], BONE, base=3, seam=0.3)


def carrier(r):
    ant(r)
    gx, gy = r.gtop
    r.blob(TOP, gx - 0.5, gy + 0.5, 3.2, 2.6, 0.0, TOXIC, seam=0.5, bands=(-0.4, 0.1, 0.5, 0.85))
    r.blob(TOP + 0.1, gx + 1.5, gy - 0.6, 1.2, 1.0, 0.0, FUNGUS, seam=0.4)
    if not r.dead:
        r.dots(TOP + 0.2, [(gx - 4, gy - 4, TOXIC[3]), (gx + 2, gy - 6, TOXIC[2]), (gx - 1, gy - 8, TOXIC[3])])


def chick(r):
    flyer(r, abd=(6.4, 3.2), hover=2)
    wings_pair(r, kind="wasp")
    gx, gy, grx, gry, ang = r.gaster
    for k, t in enumerate((-0.45, -0.1, 0.25)):
        r.blob(TOP + k * 0.01, gx + grx * t, gy, 0.9, gry * 0.85, ang, RUST, seam=0.3, bands=(-0.3, 0.2, 0.6, 0.9))


# name, leader, body
OWN = {
    "kormilitsa": ("Кормилица", "matka", nurse),
    "pretorianka": ("Преторианка", "matka", praetorian),
    "psi_kleshch": ("Пси-клещ", "razum", tick),
    "retranslyator": ("Ретранслятор", "razum", relay),
    "myasnoy_meshok": ("Мясной мешок", "pozhiratel", meat_sack),
    "glotka": ("Глотка", "pozhiratel", gullet),
    "nositel": ("Носитель", "kukushka", carrier),
    "kukushonok": ("Кукушонок", "kukushka", chick),
}
POSES = ("idle", "attack", "walk0", "walk1", "dead")


def bug(key, pose="idle", v=0):
    if pose == "dead":
        return dead(bug(key, "curled", v))
    if pose == "curled":
        pose = "dead"
    _, leader, body = OWN[key]
    r = Rig(leader, pose, v)
    r.ch = variant(CHITIN[leader], v)
    body(r)
    p = r.draw()
    outline(p)
    rim(p, RIM[leader])
    return p


def bake(manifest, dst):
    """Every own bug into `manifest` and the files under `dst` (game/assets)."""
    from swarm_mutation_parts import crop
    sprites = manifest["sprites"]
    for key, (name, _, _) in OWN.items():
        for v in range(4):
            for pose in POSES:
                rgba, ox, oy = crop(bug(key, pose, v))
                nm = f"{name}_{v}_{pose}"
                Image.fromarray(rgba, "RGBA").save(os.path.join(dst, "sprites", nm + ".png"))
                sprites[nm] = dict(file=f"sprites/{nm}.png", w=int(rgba.shape[1]), h=int(rgba.shape[0]), ox=ox, oy=oy)


if __name__ == "__main__":
    K = 4
    rows = [[bug(k, p) for p in POSES] for k in OWN]
    H, W = B.H, B.W
    sheet = np.zeros((H * len(rows), W * len(POSES), 3), np.uint8)
    sheet[...] = (40, 44, 38)
    for i, row in enumerate(rows):
        for j, p in enumerate(row):
            a = p.a[..., None]
            tile = sheet[i * H:(i + 1) * H, j * W:(j + 1) * W]
            tile[...] = (tile * (1 - a) + np.clip(p.rgb, 0, 255) * a).astype(np.uint8)
    out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "out", "own_bugs.png")
    Image.fromarray(sheet).resize((sheet.shape[1] * K, sheet.shape[0] * K), Image.NEAREST).save(out)
    print(out)
