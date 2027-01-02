"""How the swarm's bugs look in the game (CONCEPT.md, «Рой — масса и мутации»; ART.md, «Рой: особи и мутации»).
The swarm is plain bugs («Особь»); its mutations are mutations — what they do is in the simulation — and only in the
picture are they forms: the first one the swarm takes reshapes every body of it (a spider for Паутина, a honeypot
for Медовые соты, a tortoise beetle for Стража…), every next one grows its organ on that body (the spider's silk,
the honey comb, the golden shield, a cricket's leg, a horn, a hunk of meat…). The bodies and the organs are drawn by
swarm_bugs.py.

What the game draws:
- the plain bug, four variants, in each pose: `Муравей (рабочая)_<v>_<pose>`, the soldier caste the same way
  (`Муравей (солдат)_<v>_<pose>`); the larva: `Личинка_<pose>`; the
  leaders (swarm_leaders_flat.py): `Матка_<pose>`, `Разум улья_<pose>`, `Чума_<pose>`, `Пожиратель_<stage>_<pose>`
  and `portrait/<leader>`;
- the body each mutation reshapes a bug into: `Особь.<key>_<v>_<pose>`;
- for each other mutation of the same leader, its organ on that body as a layer of its own
  (`mod/Особь.<key>_<v>_<other>_1_<pose>`): the body drawn with the organ and without, and what changed between
  them (module_overlays.py does the same for the golems' modules). A body carries its mutations in `Template::mods`,
  the first one its shape, the rest its organs;
- for each graft of the leader (a mutation on a mutation, finds.ron `on:`), its change to the organ it grows on, the
  same way (`mod/Особь.<key>_<v>_<graft>_1_<pose>`): the body with that organ and the graft, and with the organ
  alone. The Devourer's own graft is on him, not on the bodies.

    python3 tools/sprites/swarm_mutation_parts.py          -> game/assets/sprites (bodies, mod/ layers) and assets.json
(battle_bake.py runs the same after demo_bake.py's full bake)
"""
import json
import os
import re
import numpy as np
from PIL import Image
import swarm_bugs as B
from module_overlays import overlay

HERE = os.path.dirname(os.path.abspath(__file__))
DST = os.path.join(HERE, "..", "..", "game", "assets")
POSES = ("idle", "attack", "walk0", "walk1", "dead")


def pools():
    """The leaders' pools as finds.ron has them: {leader: [key…]} (an organ goes only on a body of its own leader)."""
    text = open(os.path.join(HERE, "..", "..", "sim", "data", "finds.ron"), encoding="utf-8").read()
    out = {}
    for key, leader, rest in re.findall(r'\(key: "([a-z_]+)", leader: "([a-z]+)"(.*)', text):
        if "on: " in rest:
            continue                                   # a graft (grafts())
        assert key in B.PLANS and key in B.ORGANS, f"{key}: finds.ron has it, swarm_bugs.py does not draw it"
        assert B.LEADER_OF[key] == leader, f"{key}: finds.ron gives it to {leader}, swarm_bugs.py to {B.LEADER_OF[key]}"
        out.setdefault(leader, []).append(key)
    assert sum(len(v) for v in out.values()) == len(B.PLANS), "a body swarm_bugs.py draws that finds.ron does not have"
    return out


def grafts():
    """The grafts the bodies wear, as finds.ron has them: {leader: [(graft, the mutation it grows on)…]} (not the
    personal ones: those are the leader's)."""
    text = open(os.path.join(HERE, "..", "..", "sim", "data", "finds.ron"), encoding="utf-8").read()
    out = {}
    for key, leader, on, rest in re.findall(r'\(key: "([a-z_]+)", leader: "([a-z]+)", on: "([a-z_]+)"(.*)', text):
        if "personal: true" in rest:
            continue
        assert key in B.GRAFTS, f"{key}: finds.ron has the graft, swarm_bugs.py does not draw it"
        assert B.GRAFTS[key][:2] == (leader, on), f"{key}: finds.ron grows it on {leader}'s {on}, swarm_bugs.py on {B.GRAFTS[key][:2]}"
        out.setdefault(leader, []).append((key, on))
    return out


def graft_layers(save, leader, key, v, pose, gs):
    """The layers of a leader's grafts on the body `key` in a pose: each over the organ it grows on."""
    n = 0
    for g, on in gs.get(leader, []):
        got = overlay(Spr(B.bug(key, pose, v, [on, g])), Spr(B.bug(key, pose, v, [on])))
        if got is not None:
            save(f"mod/{shaped(key)}_{v}_{g}_1_{pose}", *got)
            n += 1
    return n


def shaped(key):
    """The name the game draws a body by when `key` is the swarm's first mutation."""
    return f"Особь.{key}"


class Spr:
    """A drawn bug as module_overlays.overlay takes it."""

    def __init__(self, p):
        self.rgb, self.a = p.rgb, p.a
        self.ox, self.oy = B.GX, B.GY


def crop(p):
    """A drawn bug as RGBA cropped to what it covers, with its ground point moved with the crop."""
    ys, xs = np.nonzero(p.a)
    y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    rgba = np.zeros((y1 - y0, x1 - x0, 4), np.uint8)
    rgba[..., :3] = np.clip(p.rgb[y0:y1, x0:x1], 0, 255).astype(np.uint8)
    rgba[..., 3] = p.a[y0:y1, x0:x1] * 255
    return rgba, int(B.GX - x0), int(B.GY - y0)


def bake_into(manifest):
    """Every sprite of the swarm's bugs into `manifest` (and the files): the plain bug, the larva, the bodies, the
    organ layers, the leaders and their portraits."""
    sprites = manifest.setdefault("sprites", {})
    os.makedirs(os.path.join(DST, "sprites", "mod"), exist_ok=True)
    os.makedirs(os.path.join(DST, "sprites", "portrait"), exist_ok=True)

    def save(nm, rgba, ox, oy):
        Image.fromarray(rgba, "RGBA").save(os.path.join(DST, "sprites", nm + ".png"))
        sprites[nm] = dict(file=f"sprites/{nm}.png", w=int(rgba.shape[1]), h=int(rgba.shape[0]), ox=ox, oy=oy)

    # what an earlier bake left goes first: a layer this one does not make must not linger
    for nm in [k for k in sprites if k.startswith(("Особь.", "mod/Особь."))]:
        f = os.path.join(DST, sprites.pop(nm)["file"])
        if os.path.exists(f):
            os.remove(f)
    # the plain bug; its old large portrait goes — a card draws the battle sprite, as for every body of the swarm
    for v in range(4):
        for pose in POSES:
            save(f"Муравей (рабочая)_{v}_{pose}", *crop(B.bug(None, pose, v)))
    # the soldier caste (the «Солдат», size 2)
    for v in range(4):
        for pose in POSES:
            save(f"Муравей (солдат)_{v}_{pose}", *crop(B.bug(None, pose, v, caste="soldier")))
    # the forms and castes of the old swarm (3D, swarm1.py): nothing in the game draws them any more
    keep = ("Муравей (рабочая)_", "Муравей (солдат)_")
    for nm in [k for k in sprites if ("(рабочая)" in k or "(солдат)" in k) and not k.startswith(keep)]:
        f = os.path.join(DST, sprites.pop(nm)["file"])
        if os.path.exists(f):
            os.remove(f)
    # the larva, the swarm's summoned grub
    for pose in POSES:
        save(f"Личинка_{pose}", *crop(B.larva(pose)))
    old = sprites.pop("portrait/Муравей (рабочая)", None)
    if old:
        f = os.path.join(DST, old["file"])
        if os.path.exists(f):
            os.remove(f)
    bodies = layers = 0
    gs = grafts()
    for leader, keys in pools().items():
        for key in keys:
            name = shaped(key)
            for v in range(4):
                for pose in POSES:
                    base = B.bug(key, pose, v)
                    save(f"{name}_{v}_{pose}", *crop(base))
                    bodies += 1
                    for other in keys:
                        if other == key:
                            continue
                        got = overlay(Spr(B.bug(key, pose, v, [other])), Spr(base))
                        if got is not None:
                            save(f"mod/{name}_{v}_{other}_1_{pose}", *got)
                            layers += 1
                    layers += graft_layers(save, leader, key, v, pose, gs)
    import swarm_leaders_flat
    leaders = swarm_leaders_flat.bake_into(save)
    # the leaders' own bugs (own_bugs.py)
    import own_bugs
    own_bugs.bake(manifest, DST)
    print(f"swarm: {bodies} bodies, {layers} layers, {leaders} leader sprites")


def bake():
    path = os.path.join(DST, "assets.json")
    manifest = json.load(open(path, encoding="utf-8"))
    bake_into(manifest)
    json.dump(manifest, open(path, "w", encoding="utf-8"), ensure_ascii=False, indent=1)


if __name__ == "__main__":
    bake()
