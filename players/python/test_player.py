"""python players/python/test_player.py"""
import json
import sys
import time
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).parent))
from mascaron_player import Player, load

ROOT = Path(__file__).parents[2]


def test_player():
    face, want, k = load(ROOT / "faces/windswept.masc"), json.loads((ROOT / "spec/tests/moments.json").read_text()), 0
    p, script, worst = Player(face, seed=want["script"]["seed"]), want["script"], 0
    for code in want["learn"]:
        p.learn(ROOT / f"languages/{code}.lang")
    for n in range(script["frames"]):
        for at, what, *a in script["do"]:
            if at == n:
                if what == "voice":
                    sound = iter(a[2])
                    a[2] = lambda sound=sound, last=a[2][-1]: next(sound, last)
                if what in ("sounds", "mimeTo"):
                    sound = iter(a[-1] or [])
                    a = [*a[:-2], *([1] if what == "mimeTo" else []), a[-2], a[-1] and (lambda sound=sound, last=(a[-1] or [0])[-1]: next(sound, last))]
                getattr(p, {"voice": "speak", "sounds": "speak", "mimeTo": "mime"}.get(what, what))(*a)
        p.step(script["step"])
        if k < len(want["moments"]) and want["moments"][k]["frame"] == n:
            m, i = want["moments"][k], script["dots"]
            assert p.speaking == m["speaking"], n
            worst, k = max(worst, np.abs(np.array([p.mouth_open, p.weight("smile"), p.weight("lipsShut")]) - m["mouth"]).max(), np.abs(p.R.T.ravel() - m["turn"]).max(), np.abs(np.c_[p.pos[i], p.visible[i], p.light[i]] - np.array(m["dots"])).max()), k + 1
    wrong = [t for l, t, s in want["read"] if p.reader.ipa(t, l) != s]
    pics, off = json.loads((ROOT / "spec/tests/pictures.json").read_text()), 0
    for c in pics["cases"]:
        q = Player(face, seed=pics["seed"], mode=c["mode"], mid=c.get("mid"), background=(0.2, 0.4, 0.6))
        q.express("smile")
        for _ in range(30):
            q.step(1 / 60)
        if c["move"]:
            g = face.behaviour["moves"][c["move"]]["group"]
            getattr(q, "animate" if g == "fun" else g)(c["move"])
        for _ in range(c["frames"]):
            q.step(1 / 60)
        d, picture = q.dots(240, 200), q.paint(240, 200)
        off = max(off, abs(len(d) - c["count"]), np.abs(d.mean(0) - c["mean"]).max(), np.abs(picture[..., :3].mean((0, 1)) - c["light"]).max() / 100)
    t = time.time()
    for _ in range(20):
        p.step(1 / 60)
    a = time.time()
    for _ in range(5):
        p.paint(600, 600)
    print(f"python: moments {k}, largest difference {worst:.1e}, lines read differently {len(wrong)}, pictures {len(pics['cases'])}, off by {off:.1e}, step {(a - t) * 50:.1f} ms, paint 600x600 {(time.time() - a) * 200:.0f} ms")
    assert worst < 2e-4 and not wrong and off < 0.01


if __name__ == "__main__":
    test_player()
