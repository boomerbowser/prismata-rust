"""Puts the board and the named pictures side by side: sheet.py OUT REFERENCE PICTURE..."""
import sys, numpy as np
from PIL import Image
from compare import load, PAIRS
ims = [load(p) for p in sys.argv[2:]]; rows = []
for n, c, r in PAIRS:
    x, y = (96 + c * 236) * 2, (96 + r * 196) * 2; rows.append(np.concatenate([i[y:y + 372, x:x + 460] for i in ims], 1))
Image.fromarray(np.concatenate(rows).astype("uint8")).save(sys.argv[1])
