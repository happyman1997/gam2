"""How the swarm's mutations look on its bodies (CONCEPT.md, «Рой — масса и мутации»). The swarm is plain bugs
(«Особь», drawn as demo_bake's «Муравей (рабочая)»); its mutations are mutations — what they do is in the
simulation — and only in the picture are they forms: the first one the swarm takes reshapes every body of it (a
spider for Паутина, a honeypot for Медовые соты, a beetle for Стража…), every next one grows its organ on that body
(the spider's glands, the honeypot's sack, the beetle's horn, a chimera's bones or hand, a mutation's own growth).
By the end of a run the swarm looks like nothing else, made of what it chose.

What the game draws: the body each mutation reshapes a bug into, four variants, in each pose
(`Особь.<key>_<v>_<pose>`), and for each other mutation of the same leader its organ on that body as a layer of its
own (`mod/Особь.<key>_<v>_<other>_1_<pose>`): the body drawn with the organ and without, alike, and what changed
between them (module_overlays.py does the same for the golems' modules). A body carries its mutations in
`Template::mods`, the first one its shape, the rest its organs.

    python3 tools/sprites/swarm_mutation_parts.py          -> game/assets/sprites (bodies, mod/ layers) and assets.json
    python3 tools/sprites/swarm_mutation_parts.py --look   -> out/swarm_mutation_forms.png (each form, then each with
                                                              all its leader's other organs on it)
"""
import json
import os
import re
import sys
import numpy as np
from PIL import Image, ImageDraw
import swarm1 as W
from r3d import Model, Mat, render, rot_z, I3
from module_overlays import overlay
from swarm_menus import flip_dead

HERE = os.path.dirname(os.path.abspath(__file__))
DST = os.path.join(HERE, "..", "..", "game", "assets")
POSES = ("idle", "attack", "walk0", "walk1", "dead")

# a mutation's key (finds.ron) -> (what it looks like, for the eye only; the body plan of swarm1 — None the ant — a
# chimera's part, a mutation's own growth of swarm_mut); on a body another mutation shaped, the plan comes as its
# detail (the spider's glands, the wasp's wings, the mantis's scythes…), the chimera's and the growth with it
FORMS = {
    # the Mother: a summoner, each form its own part to play
    "m_spinner": ("Ткачиха", "spitter", None, "spinner"),
    "m_honey": ("Медоносная", "acid", None, "honey"),
    "m_guard": ("Стражница", "horn", None, "guard"),
    "m_bud": ("Почкующаяся", "carapace", None, "bud"),
    "m_nest": ("Подкидыш", "jumper", None, "nest"),
    "scythes": ("Жнец", "scythes", None, None),
    "m_vivi": ("Живородящая", None, "worm", "vivi"),
    # the Hive Mind: a psyker, each form its own trick
    "m_psi_echo": ("Пси-светляк", "firefly", None, "psi_echo"),
    "wings": ("Крылатая", "wings", None, None),
    "m_psi_whisper": ("Шептунья", None, "face", "psi_whisper"),
    "m_psi_gland": ("Щитница", "carapace", None, "psi_gland"),
    "m_mirage": ("Миражница", "scythes", None, "psi_dread"),
    "m_strider": ("Стрекотунья", "jumper", None, "strider"),
    "m_psi_last": ("Крикунья", "acid", None, "psi_last"),
    # the Devourer: everything for him
    "horn": ("Загонщик", "horn", None, None),
    "m_table": ("Носильщик", None, "snout", "table"),
    "m_bodyguard": ("Телохранитель", "carapace", "quills", None),
    "m_fattened": ("Откормленная", "acid", None, "fattened"),
    "evo_formic": ("Резчица", "scythes", None, "cutters"),
    "worm": ("Пиявка", "stinger", "worm", None),
    # the Plague: an epidemic, each form its own sickness
    "m_spores": ("Споровик", "acid", None, "spores"),
    "m_parasitoid": ("Паразитоид", "stinger", None, "parasitoid"),
    "m_call": ("Муха", "wings", "slime", None),
    "m_blister": ("Гнилушка", "carapace", None, "blister"),
    "m_mutagen": ("Ржавник", "horn", "iron", None),
    "m_puppet": ("Кукловод", "spitter", "hand", None),
    "bones": ("Мертвяк", None, "bones", None),
}


def pools():
    """The leaders' pools as finds.ron has them: {leader: [key…]} (an organ goes only on a form of its own leader)."""
    text = open(os.path.join(HERE, "..", "..", "sim", "data", "finds.ron"), encoding="utf-8").read()
    out = {}
    for key, leader in re.findall(r'\(key: "([a-z_]+)", leader: "([a-z]+)"', text):
        assert key in FORMS, f"{key}: finds.ron has it, this file does not draw it"
        out.setdefault(leader, []).append(key)
    assert sum(len(v) for v in out.values()) == len(FORMS), "a form here that finds.ron does not have"
    return out


def variant(name, v):
    """A body's variant as demo_bake makes the bodies: its genes and its hue."""
    return W.genes_for(700 + v * 13 + len(name)), (-0.12, -0.04, 0.05, 0.12)[v]


def shaped(key):
    """The name the game draws a body by when `key` is the swarm's first mutation."""
    return f"Особь.{key}"


def model(plan, organs, hue, pose, genes):
    """swarm1.body for a form's body plan with organs on it — each (detail trait, chimera, growth) — posed as the
    bare body is (an organ never lifts or leans it), so an organ is all that differs."""
    g = genes
    m = Model()
    mc = Mat(W.chitin(hue, plan))
    W._FEET.clear()
    a = W.PLAN_FN[plan](m, mc, g, pose, False)
    a["feet"] = list(W._FEET)
    W.menace(m, mc, a, pose)
    details = tuple(d for d, _, _ in organs if d and d != plan)
    W.add_parts(m, mc, a, details, pose)
    for _, chim, _ in organs:
        if chim:
            W.add_chimera(m, mc, a, chim, pose)
    for _, _, rare in organs:
        if rare:
            import swarm_mut
            swarm_mut.add(m, mc, a, rare, pose)
    # the pose, as swarm1.body poses the bare plan
    hover = 5.0 if plan == "wings" else 0.0
    if pose == "idle" and not hover:
        m = W.pivot(m, rot_z(-0.07), (0, 4.0, 0))
    if hover:
        m = m.transformed(I3, (0, hover, 0))
    if pose == "attack":
        if plan == "jumper":
            m = W.pivot(m, rot_z(0.18), (0, 0, 0)).transformed(I3, (3, 5, 0))
        elif plan in ("stinger", "scythes", "firefly", "acid", "spitter"):
            m = m.transformed(I3, (2.0, 0, 0))
        else:
            lean = -0.35 if plan == "wings" else (-0.3 if plan == "horn" else -0.16)
            m = W.pivot(m, rot_z(lean), (0, hover + 1.5, 0)).transformed(I3, (2.5, 0, 0))
    return m


def build(key, v, pose, extra=None):
    """A form's body (its own organ on it) in a pose — walk0 / walk1: standing, a tripod of legs up; dead: lying —
    with another mutation's organ on it, or without."""
    name, plan, chim, rare = FORMS[key]
    if pose == "dead":
        return flip_dead(build(key, v, "idle", extra), 0.3)
    genes, hue = variant(name, v)
    organs = [(None, chim, rare)]
    if extra:
        _, p2, c2, r2 = FORMS[extra]
        organs.append((p2, c2, r2))
    gait = None
    if pose.startswith("walk"):
        gait, pose = int(pose[-1]), "idle"
    W.GAIT = gait
    try:
        mdl = model(plan, organs, hue, pose, genes)
    finally:
        W.GAIT = None
    w, h, ox, oy = 64, 60, 30, 52
    spr = W.rim_light(render(mdl, w, h, ox, oy, **W.STYLE1))
    spr.ox, spr.oy = ox, oy
    return spr


def crop(spr):
    """A kit Sprite as RGBA cropped to what it covers, with its ground point moved with the crop."""
    ys, xs = np.nonzero(spr.a)
    y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    rgba = np.zeros((y1 - y0, x1 - x0, 4), np.uint8)
    rgba[..., :3] = np.clip(spr.rgb[y0:y1, x0:x1], 0, 255).astype(np.uint8)
    rgba[..., 3] = spr.a[y0:y1, x0:x1] * 255
    return rgba, int(spr.ox - x0), int(spr.oy - y0)


def bake():
    path = os.path.join(DST, "assets.json")
    manifest = json.load(open(path, encoding="utf-8"))
    sprites = manifest["sprites"]
    os.makedirs(os.path.join(DST, "sprites", "mod"), exist_ok=True)

    def save(nm, rgba, ox, oy):
        Image.fromarray(rgba, "RGBA").save(os.path.join(DST, "sprites", nm + ".png"))
        sprites[nm] = dict(file=f"sprites/{nm}.png", w=int(rgba.shape[1]), h=int(rgba.shape[0]), ox=ox, oy=oy)

    bodies = layers = 0
    for leader, keys in pools().items():
        for key in keys:
            name = shaped(key)
            for v in range(4):
                for pose in POSES:
                    base = build(key, v, pose)
                    save(f"{name}_{v}_{pose}", *crop(base))
                    bodies += 1
                    for other in keys:
                        if other == key:
                            continue
                        got = overlay(build(key, v, pose, other), base)
                        if got is not None:
                            save(f"mod/{name}_{v}_{other}_1_{pose}", *got)
                            layers += 1
    json.dump(manifest, open(path, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print(f"{bodies} bodies, {layers} layers")


def look():
    """A sheet, a row a leader: each form's body, and the same body with all its leader's other organs on it, three
    times as large."""
    from paths import out
    K = 3
    rows = []
    for leader, keys in pools().items():
        row = []
        for key in keys:
            bare = crop(build(key, 0, "idle"))[0]
            full = Image.fromarray(crop(build(key, 0, "idle"))[0], "RGBA")
            spr = build(key, 0, "idle")
            im = np.zeros((spr.h, spr.w, 4), np.uint8)
            im[..., :3] = np.clip(spr.rgb, 0, 255)
            im[..., 3] = spr.a * 255
            img = Image.fromarray(im, "RGBA")
            for other in keys:
                if other != key:
                    got = overlay(build(key, 0, "idle", other), spr)
                    if got:
                        lay = Image.fromarray(got[0], "RGBA")
                        img.alpha_composite(lay, (int(spr.ox - got[1]), int(spr.oy - got[2])))
            img = img.crop(img.getbbox())
            b = Image.fromarray(bare, "RGBA")
            row.append((FORMS[key][0], b.resize((b.width * K, b.height * K), Image.NEAREST), img.resize((img.width * K, img.height * K), Image.NEAREST)))
            del full
        rows.append(row)
    cw, ch = 230, 260
    cols = max(len(r) for r in rows)
    sheet = Image.new("RGBA", (cols * cw, len(rows) * ch), (44, 38, 52, 255))
    d = ImageDraw.Draw(sheet)
    for ri, row in enumerate(rows):
        for ci, (name, bare, full) in enumerate(row):
            x0, y0 = ci * cw, ri * ch
            sheet.alpha_composite(bare, (x0 + 8, y0 + 110 - bare.height))
            sheet.alpha_composite(full, (x0 + 8, y0 + 230 - full.height))
            d.text((x0 + 8, y0 + 236), name, fill=(230, 230, 230, 255))
    sheet.save(out("swarm_mutation_forms.png"))
    print(out("swarm_mutation_forms.png"))


if __name__ == "__main__":
    if "--look" in sys.argv:
        look()
    else:
        bake()
