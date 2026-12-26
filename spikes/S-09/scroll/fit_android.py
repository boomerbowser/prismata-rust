"""Holds Android's recorded fling and stretch (android/out/log.txt) against the model: the constants are the platform's."""
import math, re
# The fling: a spline over a duration, both set by the speed, the friction and the screen's density.
RATE = math.log(0.78) / math.log(0.9); BEND = 0.35; P1, P2 = 0.5 * BEND, 1 - (1 - BEND)
def spline():
    out = []
    for i in range(100):
        a, lo, hi = i / 100, 0.0, 1.0
        while True:
            x = (lo + hi) / 2; c = 3 * x * (1 - x); tx = c * ((1 - x) * P1 + x * P2) + x ** 3
            if abs(tx - a) < 1e-5: break
            if tx > a: hi = x
            else: lo = x
        out.append(c * ((1 - x) * 0.5 + x) + x ** 3)
    return out + [1.0]
S = spline()
def fling(v, density, friction):
    k = 9.80665 * 39.37 * density * 160 * 0.84
    l = math.log(BEND * abs(v) / (friction * k))
    return 1000 * math.exp(l / (RATE - 1)), friction * k * math.exp(RATE / (RATE - 1) * l)   # milliseconds, pixels
def at(t, ms, px):
    if t >= ms: return px
    i = int(100 * t / ms); return px * (S[i] + (100 * t / ms - i) * (S[i + 1] - S[i]))
# The stretch: a spring back to nothing, from the pull or from the speed a fling had when it hit the end.
W, Z = 24.657, 0.98; ABSORB = 13
def spring(x, v, t):
    wd = W * math.sqrt(1 - Z * Z); return math.exp(-Z * W * t) * (x * math.cos(wd * t) + (v + Z * W * x) / wd * math.sin(wd * t))
def full(x, v, t, tick=1 / 240):
    """The same spring, which stops dead at full stretch and comes back from there."""
    while v and (hit := next((i * tick for i in range(1, int(t / tick) + 1) if spring(x, v, i * tick) >= 1), None)):
        x, v, t = 1.0, 0.0, t - hit
    return spring(x, v, t)
def damp(d):
    return 0.016 * d + 0.016 * (1 - math.exp(-d * math.e / 0.33))
if __name__ == "__main__":
    case = None; cases = []
    for l in open("android/out/log.txt"):
        if l.startswith("start"): case = dict(re.findall(r"(\w+)=(\S+)", l)); case["f"] = []; cases.append(case)
        elif l.startswith("go"): case.update({"go_" + k: float(v) for k, v in re.findall(r"(\w+)=(\S+)", l)})
        elif m := re.match(r"t=(\d+) [yd]=(\S+)", l): case["f"].append((int(m[1]), float(m[2])))
    for c in cases:
        v, f = float(c["value"]), c["f"]
        if c["mode"] == "fling":
            ms, px = fling(v, float(c["density"]), float(c["friction"]))
            e = [abs(at(t - c["go_t"], ms, px) - y) for t, y in f]
            print(f"fling {v:.0f}: ends {c['go_final']:.0f}, model {px:.1f}; {ms:.0f} ms; worst frame {max(e):.2f} px of {len(f)}")
        elif c["mode"] in ("release", "absorb"):
            x0, v0 = (c["go_distance"], 0) if c["mode"] == "release" else (0, ABSORB * v / float(c["height"]))
            g = [(t - c["go_t"], d) for t, d in f if t > c["go_t"]]      # read before each frame's step, so a frame behind: 8 ms at 120 Hz, 17 at 60
            tell = lambda late: max(abs(full(x0, v0, max(0, t - late) / 1000) - d) for t, d in g)
            late = min(range(4, 21), key=tell)
            print(f"{c['mode']} {v:.0f}: worst {tell(late):.4f} of {max(d for _, d in g):.4f}, {len(g)} frames, read {late} ms late")
