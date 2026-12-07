"""How well every mutation's organ shows on every body of its leader's swarm (swarm_bugs.py).

For each body (a leader's mutation taken first) and each other mutation of that leader:
- alone  — how many pixels the organ changes on the bare body (in the idle pose);
- kept   — how much of that stays visible when all the leader's mutations are on the body at once: each organ's
           layer laid over the body as the game lays them (render::layered: the echo, the strings, the wings, the
           cricket's leg under the rest), the rest in the pool's order and in its reverse (the worse counts);
- out    — how many of its pixels stand outside the bare body's silhouette (a changed outline reads best on the field).
An organ is weak if it changes too few pixels, or loses too much under the others. A graft (swarm_bugs.GRAFTS) is
checked on its own: how many pixels it changes over the organ it grows on, on every body of its leader (weak under
MIN_GRAFT — a graft is a touch on an organ, not an organ).

    python3 tools/sprites/swarm_organs_check.py          -> the weak ones, and a table per leader
    python3 tools/sprites/swarm_organs_check.py sheet    -> out/swarm_organs.png: per leader, every body (rows) with
                                                            each organ alone (columns) and all of them, as a pack on
                                                            the field's ground ×2
    python3 tools/sprites/swarm_organs_check.py run      -> out/swarm_mutations_run.png: a swarm of each leader over a
                                                            run, a mutation more each step
"""
import sys
import numpy as np
import swarm_bugs as B

MIN_ALONE = 22          # pixels an organ must change on its own
RANK = {"m_mirage": 0, "m_puppet": 1, "wings": 2, "m_call": 2, "m_strider": 3}   # game/src/render.rs, layered()
MIN_KEPT = 0.6          # the share of them it must keep under all the others
# those that lie under all the rest by design (an echo, strings) or are so big that half of them is plenty
MIN_KEPT_OF = {"m_mirage": 0.3, "m_puppet": 0.35, "wings": 0.5, "m_call": 0.5}


def diff(a, b):
    return a.a & (~b.a | (np.abs(a.rgb - b.rgb).sum(axis=2) > 8))


def core(one, bare, m):
    """The organ's own pixels in its layer: not its dark outline or seam, nor the body's rim moved by it."""
    lum = one.rgb.mean(axis=2)
    return m & (lum > 34) & (np.abs(one.rgb - bare.rgb).sum(axis=2) > 60) | (m & ~bare.a & (lum > 34))


def layers(body, pose, v, organs):
    """The bare body and each organ's layer as the game lays them: (bare Pic, [(organ, mask, colours, core)…])."""
    bare = B.bug(body, pose, v)
    out = []
    for o in organs:
        one = B.bug(body, pose, v, [o])
        m = diff(one, bare)
        out.append((o, m, one.rgb, core(one, bare, m)))
    return bare, out


def composed(bare, lays):
    """The body with the layers laid over it in order, as the game draws it: (colours, coverage, owner)."""
    rgb, a = bare.rgb.copy(), bare.a.copy()
    owner = np.full(a.shape, -1)
    for i, (_, m, col, _) in enumerate(lays):
        rgb[m] = col[m]
        a |= m
        owner[m] = i
    return rgb, a, owner


def check(pose="idle", v=0, quiet=False):
    weak = []
    for leader in ("matka", "razum", "pozhiratel", "kukushka"):
        keys = [k for k, l in B.LEADER_OF.items() if l == leader]
        rows = []
        for body in keys:
            others = [o for o in keys if o != body]
            bare, lays = layers(body, pose, v, others)
            # the order the game lays them in (render::layered): the deepest first, the rest as taken — both ways
            kept = {o: 1.0 for o in others}
            ranked = sorted(lays, key=lambda l: RANK.get(l[0], 4))
            rev = sorted(lays[::-1], key=lambda l: RANK.get(l[0], 4))
            for order in (ranked, rev):
                _, _, owner = composed(bare, order)
                for i, (o, m, _, c) in enumerate(order):
                    kept[o] = min(kept[o], (owner[c] == i).sum() / max(c.sum(), 1))
            row = []
            for o, m, _, c in lays:
                alone = int(c.sum())
                out = int((m & ~bare.a).sum())
                row.append((o, alone, kept[o], out))
                if alone < MIN_ALONE or kept[o] < MIN_KEPT_OF.get(o, MIN_KEPT):
                    weak.append((leader, body, o, alone, round(float(kept[o]), 2), out))
            rows.append((body, row))
        if not quiet:
            print(f"\n{leader}")
            for body, row in rows:
                print(f"  {body:14s} " + "  ".join(f"{o[:10]:>10s} {a:3d}/{k:4.0%}/{u:3d}" for o, a, k, u in row))
    return weak


MIN_GRAFT = 18


def graft_check(pose="idle", v=0):
    """Each graft's pixels over its organ, on each body of its leader: the fewest, and on which body."""
    weak = []
    for g, (leader, on, _) in B.GRAFTS.items():
        counts = []
        for body in [k for k, l in B.LEADER_OF.items() if l == leader]:
            with_, without = B.bug(body, pose, v, [on, g]), B.bug(body, pose, v, [on])
            counts.append((int(diff(with_, without).sum()), body))
        n, body = min(counts)
        print(f"  {g:12s} on {on:12s} fewest {n:3d} ({body}), most {max(counts)[0]:3d}")
        if n < MIN_GRAFT:
            weak.append((g, body, n))
    return weak


def sheet(path):
    from PIL import Image, ImageDraw, ImageFont
    import os
    font = ImageFont.truetype(os.path.join(os.path.dirname(__file__), "fonts", "PTSerif-Regular.ttf"), 14)
    ground = Image.open(os.path.join(os.path.dirname(__file__), "..", "..", "game", "assets", "ground.png")).convert("RGBA")
    nm = B.names()
    pw, ph, P = 70, 42, 2
    cw, rh = pw * P + 6, ph * P + 6
    blocks = []
    for leader in ("matka", "razum", "pozhiratel", "kukushka"):
        keys = [k for k, l in B.LEADER_OF.items() if l == leader]
        blocks.append(keys)
    W_ = (1 + 8) * cw + 120
    H_ = sum((len(k) + 1) * rh + 10 for k in blocks)
    out = Image.new("RGBA", (W_, H_), (24, 20, 30, 255))
    d = ImageDraw.Draw(out)
    y = 0
    for keys in blocks:
        for ci, o in enumerate(keys + ["все"]):
            d.text((120 + (ci + 1) * cw + 4, y + rh - 22), nm.get(o, o)[:16], fill=(230, 230, 230, 255), font=font)
        y += rh
        for ri, body in enumerate(keys):
            d.text((4, y + rh // 2 - 8), nm[body], fill=(230, 230, 230, 255), font=font)
            cells = [[]] + [[o] for o in keys] + [[o for o in keys if o != body]]
            for ci, organs in enumerate(cells):
                patch = ground.crop((300 + ci * 30, 200 + ri * 20, 300 + ci * 30 + pw, 200 + ri * 20 + ph)).copy()
                if organs and organs[0] == body:
                    out.alpha_composite(patch.resize((pw * P, ph * P), Image.NEAREST), (120 + ci * cw, y))
                    continue
                for v, (dx, dy) in enumerate(((-8, -3), (9, -4), (1, 3))):
                    im = B.to_img(B.bug(body, "idle", v, organs))
                    patch.alpha_composite(im, (pw // 2 - B.GX + dx, ph - 8 - B.GY + dy))
                out.alpha_composite(patch.resize((pw * P, ph * P), Image.NEAREST), (120 + ci * cw, y))
            y += rh
        y += 10
    out.save(path)
    return path


RUNS = [("Матка", ["m_spinner", "m_honey", "m_guard", "m_bud", "scythes"]),
        ("Разум улья", ["wings", "m_psi_echo", "m_psi_whisper", "m_psi_last", "m_psi_gland"]),
        ("Пожиратель", ["horn", "evo_formic", "m_bodyguard", "m_table", "worm"]),
        ("Чума", ["m_parasitoid", "m_spores", "m_blister", "m_mutagen", "m_puppet"])]


def run_sheet(path):
    """Each leader's swarm over a run: the plain bug, then its first mutation, then one more at each step — a pack
    on the field's ground ×2 over the bug alone ×3."""
    from PIL import Image, ImageDraw, ImageFont
    import os
    here = os.path.dirname(__file__)
    font = ImageFont.truetype(os.path.join(here, "fonts", "PTSerif-Regular.ttf"), 17)
    bold = ImageFont.truetype(os.path.join(here, "fonts", "PTSerif-Bold.ttf"), 20)
    ground = Image.open(os.path.join(here, "..", "..", "game", "assets", "ground.png")).convert("RGBA")
    nm = B.names()
    K, P, pw, ph = 3, 2, 76, 44
    cw = max(B.W * K, pw * P) + 14
    ch = 30 + ph * P + (B.H - 10) * K + 40
    sheet = Image.new("RGBA", (6 * cw + 10, len(RUNS) * ch + 10), (24, 20, 30, 255))
    d = ImageDraw.Draw(sheet)
    for ri, (leader, keys) in enumerate(RUNS):
        y0 = ri * ch + 6
        d.text((10, y0), leader, fill=(240, 230, 210, 255), font=bold)
        seq = [(None, [])] + [(keys[0], keys[1:i]) for i in range(1, len(keys) + 1)]
        for ci, (first, organs) in enumerate(seq):
            x0 = ci * cw + 8
            patch = ground.crop((300 + ci * 80, 200 + ri * 50, 300 + ci * 80 + pw, 200 + ri * 50 + ph)).copy()
            for v, (dx, dy) in enumerate(((-8, -3), (9, -4), (1, 3))):
                patch.alpha_composite(B.to_img(B.bug(first, "idle", v, organs)), (pw // 2 - B.GX + dx, ph - 9 - B.GY + dy))
            sheet.alpha_composite(patch.resize((pw * P, ph * P), Image.NEAREST), (x0, y0 + 26))
            im = B.to_img(B.bug(first, "idle", 0, organs))
            big = im.crop((0, 10, B.W, B.H)).resize((B.W * K, (B.H - 10) * K), Image.NEAREST)
            bg = Image.new("RGBA", big.size, (39, 33, 48, 255))
            bg.alpha_composite(big)
            sheet.alpha_composite(bg, (x0, y0 + 30 + ph * P))
            label = "простая особь" if first is None else (f"1. {nm[first]}" if not organs else f"+ {nm[organs[-1]]}")
            d.text((x0 + 2, y0 + 34 + ph * P + (B.H - 10) * K), label, fill=(230, 230, 230, 255), font=font)
    sheet.save(path)
    return path


if __name__ == "__main__":
    from paths import out
    if "run" in sys.argv:
        print(run_sheet(out("swarm_mutations_run.png")))
    elif "sheet" in sys.argv:
        print(sheet(out("swarm_organs.png")))
    else:
        weak = check()
        print("\ngrafts")
        weak += graft_check()
        print(f"\nweak: {len(weak)}")
        for w in weak:
            print("  ", w)
