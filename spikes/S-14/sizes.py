"""The sheet, menu and controls against Prismata's own path, which S-04 holds to the board."""
import sys, numpy as np
from PIL import Image
from compare import sdf, cells
def load(p): im = Image.open(p).convert("RGB").rotate(90, expand=True); x, y = (im.width - 2200) // 2, (im.height - 1440) // 2; return np.asarray(im.crop((x, y, x + 2200, y + 1440)), dtype=float)
P = [("sheet, Frost", (30, 40, 380, 560), 34), ("menu, Frost", (450, 40, 240, 260), 34), ("control, Resin", (450, 340, 240, 44), 22), ("bar, Resin", (450, 420, 380, 64), 32)]
if len(sys.argv) < 2: sys.argv.append("out/size-light-0-own.png")
y, x = (np.mgrid[0:1440, 0:2200] + 0.5) / 2; a = load(sys.argv[1])
for p in sys.argv[2:]:
    b = load(p); print(p[4:-4], *(f"{n} {cells(b - a, sdf(x, y, r, q) < -10, 8):.1f}" for n, r, q in P), sep="  ")
