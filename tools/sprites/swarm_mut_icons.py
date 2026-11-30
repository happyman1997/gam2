"""The icons of the swarm's mutations, drawn again to match the bugs on the field (swarm_bugs.py): each shows the part
the mutation grows — the hanging spider, the golden shield, the buds, the scythe, the psi lantern, the glassy wings,
the brain, the crystals, the skull, the horn, the meat on the bone, the spikes, the acid jaws, the leeches, the
spores, the egg-needle, the fly, the blisters, the rusted plate, the puppet cross — in its leader's colours: the
Mother's amber with gold and cream, the Hive Mind's slate with violet light, the Devourer's oxblood with bone and
raw flesh, the Plague's bile olive with toxic green and rust. Soty (Медовые соты) and Восставшие keep the icons they
had; they already read so.

swarm_icons_drawn.atlas() puts these (MUT) over its own icons under the same keys (the atlas keeps its cells).

    python3 tools/sprites/swarm_mut_icons.py   -> out/swicons_mutations.png (each large, and at its size)
"""
import numpy as np
from PIL import Image, ImageDraw
import icons as IC
from swarm_icons_drawn import ell, grid
from icons_drawn import Pix

MUT = {}


def icon(key):
    def reg(f):
        MUT[key] = f
        return f
    return reg

R = IC.ramp
IC.R.update({
    "ch_matka": R("#1e1010", "#462519", "#78461f", "#b07830", "#f4d898"),
    "ch_razum": R("#100f20", "#262648", "#3e4274", "#6068a6", "#c8d4ff"),
    "ch_pozh": R("#1c080c", "#421318", "#702228", "#a43c38", "#f0b0a0"),
    "ch_kuk": R("#121108", "#2e2c14", "#4e4a22", "#7a7434", "#d8d8a0"),
    "gold": R("#4a2a08", "#8a5810", "#cc961e", "#f4d060", "#fff6d0"),
    "cream": R("#4e4236", "#8c7a64", "#c8b696", "#ece0c4", "#fffaf0"),
    "silk": R("#5c5866", "#9a96a6", "#d2d0dc", "#f2f0f8", "#ffffff"),
    "psi": R("#2a0c4c", "#5c20a0", "#9c4ce8", "#d49cff", "#fbeeff"),
    "flesh": R("#46121e", "#84283a", "#c85a66", "#f09a9a", "#ffe0dc"),
    "toxic": R("#142e0e", "#2a661a", "#56b42a", "#a8e854", "#efffc0"),
    "rust2": R("#2a1008", "#5c2610", "#9c4818", "#d4782e", "#f6b866"),
    "glass": R("#2c2c44", "#4a4c6e", "#7a80a8", "#b4bce0", "#eef2ff"),
    "flyglass": R("#2a3428", "#46583e", "#74906a", "#b0c8a4", "#ecf8e4"),
    "mothwing": R("#2a2440", "#463c68", "#6c5c98", "#a08cc8", "#e6dcff"),
    "brain2": R("#341630", "#70345e", "#ae6690", "#dca0c0", "#ffe2f0"),
    "leech": R("#0a0c08", "#161c12", "#26301e", "#3e4e32", "#9cb488"),
    "fungus": R("#3a3428", "#6e6650", "#a8a07c", "#d8d4b0", "#f8f8e4"),
    "bud": R("#4a1e1a", "#8a4034", "#d08260", "#f4bc90", "#fff0dc"),
    "bone2": R("#3a3026", "#7a6a52", "#b4a27e", "#e2d4b0", "#fffaea"),
    "eye": R("#2a0406", "#7a0c0c", "#d42418", "#ff6a3a", "#ffd0a8"),
    "grubhead": R("#140c0a", "#2c1a12", "#4a2e1e", "#6e4a30", "#b08a62"),
})


def poly(pts):
    """A 16×16 mask of a polygon."""
    im = Image.new("L", (16, 16), 0)
    ImageDraw.Draw(im).polygon([(x, y) for x, y in pts], fill=1)
    return np.array(im, bool)


def thick(p, pts, ramp, top=3, under=2):
    """A line two pixels thick: its upper pixels a tone lighter."""
    p.line([(x, y + 1) for x, y in pts], ramp, under)
    p.line(pts, ramp, top)


def legs(p, roots, ramp, foot=15, lv=1):
    for x, y, dx in roots:
        p.line([(x, y), (x + dx, y + 1), (x + dx + (1 if dx > 0 else -1), foot)], ramp, lv)


# ---- the Mother: amber, gold, cream, silk ------------------------------------------------------------------------

@icon("m_spinner")
def spinner():
    """Паутина: a spider hanging on its thread, a white cross on its abdomen."""
    p = Pix()
    p.line([(8, 0), (8, 4)], "silk", 3)
    for (ax, ay), (kx, ky), (fx, fy) in (((6, 7), (3, 5), (2, 8)), ((6, 9), (2, 9), (1, 12)), ((6, 10), (3, 12), (3, 15))):
        p.line([(ax, ay), (kx, ky), (fx, fy)], "ch_matka", 2)
        p.line([(16 - ax, ay), (16 - kx, ky), (16 - fx, fy)], "ch_matka", 2)
    p.fill(ell(8.0, 7.5, 3.4, 3.1), "ch_matka", inner=(3, 2))
    p.fill(ell(8.0, 11.3, 2.0, 1.6), "ch_matka", inner=(3, 2))
    for x, y, lv in ((8, 6, 4), (8, 7, 4), (8, 8, 4), (7, 7, 3), (9, 7, 3)):
        p.px(x, y, "silk", lv)
    p.px(7, 12, "eye", 3)
    p.px(9, 12, "eye", 4)
    return p.done()


@icon("m_guard")
def guard():
    """Стража: a great golden shield over the bug, a bone boss in its middle, the head peeking out in front."""
    p = Pix()
    legs(p, [(4, 12, -1), (8, 13, 0), (11, 12, 1)], "ch_matka")
    p.fill(ell(13.5, 10.5, 1.8, 1.6), "ch_matka", inner=(3, 2))
    p.px(14, 10, "eye", 4)
    p.fill(ell(7.0, 8.0, 6.5, 5.2), "gold", inner=(3, 2))
    p.fill(ell(6.6, 7.6, 3.6, 2.8), "gold", inner=(4, 3), rim=4, shade=2)
    p.disc(6.5, 7.5, 1.4, "bone2")
    return p.done()


@icon("m_bud")
def bud():
    """Почкование: a plump aphid, two pink buds swelling on its back."""
    p = Pix()
    legs(p, [(5, 12, -1), (8, 12, 0), (10, 12, 1)], "ch_matka")
    p.line([(3, 8), (1, 6)], "ch_matka", 3)
    p.fill(ell(7.0, 9.5, 5.0, 3.4), "ch_matka", inner=(3, 2))
    p.fill(ell(12.6, 10.4, 1.8, 1.6), "ch_matka", inner=(3, 2))
    p.px(13, 10, "eye", 4)
    p.disc(5.2, 5.2, 2.3, "bud")
    p.disc(9.6, 5.0, 1.7, "bud")
    p.px(5, 6, "bud", 1)
    p.px(10, 5, "bud", 1)
    return p.done()


@icon("m_nest")
def nest():
    """Подкидыши: a fat pale larva lying curved, ringed, its dark head and bone jaws."""
    p = Pix()
    for i, (x, y) in enumerate(((2.2, 10.6), (4.6, 9.4), (7.2, 9.0), (9.8, 9.4))):
        p.disc(x, y, 2.6, "cream", levels=(4, 3, 2, 2))
        if i:
            for dy in (-2, -1, 0, 1, 2):                       # the seam where this ring overlaps the last
                p.px(round(x - 2.2), round(y + dy), "cream", 1)
    p.disc(12.6, 9.2, 2.1, "grubhead")
    p.px(13, 8, "eye", 4)
    p.line([(14, 10), (15, 11)], "bone2", 4)
    p.line([(14, 8), (15, 7)], "bone2", 3)
    for x in (6, 9):                                          # stubs of legs
        p.px(x, 12, "grubhead", 2)
    return p.done()


@icon("scythes")
def scythes():
    """Серпы: a mantis's raptorial arm — the thigh up, the bone blade hooked down, toothed."""
    p = Pix()
    p.tube(3, 14, 7, 5, 1.3, "ch_matka")
    blade = ell(9.5, 8.5, 5.0, 5.5) & ~ell(7.8, 9.5, 4.0, 5.0) & grid(lambda x, y: x >= 6)
    p.fill(blade, "bone2", inner=(3, 2))
    for x, y in ((12, 9), (11, 11), (13, 7)):
        p.dark(x - 1, y)
    p.px(14, 13, "bone2", 4)
    return p.done()


@icon("m_vivi")
def vivi():
    """Живородящая: a swollen pale sac, a larva curled inside it showing through, dark plates on its top."""
    p = Pix()
    p.fill(ell(8.0, 9.0, 6.4, 5.2), "cream", inner=(3, 2))
    curl = ell(8, 9.5, 3.2, 2.7) & ~ell(8, 9.5, 1.6, 1.3) & ~grid(lambda x, y: x > 8 and y < 9)
    p.fill(curl, "gold", inner=(3, 2), rim=3)
    for x0, x1, y in ((4, 6, 4), (8, 10, 3), (12, 13, 5)):
        p.rect(x0, y, x1, y, "ch_matka", [2])
    return p.done()


# ---- the Hive Mind: slate and violet light ---------------------------------------------------------------------

@icon("m_psi_echo")
def psi_echo():
    """Пси-стрела: a firefly whose abdomen is a lantern of violet light."""
    p = Pix()
    legs(p, [(9, 10, -1), (11, 10, 1)], "ch_razum", foot=14)
    p.fill(ell(9.5, 8.0, 2.6, 2.0), "ch_razum", inner=(3, 2))
    p.fill(ell(12.8, 7.6, 1.6, 1.5), "ch_razum", inner=(3, 2))
    p.px(13, 7, "eye", 4)
    p.line([(12, 6), (14, 3)], "ch_razum", 3)
    p.disc(5.0, 8.5, 3.4, "psi", levels=(4, 4, 3, 2))
    for x, y in ((1, 5), (0, 9), (2, 13), (5, 3)):
        p.px(x, y, "psi", 3)
    return p.done()


@icon("wings")
def wings():
    """Крылья: a wasp's two glassy wings raised over a slim body."""
    p = Pix()
    p.fill(poly([(9, 8), (6, 2), (2, 0), (1, 2), (5, 8)]), "glass", inner=(2, 2), rim=4, shade=1)
    p.fill(poly([(9, 9), (4, 5), (0, 6), (1, 8), (6, 10)]), "glass", inner=(1, 1), rim=3, shade=0)
    p.line([(8, 7), (3, 2)], "glass", 3)
    legs(p, [(9, 12, -1), (11, 12, 1)], "ch_razum")
    p.fill(ell(5.0, 11.0, 4.2, 1.7), "ch_razum", inner=(3, 2))
    for x in (3, 5):
        p.col(x, 10, 12, "ch_razum", [1])
    p.fill(ell(10.2, 10.4, 1.8, 1.6), "ch_razum", inner=(3, 2))
    p.fill(ell(13.0, 10.0, 1.6, 1.5), "ch_razum", inner=(3, 2))
    p.px(13, 9, "eye", 4)
    p.px(0, 12, "bone2", 3)
    return p.done()


@icon("m_psi_whisper")
def psi_whisper():
    """Помутнение: a great brain, its furrow down the middle, violet nodes alight in it."""
    p = Pix()
    p.fill(ell(8.0, 7.0, 6.6, 5.2), "brain2", inner=(3, 2))
    p.line([(2, 7), (5, 6), (8, 6), (11, 6), (14, 8)], "brain2", 0)
    for x, y in ((4, 4), (6, 9), (10, 9), (11, 4), (7, 3)):
        p.px(x, y, "brain2", 1)
    for x, y in ((5, 4), (11, 8), (8, 9), (12, 5)):
        p.px(x, y, "psi", 4)
    p.fill(ell(12.0, 12.6, 2.0, 1.6), "ch_razum", inner=(3, 2))
    p.px(13, 12, "eye", 4)
    return p.done()


@icon("m_psi_gland")
def psi_gland():
    """Пси-щит: violet crystals standing out of a slate dome."""
    p = Pix()
    p.fill(ell(8.0, 13.0, 7.0, 3.5) & grid(lambda x, y: y <= 14), "ch_razum", inner=(3, 2))
    p.fill(poly([(3, 11), (4, 3), (6, 4), (7, 11)]), "psi", inner=(3, 2))
    p.fill(poly([(8, 11), (10, 1), (12, 3), (12, 11)]), "psi", inner=(3, 2))
    p.px(4, 5, "psi", 4)
    p.px(10, 3, "psi", 4)
    for x in (5, 10):
        p.px(x, 13, "psi", 3)
    return p.done()


@icon("m_mirage")
def mirage():
    """Мираж: a moth, and its violet echo a few pixels behind it."""
    p = Pix()
    moth = poly([(5, 7), (13, 8), (12, 12), (3, 12)]) | ell(11.0, 10.0, 3.0, 2.0) | ell(14.0, 9.0, 1.4, 1.3)
    echo = np.roll(np.roll(moth, -3, 1), -2, 0)
    edge = echo & ~(np.roll(echo, 1, 0) & np.roll(echo, -1, 0) & np.roll(echo, 1, 1) & np.roll(echo, -1, 1))
    for y, x in zip(*np.nonzero(edge & ~moth)):
        p.px(x, y, "psi", 3)
    p.fill(poly([(5, 7), (13, 8), (12, 12), (3, 12)]), "mothwing", inner=(3, 2))
    p.fill(ell(11.0, 10.5, 2.6, 1.8), "ch_razum", inner=(3, 2))
    p.fill(ell(14.0, 9.4, 1.4, 1.3), "ch_razum", inner=(3, 2))
    p.px(14, 9, "eye", 4)
    p.px(7, 9, "psi", 4)
    p.px(8, 9, "psi", 2)
    return p.done()


@icon("m_strider")
def strider():
    """Стрекот: a cricket's great hind leg — the thigh a club, the shin down with its spines — and the chirr."""
    p = Pix()
    p.tube(2, 13, 9, 4, 2.0, "ch_razum")
    p.line([(9, 4), (12, 9), (13, 14)], "ch_razum", 3)
    for x, y in ((11, 7), (12, 10), (13, 12)):
        p.px(x + 1, y, "bone2", 3)
    for x, y, lv in ((12, 1, 3), (13, 2, 3), (14, 4, 3), (14, 0, 2), (15, 2, 2)):
        p.px(x, y, "psi", lv)
    return p.done()


@icon("m_psi_last")
def psi_last():
    """Предсмертный крик: a skull in violet light."""
    p = Pix()
    p.fill(ell(8.0, 6.5, 5.4, 4.8), "psi", inner=(3, 2))
    p.rect(5, 10, 11, 12, "psi", [3, 2, 2])
    for x, y in ((5, 7), (6, 7), (5, 6), (10, 7), (11, 7), (11, 6), (8, 9)):
        p.dark(x, y)
    for x in (6, 8, 10):
        p.dark(x, 12)
    p.px(4, 3, "psi", 4)
    return p.done()


# ---- the Devourer: oxblood, bone, raw flesh ----------------------------------------------------------------------

@icon("horn")
def horn():
    """Свора: a rhinoceros beetle, its great bone horn curving up."""
    p = Pix()
    legs(p, [(3, 13, -1), (6, 13, 0), (9, 13, 1)], "ch_pozh")
    p.fill(ell(6.0, 10.0, 5.6, 3.8), "ch_pozh", inner=(3, 2))
    p.line([(3, 7), (8, 9)], "ch_pozh", 1)
    p.fill(ell(11.6, 11.0, 2.2, 2.0), "ch_pozh", inner=(3, 2))
    p.px(12, 11, "eye", 4)
    thick(p, [(12, 9), (13, 6)], "ch_pozh", 3, 2)
    thick(p, [(13, 6), (14, 3), (13, 1)], "bone2", 4, 3)
    return p.done()


@icon("m_table")
def table():
    """Подношение: a hunk of raw meat marbled with fat, a white bone through it."""
    p = Pix()
    p.tube(2, 12, 14, 3, 0.9, "bone2")
    p.disc(1.6, 12.6, 1.5, "bone2")
    p.disc(14.4, 2.4, 1.5, "bone2")
    p.fill(ell(8.0, 8.0, 5.2, 4.2), "flesh", inner=(3, 2))
    for x, y in ((6, 6), (7, 6), (10, 9), (9, 10), (5, 9)):
        p.px(x, y, "cream", 4)
    p.tube(6, 10, 10, 6, 0.8, "bone2")
    return p.done()


@icon("m_bodyguard")
def bodyguard():
    """Телохранители: a row of bone spikes along a red back."""
    p = Pix()
    p.fill(ell(8.0, 13.0, 7.4, 4.0) & grid(lambda x, y: y <= 14), "ch_pozh", inner=(3, 2))
    for x, h in ((4, 6), (8, 8), (12, 6)):
        p.fill(poly([(x - 2, 11), (x, 11 - h), (x + 2, 11)]), "bone2", inner=(3, 2))
    return p.done()


@icon("m_fattened")
def fattened():
    """Откорм: a belly swollen pink and tight, the plates of the back pulled apart on it, a small head."""
    p = Pix()
    legs(p, [(5, 13, -1), (9, 13, 1)], "ch_pozh")
    p.fill(ell(7.0, 8.6, 6.0, 5.2), "flesh", inner=(3, 2))
    for x0, x1, y in ((4, 5, 4), (8, 9, 3), (11, 11, 5)):
        p.rect(x0, y, x1, y, "ch_pozh", [2])
    p.fill(ell(13.4, 10.0, 1.9, 1.7), "ch_pozh", inner=(3, 2))
    p.px(14, 9, "eye", 4)
    return p.done()


@icon("evo_formic")
def formic():
    """Кислотные жвалы: two great mandibles flung open, hooked at the points, acid dripping from them."""
    p = Pix()
    p.fill(ell(2.5, 8.0, 2.8, 3.4), "ch_pozh", inner=(3, 2))
    p.px(3, 6, "eye", 4)
    thick(p, [(4, 6), (8, 3), (12, 1), (14, 3)], "bone2", 4, 2)
    thick(p, [(4, 10), (8, 12), (12, 13), (14, 11)], "bone2", 3, 1)
    for x, y, lv in ((14, 5, 4), (14, 6, 3), (14, 8, 2), (14, 13, 3), (14, 14, 2), (15, 15, 2)):
        p.px(x, y, "toxic", lv)
    return p.done()


@icon("worm")
def worm():
    """Пиявки: two glossy leeches side by side, swollen, an orange stripe down each, the sucker at the front end."""
    p = Pix()
    for y0 in (5, 11):
        p.tube(2, y0 + 1, 13, y0 - 1, 1.9, "leech")
        for x in (4, 7, 10):
            p.px(x, y0 - (x - 2) // 6, "rust2", 3)
        p.disc(13.6, y0 - 1.2, 1.3, "flesh", levels=(3, 3, 2, 1))
    return p.done()


# ---- the Plague: bile olive, toxic green, rust -----------------------------------------------------------------

@icon("m_spores")
def spores():
    """Споры: fungus stalks out of a mound, pale caps shedding green spores."""
    p = Pix()
    p.fill(ell(8.0, 15.5, 7.4, 2.4), "ch_kuk", inner=(3, 2))
    p.col(5, 8, 14, "fungus", [3, 3, 2])
    p.col(11, 6, 14, "fungus", [3, 3, 2])
    p.fill(ell(5.0, 7.6, 3.0, 2.2) & grid(lambda x, y: y <= 8), "toxic", inner=(3, 2))
    p.fill(ell(11.0, 5.4, 3.4, 2.4) & grid(lambda x, y: y <= 6), "toxic", inner=(3, 2))
    for x, y in ((2, 3), (8, 2), (14, 1), (14, 9), (1, 9)):
        p.px(x, y, "toxic", 3)
    return p.done()


@icon("m_parasitoid")
def parasitoid():
    """Паразитоид: a wasp's abdomen in rust bands, its egg-needle reaching down to a green egg."""
    p = Pix()
    p.fill(ell(10.5, 5.0, 4.6, 2.4), "ch_kuk", inner=(3, 2))
    for x in (9, 12):
        p.col(x, 3, 7, "rust2", [3, 2])
    p.line([(6, 6), (4, 9), (3, 12), (2, 13)], "rust2", 3)
    p.disc(2.0, 14.0, 1.4, "toxic")
    return p.done()


@icon("m_call")
def call():
    """Носители: a fly, glassy-winged and red-eyed, and flies about it."""
    p = Pix()
    p.fill(poly([(7, 8), (3, 3), (0, 4), (4, 9)]), "flyglass", inner=(2, 2), rim=4, shade=1)
    legs(p, [(6, 12, -1), (9, 12, 1)], "ch_kuk")
    p.fill(ell(7.0, 10.0, 4.0, 3.0), "ch_kuk", inner=(3, 2))
    p.fill(ell(11.6, 9.4, 2.4, 2.2), "ch_kuk", inner=(3, 2))
    p.disc(12.2, 8.8, 1.5, "eye")
    for x, y in ((2, 13), (14, 2), (9, 1)):
        p.px(x, y, "ch_kuk", 0)
    return p.done()


@icon("m_blister")
def blister():
    """Гниль: toxic green blisters swelling on olive skin."""
    p = Pix()
    p.fill(ell(8.0, 10.0, 7.4, 5.4), "ch_kuk", inner=(3, 2))
    for x, y, r in ((5.0, 8.0, 2.3), (10.5, 7.0, 1.8), (9.0, 12.0, 1.6), (13.0, 11.0, 1.2)):
        p.disc(x, y, r, "toxic")
    return p.done()


@icon("m_mutagen")
def mutagen():
    """Ржа: a rusted iron plate, riveted, flaking through."""
    p = Pix()
    p.fill(poly([(2, 4), (14, 3), (14, 12), (9, 13), (2, 12)]), "rust2", inner=(3, 2))
    for x, y in ((3, 5), (12, 5), (3, 11), (12, 11)):
        p.px(x, y, "rust2", 4)
    for x, y in ((6, 7), (7, 8), (9, 6), (10, 10), (5, 10)):
        p.dark(x, y)
    p.px(8, 14, "rust2", 2)
    p.px(8, 15, "rust2", 1)
    return p.done()


@icon("m_puppet")
def puppet():
    """Кукловод: a cross of bone, strings from it down to a bug dangling."""
    p = Pix()
    p.line([(2, 2), (13, 2)], "bone2", 3)
    p.line([(8, 0), (8, 4)], "bone2", 3)
    p.line([(2, 3), (4, 10)], "silk", 2)
    p.line([(13, 3), (12, 9)], "silk", 2)
    p.line([(8, 5), (8, 9)], "silk", 2)
    legs(p, [(5, 12, -1), (8, 12, 1)], "ch_kuk")
    p.fill(ell(7.0, 11.0, 3.4, 2.0), "ch_kuk", inner=(3, 2))
    p.fill(ell(11.6, 10.4, 1.6, 1.5), "ch_kuk", inner=(3, 2))
    p.px(12, 10, "eye", 4)
    return p.done()


KEYS = ["m_spinner", "m_honey", "m_guard", "m_bud", "m_nest", "scythes", "m_vivi",
        "m_psi_echo", "wings", "m_psi_whisper", "m_psi_gland", "m_mirage", "m_strider", "m_psi_last",
        "horn", "m_table", "m_bodyguard", "m_fattened", "evo_formic", "worm",
        "m_spores", "m_parasitoid", "m_call", "m_blister", "m_mutagen", "m_puppet", "bones"]


if __name__ == "__main__":
    import swarm_icons_drawn as SD
    from paths import out
    SD.NEW.update(MUT)
    K = 5
    sheet = Image.new("RGBA", (7 * (16 * K + 30), 4 * (16 * K + 30)), (40, 34, 48, 255))
    for i, k in enumerate(KEYS):
        im = Image.fromarray(SD.NEW[k](), "RGBA")
        x, y = (i % 7) * (16 * K + 30), (i // 7) * (16 * K + 30)
        sheet.alpha_composite(im.resize((16 * K, 16 * K), Image.NEAREST), (x + 4, y + 4))
        sheet.alpha_composite(im, (x + 16 * K + 8, y + 16 * K - 12))
    sheet.save(out("swicons_mutations.png"))
    print(out("swicons_mutations.png"))
