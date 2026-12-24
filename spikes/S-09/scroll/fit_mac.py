"""Holds NSScrollView's movement past its limit (mac/out/log.txt) against the iPhone's formulas, with the Mac's numbers."""
import math, re
H = 800.0
P, B, G = [], [], []
for l in open("mac/out/log.txt"):
    if m := re.match(r"pull sum=(\S+) y=(\S+)", l): P.append((float(m[1]), -float(m[2])))
    elif m := re.match(r"back t=(\S+) y=(\S+)", l): B.append((float(m[1]), -float(m[2])))
    elif m := re.match(r"glide t=(\S+) v=\S+ y=(\S+)", l): G.append((float(m[1]), -float(m[2])))
band = lambda x, c: H * (1 - 1 / (max(0, x) * c / H + 1))
b = min((max(abs(band(s - slack, c / 1000) - y) for s, y in P), c / 1000, slack) for c in range(40, 120) for slack in range(0, 40, 2))
print("pull: worst %.2f pt with constant %.3f after the first %d" % b)
# My reader stalls once near 0.05 s, so this starts after it. Let go while held still, the speed is nought.
seg = [B[i] for i in range(1, len(B)) if B[i][1] != B[i - 1][1] and B[i][1] > 0 and B[i][0] > 0.06]; t0, x0 = seg[0]
b = min((max(abs(x0 * math.exp(-w / 10 * (t - t0)) - y) for t, y in seg), w / 10) for w in range(80, 180))
print("let go from %.0f, held still: worst %.2f pt of %d, rate %.1f" % (P[-1][1], b[0], len(seg), b[1]))
i = next(i for i, f in enumerate(G) if f[1] > 0); seg = [f for f in G[i:] if f[1] > 0]
b = min((max(abs(v * max(0, t - seg[0][0] + s / 1000) * math.exp(-w / 10 * max(0, t - seg[0][0] + s / 1000)) - y) for t, y in seg), w / 10, v, s) for w in range(80, 180, 2) for v in range(100, 2000, 20) for s in range(0, 24, 2))
print("glide into the edge: worst %.2f pt, rate %.1f, speed there %d" % b[:3], "furthest", max(y for _, y in seg))
