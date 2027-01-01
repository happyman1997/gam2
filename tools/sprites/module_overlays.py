"""The modules on the golems in battle. A golem's battle sprite is one picture a frame and pose; a module put on it in
the workshop shows over it as a layer of its own: the frame drawn with the module and without, in the same pose and
scale, and what changed between them — the module where it is seen, the body where the module covers it, nothing
where the body hides the module. Every module the run can put on a frame (finds.ron) that its builder draws
(frame_modules.py: the Sage, the Gun, the Mechanic in any pose; guard_modules.py: the Guard at rest;
weapon_modules.py: the Founder's weapons and the older modules — the flail, the ram, the spark hammer, the torch, the
rod, the hot plates — on every golem, the Inventor's coil and the Maniac's catapult on them and on the frames that
can take them too), at each level.

battle_bake.bake calls bake(manifest): sprites/mod/<frame>_<size>_<module>_<level>_<pose>.png, each with its ground
point like the bodies' (the game lays it over the body's sprite of that pose).

    python3 tools/sprites/module_overlays.py      -> out/module_overlays.png (each frame with each module, idle, III)
"""
import os
import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
DST = os.path.join(HERE, "..", "..", "game", "assets")

# the run's module keys (finds.ron) by frame, and the art's: the same keys
FOUNDRY_MODS = {"Мудрец": ("overload", "fireball", "chain", "ground", "firewall", "blades"),
                "Горн": ("smoke", "whistle", "maw", "greedy"),
                "Орудие": ("mortar", "canister", "long", "hotshot", "bomb"),
                "Механик": ("repair", "crane", "spares", "oiler", "welding", "oiltank"),
                "Страж": ("intercept", "plates", "tower", "counter", "hot")}


def mods_of(name):
    """The frame's own modules and the weapons it can carry (weapon_modules.ON)."""
    import weapon_modules as WM
    return tuple(FOUNDRY_MODS.get(name, ())) + tuple(k for k, frames in WM.ON.items() if name in frames)


def poses_of(name, S):
    """The poses the battle shows a frame in, as demo_bake bakes them: the caster's attack is its cast."""
    if S is None:
        return [("idle", None)]                                  # the Guard: its modules are built on it at rest
    out = [("idle", S["poses"]["idle"]), ("attack", S["poses"]["cast" if "cast" in S["poses"] else "attack"]),
           ("broken", S["poses"]["broken"])]
    import golems_h as GH
    for i in range(4):
        out.append((f"walk{i}", GH.walk_pose(S, i)))
    return out


_BARE = {}


def render_pair(name, key, t, A, k, pose=None):
    """The frame in pose A with the module and without, rendered alike: (with, without) kit Sprites. With the pose
    named, the bare frame is rendered once for all the weapons in it. The pose "deploy" is the body at rest with its
    building unfolded on the ground (weapon_modules.DEPLOYED)."""
    import weapon_modules as WM
    if key in WM.ON:
        import frame_modules as FM
        dep = pose == "deploy"
        if name == "Страж":
            import humanoid as HM
            import guard_modules as GM
            G, _ = WM.parts(name, key, t, deployed=dep)
            bare = lambda: WM.render_of(name, HM.guard_idle(GM.P)[0], k)
            w = WM.render_of(name, G, k)
        else:
            G, info, _ = FM.golem(name, A=dict(A, fx=None))
            WM.put(G, info, key, t, frame=name, deployed=dep)
            bare = lambda: FM.render_parts(FM.golem(name, A=dict(A, fx=None))[0], name, k)
            w = FM.render_parts(G, name, k)
        if pose is None:
            return w, bare()
        ck = (name, round(k, 4), pose)
        if ck not in _BARE:
            _BARE[ck] = bare()
        return w, _BARE[ck]
    if name == "Страж":
        import guard_modules as GM
        import humanoid as HM
        from r3d import render
        from golem6 import STYLE1
        from golems_h import rim_light
        G, _ = GM.parts(key, t)
        G0, _ = HM.guard_idle(GM.P, **GM.MODULES[key][3])
        w, h, ox, oy = int(96 * k), int(86 * k), int(40 * k), int(76 * k)
        out = []
        for g in (G, G0):
            spr = rim_light(render(g.model().scaled(k), w, h, ox, oy, **STYLE1), col="#b8bcc6", k=0.55)
            spr.ox, spr.oy = ox, oy
            out.append(spr)
        return out
    import frame_modules as FM
    _, _, _, fn, over = FM.module(name, key)
    so = dict(over.get("S", {}))
    G, info, _ = FM.golem(name, A=dict(A, fx=None), **so)
    fn(G, info, t)
    G0, _, _ = FM.golem(name, A=dict(A, fx=None), **so)
    return FM.render_parts(G, name, k), FM.render_parts(G0, name, k)


def overlay(with_, without):
    """What the module changed: its pixels, cropped, and where the ground point falls in them; None if nothing."""
    a1, a0 = with_.a.astype(bool), without.a.astype(bool)
    diff = a1 & (~a0 | (np.abs(with_.rgb - without.rgb).sum(axis=2) > 8))
    if not diff.any():
        return None
    ys, xs = np.nonzero(diff)
    y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    rgba = np.zeros((y1 - y0, x1 - x0, 4), np.uint8)
    rgba[..., :3] = np.clip(with_.rgb[y0:y1, x0:x1], 0, 255).astype(np.uint8)
    rgba[..., 3] = diff[y0:y1, x0:x1] * 255
    return rgba, int(with_.ox - x0), int(with_.oy - y0)


def _bake_pose(job):
    """One frame in one pose, every module and level of it: the layers saved, their manifest entries in order."""
    name, size, pose, keys = job
    import demo_bake as DB
    import weapon_modules as WM
    k = DB.OWN_K.get(name, DB.GOLEM_K.get(size))
    S = DB.foundry_spec(name)
    A = poses_of(name, S)[0][1] if pose == "deploy" else dict(poses_of(name, S))[pose]
    out = []
    for key in mods_of(name):
        if keys and key not in keys or pose == "deploy" and key not in WM.DEPLOYED:
            continue
        for t in (1, 2, 3):
            got = overlay(*render_pair(name, key, t, A, k, pose=pose))
            if got is None:
                continue
            rgba, ox, oy = got
            nm = f"mod/{name}_{size}_{key}_{t}_{pose}"
            Image.fromarray(rgba, "RGBA").save(os.path.join(DST, "sprites", nm + ".png"))
            out.append((nm, dict(file=f"sprites/{nm}.png", w=rgba.shape[1], h=rgba.shape[0], ox=ox, oy=oy)))
    return out


def bake(manifest, only=None, keys=None, poses=None):
    """Every frame's module layers, a frame's pose to a process (`BAKE_JOBS` of them, the cores by default: thousands
    of renders, over 20 minutes in one); the manifest's entries in the same order whatever the processes."""
    import demo_bake as DB
    import weapon_modules as WM
    sprites = manifest.setdefault("sprites", {})
    os.makedirs(os.path.join(DST, "sprites", "mod"), exist_ok=True)
    jobs = []
    for name, size in DB.FOUNDRY:
        if not mods_of(name) or (only and name not in only):
            continue
        S = DB.foundry_spec(name)
        # a construction golem deployed stands at rest, its building unfolded round it: that building's own layer
        deploy = ["deploy"] if any(key in WM.DEPLOYED for key in mods_of(name)) else []
        for pose in [p for p, _ in poses_of(name, S)] + deploy:
            if not poses or pose in poses:
                jobs.append((name, size, pose, keys))
    n_jobs = int(os.environ.get("BAKE_JOBS", os.cpu_count() or 1))
    if n_jobs > 1 and len(jobs) > 1:
        import multiprocessing as mp
        with mp.get_context("fork").Pool(min(n_jobs, len(jobs))) as pool:
            done = pool.map(_bake_pose, jobs, chunksize=1)
    else:
        done = [_bake_pose(j) for j in jobs]
    n = 0
    for entries in done:
        for nm, e in entries:
            sprites[nm] = e
            n += 1
    return n


if __name__ == "__main__":
    import sys
    import json
    from paths import out
    import demo_bake as DB
    # a look: each frame at rest with each of its modules at level III, the module layer over the battle sprite
    tiles = []
    seen = set()
    for name, size in DB.FOUNDRY:
        if not mods_of(name) or name in seen:
            continue
        seen.add(name)
        k = DB.OWN_K.get(name, DB.GOLEM_K.get(size)) * 2
        S = DB.foundry_spec(name)
        A = S["poses"]["idle"] if S is not None else None
        for key in (sys.argv[1:] or mods_of(name)):
            if key not in mods_of(name):
                continue
            w, wo = render_pair(name, key, 3, A, k)
            o = overlay(w, wo)
            body = DB.foundry_build(name, "idle", k)
            im = np.zeros((body.h, body.w, 4), np.uint8)
            im[..., :3] = np.clip(body.rgb, 0, 255)
            im[..., 3] = body.a * 255
            base = Image.fromarray(im, "RGBA")
            if o:
                lay = Image.fromarray(o[0], "RGBA")
                base.alpha_composite(lay, (int(body.ox - o[1]), int(body.oy - o[2])))
            tiles.append(base.crop(base.getbbox()))
    W = sum(t.width + 8 for t in tiles) + 8
    H = max(t.height for t in tiles) + 16
    sheet = Image.new("RGBA", (W, H), (52, 46, 58, 255))
    x = 8
    for t in tiles:
        sheet.alpha_composite(t, (x, H - 8 - t.height))
        x += t.width + 8
    sheet.save(out("module_overlays.png"))
    print(out("module_overlays.png"))
