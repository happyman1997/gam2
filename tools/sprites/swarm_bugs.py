"""The swarm's bugs, drawn flat as pixel art: the plain «Особь», the body each mutation reshapes it into, and each
mutation's organ on another's body (CONCEPT.md, «Рой — масса и мутации»; ART.md, «Рой: особи и мутации»).

A bug is a rig of a few plain shapes — the abdomen, the waist, the thorax, the head — with legs as strokes, posed by
moving its points; every mutation adds its own parts at the rig's anchors. Each shape is shaded as a lit ellipsoid
into a few flat tones of its ramp (no texture, no noise); a part in front cuts a dark seam into what is behind it;
the whole body gets one dark outline, a rim of light along its top, and its eyes last. What makes a bug read on the
dark field: a big clear silhouette, chitin a step lighter than the ground, legs two pixels thick, and each leader's
colour — the Mother's amber with gold, cream and silk, the Hive Mind's slate with violet light, the Devourer's
oxblood with bone and raw flesh, the Plague's bile olive with toxic green and rust.

The first mutation a swarm takes picks the body (a plan: `PLANS[key]`), every next one grows its organ on it
(`ORGANS[key]`); the plan carries its own organ too, so a spider with Паутина first and a beetle with Паутина second
both spin silk. What the game draws is baked by swarm_mutation_parts.py.

    python3 tools/sprites/swarm_bugs.py          -> out/swarm_bugs.png: each leader's bodies, bare and with all
                                                    the leader's other organs, on the field's ground and ×4
    python3 tools/sprites/swarm_bugs.py poses    -> out/swarm_bugs_poses.png: a few bodies in every pose
"""
import math
import numpy as np
from kit import hexc, shift, OUTLINE

W, H = 60, 56
GX, GY = 28, 47                      # the ground point: between the feet


def ramp(*cs):
    return [hexc(c) for c in cs]


# a leader's chitin: [deep shadow, shadow, mid, light, glint]
CHITIN = {
    "base": ramp("#1a1114", "#3a2622", "#62402c", "#93643e", "#d8b88a"),
    "matka": ramp("#1e1010", "#462519", "#78461f", "#b07830", "#f4d898"),
    "razum": ramp("#100f20", "#262648", "#3e4274", "#6068a6", "#c8d4ff"),
    "pozhiratel": ramp("#1c080c", "#421318", "#702228", "#a43c38", "#f0b0a0"),
    "kukushka": ramp("#121108", "#2e2c14", "#4e4a22", "#7a7434", "#d8d8a0"),
}
RIM = {"base": "#d8c8b0", "matka": "#ffe4b0", "razum": "#c8d0ff", "pozhiratel": "#ffc0b0", "kukushka": "#e8f0b0"}
BONE = ramp("#3a3026", "#7a6a52", "#b4a27e", "#e2d4b0", "#fffaea")
EYE = ramp("#2a0406", "#7a0c0c", "#d42418", "#ff6a3a", "#ffd0a8")
PSI = ramp("#2a0c4c", "#5c20a0", "#9c4ce8", "#d49cff", "#fbeeff")
GOLD = ramp("#4a2a08", "#8a5810", "#cc961e", "#f4d060", "#fff6d0")
CREAM = ramp("#4e4236", "#8c7a64", "#c8b696", "#ece0c4", "#fffaf0")
FLESH = ramp("#46121e", "#84283a", "#c85a66", "#f09a9a", "#ffe0dc")
TOXIC = ramp("#142e0e", "#2a661a", "#56b42a", "#a8e854", "#efffc0")
RUST = ramp("#2a1008", "#5c2610", "#9c4818", "#d4782e", "#f6b866")
SILK = ramp("#5c5866", "#9a96a6", "#d2d0dc", "#f2f0f8", "#ffffff")
WINGC = ramp("#2c2c44", "#4a4c6e", "#7a80a8", "#b4bce0", "#eef2ff")
MEAT = ramp("#3a0810", "#701420", "#a82a30", "#d85a50", "#f8a890")
BUD = ramp("#4a1e1a", "#8a4034", "#d08260", "#f4bc90", "#fff0dc")
LEECH = ramp("#0a0c08", "#161c12", "#26301e", "#3e4e32", "#9cb488")
FUNGUS = ramp("#3a3428", "#6e6650", "#a8a07c", "#d8d4b0", "#f8f8e4")

L = np.array([-0.55, -0.80, 0.62])
L = L / np.linalg.norm(L)
YY, XX = np.mgrid[0:H, 0:W] + 0.5


class canvas:
    """`with canvas(w, h, gx, gy):` — draw on a canvas of another size (a leader is far bigger than a bug)."""

    def __init__(self, w, h, gx, gy):
        self.new = (w, h, gx, gy)

    def __enter__(self):
        global W, H, GX, GY, YY, XX
        self.old = (W, H, GX, GY)
        W, H, GX, GY = self.new
        YY, XX = np.mgrid[0:H, 0:W] + 0.5
        return self

    def __exit__(self, *exc):
        global W, H, GX, GY, YY, XX
        W, H, GX, GY = self.old
        YY, XX = np.mgrid[0:H, 0:W] + 0.5


class Pic:
    """The bug being drawn: its colours and what it covers."""

    def __init__(self):
        self.rgb = np.zeros((H, W, 3), np.float32)
        self.a = np.zeros((H, W), bool)

    def put(self, mask, col, seam=0.45):
        """Lay a part over what is drawn: a dark seam on what it covers along its edge, then the part."""
        if not mask.any():
            return
        if seam:
            ring = (shift(mask, 1, 0) | shift(mask, -1, 0) | shift(mask, 0, 1) | shift(mask, 0, -1)) & ~mask & self.a
            self.rgb[ring] *= (1 - seam)
        self.rgb[mask] = col[mask]
        self.a |= mask

    def dot(self, x, y, c):
        x, y = int(math.floor(x)), int(math.floor(y))
        if 0 <= x < W and 0 <= y < H:
            self.rgb[y, x] = c
            self.a[y, x] = True


def tones(I, bands):
    """Lit amount -> ramp index: the bands are where each lighter tone begins."""
    t = np.zeros(I.shape, np.int8)
    for b in bands:
        t += (I >= b)
    return t


def paint(idx, mask, rmp, lift=0):
    col = np.zeros((H, W, 3), np.float32)
    i = np.clip(idx + lift, 0, len(rmp) - 1)
    for k, c in enumerate(rmp):
        col[i == k] = c
    return mask, col


BANDS = (-0.2, 0.28, 0.62, 0.93)


def ell(cx, cy, rx, ry, ang=0.0, bands=BANDS, segs=()):
    """An ellipse lit as an ellipsoid: (mask, tone index); `segs` — where across it a darker seam runs (the
    abdomen's plates), as fractions of its length from the rear (-1) to the front (1)."""
    dx, dy = XX - cx, YY - cy
    c, s = math.cos(ang), math.sin(ang)
    u = (dx * c + dy * s) / rx
    v = (-dx * s + dy * c) / ry
    r2 = u * u + v * v
    mask = r2 <= 1.0
    nz = np.sqrt(np.clip(1 - r2, 0, 1))
    nx, ny = u * c - v * s, u * s + v * c
    I = (nx * L[0] + ny * L[1] + nz * L[2]) / np.sqrt(nx * nx + ny * ny + nz * nz + 1e-9)
    t = tones(I, bands)
    for g in segs:
        # a seam bowed like the plate's edge, a pixel wide
        line = np.abs(u - g - 0.18 * v * v) < (0.55 / rx)
        t[line & mask & (v < 0.85)] -= 1
    return mask, t


def stroke(pts, w=2):
    """A thick polyline as a mask: a w×w brush along it."""
    m = np.zeros((H, W), bool)
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        n = max(int(max(abs(x1 - x0), abs(y1 - y0)) * 3), 1)
        for i in range(n + 1):
            t = i / n
            x, y = x0 + (x1 - x0) * t, y0 + (y1 - y0) * t
            xi, yi = int(math.floor(x - (w - 1) / 2)), int(math.floor(y - (w - 1) / 2))
            m[max(yi, 0):max(yi + w, 0), max(xi, 0):max(xi + w, 0)] = True
    return m


def poly(pts):
    from PIL import Image, ImageDraw
    im = Image.new("1", (W, H), 0)
    ImageDraw.Draw(im).polygon([(x, y) for x, y in pts], fill=1)
    return np.array(im, bool)


def box_tone(mask, base=2):
    """A stroke's tones: its upper edge a tone lighter, its lower edge a tone darker."""
    idx = np.full((H, W), base, np.int8)
    above = shift(mask, 0, 1)
    below = shift(mask, 0, -1)
    idx[mask & ~above] = base + 1
    idx[mask & ~below & above] = base - 1
    return idx


def outline(p, col=OUTLINE, tint=0.25):
    a = p.a
    ring = (shift(a, 1, 0) | shift(a, -1, 0) | shift(a, 0, 1) | shift(a, 0, -1)) & ~a
    neigh = np.zeros_like(p.rgb)
    cnt = np.zeros(a.shape, np.float32)
    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        sa = shift(a, dx, dy)
        sr = np.stack([shift(p.rgb[..., ch], dx, dy) for ch in range(3)], axis=-1)
        neigh += sr * sa[..., None]
        cnt += sa
    neigh /= np.maximum(cnt, 1)[..., None]
    p.rgb[ring] = col * (1 - tint) + neigh[ring] * tint
    p.a |= ring


def rim(p, col, k=0.5):
    """Light just under the top outline and, weaker, the left one: the body lifts off the dark ground."""
    a = p.a
    top = a & ~shift(a, 0, 1)
    under = shift(top, 0, 1) & a & ~top
    left = a & ~shift(a, 1, 0)
    inner = shift(left, 1, 0) & a & ~left & ~under
    c = hexc(col)
    p.rgb[under] = p.rgb[under] * (1 - k) + c * k
    p.rgb[inner] = p.rgb[inner] * (1 - k * 0.4) + c * k * 0.4


# ---- the rig -----------------------------------------------------------------------------------------------------

class Rig:
    """A posed bug: its parts to draw (z, fn), its anchors; plans and organs add to it.

    Anchors every plan sets: gaster (the abdomen: cx, cy, rx, ry, angle), thorax, head (alike), tip (the abdomen's
    rear end), gtop (the abdomen's top), back (the thorax's top), belly (the abdomen's underside), jaw (the front of
    the mouth), eye, hips (where the three legs of a side join), face (+1 facing right)."""

    def __init__(self, leader, pose, v):
        self.leader, self.pose, self.v = leader, pose, v
        self.ch = CHITIN[leader]
        self.items = []
        self.post = []                   # (fn(p, body_mask)) after the body is drawn, before its outline
        self.walk = int(pose[-1]) if pose.startswith("walk") else None
        self.attack = pose == "attack"
        self.dead = pose == "dead"          # drawn standing with its legs curled in, then turned over
        # integer moves only: a body never changes its pixels between frames, it moves them
        self.dx = 3 if self.attack else 0
        self.bob = -1 if self.walk == 1 else 0

    def add(self, z, fn):
        self.items.append((z, fn))

    def blob(self, z, cx, cy, rx, ry, ang=0.0, rmp=None, lift=0, seam=0.45, bands=BANDS, segs=()):
        rmp = rmp or self.ch

        def draw(p):
            m, i = ell(cx, cy, rx, ry, ang, bands, segs)
            p.put(*paint(i, m, rmp, lift), seam=seam)
        self.add(z, draw)

    def line(self, z, pts, w=2, rmp=None, base=2, seam=0.45):
        rmp = rmp or self.ch

        def draw(p):
            m = stroke(pts, w)
            p.put(*paint(box_tone(m, base), m, rmp), seam=seam)
        self.add(z, draw)

    def shape(self, z, pts, rmp=None, base=2, seam=0.45, lit=True):
        """A flat polygon (a blade, a plate), lit along its top edge."""
        rmp = rmp or self.ch

        def draw(p):
            m = poly(pts)
            p.put(*paint(box_tone(m, base) if lit else np.full((H, W), base, np.int8), m, rmp), seam=seam)
        self.add(z, draw)

    def dots(self, z, pts):
        """Single pixels: [(x, y, colour)…]."""
        def draw(p):
            for x, y, c in pts:
                p.dot(x, y, c)
        self.add(z, draw)

    def leg(self, z, hip, knee, foot, near=True, w=(2, 1), rmp=None, lift=False):
        """A leg: the thigh from the hip out to the knee, the shin down to the foot; a lifted one (walking) swings
        its foot forward and off the ground."""
        (hx, hy), (kx, ky), (fx, fy) = hip, knee, foot
        if self.dead:
            # curled in under the body: a short bent stub (it will point up once the body is turned over)
            side = 1 if kx >= hx else -1
            kx, ky = hx + side * min(abs(kx - hx), 2.5), hy + 2.5
            fx, fy = kx - side * 1.0, ky + 2.0
            lift = False
        if lift:
            fx, fy = fx + 2, fy - 2
            kx, ky = kx + 1, ky - 1
        base = 2 if near else 1
        rmp = rmp or self.ch
        self.line(z, [(hx, hy), (kx, ky)], w[0], rmp, base)
        self.line(z + 0.1, [(kx, ky), (fx, fy)], w[1], rmp, base, seam=0.0)

    def draw(self):
        p = Pic()
        for _, fn in sorted(self.items, key=lambda t: t[0]):
            fn(p)
        body = p.a.copy()
        for fn in self.post:
            fn(p, body)
        return p


def lifts(r, k):
    """Whether leg k lifts this frame (near side 0 front, 1 mid, 2 hind; far side 3..5): two tripods take turns."""
    if r.walk is None:
        return False
    a = k in (0, 2, 4)
    return a if r.walk == 0 else not a


def legs(r, knees, feet, w=(2, 1), far=True, near=True, skip=(), rmp=None, raise_front=False):
    """Three pairs of legs from r.hips: `knees` — each knee's offset from its hip, `feet` — each foot's x offset
    (the feet stand on the ground). The far side's legs stand a little higher, behind the body, a tone darker."""
    G = GY
    for k, ((hx, hy), (kx, ky), fdx) in enumerate(zip(r.hips, knees, feet)):
        if k in skip:
            continue
        knee = (hx + kx, hy + ky)
        foot = (hx + fdx, G)
        if raise_front and k == 0:
            knee = (hx + kx + 1, hy + ky - 3)
            foot = (hx + fdx + 2, G - 7)
        if near:
            r.leg(50, (hx, hy), knee, foot, near=True, w=w, rmp=rmp, lift=lifts(r, k) and not (raise_front and k == 0))
        if far:
            r.leg(8, (hx + 1, hy - 1), (knee[0] + 2, knee[1] - 2), (foot[0] + 3, G - 3 if foot[1] == G else foot[1] - 3),
                  near=False, w=w, rmp=rmp, lift=lifts(r, k + 3))


def eye(r, x, y, big=False, rmp=EYE):
    """The swarm's red eyes: a lit cluster, a glint in the front one; big — a compound eye."""
    if big:
        r.blob(92, x, y, 1.9, 1.7, 0.0, rmp, seam=0.0, bands=(-0.6, -0.1, 0.45, 0.85))
        return
    xi, yi = int(math.floor(x)), int(math.floor(y))
    r.dots(92, [(xi, yi, rmp[2]), (xi + 1, yi, rmp[4]), (xi, yi + 1, rmp[1]), (xi + 1, yi + 1, rmp[2]), (xi - 1, yi + 1, rmp[1])])


def feelers(r, kind="elbow", rmp=None, length=1.0):
    """Antennae from the top of the head: elbowed (an ant's), long whips, feathers, or short bristles."""
    hx, hy, hrx, hry, _ = r.head
    bx, by = hx + hrx * 0.35, hy - hry * 0.8
    sw = {0: 1, 1: -1}.get(r.walk, 0)
    rmp = rmp or r.ch
    L_ = length
    if kind == "elbow":
        r.line(56, [(bx, by), (bx + 1, by - 4 * L_), (bx + 5 * L_ + sw, by - 5.5 * L_)], 1, rmp, 3, seam=0.0)
        r.line(12, [(bx - 2, by + 0.5), (bx - 2, by - 3.5 * L_), (bx + 2 * L_ - sw, by - 6 * L_)], 1, rmp, 2, seam=0.0)
    elif kind == "whip":
        r.line(56, [(bx, by), (bx + 3, by - 5 * L_), (bx + 9 * L_ + sw, by - 7 * L_), (bx + 14 * L_, by - 5 * L_)], 1, rmp, 3, seam=0.0)
        r.line(12, [(bx - 2, by), (bx - 1, by - 6 * L_), (bx + 5 * L_ - sw, by - 9 * L_), (bx + 10 * L_, by - 9 * L_)], 1, rmp, 2, seam=0.0)
    elif kind == "feather":
        for zz, ox, base in ((56, 0, 3), (12, -2, 2)):
            pts = [(bx + ox, by), (bx + ox + 2, by - 4), (bx + ox + 5 + sw, by - 6)]
            r.line(zz, pts, 1, rmp, base, seam=0.0)
            r.dots(zz + 0.5, [(bx + ox + 2 + i, by - 4 - i * 0.5 - 1, rmp[base]) for i in range(1, 4)]
                   + [(bx + ox + 3 + i, by - 3 - i * 0.5 + 1, rmp[base - 1]) for i in range(0, 3)])
    elif kind == "short":
        r.line(56, [(bx, by), (bx + 2, by - 2.5), (bx + 4, by - 3)], 1, rmp, 3, seam=0.0)


def jaws(r, kind="ant", rmp=BONE):
    """Mandibles at r.jaw, open in the attack."""
    jx, jy = r.jaw
    o = 2 if r.attack else 0
    if kind == "ant":
        r.line(46, [(jx - 1, jy - 1 - o * 0.5), (jx + 2, jy - 1 - o), (jx + 3.5, jy + 1 - o)], 1, rmp, 2)
        r.line(44, [(jx - 1, jy + 1), (jx + 2, jy + 1.5 + o * 0.5), (jx + 2.5, jy + 3 + o * 0.5)], 1, rmp, 1)
    elif kind == "big":
        r.line(46, [(jx - 1, jy - 1 - o * 0.5), (jx + 3, jy - 2 - o), (jx + 5, jy + 0.5 - o)], 2, rmp, 2)
        r.line(44, [(jx - 1, jy + 1), (jx + 3, jy + 2 + o * 0.5), (jx + 4, jy + 4 + o * 0.5)], 1, rmp, 1)
    elif kind == "fangs":
        r.line(46, [(jx, jy - 0.5), (jx + 1.5, jy + 1 + o * 0.3), (jx + 1, jy + 3 + o)], 2, rmp, 2)
        r.line(44, [(jx - 1.5, jy), (jx - 0.5, jy + 2), (jx - 1, jy + 3.5 + o)], 1, rmp, 1)


def menace_eyes(r):
    hx, hy, hrx, hry, _ = r.head
    eye(r, hx + hrx * 0.25, hy - hry * 0.3)


# ---- body plans ---------------------------------------------------------------------------------------------------

def ant(r, gaster=(6.6, 5.0), gang=-0.25, grmp=None, glift=0, gsegs=(-0.15, 0.3), head=(4.4, 3.8), hrmp=None,
        thorax=(4.2, 2.9), jaw="ant", feel="elbow", legw=(2, 1), knees=None, feet=None, eyes=True, waist=True,
        gx=None, gy=None, tdx=0.0, hdx=0.0, hdy=0.0):
    """The plain bug and everything built like it: a big drooping abdomen, a waist, a short thorax, a round head with
    mandibles, three pairs of legs splayed under it."""
    a = r.attack
    dx, bob = r.dx, r.bob
    gx = (15.5 if gx is None else gx) + (1 if a else 0)
    gy = (34.0 if gy is None else gy) + bob - (1 if a else 0)
    gang = gang - (0.25 if a else 0.0)
    grx, gry = gaster
    tx, ty = 26.5 + dx + tdx, 33.2 + bob
    hx, hy = 33.2 + dx + (1 if a else 0) + hdx, 31.0 + bob + (2 if a else 0) + hdy
    r.gaster = (gx, gy, grx, gry, gang)
    r.thorax = (tx, ty, thorax[0], thorax[1], -0.35)
    r.head = (hx, hy, head[0], head[1], 0.1)
    c, s = math.cos(gang), math.sin(gang)
    r.tip = (gx - grx * c, gy - grx * s)
    r.gtop = (gx + 0.5, gy - gry + 0.5)
    r.belly = (gx + 0.5, gy + gry - 0.5)
    r.back = (tx - 0.5, ty - thorax[1] + 0.5)
    r.jaw = (hx + head[0] - 0.5, hy + 1.2)
    r.hips = [(tx + 1.8, ty + 2.0), (tx, ty + 2.5), (tx - 1.8, ty + 2.3)]
    r.blob(20, gx, gy, grx, gry, gang, grmp, lift=glift, segs=gsegs)
    if waist:
        wx = (gx + grx * c * 0.85 + tx - thorax[0] * 0.9) / 2
        r.blob(26, wx, ty + 0.8, 1.6, 1.6, 0.0, lift=-1)
    r.blob(30, tx, ty, thorax[0], thorax[1], -0.35)
    r.blob(40, hx, hy, head[0], head[1], 0.1, hrmp)
    if jaw:
        jaws(r, jaw)
    if feel:
        feelers(r, feel)
    knees = knees or [(3.8, 0.2), (0.4, 2.4), (-3.8, 1.0)]
    feet = feet or [6.5, -1.8, -8.5]
    legs(r, knees, feet, legw, raise_front=a)
    if eyes:
        menace_eyes(r)


def beetle(r, shell=(9.0, 6.2), srmp=None, slift=0, pron=(3.6, 3.2), head=(3.0, 2.6), jaw="ant", feel="short",
           seam_line=True, sy=None):
    """A beetle: one big domed shell (the wing cases, split by a seam along the top), a shield in front of it and a
    small head low in front; short legs under the shell."""
    a = r.attack
    dx, bob = r.dx, r.bob
    sx, sy = 19.0 + dx, (35.5 if sy is None else sy) + bob
    px, py = 29.0 + dx, 36.0 + bob + (1 if a else 0)
    hx, hy = 33.0 + dx, 37.5 + bob + (2 if a else 0)
    r.gaster = (sx, sy, shell[0], shell[1], -0.08)
    r.thorax = (px, py, pron[0], pron[1], 0.2)
    r.head = (hx, hy, head[0], head[1], 0.1)
    r.tip = (sx - shell[0] + 1, sy + 1)
    r.gtop = (sx - 1, sy - shell[1] + 0.5)
    r.belly = (sx, sy + shell[1] - 1)
    r.back = (px - 0.5, py - pron[1] + 0.5)
    r.jaw = (hx + head[0] - 0.5, hy + 0.8)
    r.hips = [(px + 1, sy + 4), (sx + 4, sy + 4.5), (sx - 2, sy + 4.5)]
    r.blob(20, sx, sy, shell[0], shell[1], -0.08, srmp, lift=slift)
    if seam_line:
        def seam(p, sx=sx, sy=sy, rx=shell[0], ry=shell[1]):
            for i in range(int(rx * 1.5)):
                x = sx + rx * 0.55 - i
                y = sy - ry + 1.5 + (i / (rx * 1.5)) ** 2 * ry * 0.9
                if p.a[int(y), int(x)]:
                    p.rgb[int(y), int(x)] *= 0.6
        r.add(21, seam)
    r.blob(32, px, py, pron[0], pron[1], 0.2, srmp, lift=slift)
    r.blob(40, hx, hy, head[0], head[1], 0.1)
    if jaw:
        jaws(r, jaw)
    if feel:
        feelers(r, feel)
    legs(r, [(2.5, 1.0), (0.5, 1.8), (-2.5, 1.0)], [4.5, -0.5, -4.0], (2, 2))
    eye(r, hx + 0.5, hy - 1)


def flyer(r, abd=(7.0, 3.6), arm=None, alift=0, aang=-0.18, segs=(-0.3, 0.05, 0.4), thorax=(3.8, 3.4), head=(3.0, 3.0),
          waist=True, feel="elbow", jaw="ant", big_eyes=False, hover=0, legw=(1, 1)):
    """A flying bug: a long abdomen behind a round thorax (wings go on the thorax), a head with mandibles; long thin
    legs hanging. `hover` lifts it off the ground (the legs reach down)."""
    a = r.attack
    if r.dead:
        hover = 0
    dx, bob = r.dx, r.bob - hover
    tx, ty = 25.5 + dx, 32.0 + bob
    ax, ay = tx - thorax[0] - abd[0] + (1.5 if not waist else 0.0), ty + 1.2 - (2 if a else 0)
    aang2 = aang + (0.5 if a else 0.0)       # the attack: the abdomen swings under, the sting forward
    hx, hy = tx + thorax[0] + head[0] - 0.5, ty - 0.5 + (1 if a else 0)
    r.gaster = (ax, ay, abd[0], abd[1], aang2)
    r.thorax = (tx, ty, thorax[0], thorax[1], 0.0)
    r.head = (hx, hy, head[0], head[1], 0.1)
    c, s = math.cos(aang2), math.sin(aang2)
    r.tip = (ax - abd[0] * c, ay - abd[0] * s)
    r.gtop = (ax + 0.5, ay - abd[1] + 0.5)
    r.belly = (ax, ay + abd[1] - 0.5)
    r.back = (tx - 0.5, ty - thorax[1] + 0.5)
    r.jaw = (hx + head[0] - 0.5, hy + 1)
    r.hips = [(tx + 1.5, ty + 2.5), (tx, ty + 3), (tx - 1.5, ty + 2.8)]
    r.blob(20, ax, ay, abd[0], abd[1], aang2, arm, lift=alift, segs=segs)
    if waist:
        r.blob(26, ax + abd[0] * c + 0.5, ay + abd[0] * s * 0.5, 1.3, 1.3, 0.0, lift=-1)
    r.blob(30, tx, ty, thorax[0], thorax[1], 0.0)
    r.blob(40, hx, hy, head[0], head[1], 0.1)
    if jaw:
        jaws(r, jaw)
    if feel:
        feelers(r, feel)
    if hover:
        # dangling: the knees bent, the feet hanging under the body
        for k, (hx_, hy_) in enumerate(r.hips):
            r.leg(50, (hx_, hy_), (hx_ + (2, 0, -2)[k], hy_ + 3), (hx_ + (3, -1, -4)[k], hy_ + 6 + (k == 1)), True, legw)
            r.leg(8, (hx_ + 1, hy_ - 1), (hx_ + (3, 1, -1)[k], hy_ + 2), (hx_ + (4, 0, -3)[k], hy_ + 5), False, legw)
    else:
        legs(r, [(3.0, 1.0), (0.5, 3.0), (-3.5, 1.5)], [6.0, -1.0, -8.0], legw)
    if big_eyes:
        eye(r, hx + 0.8, hy - 0.6, big=True)
    else:
        eye(r, hx + 0.6, hy - 1)


def wings_pair(r, kind="wasp", rmp=WINGC, z_far=6, z_near=62):
    """A pair of wings on the thorax: the far one behind the body, the near one over it; they beat (up, then down)
    in the walk and stretch back in the attack."""
    bx, by = r.back
    up = {0: -2, 1: 1}.get(r.walk, 0) - (1 if r.attack else 0)
    if kind == "wasp":          # long, narrow, raised up and back
        tipx, tipy = bx - 13, by - 10 + up
        near = [(bx, by + 1), (bx - 4, by - 6 + up), (tipx, tipy), (tipx + 2, tipy + 3), (bx - 7, by + 0)]
        far = [(x + 3, y - 2) for x, y in near]
    elif kind == "fly":         # short and broad, spread back and out from the back
        tipx, tipy = bx - 11, by - 5 + up
        near = [(bx + 1, by + 1), (bx - 3, by - 4 + up), (tipx, tipy), (tipx - 1, tipy + 3), (bx - 4, by + 2)]
        far = [(x + 3, y - 3) for x, y in near]
    elif kind == "tent":        # folded over the back like a roof (cicada, moth)
        near = [(bx + 2, by), (bx - 6, by - 3 + up * 0.5), (bx - 16, by + 1), (bx - 15, by + 5), (bx - 4, by + 4)]
        far = [(x + 1, y - 2) for x, y in near]
    for pts, z, base in ((far, z_far, 1), (near, z_near, 2)):
        def draw(p, pts=pts, base=base):
            m = poly(pts)
            col = np.zeros((H, W, 3), np.float32)
            # a membrane: one flat tone, its edge a tone lighter, a vein from the root to the tip a tone darker
            idx = np.full((H, W), base, np.int8)
            edge = m & ~(shift(m, 1, 0) & shift(m, -1, 0) & shift(m, 0, 1) & shift(m, 0, -1))
            idx[edge] = base + 2
            (x0, y0), (x1, y1) = pts[0], pts[2]
            vein = stroke([(x0 - 1, y0 - 1), ((x0 + x1) / 2, (y0 + y1) / 2 + 0.5), (x1 + 1, y1 + 1)], 1) & m & ~edge
            idx[vein] = base + 1
            i = np.clip(idx, 0, 4)
            for k, c in enumerate(rmp):
                col[i == k] = c
            p.put(m, col, seam=0.3)
        r.add(z, draw)


def spider(r, abd=(7.6, 6.6), arm=None, alift=0):
    """A spider: a small head-and-chest in front, a big round abdomen behind and above it, eight legs with their
    knees high over the body, fangs."""
    a = r.attack
    dx, bob = r.dx, r.bob
    ax, ay = 17.0 + (1 if a else 0), 31.5 + bob - (1 if a else 0)
    cx, cy = 27.5 + dx, 35.0 + bob - (2 if a else 0)
    r.gaster = (ax, ay, abd[0], abd[1], -0.15)
    r.thorax = (cx, cy, 4.6, 3.4, -0.1)
    r.head = (cx + 3.2, cy - 0.8, 3.0, 2.8, 0.0)
    r.tip = (ax - abd[0] + 1.5, ay + 2)
    r.gtop = (ax + 0.5, ay - abd[1] + 0.5)
    r.belly = (ax + 1, ay + abd[1] - 0.5)
    r.back = (cx - 0.5, cy - 3)
    r.jaw = (cx + 5.5, cy + 0.5)
    r.hips = [(cx + 2, cy + 1.5), (cx + 0.5, cy + 2), (cx - 1, cy + 2), (cx - 2.5, cy + 1.5)]
    r.blob(20, ax, ay, abd[0], abd[1], -0.15, arm, lift=alift)
    r.blob(30, cx, cy, 4.6, 3.4, -0.1)
    jaws(r, "fangs")
    # eight legs: each knee high above the body, the foot far out
    spec = [((5, -6), 10), ((2.5, -7), 4), ((-2.5, -7), -5), ((-5, -5.5), -11)]
    for k, ((h_x, h_y), ((kx, ky), fdx)) in enumerate(zip(r.hips, spec)):
        lift_n = r.walk is not None and (k % 2 == r.walk)
        knee, foot = (h_x + kx, h_y + ky), (h_x + fdx, GY)
        if a and k == 0:
            knee, foot = (h_x + 4, h_y - 9), (h_x + 9, h_y - 6)     # the front legs raised to seize
        r.leg(50, (h_x, h_y), knee, foot, True, (2, 1), lift=lift_n and not (a and k == 0))
        r.leg(8, (h_x + 1, h_y - 1), (knee[0] + 2, knee[1] - 1), (foot[0] + 3, foot[1] - 3), False, (2, 1),
              lift=r.walk is not None and not lift_n)
    # a row of eyes on the front of the head
    hx, hy = cx + 3.5, cy - 2
    r.dots(92, [(hx, hy, EYE[3]), (hx + 1, hy, EYE[4]), (hx + 2, hy + 1, EYE[2]), (hx - 1, hy + 1, EYE[1]), (hx + 1, hy + 1, EYE[2])])


def mantis(r, arms=True):
    """A mantis: a long chest raised up, a small triangular head with big eyes on top, the forelegs folded into
    scythes (or raised empty), a long abdomen low behind, four walking legs."""
    a = r.attack
    dx, bob = r.dx, r.bob
    ax, ay = 15.0, 37.5 + bob
    tx, ty = 26.5 + dx * 0.5, 32.0 + bob
    nx, ny = 30.0 + dx, 26.0 + bob + (2 if a else 0)
    r.gaster = (ax, ay, 8.0, 3.4, -0.12)
    r.thorax = (tx, ty, 3.2, 2.4, 0.0)
    r.head = (nx + 1.5, ny - 2.0, 2.8, 2.4, 0.3)
    r.tip = (ax - 8, ay + 1)
    r.gtop = (ax + 1, ay - 3)
    r.belly = (ax, ay + 3)
    r.back = (tx - 1, ty - 2)
    r.jaw = (nx + 3.5, ny - 1)
    r.hips = [(tx + 1.5, ty + 1.5), (tx - 0.5, ty + 2.0), (tx - 3, ty + 3.0)]
    r.blob(20, ax, ay, 8.0, 3.4, -0.12, segs=(-0.4, -0.05, 0.3))
    r.blob(30, tx, ty, 3.2, 2.4, 0.0)
    r.line(32, [(tx + 1.5, ty - 1), (nx, ny)], 2)                 # the long neck of the chest
    hx, hy = nx + 1.5, ny - 2.0
    r.shape(40, [(hx - 2.5, hy - 2), (hx + 3, hy - 2.5), (hx + 2.5, hy + 1), (hx + 0.5, hy + 3), (hx - 2, hy + 1)], base=2)
    eye(r, hx + 1.5, hy - 1.5, big=True)
    feelers(r, "whip", length=0.8)
    # four walking legs
    for k, ((h_x, h_y), (kx, ky), fdx) in enumerate(zip(r.hips[1:], [(1.0, 3.5), (-4.0, 1.5)], [1.0, -9.0])):
        r.leg(50, (h_x, h_y), (h_x + kx, h_y + ky), (h_x + fdx, GY), True, (2, 1), lift=lifts(r, k + 1))
        r.leg(8, (h_x + 1, h_y - 1), (h_x + kx + 2, h_y + ky - 1), (h_x + fdx + 3, GY - 3), False, (2, 1), lift=lifts(r, k + 4))
    if arms:
        scythes(r, BONE, base=True)


def scythes(r, rmp=BONE, base=False):
    """Raptorial forelegs: a thick thigh from the front of the chest and a long curved blade with teeth; folded
    under the chin, thrust forward to the target in the attack."""
    tx, ty, trx, _, _ = r.thorax
    sx, sy = tx + trx - 0.5, ty - 0.5
    if base:                                  # a mantis's arms hang from its neck
        hx, hy, _, _, _ = r.head
        sx, sy = hx - 2, hy + 4
    if r.attack:                              # thrust out low and forward, under the head
        knee = (sx + 7, sy - 1.5)
        tip = (sx + 15, sy + 3)
    else:                                     # folded low before the chest, under the head
        knee = (sx + 4.5, sy - 3)
        tip = (sx + 6, sy + 6)
    for z, off, b in ((14, (1.5, -1), 1), (58, (0, 0), 2)):
        ox, oy = off
        r.line(z, [(sx + ox, sy + oy), (knee[0] + ox, knee[1] + oy)], 2, r.ch, b + 1)
        r.line(z + 0.2, [(knee[0] + ox, knee[1] + oy), ((knee[0] + tip[0]) / 2 + ox + 1.5, (knee[1] + tip[1]) / 2 + oy), (tip[0] + ox, tip[1] + oy)], 2, rmp, b + 1)
        r.dots(z + 0.3, [((knee[0] + tip[0]) / 2 + ox + 1.5 - 1, (knee[1] + tip[1]) / 2 + oy + 1.5, rmp[4]),
                         (tip[0] + ox - 1, tip[1] + oy - 1, rmp[4])])


def isopod(r, rmp=None, glow=None):
    """A woodlouse: a long low dome of overlapping plates, their edges bowed across it, a fringe of short legs
    under its rim, short feelers."""
    a = r.attack
    dx, bob = r.dx, r.bob
    cx, cy = 20.5 + dx, 37.5 + bob
    rx, ry = 10.5, 5.6
    r.gaster = (cx, cy, rx, ry, -0.04)
    r.thorax = (cx + 6, cy, 4, 4, 0)
    r.head = (cx + rx + 0.5, cy + 2 + (1 if a else 0), 2.6, 2.2, 0.0)
    r.tip = (cx - rx, cy + 1.5)
    r.gtop = (cx - 2, cy - ry + 0.5)
    r.belly = (cx, cy + ry - 1)
    r.back = (cx + 5, cy - ry + 1.5)
    r.jaw = (cx + rx + 2.5, cy + 3)
    r.hips = [(cx + 6, cy + 3.5), (cx, cy + 4), (cx - 6, cy + 3.5)]
    for k in range(5):                                                   # the short legs, peeking under the rim
        x = cx - 7 + k * 3.5
        up = r.walk is not None and (k % 2 == r.walk)
        r.line(10, [(x, cy + 3), (x + 1.5 + up, GY - up)], 1, r.ch, 2)
    segs = (-0.6, -0.36, -0.12, 0.12, 0.36, 0.6)
    r.blob(20, cx, cy, rx, ry, -0.04, rmp, segs=segs, bands=(-0.3, 0.15, 0.5, 0.88))
    if glow is not None:                                                  # a light in the seams between the plates
        def seamglow(p, cx=cx, cy=cy, rx=rx, ry=ry):
            for g in segs:
                for yy in range(int(cy - ry + 2), int(cy + 2)):
                    v = (yy + 0.5 - cy) / ry
                    xx = int(cx + rx * (g + 0.18 * v * v))
                    if 0 <= xx < W and p.a[yy, xx]:
                        p.rgb[yy, xx] = glow[3 if v < -0.4 else 2]
        r.add(21, seamglow)
    hx, hy = r.head[0], r.head[1]
    r.blob(40, hx, hy, 2.6, 2.2, 0.0)
    feelers(r, "short")
    jaws(r, "ant")
    eye(r, hx + 0.5, hy - 1)


def cricket(r, rmp=None, mole=False):
    """A cricket: a long body, wings folded flat over the back, long whips of feelers, and the hind legs — a huge
    thigh angled up over the body, the shin back down to the ground; a mole cricket instead has a velvet body low on
    the ground and broad toothed shovels for forelegs."""
    a = r.attack
    dx, bob = r.dx, r.bob
    ax, ay = 17.0, 36.5 + bob - (1 if a else 0)
    tx, ty = 26.5 + dx, 35.0 + bob
    hx, hy = 32.0 + dx, 34.0 + bob + (1 if a else 0)
    r.gaster = (ax, ay, 7.5, 4.0, -0.1)
    r.thorax = (tx, ty, 4.0, 3.6, 0.0)
    r.head = (hx, hy, 3.2, 3.2, 0.0)
    r.tip = (ax - 7.5, ay + 1)
    r.gtop = (ax + 1, ay - 3.5)
    r.belly = (ax, ay + 3.5)
    r.back = (tx - 1, ty - 3)
    r.jaw = (hx + 3, hy + 1)
    r.hips = [(tx + 2, ty + 3), (tx, ty + 3.5), (tx - 3, ty + 2)]
    r.blob(20, ax, ay, 7.5, 4.0, -0.1, rmp, segs=(-0.4, 0.0, 0.4))
    r.blob(30, tx, ty, 4.0, 3.6, 0.0, rmp)
    r.blob(40, hx, hy, 3.2, 3.2, 0.0)
    jaws(r, "ant")
    if mole:
        feelers(r, "short")
        legs(r, [(1, 2), (-3.5, 1.5)][:0] + [(3.0, 1.0), (0.5, 2.5), (-3.5, 1.5)], [5.0, -1.0, -7.0], (2, 1), skip=(0,))
        shovels(r)
    else:
        feelers(r, "whip")
        legs(r, [(3.0, 1.0), (0.5, 2.5), (-3.5, 1.5)], [5.0, -1.0, -7.0], (2, 1), skip=(2,))
        jump_legs(r)
    eye(r, hx + 0.5, hy - 1.2)


def jump_legs(r, rmp=None, ridges=False):
    """A cricket's hind legs: a thick club of a thigh up over the abdomen, the shin back down, toothed; in the
    attack (the leap) they kick out straight behind. `ridges` — the Hive Mind's chirr: violet ridges on the near
    thigh."""
    rmp = rmp or r.ch
    hx, hy = r.hips[2] if len(r.hips) > 2 else r.hips[-1]
    hx, hy = hx - 1, hy - 1
    if r.attack:                              # the kick: back and down, low under the tail
        knee, foot = (hx - 6, hy + 3), (hx - 14, GY)
    else:
        knee, foot = (hx - 10, hy - 9), (hx - 13, GY)
    for z, off, b in ((9, (2, -2), 1), (54, (0, 0), 2)):
        ox, oy = off
        r.blob(z, (hx + knee[0]) / 2 + ox, (hy + knee[1]) / 2 + oy, 6.0, 2.2,
               math.atan2(knee[1] - hy, knee[0] - hx), rmp, lift=b - 2)
        r.line(z + 0.2, [(knee[0] + ox, knee[1] + oy), (foot[0] + ox, foot[1] + oy)], 1, rmp, b + 1, seam=0.0)
        r.dots(z + 0.3, [(knee[0] + ox + (foot[0] - knee[0]) * t, knee[1] + oy + (foot[1] - knee[1]) * t - 1, BONE[3])
                         for t in (0.3, 0.6)])
        if ridges and b == 2:
            r.dots(TOP, [(hx + (knee[0] - hx) * t + ox, hy + (knee[1] - hy) * t + oy - 1 + d_, PSI[4 if d_ == 0 else 2])
                         for t in (0.25, 0.42, 0.59, 0.76) for d_ in (0, 1)])


def shovels(r):
    """A mole cricket's forelegs: broad shovels with three teeth, held before the head; dug in in the attack."""
    hx, hy, _, _, _ = r.head
    sx, sy = hx, hy + 3
    tilt = 2 if r.attack else 0
    for z, off, b in ((14, (1.5, -1), 1), (57, (0, 0), 2)):
        ox, oy = off
        pts = [(sx + ox, sy + oy - 1), (sx + 5 + ox, sy + 1 + oy + tilt), (sx + 6 + ox, sy + 4 + oy + tilt), (sx + 1 + ox, sy + 4 + oy)]
        r.shape(z, pts, r.ch, base=b + 1)
        r.dots(z + 0.1, [(sx + 6 + ox + 0.5, sy + 2 + oy + tilt + k * 1.2, BONE[3 if b == 2 else 2]) for k in range(3)])


def aphid(r):
    """An aphid: a soft pear of a body, its broad end behind, a small head with a beak, two tubes on its rump, long
    thin legs."""
    a = r.attack
    dx, bob = r.dx, r.bob
    ax, ay = 19.0 + dx * 0.5, 36.0 + bob
    hx, hy = 30.5 + dx, 36.0 + bob + (1 if a else 0)
    r.gaster = (ax, ay, 9.0, 6.2, -0.05)
    r.thorax = (ax + 6, ay + 0.5, 4.0, 4.0, 0.0)
    r.head = (hx, hy, 2.8, 2.6, 0.0)
    r.tip = (ax - 9, ay + 1)
    r.gtop = (ax - 1, ay - 6)
    r.belly = (ax, ay + 5.5)
    r.back = (ax + 5, ay - 4.5)
    r.jaw = (hx + 2.5, hy + 1.5)
    r.hips = [(ax + 6, ay + 4.5), (ax + 2, ay + 5.5), (ax - 2.5, ay + 5.5)]
    r.blob(20, ax, ay, 9.0, 6.2, -0.05, segs=(-0.3, 0.2))
    for z, ox in ((18, 1.5), (24, 0)):                                     # the two tubes
        r.line(z, [(ax - 4 + ox, ay - 4.5 - ox * 0.6), (ax - 7 + ox, ay - 8 - ox * 0.6)], 2, r.ch, 3 if z > 20 else 1)
    r.blob(40, hx, hy, 2.8, 2.6, 0.0)
    r.line(46, [(hx + 2, hy + 1), (hx + 2.5, hy + 4)], 1, r.ch, 1)        # the beak
    feelers(r, "whip", length=0.9)
    legs(r, [(3.0, -1.0), (0.5, 0.5), (-3.0, -0.5)], [6.0, -1.0, -7.0], (1, 1))
    eye(r, hx + 0.3, hy - 1)


# ---- organs -------------------------------------------------------------------------------------------------------
# Each: fn(r) adds a mutation's look to whatever body is in r. Every organ of a leader has a place of its own on the
# body, so that all of them can be on one bug and each still shows (swarm_organs_check.py measures it):
#   the head (H), before the face (F), the chest's top (T), the abdomen's top (A), its side (S), under the belly
#   (U), its rear end (R), over the back (W, wings), above the bug (O), behind it (G, an echo), a hind leg (L).
#   Матка      — H shield, F scythes, T buds, A comb, S eggs, U larva, R silk
#   Разум улья — H brain, F psi barrier, W wings, S skull, R lantern, L hind leg, G echo
#   Пожиратель — H horn, F acid jaws, T meat, A spikes, U belly, R leeches
#   Чума       — H rusted mask, A spores (its rear, behind the wings), W fly wings, S ribs, U blisters, R needle,
#                O puppet cross
# An organ stands out of the body's outline where it can (an outline changed reads best on the field) and is drawn
# over the legs and the wings (z 64 and up), each in its leader's accent colours with a dark seam round it.

TOP = 64                                  # over the near legs (50) and wings (62), under the eyes (92)


def side(r):
    """The abdomen's side, toward its front (its rear end has the tail's organs), a little below its middle line."""
    gx, gy, grx, gry, _ = r.gaster
    return gx + grx * 0.2, gy + gry * 0.2


def o_spinner(r):
    """Паутина (R): silk glands swollen white at the abdomen's end, a thread from them down to a tuft of web."""
    x, y = r.tip
    r.blob(TOP, x + 0.5, y, 2.6, 2.3, 0.0, SILK, seam=0.5)
    r.dots(TOP + 0.1, [(x - 1, y + 1, SILK[1]), (x, y + 1.5, SILK[1])])
    sway = {0: -1, 1: 1}.get(r.walk, 0)

    def thread(p, x=x, y=y, sway=sway):
        if r.dead:
            return
        m = stroke([(x - 1, y + 2), (x - 3, y + 5), (x - 4 + sway, GY - 1)], 1)
        dash = ((np.indices((H, W)).sum(axis=0)) % 2 == 0)
        m &= dash & ~p.a
        p.rgb[m] = SILK[3]
        p.a |= m
        for dx_, dy_ in ((-6, 0), (-5, -1), (-4, 0), (-3, 1), (-2, 0), (-5, 1), (-3, -1), (-1, -1), (-7, 1)):
            xx, yy = int(x + sway + dx_), int(GY + dy_)
            if 0 <= xx < W and 0 <= yy < H and not p.a[yy, xx]:
                p.rgb[yy, xx] = SILK[2 + (dx_ % 2)]
                p.a[yy, xx] = True
    r.add(5, thread)


def o_honey(r):
    """Медовые соты (A): a slab of wax comb standing up on the abdomen's top, its cells full of shining honey."""
    gx, gy = r.gtop
    gx -= r.gaster[2] * 0.32                                       # toward the rear, clear of the buds and the window
    for k, (cx, cy) in enumerate(((-3.2, 0.5), (0, -0.5), (3.2, 0.5), (-1.6, -3.0), (1.6, -3.0))):
        r.blob(TOP + k * 0.01, gx + cx, gy + cy, 1.9, 1.7, 0.0, GOLD, seam=0.5, bands=(-0.5, 0.0, 0.45, 0.8))
    r.dots(TOP + 0.1, [(gx - 2, gy - 1, GOLD[4]), (gx + 1, gy - 3.5, GOLD[4])])


def o_honey_body(r):
    """The honeypot's abdomen: amber, swollen and shining, its plates small dark islands on it."""


def o_guard(r):
    """Стража (H): a golden crest-shield standing up on the head, a bone boss in its middle."""
    hx, hy, hrx, hry, _ = r.head
    cx, cy = hx + 0.5, hy - hry - 1.5
    r.blob(TOP, cx, cy, 4.4, 3.8, -0.2, GOLD, seam=0.55, bands=(-0.5, 0.0, 0.45, 0.88))
    r.blob(TOP + 0.1, cx - 0.4, cy - 0.3, 1.6, 1.4, 0.0, BONE, seam=0.4)
    r.dots(TOP + 0.2, [(cx - 3, cy - 1, GOLD[4]), (cx - 2, cy - 2.5, GOLD[4])])


def o_bud(r):
    """Почкование (T): two pink buds swelling out of the chest's top, a tiny dark bug curled in each."""
    bx, by = r.back
    gx, gy = r.gtop
    bx, by = bx + (gx - bx) * 0.4, by + (gy - by) * 0.4          # toward the waist, clear of the head
    for k, (ox, oy, s_) in enumerate(((-1.5, -1.5, 3.0), (2.4, -2.4, 2.3))):
        x, y = bx + ox, by + oy
        r.blob(TOP + k * 0.01, x, y, s_, s_ * 0.92, 0.0, BUD, seam=0.55, bands=(-0.4, 0.1, 0.5, 0.86))
        r.dots(TOP + 0.1 + k * 0.01, [(x - 0.5, y + 0.5, BUD[0]), (x + 0.5, y + 0.5, BUD[1]), (x - 1, y - 1, BUD[4])])


def o_nest(r):
    """Подкидыши (U): a fat pale larva clinging under the belly, hanging below it, its dark head at the front."""
    x, y = r.belly
    y += 3.0
    for k in range(4):
        r.blob(TOP + k * 0.01, x - 4.5 + k * 2.6, y + (0.5 if k % 2 else 0), 2.4, 2.1, 0.0, CREAM, seam=0.5,
               bands=(-0.4, 0.1, 0.5, 0.86))
    r.blob(TOP + 0.1, x + 6.2, y, 2.0, 1.9, 0.0, GRUB_HEAD, seam=0.5)
    r.dots(TOP + 0.2, [(x + 8, y + 1, BONE[3]), (x + 6.5, y - 1, EYE[3])])


def o_scythes(r):
    """Серпы (F): scythe forelegs."""
    scythes(r, BONE)


def o_vivi(r):
    """Живородящая (S): a pale window in the abdomen's side, gold eggs and a curled larva showing through it."""
    x, y = side(r)
    r.blob(TOP, x, y, 3.6, 2.6, 0.0, CREAM, seam=0.5, bands=(-0.5, 0.0, 0.5, 0.88))
    r.dots(TOP + 0.1, [(x - 2, y, GOLD[3]), (x - 1, y + 1, GOLD[2]), (x + 1, y - 1, GOLD[3]), (x + 2, y, GOLD[2]),
                       (x, y + 1, GOLD[4])])


def o_psi_echo(r):
    """Пси-стрела (R): a lantern of violet light on the abdomen's end."""
    x, y = r.tip
    r.blob(TOP, x - 0.5, y, 3.8, 3.2, -0.2, PSI, seam=0.45, bands=(-0.6, -0.1, 0.35, 0.75))


def o_wings(r):
    wings_pair(r, "wasp")


def o_psi_whisper(r):
    """Помутнение (H): the head swells up into a glowing brain-dome, a furrow down its middle."""
    hx, hy, hrx, hry, _ = r.head
    x, y = hx - 0.5, hy - hry - 0.5
    r.blob(TOP, x, y, max(hrx, 3.4) * 1.05, max(hry, 3.0) * 0.85, 0.0, PSI, seam=0.5, bands=(-0.4, 0.05, 0.45, 0.85))
    r.dots(TOP + 0.1, [(x + k * 0.7 - 2, y - 1.5 + abs(k - 3) * 0.35, PSI[1]) for k in range(7)])


def o_psi_gland(r):
    """Пси-щит (F): a barrier of violet hexagons standing before the face."""
    jx, jy = r.jaw
    x0 = jx + 4 + (1 if r.attack else 0)
    for k, dy in enumerate((-6, -2, 2)):
        cx, cy = x0 + (1 if k == 1 else 0), jy + dy
        pts = [(cx - 1, cy - 2), (cx + 1, cy - 2), (cx + 2, cy), (cx + 1, cy + 2), (cx - 1, cy + 2), (cx - 2, cy)]
        r.shape(TOP + k * 0.01, pts, PSI, base=2, seam=0.4)
        r.dots(TOP + 0.1 + k * 0.01, [(cx - 1, cy - 1, PSI[4])])


def o_mirage(r):
    """Мираж (G): a violet echo of the bug's outline a few pixels behind it — the illusion it throws."""
    def ghost(p, body):
        if r.dead:
            return                        # the illusion dies with it
        # the body's mass only (legs, feelers and threads are too thin to echo): opened, then shifted back
        er = body & shift(body, 1, 0) & shift(body, -1, 0) & shift(body, 0, 1) & shift(body, 0, -1)
        er = er & shift(er, 1, 0) & shift(er, -1, 0) & shift(er, 0, 1) & shift(er, 0, -1)
        mass = er.copy()
        for _ in range(2):
            mass = mass | shift(mass, 1, 0) | shift(mass, -1, 0) | shift(mass, 0, 1) | shift(mass, 0, -1)
        g = shift(mass & body, -3, -4)
        edge = g & ~(shift(g, 1, 0) & shift(g, -1, 0) & shift(g, 0, 1) & shift(g, 0, -1))
        m = edge & ~body & ~(shift(body, 1, 0) | shift(body, -1, 0) | shift(body, 0, 1) | shift(body, 0, -1))
        p.rgb[m] = PSI[3]
        p.a |= m
    r.post.append(ghost)


def o_strider(r):
    """Стрекот (L): a cricket's hind leg, its thigh ridged for the chirr, the ridges alight in violet."""
    jump_legs(r, ridges=True)


def o_psi_last(r):
    """Предсмертный крик (S): a skull in violet light on the abdomen's side."""
    x, y = side(r)
    x, y = int(x), int(y - 2)
    c, e, d = PSI[3], PSI[2], PSI[0]
    rows = ["  cccc  ",
            " cccccc ",
            "ccdccdcc",
            "ccdccdcc",
            " cccccc ",
            "  cdcd  ",
            "  cccc  "]
    pts = []
    for j, row in enumerate(rows):
        for i, ch in enumerate(row):
            if ch != " ":
                pts.append((x - 4 + i, y + j, {"c": c if j < 2 else e, "d": d}[ch]))
    pts += [(x - 2, y, PSI[4]), (x - 1, y, PSI[4])]

    def skull(p, pts=pts):
        ring = []
        for (px_, py_, _) in pts:
            for dx_, dy_ in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                ring.append((px_ + dx_, py_ + dy_))
        own = {(int(a_), int(b_)) for a_, b_, _ in pts}
        for (rx_, ry_) in ring:
            if (int(rx_), int(ry_)) not in own:
                p.dot(rx_, ry_, d * 0.5)
        for a_, b_, c_ in pts:
            p.dot(a_, b_, c_)
    r.add(TOP, skull)


def o_horn(r):
    """Свора (H): a great horn curving up from the head, bone toward its point; lowered to gore in the attack."""
    hx, hy, hrx, hry, _ = r.head
    x, y = hx + 0.5, hy - hry + 1.5
    if r.attack:                              # tipped forward to gore, still above the jaws
        pts = [(x, y), (x + 3, y - 3), (x + 6, y - 7), (x + 7, y - 11)]
    else:
        pts = [(x, y), (x + 2, y - 4), (x + 4, y - 8), (x + 3, y - 12)]
    r.line(TOP, pts[:2], 3, r.ch, 3)
    r.line(TOP + 0.1, pts[1:3], 2, BONE, 3)
    r.line(TOP + 0.2, pts[2:], 2, BONE, 4, seam=0.0)


def o_table(r):
    """Подношение (T): a hunk of raw meat marbled with fat, a white bone through it, carried on the back."""
    bx, by = r.back
    x, y = bx - 1, by - 3.5
    r.blob(TOP + 6, x, y, 4.6, 3.2, -0.15, FLESH, seam=0.5, bands=(-0.4, 0.1, 0.55, 0.9))
    r.dots(TOP + 6.1, [(x - 2, y - 1, CREAM[3]), (x - 1, y - 1, CREAM[3]), (x + 1, y + 1, CREAM[2]), (x + 2, y, CREAM[3])])
    r.line(TOP + 7, [(x - 6, y + 1.5), (x + 6, y - 1.5)], 2, BONE, 3)
    r.dots(TOP + 7.1, [(x - 7, y + 1, BONE[3]), (x - 7, y + 2.5, BONE[3]), (x + 6.5, y - 2.5, BONE[4]), (x + 7, y - 1, BONE[3])])


def o_bodyguard(r):
    """Телохранители (A): a row of great bone spikes along the abdomen's ridge."""
    gx, gy, grx, gry, ang = r.gaster
    tx, ty = r.gtop
    for k, t in enumerate((-0.45, 0.0, 0.45)):
        x = tx + grx * t * 0.9
        y = ty + abs(t) * 2.0 + 1
        h = 6 - abs(k - 1) * 1.5
        r.shape(TOP + k * 0.01, [(x - 2, y + 1), (x + 0.5, y - h), (x + 2, y + 1)], BONE, base=3, seam=0.5)


def o_fattened(r):
    """Откорм (U): the belly hangs swollen, raw pink skin stretched tight, bulging under the abdomen."""
    gx, gy, grx, gry, ang = r.gaster
    x, y = r.belly
    r.blob(52, gx + 0.5, y + 1.0, grx * 0.75, max(gry * 0.6, 2.8), ang, FLESH, seam=0.5, bands=(-0.5, 0.05, 0.5, 0.88))
    r.dots(52.1, [(gx - 1, y + 1.5, FLESH[4]), (gx + 2, y + 2, FLESH[3])])


def o_formic(r):
    """Кислотные жвалы (F): great hooked mandibles, acid dripping from their points; flung wide in the attack."""
    jx, jy = r.jaw
    o = 3 if r.attack else 0
    r.line(TOP + 1, [(jx - 1, jy - 1), (jx + 4, jy - 3 - o), (jx + 8, jy - 2 - o), (jx + 9, jy + 0.5 - o)], 2, BONE, 3)
    r.line(TOP, [(jx - 1, jy + 1), (jx + 4, jy + 2 + o * 0.5), (jx + 7, jy + 3 + o * 0.5), (jx + 7.5, jy + 5 + o * 0.5)], 2, BONE, 2)
    r.dots(TOP + 1.1, [(jx + 9.5, jy + 1.5 - o, TOXIC[4]), (jx + 9.5, jy + 2.5 - o, TOXIC[3]), (jx + 9.5, jy + 4 - o, TOXIC[2]),
                       (jx + 8, jy + 6 + o * 0.5, TOXIC[3]), (jx + 8, jy + 7.5 + o * 0.5, TOXIC[2]),
                       (jx + 4, jy - 2 - o, TOXIC[3]), (jx + 5, jy - 2 - o, TOXIC[2])])


def o_worm(r):
    """Пиявки (R): two glossy leeches hanging from the abdomen's end, swollen with blood, an orange stripe down each."""
    x, y = r.tip
    for k, (ox, ang, L_) in enumerate(((0.5, 1.25, 3.4), (-1.5, 1.7, 2.8))):
        cx, cy = x + ox + math.cos(ang) * L_, y + 1 + math.sin(ang) * L_
        r.blob(TOP + k * 0.01, cx, cy, L_, 1.8, ang, LEECH, seam=0.5, bands=(-0.4, 0.1, 0.5, 0.82))
        c, sn = math.cos(ang), math.sin(ang)
        r.dots(TOP + 0.1 + k * 0.01, [(cx + c * t - sn * 0.6, cy + sn * t + c * 0.6, RUST[3]) for t in (-1.5, -0.5, 0.5, 1.5)]
               + [(cx + c * L_ * 0.9, cy + sn * L_ * 0.9, FLESH[3])])


def o_spores(r):
    """Споры (A, rear): fungus stalks rising high out of the abdomen's rear, behind the wings, each with a toxic
    spore-head, spores about them."""
    gx, gy, grx, gry, _ = r.gaster
    bx, by = gx - grx * 0.4, gy - gry * 0.8
    for k, (dx, h) in enumerate(((-2.5, 7), (0.5, 9), (3.0, 6))):
        x, y = bx + dx, by
        tip = (x - 1 + k * 0.5, y - h)
        r.line(TOP + k * 0.01, [(x, y + 1), tip], 1, FUNGUS, 3, seam=0.0)
        r.blob(TOP + 0.1 + k * 0.01, tip[0], tip[1] - 1, 1.9, 1.5, 0.0, TOXIC if k != 1 else FUNGUS, seam=0.5)
    if not r.dead:
        r.dots(TOP + 0.2, [(bx - 5, by - 10, TOXIC[3]), (bx + 4, by - 12, TOXIC[3]), (bx - 1, by - 14, TOXIC[2])])


def o_parasitoid(r):
    """Паразитоид (R): a long egg-needle from the abdomen's end, curving to the ground; forward under the body in the
    attack."""
    x, y = r.tip
    if r.attack:
        pts = [(x, y), (x + 2, y + 5), (x + 10, GY - 1), (x + 20, GY - 3)]
    else:
        pts = [(x, y), (x - 4, y + 2), (x - 9, y + 6), (x - 12, y + 8)]
    r.line(19, pts[:2], 2, RUST, 3, seam=0.0)
    r.line(19.1, pts[1:], 1, RUST, 4, seam=0.0)
    r.dots(19.2, [(pts[-1][0], pts[-1][1], TOXIC[3])])


def o_call(r):
    """Носители (W, O): a fly's short glassy wings, and flies circling over it."""
    wings_pair(r, "fly", ramp("#2a3428", "#46583e", "#74906a", "#b0c8a4", "#ecf8e4"))
    if r.dead:
        return
    bx, by = r.back
    t = {None: 0, 0: 1, 1: 2}[r.walk]
    for k, (ox, oy) in enumerate(((-9, -10), (-4, -14), (-12, -5))):
        x, y = bx + ox + (t + k) % 3 - 1, by + oy
        r.dots(80, [(x, y, TOXIC[1]), (x + 1, y, OUTLINE + 30), (x, y - 1, ramp("#b0c8a4")[0])])


def o_blister(r):
    """Гниль (U): toxic green blisters bulging out under the belly."""
    x, y = r.belly
    for k, (ox, oy, s_) in enumerate(((-3.0, 1.0, 2.2), (1.0, 1.8, 1.9), (4.0, 0.8, 1.5))):
        r.blob(52 + k * 0.01, x + ox, y + oy, s_, s_ * 0.95, 0.0, TOXIC, seam=0.5, bands=(-0.5, 0.0, 0.5, 0.85))


def o_mutagen(r):
    """Ржа (H): a mask of rusted iron over the head, riveted, flaking."""
    hx, hy, hrx, hry, _ = r.head
    x, y = hx + 0.5, hy - 0.5
    r.blob(TOP, x, y, hrx + 1.0, hry + 0.8, 0.1, RUST, seam=0.55, bands=(-0.4, 0.1, 0.55, 0.9))
    r.dots(TOP + 0.1, [(x - hrx * 0.5, y - hry * 0.5, RUST[4]), (x + hrx * 0.5, y - hry * 0.5, RUST[4]),
                       (x - 1, y + 1, RUST[1]), (x + 1, y, RUST[1]), (x + 2, y + 2, RUST[0])])
    r.dots(TOP + 0.2, [(x + hrx * 0.4, y - 0.5, EYE[3]), (x + hrx * 0.4 + 1, y - 0.5, EYE[4])])   # an eye through a slit


def o_puppet(r):
    """Кукловод (O): a cross of bone over the bug, the strings from it to its back and head."""
    if r.dead:
        return                            # the strings cut
    bx, by = r.back
    hx, hy, _, hry, _ = r.head
    gx, gy = r.gtop
    sw = {0: -1, 1: 1}.get(r.walk, 0) + (2 if r.attack else 0)
    cx, cy = (bx + gx) / 2 + 2 + sw, min(by, gy) - 13
    r.line(78, [(cx - 6, cy), (cx + 6, cy)], 2, BONE, 3, seam=0.0)
    r.line(78, [(cx, cy - 3), (cx, cy + 2)], 2, BONE, 3, seam=0.0)
    r.line(77, [(cx - 5, cy + 2), (gx, gy)], 1, SILK, 1, seam=0.0)          # the strings dim: the cross reads
    r.line(77, [(cx + 5, cy + 2), (hx, hy - hry)], 1, SILK, 1, seam=0.0)
    r.line(77, [(cx, cy + 3), (bx, by)], 1, SILK, 1, seam=0.0)


def o_bones(r):
    """Восставшие (S): bone ribs across the abdomen's side where its plates were."""
    gx, gy, grx, gry, ang = r.gaster
    for k in range(4):
        x = gx - grx * 0.6 + k * grx * 0.4
        r.line(TOP + k * 0.01, [(x + 1, gy - gry + 1.5), (x, gy), (x - 0.5, gy + gry * 0.45)], 1, BONE, 4, seam=0.55)


# ---- the grafts: each grows on its mutation's organ (or on the body that mutation shaped) and changes it -------------
GRAFT_Z = TOP + 0.5                       # over the organ it grows on


def g_silk(r):
    """Ядовитый шёлк (on Паутина): venom beading green on the silk glands, drops down the thread, the web's tuft
    on the ground soaked green."""
    x, y = r.tip
    r.dots(GRAFT_Z, [(x + 1, y - 1, TOXIC[4]), (x + 2, y, TOXIC[3]), (x, y + 1, TOXIC[3]), (x + 1, y + 1, TOXIC[1]),
                     (x - 1, y - 1, TOXIC[2])])
    sway = {0: -1, 1: 1}.get(r.walk, 0)

    def venom(p, x=x, y=y, sway=sway):
        if r.dead:
            return
        for px, py in ((x - 2, y + 3), (x - 3, y + 5), (x - 3.5 + sway * 0.5, (y + 5 + GY) / 2)):
            p.dot(px, py, TOXIC[3])
            p.dot(px, py + 1, TOXIC[1])
        for dx_, dy_ in ((-6, 0), (-5, 0), (-4, 0), (-3, 0), (-5, 1), (-4, 1), (-3, 1), (-2, 1), (-4, -1)):
            p.dot(x + sway + dx_, GY + dy_, TOXIC[2 + (dx_ + dy_) % 2])
    r.add(5.5, venom)


def g_avenge(r):
    """Месть выводка (on Живородящая): a larva chewing its way out through the window in the side and down, its
    dark head and red eye out under the belly, the window cracked behind it."""
    x, y = side(r)
    r.dots(GRAFT_Z, [(x - 2, y - 1, GRUB_HEAD[0]), (x - 1, y, GRUB_HEAD[0]), (x, y, GRUB_HEAD[1]), (x + 1, y + 1, GRUB_HEAD[0])])
    r.blob(GRAFT_Z + 0.01, x + 1.6, y + 2.4, 2.6, 1.9, 0.7, CREAM, seam=0.5, bands=(-0.4, 0.1, 0.5, 0.86))
    r.blob(GRAFT_Z + 0.02, x + 3.4, y + 4.6, 1.6, 1.5, 0.0, GRUB_HEAD, seam=0.5)
    r.dots(GRAFT_Z + 0.03, [(x + 3.8, y + 4.0, EYE[4]), (x + 3.0, y + 4.2, EYE[2]), (x + 5.0, y + 5.4, BONE[4]),
                            (x + 4.4, y + 6.0, BONE[3]), (x + 1.0, y + 2.0, CREAM[4])])


def g_hush(r):
    """Немота (on Пси-стрела): the lantern half shut under a lid of chitin, its light narrowed to a glaring slit."""
    x, y = r.tip
    x -= 0.5
    r.blob(GRAFT_Z, x, y - 1.6, 3.9, 1.9, -0.2, None, seam=0.5, lift=-1)
    r.dots(GRAFT_Z + 0.01, [(x - 2 + k, y + 0.5 - k * 0.25, PSI[4] if k in (1, 2) else PSI[3]) for k in range(5)])


def g_pop(r):
    """Лопающийся мираж (on Мираж): the echo bursting — white-violet sparks breaking out of its outline."""
    def burst(p, body):
        if r.dead:
            return
        ghost = (np.abs(p.rgb - np.array(PSI[3], np.float32)).sum(axis=2) < 6) & p.a & ~body
        ys, xs = np.nonzero(ghost)
        if len(ys) == 0:
            return
        order = np.lexsort((xs, ys))
        for f in (0.15, 0.5, 0.85):
            i = order[int(f * (len(order) - 1))]
            cx, cy = xs[i] - 1, ys[i] - 1
            for dx_, dy_, c in ((0, 0, PSI[4]), (-1, 0, PSI[3]), (1, 0, PSI[3]), (0, -1, PSI[3]), (0, 1, PSI[3]),
                                (-2, -2, PSI[2]), (2, -2, PSI[2]), (-2, 2, PSI[2]), (2, 2, PSI[2])):
                if 0 <= cy + dy_ < H and 0 <= cx + dx_ < W and not body[cy + dy_, cx + dx_]:
                    p.dot(cx + dx_, cy + dy_, c)
    r.post.append(burst)


def g_gluttony(r):
    """Ненасытность (on Пиявки): a third leech, bloated red with what it carries, a drop of blood under it."""
    x, y = r.tip
    ang, L_ = 2.15, 3.8
    cx, cy = x - 2.6 + math.cos(ang) * L_, y + 1.5 + math.sin(ang) * L_
    r.blob(GRAFT_Z, cx, cy, L_, 2.5, ang, MEAT, seam=0.5, bands=(-0.4, 0.1, 0.5, 0.82))
    c, sn = math.cos(ang), math.sin(ang)
    r.dots(GRAFT_Z + 0.01, [(cx + c * t - sn * 0.8, cy + sn * t + c * 0.8, FLESH[4]) for t in (-1.0, 0.5)]
           + [(cx + c * L_ * 1.05, cy + sn * L_ * 1.05 + 1.5, MEAT[3]), (cx + c * L_ * 1.05, cy + sn * L_ * 1.05 + 2.5, MEAT[2])])


def g_wind(r):
    """Споровый ветер (on Споры): the spore heads blown forward, a stream of spores on streaks of wind running
    ahead of it over its back."""
    if r.dead:
        return
    gx, gy, grx, gry, _ = r.gaster
    bx, by = gx - grx * 0.4, gy - gry * 0.8
    for k, (dx, h) in enumerate(((-2.5, 7), (0.5, 9), (3.0, 6))):
        tx, ty = bx + dx - 1 + k * 0.5, by - h - 1
        pts = [(tx + 2 + i * 2.2, ty + 1 + i * 0.9 + k * 0.6, TOXIC[3 - (i % 2)]) for i in range(4 + k)]
        r.dots(GRAFT_Z + k * 0.01, pts)
    for j, (ox, oy, n) in enumerate(((1, -13, 6), (5, -9, 7), (-3, -6, 5))):
        r.dots(GRAFT_Z + 0.05 + j * 0.01, [(bx + ox + i, by + oy + (i // 3), FUNGUS[4] if i % 3 else FUNGUS[3])
                                         for i in range(n)])


def g_marrow(r):
    """Чумной костяк (on Восставшие): green plague mould on the bone ribs, its marrow glowing through the joints."""
    gx, gy, grx, gry, ang = r.gaster
    pts = []
    for k in range(4):
        x = gx - grx * 0.6 + k * grx * 0.4
        pts += [(x, gy, TOXIC[4] if k % 2 else TOXIC[3]), (x + 1, gy - gry + 1.5, TOXIC[2]),
                (x - 0.5, gy + gry * 0.45, TOXIC[3]), (x + 0.5, gy - gry * 0.4, TOXIC[2])]
    x = gx - grx * 0.6 + 3 * grx * 0.4
    pts += [(x - 0.5, gy + gry * 0.45 + 1, TOXIC[3]), (x - 0.5, gy + gry * 0.45 + 2, TOXIC[1])]
    r.dots(GRAFT_Z, pts)


# graft -> (its leader, the mutation it grows on, how it is drawn); the Devourer's Жвалы вожака are his own, not the
# swarm's: they are on his sprite, not on the bodies
GRAFTS = dict(g_silk=("matka", "m_spinner", g_silk), g_avenge=("matka", "m_vivi", g_avenge),
              g_hush=("razum", "m_psi_echo", g_hush), g_pop=("razum", "m_mirage", g_pop),
              g_gluttony=("pozhiratel", "worm", g_gluttony), g_wind=("kukushka", "m_spores", g_wind),
              g_marrow=("kukushka", "bones", g_marrow))


ORGANS = dict(
    m_spinner=o_spinner, m_honey=o_honey, m_guard=o_guard, m_bud=o_bud, m_nest=o_nest, scythes=o_scythes, m_vivi=o_vivi,
    m_psi_echo=o_psi_echo, wings=o_wings, m_psi_whisper=o_psi_whisper, m_psi_gland=o_psi_gland, m_mirage=o_mirage,
    m_strider=o_strider, m_psi_last=o_psi_last,
    horn=o_horn, m_table=o_table, m_bodyguard=o_bodyguard, m_fattened=o_fattened, evo_formic=o_formic, worm=o_worm,
    m_spores=o_spores, m_parasitoid=o_parasitoid, m_call=o_call, m_blister=o_blister, m_mutagen=o_mutagen,
    m_puppet=o_puppet, bones=o_bones,
)
ORGANS.update({k: fn for k, (_, _, fn) in GRAFTS.items()})


# ---- the bodies each first mutation makes ---------------------------------------------------------------------------

def p_spinner(r):
    spider(r)
    o_spinner(r)
    gx, gy = r.gtop
    c = SILK[4]
    r.dots(24, [(gx, gy + 1, c), (gx, gy + 2, c), (gx, gy + 3, c), (gx, gy + 4, SILK[2]),
                (gx - 2, gy + 2, SILK[2]), (gx - 1, gy + 2, c), (gx + 1, gy + 2, c), (gx + 2, gy + 2, SILK[2])])


def p_honey(r):
    ant(r, gaster=(8.0, 7.0), gang=-0.15, grmp=GOLD, gsegs=(), head=(3.8, 3.4), gx=14.5, gy=33.0)
    gx, gy, grx, gry, _ = r.gaster
    # the plates of the abdomen, stretched apart into dark islands on the honey
    r.dots(22, [(gx + dx, gy + dy, r.ch[1]) for dx, dy in ((-3, -4), (-2, -4), (1, -5), (2, -5), (4, -3), (-5, -1), (-5, 0), (5, 0))])
    o_honey(r) if False else None


def p_guard(r):
    beetle(r, shell=(10.0, 6.0), srmp=None, pron=(4.6, 3.6))
    tx, ty, _, _, _ = r.thorax
    # a tortoise beetle: the shield's flat golden rim stands out around the whole body
    gx, gy, grx, gry, _ = r.gaster
    r.blob(21, gx + 1, gy + 2, grx + 2.5, 2.2, -0.05, GOLD, seam=0.45, bands=(-0.6, -0.1, 0.4, 0.95))
    o_guard(r)


def p_bud(r):
    aphid(r)
    o_bud(r)


def p_nest(r):
    cricket(r, mole=True)
    o_nest(r)


def p_scythes(r):
    mantis(r)


def p_vivi(r):
    ant(r, gaster=(9.0, 4.6), gang=-0.08, grmp=CREAM, glift=-1, gsegs=(-0.55, -0.25, 0.05, 0.35), head=(3.6, 3.2), gx=13.5, gy=35.0)
    o_vivi(r)


def p_psi_echo(r):
    flyer(r, abd=(7.0, 4.0), segs=(0.1, 0.45), feel="feather", waist=False)
    o_psi_echo(r)
    gx, gy, grx, gry, ang = r.gaster
    # the whole rear half of the abdomen is the lantern
    r.blob(22, gx - grx * 0.45, gy + 0.5, grx * 0.6, gry * 0.85, ang, PSI, seam=0.35, bands=(-0.6, -0.1, 0.35, 0.8))


def p_wings(r):
    flyer(r, abd=(7.5, 3.2), arm=None, segs=(-0.5, -0.2, 0.1, 0.4), hover=4)
    gx, gy, grx, gry, ang = r.gaster
    tx, ty = r.tip
    r.line(19, [(tx + 1, ty), (tx - 2, ty + 1 + (4 if r.attack else 0))], 1, BONE, 3, seam=0.0)     # the sting
    wings_pair(r, "wasp")


def p_psi_whisper(r):
    ant(r, gaster=(5.6, 4.4), head=(5.6, 4.8), jaw="ant", feel="feather", gx=16.0)
    o_psi_whisper(r)


def p_psi_gland(r):
    isopod(r, glow=PSI)
    o_psi_gland(r)


def p_mirage(r):
    flyer(r, abd=(6.0, 3.8), segs=(-0.2, 0.3), feel="feather", waist=False, jaw=None)
    wings_pair(r, "tent", ramp("#2a2440", "#463c68", "#6c5c98", "#a08cc8", "#e6dcff"))
    # eyespots on the folded wing
    bx, by = r.back
    x, y = bx - 9, by + 1
    r.dots(63, [(x, y, PSI[1]), (x + 1, y, PSI[1]), (x - 1, y + 1, PSI[1]), (x + 2, y + 1, PSI[1]), (x, y + 2, PSI[1]),
                (x + 1, y + 2, PSI[1]), (x, y + 1, PSI[4]), (x + 1, y + 1, PSI[3])])
    o_mirage(r)


def p_strider(r):
    cricket(r)


def p_psi_last(r):
    flyer(r, abd=(6.5, 4.4), segs=(-0.3, 0.1, 0.45), thorax=(4.2, 3.8), head=(3.2, 3.2), waist=False, feel="short",
          jaw=None, big_eyes=True)
    wings_pair(r, "tent")
    o_psi_last(r)


def p_horn(r):
    beetle(r, shell=(9.5, 6.8), pron=(4.4, 4.0), head=(3.0, 2.6))
    o_horn(r)


def p_table(r):
    beetle(r, shell=(8.5, 5.2), pron=(3.8, 3.0), sy=37.0)
    o_table(r)


def p_bodyguard(r):
    ant(r, gaster=(6.0, 4.8), head=(6.0, 5.0), jaw="big", gx=15.0)
    o_bodyguard(r)


def p_fattened(r):
    ant(r, gaster=(9.5, 7.5), gang=-0.1, grmp=FLESH, glift=0, gsegs=(), head=(3.4, 3.0), gx=13.5, gy=32.5)
    gx, gy, grx, gry, _ = r.gaster
    r.dots(22, [(gx + dx, gy + dy, r.ch[2]) for dx, dy in ((-4, -6), (-3, -6), (0, -7), (1, -7), (4, -5), (5, -5), (-6, -2), (7, -1))])


def p_formic(r):
    ant(r, head=(4.6, 3.8), jaw=None)
    o_formic(r)


def p_worm(r):
    ant(r, gaster=(7.0, 4.4), head=(3.6, 2.6), jaw=None, feel="whip")
    jx, jy = r.jaw
    r.line(46, [(jx - 1, jy), (jx + 3, jy + 2), (jx + 4, jy + 5 + (2 if r.attack else 0))], 1, BONE, 3)    # the blood beak
    o_worm(r)


def p_spores(r):
    ant(r)
    o_spores(r)
    hx, hy, _, hry, _ = r.head
    r.line(43, [(hx, hy - hry + 1), (hx + 1, hy - hry - 4)], 1, FUNGUS, 2, seam=0.0)
    r.blob(43.5, hx + 1, hy - hry - 5, 1.5, 1.3, 0.0, TOXIC, seam=0.4)


def p_parasitoid(r):
    flyer(r, abd=(7.5, 2.8), segs=(-0.4, 0.0, 0.4), feel="whip", hover=3)
    wings_pair(r, "wasp", ramp("#2e2a20", "#4c4634", "#7a7256", "#b8ae88", "#f0ead0"))
    o_parasitoid(r)


def p_call(r):
    flyer(r, abd=(6.2, 5.0), segs=(-0.35, 0.1), thorax=(3.8, 3.6), head=(3.2, 3.0), waist=False, feel="short", jaw=None,
          big_eyes=True, hover=3, aang=-0.3)
    o_call(r)


def p_blister(r):
    ant(r, gaster=(8.5, 5.4), gang=-0.12, gsegs=(-0.5, -0.15, 0.2), head=(3.8, 3.3), gx=14.5)
    o_blister(r)


def p_mutagen(r):
    beetle(r, shell=(9.0, 6.0), srmp=RUST, pron=(4.0, 3.4))
    gx, gy, grx, gry, _ = r.gaster
    r.dots(22, [(gx + dx, gy + dy, RUST[1]) for dx, dy in ((-4, -2), (-3, -1), (0, -3), (2, -1), (3, 1), (-5, 2), (5, -2))])


def p_puppet(r):
    mantis(r, arms=False)
    o_puppet(r)
    # the raised forelegs, dangling from the strings
    hx, hy, _, _, _ = r.head
    up = {0: -1, 1: 1}.get(r.walk, 0)
    for z, off, b in ((14, 1.5, 1), (58, 0, 2)):
        r.line(z, [(hx - 2 + off, hy + 4 - off), (hx + 2 + off, hy - 1 + up - off), (hx + 4 + off, hy + 3 + up - off)], 2, r.ch, b + 1)


def p_bones(r):
    ant(r, gsegs=(), hrmp=BONE)
    o_bones(r)


PLANS = dict(
    m_spinner=p_spinner, m_honey=p_honey, m_guard=p_guard, m_bud=p_bud, m_nest=p_nest, scythes=p_scythes, m_vivi=p_vivi,
    m_psi_echo=p_psi_echo, wings=p_wings, m_psi_whisper=p_psi_whisper, m_psi_gland=p_psi_gland, m_mirage=p_mirage,
    m_strider=p_strider, m_psi_last=p_psi_last,
    horn=p_horn, m_table=p_table, m_bodyguard=p_bodyguard, m_fattened=p_fattened, evo_formic=p_formic, worm=p_worm,
    m_spores=p_spores, m_parasitoid=p_parasitoid, m_call=p_call, m_blister=p_blister, m_mutagen=p_mutagen,
    m_puppet=p_puppet, bones=p_bones,
)

LEADER_OF = {}
for _k in ("m_spinner", "m_honey", "m_guard", "m_bud", "m_nest", "scythes", "m_vivi"):
    LEADER_OF[_k] = "matka"
for _k in ("m_psi_echo", "wings", "m_psi_whisper", "m_psi_gland", "m_mirage", "m_strider", "m_psi_last"):
    LEADER_OF[_k] = "razum"
for _k in ("horn", "m_table", "m_bodyguard", "m_fattened", "evo_formic", "worm"):
    LEADER_OF[_k] = "pozhiratel"
for _k in ("m_spores", "m_parasitoid", "m_call", "m_blister", "m_mutagen", "m_puppet", "bones"):
    LEADER_OF[_k] = "kukushka"


def variant(ch, v):
    """A body's variant: its chitin a shade warmer or cooler, lighter or darker."""
    import colorsys
    dh, dl = ((0.0, 0.0), (-0.015, -0.03), (0.015, 0.02), (0.03, -0.015))[v]
    out = []
    for c in ch:
        h, l, s = colorsys.rgb_to_hls(*(c / 255).tolist())
        r, g, b = colorsys.hls_to_rgb((h + dh) % 1, min(max(l * (1 + dl), 0), 1), s)
        out.append(np.array([r, g, b], np.float32) * 255)
    return out


def soldier(r):
    """The swarm's soldier caste (size 2): a worker grown heavy — a great square head, jaws to match, a thick
    chest, legs three pixels thick."""
    ant(r, gaster=(7.6, 5.8), gang=-0.2, gx=13.5, gy=33.5, head=(6.2, 5.3), thorax=(5.0, 3.5), jaw="big", tdx=0.5,
        hdx=2.0, hdy=-1.0, legw=(3, 2), knees=[(4.5, 0.5), (0.5, 2.6), (-4.5, 1.2)], feet=[8.0, -2.0, -10.0])
    hx, hy, hrx, hry, _ = r.head
    # a ridge of armour over the brow
    r.blob(43, hx - 0.5, hy - hry + 1.5, hrx * 0.8, 1.6, 0.1, lift=1, seam=0.4)


def bug(key=None, pose="idle", v=0, organs=(), caste="worker"):
    """A bug of the swarm in a pose: shaped by the mutation `key` (None — the plain Особь), the organs of the
    mutations `organs` on it. Returns a Pic with its outline and rim; dead — on its back, gone grey."""
    if pose == "dead":
        # turned over by the bare body's lowest pixel, so an organ's layer lies where it lay on the body
        return dead(bug(key, "curled", v, organs, caste), bug(key, "curled", v, caste=caste))
    if pose == "curled":
        pose = "dead"
    leader = LEADER_OF.get(key, "base")
    r = Rig(leader, pose, v)
    r.ch = variant(CHITIN[leader], v)
    if caste == "soldier":
        soldier(r)
    elif key is None:
        ant(r)
    else:
        PLANS[key](r)
    for o in organs:
        if o != key:
            ORGANS[o](r)
    p = r.draw()
    outline(p)
    rim(p, RIM[leader])
    return p


def dead(p, bare=None):
    """A body on its back: turned over, its colour gone grey and dark, lying on the ground by its back (the bare
    body's, `bare`, when p wears organs)."""
    q = Pic()
    grey = p.rgb.mean(axis=2, keepdims=True)
    q.rgb = ((p.rgb * 0.6 + grey * 0.4) * 0.62)[::-1].copy()
    q.a = p.a[::-1].copy()
    ys = np.nonzero((bare if bare is not None else p).a[::-1].any(axis=1))[0]
    sh = GY + 1 - ys.max()
    q.rgb = np.roll(q.rgb, sh, axis=0)
    q.a = np.roll(q.a, sh, axis=0)
    return q


GRUB_HEAD = ramp("#140c0a", "#2c1a12", "#4a2e1e", "#6e4a30", "#b08a62")


def larva(pose="idle"):
    """A larva: a pale fat grub of six segments, each a lit bead cutting a seam into the one behind it, a dark
    shining head with bone jaws in front, three stubs of legs under the front. It crawls in a wave (bunched with a
    hump, then stretched), rears up to bite in the attack, and dies curled into a ring, grey."""
    r = Rig("base", "dead" if pose == "dead" else pose, 0)
    # the segments from the tail to the head: (x, y, rx, ry) about the ground point
    rx = (2.0, 2.5, 2.9, 3.1, 3.1, 2.9)
    ry = (2.0, 2.6, 3.0, 3.3, 3.3, 3.0)
    if pose == "dead":
        # a ring: the tail curled round under the head
        pts = [(GX - 1 + 5.4 * math.cos(a), GY - 5.2 + 4.0 * math.sin(a)) for a in (1.9, 2.8, 3.7, 4.6, 5.5, 0.4)]
        rx = tuple(a * 0.78 for a in rx)
        ry = tuple(b * 0.78 for b in ry)
    else:
        sp = {"walk0": 2.2, "walk1": 2.8}.get(pose, 2.5)                # bunched, stretched
        x0 = GX - 7 + (1 if pose == "walk0" else (-1 if pose == "walk1" else 0))
        pts = []
        for i in range(6):
            hump = 1.6 * math.sin(math.pi * i / 5) if pose == "walk0" else 0.3 * math.sin(math.pi * i / 5)
            y = GY - ry[i] - 0.2 - hump                                  # the belly on the ground
            if pose == "attack" and i >= 3:
                y -= (i - 2) * 1.7                                      # the front reared up
            pts.append((x0 + i * sp, y))
    for i, ((x, y), a, b) in enumerate(zip(pts, rx, ry)):
        r.blob(20 + i, x, y, a, b, 0.0, CREAM, seam=0.36, bands=(-0.35, 0.15, 0.55, 0.9))
        # the dark line of the gut showing through the top of the middle segments
        if 1 <= i <= 4 and pose != "dead":
            r.dots(20.5 + i, [(x - 0.5, y - b + 1.5, CREAM[1])])
    hx, hy = pts[-1]
    if pose == "dead":
        hx, hy = pts[-1][0] + 1.0, pts[-1][1] + 1.5
    else:
        hx, hy = hx + 3.0, hy - (1.0 if pose == "attack" else 0.3)
    r.blob(40, hx, hy, 2.6 if pose != "dead" else 2.1, 2.4 if pose != "dead" else 2.0, 0.0, GRUB_HEAD, seam=0.5, bands=(-0.4, 0.15, 0.55, 0.85))
    o = 1.5 if pose == "attack" else 0.0
    if pose != "dead":
        r.line(46, [(hx + 2, hy - 0.5 - o), (hx + 4, hy + 0.5 - o), (hx + 4.5, hy + 1.5 - o)], 1, BONE, 3, seam=0.0)
        r.line(44, [(hx + 2, hy + 1.2), (hx + 3.5, hy + 2.2 + o), (hx + 3.5, hy + 3 + o)], 1, BONE, 2, seam=0.0)
        for i in (3, 4, 5):                                             # the stubby legs
            x, y = pts[i]
            if y + ry[i] < GY - 0.8:
                r.line(10, [(x, y + ry[i] - 0.5), (x + 0.5, min(GY, y + ry[i] + 1.5))], 1, GRUB_HEAD, 2, seam=0.0)
    r.dots(92, [(hx + 0.5, hy - 1, EYE[3]), (hx + 1.5, hy - 1, EYE[4])])
    p = r.draw()
    outline(p)
    rim(p, "#fff4dc", 0.35)
    if pose == "dead":
        grey = p.rgb.mean(axis=2, keepdims=True)
        p.rgb = (p.rgb * 0.7 + grey * 0.3) * 0.72
    return p


class Sprite:
    """A drawn bug as the scene builders take a sprite (rgb, a, w, h, ox, oy), blown up k times pixel for pixel."""

    def __init__(self, p, k=1):
        self.rgb = np.repeat(np.repeat(p.rgb, k, axis=0), k, axis=1)
        self.a = np.repeat(np.repeat(p.a, k, axis=0), k, axis=1)
        self.h, self.w = self.a.shape
        self.ox, self.oy = GX * k + k // 2, GY * k + k - 1
        self.emit, self.smokes = [], []


def sprite(key=None, pose="idle", v=0, organs=(), k=1):
    return Sprite(bug(key, pose, v, organs), k)


def larva_sprite(pose="idle", k=1):
    return Sprite(larva(pose), k)


# ---- the look sheet -----------------------------------------------------------------------------------------------

def to_img(p):
    from PIL import Image
    out = np.zeros((H, W, 4), np.uint8)
    out[..., :3] = np.clip(p.rgb, 0, 255).astype(np.uint8)
    out[..., 3] = p.a * 255
    return Image.fromarray(out, "RGBA")


def look(rows, path, K=4, pack=True):
    """Each row: [(label, Pic)…] — at ×2 as the game shows it, a pack of three on a patch of the field's ground,
    and the body alone ×K."""
    from PIL import Image, ImageDraw, ImageFont
    import os
    font = ImageFont.truetype(os.path.join(os.path.dirname(__file__), "fonts", "PTSerif-Regular.ttf"), 15)
    ground = Image.open(os.path.join(os.path.dirname(__file__), "..", "..", "game", "assets", "ground.png")).convert("RGBA")
    pw, ph = 64, 40
    cw = max(W * K, pw * 2) + 10
    ch = ph * 2 + (H - 8) * K + 40
    cols = max(len(r) for r in rows)
    sheet = Image.new("RGBA", (cols * cw, len(rows) * ch), (24, 20, 30, 255))
    d = ImageDraw.Draw(sheet)
    for ri, row in enumerate(rows):
        for ci, (label, p) in enumerate(row):
            im = to_img(p)
            x0, y0 = ci * cw, ri * ch
            patch = ground.crop((300 + ci * 70, 200 + ri * 45, 300 + ci * 70 + pw, 200 + ri * 45 + ph)).copy()
            places = ((-7, -3), (8, -4), (1, 3)) if pack else ((0, 0),)
            for (dx, dy) in places:
                patch.alpha_composite(im, (pw // 2 - GX + dx, ph - 10 - GY + dy))
            patch = patch.resize((pw * 2, ph * 2), Image.NEAREST)
            sheet.alpha_composite(patch, (x0 + 4, y0 + 4))
            big = im.crop((0, 8, W, H)).resize((W * K, (H - 8) * K), Image.NEAREST)
            bg = Image.new("RGBA", big.size, (39, 33, 48, 255))
            bg.alpha_composite(big)
            sheet.alpha_composite(bg, (x0 + 4, y0 + ph * 2 + 8))
            d.text((x0 + 6, y0 + ph * 2 + 10 + (H - 8) * K), label, fill=(230, 230, 230, 255), font=font)
    sheet.save(path)
    return path


def names():
    """The mutations' names as the game shows them (ru.json)."""
    import json
    import os
    t = json.load(open(os.path.join(os.path.dirname(__file__), "..", "..", "game", "assets", "text", "ru.json"), encoding="utf-8"))
    return {k: t.get(f"find.{k}", k) for k in PLANS}


def leader_rows(leader):
    """A leader's bodies, bare, and below each the same body with every other organ of the leader on it."""
    nm = names()
    keys = [k for k, l in LEADER_OF.items() if l == leader]
    bare = [(nm[k], bug(k)) for k in keys]
    full = [(nm[k] + " + все", bug(k, organs=keys)) for k in keys]
    return [bare, full]


if __name__ == "__main__":
    import sys
    from paths import out
    if "soldier" in sys.argv:
        rows = [[(f"Солдат {p_}", bug(None, p_, 0, caste="soldier")) for p_ in ("idle", "walk0", "walk1", "attack", "dead")],
                [("Особь", bug(None))]]
        print(look(rows, out("swarm_soldier.png"), K=4))
    elif "larva" in sys.argv:
        rows = [[(f"Личинка {p_}", larva(p_)) for p_ in ("idle", "walk0", "walk1", "attack", "dead")],
                [("Особь", bug(None)), ("Паутина", bug("m_spinner")), ("Подкидыши", bug("m_nest"))]]
        print(look(rows, out("swarm_larva.png"), K=5))
    elif "poses" in sys.argv:
        keys = sys.argv[sys.argv.index("poses") + 1:] or [None, "m_spinner", "scythes", "wings", "horn", "m_call"]
        keys = [None if k == "base" else k for k in keys]
        rows = [[(f"{k} {pose}", bug(k, pose)) for pose in ("idle", "walk0", "walk1", "attack", "dead")] for k in keys]
        print(look(rows, out("swarm_bugs_poses.png"), K=3))
    else:
        which = [a for a in sys.argv[1:]] or ["matka", "razum", "pozhiratel", "kukushka"]
        rows = [[("Особь", bug(None))] + [(f"Особь {p_}", bug(None, p_, 1)) for p_ in ("walk0", "attack", "dead")]
                + [(f"Личинка {p_}", larva(p_)) for p_ in ("idle", "walk0", "walk1", "attack", "dead")][:3]]
        for ld in which:
            rows += leader_rows(ld)
        print(look(rows, out("swarm_bugs.png"), K=3))
