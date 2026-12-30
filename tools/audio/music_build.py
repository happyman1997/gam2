"""The game's music, all CC0 (free for commercial use, credit not required, may be shared): tracks by several authors
on OpenGameArt, each page's licence checked to be CC0 before it is listed here (CC-BY, CC-BY-SA, GPL and OGA-BY-only
pages are not used; a page offering CC0 beside another licence is taken under CC0).

Downloads the tracks into tools/audio/cache, brings each to one integrated loudness (EBU R128, −20 LUFS: the music
sits under the battle; never over −1.5 dBFS), writes OGG Vorbis 44.1 kHz (stereo, a mono source stays mono, quality 2 —
about 96 kbit/s, plenty for dark ambient) into game/assets/music with music.json (the mood → its tracks, played in
turn) and SOURCES.md (each file: what for, whose, which page, licence).

    python3 tools/audio/music_build.py
"""
import json
import os
import re
import subprocess
import urllib.parse
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
CACHE = os.path.join(HERE, "cache", "music")
DST = os.path.join(HERE, "..", "..", "game", "assets", "music")
OGA = "https://opengameart.org/sites/default/files/"
PAGE = "https://opengameart.org/content/"
LUFS = -20.0
PEAK = -1.5

# the mood: (what it is for, [(file name, author, page, source file)]) — a mood's tracks play one after another, round
MOODS = {
    "menu": ("меню, выбор класса и героя, карта рубежей, итог", [
        ("menu_0.ogg", "Technodono", "eerie-title-theme", "eerie_title_theme.mp3"),
    ]),
    "foundry": ("оборона Литейщика: заводской гул, железо", [
        ("foundry_0.ogg", "yd", "factory-ambiance", "Factory.ogg"),
        ("foundry_1.ogg", "Ruskerdax", "bleak-terminal", "ruskerdax_-_bleak_terminal_theme.mp3"),
        ("foundry_2.ogg", "Ruskerdax", "menacing-otherworld", "ruskerdax_-_menacing_otherworld.mp3"),
    ]),
    "swarm": ("оборона роя: сырость, капель, утроба", [
        ("swarm_0.ogg", "Paul Wortmann", "dark-cavern-ambient", "dark_cavern_ambient_002.ogg"),
        ("swarm_1.ogg", "Kistol", "glutton", "Glutton.ogg"),
        ("swarm_2.ogg", "HaelDB", "rat-sewer", "ratsrats_0.ogg"),
    ]),
    "boss": ("босс на поле — обоим классам", [
        ("boss_0.ogg", "MintoDog", "heavy-boss-battle-2", "heavy_boss_battle_2_bpm110.ogg"),
    ]),
    "lull": ("затишье после босса", [
        ("lull_0.ogg", "Tsorthan Grove", "dark-ambient-drone", "dark_ambient_drone_loop.flac"),
    ]),
}


def fetch(name):
    os.makedirs(CACHE, exist_ok=True)
    path = os.path.join(CACHE, name)
    if not os.path.exists(path):
        req = urllib.request.Request(OGA + urllib.parse.quote(name), headers={"User-Agent": "music-build"})
        with urllib.request.urlopen(req, timeout=120) as r, open(path, "wb") as f:
            f.write(r.read())
    return path


def check_cc0(page):
    """The page's licence block says CC0 (the build stops otherwise)."""
    os.makedirs(CACHE, exist_ok=True)
    path = os.path.join(CACHE, page + ".html")
    if not os.path.exists(path):
        req = urllib.request.Request(PAGE + page, headers={"User-Agent": "music-build"})
        with urllib.request.urlopen(req, timeout=60) as r, open(path, "wb") as f:
            f.write(r.read())
    s = open(path, encoding="utf-8", errors="ignore").read()
    names = re.findall(r'license-name[^>]*>([^<]+)<', s)
    if "CC0" not in names:
        raise SystemExit(f"{page}: not CC0 ({names})")


def loudness(path):
    out = subprocess.run(["ffmpeg", "-hide_banner", "-i", path, "-af", "ebur128", "-f", "null", "-"],
                         capture_output=True, text=True).stderr
    return float(re.findall(r"I:\s+(-?[\d.]+) LUFS", out)[-1])


def channels(path):
    out = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "a:0", "-show_entries", "stream=channels",
                          "-of", "csv=p=0", path], capture_output=True, text=True).stdout
    return int(out.strip() or 2)


def main():
    os.makedirs(DST, exist_ok=True)
    table, index, authors = [], {}, {}
    for mood, (what, tracks) in MOODS.items():
        index[mood] = []
        for dst, author, page, src in tracks:
            check_cc0(page)
            path = fetch(src)
            gain = LUFS - loudness(path)
            out = os.path.join(DST, dst)
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", path, "-ar", "44100", "-ac", str(min(2, channels(path))),
                            "-af", f"volume={gain:.2f}dB,alimiter=limit={10 ** (PEAK / 20):.3f}:level=false",
                            "-c:a", "libvorbis", "-q:a", "2", out], check=True)
            index[mood].append("music/" + dst)
            authors.setdefault(author, set()).add(page)
            table.append(f"| `{dst}` | {what} | {author}: `{src}`, громкость к {LUFS:.0f} LUFS | "
                         f"[{page}]({PAGE}{page}) |")
            print(dst, f"{gain:+.1f} dB")
    with open(os.path.join(DST, "music.json"), "w", encoding="utf-8") as f:
        json.dump(index, f, ensure_ascii=False, indent=1)
    lines = ["# Откуда музыка", "",
             "Вся музыка — под CC0 1.0 (https://creativecommons.org/publicdomain/zero/1.0/): можно в коммерческих "
             "проектах, указывать автора не обязательно, можно распространять. Источник — OpenGameArt; лицензия каждой "
             "страницы проверена (CC0; страница, где CC0 предложена рядом с другой лицензией, взята под CC0). "
             f"Обработка: 44,1 кГц, громкость выровнена по EBU R128 к {LUFS:.0f} LUFS, пик не выше {PEAK} dBFS, "
             "OGG Vorbis, качество 2 (`tools/audio/music_build.py`).", "", "## Авторы", ""]
    for a in sorted(authors, key=str.lower):
        lines.append(f"- {a} — " + ", ".join(f"[{p}]({PAGE}{p})" for p in sorted(authors[a])))
    lines += ["", "## Файлы", "", "| Файл | Для чего | Откуда | Страница |", "|---|---|---|---|"] + table
    with open(os.path.join(DST, "SOURCES.md"), "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
