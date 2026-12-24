"""The nearest any one flat fill, of any colour and strength, could bring a bare native material to the board: what §11.4's
first two adjustments can reach at best. Fits out = (1 - a) * native + a * colour for each pane."""
import os, sys, numpy as np
from compare import load, sdf, cells, PAIRS, W, H
a = load(sys.argv[1]); y, x = (np.mgrid[0:H * 2, 0:W * 2] + 0.5) / 2
for p in sys.argv[2:]:
    b = load(p); line = f"{os.path.basename(p)[:-4]:26}"
    for name, c, r in PAIRS:
        m = sdf(x, y, (96 + c * 236 + 96, 96 + r * 196 + 78, 124, 84), 34) < -10
        ys, xs = np.where(m); box = np.s_[ys.min():ys.max() + 1, xs.min():xs.max() + 1]; best = None
        for k in np.linspace(0, 1, 41):
            colour = ((a[m] - (1 - k) * b[m]).mean(0) / k).clip(0, 255) if k else np.zeros(3)
            e = cells(((1 - k) * b + k * colour - a)[box], m[box], 8)
            if best is None or e < best[0]: best = (e, k)
        line += f"  {name}: {best[0]:4.1f} at {best[1]:.2f}"
    print(line)
