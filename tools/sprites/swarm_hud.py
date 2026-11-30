"""The swarm's screens, done by hand rather than by a template: text drawn into the picture itself (big, in pixel
letters, the headings dripping and bristling, the swarm's own script under them), live creatures sitting on the
interface, silk and cobwebs, resin running off the plates, old engravings showing through.

    python3 tools/sprites/swarm_hud.py            -> out/brood.png, out/swarm_camp.png, out/swarm_evolution_screen.png,
                                                     out/brood_finds.png, out/brood_pools.png,
                                                     out/swarm_flocks.png, out/swarm_battle_hud.png, out/swarm_aftermath.png,
                                                     out/swarm_leader_pick.png, out/swarm_development_screen.png
    python3 tools/sprites/swarm_hud.py brood      -> one screen (a key of SCREENS: brood, camp, evolution, finds,
                                                     pools, flocks, battle, aftermath, leader, development)
"""
import sys
from functools import lru_cache
import numpy as np
from kit import *
import swarm1 as W
import swarm_ui as UI
from swarm_ui import letters, scribble, INK, MUTED, GOLD, BIO, RED, GREEN, DARK, VIOLET
from swarm_mut import FX
import icons as IC
from paths import out
from noise import value_noise

S = 2
WW, HH = 960, 540
PALE = (120, 108, 132)


@lru_cache(maxsize=None)
def bug(traits=(), pose="idle", k=0.55, seed=1, soldier=False, hue=0.0, rare=None, evo=()):
    return W.build(traits, hue, pose, soldier, k=k, genes=W.genes_for(seed), rare=rare, evo=evo)


@lru_cache(maxsize=None)
def leader(name, pose="idle", k=1.0):
    import swarm_leaders as SL
    return SL.build(name, pose, k)


@lru_cache(maxsize=None)
def larva(pose="idle", k=0.6):
    import swarm_leaders as SL
    return SL.build("личинка", pose, k)


@lru_cache(maxsize=None)
def clutch(k=0.7):
    import swarm_abilities as SA
    return SA.render_small(SA.clutch(0), k)


def icon(sc, key, x, y, z=1):
    spr = IC.icon(key, z, "swarm")
    sc.blit(spr, int(x), int(y))
    sc.occ[int(y):int(y) + spr.h, int(x):int(x) + spr.w] |= spr.a
    return spr.w


def put(sc, spr, cx, by, sw=10):
    if sw:
        e = ((sc.xx - cx) / sw) ** 2 + ((sc.yy - by) / max(2.5, sw * 0.2)) ** 2
        sc.rgb[e <= 1] *= 0.6
    sc.blit(spr, int(cx - spr.ox), int(by - spr.oy))


EPITHET = {"Матка": ("мать роя", (240, 200, 90)), "Разум улья": ("мысль роя", (196, 150, 255)),
           "Пожиратель": ("голод роя", (236, 96, 80)), "Чума": ("чума роя", (150, 220, 90))}


def epithet(sc, text, x, y, col, seed=0, px=16, curls=True):
    """A leader's by-name, written by the swarm itself: pixel letters in the leader's colour, dripping and
    bristling, a curl of silk at each end."""
    c2 = tuple(int(v * 0.42) for v in col)
    w = letters(sc, text, x, y, "title", px, col=col, col2=c2, jitter=1, drips=4, hairs=5, seed=seed)
    if curls:
        hx = "#%02x%02x%02x" % tuple(int(v * 0.8) for v in col)
        UI.silk(sc, (x - 24, y + px // 2 + 2), (x - 6, y + px // 2), sag=-6, col=hx)
        UI.silk(sc, (x + w + 6, y + px // 2), (x + w + 24, y + px // 2 + 2), sag=-6, col=hx)
        for cx in (x - 25, x + w + 24):
            sc.rgb[int(y + px // 2 + 1):int(y + px // 2 + 4), int(cx):int(cx) + 2] = hexc(hx)
    return w


def title(sc, text, sub=None, x=16, seed=0, epi=None):
    """The screen's name in dripping, bristling letters; for a leader, its by-name written in its colour beside it."""
    w = letters(sc, text, x, 6, "title", 24, col=(236, 216, 170), col2=(150, 96, 60), jitter=1, drips=6, hairs=9, seed=seed)
    if epi:
        epithet(sc, sub, x + w + 44, 10, epi, seed=seed + 1)
    elif sub:
        letters(sc, sub, x + w + 16, 10, "text", 16, col=(196, 182, 206), jitter=1, seed=seed + 1)
    return w


def frame_screen(seed):
    UI.WOBBLE[0] = 1.3
    HOVER.clear()
    sc = UI.nest(WW, HH, seed)
    return sc


KIT = {"cell": UI.cell}   # the class's cell for tooltips — the Foundry swaps in its own (foundry_hud)
HOVER = []        # every glyph and icon on the screen the mouse can point at: (key, x, y, w, h); «@key» — a trait's icon
ALT = [False]     # Alt held: each line of terms is read out in small words under itself


def glyph(sc, key, x, y, z=2):
    """A term's glyph on its own, outside a line — it has its tooltip all the same."""
    import fxg
    a_ = fxg.rgba(key)
    fxg.draw(sc, key, x, y, z)
    HOVER.append((key, int(x), int(y), a_.shape[1] * z, a_.shape[0] * z))
    return a_.shape[1] * z


def help_button(sc, on=False, alt=False, dx=0):
    """The wing's right end, the same on every screen: the Alt key (lit while held — every line of glyphs read
    out in words), two empty sockets kept for buttons to come, and «?» — the glossary (F1). dx: a wider canvas."""
    keycap(sc, 790 + dx, 14, "Alt", lit=alt)
    for sx in (832 + dx, 872 + dx):                         # kept for buttons to come
        cond_plate(sc, sx, 10, sx + 32, 34)
    UI.button(sc, 912 + dx, 8, 950 + dx, 36, "amber" if on else "chitin")
    letters(sc, "?", 931 + dx, 14, "title", 16, col=DARK if on else INK, outline=not on, align="center")
    keycap(sc, 900 + dx, 28, "F1")


SILENT_KEYS = {"Enter", "Esc"}   # work on every screen, but are not written on the buttons


def key_on(sc, x1, y0, t):
    """A button's key, on its top edge near the right end — unless it is one everybody knows (Enter, Esc)."""
    if t in SILENT_KEYS:
        return
    w = UI.text_width(t, "text", 16) + 12
    keycap(sc, int(x1 - w - 26), int(y0 - 11), t)


def act_button(sc, x0, y0, x1, y1, text, key="Enter", dim=False):
    """The swarm's own action — what moves the run on: acid. Leaving and going back are chitin, what destroys is
    blood, what is on or chosen is amber, what can't be pressed is dim; under the mouse any button is eaten through.
    Each carries its key."""
    UI.button(sc, x0, y0, x1, y1, "dim" if dim else "acid")
    if dim:
        letters(sc, text, (x0 + x1) / 2, (y0 + y1) / 2 - 9, "title", 16, col=PALE, outline=False, align="center")
    else:
        letters(sc, text, (x0 + x1) / 2, (y0 + y1) / 2 - 9, "title", 16, col=ACID2, col2=(110, 170, 40), align="center",
                jitter=1, hairs=4)
    if key:
        key_on(sc, x1, y0, key)


def tip_box(sc, x, y, w, rows, head=None):
    """A tooltip of a few lines of glyphs, a name over them if given. Returns its height."""
    h = fx_rows(sc, 0, 0, w - 24, rows, draw=False) + (34 if head else 14)
    KIT["cell"](sc, x, y, x + w, y + h, "normal")
    yy = y + 8
    if head:
        letters(sc, head, x + 12, yy, "text", 16, col=GOLD)
        yy += 24
    fx_rows(sc, x + 12, yy + 2, w - 24, rows)
    return h


def confirm(sc, title_, rows, yes, yes_kind="blood"):
    """Asking first, only where something is lost for good: the screen dims, a cell says what goes, two buttons."""
    sc.rgb[:] = sc.rgb * 0.42
    w, x0 = 380, WW // 2 - 190
    hh = fx_rows(sc, 0, 0, w - 40, rows, draw=False)
    y0 = HH // 2 - 70 - hh // 2
    y1 = y0 + 60 + hh + 70
    UI.cell(sc, x0, y0, x0 + w, y1, "hi")
    heading(sc, title_, x0 + 20, y0 + 16, seed=9)
    fx_rows(sc, x0 + 20, y0 + 52, w - 40, rows)
    by = y1 - 56
    UI.button(sc, x0 + 16, by, x0 + 180, by + 40, yes_kind)
    letters(sc, yes, x0 + 98, by + 12, "text", 16, col=INK, align="center")
    key_on(sc, x0 + 180, by, "Enter")
    UI.button(sc, x0 + w - 180, by, x0 + w - 16, by + 40, "chitin")
    letters(sc, "Назад", x0 + w - 98, by + 12, "text", 16, col=INK, align="center")
    key_on(sc, x0 + w - 16, by, "Esc")
    key_on(sc, x0 + w - 16, by, "Esc")


def keycap(sc, x, y, t, lit=False):
    """A key of the keyboard: its name in 16 px text like everything that means something."""
    w = UI.text_width(t, "text", 16) + 12
    face, rim = (hexc("#f0c060"), hexc("#7a4a10")) if lit else (hexc("#4a4056"), hexc("#1a1420"))
    sc.rgb[y:y + 22, x:x + w] = rim
    sc.rgb[y + 1:y + 18, x + 1:x + w - 1] = face
    sc.rgb[y + 1, x + 2:x + w - 2] = np.minimum(face + 40, 255)
    sc.occ[y:y + 22, x:x + w] = True
    letters(sc, t, x + w / 2, y + 1, "text", 16, col=DARK if lit else INK, outline=False, align="center")
    return w


# ---------------------------------------------------------------- the brood: everything hatched, eat the extra
SPEND = [   # what biomass buys in the brood: (icon, the button, what it does, cost)
    ("feed", "Кормить Матку", "{выводок} → {потомок:+1}", 10),
    ("evolve", "Эволюция формы", "вся {порода} · {потомок} тоже", 15),
    ("clutch", "Ещё кладка", "{пара:+1} → {потомок}", 10),
    ("reroll", "Перебросить кладки", "{потомок} → заново", 5),
]


LEADER_EN = {"Матка": "matka", "Разум улья": "razum", "Пожиратель": "pozh", "Чума": "kuk"}
BROOD_LEADER = {   # what the brood looks like under each leader: (name in the spend, its line, cost, the marks on
                   # groups {index: (icons, cell state)}, a line by the biomass counter, the limit)
    "Матка": ("Кормить Матку", "{выводок} → {потомок:+1}", 10, {}, None, 45),
    "Разум улья": ("Кормить Разум", "{выводок} → {потомок:+1}", 10,
                   {1: (("m_psi_gland",), "mut"), 4: (("m_psi_dread",), "mut")}, "пси-мутации: 2 — у стоявших рядом", 45),
    "Пожиратель": ("Растить Пожирателя", "{биомасса} → ступень 2 из 3", 18, {}, "из пасти: +12", 35),
    "Чума": ("Кормить Чуму", "{выводок} → {потомок:+1}", 10,
             {2: (("hand", "worm"), "eat"), 5: (("bones", "quills"), "eat")}, "химеры: по две чужие черты", 45),
}


def brood_leader_overlay(sc, leader_name, marks, grid):
    """What the leader's rule does to the brood, made plain: the Hive Mind's psi threads to the groups that took a
    psi mutation; the Devourer's table under the groups (bodies eaten in battle → biomass) and his growth; the
    Plague's chimeras in a blood-red rim with their two alien traits."""
    import swarm_abilities as SA
    GX0, GY0, GCW, GCH = grid
    cellxy = lambda k_: (GX0 + (k_ % 3) * (GCW + 8), GY0 + (k_ // 3) * (GCH + 6))
    if leader_name == "Разум улья":
        bx, by = 690, 440
        sc.glow(bx, by, 26, hexc("#ac80ec"), 0.45)
        icon(sc, "razum", bx - 16, by - 16, 2)
        for k_ in marks:
            x0, y0 = cellxy(k_)
            SA.thread(sc, (bx - 6, by - 10), (x0 + 16, y0 + 14), sag=-14, k=0.9)
            m = UI.edges((sc.xx >= x0 - 2) & (sc.xx < x0 + GCW + 2) & (sc.yy >= y0 - 2) & (sc.yy < y0 + GCH + 2))[0]
            sc.rgb[m] = hexc("#ac80ec")
            letters(sc, "пси", x0 + GCW - 10, y0 + GCH - 22, "text", 16, col=(196, 150, 255), align="right")
    elif leader_name == "Пожиратель":
        UI.plate(sc, 12, 438, 700, 474)
        icon(sc, "m_table", 22, 447)
        letters(sc, "за столом: тела, съеденные в бою", 46, 446, "text", 16, col=(236, 120, 96))
        fx_line(sc, 360, 446, "{биомасса:+12}")
        for j, kk in enumerate((0.34, 0.46, 0.6)):                         # his growth: three stages
            spr = leader("Пожиратель", "idle", kk)
            x = 480 + j * 72
            if j > 1:
                spr = lit_dim(spr)
            put(sc, spr, x, 470, 0)
            if j == 1:
                glyph(sc, "лидер", x - 8, 440, 1)
    elif leader_name == "Чума":
        for k_ in marks:
            x0, y0 = cellxy(k_)
            m = UI.edges((sc.xx >= x0 - 2) & (sc.xx < x0 + GCW + 2) & (sc.yy >= y0 - 2) & (sc.yy < y0 + GCH + 2))[0]
            sc.rgb[m] = hexc("#d65a4a")
            sc.glow(x0 + 30, y0 + 20, 22, hexc("#d65a4a"), 0.3)
            letters(sc, "химера ×2", x0 + GCW - 8, y0 + GCH - 22, "text", 16, col=(236, 120, 96), align="right")


def lit_dim(spr):
    import copy
    s2 = copy.copy(spr)
    s2.rgb = spr.rgb * 0.35 + np.array((40, 30, 50)) * 0.65
    return s2


def brood(variant=None, leader_name="Матка", ret=False, anim=None):
    """The brood: everything has hatched and the swarm is over its limit. The auto-selection has already eaten
    the extra — those whose traits killed least — so the swarm fits and «В БОЙ» is open from the start; the player
    only corrects it: a click on a group eats one more, a right click gives one back. Each creature is a gem in
    its group's row, the eaten ones bitten. Biomass is spent in its own column, each button saying on whom."""
    import brood as B
    sc = frame_screen(31)
    feed_name, feed_line, feed_cost, marks, top_line, limit = BROOD_LEADER[leader_name]
    UI.engrave(sc, leader(leader_name, "idle", 2.2 if leader_name == "Матка" else 2.6), 640, 560, k=0.8)
    UI.wing(sc, 0, 0, WW, 44)
    UI.drips(sc, 40, 920, 44, "#b06818", n=7, seed=3)
    title(sc, "НАША СУДЬБА", seed=5)
    icon(sc, "biomass", 700, 6, 2)
    letters(sc, str((anim or {}).get("bio", 34)), 740, 12, "title", 16, col=(170, 240, 120), col2=(70, 150, 50), jitter=1)
    if top_line:                                       # the leader's own rule, by the purse
        letters(sc, top_line, 680, 12, "text", 16, col=B.POOL_COL[leader_name], align="right")
    help_button(sc)
    # the auto-selection, already done: plain ants go first, their traits killed least
    groups = [list(g) for g in B.GROUPS]
    total = sum(B.pts(g) * g[5] for g in groups)
    over = total - limit
    for g in groups:
        g[8] = 0
    groups[0][8] = over
    for k_, n_ in ((anim or {}).get("eat") or {}).items():     # the player's corrections on top of it
        groups[k_][8] += n_
        over += B.pts(groups[k_]) * n_
    # the limit: an abdomen of segments, all within it now
    UI.plate(sc, 12, 50, 948, 94)
    fx_line(sc, 24, 60, "{предел}")
    letters(sc, f"{total - over}/{limit}", 50, 62, "title", 16, col=(170, 240, 120), col2=(70, 150, 50), jitter=1)
    bx0, bx1 = 150, 938
    sb0, sw = UI.segbar(sc, bx0, 62, bx1, 16, total, limit, over)
    UI.drips(sc, 300, 900, 94, "#7a9a30", n=3, seed=7, Lmax=9)
    # the groups: comb cells, three across
    GX0, GY0, GCW, GCH = 12, 100, 224, 78
    for k_, (traits, soldier, chim, hue, name, count, new, badge, eat) in enumerate(groups):
        x0, y0 = GX0 + (k_ % 3) * (GCW + 8), GY0 + (k_ // 3) * (GCH + 6)
        hov = (k_ == anim.get("hover")) if anim else (variant is None and k_ == 2)   # the mouse over the wasps
        mk = marks.get(k_)
        UI.cell(sc, x0, y0, x0 + GCW, y0 + GCH, "hover" if hov else (mk[1] if mk else
                ("eat" if eat else ("new" if new else "normal"))))
        if hov:
            hover_at = (x0, y0)
        mut = B.MUTS.get(k_, (None,))[0]
        spr = W.build(traits, hue, "idle", soldier, k=1.05 if soldier else 1.35, chimera=chim, genes=W.genes_for(k_ * 7 + 3), rare=mut)
        if count > 1:
            spr2 = W.build(traits, hue + 0.03, "idle", soldier, k=0.85 if soldier else 1.1, chimera=chim, genes=W.genes_for(k_ * 7 + 4), rare=mut)
            put(sc, spr2, x0 + 26, y0 + GCH - 22, 0)
        put(sc, spr, x0 + 44, y0 + GCH - 8, 12)
        if mk:                                             # the leader's own mark: psi, two alien traits
            for m_, ik in enumerate(mk[0]):
                icon(sc, ik, x0 + 8 + m_ * 18, y0 + 6)
        elif k_ in B.MUTS and leader_name == "Матка":      # what it carries: the mutation's icon, top left
            icon(sc, "m_" + B.MUTS[k_][0], x0 + 8, y0 + 6)
        elif badge:
            icon(sc, B.KID_ICON[badge], x0 + 8, y0 + 6)
        if leader_name != "Матка" and "гнезд" in name:      # the nest is the Queen's own mutation
            name = "муравей-химера" if leader_name == "Чума" else "муравей"
        letters(sc, name, x0 + 80, y0 + 6, "text", 16, col=INK, jitter=1, seed=k_)
        cw = letters(sc, f"×{count}", x0 + 80, y0 + 28, "title", 16, col=(236, 220, 190), col2=(160, 130, 100))
        glyph(sc, "предел", x0 + 86 + cw, y0 + 31, 1)
        letters(sc, str(B.pts(groups[k_]) * count), x0 + 99 + cw, y0 + 28, "text", 16, col=MUTED)
        if new:
            fx_line(sc, x0 + 150, y0 + 28, f"{{потомок:+{new}}}")
        # one gem per creature, the eaten ones bitten
        step = min(14.0, 132.0 / max(1, count))
        for j in range(count):
            UI.gem(sc, x0 + 88 + j * step, y0 + 62, max(3.0, min(5.5, step * 0.46)), 7.0,
                   "eat" if j >= count - eat else "ok", bite=j >= count - eat)
    # natural selection: who killed, breeds
    UI.plate(sc, 12, 438, 700, 474)
    fx_line(sc, 24, 446, "{убийство} → {потомок}")
    for i, (name, kills, key) in enumerate(B.SELECTION):
        x = 140 + i * 140
        icon(sc, key, x, 447)
        UI.meter(sc, x + 22, 452, x + 92, 7, 10, round(10 * kills / 23), "#c04a3a" if i == 0 else "#8a6aa8")
        letters(sc, str(kills), x + 98, 446, "text", 16, col=MUTED)
    # correcting the selection
    UI.button(sc, 12, 486, 236, 528, "chitin")
    letters(sc, "Отбор заново", 124, 497, "text", 16, col=INK, align="center")
    UI.button(sc, 246, 486, 470, 528, "blood")
    letters(sc, "Съесть новых", 358, 497, "text", 16, col=INK, align="center")
    w_, _ = fx_line(sc, 0, 0, "{съедена} → {биомасса}", draw=False)
    fx_line(sc, 586 - w_ // 2, 498, "{съедена} → {биомасса}", dim=True)
    # spending biomass: each button says on whom, a line says what it does, the price beside it
    UI.plate(sc, 710, 100, 948, 474, antennae=True)
    heading(sc, "БИОМАССА", 724, 110, seed=4)
    spend = [("feed", feed_name, feed_line, feed_cost)] + SPEND[1:]
    for i, (key, label, line, cost) in enumerate(spend):
        y0 = 138 + i * 82
        UI.button(sc, 720, y0, 938, y0 + 34, "acid")
        icon(sc, key, 744, y0 + 9)
        letters(sc, label, 766, y0 + 9, "text", 16, col=INK)
        fx_line(sc, 730, y0 + 42, line, dim=True)
        wc, _ = fx_line(sc, 0, 0, f"{{биомасса:{cost}}}", draw=False)
        fx_line(sc, 930 - wc, y0 + 42, f"{{биомасса:{cost}}}")
    act_button(sc, 710, 482, 948, 534, "В БОЙ")
    key_on(sc, 236, 486, "R")
    if variant is None and not anim:                     # over a group: what the mouse's buttons do
        hx, hy = hover_at
        tip_box(sc, hx + 30, hy + 74, 236, ["{лкм} → {съедена:+1}", "{пкм} → {съедена:−1}", "Shift {лкм} → вся группа"])
        cursor(sc, hx + 150, hy + 40)
    # the living: an ant walking the limit plate, one let down on silk, eggs in a corner
    UI.creature(sc, bug((), "idle", 1.0, 41), 272, 52)
    UI.silk(sc, (560, 44), (560, 50), sag=0)
    UI.creature(sc, bug(("ant",), "attack", 0.85, 42, rare="spinner"), 566, 64, shadow=False)
    UI.creature(sc, larva("idle", 0.85), 690, 476)
    UI.creature(sc, bug(("wings",), "idle", 0.95, 43), 930, 104)
    UI.cobweb(sc, 2, 480, 26, quad=(1, 1))
    brood_leader_overlay(sc, leader_name, marks, (GX0, GY0, GCW, GCH))
    if ret:
        return sc
    name = "brood.png" if leader_name == "Матка" else f"brood_{LEADER_EN[leader_name]}.png"
    if variant == "tip":                         # the mouse over a group's newborn
        point_at(sc, "потомок", 0)
        name = "swarm_tip_glyph.png"
    img = sc.image(S)
    UI.WOBBLE[0] = 0.0
    img.save(out(name))
    print(name, img.size)


def wrap(text, width, kind="text", px=16):
    words, lines, cur = text.split(" "), [], ""
    for wd in words:
        if UI.rich_width((cur + " " + wd).strip(), kind, px) > width and cur:
            lines.append(cur)
            cur = wd
        else:
            cur = (cur + " " + wd).strip()
    return lines + [cur]


def heading(sc, text, x, y, col=(240, 196, 110), seed=0):
    w = letters(sc, text, x, y, "title", 16, col=col, col2=(170, 110, 50), jitter=1, drips=3, hairs=3, seed=seed)
    return w


# ---------------------------------------------------------------- the camp: the swarm picks a mutation itself
CAMP_BY = {   # the camp by leader: who is in the swarm (traits, soldier, name, count[, chimera]), the leader's offer
    "Матка": (None, ("m_nest", "Малое гнездо", "мутация Матки", "nest")),
    "Разум улья": ([((), True, "муравей-солдат", 2), ((), False, "муравей", 12), (("firefly",), False, "светлячок", 3),
                    (("scythes",), False, "богомол", 2), (("wings",), False, "оса", 2)],
                   ("m_psi_gland", "Пси-железа", "мутация Разума", "psi_gland")),
    "Пожиратель": ([((), True, "муравей-солдат", 3), ((), False, "муравей", 17), (("jumper",), False, "кузнечик", 3),
                    (("horn",), True, "жук-солдат", 1), (("stinger",), False, "скорпион", 2)],
                   ("m_table", "За столом", "мутация Пожирателя", "table")),
    "Чума": ([((), False, "муравей", 18), (("stinger",), False, "скорпион", 3), (("acid",), False, "бочонок", 3),
              (("acid",), False, "бочонок с рукой", 1, "hand"), (("wings",), False, "оса с червём", 1, "worm")],
             ("m_parasitoid", "Паразитоид", "мутация Чумы", "parasitoid")),
}
EVO_BY = {   # the evolution by leader: the forms in the swarm (form, name, count, evolutions taken[, chimera, mark]),
             # which is open, the biomass, a line by the purse
    "Матка": (None, None, 39, None),
    "Разум улья": ([(None, "муравей", 12, ("phalanx",), None, "m_psi_gland"), ("firefly", "светлячок", 3, ()),
                    ("scythes", "богомол", 2, ("saws",), None, "m_psi_dread"), ("wings", "оса", 2, ("syringe",))],
                   1, 39, None),
    "Пожиратель": ([(None, "муравей", 17, ("formic",)), ("jumper", "кузнечик", 3, ()), ("horn", "жук", 1, ("forked",)),
                    ("stinger", "скорпион", 2, ("vise",))], 1, 62, "из пасти: +12"),
    "Чума": ([(None, "муравей", 18, ()), ("acid", "бочонок", 4, ("scent",), "hand", "hand"),
              ("wings", "оса", 2, ("tough",), "worm", "worm"), ("firefly", "светлячок", 1, ("hood",)),
              ("stinger", "скорпион", 3, ())], 1, 39, None),
}


def vessel(sc, name, ex, ey, hot=False):
    """What an offer in the camp hatched from, each leader's own: the Queen's egg in its wax cell, the Mind's thought
    bubble, the Devourer's maw, the Plague's torn puffball. About 56×70, centred on (ex, ey)."""
    X, Y = sc.xx - ex, sc.yy - ey
    if name == "Матка":
        hx = lambda r: hexmask(sc, ex, ey, r)
        sc.rgb[hx(36)] = UI.OUTL
        ring = hx(35) & ~hx(27)
        sc.rgb[ring] = hexc("#8a5a14")
        sc.rgb[ring & (X + Y * 1.2 < -6)] = hexc("#c08a2c")
        sc.rgb[hx(27)] = hexc("#2a1606")
        egg = (X / 18.0) ** 2 + ((Y - 2) / 24.0) ** 2 <= 1
        sc.rgb[egg] = hexc("#b8d07a" if hot else "#8aa258")
        sc.rgb[egg & (X < -4) & (Y < -6)] = hexc("#e8f8b8")
        eo, _, _ = UI.edges(egg)
        sc.rgb[eo] = UI.OUTL
        for t in range(8):                                                # the crack it came out of
            sc.rgb[int(ey - 16 + (2 if t % 2 else -1)), int(ex - 14 + t * 4):int(ex - 12 + t * 4)] = UI.OUTL
    elif name == "Разум улья":
        import swarm_abilities as SA
        d = np.hypot(X, Y)
        if hot:
            sc.glow(ex, ey, 44, hexc("#b070ff"), 0.3)
        inner = d <= 31
        t = np.clip(d / 32.0, 0, 1)[..., None]
        sc.rgb[inner] = (hexc("#3a1866") * (1 - t) + hexc("#0e0618") * t)[inner]
        SA.ring(sc, ex, ey + 8, 20, 9, SA.PHERO, 0.4)
        sc.rgb[(d > 31) & (d <= 33)] = hexc("#8a5ad0")
        sc.rgb[(d > 32) & (d <= 33)] = hexc("#d0b0ff")
        sc.rgb[(d > 26) & (d <= 28) & (X < -8) & (Y < -8)] = hexc("#e8d8ff")
    elif name == "Пожиратель":
        d = np.hypot(X, Y / 1.08)
        a = np.arctan2(Y, X)
        if hot:
            sc.glow(ex, ey, 44, hexc("#ff4a30"), 0.25)
        sc.rgb[d <= 35 + np.sin(a * 7)] = UI.OUTL
        flesh = d <= 33 + np.sin(a * 7)
        sc.rgb[flesh] = hexc("#7a1a14")
        sc.rgb[flesh & (X + Y < -10)] = hexc("#b03a2a")
        inner = d <= 25
        sc.rgb[inner] = hexc("#1a0404")
        for j in range(12):                                               # the teeth
            a0 = j * 2 * np.pi / 12 + 0.2
            for k in range(7):
                q = k / 6
                r = 27 - q * 7
                w = 2.5 * (1 - q)
                for e in np.linspace(-w, w, 4):
                    xx = int(ex + np.cos(a0) * r - np.sin(a0) * e)
                    yy = int(ey + (np.sin(a0) * r + np.cos(a0) * e) * 1.08)
                    sc.rgb[yy, xx] = hexc("#ece2c8") if e < 0 else hexc("#b8a888")
    else:
        if hot:
            sc.glow(ex, ey, 44, hexc("#9ae030"), 0.25)
        outer = (X / 30.0) ** 2 + (Y / 36.0) ** 2 <= 1
        sc.rgb[outer] = UI.OUTL
        sac = (X / 28.0) ** 2 + (Y / 34.0) ** 2 <= 1
        sc.rgb[sac] = hexc("#8e8462")
        sc.rgb[sac & (X + Y < -8)] = hexc("#bcb28c")
        sc.rgb[sac & (X + Y > 16)] = hexc("#5e563e")
        a = np.arctan2(Y, X)
        tri = np.abs(((a * 9 / (2 * np.pi)) % 1.0) - 0.5) * 2
        hole = (X / 22.0) ** 2 + ((Y - 4) / 26.0) ** 2 <= (1 + 0.16 * tri) ** 2
        sc.rgb[hole & sac] = UI.OUTL
        inner = (X / 20.0) ** 2 + ((Y - 4) / 24.0) ** 2 <= (1 + 0.16 * tri) ** 2
        t = np.clip((Y + 20) / 50.0, 0, 1)[..., None]
        sc.rgb[inner] = (hexc("#0e1608") * (1 - t) + hexc("#4a7a1a" if hot else "#2a4010") * t)[inner]
        rnd = np.random.RandomState(int(ex + ey))
        for _ in range(8):
            wx, wy = ex + rnd.randint(-26, 26), ey + rnd.randint(-32, 32)
            if sac[wy - ey + ey, wx] and not inner[wy, wx]:
                sc.rgb[wy, wx] = hexc("#6a8a2a")
    sc.occ[(np.abs(X) < 38) & (np.abs(Y) < 40)] = True


def bed(sc, name, cx, by, w=40):
    """What a creature stands on in a leader's camp and evolution: the Queen's comb, a psi ring, gnawed bones,
    a patch of fungus."""
    X, Y = sc.xx - cx, sc.yy - by
    if name == "Матка":
        m = (np.abs(X) <= w) & (Y >= -2) & (Y <= 4) & (np.abs(X) + Y * 3 <= w + 6)
        sc.rgb[m] = hexc("#5a3608")
        for x in range(-w + 4, w - 2, 8):
            sc.rgb[by - 1:by + 3, cx + x] = hexc("#a0701e")
        sc.rgb[by - 2, cx - w:cx + w] = hexc("#c08a2c")
    elif name == "Разум улья":
        import swarm_abilities as SA
        SA.ring(sc, cx, by, w, w * 0.22, SA.PHERO, 0.7)
        SA.ring(sc, cx, by, w * 0.6, w * 0.13, SA.PHERO, 0.4)
    elif name == "Пожиратель":
        for (dx, dy, ang) in ((-w * 0.7, 2, 0.2), (w * 0.5, 3, -0.3), (-w * 0.1, 4, 0.05)):
            bx, by_ = cx + dx, by + dy
            for k in range(-7, 8):
                sc.rgb[int(by_ + np.sin(ang) * k), int(bx + np.cos(ang) * k)] = hexc("#d8ccb0")
            for e in (-8, 8):
                xx, yy = int(bx + np.cos(ang) * e), int(by_ + np.sin(ang) * e)
                sc.rgb[yy - 1:yy + 2, xx - 1:xx + 2] = hexc("#ece2c8")
    else:
        for (dx, r) in ((-w * 0.8, 6), (-w * 0.55, 4), (w * 0.6, 7), (w * 0.85, 4)):
            fungus(sc, int(cx + dx), int(by + 2), r)


def dress_screen(sc, name, x=560):
    """A swarm screen made the leader's: its signs on the wing, the edge in its colour."""
    beam_marks(sc, name, x=x)
    _rim(sc, LEADER_COL[name], y0=46)


def camp(variant=None, leader_name="Матка", ret=False):
    import swarm_screens as SS
    who_, own = CAMP_BY[leader_name]
    who_ = who_ or SS.CAMP_WHO
    sc = frame_screen(73)
    UI.wing(sc, 0, 0, WW, 44)
    UI.drips(sc, 60, 900, 44, "#b06818", n=6, seed=5)
    title(sc, "УЛЕЙ", seed=21)
    help_button(sc)
    # who
    UI.plate(sc, 12, 52, 286, 446, antennae=True)
    heading(sc, "КТО", 26, 64, seed=1)
    for i, row in enumerate(who_):
        traits, soldier, name, n = row[:4]
        chim = row[4] if len(row) > 4 else None
        y0 = 90 + i * 58
        UI.cell(sc, 20, y0, 278, y0 + 52, "hi" if i == 0 else "normal")
        put(sc, W.build(traits, 0.03, "idle", soldier, k=1.1 if soldier else 1.4, chimera=chim, genes=W.genes_for(70 + i)),
            62, y0 + 46, 12)
        letters(sc, name, 110, y0 + 9, "text", 16, col=GOLD if i == 0 else INK, jitter=1, seed=i)
        letters(sc, f"×{n}", 110, y0 + 28, "text", 16, col=MUTED)
    # what fell out: three random offers, one of them or nothing
    UI.plate(sc, 296, 52, 652, 446, antennae=True)
    heading(sc, "ЧТО ВЫПАЛО", 310, 64, seed=2)
    fx_line(sc, 310, 84, "{выбор:1 из 3}", dim=True)
    offers = [("horn", "Рог", "деталь", ["{начало} → {урон:+2} {дроб}"], (236, 224, 196)),
              ("m_spinner", "Прядильные железы", "общая мутация", FX["spinner"][:2], (206, 206, 222)),
              (own[0], own[1], own[2], FX[own[3]], EPITHET[leader_name][1])]
    X, Y = sc.xx, sc.yy
    for k_, (key, name, kind, what, kcol) in enumerate(offers):
        y0 = 110 + k_ * 108
        UI.cell(sc, 306, y0, 642, y0 + 100, "hi" if k_ == 0 else ("hover" if k_ == 1 else "normal"))
        ex, ey = 346, y0 + 50                                   # each offer hatched from the leader's own vessel
        vessel(sc, leader_name, ex, ey, hot=k_ == 0)
        icon(sc, key, ex - 16, ey - 12, 2)
        letters(sc, name, 386, y0 + 10, "text", 16, col=GOLD if k_ == 0 else INK, jitter=1, seed=k_)
        letters(sc, kind, 386, y0 + 26, "text", 16, col=kcol)
        fx_rows(sc, 386, y0 + 46, 244, what[:1], dim=bool(k_))
    # what it becomes
    UI.plate(sc, 662, 52, 948, 446, antennae=True)
    UI.engrave(sc, leader(leader_name, "idle", 2.4 if leader_name == "Матка" else 3.2), 806, 420, col="#2a2234", k=0.9)
    heading(sc, "КАКИМ СТАНЕТ", 676, 64, seed=3)
    for bx in (724, 878):
        bed(sc, leader_name, bx, 262, 40)
    put(sc, W.build((), 0.03, "idle", True, k=3.0, genes=W.genes_for(70)), 724, 262, 0)
    put(sc, W.build(("ant", "horn"), 0.03, "idle", True, k=3.0, genes=W.genes_for(70)), 878, 262, 0)
    letters(sc, "сейчас", 724, 272, "text", 16, col=MUTED, align="center")
    letters(sc, "с рогом", 878, 272, "text", 16, col=GOLD, align="center")
    UI.silk(sc, (764, 196), (830, 196), sag=-6, col="#e8c050")
    fx_rows(sc, 676, 316, 262, offers[0][3] + ["{@horn} {наследие}"], lh=30)
    fx_line(sc, 676, 384, "→ {солдат} ×2 · {потомок}", dim=True)
    # leave / mutate
    UI.button(sc, 12, 470, 300, 520, "chitin")
    letters(sc, "Отказаться", 156, 486, "title", 16, col=INK, align="center")
    key_on(sc, 300, 470, "Esc")
    act_button(sc, 690, 466, 948, 524, "МУТИРОВАТЬ")

    if variant != "confirm":
        cursor(sc, 560, 240)                     # the mouse over the second offer: its rim goes acid
    # the living
    UI.creature(sc, bug(("stinger",), "idle", 1.0, 71), 230, 54)
    UI.silk(sc, (600, 44), (600, 62), sag=0)
    UI.creature(sc, larva("idle", 0.8), 604, 76, shadow=False)
    UI.creature(sc, bug(("wings",), "idle", 1.0, 72), 930, 470)
    UI.creature(sc, clutch(0.9), 640, 448)
    UI.cobweb(sc, 2, 448, 28, quad=(1, 1))
    if leader_name != "Матка":
        dress_screen(sc, leader_name)
    name = "swarm_camp.png" if leader_name == "Матка" else f"swarm_camp_{LEADER_EN[leader_name]}.png"
    if variant == "confirm":                     # «Отказаться» loses all three: asked first
        confirm(sc, "ОТКАЗАТЬСЯ?", ["{@horn} {@m_spinner} {@" + own[0] + "} → ✕"], "Отказаться")
        name = "swarm_confirm.png"
    if ret:
        return sc
    img = sc.image(S)
    UI.WOBBLE[0] = 0.0
    img.save(out(name))
    print(name, img.size)


# ---------------------------------------------------------------- the evolution of a form
def evolution(variant=None, leader_name="Матка", ret=False):
    import swarm_screens as SS
    import swarm_evo as EV
    forms_, chosen, bio, purse_line = EVO_BY[leader_name]
    forms_ = forms_ or SS.FORMS_IN_SWARM
    chosen = SS.CHOSEN if chosen is None else chosen
    sc = frame_screen(71)
    ALT[0] = variant == "alt"
    bio = 20 if variant == "poor" else bio
    UI.wing(sc, 0, 0, WW, 44)
    UI.drips(sc, 60, 900, 44, "#b06818", n=6, seed=8)
    title(sc, "ЭВОЛЮЦИЯ", seed=23)
    help_button(sc, alt=ALT[0])
    icon(sc, "biomass", 700, 8, 2)
    letters(sc, str(bio), 740, 10, "title", 16, col=(170, 240, 120), col2=(70, 150, 50), jitter=1)
    if purse_line:                                       # the leader's own rule, by the purse
        letters(sc, purse_line, 690, 12, "text", 16, col=EPITHET[leader_name][1], align="right")
    UI.plate(sc, 12, 52, 300, 446, antennae=True)
    heading(sc, "ФОРМЫ В РОЕ", 26, 64, seed=4)
    for i, row in enumerate(forms_):
        form, name, n, taken = row[:4]
        chim = row[4] if len(row) > 4 else None
        mark = row[5] if len(row) > 5 else None
        y0 = 90 + i * 58
        UI.cell(sc, 20, y0, 292, y0 + 52, "hi" if i == chosen else "normal")
        put(sc, W.build(() if form is None else (form,), 0.0, "idle", False, k=1.35, chimera=chim, genes=W.genes_for(60 + i),
                        evo=taken), 62, y0 + 46, 12)
        if mark:                                         # the leader's mark on the form: psi, an alien trait
            icon(sc, mark, 24, y0 + 4)
        letters(sc, name, 108, y0 + 8, "text", 16, col=GOLD if i == chosen else INK, jitter=1, seed=i)
        letters(sc, f"×{n}", 110, y0 + 28, "text", 16, col=MUTED)
        for k_ in range(3):                                  # three slots: an evolution's icon, or empty
            if k_ < len(taken):
                icon(sc, "evo_" + taken[k_], 214 + k_ * 22, y0 + 26)
            else:
                cond_plate(sc, 214 + k_ * 22, y0 + 26, 230 + k_ * 22, y0 + 42)
    form, name, n, taken = forms_[chosen][:4]
    UI.plate(sc, 310, 52, 948, 446, antennae=True)
    if leader_name == "Матка":
        UI.engrave(sc, bug((form,), "idle", 5.0, 3), 640, 470, col="#2a2234", k=0.9)
    else:
        UI.engrave(sc, leader(leader_name, "idle", 4.0), 640, 470, col="#2a2234", k=0.9)
    heading(sc, f"{name.upper()} ×{n}", 326, 64, seed=5)
    # the price of each next evolution: the paid one struck out, the one now marked, the next one dim
    cx_ = 326 + glyph(sc, "биомасса", 326, 82, 2) + 8
    for j, c_ in enumerate(SS.COSTS):
        t_ = str(c_)
        tw = UI.text_width(t_)
        if j < len(taken):
            letters(sc, t_, cx_, 86, "text", 16, col=PALE)
            sc.rgb[94, cx_ - 1:cx_ + tw + 1] = hexc("#c04a3a")
        elif j == len(taken):
            letters(sc, t_, cx_, 86, "text", 16, col=GOLD)
            sc.rgb[104:106, cx_:cx_ + tw] = hexc("#b8f030")
        else:
            letters(sc, t_, cx_, 86, "text", 16, col=MUTED)
        cx_ += tw + 22
    nxt = SS.COSTS[len(taken)]
    for j, (key, ename, what, look) in enumerate(EV.EVO[form]):
        x0 = 322 + j * 208
        is_taken = key in taken
        UI.cell(sc, x0, 108, x0 + 200, 438, "hi" if j == 1 else ("new" if is_taken else "normal"))
        icon(sc, "evo_" + key, x0 + 12, 118, 2)
        letters(sc, ename, x0 + 50, 120, "text", 16, col=GOLD if j == 1 else INK, jitter=1, seed=j)
        if is_taken:
            letters(sc, "взята", x0 + 50, 138, "text", 16, col=GREEN)
        else:
            fx_line(sc, x0 + 50, 136, f"{{биомасса:{nxt}}}")
        fx_rows(sc, x0 + 12, 170, 180, EV.EVO_FX[key], lh=28)
        if leader_name != "Матка":
            bed(sc, leader_name, x0 + 104, 380, 50)
        put(sc, W.build((form,), -0.08, "idle", False, k=3.2, genes=W.genes_for(3), evo=(key,)), x0 + 104, 380,
            34 if leader_name == "Матка" else 0)
    UI.button(sc, 12, 470, 300, 520, "chitin")
    letters(sc, "Назад", 156, 486, "title", 16, col=INK, align="center")
    key_on(sc, 300, 470, "Esc")
    act_button(sc, 660, 466, 948, 524, f"ВЗЯТЬ · {nxt}", dim=bio < nxt)
    if bio < nxt:                                        # pressed or pointed at: why not
        tip_box(sc, 700, 396, 220, [f"не хватает {{биомасса:{nxt - bio}}}"])
        cursor(sc, 820, 492)
    UI.creature(sc, bug((), "idle", 1.0, 73), 200, 54)
    UI.creature(sc, bug(("horn",), "idle", 0.9, 74), 600, 448)
    UI.silk(sc, (700, 44), (700, 62), sag=0)
    UI.creature(sc, bug(("ant",), "attack", 0.85, 75, rare="spinner"), 706, 76, shadow=False)
    UI.cobweb(sc, 958, 448, 30, quad=(-1, 1))
    if leader_name != "Матка":
        dress_screen(sc, leader_name, x=480)
    name = "swarm_alt_words.png" if ALT[0] else ("swarm_tip_disabled.png" if variant == "poor" else "swarm_evolution_screen.png")
    if leader_name != "Матка":
        name = f"swarm_evolution_{LEADER_EN[leader_name]}.png"
    ALT[0] = False
    if ret:
        return sc
    img = sc.image(S)
    UI.WOBBLE[0] = 0.0
    img.save(out(name))
    print(name, img.size)


# ---------------------------------------------------------------- the brood's finds, and what the leaders' pools add
FINDS_FX = [   # when each find comes, and what it gives (fxg.py)
    ("{конец} {порода:×2}", ["{потомок:×3} {порода}", "{мутация:✕}"]),
    ("{рабочая} {убийство:№1}", ["{кокон} → {солдат}"]),
    ("{дикие}", ["{новая_форма:×3}"]),
    ("{босс}", ["{потомок} → {гигант}"]),
    ("{тело} {живой}", ["{потомок:1–2} → {химера}"]),
]


def finds():
    import brood as B
    from swarm_abilities import render_small
    WW_, HH_ = 960, 300
    UI.WOBBLE[0] = 1.3
    sc = UI.nest(WW_, HH_, 33)
    UI.wing(sc, 0, 0, WW_, 44)
    UI.drips(sc, 60, 900, 44, "#b06818", n=5, seed=12)
    title(sc, "НАХОДКИ", seed=27)
    CW_ = 184
    xs = [12 + i * (CW_ + 4) for i in range(5)]
    for x0 in xs:
        UI.cell(sc, x0, 52, x0 + CW_, 292, "find")
    by = 196
    x0 = xs[0]
    for j, dx in enumerate((46, 92, 140)):
        put(sc, W.build(("stinger",), -0.08 + 0.01 * j, "idle", False, k=1.9, genes=W.genes_for(3)), x0 + dx, by - (16 if j == 1 else 0), 16)
    x0 = xs[1]
    put(sc, W.build(("ant", "horn"), 0.05, "idle", False, k=1.8, genes=W.genes_for(8)), x0 + 32, by, 12)
    put(sc, render_small(B.cocoon_model().scaled(1.5), 2.2), x0 + 90, by, 20)
    put(sc, W.build(("ant", "horn"), 0.05, "idle", True, k=1.8, genes=W.genes_for(8)), x0 + 148, by, 18)
    x0 = xs[2]
    for j, (dx, dy) in enumerate(((50, 0), (96, -18), (138, 2))):
        put(sc, W.build(("firefly",), 0.08 * (j - 1), "idle", False, k=1.9, genes=W.genes_for(40 + j)), x0 + dx, by + dy, 14)
    x0 = xs[3]
    put(sc, render_small(B.giant_egg_model(), 2.4, size=2), x0 + 92, by, 40)
    x0 = xs[4]
    put(sc, W.build(("acid",), 0.0, "idle", False, k=1.9, chimera="hand", genes=W.genes_for(50)), x0 + 54, by, 16)
    put(sc, W.build(("ant",), 0.05, "idle", False, k=1.9, chimera="face", genes=W.genes_for(51)), x0 + 134, by, 14)
    icons_ = ["evolve", "larva", "ant", "clutch", "hand"]
    for i, (x0, (name, _, _), (when, what)) in enumerate(zip(xs, B.FINDS, FINDS_FX)):
        cx = x0 + CW_ / 2
        icon(sc, icons_[i], x0 + 10, 60)
        for j, ln in enumerate(wrap(name, CW_ - 40)):
            letters(sc, ln, x0 + 30, 61 + j * 17, "text", 16, col=GOLD, jitter=1, seed=i + j)
        for j, ln in enumerate([when] + what):
            w_, _ = fx_line(sc, 0, 0, ln, draw=False)
            fx_line(sc, int(cx - w_ / 2), (96 if j == 0 else by + 16 + (j - 1) * 28), ln, dim=(j == 0))
    UI.creature(sc, bug((), "idle", 0.9, 81), 300, 54)
    UI.cobweb(sc, 958, 46, 30, quad=(-1, 1))
    img = sc.image(S)
    UI.WOBBLE[0] = 0.0
    img.save(out("brood_finds.png"))
    print("brood_finds.png", img.size)


def pools():
    import brood as B
    import swarm_leaders as SL
    import swarm_abilities as SA
    import swarm_effects as E
    WW_, HH_ = 960, 360
    UI.WOBBLE[0] = 1.3
    sc = UI.nest(WW_, HH_, 35)
    UI.wing(sc, 0, 0, WW_, 44)
    UI.drips(sc, 60, 900, 44, "#b06818", n=5, seed=14)
    title(sc, "МУТАЦИИ ЛИДЕРОВ", seed=29)
    PW_ = 232
    xs = [12 + i * (PW_ + 2) for i in range(4)]
    for x0 in xs:
        UI.cell(sc, x0, 52, x0 + PW_, 352, "find")
    heads = [("Брачный полёт", FX["flight"][0], "m_flight"), ("Гибрид", FX["hybrid"][0], "m_hybrid"),
             ("Откормленная", FX["fattened"][0], "m_fattened"), ("Чья мутация", None, "m_nest")]
    for x0, (h, sub, key) in zip(xs, heads):
        icon(sc, key, x0 + 12, 60, 2)
        letters(sc, h, x0 + 50, 62, "text", 16, col=GOLD, jitter=1, seed=len(h))
        if sub:
            fx_line(sc, x0 + 50, 82, sub)
    # mating flight
    x0 = xs[0]
    put(sc, W.build(("ant",), 0.05, "attack", False, k=1.9, genes=W.genes_for(61), rare="flight"), x0 + 60, 178, 14)
    for j, (tr, sol, sd, nm) in enumerate(((("horn",), True, 62, "жук"), (("stinger",), False, 63, "скорпион"), (("wings",), False, 64, "оса"))):
        cy = 110 + j * 62
        UI.cell(sc, x0 + 128, cy, x0 + 222, cy + 56, "hi" if j == 1 else "normal")
        put(sc, W.build(tr, 0.0, "idle", sol, k=1.0 if sol else 1.3, genes=W.genes_for(sd)), x0 + 160, cy + 48, 8)
        letters(sc, nm, x0 + 175, cy + 3, "text", 16, col=GOLD if j == 1 else MUTED, align="center")
    UI.silk(sc, (x0 + 76, 134), (x0 + 132, 196), sag=8, col="#f0c040")
    act_button(sc, x0 + 14, 300, x0 + PW_ - 14, 338, "СПАРИТЬ")
    # hybrid
    x0 = xs[1]
    put(sc, W.build(("wings",), 0.0, "idle", False, k=1.3, genes=W.genes_for(65)), x0 + 60, 140, 8)
    put(sc, W.build(("stinger",), -0.08, "idle", False, k=1.3, genes=W.genes_for(66)), x0 + 170, 140, 10)
    UI.silk(sc, (x0 + 70, 128), (x0 + 160, 128), sag=6, col="#c0c0d0")
    letters(sc, "оса × скорпион", x0 + PW_ / 2, 150, "text", 16, col=MUTED, align="center")
    put(sc, W.build(("wings", "stinger"), -0.04, "idle", False, k=2.1, genes=W.genes_for(67), rare="hybrid"), x0 + 100, 252, 16)
    ex, ey = x0 + 190, 224
    E.blob(sc, ex, ey, 5, hexc("#a8d060"), glow=0.1)
    for dd in range(-8, 9):
        E.dot(sc, ex + dd, ey + dd * 0.9, hexc("#e04a3a"))
        E.dot(sc, ex + dd, ey - dd * 0.9, hexc("#e04a3a"))
    w_, _ = fx_line(sc, 0, 0, FX["hybrid"][1], draw=False)
    fx_line(sc, int(x0 + PW_ / 2 - w_ / 2), 290, FX["hybrid"][1])
    # fattened
    x0 = xs[2]
    put(sc, W.build((), 0.05, "idle", False, k=1.9, genes=W.genes_for(68), rare="fattened"), x0 + 56, 168, 14)
    UI.meter(sc, x0 + 20, 186, x0 + 96, 8, 5, 3, "#e8c070")
    fx_line(sc, x0 + 20, 198, "{жир:3}")
    SA.arrow(sc, x0 + 104, x0 + 128, 140)
    put(sc, SL.build("Пожиратель", "idle", 0.42, stage=1), x0 + 180, 170, 18)
    fx_line(sc, x0 + 16, 240, FX["fattened"][1])
    UI.button(sc, x0 + 14, 300, x0 + PW_ - 14, 338, "blood")
    letters(sc, "СКОРМИТЬ", x0 + PW_ / 2, 312, "title", 16, col=INK, align="center")
    # whose mutation
    x0 = xs[3]
    rows = [("m_nest", "Матки", B.POOL_COL["Матка"]), ("m_psi_gland", "Разума", B.POOL_COL["Разум улья"]),
            ("m_sated", "Пожирателя", B.POOL_COL["Пожиратель"]), ("m_spores", "Чумы", B.POOL_COL["Чума"]),
            ("m_spinner", "общая", B.POOL_COL["общая"]), ("m_hybrid", "бесплоден", B.POOL_COL["бесплоден"])]
    for k_, (key, t, col) in enumerate(rows):
        y = 108 + k_ * 36
        icon(sc, key, x0 + 18, y, 2)
        letters(sc, t, x0 + 60, y + 8, "text", 16, col=col, jitter=1, seed=k_)
    UI.creature(sc, bug(("wings",), "idle", 0.9, 82), 700, 54)
    UI.cobweb(sc, 2, 46, 30, quad=(1, 1))
    img = sc.image(S)
    UI.WOBBLE[0] = 0.0
    img.save(out("brood_pools.png"))
    print("brood_pools.png", img.size)


# ---------------------------------------------------------------- how each leader changes the flocks
def flocks():
    import swarm_effects as E
    WW_, HH_ = 960, 330
    UI.WOBBLE[0] = 1.3
    sc = UI.nest(WW_, HH_, 37)
    UI.wing(sc, 0, 0, WW_, 44)
    UI.drips(sc, 60, 900, 44, "#b06818", n=5, seed=16)
    title(sc, "СТАИ", seed=31)
    PW_ = 232
    xs = [12 + i * (PW_ + 4) for i in range(4)]
    for x0 in xs:
        UI.cell(sc, x0, 52, x0 + PW_, 322, "find")
    heads = [("Матка", "Тесные стаи", ABIL_FX["Тесные стаи"][0], ABIL_FX["Тесные стаи"][1]),
             ("Разум улья", "Одна мысль", ABIL_FX["Одна мысль на стаю"][0], "минус: лишний {урон} → ✕"),
             ("Пожиратель", "Свора", "{рой} {тело} → {лидер}", ABIL_FX["Свора"][2]),
             ("Чума", "Пёстрые стаи", ABIL_FX["Пёстрые стаи"][0], "минус: {скорость} у каждой своя")]
    for x0, (who, name, sub, minus) in zip(xs, heads):
        letters(sc, who, x0 + 12, 58, "text", 16, col=MUTED)
        letters(sc, name, x0 + 12, 76, "text", 16, col=GOLD, jitter=1, seed=len(name))
        fx_line(sc, x0 + 12, 100, sub)
        w_, _ = fx_line(sc, 0, 0, minus, draw=False)
        fx_line(sc, int(x0 + PW_ / 2 - w_ / 2), 290, minus)
    ZD = 0.75

    def cellbox(x, y, w, h, col):
        for xx in range(int(x), int(x + w)):
            for yy in (int(y), int(y + h - 1)):
                if (xx + yy) % 3:
                    sc.rgb[yy, xx] = hexc(col)
        for yy in range(int(y), int(y + h)):
            for xx in (int(x), int(x + w - 1)):
                if (xx + yy) % 3:
                    sc.rgb[yy, xx] = hexc(col)

    # Матка: four in a cell, and six
    x0 = xs[0]
    for k_, (cx, n, lab) in enumerate(((x0 + 60, 4, "обычно"), (x0 + 166, 6, "у Матки"))):
        cellbox(cx - 44, 150, 88, 70, "#c9b27a")
        for j in range(n):
            put(sc, bug((), "idle", ZD, 100 + j), cx - 26 + (j % 2) * 30 + (j // 2 % 2) * 6, 172 + (j // 2) * 18, 0)
        letters(sc, str(n), cx, 226, "title", 16, col=GOLD if k_ else INK, align="center")
        letters(sc, lab, cx, 248, "text", 16, col=MUTED, align="center")
    # Разум: the whole flock into one target, the other enemy left alone
    x0 = xs[1]
    t1, t2 = E.golem("Механик"), E.human("Изобретатель")
    put(sc, t1, x0 + 186, 214, 0)
    put(sc, t2, x0 + 196, 276, 0)
    for j, (dx, dy) in enumerate(((40, 160), (30, 196), (56, 232), (80, 182), (70, 262))):
        put(sc, bug(("scythes",), "attack", ZD, 110 + j), x0 + dx, dy, 0)
        UI.silk(sc, (x0 + dx + 10, dy - 10), (x0 + 166, 190), sag=-4, col="#c8a0ff")
    E.burst(sc, x0 + 170, 190, 9, hexc("#c8a0ff"))
    # Пожиратель: the pack runs where he ran; the bodies are left for him
    x0 = xs[2]
    put(sc, leader("Пожиратель", "attack", 0.6), x0 + 150, 214, 16)
    E.speed(sc, x0 + 96, 204, 4, 22)
    for j, (dx, dy) in enumerate(((60, 182), (44, 222), (84, 246), (28, 264))):
        put(sc, bug((), "attack", ZD, 120 + j), x0 + dx, dy, 0)
    for dx, dy in ((150, 266), (204, 250)):                   # the bodies, left lying for him
        E.splash(sc, x0 + dx, dy, 18, hexc("#7a1a14"), 0.7)
        put(sc, E.lit(bug((), "idle", ZD, 150 + dx), (40, 16, 14), 0.6), x0 + dx, dy - 1, 0)
        sc.glow(x0 + dx, dy - 6, 14, hexc("#d02a1e"), 0.4)
    letters(sc, "ему", x0 + 204, 222, "text", 16, col=(255, 140, 110), align="center")
    # Чума: one flock of all kinds, pairs inside it
    x0 = xs[3]
    cellbox(x0 + 24, 140, 184, 130, "#9ae060")
    kinds = [((), 130), (("wings",), 131), (("stinger",), 132), (("horn",), 133), (("acid",), 134), (("spitter",), 135)]
    pos = [(60, 176), (120, 170), (176, 182), (66, 230), (128, 236), (182, 250)]
    for (tr, sd), (dx, dy) in zip(kinds, pos):
        put(sc, bug(tr, "idle", ZD, sd), x0 + dx, dy, 0)
    UI.silk(sc, (x0 + 66, 214), (x0 + 128, 222), sag=8, col="#f0c040")
    UI.silk(sc, (x0 + 120, 156), (x0 + 176, 166), sag=8, col="#f0c040")
    UI.creature(sc, bug((), "idle", 0.9, 140), 470, 54)
    UI.cobweb(sc, 958, 46, 30, quad=(-1, 1))
    img = sc.image(S)
    UI.WOBBLE[0] = 0.0
    img.save(out("swarm_flocks.png"))
    print("swarm_flocks.png", img.size)


# ---------------------------------------------------------------- the battle itself, with the swarm's interface over it
def tug(sc, x0, y0, x1, y1, share):
    """Who is winning, at a glance: the swarm's acid-green comb pushing from the left, the Foundry's hot iron from the
    right, a jagged seam throwing sparks where they meet."""
    m = UI.chamfer_mask(sc, x0, y0, x1, y1, 4)
    rim, _, _ = UI.edges(m)
    X, Y = sc.xx, sc.yy
    t = np.clip((Y - y0) / max(1, y1 - y0), 0, 1)[..., None]
    mid = x0 + (x1 - x0) * share
    seam = mid + np.where((Y // 2) % 2 == 0, 2, -2)
    left, right = m & (X < seam), m & (X >= seam)
    sw = hexc("#b4f47a") * (1 - t) + hexc("#2a6224") * t
    fo = hexc("#f09a50") * (1 - t) + hexc("#5a2416") * t
    sc.rgb[left] = sw[left]
    sc.rgb[right] = fo[right]
    UI.comb(sc, left, x0, y0, hexc("#1e4a1a"), 0.55, R=4)
    for x in range(int(mid) + 8, x1 - 4, 12):              # rivets in the iron
        yc = (y0 + y1) // 2
        sc.rgb[yc - 1:yc + 1, x:x + 2] = hexc("#ffd0a0")
        sc.rgb[yc + 1, x:x + 2] = hexc("#3a160e")
    edge = m & (np.abs(X - seam) < 1)
    sc.rgb[edge] = hexc("#fff4c8")
    sc.rgb[rim] = hexc("#0a060e")
    sc.glow(mid, (y0 + y1) / 2, 14, hexc("#ffd890"), 0.6)
    for dx, dy in ((-3, -6), (4, -7), (6, 5), (-5, 6)):     # sparks off the seam
        sc.rgb[int((y0 + y1) / 2 + dy), int(mid + dx)] = hexc("#ffe8a0")


def cursor(sc, x, y):
    """The mouse arrow, pixel by pixel."""
    rows = ["o.........", "oo........", "o#o.......", "o##o......", "o###o.....", "o####o....", "o#####o...",
            "o######o..", "o###oooo..", "o#o#o.....", "oo.o#o....", "o..o#o....", ".....oo..."]
    for j, row in enumerate(rows):
        for i, ch in enumerate(row):
            if ch != ".":
                sc.rgb[y + j, x + i] = hexc("#0a060e") if ch == "o" else hexc("#f4ecd8")


def battle_wing(sc, count, ng, paused=False, share=0.6, turn=5):
    """The battle's one thin wing: the swarm against the Foundry, the speed, the turn small by it."""
    UI.wing(sc, 0, 0, WW, 34)
    letters(sc, f"рой {count - 1}", 16, 8, "title", 16, col=(170, 240, 120), col2=(70, 150, 50))
    tug(sc, 144, 10, 520, 25, share)
    letters(sc, f"Литейщик: {ng - 1} из {ng}", 530, 9, "text", 16, col=(214, 196, 150))
    letters(sc, f"ход {turn}", 728, 9, "text", 16, col=MUTED, align="right")
    for x0, x1, t, on, key in ((736, 784, "II", paused, "Пробел"), (790, 838, "×2", not paused, "Tab"),
                               (844, 952, "в конец »", False, "End")):
        UI.button(sc, x0, 6, x1, 28, "amber" if on else "chitin")
        letters(sc, t, (x0 + x1) / 2, 9, "text", 16, col=DARK if on else INK, outline=not on, align="center")
        kw = UI.text_width(key, "text", 16) + 12
        keycap(sc, int((x0 + x1) / 2 - kw / 2), 31, key)


def battle_hud(ret=False, pops=True):
    """The battle runs itself: the interface is one thin wing — the sides' tug of war, the speed. Everything else is
    on the field: the leader's health over the leader, an ability's icon popping up when it fires, states over the
    units. On pause, pointing at anyone opens their card."""
    import copy
    import battle as BT
    import swarm_status as ST
    sc0, count, ng = BT.build("Матка")
    qx, qy = BT.X0 + 15.6 * BT.CW, BT.Y0 + 8.4 * BT.CH
    qtop = ST.top_of(W.queen(0.0, "attack", k=0.92), qy)
    lx, ly = BT.X0 + 2.5 * BT.CW, BT.Y0 + 6.8 * BT.CH                  # the Foundry's leader, Зодчий
    ltop = ST.top_of(BT.LH.GH.build(BT.LH.ZODCHIY, "idle", 1.05), ly)
    n6 = BT.CELLS[6]                                                    # the Guard, for the enemy's card
    gx, gy = BT.X0 + (5 + n6 / 2) * BT.CW + 16, BT.Y0 + (6 + n6 * 0.72) * BT.CH
    for mode in ("run", "pause", "enemy"):
        paused = mode != "run"
        sc = copy.deepcopy(sc0)
        HOVER.clear()
        UI.WOBBLE[0] = 1.0
        # on the field: both leaders' health over them, a crown by it; Кладка popping up as it fires
        UI.meter(sc, qx - 46, qtop - 12, qx + 46, 7, 10, 8, "#c04a3a")
        glyph(sc, "лидер", qx - 64, qtop - 14, 2)
        UI.meter(sc, lx - 40, ltop - 12, lx + 40, 7, 10, 6, "#d08a3a")
        glyph(sc, "лидер", lx - 58, ltop - 14, 2)
        px_, py_ = qx - 104, qtop - 34
        if pops:
            sc.glow(px_ + 16, py_ + 16, 22, hexc("#f0c060"), 0.45)
            icon(sc, "clutch", px_, py_, 2)
            letters(sc, "Кладка", px_ + 16, py_ + 34, "text", 16, col=GOLD, align="center", jitter=1, seed=5)
        battle_wing(sc, count, ng, paused)
        name = "swarm_battle_hud.png"
        if ret:
            return sc
        if mode == "enemy":                         # the enemy has a card too: the Guard
            cx0, cy0, cx1 = int(gx - 330), int(gy - 40), int(gx - 50)
            rows_ = ["{здоровье:100} {броня:4} {скорость:1}", "{урон:1–6 +3} {дроб} {дальность:1}",
                     "заслон: {радиус:1} → {цель:1}", "{огонь} ×¼ · {яд:✕} · {страх:✕}"]
            cy1 = fx_rows(sc, cx0 + 10, cy0 + 44, cx1 - cx0 - 20, rows_, draw=False) + 10
            UI.cell(sc, cx0, cy0, cx1, cy1, "normal", col="#b0743a")
            letters(sc, "Страж", cx0 + 12, cy0 + 10, "text", 16, col=(240, 196, 140), jitter=1, seed=3)
            letters(sc, "голем Литейщика", cx0 + 12, cy0 + 26, "text", 16, col=MUTED)
            fx_rows(sc, cx0 + 10, cy0 + 44, cx1 - cx0 - 20, rows_)
            cursor(sc, int(gx) + 10, int(gy) - 40)
            name = "swarm_battle_enemy.png"
        elif paused:                                # on pause: point at a spitter and read its card
            sx_, sy_ = 566, 452
            cx0, cy0, cx1 = 572, 296, 826
            rows_ = ["{каждые:2} → {яд} {клей:1} {дальность:3}", "{через:1}", "минус: {атака} → {урон:−}"]
            cy1 = fx_rows(sc, cx0 + 10, cy0 + 44, cx1 - cx0 - 20, rows_, draw=False) + 10
            UI.cell(sc, cx0, cy0, cx1, cy1, "hi")
            icon(sc, "spitter", cx0 + 8, cy0 + 6, 2)
            letters(sc, "Паук-плевун", cx0 + 44, cy0 + 10, "text", 16, col=GOLD, jitter=1, seed=7)
            letters(sc, "рабочая", cx0 + 44, cy0 + 26, "text", 16, col=MUTED)
            fx_rows(sc, cx0 + 10, cy0 + 44, cx1 - cx0 - 20, rows_)
            cursor(sc, sx_ - 2, sy_ - 14)
            name = "swarm_battle_pause.png"
        img = sc.image(S)
        UI.WOBBLE[0] = 0.0
        img.save(out(name))
        print(name, img.size)


# ---------------------------------------------------------------- after the battle: the battle changes the breed
def aftermath(variant=None):
    import brood as B
    import swarm_effects as E
    sc = frame_screen(37)
    UI.wing(sc, 0, 0, WW, 44)
    UI.drips(sc, 60, 900, 44, "#b06818", n=6, seed=17)
    title(sc, "ПОБЕДА", seed=33)
    help_button(sc)
    # losses
    UI.plate(sc, 12, 52, 300, 446, antennae=True)
    heading(sc, "ПОТЕРИ", 26, 64, seed=6)
    for j in range(9):
        put(sc, E.lit(bug(((), ("stinger",), ("wings",))[j % 3], "idle", 1.25, 160 + j), (26, 18, 16), 0.7), 56 + (j % 3) * 76 + (j // 3) * 14, 132 + (j // 3) * 34, 9)
    fx_line(sc, 26, 262, "{гибель_своя}")
    letters(sc, "23", 64, 254, "title", 24, col=(255, 140, 110), col2=(170, 50, 40), jitter=1, drips=3)
    fx_line(sc, 26, 322, "{тело}")
    letters(sc, "14", 64, 314, "title", 24, col=(170, 240, 120), col2=(70, 150, 50), jitter=1)
    fx_line(sc, 120, 322, "→ {биомасса:+14}")
    for j, (key, nm, n) in enumerate((("ant", "муравьи", 12), ("wings", "осы", 6), ("stinger", "скорпионы", 5))):
        y = 366 + j * 24                           # who was lost, by flock
        icon(sc, key, 28, y)
        letters(sc, nm, 50, y + 1, "text", 16, col=INK)
        letters(sc, f"−{n}", 280, y + 1, "text", 16, col=(255, 140, 110), align="right")
    # what the battle gave: the leader's own gift
    UI.plate(sc, 310, 52, 652, 446, antennae=True)
    UI.engrave(sc, leader("Матка", "idle", 1.6), 560, 470, col="#2a2234", k=0.9)
    heading(sc, "ДАР МАТКИ", 324, 64, seed=7)
    fx_line(sc, 324, 92, "{конец} {личинка:×3} → {выводок}")
    for j, dx in enumerate((380, 440, 500)):
        put(sc, larva("idle", 1.5), dx, 196, 12)
    icon(sc, "stinger", 560, 168, 2)
    fx_line(sc, 324, 226, "{черта_боя} → {@stinger} жало")
    UI.cell(sc, 320, 268, 642, 340, "mut")
    letters(sc, "Сердце роя", 334, 278, "text", 16, col=GOLD, jitter=1)
    fx_line(sc, 334, 302, "{яйцо:5} → {личинка:5} → {выводок}")
    put(sc, clutch(1.0), 580, 330, 0)
    UI.cell(sc, 320, 352, 642, 436, "normal")
    fx_line(sc, 334, 360, "{убийство} → {потомок}", dim=True)
    for i, (name, kills, key) in enumerate(B.SELECTION):
        x, y = 334 + i * 76, 384
        icon(sc, key, x, y)
        letters(sc, str(kills), x + 20, y, "text", 16, col=MUTED)
        UI.meter(sc, x, y + 24, x + 64, 6, 8, round(8 * kills / 23), "#c04a3a" if i == 0 else "#8a6aa8")
    # pairs at the seams of the flocks, and the find
    UI.plate(sc, 662, 52, 948, 446, antennae=True)
    heading(sc, "ПАРЫ", 676, 64, seed=8)
    fx_line(sc, 676, 92, "{пара:3} → {потомок}")
    pairs = [(((), ("stinger",)), 170), ((("horn",), ("wings",)), 230), ((("acid",), ()), 290)]
    for (a_, b_), y in pairs:
        put(sc, bug(a_, "idle", 1.2, y), 712, y, 10)
        put(sc, bug(b_, "idle", 1.2, y + 1), 800, y, 10)
        UI.silk(sc, (724, y - 16), (790, y - 16), sag=8, col="#f0c040")
        letters(sc, "→", 846, y - 22, "text", 16, col=MUTED)
        put(sc, clutch(1.6), 896, y, 8)
    UI.cell(sc, 670, 316, 940, 436, "find")
    nw = letters(sc, "находка:", 684, 330, "text", 16, col=MUTED)
    letters(sc, "Взросление", 692 + nw, 330, "text", 16, col=GOLD, jitter=1)
    fx_rows(sc, 684, 366, 250, ["{рабочая} {убийство:№1}", "{кокон} → {солдат}"], lh=26)
    put(sc, bug(("ant", "stinger"), "idle", 1.1, 77, soldier=True), 900, 426, 10)
    act_button(sc, 690, 466, 948, 524, "НАША СУДЬБА")
    UI.creature(sc, bug((), "idle", 1.0, 170), 250, 54)
    UI.cobweb(sc, 2, 448, 30, quad=(1, 1))
    name = "swarm_aftermath.png"
    if variant == "tip":                         # the mouse over the stinger: the trait itself
        point_at(sc, "@stinger", 0, w=300)
        name = "swarm_tip_trait.png"
    img = sc.image(S)
    UI.WOBBLE[0] = 0.0
    img.save(out(name))
    print(name, img.size)


# ---------------------------------------------------------------- choosing the leader at the start of the run
ACID, ACID2 = (176, 244, 70), (236, 255, 140)


def dilate(m, d=1):
    out = m.copy()
    for _ in range(d):
        out = out | np.roll(out, 1, 0) | np.roll(out, -1, 0) | np.roll(out, 1, 1) | np.roll(out, -1, 1)
    return out


def neon(sc, m, col, width=5, k=0.55):
    """A glowing rim around a shape: a hard line of light, then a fading haze outside it."""
    col = np.array(col, float)
    prev = m
    for d in range(1, width + 1):
        ring = dilate(prev, 1) & ~prev
        a = k * (1 - (d - 1) / width) ** 1.6
        sc.rgb[ring] = sc.rgb[ring] * (1 - a) + col * a
        prev = prev | ring
    o, _, _ = UI.edges(m)
    sc.rgb[o] = np.minimum(255, col * 1.1 + 20)


def ellipse(sc, cx, cy, rx, ry, p=2.0):
    return (np.abs(sc.xx - cx) / rx) ** p + (np.abs(sc.yy - cy) / ry) ** p <= 1


def thick(sc, pts, w, col, hi=None):
    """A thick jointed line through points: a dark outline, a body, a lit top edge."""
    for (a_, b_) in zip(pts[:-1], pts[1:]):
        n = int(max(abs(b_[0] - a_[0]), abs(b_[1] - a_[1]))) + 1
        for t in np.linspace(0, 1, n):
            x, y = int(a_[0] + (b_[0] - a_[0]) * t), int(a_[1] + (b_[1] - a_[1]) * t)
            sc.rgb[y - w:y + w + 1, x - w:x + w + 1] = UI.OUTL
    for (a_, b_) in zip(pts[:-1], pts[1:]):
        n = int(max(abs(b_[0] - a_[0]), abs(b_[1] - a_[1]))) + 1
        for t in np.linspace(0, 1, n):
            x, y = int(a_[0] + (b_[0] - a_[0]) * t), int(a_[1] + (b_[1] - a_[1]) * t)
            sc.rgb[y - w + 1:y + w, x - w + 1:x + w] = col
            if hi is not None:
                sc.rgb[y - w + 1, x] = hi
    sc.occ[...] |= False


PICK_FX = {   # on the leader-pick card: the starting swarm by form, and the leader's own rule
    "Матка": ["{@ant:14} {@wings:3} {@stinger:3}", "{каждые:3} → {личинка:×2}"],
    "Разум улья": ["{@ant:12} {@firefly:3} {@scythes:2}", "{каждые:6} → {захват}"],
    "Пожиратель": ["{@ant:17} {@jumper:3}", "{тело:2} → {рост}"],
    "Чума": ["{@ant:18} {@stinger:3} {@acid:3}", "{пробой} → {заражение}"],
}


def bug_card(sc, cx, y0, name, sel, seed):
    """A leader's card shaped as a beetle: a head with compound eyes, sickle mandibles and elbowed antennae; the
    pronotum bearing the name and the by-name, spined at the shoulders; the elytra holding the leader, a seam down
    the middle, rows of pits, parting at the tips over a glowing wing; six jointed legs; acid dripping off the tips.
    The chosen one burns acid-bright; the others smoulder."""
    import swarm_leaders as SL
    ep, ecol = EPITHET[name]
    glow = ACID if sel else tuple(int(v * 0.5) for v in ACID)
    G = np.array(glow, float)
    rnd = np.random.RandomState(seed)
    X, Y = sc.xx, sc.yy
    dy = Y - y0
    if sel:
        sc.glow(cx, y0 + 200, 185, hexc("#9ae030"), 0.32)
    # six legs from under the elytra: femur up and out, tibia down with spikes, a hooked tarsus
    for side in (-1, 1):
        for j, ly in enumerate((y0 + 116, y0 + 168, y0 + 220)):
            p0 = (cx + side * 80, ly)
            p1 = (cx + side * 100, ly - 14 + j * 5)
            p2 = (cx + side * 110, ly + 24 + j * 5)
            p3 = (cx + side * 114, ly + 36 + j * 5)
            thick(sc, [p0, p1], 2, hexc("#3a2c46"), G * 0.8)
            thick(sc, [p1, p2, p3], 1, hexc("#4a3a58"), G * 0.8)
            sc.rgb[int(p1[1]) - 1:int(p1[1]) + 2, int(p1[0]) - 1:int(p1[0]) + 2] = G
            for t in (0.35, 0.7):
                x, y = int(p1[0] + (p2[0] - p1[0]) * t), int(p1[1] + (p2[1] - p1[1]) * t)
                sc.rgb[y - 4:y, x + side * 2] = UI.OUTL
                sc.rgb[y - 3:y, x + side * 2] = hexc("#8a7a9a")
    # elbowed antennae with glowing clubs
    for side in (-1, 1):
        base, elbow, tipp = (cx + side * 12, y0 + 6), (cx + side * 22, y0 - 10), (cx + side * 48, y0 - 6)
        thick(sc, [base, elbow, tipp], 1, hexc("#4a3a58"), G * 0.7)
        sc.rgb[int(tipp[1]) - 2:int(tipp[1]) + 3, int(tipp[0]) - 2:int(tipp[0]) + 3] = np.array(ACID2 if sel else glow, float)
        sc.glow(tipp[0], tipp[1], 9, G, 0.5)
    # the body outline, row by row
    hw = np.zeros(Y.shape, float)
    r_head = (dy >= 0) & (dy < 36)
    hw[r_head] = 34 * np.sqrt(np.clip(1 - ((dy[r_head] - 18) / 19) ** 2, 0, 1))
    r_pro = (dy >= 34) & (dy < 88)
    hw_pro = np.where(dy < 70, 78 + 10 * np.sin(np.pi / 2 * np.clip((dy - 34) / 36, 0, 1)), 88 - 4 * (dy - 70) / 18)
    hw[r_pro] = hw_pro[r_pro]
    r_ely = (dy >= 90) & (dy < 384)
    hw_ely = np.where(dy < 300, 86, 86 * np.sqrt(np.clip(1 - ((dy - 300) / 84) ** 2, 0, 1)) ** 0.9)
    hw[r_ely] = hw_ely[r_ely]
    body = (np.abs(X - cx) <= hw) & (hw > 0)
    pron = body & r_pro
    ely = body & r_ely
    parted = ely & (dy > 318) & (np.abs(X - cx) < (dy - 318) * 0.42)   # the elytra part at the tips
    ely = ely & ~parted
    for side in (-1, 1):                                       # shoulder spines on the pronotum
        for k_ in range(12):
            yy, xx = y0 + 62 - k_ * 0.5, cx + side * (87 + k_)
            body[int(yy) - max(0, 2 - k_ // 4):int(yy) + 1, int(xx)] = True
    neon(sc, body, glow, 6 if sel else 4, 0.6 if sel else 0.4)
    t = np.clip(dy / 384, 0, 1)[..., None]
    fill = hexc("#30223a") * (1 - t) + hexc("#0c0810") * t
    sc.rgb[body] = fill[body]
    # the wing glowing in the parting
    sc.rgb[parted] = sc.rgb[parted] * 0.3 + G * 0.55
    for k_ in range(3):
        vein = parted & (np.abs((X - cx) - (dy - 318) * (k_ - 1) * 0.2) < 0.6)
        sc.rgb[vein] = np.array(ACID2, float)
    # elytra: a faint comb, rows of pits, a seam with the scutellum at its top, a sheen down each side
    UI.comb(sc, ely, cx - 86, y0 + 90, G, 0.1, R=7)
    for col_ in (-64, -44, -24, 24, 44, 64):
        for yy in range(int(y0 + 100), int(y0 + 330), 7):
            if ely[yy, int(cx + col_)]:
                sc.rgb[yy, int(cx + col_)] = sc.rgb[yy, int(cx + col_)] * 0.45
    seam = ely & (np.abs(X - cx) < 1)
    sc.rgb[seam] = UI.OUTL
    scut = (dy >= 88) & (dy < 108) & (np.abs(X - cx) <= (108 - dy) * 0.55)
    sc.rgb[scut] = hexc("#46345a")
    for side in (-1, 1):
        d_ = np.abs(X - (cx + side * 60))
        sh = ely & (d_ < 9) & (dy > 96) & (dy < 320)
        a_ = (0.16 * (1 - d_ / 9))[..., None]
        sc.rgb[sh] = (sc.rgb * (1 - a_) + hexc("#6a9a7e") * a_)[sh]
    groove = body & (dy >= 86) & (dy < 90)                     # the joint between pronotum and elytra
    sc.rgb[groove] = UI.OUTL
    psheen = pron & (((X - cx) / 60) ** 2 + ((Y - (y0 + 44)) / 7) ** 2 <= 1)
    sc.rgb[psheen] = sc.rgb[psheen] * 0.7 + hexc("#5a7a66") * 0.3
    # compound eyes, sickle mandibles
    for side in (-1, 1):
        eye = ellipse(sc, cx + side * 27, y0 + 18, 8, 12) & ~ellipse(sc, cx + side * 17, y0 + 20, 5, 9)
        sc.rgb[eye] = np.array(ecol, float) * (0.85 if sel else 0.5)
        fac = eye & (((X + Y) % 3 == 0) | ((X - Y) % 3 == 0))
        sc.rgb[fac] = sc.rgb[fac] * 0.6
        hi = ellipse(sc, cx + side * 29, y0 + 11, 2, 3)
        sc.rgb[hi & eye] = hexc("#ffffff") * 0.85
        sc.glow(cx + side * 27, y0 + 18, 14, np.array(ecol, float), 0.3 if sel else 0.15)
        eo, _, _ = UI.edges(eye)
        sc.rgb[eo] = UI.OUTL
    for side in (-1, 1):
        pts = [(cx + side * (20 - 26 * tt), y0 + 28 + 12 * np.sin(tt * 2.2)) for tt in np.linspace(0, 1, 9)]
        thick(sc, pts[:6], 2, hexc("#bda97a"), hexc("#fff4d0"))
        thick(sc, pts[5:], 1, hexc("#e8dcb0"), hexc("#ffffff"))
    # the name and the by-name on the pronotum
    letters(sc, name.upper(), cx, y0 + 40, "title", 16, col=ACID2 if sel else INK, col2=(90, 150, 40) if sel else None,
            jitter=1, hairs=4, seed=seed, align="center")
    w = UI.text_width(ep, "title", 16)
    epithet(sc, ep, cx - w / 2, y0 + 62, ecol, seed=seed + 3, px=16, curls=False)
    # the leader on the elytra
    import swarm_leaders_flat as LF                              # the leader as the game draws it, blown up whole
    lead = LF.sprite(name, "idle", fit=(168, 176))
    if not sel:
        import swarm_effects as E
        lead = E.lit(lead, (20, 30, 16), 0.25)
    put(sc, lead, cx + 4, y0 + 262, 44)
    for j, ln in enumerate(PICK_FX[name]):                       # what it starts with, and its own rule
        w_, _ = fx_line(sc, 0, 0, ln, draw=False)
        fx_line(sc, int(cx - w_ / 2), y0 + 276 + j * 26, ln)
    # acid off the tips
    for side in (-1, 1):
        x = cx + side * 9
        for i in range(6):
            sc.rgb[int(y0 + 380 + i), int(x)] = np.array(ACID2 if sel else glow, float)
        drop = ellipse(sc, x, y0 + 389, 2.2, 3)
        sc.rgb[drop] = np.array(ACID2, float)
        sc.glow(x, y0 + 388, 9, hexc("#b8f040"), 0.5 if sel else 0.25)
    pud = ellipse(sc, cx, y0 + 398, 24 + rnd.randint(0, 6), 3)
    sc.rgb[pud] = sc.rgb[pud] * 0.4 + G * 0.6
    sc.glow(cx, y0 + 398, 26, hexc("#9ae030"), 0.3 if sel else 0.15)


def leaders_pick(W=WW, H=HH, ret=False):
    """The leader's choice; on a bigger canvas the four cards spread out and stand in the middle, the buttons keep
    to their ends."""
    if W == WW and H == HH:
        sc = frame_screen(41)
    else:
        UI.WOBBLE[0] = 1.3
        HOVER.clear()
        sc = UI.nest(W, H, 41)
    dw, dh = W - WW, H - HH
    X, Y = sc.xx, sc.yy
    fog = np.clip((Y - 300 - dh) / 240, 0, 1)[..., None] * 0.22    # acid haze rising from the floor
    sc.rgb[:] = sc.rgb * (1 - fog) + np.array((60, 110, 20), float) * fog
    rnd = np.random.RandomState(7)
    for _ in range(40):                                          # bubbles
        bx, by, br = rnd.randint(10, W - 10), rnd.randint(300 + dh, 470 + dh), rnd.choice((1, 1, 2, 3))
        ring = (np.abs(np.hypot(X - bx, Y - by) - br) < 0.7)
        sc.rgb[ring] = sc.rgb[ring] * 0.4 + np.array(ACID, float) * 0.6
    UI.wing(sc, 0, 0, W, 44)
    UI.drips(sc, 60, W - 60, 44, "#7ab020", n=8, seed=18)
    w = letters(sc, "ЛИДЕР", 16, 6, "title", 24, col=(236, 216, 170), col2=(150, 96, 60), jitter=1, drips=6, hairs=9, seed=35)
    epithet(sc, "КТО СОЖРЕТ ИХ ВСЕХ", 16 + w + 44, 10, ACID, seed=36, px=24)
    help_button(sc, dx=dw)
    names = ["Матка", "Разум улья", "Пожиратель", "Чума"]
    for i, name in enumerate(names):
        bug_card(sc, int(W / 2 + (i - 1.5) * (232 + dw // 4)), 60 + dh // 2, name, i == 0, seed=40 + i)
    UI.button(sc, 12, H - 70, 300, H - 20, "chitin")
    letters(sc, "Назад", 156, H - 54, "title", 16, col=INK, align="center")
    key_on(sc, 300, H - 70, "Esc")
    UI.button(sc, W // 2 - 154, H - 70, W // 2 + 154, H - 20, "chitin")
    letters(sc, "ПОЛНОЕ ОПИСАНИЕ", W // 2, H - 54, "title", 16, col=ACID2, align="center")
    UI.button(sc, W - 300, H - 74, W - 12, H - 16, "acid")
    letters(sc, "В ПОХОД", W - 156, H - 54, "title", 16, col=ACID2, col2=(110, 170, 40), align="center", jitter=1, hairs=4)
    UI.cobweb(sc, W - 2, 46, 34, quad=(-1, 1))
    if ret:
        UI.WOBBLE[0] = 0.0
        return sc
    img = sc.image(S)
    UI.WOBBLE[0] = 0.0
    img.save(out("swarm_leader_pick.png"))
    print("swarm_leader_pick.png", img.size)


# ---------------------------------------------------------------- the leader grows: choose its development
DEV_NOW = {   # what the leader has now, on the left of its development
    "Матка": ["{личинка:×2} {каждые:3}", "{размер:6}", "{гибель_своя} {радиус:2} → {яйцо}", "минус: {скорость:1}"],
    "Разум улья": ["{пси} {дальность:3}", "{захват} {каждые:6}", "{помутнение} {радиус:2}", "минус: {мягкое}"],
    "Пожиратель": ["{рост} {тело:2}", "{начало} {размер:5}", "{гибель_своя} {радиус:1} → {лечение}", "минус: {голод:3}"],
    "Чума": ["{пробой} → {заражение}", "{заражение} {личинка:×2}", "{начало} → {рабочая} {тыл}", "минус: {огонь}"],
}
DEV_K = {"Матка": 1.0, "Разум улья": 1.9, "Пожиратель": 1.5, "Чума": 1.7}   # the leader's size in a pod; ×1.2 on the left
DEV_SW = {"Матка": 40, "Разум улья": 30, "Пожиратель": 40, "Чума": 32}


def pod_matka(sc, cx, cy, hot, frame):
    """A queen cell hanging from the ceiling comb: a long wax cup, pitted, lit from the left, its mouth open
    below; royal jelly glowing inside."""
    X, Y = sc.xx - cx, sc.yy - cy
    sc.rgb[52:cy - 100, cx - 6:cx + 7] = hexc("#6a4210")                 # its wax stalk
    sc.rgb[52:cy - 100, cx - 6] = hexc("#a0701e")
    outer = (X / 96.0) ** 2 + (Y / 118.0) ** 2 <= 1
    inner = outer & ((X / 86.0) ** 2 + ((Y - 40) / 66.0) ** 2 <= 1)
    if hot:
        sc.glow(cx, cy, 130, hexc("#f0b040"), 0.25 + 0.06 * np.sin(frame * 2 * np.pi / 12))
    sc.rgb[outer] = UI.OUTL
    wax = (X / 93.0) ** 2 + (Y / 115.0) ** 2 <= 1
    lit = np.clip(0.55 - X / 160.0 - Y / 300.0, 0, 1)
    ramp = [hexc(c) for c in ("#4a2c06", "#74480e", "#9a6a1e", "#c09038")]
    lv = np.clip((lit * 4 + (BAYER[sc.yy % 4, sc.xx % 4] - 0.5) * 0.6).astype(int), 0, 3)
    for i, c in enumerate(ramp):
        sc.rgb[wax & (lv == i)] = c
    rnd = np.random.RandomState(cx)
    for j in range(-6, 7):                                                # the pits of a queen cell, worked by hand
        for i in range(-5, 6):
            px_ = int(cx + i * 16 + (8 if j % 2 else 0) + rnd.randint(-4, 5))
            py_ = int(cy + j * 15 + rnd.randint(-3, 4))
            w_, h_ = rnd.randint(3, 7), rnd.randint(2, 4)
            if 0 <= px_ < sc.w and 0 <= py_ < sc.h and wax[py_, px_] and not inner[py_, px_] and rnd.rand() < 0.8:
                pit = wax & ~inner & (((sc.xx - px_) / (w_ / 2.0)) ** 2 + ((sc.yy - py_) / (h_ / 2.0)) ** 2 <= 1)
                sc.rgb[pit] = sc.rgb[pit] * 0.55
                sc.rgb[pit & (sc.yy == py_ + h_ // 2)] = np.minimum(255, sc.rgb[pit & (sc.yy == py_ + h_ // 2)] * 2.2)
    t = np.clip((Y + 20) / 120.0, 0, 1)[..., None]
    jelly = hexc("#2a1404") * (1 - t) + hexc("#a06414" if hot else "#6a3e0c") * t
    sc.rgb[inner] = jelly[inner]
    sc.rgb[inner & ~(((X / 84.0) ** 2 + ((Y - 40) / 64.0) ** 2) <= 1)] = UI.OUTL
    lip = outer & ~inner & ((X / 92.0) ** 2 + ((Y - 40) / 72.0) ** 2 <= 1)          # the gnawed lip of its mouth
    sc.rgb[lip & (Y < 40)] = hexc("#f0c868")
    if hot:
        for k in range(4):                                                # royal jelly drops rising
            yy = int(cy + 96 - ((frame / 24.0 + k / 4.0) % 1.0) * 110)
            xx = int(cx - 40 + k * 26)
            if inner[yy, xx]:
                sc.rgb[yy - 1:yy + 2, xx - 1:xx + 2] = hexc("#f8d070")
    return inner


def pod_razum(sc, cx, cy, hot, frame):
    """A thought bubble: a thin glowing membrane, a highlight arc on it, rings of psi inside."""
    import swarm_abilities as SA
    X, Y = sc.xx - cx, sc.yy - cy
    d = np.hypot(X, Y)
    r = 94
    if hot:
        sc.glow(cx, cy, 130, hexc("#b070ff"), 0.3)
    inner = d <= r - 3
    t = np.clip(d / r, 0, 1)[..., None]
    sc.rgb[inner] = (hexc("#3a1866" if hot else "#24103e") * (1 - t) + hexc("#0e0618") * t)[inner]
    ph = (frame % 24) / 24.0
    for rr in (0.35, 0.6, 0.85):
        q = (rr + ph * 0.25) % 1.0
        SA.ring(sc, cx, cy + 20, q * r * 0.95, q * r * 0.5, SA.PHERO, 0.25 + 0.35 * (1 - q))
    sc.rgb[(d > r - 3) & (d <= r)] = hexc("#8a5ad0")
    sc.rgb[(d > r - 2) & (d <= r - 1)] = hexc("#d0b0ff" if hot else "#a080e0")
    arc = (d > r - 9) & (d <= r - 6) & (X < -20) & (Y < -20) & (np.abs(X - Y * 0.0) > 0)
    sc.rgb[arc & (X / (np.abs(Y) + 1) > -2.2) & (X / (np.abs(Y) + 1) < -0.45)] = hexc("#e8d8ff")
    return inner


def pod_pozh(sc, cx, cy, hot, frame):
    """A maw: a ring of lips and raw flesh, teeth all round pointing in, the gullet dark inside."""
    X, Y = sc.xx - cx, sc.yy - cy
    d = np.hypot(X, Y / 1.08)
    a = np.arctan2(Y, X)
    if hot:
        sc.glow(cx, cy, 130, hexc("#ff4a30"), 0.25)
    lips = d <= 100 + 3 * np.sin(a * 7)
    sc.rgb[lips] = UI.OUTL
    flesh = d <= 97 + 3 * np.sin(a * 7)
    lit = np.clip(0.5 - X / 200.0 - Y / 200.0, 0, 1)
    ramp = [hexc(c) for c in ("#3a0808", "#6a1410", "#9a2a1e", "#c24a34")]
    lv = np.clip((lit * 4 + (BAYER[sc.yy % 4, sc.xx % 4] - 0.5) * 0.6).astype(int), 0, 3)
    for i, c in enumerate(ramp):
        sc.rgb[flesh & (lv == i)] = c
    for k in range(5):                                                    # folds of the lips
        rr = 86 + k * 2
        fold = (np.abs(d - rr) < 0.6) & (np.sin(a * 11 + k) > 0.3)
        sc.rgb[fold & flesh] = hexc("#4a0c0a")
    inner = d <= 78
    t = np.clip(d / 78.0, 0, 1)[..., None]
    sc.rgb[inner] = (hexc("#120202") * (1 - t) + hexc("#5a0e0c" if hot else "#3a0808") * t)[inner]
    for j in range(18):                                                   # the teeth
        a0 = j * 2 * np.pi / 18 + 0.1
        bx, by = cx + np.cos(a0) * 80, cy + np.sin(a0) * 80 * 1.08
        tx, ty = cx + np.cos(a0) * (62 + (j % 3) * 3), cy + np.sin(a0) * (62 + (j % 3) * 3) * 1.08
        for k in range(14):
            q = k / 13
            px_, py_ = bx + (tx - bx) * q, by + (ty - by) * q
            w = 4.5 * (1 - q)
            nx, ny = -np.sin(a0), np.cos(a0)
            for e in np.linspace(-w, w, max(2, int(w * 2) + 1)):
                xx, yy = int(px_ + nx * e), int(py_ + ny * e)
                sc.rgb[yy, xx] = hexc("#ece2c8") if e < 0 else hexc("#b8a888")
    if hot:
        for j in (5, 7, 9):                                               # blood running off the lower teeth
            a0 = j * 2 * np.pi / 18 + 0.1
            x, y = int(cx + np.cos(a0) * 64), int(cy + np.sin(a0) * 66)
            L = 4 + (frame * 2 + j * 5) % 12
            sc.rgb[y:y + L, x:x + 2] = hexc("#b01a14")
            sc.rgb[y + L:y + L + 2, x - 1:x + 3] = hexc("#d02a1e")
    return inner


def pod_kuk(sc, cx, cy, hot, frame):
    """A puffball grown out of a dead host: a warty pale sac on a stalk, torn open in front, sick light and
    spores inside; puffs of spores off the hot one."""
    X, Y = sc.xx - cx, sc.yy - cy
    if hot:
        sc.glow(cx, cy, 130, hexc("#9ae030"), 0.25)
    a_ = np.arctan2(Y, X)
    bump = 1 + 0.03 * np.sin(a_ * 5 + 1.0)
    outer = ((X / 94.0) ** 2 + (Y / 112.0) ** 2 <= bump ** 2) & (Y <= 118)
    sc.rgb[outer] = UI.OUTL
    sac = ((X / 91.0) ** 2 + (Y / 109.0) ** 2 <= bump ** 2) & (Y <= 115)
    lit = np.clip(0.6 - X / 170.0 - Y / 200.0, 0, 1)
    ramp = [hexc(c) for c in ("#3e3628", "#62583e", "#8e8462", "#bcb28c")]
    lv = np.clip((lit * 4 + (BAYER[sc.yy % 4, sc.xx % 4] - 0.5) * 0.6).astype(int), 0, 3)
    for i, c in enumerate(ramp):
        sc.rgb[sac & (lv == i)] = c
    sc.rgb[sac & (Y > 100)] = hexc("#2e2a1e")                             # sitting in the floor
    rnd = np.random.RandomState(cx)
    for _ in range(40):                                                   # warts and sick spots
        wx, wy = cx + rnd.randint(-86, 86), cy + rnd.randint(-104, 100)
        if sac[wy, wx]:
            if rnd.rand() < 0.4:
                sc.rgb[wy - 1:wy + 2, wx - 2:wx + 2] = hexc("#6a8a2a")
            else:
                sc.rgb[wy - 1:wy + 2, wx - 1:wx + 2] = hexc("#2e2a1e")
                sc.rgb[wy - 1, wx - 1] = hexc("#d8d0aa")
    tri = np.abs(((a_ * 11 / (2 * np.pi)) % 1.0) - 0.5) * 2                # the torn flaps round the opening
    rr = 1 + 0.14 * tri
    tear = (X / 72.0) ** 2 + ((Y - 14) / 80.0) ** 2 <= rr ** 2
    sc.rgb[tear & sac] = UI.OUTL
    inner = (X / 69.0) ** 2 + ((Y - 14) / 77.0) ** 2 <= rr ** 2
    flap = tear & sac & ~((X / 76.0) ** 2 + ((Y - 14) / 84.0) ** 2 <= (rr - 0.04) ** 2)
    sc.rgb[flap] = hexc("#d8d0aa")
    t = np.clip((Y + 70) / 160.0, 0, 1)[..., None]
    sc.rgb[inner] = (hexc("#0e1608") * (1 - t) + hexc("#4a7a1a" if hot else "#2a4010") * t)[inner]
    for k in range(-3, 4):                                                # its roots in the floor
        x, y = cx + k * 24, cy + 116
        for _ in range(26):
            x += rnd.choice((-1, 0, 1)) + (1 if k > 0 else -1 if k < 0 else 0) * (rnd.rand() < 0.5)
            y += 1 if rnd.rand() < 0.3 else 0
            sc.rgb[min(y, 299), x] = hexc("#d8d0b0") * 0.7 + sc.rgb[min(y, 299), x] * 0.3
    for _ in range(30):
        px_, py_ = cx + rnd.randint(-60, 60), cy + rnd.randint(-70, 80)
        if inner[py_, px_]:
            sc.rgb[py_, px_] = hexc("#c8f070")
    if hot:                                                               # a puff of spores out of the tear, rising
        sc.glow(cx, cy - 10, 60, hexc("#c8f070"), 0.18)
        for k in range(22):
            q = ((frame / 24.0 + k / 22.0) % 1.0)
            px_ = int(cx + np.sin(k * 2.3) * (8 + 64 * q))
            py_ = int(cy + 6 - q * 140)
            if py_ > 50:
                sz = 3 if q < 0.45 else 2
                c = hexc("#e8ffa0") * (1 - 0.5 * q) + sc.rgb[py_, px_] * 0.5 * q
                sc.rgb[py_ - 1:py_ + sz + 1, px_:px_ + sz] = UI.OUTL
                sc.rgb[py_:py_ + sz, px_ - 1:px_ + sz + 1] = UI.OUTL
                sc.rgb[py_:py_ + sz, px_:px_ + sz] = c
    return inner


POD = {"Матка": pod_matka, "Разум улья": pod_razum, "Пожиратель": pod_pozh, "Чума": pod_kuk}


def dev_links(sc, name, pods, src):
    """What joins the leader to its growths: the Queen's comb ceiling, the Mind's threads, the Devourer's gullet,
    the Plague's mycelium."""
    import swarm_abilities as SA
    if name == "Матка":
        m = (sc.xx >= 304) & (sc.xx < 956) & (sc.yy >= 46) & (sc.yy < 62)
        sc.rgb[m] = hexc("#5a3608")
        UI.comb(sc, m, 304, 44, hexc("#a0701e"), 0.9, R=7)
        sc.rgb[61:63, 304:956] = UI.OUTL
    elif name == "Разум улья":
        for (cx, cy, _) in pods:
            SA.thread(sc, src, (cx - 90, cy + 10), sag=-24, k=0.8)
    elif name == "Пожиратель":
        pts = [(304, 292)] + [(cx, 292 - (8 if j % 2 else 0)) for j, (cx, cy, _) in enumerate(pods)] + [(948, 292)]
        thick(sc, pts, 7, hexc("#7a1a14"), hexc("#b03a2a"))
        for x in range(312, 948, 18):
            sc.rgb[288:297, x] = hexc("#4a0c0a")
    else:
        rnd = np.random.RandomState(5)
        for (cx, cy, _) in pods:
            for k in range(3):
                x, y = 300, 294 - k * 3
                while x < cx - 8:
                    x += 1
                    y += rnd.choice((-1, 0, 0, 1))
                    y = min(298, max(286, y))
                    sc.rgb[y, x] = hexc("#d8d0b0") * 0.7 + sc.rgb[y, x] * 0.3


def development(name="Разум улья", hot=1, frame=0, ret=False):
    """The leader grows, after a boss — in its own chamber, the growths it may take grown around it: the Queen's
    in queen cells hanging from the comb, the Mind's in thought bubbles on its threads, the Devourer's in maws
    along its gullet, the Plague's in puffballs out of the floor. Each its look, what it changes and which
    mutations come more often; one is under the mouse, lit; «Прорасти» takes it."""
    import swarm_leaders as SL
    sc = frame_screen(47)
    UI.wing(sc, 0, 0, WW, 44)
    title(sc, "РАЗВИТИЕ", seed=37)
    beam_marks(sc, name, x=600)
    help_button(sc)
    letters(sc, name, 300, 6, "text", 16, col=hexc(LEADER_COL[name]), jitter=1, seed=4)
    letters(sc, "после босса · 1 из 2", 300, 24, "text", 16, col=MUTED)
    # the chamber: the leader's material, dimmed, over the whole scene
    FILL[name](sc, 304, 46, 956, 456)
    sc.rgb[46:456, 304:956] *= 0.42
    # the leader now, in its well
    UI.plate(sc, 12, 52, 300, 446, antennae=True)
    FILL[name](sc, 22, 62, 290, 296)
    sc.rgb[62:296, 22:290] *= 0.85
    put(sc, SL.build(name, "idle", DEV_K[name] * 1.2), 156, 276, DEV_SW[name])
    heading(sc, "СЕЙЧАС", 26, 66, seed=9)
    fx_rows(sc, 26, 306, 260, DEV_NOW[name], lh=30)
    pods = [(312 + j * 214 + 103, 168, key) for j, (key, _n, _l) in enumerate(SL.DEV[name])]
    dev_links(sc, name, pods, (240, 170))
    for j, (key, nm, _look) in enumerate(SL.DEV[name]):
        cx, cy, _ = pods[j]
        POD[name](sc, cx, cy, j == hot, frame)
        put(sc, SL.build(name, "idle", DEV_K[name], dev=key), cx + 2, cy + 64, DEV_SW[name])
        x0 = cx - 103
        UI.cell(sc, x0, 300, x0 + 206, 446, "hi" if j == hot else "normal")
        rows = wrap(nm, 182)                                          # a long name (and translations) takes two lines
        dy = 8 * (len(rows) > 1)
        for r_, row in enumerate(rows[:2]):
            letters(sc, row, x0 + 12, 304 - dy // 2 + r_ * 18, "text", 16, col=GOLD if j == hot else INK, jitter=1, seed=j)
        fx_line(sc, x0 + 12, 338 + dy, DEV_FX[name][key])
        fx_line(sc, x0 + 12, 376 + dy // 2, "{мутация} чаще:", dim=True)    # its branch of the pool comes more often
        for k_, mk in enumerate(DEV_BRANCH[name][key]):
            icon(sc, "m_" + mk, x0 + 12 + k_ * 40, 402, 2)
    _rim(sc, LEADER_COL[name], y0=46)
    UI.button(sc, 12, 470, 300, 520, "chitin")
    letters(sc, "Позже", 156, 486, "title", 16, col=INK, align="center")
    key_on(sc, 300, 470, "Esc")
    letters(sc, "выбор навсегда", 480, 486, "text", 16, col=MUTED, align="center")
    act_button(sc, 690, 466, 948, 524, "ПРОРАСТИ")
    hx = pods[hot][0]
    cursor(sc, hx + 30, 220)
    if ret:
        return sc
    img = sc.image(S)
    UI.WOBBLE[0] = 0.0
    fn = "swarm_development_screen.png" if name == "Разум улья" else f"swarm_development_{LEADER_EN[name]}.png"
    img.save(out(fn))
    print(fn, img.size)


# ---------------------------------------------------------------- the creature's card: who it is, what it can, where it came from
SILVER = (200, 206, 220)


FXZ = 2
WORD_COL = (214, 200, 168)                   # the short word after a rare term's glyph                                       # glyphs in effect lines: twice their pixel size, as big as the letters


def _cond_span(line, x, z):
    """Where a line's condition lies — from its first term to its first arrow — or None if it has none."""
    import fxg
    cx = x
    if line.startswith("минус:"):
        cx += UI.text_width("минус: ")
        line = line[len("минус:"):].strip()
    x0 = cx
    for part in fxg.parts(line):
        if part[0] == "t":
            if "→" in part[1]:
                ax = cx + UI.text_width(part[1][:part[1].index("→")])
                return (x0, ax) if ax - x0 > 12 else None
            cx += UI.text_width(part[1])
        elif part[1].startswith("@"):
            cx += IC.icon(part[1][1:], 1, "swarm").w + 4 + (UI.text_width(part[2]) + 2 if part[2] else 0)
        else:
            cx += fxg.rgba(part[1]).shape[1] * z + 4 + (UI.text_width(part[2]) + 2 if part[2] else 0)
            if part[1] in fxg.WORD:
                cx += UI.text_width(fxg.WORD[part[1]]) + 4
    return None


def cond_plate(sc, x0, y0, x1, y1):
    """The condition's own dark plate: a line reads «when → what» at a glance."""
    x0, y0, x1, y1 = int(x0), int(y0), int(x1), int(y1)
    x0, x1 = max(0, x0), min(sc.w, x1)
    if x1 <= x0:
        return
    reg = sc.rgb[y0:y1, x0:x1]
    reg[:] = reg * 0.3 + hexc("#0c0812") * 0.7
    rim = hexc("#4a3e5c")
    sc.rgb[y0, x0 + 2:x1 - 2] = rim
    sc.rgb[y1 - 1, x0 + 2:x1 - 2] = hexc("#2a2234")
    sc.rgb[y0 + 2:y1 - 2, x0] = rim
    sc.rgb[y0 + 2:y1 - 2, x1 - 1] = hexc("#2a2234")
    for cx_, cy_ in ((x0 + 1, y0 + 1), (x1 - 2, y0 + 1), (x0 + 1, y1 - 2), (x1 - 2, y1 - 2)):
        sc.rgb[cy_, cx_] = rim


def fx_line(sc, x, y, line, dim=False, draw=True, z=None):
    """One line of terms (fxg.py): each term its glyph, its number after it in gold, arrows and words between;
    the condition — everything before the first arrow — on its own dark plate. A line starting «минус:» is
    a drawback, in red. Returns the width and where each glyph went."""
    import fxg
    z = FXZ if z is None else z
    if draw:
        span = _cond_span(line, x, z)
        if span:
            cond_plate(sc, span[0] - 4, y - 3, span[1] - 3, y + 21)
    neg = line.startswith("минус:")
    tcol = (236, 150, 130) if neg else (MUTED if dim else INK)
    cx, spots = x, []
    if neg:
        if draw:
            letters(sc, "минус:", cx, y, "text", 16, col=RED)
        cx += UI.text_width("минус: ")
        line = line[len("минус:"):].strip()
    for part in fxg.parts(line):
        if part[0] == "t":
            if draw and part[1].strip():
                letters(sc, part[1], cx, y, "text", 16, col=tcol)
            cx += UI.text_width(part[1])
        elif part[1].startswith("@"):                          # a trait's or ability's own icon, «{@stinger}»
            spr = IC.icon(part[1][1:], 1, "swarm")
            if draw:
                icon(sc, part[1][1:], cx + 1, int(y + 9 - spr.h / 2))
                HOVER.append((part[1], int(cx + 1), int(y + 9 - spr.h / 2), spr.w, spr.h))
            cx += spr.w + 4
            val = part[2]
            if val:
                if draw:
                    letters(sc, val, cx - 1, y, "text", 16, col=(255, 214, 110))
                cx += UI.text_width(val) + 2
        else:
            _, key, val = part
            a_ = fxg.rgba(key)
            gh, gw = a_.shape[0] * z, a_.shape[1] * z
            gy = int(y + 9 - gh / 2)
            if draw:
                fxg.draw(sc, key, cx + 1, gy, z)
                HOVER.append((key, int(cx + 1), gy, gw, gh))
            spots.append((key, cx + 1, gy, gw, gh))
            cx += gw + 4
            if key in fxg.WORD:                          # a rare term: its short word after the glyph
                if draw:
                    letters(sc, fxg.WORD[key], cx - 1, y, "text", 16, col=WORD_COL if not neg else RED)
                cx += UI.text_width(fxg.WORD[key]) + 4
            if val:
                if draw:
                    letters(sc, val, cx - 1, y, "text", 16, col=(255, 214, 110) if not neg else RED)
                cx += UI.text_width(val) + 2
    return cx - x, spots


def fx_rows(sc, x, y, w, rows, lh=26, dim=False, draw=True):
    """A column of effect lines. Returns the y under the last. With Alt held each line is read out under itself."""
    for line in rows:
        fx_line(sc, x, y, line, dim=dim, draw=draw)
        y += lh
        if ALT[0]:
            y = alt_words(sc, x, y - 4, w, line, draw) + 6
    return y


def alt_words(sc, x, y, w, line, draw=True):
    """The Alt view: a line of terms in small words, wrapped to the width. Returns the y under it."""
    import fxg
    text = fxg.words(line, names=lambda k: TRAIT_TIP.get(k, (k,))[0].lower())
    parts_, cur = [], ""
    for wd in text.split(" "):
        if UI.text_width((cur + " " + wd).strip(), "text", 16) > w and cur:
            parts_.append(cur)
            cur = wd
        else:
            cur = (cur + " " + wd).strip()
    for j, ln in enumerate(parts_ + [cur]):
        if draw:
            letters(sc, ln, x, y + j * 17, "text", 16, col=(200, 178, 118))
    return y + 17 * (len(parts_) + 1)


def gloss_tip(sc, key, x, y, w=250, draw=True):
    """What a glyph means, under the mouse: the glyph large, its name, one line of meaning. A trait's icon
    («@stinger») shows the trait: its name, what it is and what it does, in terms."""
    import fxg
    if key.startswith("@"):
        nm, kind, rows = TRAIT_TIP[key[1:]]
        h = fx_rows(sc, 0, 0, w - 24, rows, draw=False) + 52
        if draw:
            KIT["cell"](sc, x, y, x + w, y + h, "normal")
            icon(sc, key[1:], x + 10, y + 8, 2)
            letters(sc, nm, x + 48, y + 8, "text", 16, col=GOLD)
            letters(sc, kind, x + 48, y + 26, "text", 16, col=MUTED)
            fx_rows(sc, x + 12, y + 50, w - 24, rows)
        return h
    nm, what, _ = fxg.TERMS[key]
    lines = wrap(what, w - 24)
    h = 46 + len(lines) * 16
    if draw:
        KIT["cell"](sc, x, y, x + w, y + h, "normal")
        fxg.draw(sc, key, x + 12, y + 10, 2)
        letters(sc, nm, x + 44, y + 12, "text", 16, col=GOLD)
        for j, ln in enumerate(lines):
            UI.rich(sc, ln, x + 12, y + 36 + j * 16, "text", 16, col=INK)
    return h


def point_at(sc, key, nth=0, w=260):
    """The mouse over a glyph already on the screen: the cursor on it, its tooltip under it (over it, near the bottom)."""
    spots = [sp for sp in HOVER if sp[0] == key]
    k_, gx, gy, gw, gh = spots[nth]
    h = gloss_tip(sc, key, 0, 0, w, draw=False)
    tx = int(min(max(8, gx + gw // 2 - 24), WW - 8 - w))
    ty = gy + gh + 10 if gy + gh + 10 + h < HH - 8 else gy - h - 10
    gloss_tip(sc, key, tx, ty, w)
    cursor(sc, gx + gw // 2, gy + gh // 2)


TRAIT_TIP = {   # a trait's icon in a line points at the trait itself: name, what it is, what it does
    "stinger": ("Жало", "деталь формы", ["{пробой} → {яд:1–4} {броня:−1}", "{машина} → {яд:✕}"]),
    "horn": ("Рог", "деталь", ["{начало} → {урон:+2} {дроб}"]),
    "wings": ("Крылья", "деталь формы", ["{всегда} → {полёт}"]),
}


ABIL_FX = {   # the abilities on the cards, in terms (fxg.py)
    "Кладка": ["{каждые:3} → {призыв} {личинка:×2}", "{конец} {личинка} → {выводок} {черта_боя}"],
    "Сердце роя": ["{гибель_своя} {радиус:2} → {яйцо}", "{яйцо} {через:2} → {личинка}"],
    "Плодовитость": ["{выводок} → {потомок:+1}", "{улей} → {кормление:×½}"],
    "Тесные стаи": ["{клетка} → {рабочая:×6}", "минус: {площадь} → {клетка}"],
    "Медлительная": ["{всегда} → {скорость:1}", "{гибель} → {рой} {страх:1–9}"],
    "Помутнение": ["{каждые:3} → {помутнение:1} {радиус:2}", "{машина} → {сбой}"],
    "Предсмертный крик": ["{гибель_своя} → {убийца} {пси:1} {мимо}", "{машина} → {пси:1} / {гибель_своя:2}"],
    "Захват разума": ["{каждые:6} → {захват} {цель} {полрана}", "{размер:1–3} → {на:5}", "{размер:4–5} → {на:2}",
                      "{размер:6–7} → {оглушение:1}"],
    "Мыслящая порода": ["{выводок} → {мутация} {пси}"],
    "Одна мысль на стаю": ["{всегда} → {одна_цель}"],
    "Хрупкий мозг": ["{всегда} → {мягкое}", "{гибель} → {рой} {страх:1–9}"],
    "Рост": ["{тело:2} → {рост}", "{рост:×2} → {размер:7}"],
    "Каннибал": ["{гибель_своя} {радиус:1} → {тело} {лечение}"],
    "Всё в пасть": ["{конец} → {биомасса:+1} / {тело}", "минус: {рой:−}"],
    "Свора": ["{рой} → {лидер}", "{тело} → {лидер}", "минус: {тело} → {лечение:✕}"],
    "Ненасытный": ["{голод:3} → {тело} {свой}", "{голод:3} {свой:0} → {здоровье:−10%} {каждые:1}"],
    "Заражение": ["{пробой} → {заражение}", "{заражение} {гибель} → {личинка:×2}",
                  "{машина} {заражение} → {личинка} {каждые:3}"],
    "Длинный яйцеклад": ["{всегда} → {дальность:2} {инициатива:+3}"],
    "Подкидыш": ["{начало} → {рабочая} {тыл}"],
    "Дети хозяина": ["{заражение} {личинка} → {химера}", "{конец} {личинка} → {выводок}"],
    "Чужие черты": ["{выводок} → {химера:×2}"],
    "Пёстрые стаи": ["{всегда} → {пёстрая}", "{выводок} → {пара} {пёстрая}"],
    "Хрупкая кладка": ["{огонь} → {заражение:✕}"],
    "Жало": ["{пробой} → {яд:1–4} {броня:−1}", "{машина} → {яд:✕}"],
    "Крылья": ["{всегда} → {полёт}"],
    "Клешни-тиски": ["{атака} → {дроб} {прикован}"],
    "Хитин": ["{всегда} → {руб} ×½ · {дроб} ×2"],
    "Стая": ["{всегда} → {дух:+1} / {свой} {радиус:1} · ≤ +4"],
    "Пожирание": ["{убийство} → {тело} {лечение:25%}", "{конец} → {биомасса}"],
    "Медленнее других": ["{всегда} → {скорость:2}"],
}


DEV_FX = {   # a leader's growth, as what it changes (fxg.py); «⇒» is «was ⇒ becomes», not a condition
    "Матка": {"often": "{личинка:×2} {каждые:3} ⇒ {каждые:2}", "larva": "{каждые:3} {личинка:×2} ⇒ {личинка:×3}",
              "size": "{размер:6} ⇒ {размер:7}"},
    "Разум улья": {"two": "{захват} {каждые:6} ⇒ {каждые:4}", "every": "{пси} {дальность:3} ⇒ {дальность:4}",
                   "strike": "{помутнение} {радиус:2} ⇒ {радиус:3}"},
    "Пожиратель": {"bigger": "{начало} {размер:5} ⇒ {размер:6}", "every_kill": "{рост} {тело:2} ⇒ {тело:1}",
                   "heal": "{лечение} ⇒ {лечение:×2}"},
    "Чума": {"three": "{заражение} {личинка:×2} ⇒ {личинка:×3}", "venom": "{яд} → {заражение}",
             "two": "{тыл} {рабочая:×1} ⇒ {рабочая:×2}"},
}


DEV_BRANCH = {   # the branch of the leader's pool each growth strengthens: its mutations come more often
    "Матка": {"often": ["nest", "vivi"], "larva": ["nurse", "bud"], "size": ["dominant", "heir"]},
    "Разум улья": {"two": ["psi_leash", "psi_last"], "every": ["psi_gland"], "strike": ["psi_reson", "psi_dread"]},
    "Пожиратель": {"bigger": ["devblood", "fattened"], "every_kill": ["sated", "hungry"], "heal": ["table", "frenzy"]},
    "Чума": {"three": ["bloodeggs", "mutagen"], "venom": ["parasitoid", "spores"], "two": ["call", "bodyguard"]},
}


def dev_choice(name):
    """The leader's growth not yet chosen: each option by name, and what it changes."""
    import swarm_leaders as SL
    return ("dev", "развитие — на выбор", [(nm, DEV_FX[name][k]) for k, nm, _ in SL.DEV[name]])


def dots(sc, x0, x1, y):
    """A dotted leader line between a label and its value, as in an old ledger."""
    for x in range(int(x0), int(x1), 4):
        sc.rgb[y, x] = sc.rgb[y, x] * 0.4 + np.array(PALE, float) * 0.6


def hexmask(sc, cx, cy, r):
    X, Y = np.abs(sc.xx - cx), np.abs(sc.yy - cy)
    return (X <= r * 0.866) & (Y <= r - X * 0.577)


def comb_cell(sc, cx, cy, r, state, key=None):
    """One cell of a leader's comb. lived — such a one is in the swarm now; open — it has woken this run;
    sealed — it has not woken yet (a wax cap, nothing to see); hover — the one under the mouse."""
    m, inner = hexmask(sc, cx, cy, r), hexmask(sc, cx, cy, r - 3)
    rim = {"lived": "#7ac040", "open": "#c88a2a", "hover": "#ffd070", "sealed": "#4a3e5c",
           "key": "#f0c050", "keysealed": "#8a6a2a", "sealedhover": "#b8f040"}[state]
    if state == "sealedhover":                                 # under the mouse it lights up, but stays shut
        sc.glow(cx, cy, r * 1.7, hexc("#9ae030"), 0.35)
    sc.rgb[m] = hexc(rim)
    if state in ("sealed", "keysealed", "sealedhover"):    # a wax cap: domed, a little lighter on top
        t = np.clip((sc.yy - (cy - r)) / (2 * r), 0, 1)[..., None]
        cap = hexc("#4a3c34") * (1 - t) + hexc("#241a1c") * t
        sc.rgb[inner] = cap[inner]
        dome = hexmask(sc, cx - r * 0.18, cy - r * 0.28, r * 0.32)
        sc.rgb[dome & inner] = sc.rgb[dome & inner] * 0.6 + hexc("#8a7458") * 0.4
    else:
        sc.rgb[inner] = hexc("#1c1420")
        if state == "hover":
            sc.glow(cx, cy, r * 1.6, hexc("#ffd070"), 0.35)
    o, _, _ = UI.edges(m)
    sc.rgb[o] = UI.OUTL
    sc.occ[m] = True
    sc.light[m] = 0
    if key and state not in ("sealed", "keysealed", "sealedhover"):
        icon(sc, key, cx - 16, cy - 16, 2)


def crown(sc, cx, top):
    """A small crown over the royal cell: the key mutation."""
    rows = ["o..o..o..o", "oAoAooAoAo", "oAAAAAAAAo", "oaAaAAaAao", "oAAAAAAAAo", "oooooooooo"]
    col = dict(o=UI.OUTL, A=hexc("#e8a838"), a=hexc("#fff0a0"))
    z = 2
    for j, row in enumerate(rows):
        for i, ch in enumerate(row):
            if ch != ".":
                yy, xx = int(top) + j * z, int(cx) - 5 * z + i * z
                sc.rgb[yy:yy + z, xx:xx + z] = col[ch]
    sc.glow(cx, top + 6, 16, hexc("#f0c050"), 0.35)


def pict_flight(sc, x0, y, x1):
    """Брачный полёт, without words: she, a thread, three of the survivors — the player's cursor on one of them."""
    me = bug(("wings",), "idle", 1.3, 41, rare="flight")
    put(sc, me, x0 + 34, y + 40, 10)
    cands = [(("horn",), 42), (("stinger",), 43), (("wings",), 44)]
    xs = [x0 + 150 + i * 52 for i in range(3)]
    sc.glow(xs[1], y + 32, 26, hexc("#ffd070"), 0.35)
    for t in np.linspace(0, 2 * np.pi, 80):                # the chosen one, ringed
        sc.rgb[int(y + 42 + np.sin(t) * 5), int(xs[1] + np.cos(t) * 20)] = hexc("#ffd070")
    UI.silk(sc, (x0 + 56, y + 22), (xs[1] - 14, y + 22), sag=-10, col="#f0c040")
    for i, ((tr, sd), cx) in enumerate(zip(cands, xs)):
        put(sc, bug(tr, "idle", 1.0, sd), cx, y + 40, 8)
    letters(sc, "?", xs[0], y - 10, "text", 16, col=MUTED, align="center")
    letters(sc, "?", xs[2], y - 10, "text", 16, col=MUTED, align="center")
    cursor(sc, int(xs[1]) + 2, int(y) + 22)


PICT = {"Брачный полёт": (pict_flight, FX["flight"])}


def leader_comb(sc, x0, y, rows, key, hover):
    """The leader's mutations as a comb: a row of cells per branch, the key one a big royal cell at the end."""
    r, step = 21, 21 * 1.732
    off = max(UI.text_width(br) for br, _ in rows) + 16 + r
    pos, right = {}, 0
    for j, (branch, cells) in enumerate(rows):
        cy = y + j * r * 1.5
        UI.rich(sc, branch, x0, cy - 8, "text", 16, col=MUTED)
        for i, (k_, st, nm, desc) in enumerate(cells):
            cx = x0 + off + i * step + (step / 2 if j % 2 else 0)
            if nm == hover:
                st = "sealedhover" if st == "sealed" else "hover"
            comb_cell(sc, cx, cy, r, st, k_)
            pos[nm] = (cx, cy, nm, desc, st)
            right = max(right, cx + r)
    k_, st, nm, desc = key
    kx, ky = right + 40, y + r * 1.5 * (len(rows) - 1) / 2
    sc.glow(kx, ky, 40, hexc("#f0c050"), 0.25)
    comb_cell(sc, kx, ky, 30, st, k_)
    crown(sc, kx, ky - 30 - 13)
    pos[nm] = (kx, ky, nm, desc, st)
    return pos, y + r * 1.5 * (len(rows) - 1) + 34


def _box(sc, x0, y0, x1, y1):
    m = (sc.xx >= x0) & (sc.xx < x1) & (sc.yy >= y0) & (sc.yy < y1)
    t = np.clip((sc.yy - y0) / max(1, y1 - y0), 0, 1)[..., None]
    rx = lambda x: int(x0 + (x - 24) * (x1 - x0) / 270.0)            # laid out for the card's well (24..294 × 68..294)
    ry = lambda y: int(y1 - (294 - y))
    return m, t, rx, ry


def fill_matka(sc, x0, y0, x1, y1):
    """Her brood chamber: amber wax comb, honey in some cells, eggs heaped at the foot."""
    m, t, rx, ry = _box(sc, x0, y0, x1, y1)
    sc.rgb[m] = (hexc("#3a2008") * (1 - t) + hexc("#1a0e04") * t)[m]
    R = 11
    dx, dy = R * 1.5, R * np.sqrt(3)
    rnd = np.random.RandomState(4)
    for i in range(int((x1 - x0) / dx) + 2):                             # honey in some of the cells
        for j in range(int((y1 - y0) / dy) + 2):
            cx, cy = x0 + i * dx, y0 + j * dy + (dy / 2 if i % 2 else 0)
            if rnd.rand() < 0.22:
                hx = np.maximum(np.abs(sc.xx - cx) * 0.866 + np.abs(sc.yy - cy) * 0.5, np.abs(sc.yy - cy))
                c = m & (hx <= R * 0.8)
                sc.rgb[c] = hexc("#7a4a0c")
                sc.rgb[c & (sc.yy < cy - 2) & (sc.xx < cx)] = hexc("#a8661a")
    UI.comb(sc, m, x0, y0, hexc("#9a6a1c"), 0.85, R=R)
    for (ex, ey) in ((50, 286), (62, 282), (74, 288), (240, 286), (254, 282), (266, 288), (56, 274), (258, 274)):
        ex, ey = rx(ex), ry(ey)
        e = ((sc.xx - ex) / 6.0) ** 2 + ((sc.yy - ey) / 8.0) ** 2 <= 1
        sc.rgb[e & m] = hexc("#cfe89a")
        sc.rgb[e & m & (sc.xx < ex - 1) & (sc.yy < ey - 2)] = hexc("#f0ffd0")


def fill_razum(sc, x0, y0, x1, y1):
    """Violet dark, rings of psi spreading from the middle, thought threads crossing."""
    import swarm_abilities as SA
    m, t, rx, ry = _box(sc, x0, y0, x1, y1)
    cx, cy, k = (x0 + x1) // 2, int(y0 + (y1 - y0) * 0.58), (x1 - x0) / 270.0
    d = np.clip(np.hypot(sc.xx - cx, sc.yy - cy) / (160.0 * k), 0, 1)[..., None]
    sc.rgb[m] = (hexc("#2a1048") * (1 - d) + hexc("#0c0612") * d)[m]
    keep = sc.rgb.copy()
    for r in (40, 70, 100):
        SA.ring(sc, cx, cy, r * k, r * k * 0.55, SA.PHERO, 0.5)
    for a in np.linspace(0, 2 * np.pi, 7, endpoint=False):
        SA.thread(sc, (cx, cy), (int(cx + np.cos(a) * 130 * k), int(cy + np.sin(a) * 90 * k)), sag=-10, k=0.4)
    sc.rgb[~m] = keep[~m]


def fill_pozh(sc, x0, y0, x1, y1):
    """Raw red meat veined through, gnawed bones lying in it."""
    m, t, rx, ry = _box(sc, x0, y0, x1, y1)
    sc.rgb[m] = (hexc("#3a0a0c") * (1 - t) + hexc("#180406") * t)[m]
    rnd = np.random.RandomState(21)
    for _ in range(int(9 * (x1 - x0) / 270)):                            # veins running through the meat
        x, y = rnd.randint(x0, x1), rnd.randint(y0, y0 + 120)
        for k in range(rnd.randint(30, 80)):
            x += rnd.choice((-1, 0, 1)); y += 1 if rnd.rand() < 0.6 else 0
            if x0 <= x < x1 and y0 <= y < y1:
                sc.rgb[y, x] = hexc("#5a1414")
    for (bx, by, ang) in ((50, 280, 0.3), (250, 276, -0.4), (90, 290, -0.1), (220, 290, 0.2), (40, 250, 1.2)):
        bx, by = rx(bx), ry(by)
        for k in range(-9, 10):
            xx, yy = int(bx + np.cos(ang) * k), int(by + np.sin(ang) * k)
            sc.rgb[yy:yy + 2, xx] = hexc("#d8ccb0")
        for ex in (-10, 10):
            xx, yy = int(bx + np.cos(ang) * ex), int(by + np.sin(ang) * ex)
            sc.rgb[yy - 1:yy + 3, xx - 1:xx + 2] = hexc("#ece2c8")


def fungus(sc, fx, fy, r):
    """A fungus cap on its stem: dark under, lit on top, pale spots."""
    cap = (((sc.xx - fx) / r) ** 2 + ((sc.yy - fy) / (r * 0.6)) ** 2 <= 1) & (sc.yy <= fy)
    sc.rgb[cap] = hexc("#5a7a2a")
    sc.rgb[cap & (sc.yy < fy - r * 0.3)] = hexc("#86b040")
    sc.rgb[cap & (sc.yy < fy - r * 0.45) & (sc.xx < fx - r * 0.2)] = hexc("#b8e070")
    for k in range(3):
        sc.rgb[fy - int(r * 0.35), int(fx + (k - 1) * r * 0.45)] = hexc("#e8f8c0")
    sc.rgb[fy:fy + 5, fx - max(1, r // 6):fx + max(2, r // 6 + 1)] = hexc("#bea98a")


def fill_kuk(sc, x0, y0, x1, y1):
    """Sick green mist, clouds of spores, fungus caps growing up from the foot."""
    m, t, rx, ry = _box(sc, x0, y0, x1, y1)
    n = value_noise(sc.w, sc.h, 22, 5)
    base = hexc("#0e160a") * (1 - t) + hexc("#1a2a0e") * t
    sc.rgb[m] = (base * (0.8 + 0.5 * n[..., None]))[m]
    keep = sc.rgb.copy()
    for (gx, gy, r) in ((80, 120, 50), (230, 160, 60), (150, 250, 70)):          # clouds of spores
        sc.glow(rx(gx), ry(gy), r * (x1 - x0) / 270.0, hexc("#88b040"), 0.18)
    sc.rgb[~m] = keep[~m]
    rnd = np.random.RandomState(9)
    for _ in range(int(90 * (x1 - x0) * (y1 - y0) / 61000)):
        px_, py_ = rnd.randint(x0 + 2, x1 - 2), rnd.randint(y0 + 2, y1 - 2)
        sc.rgb[py_, px_] = hexc("#c8f070" if rnd.rand() < 0.3 else "#7a9a40")
    for (fx, fy, r) in ((40, 292, 14), (62, 294, 8), (78, 293, 5), (262, 292, 16), (238, 294, 9), (222, 294, 5),
                        (150, 296, 6), (30, 250, 7), (284, 240, 8)):
        fungus(sc, rx(fx), ry(fy) - 2, r)


FILL = {"Матка": fill_matka, "Разум улья": fill_razum, "Пожиратель": fill_pozh, "Чума": fill_kuk}
LEADER_COL = {"Матка": "#d0a030", "Разум улья": "#ac80ec", "Пожиратель": "#d0402e", "Чума": "#76a040"}


def _portrait(sc, spec, fill):
    """Refill the portrait's well with the leader's own material, then the leader back in it."""
    fill(sc, 24, 68, 294, 294)
    put(sc, spec["sprite"], 159 + spec.get("dx", 0), 268, spec.get("sw", 40))


def _rim(sc, col, y0=50):
    """The plate edged in the leader's colour."""
    c = hexc(col)
    for k in (0, 1):
        sc.rgb[y0 + k, 6:WW - 6] = c * (0.9 - 0.3 * k)
        sc.rgb[HH - 7 - k, 6:WW - 6] = c * (0.9 - 0.3 * k)
        sc.rgb[y0:HH - 6, 6 + k] = c * (0.9 - 0.3 * k)
        sc.rgb[y0:HH - 6, WW - 7 - k] = c * (0.9 - 0.3 * k)


def beam_marks(sc, name, x=560):
    """The leader's own signs on the beam."""
    if name == "Матка":
        UI.drips(sc, 320, 760, 46, "#e0a830", n=8, seed=11, Lmax=20)
        for j in range(3):
            icon(sc, "clutch", x + j * 40, 10, 1)
    elif name == "Разум улья":
        import swarm_abilities as SA
        for j in range(2):
            SA.sigil(sc, x + 40 + j * 90, 22, 8)
    elif name == "Пожиратель":
        UI.drips(sc, 300, 760, 44, "#8a1a14", n=8, seed=13, Lmax=18)
        icon(sc, "pozh", x + 30, 8, 2)
        icon(sc, "m_table", x + 80, 12, 1)
    else:
        for dx, y in ((0, 12), (30, 24), (60, 10), (100, 22), (140, 14)):
            sc.rgb[y - 1:y + 2, x + dx - 1:x + dx + 2] = hexc("#a8d060")
        icon(sc, "kuk", x + 170, 8, 2)


def dress_matka(sc, spec):
    """The Queen: her brood chamber in the well; honey off the beam; a clutch either side of her name."""
    _portrait(sc, spec, fill_matka)
    beam_marks(sc, "Матка")
    _rim(sc, LEADER_COL["Матка"])


def dress_razum(sc, spec):
    """The Hive Mind: violet dark and psi in the well; sigils on the beam."""
    _portrait(sc, spec, fill_razum)
    beam_marks(sc, "Разум улья")
    _rim(sc, LEADER_COL["Разум улья"])


def dress_pozh(sc, spec):
    """The Devourer: raw meat and bones in the well; blood off the beam; his jaws and his table by his name."""
    _portrait(sc, spec, fill_pozh)
    beam_marks(sc, "Пожиратель")
    _rim(sc, LEADER_COL["Пожиратель"])


def dress_kuk(sc, spec):
    """The Plague: sick mist, spores and fungus in the well; spores on the beam."""
    _portrait(sc, spec, fill_kuk)
    beam_marks(sc, "Чума")
    _rim(sc, LEADER_COL["Чума"])


CARD_DRESS = {"МАТКА": dress_matka, "РАЗУМ УЛЬЯ": dress_razum, "ПОЖИРАТЕЛЬ": dress_pozh, "ЧУМА": dress_kuk}


def big_card(spec, name, save=True):
    """A creature's card as big as the screen, as in Conquest of Elysium: the creature large on the left with where
    it came from; the numbers in a column; every attack in a column of its own — damage, type, reach, what it does
    besides; on the right what it can and what it can't, each with its icon."""
    sc = frame_screen(spec["seed"])
    UI.wing(sc, 0, 0, WW, 44)
    UI.drips(sc, 60, 900, 44, "#b06818", n=6, seed=spec["seed"])
    title(sc, spec["title"], spec["sub"], seed=spec["seed"] + 1, epi=spec.get("epi"))
    help_button(sc)
    UI.plate(sc, 6, 50, WW - 6, HH - 6, antennae=False)
    # left: the creature large, where it came from
    UI.cell(sc, 18, 62, 300, 300, spec.get("cell", "hi"))
    spr = spec["sprite"]
    put(sc, spr, 159 + spec.get("dx", 0), 268, spec.get("sw", 40))
    y = 312
    for kind, *row in spec["facts"]:
        if kind == "parents":
            letters(sc, "родители", 22, y, "text", 16, col=MUTED)
            x = 22
            for j, (key, nm) in enumerate(row[0]):
                if j:
                    letters(sc, "×", x + 2, y + 18, "text", 16, col=MUTED)
                    x += 16
                icon(sc, key, x, y + 18, 1)
                letters(sc, nm, x + 18, y + 18, "text", 16, col=INK)
                x += 18 + UI.text_width(nm, "text", 16) + 4
            y += 40
        elif kind == "fx":
            lab, rows = row
            letters(sc, lab, 22, y, "text", 16, col=MUTED)
            y = fx_rows(sc, 22, y + 22, 270, rows, lh=26) + 6
        elif kind == "dev":
            lab, opts = row
            letters(sc, lab, 22, y, "text", 16, col=MUTED)
            y += 22
            for nm, line in opts:
                letters(sc, nm, 22, y, "text", 16, col=GOLD, jitter=1, seed=len(nm))
                fx_line(sc, 30, y + 20, line)
                y += 48
        else:
            lab, vals, col = row
            letters(sc, lab, 22, y, "text", 16, col=MUTED)
            for j, val in enumerate([vals] if isinstance(vals, str) else vals):
                letters(sc, val, 22, y + 18 + j * 16, "text", 16, col=col)
            y += 38 + 16 * (0 if isinstance(vals, str) else len(vals) - 1)
    UI.button(sc, 22, HH - 52, 296, HH - 16, "chitin")
    letters(sc, "Закрыть", 159, HH - 42, "title", 16, col=INK, align="center")
    key_on(sc, 296, HH - 52, "Esc")
    # middle: the numbers, then the attacks — each its own row
    x0, x1 = 316, 616
    heading(sc, "ТЕЛО", x0, 62, seed=3)
    y = 86
    import fxg
    STAT = {"здоровье": "здоровье", "броня": "броня", "скорость": "скорость", "боевой дух": "дух", "размер": "размер",
            "предел роя": "предел"}
    for lab, val in spec["stats"]:
        k_ = STAT[lab]
        a_ = fxg.rgba(k_)
        glyph(sc, k_, x0, y + 9 - a_.shape[0], 2)
        w, _ = fx_line(sc, 0, 0, val, draw=False)
        dots(sc, x0 + a_.shape[1] * 2 + 8, x1 - w - 6, y + 12)
        fx_line(sc, x1 - w, y, val)
        y += 22
    y += 12
    heading(sc, "ВОЗМОЖНОСТИ", x0, y, seed=4)
    y += 26
    cols = (x0 + 20, x0 + 112, x0 + 172, x0 + 252)
    for cx, lab in zip(cols, ("атака", "урон", None, "дальность")):
        if lab:
            glyph(sc, lab, cx, y - 6, 2)
    y += 12
    for key, nm, dmg, typ, reach, note in spec["attacks"]:
        sc.rgb[y, x0:x1] = sc.rgb[y, x0:x1] * 0.5 + hexc("#4a3e5c") * 0.5
        icon(sc, key, x0, y + 5, 1)
        for cx, val, col in zip(cols, (nm, dmg, typ, reach), (GOLD, INK, INK, INK)):
            fx_line(sc, cx, y + 6, val) if "{" in val else UI.rich(sc, val, cx, y + 6, "text", 16, col=col)
        y += 28
        if note:
            fx_line(sc, x0 + 20, y + 2, note, dim=True)
            y += 26
        y += 4
    # under the attacks: the leader's comb of mutations; what woke shows its icon, what didn't is sealed
    if spec.get("comb"):
        rows, key, hover = spec["comb"]
        y += 10
        heading(sc, "МУТАЦИИ", x0, y, seed=6)
        pos, yb = leader_comb(sc, x0, y + 60, rows, key, hover)
    if spec.get("comb") and hover and pos[hover][4] == "sealedhover":     # sealed: it lights, nothing opens
        cursor(sc, int(pos[hover][0]) + 4, int(pos[hover][1]) + 2)
    elif spec.get("comb") and hover:
        cx, cy, nm, desc, _ = pos[hover]
        draw_pict, line = PICT[nm]
        ty0 = int(yb + 4)
        h_ = fx_rows(sc, x0 + 12, 0, x1 - x0 - 24, line, draw=False)
        UI.cell(sc, x0, ty0, x1, ty0 + 90 + h_, "normal")
        letters(sc, nm, x0 + 12, ty0 + 8, "text", 16, col=GOLD)
        draw_pict(sc, x0 + 12, ty0 + 36, x1 - 12)
        fx_rows(sc, x0 + 12, ty0 + 82, x1 - x0 - 24, line)
        cursor(sc, int(cx) + 4, int(cy) + 2)
    # under the attacks: what it hands down — icons in a column
    if spec.get("below"):
        head, rows = spec["below"]
        y += 10
        heading(sc, head, x0, y, seed=6)
        y += 26
        for key, nm, note, col in rows:
            icon(sc, key, x0, y, 1)
            letters(sc, nm, x0 + 20, y + 1, "text", 16, col=col)
            if note:
                w_, _ = fx_line(sc, 0, 0, note, draw=False)
                fx_line(sc, x1 - w_, y + 1, note, dim=True)
            y += 18
    # right: what it can and what it can't — a column of names; the text shows when the mouse is over one
    x0, x1 = 632, WW - 18
    heading(sc, spec.get("right", "СПОСОБНОСТИ"), x0, 62, seed=5)
    y = 90
    hov = spec.get("hover", len(spec["abilities"]) - 1)        # None: the mouse is elsewhere
    for i, (key, lab, nm, desc, col) in enumerate(spec["abilities"]):
        if i == hov:
            UI.cell(sc, x0 - 6, y - 4, x1, y + 38, "hi")
        icon(sc, key, x0, y, 2)
        letters(sc, nm, x0 + 42, y + 2, "text", 16, col=col, jitter=1, seed=len(nm))
        letters(sc, lab, x0 + 42, y + 19, "text", 16, col=MUTED)
        if i == hov:
            hy, hx = y, x0 + 42 + UI.text_width(nm, "text", 16)
        y += 44
    # the hovered one: its text in a tooltip under the cursor
    if hov is not None:
        key, lab, nm, desc, col = spec["abilities"][hov]
        rows = ABIL_FX.get(nm, desc)
        tx0, ty0 = x0 + 10, hy + 46
        h_ = fx_rows(sc, tx0 + 12, 0, x1 - tx0 - 24, rows, draw=False)
        UI.cell(sc, tx0, ty0, x1, ty0 + 34 + h_, "normal")
        letters(sc, nm, tx0 + 12, ty0 + 8, "text", 16, col=col)
        fx_rows(sc, tx0 + 12, ty0 + 28, x1 - tx0 - 24, rows)
        cursor(sc, int(hx) - 30, int(hy) + 10)
    if spec.get("title") in CARD_DRESS:
        CARD_DRESS[spec["title"]](sc, spec)
    if not save:
        return sc
    img = sc.image(S)
    UI.WOBBLE[0] = 0.0
    img.save(out(name))
    print(name, img.size)


def matka_spec(hover="Брачный полёт"):
    spec = dict(
        seed=57, title="МАТКА", sub=EPITHET["Матка"][0], epi=EPITHET["Матка"][1], cell="mut",
        sprite=leader("Матка", "idle", 1.45), dx=14, sw=56,
        facts=[dev_choice("Матка")],
        stats=[("здоровье", "80"), ("броня", "2 {хитин}"), ("скорость", "1"), ("размер", "6")],
        attacks=[("matka", "Жвалы", "1–6 +2", "{руб}", "1", "")],
        hover=None,
        comb=([("Гнездо", [("m_nest", "lived", "Малое гнездо", ""), ("m_nurse", "open", "Кормилица", ""),
                            ("m_vivi", "sealed", "Живородящая", ""), ("m_bud", "sealed", "Почкование", "")]),
               ("Порода", [("m_dominant", "sealed", "Доминантная линия", ""),
                           ("m_flight", "open", "Брачный полёт", "Пару ей в выводке выбираешь сам из всех выживших, а не из соседей по бою."),
                           ("m_hybrid", "sealed", "Гибрид", "")])],
              ("m_heir", "keysealed", "Наследница", ""), "Брачный полёт"),
        abilities=[("clutch", "каждые 3 хода", "Кладка", "Каждые 3 хода рядом с Маткой вылупляются 2 личинки. В бой они вступают со следующего хода. Личинки, которые доживут до конца боя, попадут в выводок с чертой, убившей в этом бою больше всего врагов.", GOLD),
                   ("larva", "постоянно", "Сердце роя", "Если особь роя погибает в 2 клетках от Матки, на её месте остаётся яйцо. Через 2 хода из него вылупляется личинка.", GOLD),
                   ("feed", "правило похода", "Плодовитость", "В выводке на одного потомка больше. Кормление лидера стоит в два раза дешевле.", (214, 196, 150)),
                   ("matka", "стаи роя", "Тесные стаи", "В одной клетке помещается до 6 мелких особей вместо 4. Удары по площади и растаптывание задевают их всех.", (214, 196, 150)),
                   ("fear", "слабость", "Медлительная", "Скорость 1. Если Матка погибнет, каждая особь роя проходит проверку страха 1–9.", RED)])
    spec["comb"] = spec["comb"][:2] + (hover,)
    return spec


def cards():
    big_card(dict(
        seed=53, title="СКОРПИОН", sub="рабочая · «Летучее жало»",
        sprite=bug(("stinger", "wings"), "idle", 4.2, 61, rare="blister", evo=("vise",)), dx=-6,
        facts=[("parents", [("stinger", "скорпион"), ("wings", "оса")]),
               ("val", "убито стаей в прошлом бою", "9", GREEN),
               ("val", "таких в рое", "7", INK)],
        stats=[("здоровье", "8"), ("броня", "0 {хитин}"), ("скорость", "2"), ("боевой дух", "6"),
               ("размер", "1"), ("предел роя", "1")],
        attacks=[("stinger", "Жало", "1–4 +1", "{кол}", "1", "{пробой} → {яд:1–4} {броня:−1}"),
                 ("evo_vise", "Клешни", "—", "{дроб}", "1", "{атака} → {прикован}")],
        below=("ПОТОМКАМ", [("stinger", "Жало", "{наследие}", GOLD), ("wings", "Крылья", "{наследие}", GOLD),
                            ("m_blister", "Нарывник", "{мутация}", SILVER)]),
        abilities=[("stinger", "форма", "Жало", "Если удар жалом пробивает броню, цель получает 1–4 {яд} и теряет 1 броню до конца боя. {яд} накапливается. С одной цели снимается не больше 2 брони. Машинам {яд} не страшен, но броню жало снимает и с них.", GOLD),
                   ("wings", "деталь", "Крылья", "Может проходить через клетки, занятые своими.", GOLD),
                   ("m_blister", "мутация · общая", "Нарывник", FX["blister"], SILVER),
                   ("evo_vise", "эволюция формы", "Клешни-тиски", "Клешни бьют {дроб}. Враг, в которого они попали, не может уйти со своей клетки.", (150, 220, 120)),
                   ("fear", "слабость", "Медленнее других", "Скорость 2, у других рабочих 3.", RED),
                   ("ant", "класс", "Стая", "Боевой дух +1 за каждую свою особь в соседних клетках, но не больше +4.", INK),
                   ("biomass", "класс", "Пожирание", "Убив врага, съедает труп и восстанавливает четверть здоровья. После боя съеденное идёт в биомассу.", INK),
                   ("carapace", "класс", "Хитин", "Урон {руб} по ней в два раза меньше, {дроб} в два раза больше.", INK)]),
        "swarm_card.png")
    big_card(matka_spec(), "swarm_card_leader.png")
    PSI, MEAT, KUK, RULE = VIOLET, (236, 120, 96), (150, 220, 90), (214, 196, 150)
    big_card(dict(
        seed=61, title="РАЗУМ УЛЬЯ", sub=EPITHET["Разум улья"][0], epi=EPITHET["Разум улья"][1], cell="find",
        sprite=leader("Разум улья", "idle", 2.6), dx=4, sw=46,
        facts=[dev_choice("Разум улья")],
        stats=[("здоровье", "22"), ("броня", "0 {мягкое}"), ("скорость", "1"), ("размер", "4")],
        attacks=[("razum", "Пси-удар", "1–6", "{пси}", "3", "{мимо}")],
        hover=None,
        comb=([("Основа", [("m_psi_gland", "lived", "Пси-железа", "")]),
               ("Безумие", [("m_psi_reson", "open", "Резонатор", ""), ("m_psi_dread", "sealed", "Чутьё на страх", "")]),
               ("Ужас", [("m_psi_whisper", "sealed", "Жуткий шёпот", ""), ("m_strider", "sealed", "Стрекот", "")]),
               ("Крик", [("m_psi_echo", "sealed", "Эхо крика", ""), ("m_psi_last", "sealed", "Последняя воля", "")]),
               ("Кукловод", [("m_psi_leash", "sealed", "Пси-поводок", "")])],
              ("m_psi_relay", "keysealed", "Ретранслятор", ""), "Жуткий шёпот"),
        abilities=[("m_psi_reson", "каждые 3 хода", "Помутнение", "Враги в 2 клетках от самой плотной их группы на ход путают цели и бьют своих. У машин сбой: шаг пропущен, способности молчат.", PSI),
                   ("m_psi_echo", "постоянно", "Предсмертный крик", "Когда особь роя погибает, её убийца получает 1 {пси} мимо брони. Машина — 1 {пси} за каждые две смерти.", PSI),
                   ("m_psi_leash", "раз в 6 ходов", "Захват разума", "Враг ниже половины здоровья переходит к рою: размер 1–3 на 5 ходов, 4–5 на 2 хода. Размер 6–7 только оглушает на ход.", PSI),
                   ("m_psi_gland", "правило похода", "Мыслящая порода", "В выводке выпадают мутации на {пси} и страх, чаще у потомков тех, кто стоял рядом с Разумом.", RULE),
                   ("razum", "стаи роя", "Одна мысль на стаю", "Вся стая бьёт ту цель, на которую напала первая её особь.", RULE),
                   ("fear", "слабость", "Хрупкий мозг", "Мягкое тело. Если Разум погибнет, каждая особь роя проходит проверку страха 1–9.", RED)]),
        "swarm_card_razum.png")
    big_card(dict(
        seed=65, title="ПОЖИРАТЕЛЬ", sub=EPITHET["Пожиратель"][0], epi=EPITHET["Пожиратель"][1], cell="eat",
        sprite=leader("Пожиратель", "idle", 2.1), dx=8, sw=56,
        facts=[dev_choice("Пожиратель")],
        stats=[("здоровье", "41"), ("броня", "2 {тяжхитин}"), ("скорость", "2"), ("размер", "5–7")],
        attacks=[("pozh", "Пасть", "1–8 +2", "{руб}", "1", "")],
        hover=None,
        comb=([("Корм", [("m_sated", "lived", "Сытная", ""), ("m_bait", "sealed", "Приманка", ""),
                         ("m_fattened", "sealed", "Откормленная", "")]),
               ("Пир", [("m_frenzy", "open", "Кормовое безумие", ""), ("m_table", "sealed", "За столом", "")]),
               ("Голод", [("m_hungry", "sealed", "Голодная", ""), ("m_devblood", "sealed", "Кровь Пожирателя", "")])],
              ("m_essence", "keysealed", "Питательная суть", ""), None),
        abilities=[("pozh", "каждые 2 тела", "Рост", "За каждые 2 съеденных тела, своих или чужих: здоровье ×1,4 и +2 к удару. До двух раз за бой, до размера 7.", MEAT),
                   ("m_table", "постоянно", "Каннибал", "Ест погибших своих рядом так же, как чужих: лечится и растёт.", MEAT),
                   ("biomass", "правило похода", "Всё в пасть", "Каждое съеденное им в бою тело — +1 биомасса после боя. Её можно отдать на его рост. Рой меньше.", RULE),
                   ("m_frenzy", "стаи роя", "Свора", "Стаи бросаются туда же, куда он, и оставляют ему тела убитых. Сами особи пожиранием не лечатся.", RULE),
                   ("m_hungry", "слабость", "Ненасытный", "Три хода без еды: хватает самую мелкую свою особь рядом и съедает. Если рядом никого, теряет десятую часть здоровья за ход.", RED)]),
        "swarm_card_pozh.png")
    big_card(dict(
        seed=69, title="ЧУМА", sub=EPITHET["Чума"][0], epi=EPITHET["Чума"][1], cell="new",
        sprite=leader("Чума", "idle", 2.4), dx=6, sw=44,
        facts=[dev_choice("Чума")],
        stats=[("здоровье", "12"), ("броня", "1 {хитин}"), ("скорость", "2"), ("размер", "3")],
        attacks=[("kuk", "Яйцеклад", "1–6", "{кол}", "2", "{инициатива:+3} · {пробой} → {заражение}")],
        hover=None,
        comb=([("Заражение", [("m_parasitoid", "lived", "Паразитоид", ""), ("m_bloodeggs", "sealed", "Яйца в крови", ""),
                              ("m_spores", "open", "Споры", "")]),
               ("Хозяин", [("m_call", "sealed", "Зов кладки", ""), ("m_bodyguard", "sealed", "Телохранитель", ""),
                           ("m_gnaw", "sealed", "Прожорливая кладка", "")]),
               ("Мутации", [("m_mutagen", "sealed", "Мутагенная кладка", ""), ("m_unstable", "open", "Нестабильная", "")])],
              ("m_royal", "keysealed", "Королевская кладка", ""), None),
        abilities=[("m_parasitoid", "атака", "Заражение", "Пробил броню — цель заражена. Живой, погибнув, выпускает 2 личинки. В машине кладка зреет в топке: каждые 3 хода личинка, сломанная выпускает ещё 2.", KUK),
                   ("kuk", "постоянно", "Длинный яйцеклад", "Колет на 2 клетки, инициатива +3: бьёт раньше всех.", KUK),
                   ("ant", "в начале боя", "Подкидыш", "Одна рабочая начинает бой в тылу врага.", KUK),
                   ("hand", "постоянно", "Дети хозяина", "Личинка из заражённого берёт черту хозяина: у человека руку, у голема железный панцирь, у нежити чужие кости. Дожившие до конца боя уходят в выводок химерами.", KUK),
                   ("m_mutagen", "правило похода", "Чужие черты", "Чужие черты выпадают чаще и сильнее, у особи их может быть две.", RULE),
                   ("m_call", "стаи роя", "Пёстрые стаи", "В одну стаю можно ставить разные виды. Пары в выводке складываются и внутри стаи.", RULE),
                   ("fear", "слабость", "Хрупкая кладка", "{огонь} выжигает кладку: заражённый, получив {огонь}, даже свой, очищается.", RED)]),
        "swarm_card_kuk.png")


# ---------------------------------------------------------------- a mutation's own card: clicked on any card, opens over it
MUT_CARD = {   # key: (name, whose · branch, state, carriers, the line, body traits for the carrier)
    "nest": ("Малое гнездо", "мутация Матки · Гнездо", "в рое", 3, None, ("carapace",)),
}


def mutation_card(key="nest"):
    """A mutation opened from a card: over the dimmed card, a plate with the mutation large — who carries it, the
    moment it works in battle as a picture, one line of what it does, what it hands down."""
    import swarm_mut as M
    name, whose, state, n, line, tr = MUT_CARD[key]
    rows = FX[key]
    sc = big_card(matka_spec(hover=None), None, save=False)
    sc.rgb *= 0.38                                              # the card underneath, dimmed
    x0, y0, x1, y1 = 176, 64, 784, 476
    UI.plate(sc, x0, y0, x1, y1, antennae=True)
    neon(sc, UI.chamfer_mask(sc, x0, y0, x1, y1, 9), (232, 192, 80), 4, 0.35)
    # the header: the icon large, the name, whose it is, how many carry it now
    sc.glow(x0 + 46, y0 + 44, 34, hexc("#f0c050"), 0.35)
    icon(sc, "m_" + key, x0 + 22, y0 + 20, 3)
    letters(sc, name.upper(), x0 + 86, y0 + 18, "title", 24, col=(236, 216, 170), col2=(150, 96, 60), jitter=1,
            drips=4, hairs=6, seed=11)
    letters(sc, whose, x0 + 88, y0 + 50, "text", 16, col=(240, 200, 90))
    chip = f"{state}: {n}"
    w = UI.text_width(chip)
    UI.cell(sc, x1 - w - 46, y0 + 20, x1 - 16, y0 + 50, "new")
    letters(sc, chip, x1 - 31, y0 + 27, "text", 16, col=GREEN, align="right")
    # the carrier, large, in a comb cell
    UI.cell(sc, x0 + 18, y0 + 84, x0 + 196, y0 + 300, "new")
    M.Z, M.F = 2.7, 2.5
    put(sc, M.bug(tr, "idle", key=key, seed=5, k=4.2), x0 + 108, y0 + 262, 36)
    # the moment it works, as a picture
    UI.cell(sc, x0 + 206, y0 + 84, x1 - 18, y0 + 300, "normal")
    gx0, gx1 = x0 + 214, x1 - 26
    floor = (sc.yy > y0 + 250) & (sc.yy < y0 + 292) & (sc.xx > gx0) & (sc.xx < gx1)
    sc.rgb[floor] = sc.rgb[floor] * 0.75 + hexc("#2a2018") * 0.25
    M.scene(sc, key, (gx0 + gx1) / 2 - 10, y0 + 266)
    # its effects, as standard lines, and what it hands down
    spots = []
    for j, ln in enumerate(rows):
        spots += fx_line(sc, x0 + 22, y0 + 314 + j * 26, ln)[1]
    fx_line(sc, x0 + 22, y0 + 318 + len(rows) * 26, "{выводок} → потомкам", dim=True)
    # the mouse over a glyph: what it means
    egg = next(sp for sp in spots if sp[0] == "яйцо")
    sc.glow(egg[1] + egg[3] / 2, egg[2] + egg[4] / 2, 10, hexc("#ffd070"), 0.5)
    gloss_tip(sc, "яйцо", int(egg[1] + egg[3] + 26), y0 + 296, 252)
    cursor(sc, int(egg[1] + egg[3] / 2), int(egg[2] + egg[4] / 2))

    UI.button(sc, x1 - 220, y1 - 54, x1 - 20, y1 - 16, "chitin")
    letters(sc, "Закрыть", x1 - 120, y1 - 44, "title", 16, col=INK, align="center")
    key_on(sc, x1 - 20, y1 - 54, "Esc")
    img = sc.image(S)
    UI.WOBBLE[0] = 0.0
    img.save(out("swarm_mutation_card.png"))
    print("swarm_mutation_card.png", img.size)


# ---------------------------------------------------------------- a button under the mouse: the swarm takes a bite
def eat_holes(x0, y0, x1, y1):
    """Where a button under the mouse is eaten: each hole its circles, one more per step as the bite widens."""
    cy = (y0 + y1) / 2
    return [[(x0 + 22, y0 - 1, 4), (x0 + 28, y0 + 1, 4), (x0 + 34, y0 - 1, 3)],
            [(x1 - 30, y1 + 1, 4), (x1 - 24, y1 - 1, 5), (x1 - 17, y1 + 1, 3)],
            [(x0 + 8, cy + 2, 4), (x0 + 12, cy - 4, 3), (x0 + 16, cy + 6, 3)],
            [(x1 - 46, y0 + 9, 3), (x1 - 41, y0 + 12, 3), (x1 - 44, y0 + 16, 2)],
            [(x0 + 48, y1 - 7, 3), (x0 + 52, y1 - 3, 3)],
            [(x1 - 9, cy - 5, 4), (x1 - 12, cy + 2, 3)]]


EAT_STEPS = [(1, 1), (2, 2), (3, 2), (4, 3), (6, 3)]     # (holes open, circles in each), step by step


def bite_hole(sc, parts, under, box):
    """A bite-shaped hole: a few overlapping circles; what is under shows through (×0.8), the cut edge lit."""
    x0, y0, x1, y1 = box
    m = np.zeros(sc.yy.shape, bool)
    for (bx, by, r) in parts:
        m |= np.hypot(sc.xx - bx, sc.yy - by) <= r + 1
    inside = (sc.xx >= x0 - 2) & (sc.xx <= x1 + 2) & (sc.yy >= y0 - 2) & (sc.yy <= y1 + 2)
    m &= inside
    sc.rgb[m] = under[m] * 0.8
    ring = dilate(m, 1) & ~m & inside
    sc.rgb[ring] = UI.OUTL
    lit = dilate(m, 2) & ~dilate(m, 1) & inside
    sc.rgb[lit] = np.minimum(255, sc.rgb[lit] * 1.3 + 25)
    return m


def button_gif():
    """The hover on a clickable button, the swarm's way: holes eat into it — bites out of the edges, then through
    the gem — as if something unseen were feeding on it; the mouse leaves and it is whole again."""
    from PIL import Image
    Wd, Hd = 480, 120
    bg = UI.nest(Wd, Hd, 12)
    x0, y0, x1, y1 = 110, 40, 370, 86
    cy = (y0 + y1) / 2

    H = eat_holes(x0, y0, x1, y1)

    def hole(sc, parts):
        bite_hole(sc, parts, bg.rgb, (x0, y0, x1, y1))

    steps = EAT_STEPS
    seq = [(False, 0, 0, 0.0, 420)] + [(True, nh, nc, 0.15 + 0.06 * i, 60) for i, (nh, nc) in enumerate(steps)] + \
          [(True, 6, 3, 0.4, 700), (False, 0, 0, 0.0, 300)]
    frames, durs = [], []
    for mouse, nh, nc, gl, dur in seq:
        sc = Scene(Wd, Hd)
        sc.rgb[:] = bg.rgb
        UI.WOBBLE[0] = 0.0
        if gl:
            sc.glow((x0 + x1) / 2, cy, 150, hexc("#9ae030"), gl)
        UI.button(sc, x0, y0, x1, y1, "acid")
        letters(sc, "В ПОХОД", (x0 + x1) / 2, y0 + 15, "title", 16, col=ACID2, col2=(110, 170, 40), align="center", jitter=1)
        for parts in H[:nh]:
            hole(sc, parts[:nc])
        if mouse:
            cursor(sc, int((x0 + x1) / 2) + 40, int(cy) + 4)
        frames.append(sc.image(S).convert("P", palette=Image.ADAPTIVE, colors=255))
        durs.append(dur)
    frames[0].save(out("swarm_button_hover.gif"), save_all=True, append_images=frames[1:], duration=durs, loop=0,
                   disposal=2)
    strip = Image.new("RGB", (Wd * S, Hd * S * 3))
    for i, fi in enumerate((0, 3, 6)):
        strip.paste(frames[fi].convert("RGB"), (0, i * Hd * S))
    strip.save(out("swarm_button_hover.png"))
    print("swarm_button_hover.gif", frames[0].size, len(frames))


# ---------------------------------------------------------------- the leaders on the field: all the battle shows of them
def pop(sc, key, x, y, label, col=GOLD, seed=0):
    """An ability firing: its icon pops up with a glow, the name under it."""
    sc.glow(x, y + 14, 24, np.array(col, float), 0.5)
    icon(sc, key, x - 16, y, 2)
    letters(sc, label, x, y + 34, "text", 16, col=col, align="center", jitter=1, seed=seed)


def hp(sc, spr, x, by, lit, n=10, w=84):
    top = W_top(spr, by)
    UI.meter(sc, x - w / 2, top - 12, x + w / 2, 7, n, lit, "#c04a3a")
    return top - 12


def W_top(spr, by):
    rows = np.nonzero(spr.a.any(axis=1))[0]
    return by - spr.oy + rows.min()


def flip_v(spr):
    """A body on its back: the sprite turned upside down, darkened."""
    f = Sprite(spr.w, spr.h)
    f.rgb, f.a = spr.rgb[::-1] * 0.55, spr.a[::-1].copy()
    f.ox, f.oy = spr.ox, spr.h - 1 - spr.oy + 6
    return f


def leaders_field():
    import battle as BT
    import frames as F
    import swarm_leaders as SL
    import swarm_status as ST
    import swarm_abilities as SA
    sc = Scene(WW, HH)
    BT.ground(sc)
    UI.WOBBLE[0] = 1.0
    UI.wing(sc, 0, 0, WW, 44)
    title(sc, "ЛИДЕРЫ НА ПОЛЕ", seed=43)
    PWd, PHd = 316, 242
    rnd = np.random.RandomState(5)

    def P(i):
        return 4 + (i % 3) * (PWd + 2), 48 + (i // 3) * (PHd + 2)

    def caption(i, name, sub):
        px, py = P(i)
        letters(sc, name, px + 10, py + 6, "text", 16, col=GOLD, jitter=1, seed=i)
        for j, ln in enumerate(wrap(sub, PWd - 20)):
            letters(sc, ln, px + 10, py + 24 + j * 15, "text", 16, col=MUTED)

    def mob(i, xs, traits=((), ("stinger",), ("wings",)), states=()):
        px, py = P(i)
        for j, (dx, dy) in enumerate(xs):
            spr = bug(traits[j % len(traits)], "attack", 1.0, 300 + i * 10 + j)
            x, y = px + dx, py + dy
            BT.shadow(sc, x, y, 14, 3)
            BT.put(sc, spr, x, y, mirror=True)
            if j < len(states) and states[j]:
                ST.glyph(sc, states[j], x, W_top(spr, y) - 11)

    def golem(i, name, dx, dy, pose="attack"):
        px, py = P(i)
        g = F.build(name, pose, k=BT.GK[4 if name == "Механик" else 5])
        BT.shadow(sc, px + dx + 2, py + dy, 40, 7)
        BT.put(sc, g, px + dx, py + dy)
        return g, px + dx, py + dy

    # 1 — Матка: health over her, «Кладка» pops up, the clutch hatching beside her
    px, py = P(0)
    q = W.queen(0.0, "attack", k=0.92)
    qx, qy = px + 236, py + 200
    BT.shadow(sc, qx + 30, qy, 150, 20)
    BT.put(sc, q, qx, qy, mirror=True)
    hp(sc, q, qx + 20, qy, 8)
    cl = SA.render_small(SA.clutch(1), 1.0)
    put(sc, cl, px + 140, py + 214, 0)
    ST.glyph(sc, "hatching", px + 140, W_top(cl, py + 214) - 11)
    for dx, dy in ((110, 206), (96, 222)):
        BT.put(sc, SL.build("личинка", "attack", 1.0), px + dx, py + dy, mirror=True)
    mob(0, ((30, 200), (52, 226), (24, 228)))
    pop(sc, "clutch", px + 150, py + 112, "Кладка", seed=1)
    caption(0, "Матка", "здоровье над ней; «Кладка» всплывает, кладка рядом вылупляется")

    # 2 — Разум улья: «Помутнение» — rings over the golems; the psi piling up over one
    px, py = P(1)
    r_ = SL.build("Разум улья", "idle", 1.0)
    rx, ry = px + 262, py + 196
    BT.shadow(sc, rx + 4, ry, 56, 9)
    BT.put(sc, r_, rx, ry, mirror=True)
    hp(sc, r_, rx, ry, 6, n=6, w=54)
    g, gx_, gy_ = golem(1, "Механик", 70, 214)
    for rr in (26, 40, 54):
        SA.ring(sc, gx_ + 6, gy_ + 2, rr, rr * 0.3, SA.PHERO, 0.45)
    ST.on_body(sc, g, gx_, gy_, "stall")
    ST.glyph(sc, "stall", gx_, W_top(g, gy_) - 12)
    ST.pips(sc, gx_, W_top(g, gy_) - 18, 3)
    SA.psi_wave(sc, (rx - 18, ry - 30), (gx_ + 14, gy_ - 34))
    mob(1, ((150, 214), (172, 226)))
    pop(sc, "m_psi_reson", px + 168, py + 100, "Помутнение", col=VIOLET, seed=2)
    caption(1, "Разум улья", "«Помутнение» — кольца над врагом; над врагом копится пси, машина сбоит")

    # 3 — Пожиратель, fed: the growth steps and the bodies left to the next one
    px, py = P(2)
    d = SL.build("Пожиратель", "attack", 0.9, stage=1)
    dx_, dy_ = px + 210, py + 212
    BT.shadow(sc, dx_ + 20, dy_, 110, 14)
    BT.put(sc, d, dx_, dy_, mirror=True)
    t_ = hp(sc, d, dx_ + 10, dy_, 9)
    for k_ in range(2):                                   # growth: two steps a battle, one taken
        UI.gem(sc, dx_ - 18 + k_ * 16, t_ - 10, 6, 6, "eat" if k_ == 0 else "dim")
    for k_ in range(2):                                   # bodies eaten toward the next step
        UI.gem(sc, dx_ + 22 + k_ * 10, t_ - 10, 3.5, 4.5, "ok" if k_ == 0 else "dim")
    BT.put(sc, BT.dead_bug(0.05, 3), dx_ - 70, dy_ + 4, mirror=True)
    mob(2, ((40, 214), (58, 230), (30, 232), (70, 198)), states=(None, "frenzy", None, "frenzy"))
    pop(sc, "pozh", px + 120, py + 98, "Рост", col=(240, 130, 100), seed=3)
    caption(2, "Пожиратель сыт", "ступени роста — крупные камни; тела до следующей — мелкие")

    # 4 — Пожиратель, hungry: three rounds without food — he takes one of his own
    px, py = P(3)
    d = SL.build("Пожиратель", "attack", 0.9, stage=0)
    dx_, dy_ = px + 210, py + 212
    BT.shadow(sc, dx_ + 20, dy_, 100, 13)
    BT.put(sc, d, dx_, dy_, mirror=True)
    t_ = hp(sc, d, dx_ + 10, dy_, 5)
    for k_ in range(3):                                   # rounds without food: all three gone
        UI.gem(sc, dx_ - 10 + k_ * 12, t_ - 10, 4, 5, "over")
    v = bug((), "idle", 1.0, 77)
    BT.put(sc, BT.flash(v, 0.35), dx_ - 52, dy_ - 6, mirror=True)
    ST.glyph(sc, "captured", dx_ - 52, W_top(v, dy_ - 6) - 11)
    mob(3, ((60, 214), (40, 230), (84, 232)), states=("fear", None, "fear"))
    pop(sc, "feed", px + 110, py + 96, "Ненасытный", col=RED, seed=4)
    caption(3, "Пожиратель голоден", "три хода без еды — красные камни; хватает свою, самую мелкую")

    # 5 — Чума: the eggs ripen in a machine's warm firebox; a grub crawls out every 3 turns
    px, py = P(4)
    k_spr = SL.build("Чума", "attack", 1.0)
    kx, ky = px + 250, py + 206
    BT.shadow(sc, kx + 4, ky, 50, 8)
    BT.put(sc, k_spr, kx, ky, mirror=True)
    hp(sc, k_spr, kx, ky, 7, n=6, w=54)
    g, gx_, gy_ = golem(4, "Механик", 84, 214, pose="idle")
    ST.on_body(sc, g, gx_, gy_, "infected", seed=3)
    ST.glyph(sc, "infected", gx_ - 8, W_top(g, gy_) - 12)
    for k_ in range(3):                                   # turns to the next grub: two of three gone
        UI.gem(sc, gx_ + 6 + k_ * 9, W_top(g, gy_) - 7, 3.5, 4.5, "ok" if k_ < 2 else "dim")
    BT.put(sc, SL.build("личинка", "attack", 0.9), gx_ + 30, gy_ + 8)       # a grub already out of the grate
    mob(4, ((160, 222),))
    pop(sc, "kuk", px + 190, py + 98, "Яйцеклад", col=GREEN, seed=5)
    caption(4, "Чума", "в машине зреет кладка: камни до следующей личинки")

    # 6 — the leader is dead: the swarm beheaded, everyone tests fear
    px, py = P(5)
    dead = flip_v(SL.build("Разум улья", "idle", 1.0))
    SA.splat(sc, px + 240, py + 192, 26, col=hexc("#5a3a6a"), k=0.6)
    BT.put(sc, dead, px + 240, py + 190)
    mob(5, ((70, 200), (100, 214), (60, 230), (130, 228), (150, 204), (40, 214)),
        states=("fear", "fear", None, "fear", None, "fear"))
    letters(sc, "рой обезглавлен", px + PWd / 2, py + 96, "text", 16, col=RED, align="center", jitter=1, seed=9)
    caption(5, "Лидер погиб", "рой обезглавлен: все проверяют страх, у кого сдали нервы — бегут")

    for i in range(6):                                    # thin dark seams between the panels
        px, py = P(i)
        sc.rgb[py:py + PHd, px + PWd:px + PWd + 2] = hexc("#0c0810")
        sc.rgb[py + PHd:py + PHd + 2, px:px + PWd + 2] = hexc("#0c0810")
    img = sc.image(S)
    UI.WOBBLE[0] = 0.0
    img.save(out("swarm_leader_field.png"))
    print("swarm_leader_field.png", img.size)


# ---------------------------------------------------------------- the glossary: every glyph, behind «?» on any screen
def uses(key, limit=4, width=280):
    """Where a term is met: lines of abilities, mutations and evolutions that have it — (whose, line)."""
    import swarm_mut as SM
    import swarm_evo as EV
    names = {k: nm for v in SM.POOLS.values() for k, nm, *_ in v[3]}
    evo = {k: nm for rows in EV.EVO.values() for k, nm, *_ in rows}
    src = ([(nm, rows) for nm, rows in ABIL_FX.items()] + [(names.get(k, k), rows) for k, rows in SM.FX.items()]
           + [(evo.get(k, k), rows) for k, rows in EV.EVO_FX.items()])
    out_, seen = [], set()
    for who, rows in src:
        for ln in rows:
            if ("{" + key + "}" in ln or "{" + key + ":" in ln) and who not in seen:
                w_, _ = fx_line(None, 0, 0, ln, draw=False)
                if w_ <= width:
                    out_.append((who, ln))
                    seen.add(who)
                    break
        if len(out_) >= limit:
            break
    return out_


def glossary_screen(chapter="Когда", term="гибель_своя"):
    """«?»: the glyphs by chapter — when, time, what it does, states, fate, brood, enemies, damage; the chosen one
    large with its meaning and the lines it is met in."""
    import fxg
    sc = frame_screen(91)
    UI.wing(sc, 0, 0, WW, 44)
    UI.drips(sc, 60, 900, 44, "#b06818", n=6, seed=21)
    title(sc, "ЗНАЧКИ", seed=41)
    help_button(sc, on=True)
    # chapters
    UI.plate(sc, 12, 52, 196, 446, antennae=True)
    for i, (ch, keys) in enumerate(fxg.GROUPS):
        y0 = 58 + i * 42
        on = ch == chapter
        UI.cell(sc, 20, y0, 188, y0 + 37, "hi" if on else "normal")
        a_ = fxg.rgba(keys[0])
        fxg.draw(sc, keys[0], 30 + (22 - a_.shape[1] * 2) // 2, y0 + 18 - a_.shape[0], 2)
        cw_ = letters(sc, ch, 62, y0 + 10, "text", 16, col=GOLD if on else INK, jitter=1, seed=i)
        letters(sc, str(len(keys)), 70 + cw_, y0 + 10, "text", 16, col=MUTED)
    # the chapter's glyphs, two columns
    keys = dict(fxg.GROUPS)[chapter]
    UI.plate(sc, 206, 52, 630, 446, antennae=True)
    heading(sc, chapter.upper(), 220, 62, seed=7)
    half = (len(keys) + 1) // 2
    for j, k_ in enumerate(keys):
        x0, y0 = 216 + (j // half) * 206, 90 + (j % half) * 34
        if k_ == term:
            UI.cell(sc, x0 - 4, y0 - 4, x0 + 202, y0 + 30, "hi")
        a_ = fxg.rgba(k_)
        glyph(sc, k_, x0 + (26 - a_.shape[1] * 2) // 2, y0 + 13 - a_.shape[0], 2)
        letters(sc, fxg.TERMS[k_][0], x0 + 34, y0 + 5, "text", 16, col=GOLD if k_ == term else INK)
    # the chosen one
    nm, what, _ = fxg.TERMS[term]
    UI.plate(sc, 640, 52, 948, 446, antennae=True)
    a_ = fxg.rgba(term)
    fxg.draw(sc, term, 654, 66, 4)
    heading(sc, nm.upper(), 664 + a_.shape[1] * 4, 66 + a_.shape[0] * 2 - 10, seed=8)
    y = 76 + a_.shape[0] * 4
    for ln in wrap(what, 276):
        UI.rich(sc, ln, 654, y, "text", 16, col=INK)
        y += 18
    y += 14
    letters(sc, "встречается", 654, y, "text", 16, col=MUTED)
    y += 16
    for who, ln in uses(term, 4, 276):
        letters(sc, who, 654, y, "text", 16, col=GOLD, jitter=1, seed=len(who))
        fx_line(sc, 654, y + 22, ln)
        y += 56
    # leave; Alt
    UI.button(sc, 12, 470, 300, 520, "chitin")
    letters(sc, "Закрыть", 156, 486, "title", 16, col=INK, align="center")
    key_on(sc, 300, 470, "Esc")
    kw = keycap(sc, 400, 484, "Alt")
    letters(sc, "— подписи под значками", 408 + kw, 485, "text", 16, col=MUTED)
    UI.creature(sc, bug(("wings",), "idle", 0.9, 93), 900, 52)
    UI.cobweb(sc, 2, 448, 28, quad=(1, 1))
    img = sc.image(S)
    UI.WOBBLE[0] = 0.0
    img.save(out("swarm_glossary_screen.png"))
    print("swarm_glossary_screen.png", img.size)


def roles():
    """The rule of the swarm's interface, on one sheet: what a button's colour says, what a cell's rim says."""
    WW_, HH_ = 960, 300
    UI.WOBBLE[0] = 1.3
    HOVER.clear()
    sc = UI.nest(WW_, HH_, 95)
    UI.wing(sc, 0, 0, WW_, 44)
    UI.drips(sc, 60, 900, 44, "#b06818", n=5, seed=23)
    title(sc, "КНОПКИ И ЯЧЕЙКИ", seed=43)
    UI.plate(sc, 12, 52, 948, 292, antennae=False)
    heading(sc, "КНОПКИ", 26, 62, seed=2)
    btns = [("acid", "В БОЙ", "действие роя"), ("chitin", "Назад", "переход"), ("blood", "Съесть", "уничтожить"),
            ("amber", "×2", "включено"), ("dim", "В бой", "недоступно")]
    for i, (kind, t, what) in enumerate(btns):
        x0 = 26 + i * 184
        if kind == "acid":
            act_button(sc, x0, 88, x0 + 172, 130, t)
        else:
            UI.button(sc, x0, 88, x0 + 172, 130, kind)
            letters(sc, t, x0 + 86, 101, "text", 16, col=DARK if kind == "amber" else (PALE if kind == "dim" else INK),
                    outline=kind != "amber", align="center")
        letters(sc, what, x0 + 86, 138, "text", 16, col=MUTED, align="center")
    heading(sc, "ЯЧЕЙКИ", 26, 170, seed=3)
    cells = [("normal", "обычная"), ("hi", "выбрана"), ("hover", "под мышью"), ("new", "новые"), ("eat", "к съедению"),
             ("mut", "мутация"), ("find", "находка")]
    for i, (st, what) in enumerate(cells):
        x0 = 26 + i * 131
        UI.cell(sc, x0, 196, x0 + 121, 250, st)
        letters(sc, what, x0 + 60, 256, "text", 16, col=MUTED, align="center")
    cursor(sc, 26 + 2 * 131 + 70, 222)
    img = sc.image(S)
    UI.WOBBLE[0] = 0.0
    img.save(out("swarm_ui_roles.png"))
    print("swarm_ui_roles.png", img.size)


def hints():
    """The mouse over a glyph, over a trait's icon; the Alt view."""
    brood("tip")
    aftermath("tip")
    evolution("alt")
    evolution("poor")
    camp("confirm")


SCREENS = {"brood": brood, "brood_leaders": lambda: [brood("plain", n) for n in ("Разум улья", "Пожиратель", "Чума")], "camp": camp, "evolution": evolution,
           "camp_leaders": lambda: [camp(None, n) for n in ("Разум улья", "Пожиратель", "Чума")],
           "evolution_leaders": lambda: [evolution(None, n) for n in ("Разум улья", "Пожиратель", "Чума")], "finds": finds, "pools": pools,
           "flocks": flocks, "battle": battle_hud, "aftermath": aftermath, "leader": leaders_pick, "development": lambda: [development(n) for n in ("Матка", "Разум улья", "Пожиратель", "Чума")],
           "card": cards, "field": leaders_field, "mutation": mutation_card, "hover": button_gif,
           "glossary": glossary_screen, "hints": hints, "roles": roles}

if __name__ == "__main__":
    arg = sys.argv[1] if len(sys.argv) > 1 else "all"
    for k, fn in SCREENS.items():
        if arg in ("all", k):
            fn()
