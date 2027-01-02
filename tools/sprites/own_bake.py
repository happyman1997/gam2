"""Bakes the leaders' own bodies alone into game/assets (the whole bake, demo_bake.py, takes an hour): the Foundry's
own golems (own_golems.py) in every pose, the swarm's own bugs (own_bugs.py), into sprites/ and assets.json.

    python3 tools/sprites/own_bake.py
"""
import json
import os
import demo_bake as DB
import own_golems as OG


def main():
    path = os.path.join(DB.DST, "assets.json")
    m = json.load(open(path))
    DB.MANIFEST.clear()
    DB.MANIFEST.update(m)
    DB.units(only={S["name"] for S in OG.ROSTER})
    import own_bugs
    own_bugs.bake(DB.MANIFEST, DB.DST)
    json.dump(DB.MANIFEST, open(path, "w"), ensure_ascii=False, indent=1)
    print("sprites", len(DB.MANIFEST["sprites"]))


if __name__ == "__main__":
    main()
