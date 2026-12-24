"""Holds UIScrollView's recorded movement (ios/out/*.txt) against the model. Offsets are read to a third of a point."""
import math, re, sys
H = 874.0; C = 0.55; STOP = 10.0; W = 10.9           # height of the view, rubber-band constant, speed at which a fling ends, spring rate past the edge
def runs(path):
    """Every release: its speed and offset, and the frames until the view is still."""
    out, cur, rate = [], None, None
    for l in open(path, errors="replace"):
        if m := re.match(r"start height=(\S+) rate=(\S+)", l): rate = float(m[2])
        elif m := re.match(r"release y=(\S+) v=(\S+) target=(\S+)", l): cur = dict(y=float(m[1]), v=float(m[2]), to=float(m[3]), f=[], rate=rate); out.append(cur)
        elif l.startswith("still"): cur = None
        elif cur is not None and (m := re.match(r"t=(\S+) \w+ y=(\S+) ", l)): cur["f"].append((float(m[1]), float(m[2])))
    return [r for r in out if len(r["f"]) > 5]
def glide(v, d, t): return v * (d ** (1000 * t) - 1) / (1000 * math.log(d))
def fling_end(v, d): return max(0, math.log(STOP / abs(v)) / (1000 * math.log(d))) if abs(v) > STOP else 0
def edge(r):
    """The offset past the limit and the speed there at the moment the spring takes over, and how long that took."""
    k = 1000 * math.log(r["rate"])
    if r["y"] < 0: return r["y"], r["v"], 0.0
    hit = math.log(1 - r["y"] * k / r["v"]) / k
    return 0.0, r["v"] * math.exp(k * hit), hit
def worst(r, at, frames, reach=140):
    """The largest difference, with the moment of release (which the view does not say) as the one free number."""
    t0 = frames[0][0]
    return min(max(abs(at(max(0.0, t - t0 - s / 1000)) - y) for t, y in frames) for s in range(-reach, reach))
if __name__ == "__main__":
    for x in (73, 166.99999999999997, 390.0, 613.0): print(f"finger {x:.0f}: band {H * (1 - 1 / (x * C / H + 1)):.1f}")
    for p in sys.argv[1:]:
        for r in runs(p):
            if r["v"] == 0: continue
            d, end = r["rate"], fling_end(r["v"], r["rate"])
            if r["y"] >= 0 and r["y"] + glide(r["v"], d, 60) >= 0:
                b = worst(r, lambda t: r["y"] + glide(r["v"], d, min(t, end)), r["f"][1:])
                print(f"{p}: glide v={r['v']:.0f} rate={d}: ends {r['to']:.1f}, model {r['y'] + glide(r['v'], d, end):.1f}; worst frame {b:.2f} pt of {len(r['f'])}")
            else:
                x, v, _ = edge(r)
                b = worst(r, lambda t: (x + v * t) * math.exp(-W * t), [f for f in r["f"] if f[1] < 0][1:])
                print(f"{p}: past the edge by {x:.0f} at {v:.0f}: worst frame {b:.2f} pt; furthest {min(y for _, y in r['f']):.0f}")
